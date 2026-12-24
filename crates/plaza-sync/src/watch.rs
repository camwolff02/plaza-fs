// SPDX-License-Identifier: AGPL-3.0-only
//! A debounced file system watcher that signals when a folder needs a scan.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{Config, Event, PollWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver, Sender, channel};

use crate::error::{Result, SyncError, io};
use crate::fsutil::STATE_DIR;

const DEBOUNCE: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// Watches `root` recursively and sends at most one signal per second after changes.
///
/// Uses the OS watcher, or polls every 2 seconds where the OS watcher cannot start.
/// Changes under `.plaza/` are ignored. The watcher thread stops after the receiver is
/// dropped. Fails when neither watcher can be created.
// REQ-SYN-010
pub fn watch(root: &Path) -> Result<Receiver<()>> {
    let (raw_tx, raw_rx) = mpsc::channel::<notify::Result<Event>>();
    let watcher: Box<dyn Watcher + Send> = match native(root, raw_tx.clone()) {
        Ok(w) => w,
        Err(error) => {
            tracing::warn!(error = %error, "native watcher unavailable, polling");
            let mut w =
                PollWatcher::new(raw_tx, Config::default().with_poll_interval(POLL_INTERVAL))?;
            w.watch(root, RecursiveMode::Recursive)?;
            Box::new(w)
        }
    };
    let state_dirs: Vec<PathBuf> = [root.to_path_buf(), root.canonicalize().map_err(io(root))?]
        .into_iter()
        .map(|r| r.join(STATE_DIR))
        .collect();
    let (tx, rx) = channel(1);
    std::thread::Builder::new()
        .name("plaza-watch".into())
        .spawn(move || run(watcher.as_ref(), &raw_rx, &tx, &state_dirs))
        .map_err(io(root))?;
    Ok(rx)
}

fn native(root: &Path, tx: mpsc::Sender<notify::Result<Event>>) -> Result<Box<dyn Watcher + Send>> {
    let mut w = notify::recommended_watcher(tx)?;
    w.watch(root, RecursiveMode::Recursive)?;
    Ok(Box::new(w))
}

fn run(
    _watcher: &(dyn Watcher + Send),
    raw: &mpsc::Receiver<notify::Result<Event>>,
    tx: &Sender<()>,
    state_dirs: &[PathBuf],
) {
    let mut last_sent: Option<Instant> = None;
    let mut dirty = false;
    loop {
        let wait = match (dirty, last_sent) {
            (true, Some(at)) => DEBOUNCE.saturating_sub(at.elapsed()),
            (true, None) => Duration::ZERO,
            (false, _) => DEBOUNCE,
        };
        match raw.recv_timeout(wait) {
            Ok(Ok(event)) => {
                if event
                    .paths
                    .iter()
                    .any(|p| !state_dirs.iter().any(|s| p.starts_with(s)))
                {
                    dirty = true;
                }
            }
            Ok(Err(error)) => {
                tracing::warn!(error = %SyncError::from(error), "watcher error");
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if tx.is_closed() {
            return;
        }
        let due = last_sent.is_none_or(|at| at.elapsed() >= DEBOUNCE);
        if dirty && due {
            match tx.try_send(()) {
                Ok(()) | Err(TrySendError::Full(())) => {
                    dirty = false;
                    last_sent = Some(Instant::now());
                }
                Err(TrySendError::Closed(())) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::as_conversions,
        clippy::arithmetic_side_effects,
        clippy::wildcard_enum_match_arm
    )]
    use super::*;

    #[tokio::test]
    async fn change_is_signalled() {
        // verifies REQ-SYN-010
        let dir = tempfile::tempdir().unwrap();
        let mut rx = watch(dir.path()).unwrap();
        let deadline = Duration::from_secs(10);
        let wrote = tokio::time::timeout(deadline, async {
            loop {
                std::fs::write(dir.path().join("a.txt"), b"x").unwrap();
                if tokio::time::timeout(Duration::from_millis(500), rx.recv())
                    .await
                    .is_ok()
                {
                    break;
                }
            }
        })
        .await;
        assert!(
            wrote.is_ok(),
            "no watch signal within {deadline:?} of a write"
        );
    }
}

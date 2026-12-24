// SPDX-License-Identifier: AGPL-3.0-only
//! The supervisor: runs the daemon from `<state>/bin/current` and applies updates (fleet-v1 section 4).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use plaza_node::telemetry::unix_now;
use plaza_node::update::{
    self, BINARY_NAME, CURRENT_LINK, EXIT_RESTART, EXIT_UPDATE, PREVIOUS_LINK, UpdateError,
    UpdateRecord, UpdateResult,
};
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tracing::{info, warn};

const INITIAL_BACKOFF: Duration = Duration::from_secs(1);
const HEALTH_POLL: Duration = Duration::from_millis(50);
const STOP_GRACE: Duration = Duration::from_secs(10);
const SPAWN_RETRIES: u32 = 20;
const FIRST_RELEASE: &str = "0";

/// Supervisor timing.
#[derive(Clone, Copy, Debug)]
pub struct SupervisorOptions {
    /// How long a freshly installed daemon has to write the health file.
    pub health_timeout: Duration,
    /// The longest wait between restarts after a crash.
    pub max_backoff: Duration,
}

impl Default for SupervisorOptions {
    fn default() -> Self {
        Self {
            health_timeout: Duration::from_secs(30),
            max_backoff: Duration::from_secs(60),
        }
    }
}

/// Why the supervisor stopped abnormally.
#[derive(Debug, thiserror::Error)]
pub enum SupervisorError {
    /// A file or process operation failed.
    #[error("{what}: {source}")]
    Io {
        /// What was being done.
        what: String,
        /// The cause.
        source: std::io::Error,
    },
    /// A state file operation failed.
    #[error(transparent)]
    Update(#[from] UpdateError),
    /// `<state>/bin/current` points nowhere.
    #[error("no current release in {0}")]
    NoCurrent(PathBuf),
}

fn io(what: &str) -> impl FnOnce(std::io::Error) -> SupervisorError + '_ {
    move |source| SupervisorError::Io {
        what: what.to_owned(),
        source,
    }
}

struct Probation {
    release: u64,
    previous: String,
}

enum Health {
    Healthy,
    Exited(Option<i32>),
    TimedOut,
    Signal(&'static str),
}

struct Shutdown {
    #[cfg(unix)]
    term: tokio::signal::unix::Signal,
    #[cfg(unix)]
    int: tokio::signal::unix::Signal,
    #[cfg(test)]
    injected: Option<tokio::sync::mpsc::Receiver<&'static str>>,
}

impl Shutdown {
    #[cfg(unix)]
    fn new() -> Result<Self, SupervisorError> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            term: signal(SignalKind::terminate()).map_err(io("install SIGTERM handler"))?,
            int: signal(SignalKind::interrupt()).map_err(io("install SIGINT handler"))?,
            #[cfg(test)]
            injected: None,
        })
    }

    #[cfg(not(unix))]
    fn new() -> Result<Self, SupervisorError> {
        Ok(Self {})
    }

    /// Resolves with the name of the signal received.
    #[cfg(all(unix, not(test)))]
    async fn recv(&mut self) -> &'static str {
        tokio::select! {
            _ = self.term.recv() => "TERM",
            _ = self.int.recv() => "INT",
        }
    }

    #[cfg(all(unix, test))]
    async fn recv(&mut self) -> &'static str {
        let injected = async {
            match self.injected.as_mut() {
                Some(rx) => rx.recv().await.unwrap_or("TERM"),
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = self.term.recv() => "TERM",
            _ = self.int.recv() => "INT",
            sig = injected => sig,
        }
    }

    #[cfg(not(unix))]
    async fn recv(&mut self) -> &'static str {
        let _ = tokio::signal::ctrl_c().await;
        "INT"
    }
}

/// Runs the daemon under supervision until it exits 0 or a signal arrives; returns the exit code.
///
/// On first start it installs the running executable as release 0. REQ-FLT-002, REQ-FLT-003
pub async fn run_supervisor(
    state_dir: &Path,
    daemon_args: Vec<String>,
    opts: SupervisorOptions,
) -> Result<i32, SupervisorError> {
    supervise(state_dir, &daemon_args, opts, Shutdown::new()?).await
}

async fn supervise(
    state_dir: &Path,
    daemon_args: &[String],
    opts: SupervisorOptions,
    mut shutdown: Shutdown,
) -> Result<i32, SupervisorError> {
    ensure_installed(state_dir)?;
    if update::link_name(state_dir, CURRENT_LINK).is_none() {
        return Err(SupervisorError::NoCurrent(state_dir.to_owned()));
    }
    let mut backoff = INITIAL_BACKOFF;
    let mut probation: Option<Probation> = None;
    loop {
        // A stale file from the last run would pass for a healthy new release.
        let _ = fs::remove_file(update::health_path(state_dir));
        let started = Instant::now();
        let mut child = spawn_daemon(state_dir, daemon_args).await?;
        if let Some(p) = probation.take() {
            match wait_healthy(
                &mut child,
                state_dir,
                p.release,
                opts.health_timeout,
                &mut shutdown,
            )
            .await?
            {
                Health::Healthy => {
                    record(
                        state_dir,
                        p.release,
                        UpdateResult::Installed,
                        "daemon reported healthy",
                    );
                    clear_pending(state_dir);
                    info!(release = p.release, "update installed");
                }
                Health::Signal(sig) => {
                    stop_child(&mut child, sig).await;
                    // REQ-FLT-003
                    rollback(
                        state_dir,
                        &p,
                        &format!("stopped by SIG{sig} before reporting healthy"),
                    )?;
                    return Ok(0);
                }
                Health::Exited(code) => {
                    // REQ-FLT-003
                    rollback(
                        state_dir,
                        &p,
                        &format!("daemon exited ({code:?}) before reporting healthy"),
                    )?;
                    continue;
                }
                Health::TimedOut => {
                    // REQ-FLT-003
                    stop_child(&mut child, "KILL").await;
                    rollback(state_dir, &p, "no health file before the timeout")?;
                    continue;
                }
            }
        }
        let code = tokio::select! {
            status = child.wait() => status.map_err(io("wait for daemon"))?.code(),
            sig = shutdown.recv() => {
                stop_child(&mut child, sig).await;
                return Ok(0);
            }
        };
        match code {
            Some(0) => return Ok(0),
            Some(EXIT_RESTART) => {
                backoff = INITIAL_BACKOFF;
            }
            Some(EXIT_UPDATE) => match begin_swap(state_dir) {
                Ok(p) => {
                    info!(release = p.release, "swapping in the pending release");
                    probation = Some(p);
                }
                Err((release, reason)) => {
                    warn!(release, reason = %reason, "update refused at swap");
                    record(state_dir, release, UpdateResult::Rejected, &reason);
                    clear_pending(state_dir);
                }
            },
            other => {
                if started.elapsed() >= opts.max_backoff {
                    backoff = INITIAL_BACKOFF;
                }
                warn!(code = ?other, backoff_s = backoff.as_secs(), "daemon exited, restarting");
                tokio::select! {
                    () = sleep(backoff) => {}
                    _ = shutdown.recv() => return Ok(0),
                }
                backoff = backoff.saturating_mul(2).min(opts.max_backoff);
            }
        }
    }
}

fn ensure_installed(state_dir: &Path) -> Result<(), SupervisorError> {
    if update::link_name(state_dir, CURRENT_LINK).is_some() {
        return Ok(());
    }
    let dir = update::release_dir(state_dir, FIRST_RELEASE);
    fs::create_dir_all(&dir).map_err(io("create release 0 directory"))?;
    let exe = std::env::current_exe().map_err(io("find the running executable"))?;
    let dest = dir.join(BINARY_NAME);
    let tmp = dir.join(format!("{BINARY_NAME}.tmp"));
    fs::copy(&exe, &tmp).map_err(io("copy the running executable"))?;
    #[cfg(unix)]
    fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .map_err(io("set mode"))?;
    fs::File::open(&tmp)
        .and_then(|f| f.sync_all())
        .map_err(io("sync release 0"))?;
    fs::rename(&tmp, &dest).map_err(io("place release 0"))?;
    update::set_link(state_dir, CURRENT_LINK, FIRST_RELEASE)?;
    Ok(())
}

async fn spawn_daemon(state_dir: &Path, args: &[String]) -> Result<Child, SupervisorError> {
    let exe = update::bin_dir(state_dir)
        .join(CURRENT_LINK)
        .join(BINARY_NAME);
    let mut attempt = 0_u32;
    loop {
        let spawned = Command::new(&exe)
            .arg("daemon")
            .arg("--state")
            .arg(state_dir)
            .args(args)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .spawn();
        match spawned {
            Ok(child) => return Ok(child),
            // A just-written binary can be briefly busy while another thread forks.
            Err(e)
                if e.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && attempt < SPAWN_RETRIES =>
            {
                attempt = attempt.saturating_add(1);
                sleep(HEALTH_POLL).await;
            }
            Err(e) => return Err(io(&format!("start {}", exe.display()))(e)),
        }
    }
}

async fn wait_healthy(
    child: &mut Child,
    state_dir: &Path,
    release: u64,
    health_timeout: Duration,
    shutdown: &mut Shutdown,
) -> Result<Health, SupervisorError> {
    let deadline = Instant::now()
        .checked_add(health_timeout)
        .unwrap_or_else(Instant::now);
    loop {
        if update::read_health(state_dir) == Some(release) {
            return Ok(Health::Healthy);
        }
        let now = Instant::now();
        if now >= deadline {
            return Ok(Health::TimedOut);
        }
        let next = now
            .checked_add(HEALTH_POLL)
            .unwrap_or(deadline)
            .min(deadline);
        tokio::select! {
            status = child.wait() => {
                let code = status.map_err(io("wait for daemon"))?.code();
                // It may have written health and exited at once.
                let healthy = update::read_health(state_dir) == Some(release);
                return Ok(if healthy { Health::Healthy } else { Health::Exited(code) });
            }
            sig = shutdown.recv() => return Ok(Health::Signal(sig)),
            () = sleep_until(next) => {}
        }
    }
}

/// Points `current` at the pending release. On refusal returns the release number and the reason.
fn begin_swap(state_dir: &Path) -> Result<Probation, (u64, String)> {
    let pending = update::read_pending(state_dir)
        .map_err(|e| (0, e.to_string()))?
        .ok_or_else(|| {
            (
                0,
                "daemon asked for an update but wrote no pending file".to_owned(),
            )
        })?;
    let release = pending.release_number;
    let name = release.to_string();
    let staged = update::release_dir(state_dir, &name).join(BINARY_NAME);
    if !staged.is_file() {
        return Err((
            release,
            format!("staged binary {} is missing", staged.display()),
        ));
    }
    let previous = update::link_name(state_dir, CURRENT_LINK)
        .ok_or_else(|| (release, "no current release".to_owned()))?;
    update::set_link(state_dir, PREVIOUS_LINK, &previous).map_err(|e| (release, e.to_string()))?;
    update::set_link(state_dir, CURRENT_LINK, &name).map_err(|e| (release, e.to_string()))?;
    Ok(Probation { release, previous })
}

fn rollback(state_dir: &Path, p: &Probation, reason: &str) -> Result<(), SupervisorError> {
    warn!(release = p.release, reason, "rolling back");
    update::set_link(state_dir, CURRENT_LINK, &p.previous)?;
    record(state_dir, p.release, UpdateResult::RolledBack, reason);
    clear_pending(state_dir);
    Ok(())
}

fn record(state_dir: &Path, release_number: u64, result: UpdateResult, reason: &str) {
    let rec = UpdateRecord {
        release_number,
        result,
        reason: reason.to_owned(),
        time: unix_now(),
    };
    if let Err(e) = update::record_update(state_dir, &rec) {
        warn!(error = %e, "could not record update result");
    }
}

fn clear_pending(state_dir: &Path) {
    if let Err(e) = update::clear_pending(state_dir) {
        warn!(error = %e, "could not remove pending update");
    }
}

/// Asks the child to stop with `signal` (unix), then kills it after a grace period.
async fn stop_child(child: &mut Child, signal: &str) {
    #[cfg(unix)]
    if signal != "KILL"
        && let Some(pid) = child.id()
    {
        let sent = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(pid.to_string())
            .status()
            .await;
        if sent.is_ok_and(|s| s.success()) && timeout(STOP_GRACE, child.wait()).await.is_ok() {
            return;
        }
    }
    #[cfg(not(unix))]
    {
        let _ = signal;
        let _ = STOP_GRACE;
        let _ = timeout;
    }
    if let Err(e) = child.kill().await {
        warn!(error = %e, "could not kill daemon");
    }
}

#[cfg(all(test, unix))]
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
    use std::os::unix::fs::PermissionsExt;

    fn opts() -> SupervisorOptions {
        SupervisorOptions {
            health_timeout: Duration::from_secs(5),
            max_backoff: Duration::from_secs(2),
        }
    }

    fn install_script(state: &Path, release: &str, body: &str) {
        let dir = update::release_dir(state, release);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join(BINARY_NAME);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn setup(body0: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        install_script(dir.path(), "0", body0);
        update::set_link(dir.path(), CURRENT_LINK, "0").unwrap();
        dir
    }

    const STAGE_B: &str = r#"S="$3"
if [ -e "$S/ran" ]; then exit 0; fi
touch "$S/ran"
mkdir -p "$S/bin/1"
cat > "$S/bin/1/plazad" <<'END_OF_B'
#!/bin/sh
BODY_B
END_OF_B
chmod 755 "$S/bin/1/plazad"
echo '{"release_number":1,"manifest_b64":""}' > "$S/bin/pending"
exit 75
"#;

    fn stage_script(body_b: &str) -> String {
        STAGE_B.replace("BODY_B", body_b)
    }

    const COUNT_RUNS: &str = r#"S="$3"; echo x >> "$S/runs"; if [ "$(wc -l < "$S/runs")" -ge 2 ]; then exit 0; fi; exit"#;

    // verifies REQ-FLT-003
    #[tokio::test]
    async fn exit_zero_stops() {
        let dir = setup("exit 0");
        assert_eq!(run_supervisor(dir.path(), vec![], opts()).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn daemon_gets_state_and_args() {
        let dir = setup("echo \"$1 $2 $3 $4\" > \"$3/argv\"; exit 0");
        run_supervisor(dir.path(), vec!["--x".into()], opts())
            .await
            .unwrap();
        let argv = fs::read_to_string(dir.path().join("argv")).unwrap();
        assert_eq!(
            argv.trim(),
            format!("daemon --state {} --x", dir.path().display())
        );
    }

    #[tokio::test]
    async fn exit_76_restarts_unchanged() {
        let dir = setup(&format!("{COUNT_RUNS} 76"));
        assert_eq!(run_supervisor(dir.path(), vec![], opts()).await.unwrap(), 0);
        assert_eq!(
            fs::read_to_string(dir.path().join("runs"))
                .unwrap()
                .lines()
                .count(),
            2
        );
        assert!(update::last_update(dir.path()).is_none());
    }

    #[tokio::test]
    async fn other_code_restarts_after_backoff() {
        let dir = setup(&format!("{COUNT_RUNS} 3"));
        let t = std::time::Instant::now();
        assert_eq!(run_supervisor(dir.path(), vec![], opts()).await.unwrap(), 0);
        assert!(t.elapsed() >= INITIAL_BACKOFF);
        assert_eq!(
            fs::read_to_string(dir.path().join("runs"))
                .unwrap()
                .lines()
                .count(),
            2
        );
    }

    // verifies REQ-FLT-002, REQ-FLT-003
    #[tokio::test]
    async fn update_swaps_and_records_installed() {
        let dir = setup(&stage_script("echo 1 > \"$3/health\"; exit 0"));
        assert_eq!(run_supervisor(dir.path(), vec![], opts()).await.unwrap(), 0);
        assert_eq!(
            update::link_name(dir.path(), CURRENT_LINK).as_deref(),
            Some("1")
        );
        assert_eq!(
            update::link_name(dir.path(), PREVIOUS_LINK).as_deref(),
            Some("0")
        );
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(
            (rec.release_number, rec.result),
            (1, UpdateResult::Installed)
        );
        assert!(update::read_pending(dir.path()).unwrap().is_none());
    }

    // verifies REQ-FLT-003
    #[tokio::test]
    async fn exit_before_health_rolls_back() {
        let dir = setup(&stage_script("exit 1"));
        assert_eq!(run_supervisor(dir.path(), vec![], opts()).await.unwrap(), 0);
        assert_eq!(
            update::link_name(dir.path(), CURRENT_LINK).as_deref(),
            Some("0")
        );
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(
            (rec.release_number, rec.result),
            (1, UpdateResult::RolledBack)
        );
        assert!(update::read_pending(dir.path()).unwrap().is_none());
    }

    // verifies REQ-FLT-003
    #[tokio::test]
    async fn no_health_in_time_rolls_back() {
        let dir = setup(&stage_script("exec sleep 30"));
        let o = SupervisorOptions {
            health_timeout: Duration::from_millis(300),
            max_backoff: Duration::from_secs(2),
        };
        assert_eq!(run_supervisor(dir.path(), vec![], o).await.unwrap(), 0);
        assert_eq!(
            update::link_name(dir.path(), CURRENT_LINK).as_deref(),
            Some("0")
        );
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(rec.result, UpdateResult::RolledBack);
        assert!(rec.reason.contains("timeout"), "{}", rec.reason);
    }

    // verifies REQ-FLT-003
    #[tokio::test]
    async fn stale_health_does_not_count() {
        let dir = setup(&stage_script("exit 1"));
        update::write_health(dir.path(), 1).unwrap();
        run_supervisor(dir.path(), vec![], opts()).await.unwrap();
        assert_eq!(
            update::last_update(dir.path()).unwrap().result,
            UpdateResult::RolledBack
        );
    }

    // verifies REQ-FLT-003
    #[tokio::test]
    async fn signal_during_probation_rolls_back() {
        let dir = setup(&stage_script("echo up > \"$3/fifo\"; exec sleep 30"));
        let fifo = dir.path().join("fifo");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        let mut shutdown = Shutdown::new().unwrap();
        shutdown.injected = Some(rx);
        let signaller = tokio::task::spawn_blocking(move || {
            fs::read(&fifo).unwrap();
            tx.blocking_send("TERM").unwrap();
        });
        let o = SupervisorOptions {
            health_timeout: Duration::from_secs(60),
            max_backoff: Duration::from_secs(2),
        };
        assert_eq!(supervise(dir.path(), &[], o, shutdown).await.unwrap(), 0);
        signaller.await.unwrap();
        assert_eq!(
            update::link_name(dir.path(), CURRENT_LINK).as_deref(),
            Some("0")
        );
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(
            (rec.release_number, rec.result),
            (1, UpdateResult::RolledBack)
        );
        assert!(update::read_pending(dir.path()).unwrap().is_none());
    }

    #[tokio::test]
    async fn exit_75_without_pending_is_rejected_and_restarts() {
        let dir =
            setup("S=\"$3\"; if [ -e \"$S/ran\" ]; then exit 0; fi; touch \"$S/ran\"; exit 75");
        assert_eq!(run_supervisor(dir.path(), vec![], opts()).await.unwrap(), 0);
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(rec.result, UpdateResult::Rejected);
        assert_eq!(
            update::link_name(dir.path(), CURRENT_LINK).as_deref(),
            Some("0")
        );
    }
}

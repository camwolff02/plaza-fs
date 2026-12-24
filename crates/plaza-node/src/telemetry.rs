// SPDX-License-Identifier: AGPL-3.0-only
//! In-process event ring and counters, read by the control API and fleet queries.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::Notify;
use tracing::field::{Field, Visit};
use tracing::{Level, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

/// How many events the ring keeps.
pub const RING_CAPACITY: usize = 4096;
/// The event kind of a recorded warning or error.
pub const KIND_ERROR: &str = "error";

/// One telemetry event, as in control-v1. It never holds file content or keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Position in the node's event order, starting at 1.
    pub seq: u64,
    /// Unix time in seconds.
    pub time: i64,
    /// The event kind, such as `folder_state` or `error`.
    pub kind: String,
    /// The folder concerned, if any.
    pub folder: Option<String>,
    /// Kind-specific fields.
    pub data: Value,
}

#[derive(Debug, Default)]
struct State {
    ring: VecDeque<Event>,
    last_seq: u64,
    counters: BTreeMap<String, u64>,
}

#[derive(Debug, Default)]
struct Inner {
    state: Mutex<State>,
    notify: Notify,
}

/// A shared handle to the event ring and counters.
#[derive(Clone, Debug, Default)]
pub struct Telemetry(Arc<Inner>);

/// Unix time in seconds, 0 if the clock is before 1970.
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

impl Telemetry {
    /// An empty ring.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Appends an event and returns its sequence number.
    pub fn emit(&self, kind: &str, folder: Option<&str>, data: Value) -> u64 {
        let seq = {
            let mut st = self.lock();
            st.last_seq = st.last_seq.saturating_add(1);
            let seq = st.last_seq;
            if st.ring.len() >= RING_CAPACITY {
                st.ring.pop_front();
            }
            st.ring.push_back(Event {
                seq,
                time: unix_now(),
                kind: kind.to_owned(),
                folder: folder.map(str::to_owned),
                data,
            });
            seq
        };
        self.0.notify.notify_waiters();
        seq
    }

    /// Up to `max` events with `seq` greater than `seq`, oldest first.
    pub fn since(&self, seq: u64, max: usize) -> Vec<Event> {
        let st = self.lock();
        st.ring
            .iter()
            .filter(|e| e.seq > seq)
            .take(max)
            .cloned()
            .collect()
    }

    /// Like `since` with no limit, but waits up to `timeout` for the first new event.
    pub async fn wait_since(&self, seq: u64, timeout: Duration) -> Vec<Event> {
        let deadline = tokio::time::Instant::now()
            .checked_add(timeout)
            .unwrap_or_else(tokio::time::Instant::now);
        loop {
            let notified = self.0.notify.notified();
            tokio::pin!(notified);
            // Register before checking, so an emit between check and await is not lost.
            notified.as_mut().enable();
            let events = self.since(seq, RING_CAPACITY);
            if !events.is_empty() {
                return events;
            }
            if tokio::time::timeout_at(deadline, notified).await.is_err() {
                return Vec::new();
            }
        }
    }

    /// Adds `by` to the counter `name`, saturating.
    pub fn incr(&self, name: &str, by: u64) {
        let mut st = self.lock();
        let slot = st.counters.entry(name.to_owned()).or_insert(0);
        *slot = slot.saturating_add(by);
    }

    /// A copy of every counter.
    pub fn counters(&self) -> BTreeMap<String, u64> {
        self.lock().counters.clone()
    }

    /// The last `n` events of kind `error`, oldest first.
    pub fn recent_errors(&self, n: usize) -> Vec<Event> {
        let st = self.lock();
        let mut out: Vec<Event> = st
            .ring
            .iter()
            .rev()
            .filter(|e| e.kind == KIND_ERROR)
            .take(n)
            .cloned()
            .collect();
        out.reverse();
        out
    }

    /// The sequence number of the newest event, 0 if none.
    pub fn last_seq(&self) -> u64 {
        self.lock().last_seq
    }
}

/// A `tracing` layer that records WARN and ERROR events in a `Telemetry` ring.
#[derive(Clone, Debug)]
pub struct TelemetryLayer {
    telemetry: Telemetry,
}

impl TelemetryLayer {
    /// A layer that writes to `telemetry`.
    pub fn new(telemetry: Telemetry) -> Self {
        Self { telemetry }
    }
}

#[derive(Default)]
struct FieldCollector(Map<String, Value>);

impl Visit for FieldCollector {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0
            .insert(field.name().to_owned(), Value::String(value.to_owned()));
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.insert(field.name().to_owned(), Value::from(value));
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.0.insert(field.name().to_owned(), Value::from(value));
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.0.insert(field.name().to_owned(), Value::from(value));
    }
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0
            .insert(field.name().to_owned(), Value::String(format!("{value:?}")));
    }
}

impl<S: Subscriber> Layer<S> for TelemetryLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        // tracing orders levels by verbosity: ERROR is the smallest.
        if *meta.level() > Level::WARN {
            return;
        }
        let mut fields = FieldCollector::default();
        event.record(&mut fields);
        let mut data = fields.0;
        data.insert("level".to_owned(), Value::String(meta.level().to_string()));
        data.insert("target".to_owned(), Value::String(meta.target().to_owned()));
        self.telemetry.emit(KIND_ERROR, None, Value::Object(data));
        self.telemetry.incr("errors", 1);
    }
}

/// Installs the global subscriber: stderr logging (JSON if `json`), `RUST_LOG` filter
/// (default `info`) and a `TelemetryLayer`. Fails if a subscriber is already set.
pub fn init_logging(
    telemetry: &Telemetry,
    json: bool,
) -> Result<(), tracing_subscriber::util::TryInitError> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let text = (!json).then(|| tracing_subscriber::fmt::layer().with_writer(std::io::stderr));
    let structured = json.then(|| {
        tracing_subscriber::fmt::layer()
            .json()
            .with_writer(std::io::stderr)
    });
    tracing_subscriber::registry()
        .with(filter)
        .with(text)
        .with(structured)
        .with(TelemetryLayer::new(telemetry.clone()))
        .try_init()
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
    use serde_json::json;

    #[test]
    fn ring_wraps_and_since_filters() {
        let t = Telemetry::new();
        let total = RING_CAPACITY + 10;
        for i in 0..total {
            assert_eq!(t.emit("k", None, json!({ "i": i })), (i + 1) as u64);
        }
        let all = t.since(0, usize::MAX);
        assert_eq!(all.len(), RING_CAPACITY);
        assert_eq!(all[0].seq, 11);
        assert_eq!(all.last().unwrap().seq, total as u64);
        let tail = t.since(total as u64 - 3, 100);
        assert_eq!(
            tail.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![total as u64 - 2, total as u64 - 1, total as u64]
        );
        assert_eq!(t.since(0, 2).len(), 2);
        assert!(t.since(total as u64, 10).is_empty());
    }

    #[test]
    fn event_json_matches_control_spec() {
        let t = Telemetry::new();
        t.emit("folder_state", Some("abc"), json!({ "state": "idle" }));
        let v = serde_json::to_value(&t.since(0, 1)[0]).unwrap();
        assert_eq!(v["seq"], 1);
        assert_eq!(v["kind"], "folder_state");
        assert_eq!(v["folder"], "abc");
        assert_eq!(v["data"]["state"], "idle");
        assert!(v["time"].is_i64());
    }

    #[test]
    fn counters_saturate() {
        let t = Telemetry::new();
        t.incr("a", 2);
        t.incr("a", 3);
        t.incr("b", u64::MAX);
        t.incr("b", 5);
        let c = t.counters();
        assert_eq!(c["a"], 5);
        assert_eq!(c["b"], u64::MAX);
    }

    #[tokio::test]
    async fn wait_since_times_out_empty() {
        let t = Telemetry::new();
        let got = t.wait_since(0, Duration::from_millis(50)).await;
        assert!(got.is_empty());
    }

    #[tokio::test]
    async fn wait_since_wakes_on_emit() {
        let t = Telemetry::new();
        let t2 = t.clone();
        let waiter = tokio::spawn(async move { t2.wait_since(0, Duration::from_secs(30)).await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        t.emit("k", None, json!({}));
        let got = tokio::time::timeout(Duration::from_secs(10), waiter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].kind, "k");
    }

    #[tokio::test]
    async fn wait_since_returns_existing_events_at_once() {
        let t = Telemetry::new();
        t.emit("k", None, json!({}));
        assert_eq!(t.wait_since(0, Duration::from_secs(30)).await.len(), 1);
    }

    #[test]
    fn layer_records_warn_and_error_only() {
        let t = Telemetry::new();
        let sub = tracing_subscriber::registry().with(TelemetryLayer::new(t.clone()));
        tracing::subscriber::with_default(sub, || {
            tracing::info!("quiet");
            tracing::debug!("quiet");
            tracing::warn!(code = 7_u64, "careful");
            tracing::error!(reason = "bad", "broken");
        });
        let errs = t.recent_errors(10);
        assert_eq!(errs.len(), 2);
        assert_eq!(errs[0].data["message"], "careful");
        assert_eq!(errs[0].data["code"], 7);
        assert_eq!(errs[0].data["level"], "WARN");
        assert_eq!(errs[1].data["reason"], "bad");
        assert_eq!(t.recent_errors(1)[0].data["message"], "broken");
        assert_eq!(t.counters()["errors"], 2);
    }
}

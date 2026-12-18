//! Bounded, privacy-preserving sync metrics shared by the OTel exporter and tests.
//!
//! Names and values here contain no paths, names, content, or identifiers: only aggregate
//! counts, byte totals, and durations, per the research doc privacy boundary.

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Histogram, Meter};
use std::sync::OnceLock;

/// Outcome labels are a closed set; telemetry never records free-form errors.
pub const OUTCOME_OK: &str = "ok";
pub const OUTCOME_ERROR: &str = "error";

#[derive(Debug)]
pub struct SyncMetrics {
    pub files_synced_total: Histogram<u64>,
    pub bytes_transferred_total: Histogram<u64>,
    pub sync_duration: Histogram<f64>,
    pub conflicts_preserved_total: Histogram<u64>,
    pub connect_attempts_total: Histogram<u64>,
}

static METRICS: OnceLock<SyncMetrics> = OnceLock::new();

fn meter() -> Meter {
    opentelemetry::global::meter("plaza-fs")
}

fn build(meter: Meter) -> SyncMetrics {
    SyncMetrics {
        files_synced_total: meter
            .u64_histogram("files_synced_total")
            .with_unit("{file}")
            .with_description("Files installed or downloaded per sync, aggregate.")
            .build(),
        bytes_transferred_total: meter
            .u64_histogram("bytes_transferred_total")
            .with_unit("By")
            .with_description("Payload bytes transferred per request, aggregate.")
            .build(),
        sync_duration: meter
            .f64_histogram("sync_duration")
            .with_unit("s")
            .with_description("End-to-end duration of one sync operation.")
            .build(),
        conflicts_preserved_total: meter
            .u64_histogram("conflicts_preserved_total")
            .with_unit("{copy}")
            .with_description("Conflict copies preserved per sync, aggregate.")
            .build(),
        connect_attempts_total: meter
            .u64_histogram("connect_attempts_total")
            .with_unit("{attempt}")
            .with_description("Connection attempts by outcome.")
            .build(),
    }
}

/// Returns process-wide metrics; safe to call repeatedly.
pub fn metrics() -> &'static SyncMetrics {
    METRICS.get_or_init(|| build(meter()))
}

/// Outcome attribute helper keeping the label set bounded.
pub fn outcome_attribute(outcome: &str) -> KeyValue {
    let bounded = if outcome == OUTCOME_OK {
        OUTCOME_OK
    } else if outcome == OUTCOME_ERROR {
        OUTCOME_ERROR
    } else {
        "other"
    };
    KeyValue::new("outcome", bounded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_labels_stay_bounded() {
        assert_eq!(outcome_attribute("ok").value.as_str(), "ok");
        assert_eq!(outcome_attribute("error").value.as_str(), "error");
        assert_eq!(outcome_attribute("anything-else").value.as_str(), "other");
    }
}

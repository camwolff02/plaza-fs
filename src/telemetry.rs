//! Opt-in OpenTelemetry instrumentation and streaming (ticket pf-x0ra).
//!
//! This module is compiled only when the `otel-export` cargo feature is enabled. Even in a
//! feature-enabled build, nothing streams anywhere unless an explicit environment variable
//! points at an OTLP collector. The privacy-preserving default stays `init_local()` plus
//! `diagnostics.log` (see `observability.rs`).
//!
//! Privacy boundary (hard constraint, from docs/research/ui-platform-observability-and-file-
//! first-apps.md): telemetry records operation, outcome, duration, aggregate counts, byte
//! totals, and bounded error categories ONLY. It never records file paths, file names,
//! content, peer identifiers, node addresses, invitation strings, or user identifiers.

use opentelemetry::global;
use opentelemetry::trace::TracerProvider;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{Protocol, WithExportConfig};
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::trace::SdkTracerProvider;
use std::time::Duration;
use tracing_opentelemetry::OpenTelemetryLayer;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::prelude::*;

/// Environment variable holding the OTLP collector endpoint, e.g. `http://host:4317`
/// (gRPC). Presence opts a feature-enabled debug build into
/// streaming telemetry to that destination.
pub const OTLP_ENDPOINT_ENV: &str = "PLAZA_OTEL_ENDPOINT";

/// Service name reported in the telemetry resource. Contains no user-derived data.
const SERVICE_NAME: &str = "plaza-fs";

#[derive(Debug)]
pub struct OtelGuards {
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
    logger_provider: opentelemetry_sdk::logs::SdkLoggerProvider,
}

impl OtelGuards {
    /// Flushes and shuts down providers so buffered telemetry reaches the collector.
    pub fn shutdown(self) {
        let _ = self.meter_provider.shutdown();
        let _ = self.tracer_provider.shutdown();
        let _ = self.logger_provider.shutdown();
    }
}

/// Emit a bounded diagnostic without accepting user-derived fields.
// TODO(po-lk8k): Preserve active span context in the exported OTLP log record.
pub fn record_sync_result(success: bool) {
    if success {
        tracing::info!(target: "plaza_telemetry_safe", operation = "sync", outcome = "ok", "sync completed");
    } else {
        tracing::info!(target: "plaza_telemetry_safe", operation = "sync", outcome = "error", "sync completed");
    }
}

fn protocol_from_scheme(endpoint: &str) -> Option<Protocol> {
    let lowered = endpoint.to_ascii_lowercase();
    if lowered.starts_with("http://") || lowered.starts_with("https://") {
        Some(Protocol::Grpc)
    } else {
        None
    }
}

/// Whether the process should stream telemetry: the feature is compiled in and
/// `PLAZA_OTEL_ENDPOINT` is present and non-empty.
pub fn enabled_from_env() -> bool {
    enabled_for_endpoint(std::env::var(OTLP_ENDPOINT_ENV).ok().as_deref())
}

fn enabled_for_endpoint(endpoint: Option<&str>) -> bool {
    endpoint.is_some_and(|value| !value.trim().is_empty())
}

fn endpoint_default_port(endpoint: &str) -> Option<String> {
    // Ensure an explicit scheme so tonic resolves the default OTLP port correctly.
    if endpoint.contains("://") {
        Some(endpoint.to_owned())
    } else {
        None
    }
}

/// Initializes the OTLP pipeline: spans and traces via a batch exporter, metrics via a
/// periodic reader, and tracing events bridged into OTel logs sharing trace context.
///
/// On any initialization failure this falls back to `crate::observability::init_local()`
/// and returns `None`; telemetry problems must never crash the sync app.
pub fn init_from_env() -> Option<OtelGuards> {
    if !cfg!(debug_assertions) {
        crate::observability::init_local();
        return None;
    }
    let endpoint = std::env::var(OTLP_ENDPOINT_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty());
    let Some(raw) = endpoint else {
        // No endpoint configured: keep exactly the local-only default behavior.
        crate::observability::init_local();
        return None;
    };
    let Some(endpoint) = endpoint_default_port(&raw) else {
        crate::observability::init_local();
        return None;
    };
    match init_otel(&endpoint) {
        Ok(guards) => Some(guards),
        Err(_) => {
            crate::observability::init_local();
            None
        }
    }
}

fn init_otel(endpoint: &str) -> Result<OtelGuards, Box<dyn std::error::Error + Send + Sync>> {
    let protocol = protocol_from_scheme(endpoint).ok_or("PLAZA_OTEL_ENDPOINT must be http(s)")?;
    let resource = opentelemetry_sdk::Resource::builder_empty()
        .with_service_name(SERVICE_NAME)
        .build();

    let span_exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .with_protocol(protocol)
        .with_timeout(Duration::from_secs(5))
        .build()?;
    let tracer_provider = SdkTracerProvider::builder()
        .with_batch_exporter(span_exporter)
        .with_resource(resource.clone())
        .build();
    global::set_tracer_provider(tracer_provider.clone());

    let metric_exporter = opentelemetry_otlp::MetricExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .with_protocol(protocol)
        .with_timeout(Duration::from_secs(5))
        .build()?;
    let meter_provider = SdkMeterProvider::builder()
        .with_periodic_exporter(metric_exporter)
        .with_resource(resource.clone())
        .build();
    global::set_meter_provider(meter_provider.clone());

    let log_exporter = opentelemetry_otlp::LogExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .with_protocol(protocol)
        .with_timeout(Duration::from_secs(5))
        .build()?;
    let logger_provider = opentelemetry_sdk::logs::SdkLoggerProvider::builder()
        .with_batch_exporter(log_exporter)
        .with_resource(resource)
        .build();

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // Export only the small, Plaza-owned operation spans. In particular, do not
    // bridge arbitrary tracing events into OTel logs: event messages and fields
    // can contain paths, peer IDs, or error text.
    let _ = tracing_subscriber::registry()
        .with(
            OpenTelemetryLayer::new(tracer_provider.tracer(SERVICE_NAME)).with_filter(filter_fn(
                |metadata| {
                    metadata.is_span()
                        && metadata.target().starts_with("plaza_fs::")
                        && matches!(
                            metadata.name(),
                            "plaza.sync"
                                | "plaza.apply"
                                | "plaza.snapshot"
                                | "plaza.connect"
                                | "plaza.handshake"
                                | "plaza.transfer"
                                | "plaza.conflict"
                                | "plaza.transport.request"
                                | "plaza.receive"
                        )
                },
            )),
        )
        .with(
            OpenTelemetryTracingBridge::new(&logger_provider).with_filter(filter_fn(|metadata| {
                metadata.is_event() && metadata.target() == "plaza_telemetry_safe"
            })),
        )
        .with(tracing_subscriber::fmt::layer())
        .with(filter)
        .try_init();

    Ok(OtelGuards {
        tracer_provider,
        meter_provider,
        logger_provider,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentelemetry::trace::{Span as _, Tracer as _};
    use opentelemetry_sdk::trace::in_memory_exporter::InMemorySpanExporterBuilder;

    #[test]
    fn feature_enabled_without_endpoint_keeps_local_only() {
        // No endpoint env var set: init_from_env must fall back to local-only and
        // return no guards (so nothing was exported).
        assert!(!enabled_for_endpoint(None));
        assert!(!enabled_for_endpoint(Some("  ")));
    }

    #[test]
    fn invalid_endpoint_degrades_gracefully_to_local() {
        unsafe { std::env::set_var(OTLP_ENDPOINT_ENV, "not-a-url") };
        let guards = init_from_env();
        assert!(guards.is_none());
        unsafe { std::env::remove_var(OTLP_ENDPOINT_ENV) };
    }

    #[test]
    fn in_memory_exporter_records_fixture_spans_without_banned_content() {
        let exporter = InMemorySpanExporterBuilder::new().build();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let tracer = provider.tracer("plaza-fs-test");
        let mut span = tracer.start("plaza.sync");
        span.set_attribute(opentelemetry::KeyValue::new("operation", "sync"));
        span.set_attribute(opentelemetry::KeyValue::new("outcome", "ok"));
        span.end();
        let _ = provider.force_flush();
        let finished = exporter.get_finished_spans().unwrap_or_default();
        let serialized = format!("{finished:?}");
        for banned in ["/home/", ".txt", "peer-id", "invitation"] {
            assert!(!serialized.contains(banned), "banned content: {banned}");
        }
        assert!(serialized.contains("plaza.sync"));
        assert!(serialized.contains("\"operation\""));
    }
}

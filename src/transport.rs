//! Iroh-backed peer session adapter for the two-peer folder-sync MVP.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};

use iroh::{Endpoint, EndpointAddr, SecretKey, endpoint::presets};
use serde::{Deserialize, Serialize};

/// The application protocol negotiated by Iroh.
pub const ALPN: &[u8] = b"plaza-fs/1";
/// The largest JSON request or response accepted by this adapter.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;
const KEY_FILE: &str = "iroh-secret-key";
const PROTOCOL_VERSION: u8 = 1;

#[derive(Debug)]
pub enum TransportError {
    Io(std::io::Error),
    Iroh(String),
    Json(String),
    Unauthorized,
    RepositoryMismatch,
    Protocol(&'static str),
    LimitExceeded,
}

impl Display for TransportError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Iroh(error) => write!(formatter, "Iroh error: {error}"),
            Self::Json(error) => write!(formatter, "JSON error: {error}"),
            Self::Unauthorized => write!(formatter, "peer is not authorized"),
            Self::RepositoryMismatch => write!(formatter, "repository identifier does not match"),
            Self::Protocol(reason) => write!(formatter, "protocol error: {reason}"),
            Self::LimitExceeded => write!(formatter, "frame exceeds configured limit"),
        }
    }
}

impl Error for TransportError {}

impl From<std::io::Error> for TransportError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Debug)]
pub struct TransportConfig {
    pub state_dir: PathBuf,
    pub repository_id: String,
    pub allowed_peers: BTreeSet<String>,
}

#[derive(Debug)]
pub struct IrohTransport {
    endpoint: Endpoint,
    repository_id: String,
    allowed_peers: BTreeSet<String>,
}

#[derive(Debug)]
pub struct TransportRequest {
    pub remote_id: String,
    pub payload: Vec<u8>,
}

#[derive(Deserialize, Serialize)]
struct RequestFrame {
    version: u8,
    repository_id: String,
    device_id: String,
    payload: Vec<u8>,
    #[cfg(all(feature = "otel-export", debug_assertions))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    traceparent: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct ResponseFrame {
    accepted: bool,
    reason: Option<String>,
    payload: Vec<u8>,
}

impl IrohTransport {
    pub async fn open(config: TransportConfig) -> Result<Self, TransportError> {
        if config.repository_id.is_empty() {
            return Err(TransportError::Protocol("repository id must not be empty"));
        }
        let secret = load_or_create_secret(&config.state_dir)?;
        let endpoint = Endpoint::builder(presets::N0)
            .secret_key(secret)
            .alpns(vec![ALPN.to_vec()])
            .bind()
            .await
            .map_err(|error| TransportError::Iroh(error.to_string()))?;
        endpoint.online().await;
        Ok(Self {
            endpoint,
            repository_id: config.repository_id,
            allowed_peers: config.allowed_peers,
        })
    }

    pub fn device_id(&self) -> String {
        self.endpoint.id().to_string()
    }

    pub fn node_address(&self) -> Result<String, TransportError> {
        serde_json::to_string(&self.endpoint.addr())
            .map_err(|error| TransportError::Json(error.to_string()))
    }

    pub fn parse_node_address(value: &str) -> Result<EndpointAddr, TransportError> {
        serde_json::from_str(value).map_err(|error| TransportError::Json(error.to_string()))
    }

    pub async fn request(
        &self,
        address: EndpointAddr,
        payload: Vec<u8>,
    ) -> Result<Vec<u8>, TransportError> {
        let _request_payload_bytes = payload.len();
        let span = tracing::info_span!(
            "plaza.transport.request",
            payload_bytes = payload.len(),
            outcome = tracing::field::Empty
        );
        use tracing::Instrument as _;
        let result = async {
            if payload.len() > MAX_FRAME_BYTES {
                return Err(TransportError::LimitExceeded);
            }
            if !self.allowed_peers.contains(&address.id.to_string()) {
                return Err(TransportError::Unauthorized);
            }
            let connect_span = tracing::info_span!(
                "plaza.connect",
                operation = "connect",
                outcome = tracing::field::Empty
            );
            let connection = {
                let connection = self
                    .endpoint
                    .connect(address, ALPN)
                    .instrument(connect_span.clone())
                    .await
                    .map_err(|error| {
                        #[cfg(feature = "otel-export")]
                        {
                            use crate::telemetry_metrics::metrics;
                            metrics()
                                .connect_attempts_total
                                .record(1, &[crate::telemetry_metrics::outcome_attribute("error")]);
                        }
                        connect_span.record("outcome", "error");
                        TransportError::Iroh(error.to_string())
                    })?;
                connect_span.record("outcome", "ok");
                #[cfg(feature = "otel-export")]
                crate::telemetry_metrics::metrics()
                    .connect_attempts_total
                    .record(1, &[crate::telemetry_metrics::outcome_attribute("ok")]);
                connection
            };
            let remote_id = connection.remote_id().to_string();
            if !self.allowed_peers.contains(&remote_id) {
                return Err(TransportError::Unauthorized);
            }
            let frame = RequestFrame {
                version: PROTOCOL_VERSION,
                repository_id: self.repository_id.clone(),
                device_id: self.device_id(),
                payload,
                #[cfg(all(feature = "otel-export", debug_assertions))]
                traceparent: current_traceparent(),
            };
            let encoded = encode(&frame)?;
            let (mut send, mut receive) = connection
                .open_bi()
                .instrument(tracing::info_span!("plaza.handshake"))
                .await
                .map_err(|error| TransportError::Iroh(error.to_string()))?;
            send.write_all(&encoded)
                .instrument(tracing::info_span!("plaza.transfer"))
                .await
                .map_err(|error| TransportError::Iroh(error.to_string()))?;
            send.finish()
                .map_err(|error| TransportError::Iroh(error.to_string()))?;
            let bytes = receive
                .read_to_end(MAX_FRAME_BYTES)
                .instrument(tracing::info_span!("plaza.transfer"))
                .await
                .map_err(|error| TransportError::Iroh(error.to_string()))?;
            connection.close(0_u32.into(), b"complete");
            let response: ResponseFrame = decode(&bytes)?;
            if !response.accepted {
                return Err(TransportError::Unauthorized);
            }
            Ok(response.payload)
        }
        .instrument(span.clone())
        .await;
        span.record("outcome", if result.is_ok() { "ok" } else { "error" });
        #[cfg(feature = "otel-export")]
        if let Ok(response_payload) = &result {
            use crate::telemetry_metrics::metrics;
            use opentelemetry::KeyValue;
            metrics().bytes_transferred_total.record(
                u64::try_from(_request_payload_bytes).unwrap_or(u64::MAX),
                &[KeyValue::new("direction", "sent")],
            );
            metrics().bytes_transferred_total.record(
                u64::try_from(response_payload.len()).unwrap_or(u64::MAX),
                &[KeyValue::new("direction", "received")],
            );
        }
        result
    }

    pub async fn serve_once<F>(&self, handler: F) -> Result<(), TransportError>
    where
        F: FnOnce(TransportRequest) -> Result<Vec<u8>, TransportError>,
    {
        let incoming = self
            .endpoint
            .accept()
            .await
            .ok_or(TransportError::Protocol("endpoint closed"))?;
        let connection = incoming
            .await
            .map_err(|error| TransportError::Iroh(error.to_string()))?;
        let remote_id = connection.remote_id().to_string();
        let (mut send, mut receive) = connection
            .accept_bi()
            .await
            .map_err(|error| TransportError::Iroh(error.to_string()))?;
        let bytes = receive
            .read_to_end(MAX_FRAME_BYTES)
            .await
            .map_err(|error| TransportError::Iroh(error.to_string()))?;
        let (response, _received_payload_bytes) = match decode::<RequestFrame>(&bytes) {
            Ok(frame) => {
                let payload_bytes = frame.payload.len();
                (
                    self.handle_request(frame, remote_id, handler),
                    payload_bytes,
                )
            }
            Err(error) => (Err(error), 0),
        };
        let _sent_payload_bytes = response.as_ref().map(|payload| payload.len()).unwrap_or(0);
        let encoded = match response {
            Ok(payload) => encode(&ResponseFrame {
                accepted: true,
                reason: None,
                payload,
            })?,
            Err(error) => encode(&ResponseFrame {
                accepted: false,
                reason: Some(error.to_string()),
                payload: Vec::new(),
            })?,
        };
        send.write_all(&encoded)
            .await
            .map_err(|error| TransportError::Iroh(error.to_string()))?;
        #[cfg(feature = "otel-export")]
        {
            use crate::telemetry_metrics::metrics;
            use opentelemetry::KeyValue;
            metrics().bytes_transferred_total.record(
                u64::try_from(_received_payload_bytes).unwrap_or(u64::MAX),
                &[KeyValue::new("direction", "received")],
            );
            metrics().bytes_transferred_total.record(
                u64::try_from(_sent_payload_bytes).unwrap_or(u64::MAX),
                &[KeyValue::new("direction", "sent")],
            );
        }
        send.finish()
            .map_err(|error| TransportError::Iroh(error.to_string()))?;
        let _ = connection.closed().await;
        Ok(())
    }

    pub async fn close(&self) {
        self.endpoint.close().await;
    }

    fn handle_request<F>(
        &self,
        frame: RequestFrame,
        remote_id: String,
        handler: F,
    ) -> Result<Vec<u8>, TransportError>
    where
        F: FnOnce(TransportRequest) -> Result<Vec<u8>, TransportError>,
    {
        if frame.version != PROTOCOL_VERSION {
            return Err(TransportError::Protocol("unsupported protocol version"));
        }
        if frame.repository_id != self.repository_id {
            return Err(TransportError::RepositoryMismatch);
        }
        if frame.device_id != remote_id || !self.allowed_peers.contains(&remote_id) {
            return Err(TransportError::Unauthorized);
        }
        if frame.payload.len() > MAX_FRAME_BYTES {
            return Err(TransportError::LimitExceeded);
        }
        #[cfg(all(feature = "otel-export", debug_assertions))]
        let receive_span = receive_trace_span(frame.traceparent.as_deref());
        #[cfg(all(feature = "otel-export", debug_assertions))]
        let _entered = receive_span.enter();
        let response = handler(TransportRequest {
            remote_id,
            payload: frame.payload,
        })?;
        if response.len() > MAX_FRAME_BYTES {
            return Err(TransportError::LimitExceeded);
        }
        Ok(response)
    }
}

#[cfg(all(feature = "otel-export", debug_assertions))]
fn current_traceparent() -> Option<String> {
    use opentelemetry::propagation::TextMapPropagator as _;
    use tracing_opentelemetry::OpenTelemetrySpanExt as _;
    let mut carrier = std::collections::HashMap::new();
    opentelemetry_sdk::propagation::TraceContextPropagator::new()
        .inject_context(&tracing::Span::current().context(), &mut carrier);
    carrier.remove("traceparent")
}

#[cfg(all(feature = "otel-export", debug_assertions))]
fn receive_trace_span(traceparent: Option<&str>) -> tracing::Span {
    use opentelemetry::propagation::TextMapPropagator as _;
    use tracing_opentelemetry::OpenTelemetrySpanExt as _;
    let span = tracing::info_span!("plaza.receive");
    if let Some(value) = traceparent.filter(|value| value.len() <= 128) {
        let mut carrier = std::collections::HashMap::new();
        carrier.insert("traceparent".to_owned(), value.to_owned());
        let context =
            opentelemetry_sdk::propagation::TraceContextPropagator::new().extract(&carrier);
        span.set_parent(context);
    }
    span
}

fn encode<T>(value: &T) -> Result<Vec<u8>, TransportError>
where
    T: Serialize,
{
    let encoded =
        serde_json::to_vec(value).map_err(|error| TransportError::Json(error.to_string()))?;
    if encoded.len() > MAX_FRAME_BYTES {
        return Err(TransportError::LimitExceeded);
    }
    Ok(encoded)
}

fn decode<T>(bytes: &[u8]) -> Result<T, TransportError>
where
    T: for<'de> Deserialize<'de>,
{
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(TransportError::LimitExceeded);
    }
    serde_json::from_slice(bytes).map_err(|error| TransportError::Json(error.to_string()))
}

fn load_or_create_secret(state_dir: &Path) -> Result<SecretKey, TransportError> {
    fs::create_dir_all(state_dir)?;
    let path = state_dir.join(KEY_FILE);
    match fs::read(&path) {
        Ok(bytes) => {
            let key_bytes: [u8; 32] = bytes
                .try_into()
                .map_err(|_| TransportError::Protocol("invalid persisted Iroh key"))?;
            Ok(SecretKey::from_bytes(&key_bytes))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let secret = SecretKey::generate();
            fs::write(&path, secret.to_bytes())?;
            Ok(secret)
        }
        Err(error) => Err(TransportError::Io(error)),
    }
}

#[cfg(test)]
mod tests {
    #[cfg(all(feature = "otel-export", debug_assertions))]
    #[test]
    fn traceparent_links_receiver_to_sender() {
        use opentelemetry::trace::TracerProvider as _;
        use opentelemetry_sdk::trace::in_memory_exporter::InMemorySpanExporterBuilder;
        use tracing_subscriber::prelude::*;
        let exporter = InMemorySpanExporterBuilder::new().build();
        let provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let subscriber = tracing_subscriber::registry()
            .with(tracing_opentelemetry::layer().with_tracer(provider.tracer("test")));
        tracing::subscriber::with_default(subscriber, || {
            let sender = tracing::info_span!("sender");
            let parent = sender
                .in_scope(super::current_traceparent)
                .expect("traceparent");
            let receiver = super::receive_trace_span(Some(&parent));
            receiver.in_scope(|| {});
            drop(receiver);
            drop(sender);
        });
        provider.force_flush().expect("flush");
        let spans = exporter.get_finished_spans().expect("spans");
        let sender = spans.iter().find(|s| s.name == "sender").expect("sender");
        let receiver = spans
            .iter()
            .find(|s| s.name == "plaza.receive")
            .expect("receiver");
        assert_eq!(
            sender.span_context.trace_id(),
            receiver.span_context.trace_id()
        );
        assert_eq!(sender.span_context.span_id(), receiver.parent_span_id);
    }

    #[test]
    fn request_frame_accepts_legacy_and_optional_trace_context() {
        let legacy = br#"{"version":1,"repository_id":"r","device_id":"d","payload":[]}"#;
        let frame: super::RequestFrame = serde_json::from_slice(legacy).expect("legacy frame");
        #[cfg(all(feature = "otel-export", debug_assertions))]
        assert!(frame.traceparent.is_none());
        let _ = frame;
        let extended = br#"{"version":1,"repository_id":"r","device_id":"d","payload":[],"traceparent":"00-0123456789abcdef0123456789abcdef-0123456789abcdef-01"}"#;
        let frame: super::RequestFrame = serde_json::from_slice(extended).expect("extended frame");
        #[cfg(all(feature = "otel-export", debug_assertions))]
        assert!(frame.traceparent.is_some());
        let _ = frame;
    }

    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn state_dir(name: &str) -> PathBuf {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("plaza-transport-{name}-{timestamp}"))
    }

    async fn endpoint(dir: PathBuf, peers: BTreeSet<String>) -> IrohTransport {
        IrohTransport::open(TransportConfig {
            state_dir: dir,
            repository_id: "repository".to_owned(),
            allowed_peers: peers,
        })
        .await
        .expect("open transport")
    }

    #[tokio::test]
    async fn paired_peers_round_trip_a_bounded_request() {
        let first_dir = state_dir("first");
        let second_dir = state_dir("second");
        let first_probe = endpoint(first_dir.clone(), BTreeSet::new()).await;
        let second_probe = endpoint(second_dir.clone(), BTreeSet::new()).await;
        let mut first_peers = BTreeSet::new();
        first_peers.insert(second_probe.device_id());
        let mut second_peers = BTreeSet::new();
        second_peers.insert(first_probe.device_id());
        first_probe.close().await;
        second_probe.close().await;
        let first = endpoint(first_dir, first_peers).await;
        let second = endpoint(second_dir, second_peers).await;
        let address =
            IrohTransport::parse_node_address(&second.node_address().expect("node address"))
                .expect("parse node address");
        let server = second.serve_once(|request| Ok(request.payload));
        let client = first.request(address, b"hello".to_vec());
        let (server_result, client_result) = tokio::join!(server, client);
        assert!(server_result.is_ok());
        assert_eq!(client_result.expect("round trip"), b"hello");
        first.close().await;
        second.close().await;
    }

    #[tokio::test]
    async fn unpaired_peer_is_rejected_after_the_authenticated_connection() {
        let receiver_dir = state_dir("receiver");
        let sender_dir = state_dir("sender");
        let receiver = endpoint(receiver_dir, BTreeSet::new()).await;
        let mut sender_peers = BTreeSet::new();
        sender_peers.insert(receiver.device_id());
        let sender = endpoint(sender_dir, sender_peers).await;
        let address =
            IrohTransport::parse_node_address(&receiver.node_address().expect("node address"))
                .expect("parse node address");
        let server = receiver.serve_once(|request| Ok(request.payload));
        let client = sender.request(address, b"forbidden".to_vec());
        let (server_result, client_result) = tokio::join!(server, client);
        assert!(server_result.is_ok());
        assert!(matches!(client_result, Err(TransportError::Unauthorized)));
        sender.close().await;
        receiver.close().await;
    }
}

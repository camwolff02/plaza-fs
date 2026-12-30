// SPDX-License-Identifier: AGPL-3.0-only
//! A small client of the Control API: over HTTP with `control-url` and `control-token`, or
//! on a remote node as fleet control calls.

use std::path::{Path, PathBuf};

use plaza_net::Net;
use plaza_node::NodeError;
use plaza_node::control::{TOKEN_FILE, URL_FILE};
use plaza_node::fleet::FleetClient;
use plaza_proto::v1;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use tokio::sync::Mutex;

const JSON: &str = "application/json";

/// Why a Control API call failed.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// The state directory has no running node's files.
    #[error("cannot read {path}: {source} (is plazad running with this --state?)")]
    StateFile {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The HTTP request failed.
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// The fleet control call failed.
    #[error("remote call failed: {0}")]
    Fleet(#[from] NodeError),
    /// The request body could not be encoded.
    #[error("cannot encode the request: {0}")]
    Encode(#[from] serde_json::Error),
    /// The remote node answered with a status that is not an HTTP status.
    #[error("the remote node answered status {0}")]
    Status(u32),
    /// The node answered with an error.
    #[error("{code}: {message}")]
    Api {
        /// The control-v1 error code.
        code: String,
        /// The message.
        message: String,
    },
}

/// A Control API client for one node.
#[derive(Debug)]
pub struct ControlClient {
    transport: Transport,
}

#[derive(Debug)]
enum Transport {
    Local {
        http: reqwest::Client,
        url: String,
        token: String,
    },
    Remote {
        net: Net,
        fleet: Mutex<FleetClient>,
    },
}

impl ControlClient {
    /// Reads the URL and token that the node in `state_dir` wrote.
    ///
    /// Fails when either file is missing.
    pub fn from_state(state_dir: &Path) -> Result<Self, ClientError> {
        let read = |name: &str| {
            let path = state_dir.join(name);
            std::fs::read_to_string(&path)
                .map(|s| s.trim().to_owned())
                .map_err(|source| ClientError::StateFile { path, source })
        };
        Ok(Self {
            transport: Transport::Local {
                http: reqwest::Client::new(),
                url: read(URL_FILE)?,
                token: read(TOKEN_FILE)?,
            },
        })
    }

    /// Sends every call over `fleet`, an operator session to a remote node on `net`
    /// (fleet-v1 section 3.1).
    // REQ-FLT-005
    pub fn remote(net: Net, fleet: FleetClient) -> Self {
        Self {
            transport: Transport::Remote {
                net,
                fleet: Mutex::new(fleet),
            },
        }
    }

    /// Ends a remote session; a local client has nothing to close.
    pub async fn close(self) {
        if let Transport::Remote { net, fleet } = self.transport {
            fleet.into_inner().close();
            net.close().await;
        }
    }

    /// Sends a JSON request and returns the JSON answer, `Null` for an empty body.
    ///
    /// Fails on a transport error or an error answer.
    pub async fn json(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, ClientError> {
        let (content_type, data) = match body {
            Some(b) => (JSON, serde_json::to_vec(b)?),
            None => ("", Vec::new()),
        };
        let bytes = self.send(method, path, content_type, data).await?;
        Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Downloads file content.
    ///
    /// Fails on a transport error or an error answer.
    pub async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ClientError> {
        self.send(Method::GET, path, "", Vec::new()).await
    }

    /// Uploads file content.
    ///
    /// Fails on a transport error or an error answer.
    pub async fn put_bytes(&self, path: &str, data: Vec<u8>) -> Result<(), ClientError> {
        self.send(Method::PUT, path, "", data).await.map(drop)
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        content_type: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, ClientError> {
        let (status, bytes) = match &self.transport {
            Transport::Local { http, url, token } => {
                let mut req = http
                    .request(method, format!("{url}{path}"))
                    .bearer_auth(token)
                    .body(body);
                if !content_type.is_empty() {
                    req = req.header(reqwest::header::CONTENT_TYPE, content_type);
                }
                let resp = req.send().await?;
                (resp.status(), resp.bytes().await?.to_vec())
            }
            Transport::Remote { fleet, .. } => {
                let reply = fleet
                    .lock()
                    .await
                    .control(control_call(&method, path, content_type, body))
                    .await?;
                let status = u16::try_from(reply.status)
                    .ok()
                    .and_then(|s| StatusCode::from_u16(s).ok())
                    .ok_or(ClientError::Status(reply.status))?;
                (status, reply.body)
            }
        };
        check(status, &bytes)?;
        Ok(bytes)
    }
}

// REQ-FLT-005
fn control_call(
    method: &Method,
    target: &str,
    content_type: &str,
    body: Vec<u8>,
) -> v1::ControlCall {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    v1::ControlCall {
        method: method.as_str().to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        content_type: content_type.to_owned(),
        body,
    }
}

/// Percent-encodes `text` for a query value.
pub fn encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn check(status: StatusCode, body: &[u8]) -> Result<(), ClientError> {
    if status.is_success() {
        return Ok(());
    }
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    Err(ClientError::Api {
        code: v
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or(status.as_str())
            .to_owned(),
        message: v
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_are_escaped() {
        assert_eq!(encode_query("docs/a b&c.txt"), "docs/a%20b%26c.txt");
        assert_eq!(encode_query("é"), "%C3%A9");
    }

    // verifies REQ-FLT-005
    #[test]
    fn a_target_splits_into_path_and_query() {
        let call = control_call(
            &Method::GET,
            "/v1/folders/f/files?path=a%20b",
            "",
            Vec::new(),
        );
        assert_eq!(call.method, "GET");
        assert_eq!(call.path, "/v1/folders/f/files");
        assert_eq!(call.query, "path=a%20b");
        let call = control_call(&Method::POST, "/v1/join", JSON, b"{}".to_vec());
        assert_eq!((call.path.as_str(), call.query.as_str()), ("/v1/join", ""));
        assert_eq!(call.content_type, JSON);
    }

    #[test]
    fn missing_state_files_name_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let err = ControlClient::from_state(dir.path()).unwrap_err();
        assert!(err.to_string().contains(URL_FILE));
    }
}

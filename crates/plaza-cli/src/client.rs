// SPDX-License-Identifier: AGPL-3.0-only
//! A small client of the Control API that reads `control-url` and `control-token`.

use std::path::{Path, PathBuf};

use plaza_node::control::{TOKEN_FILE, URL_FILE};
use reqwest::{Method, StatusCode};
use serde_json::Value;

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
#[derive(Clone, Debug)]
pub struct ControlClient {
    http: reqwest::Client,
    url: String,
    token: String,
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
            http: reqwest::Client::new(),
            url: read(URL_FILE)?,
            token: read(TOKEN_FILE)?,
        })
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
        let mut req = self
            .http
            .request(method, format!("{}{path}", self.url))
            .bearer_auth(&self.token);
        if let Some(b) = body {
            req = req.json(b);
        }
        let resp = req.send().await?;
        let status = resp.status();
        let bytes = resp.bytes().await?;
        check(status, &bytes)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Downloads file content.
    ///
    /// Fails on a transport error or an error answer.
    pub async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ClientError> {
        let resp = self
            .http
            .get(format!("{}{path}", self.url))
            .bearer_auth(&self.token)
            .send()
            .await?;
        let status = resp.status();
        let bytes = resp.bytes().await?;
        check(status, &bytes)?;
        Ok(bytes.to_vec())
    }

    /// Uploads file content.
    ///
    /// Fails on a transport error or an error answer.
    pub async fn put_bytes(&self, path: &str, data: Vec<u8>) -> Result<(), ClientError> {
        let resp = self
            .http
            .put(format!("{}{path}", self.url))
            .bearer_auth(&self.token)
            .body(data)
            .send()
            .await?;
        let status = resp.status();
        let bytes = resp.bytes().await?;
        check(status, &bytes)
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

    #[test]
    fn missing_state_files_name_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let err = ControlClient::from_state(dir.path()).unwrap_err();
        assert!(err.to_string().contains(URL_FILE));
    }
}

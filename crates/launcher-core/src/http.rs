//! Small HTTP abstraction so account and API flows can be unit-tested with
//! recorded fixtures. Downloads use `reqwest` directly for streaming.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::de::DeserializeOwned;

use crate::brand::user_agent;
use crate::error::{LauncherError, Result};

#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".into(),
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn post_form(url: impl Into<String>, form: &[(&str, &str)]) -> Self {
        let body = form
            .iter()
            .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        Self {
            method: "POST".into(),
            url: url.into(),
            headers: vec![(
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            )],
            body: Some(body),
        }
    }

    pub fn post_json(url: impl Into<String>, body: &serde_json::Value) -> Self {
        Self {
            method: "POST".into(),
            url: url.into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: Some(body.to_string()),
        }
    }

    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_string(), value.into()));
        self
    }
}

fn encode(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC)
        .to_string()
        .replace("%2D", "-")
        .replace("%5F", "_")
        .replace("%2E", ".")
}

#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub url: String,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Parse the body as JSON, mapping errors to a friendly message that
    /// includes the HTTP status (never the request body).
    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_str(&self.body).map_err(|e| {
            LauncherError::Network(format!(
                "unexpected response from {} (HTTP {}): {e}",
                self.url, self.status
            ))
        })
    }
}

#[async_trait]
pub trait HttpBackend: Send + Sync {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse>;
}

/// Real HTTP backend based on `reqwest` with rustls.
pub struct ReqwestBackend {
    client: reqwest::Client,
}

impl ReqwestBackend {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(user_agent())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(90))
            .https_only(true)
            .build()
            .map_err(|e| LauncherError::Network(e.to_string()))?;
        Ok(Self { client })
    }
}

impl Default for ReqwestBackend {
    fn default() -> Self {
        Self::new().expect("failed to build HTTP client")
    }
}

#[async_trait]
impl HttpBackend for ReqwestBackend {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse> {
        let method = reqwest::Method::from_bytes(req.method.as_bytes())
            .map_err(|e| LauncherError::Network(e.to_string()))?;
        let mut builder = self.client.request(method, &req.url);
        for (k, v) in &req.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = req.body {
            builder = builder.body(body);
        }
        let resp = builder
            .send()
            .await
            .map_err(|e| LauncherError::Network(format!("request to {} failed: {e}", req.url)))?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_string(),
                    v.to_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        let final_url = resp.url().to_string();
        let body = resp
            .text()
            .await
            .map_err(|e| LauncherError::Network(format!("reading response failed: {e}")))?;
        Ok(HttpResponse {
            status,
            headers,
            body,
            url: final_url,
        })
    }
}

pub type SharedHttp = Arc<dyn HttpBackend>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_encoding() {
        let req = HttpRequest::post_form(
            "https://example.test/token",
            &[("grant_type", "urn:ietf:params:oauth:grant-type:device_code")],
        );
        let body = req.body.unwrap();
        assert!(body.starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type"));
        assert!(body.contains("%3Adevice_code"));
    }

    #[test]
    fn response_header_is_case_insensitive() {
        let resp = HttpResponse {
            status: 200,
            headers: vec![("ETag".into(), "\"abc\"".into())],
            body: String::new(),
            url: String::new(),
        };
        assert_eq!(resp.header("etag"), Some("\"abc\""));
    }
}

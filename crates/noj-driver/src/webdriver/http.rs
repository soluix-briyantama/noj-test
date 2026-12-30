//! Loopback-only (`127.0.0.1`) HTTP/1.1 JSON client for W3C WebDriver (SEC-23 compliant).
use std::time::Duration;

use noj_core::run::DriverError;
use serde_json::Value;

use crate::loopback_http::{self, LoopbackHttpError};
use crate::port::CallCtx;

/// Minimal HTTP/1.1 client bound strictly to `127.0.0.1:<port>`.
#[derive(Debug, Clone)]
pub struct WebDriverHttp {
    port: u16,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Value,
}

impl WebDriverHttp {
    pub fn new(port: u16) -> Self {
        Self { port }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub async fn request(
        &self,
        cx: &CallCtx,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, DriverError> {
        let fut = self.request_raw(method, path, body);
        let timeout = cx.deadline.max(Duration::from_millis(50));
        tokio::select! {
            () = cx.cancel.cancelled() => Err(DriverError::Cancelled),
            res = tokio::time::timeout(timeout, fut) => match res {
                Ok(inner) => inner,
                Err(_) => Err(DriverError::Timeout),
            }
        }
    }

    pub async fn request_with_timeout(
        &self,
        timeout: Duration,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, DriverError> {
        match tokio::time::timeout(timeout, self.request_raw(method, path, body)).await {
            Ok(inner) => inner,
            Err(_) => Err(DriverError::Timeout),
        }
    }

    async fn request_raw(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<HttpResponse, DriverError> {
        let payload = match body {
            Some(v) => Some(
                serde_json::to_vec(v)
                    .map_err(|e| DriverError::Protocol(format!("JSON encode failed: {e}")))?,
            ),
            None => None,
        };
        let resp = loopback_http::request(
            "127.0.0.1",
            self.port,
            method,
            path,
            payload.as_deref(),
            None,
        )
        .await
        .map_err(|e| match e {
            LoopbackHttpError::Io(m) => DriverError::Protocol(format!(
                "WebDriver I/O failed (127.0.0.1:{}): {m}",
                self.port
            )),
            LoopbackHttpError::Protocol(m) => DriverError::Protocol(m),
        })?;

        let body = if resp.body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&resp.body)
                .map_err(|e| DriverError::Protocol(format!("invalid JSON from WebDriver: {e}")))?
        };

        Ok(HttpResponse {
            status: resp.status,
            body,
        })
    }
}

/// Maps a W3C WebDriver error payload (`{ "value": { "error": "...", "message": "..." } }`)
/// to `DriverError`.
pub fn map_wd_error(resp: &HttpResponse) -> DriverError {
    let err = resp
        .body
        .pointer("/value/error")
        .and_then(Value::as_str)
        .unwrap_or("unknown error");
    let msg = resp
        .body
        .pointer("/value/message")
        .and_then(Value::as_str)
        .unwrap_or("WebDriver command failed");
    match err {
        "no such element" => DriverError::NotFound,
        "stale element reference" => DriverError::Detached,
        "element click intercepted" => DriverError::Obscured,
        "element not interactable" => DriverError::NotActionable(msg.to_owned()),
        "timeout" | "script timeout" => DriverError::Timeout,
        "invalid session id" => DriverError::BrowserGone,
        "session not created" => {
            if msg.to_ascii_lowercase().contains("allow remote automation")
                || msg.to_ascii_lowercase().contains("safaridriver")
            {
                DriverError::Protocol(
                    "Run 'safaridriver --enable' once in Terminal to allow Safari WebDriver."
                        .into(),
                )
            } else {
                DriverError::Protocol(format!("WebDriver session not created: {msg}"))
            }
        }
        _ => DriverError::Protocol(format!("WebDriver {err} (HTTP {}): {msg}", resp.status)),
    }
}

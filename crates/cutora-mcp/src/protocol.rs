//! JSON-RPC 2.0 framing + MCP error shapes. Pure, headless-tested.
//!
//! Transport is LSP-style: `Content-Length: N\r\n\r\n<body>` per message,
//! UTF-8 JSON bodies. Notifications (no `id`) get no response.

use serde::{Deserialize, Serialize};
use std::io::BufRead;

/// MCP protocol version we speak.
pub const MCP_VERSION: &str = "2024-11-05";

/// JSON-RPC 2.0 request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    /// Always `"2.0"`.
    pub jsonrpc: String,
    /// Method name (`initialize`, `tools/list`, `tools/call`, …).
    pub method: String,
    /// Request id (absent = notification, no response).
    #[serde(default)]
    pub id: Option<serde_json::Value>,
    /// Method params.
    #[serde(default)]
    pub params: serde_json::Value,
}

/// JSON-RPC 2.0 success response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    /// Always `"2.0"`.
    pub jsonrpc: String,
    /// Echoed request id.
    pub id: serde_json::Value,
    /// Result payload.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    /// Error payload.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

/// JSON-RPC 2.0 error object. `data.fix` always tells the caller what to do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    /// Numeric code (-32700, -32600…, or 4001 for confirmation-required).
    pub code: i64,
    /// Short message.
    pub message: String,
    /// Extra detail; always includes `fix` when the caller can recover.
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub data: serde_json::Value,
}

/// Typed MCP/session error with a recovery hint.
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    /// Parse failure.
    #[error("parse error: {0}")]
    Parse(String),
    /// Bad request shape.
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    /// Unknown method.
    #[error("method not found: {0} (fix: call tools/list for supported methods)")]
    MethodNotFound(String),
    /// Bad params.
    #[error("invalid params for {method}: {message} (fix: {fix})")]
    InvalidParams { method: String, message: String, fix: String },
    /// Tool failed.
    #[error("{tool} failed: {message} (fix: {fix})")]
    ToolFailed { tool: String, message: String, fix: String },
    /// Write needs explicit confirmation; client re-calls with the token.
    #[error("confirmation required: {summary} (fix: re-call with confirm_token)")]
    ConfirmRequired { token: String, summary: String },
    /// Internal failure.
    #[error("internal error: {0}")]
    Internal(String),
}

impl McpError {
    /// Numeric JSON-RPC code.
    #[must_use]
    pub fn code(&self) -> i64 {
        match self {
            McpError::Parse(_) => -32700,
            McpError::InvalidRequest(_) => -32600,
            McpError::MethodNotFound(_) => -32601,
            McpError::InvalidParams { .. } => -32602,
            McpError::ToolFailed { .. } | McpError::Internal(_) => -32603,
            McpError::ConfirmRequired { .. } => 4001,
        }
    }

    /// Convert to a JSON-RPC error object (always includes `fix` in data).
    #[must_use]
    pub fn to_rpc(&self) -> JsonRpcError {
        let (message, fix, extra) = match self {
            McpError::Parse(m) => (m.clone(), "send valid UTF-8 JSON".to_owned(), serde_json::Value::Null),
            McpError::InvalidRequest(m) => (m.clone(), "send {jsonrpc:2.0, method, id?, params?}".to_owned(), serde_json::Value::Null),
            McpError::MethodNotFound(m) => (format!("method not found: {m}"), "call tools/list for supported methods".to_owned(), serde_json::Value::Null),
            McpError::InvalidParams { method, message, fix } => {
                (format!("invalid params for {method}: {message}"), fix.clone(), serde_json::Value::Null)
            }
            McpError::ToolFailed { tool, message, fix } => {
                (format!("{tool} failed: {message}"), fix.clone(), serde_json::Value::Null)
            }
            McpError::ConfirmRequired { token, summary } => (
                format!("confirmation required: {summary}"),
                "re-call the same tool with confirm_token".to_owned(),
                serde_json::json!({"confirm_token": token, "summary": summary}),
            ),
            McpError::Internal(m) => (m.clone(), "retry once; then report with the failing tool + args".to_owned(), serde_json::Value::Null),
        };
        let mut data = serde_json::json!({"fix": fix});
        if !extra.is_null() {
            for (k, v) in extra.as_object().unwrap().iter() {
                data[k] = v.clone();
            }
        }
        JsonRpcError { code: self.code(), message, data }
    }
}

/// Encode one framed message (`Content-Length: N\r\n\r\n<body>`).
#[must_use]
pub fn encode_message(body: &serde_json::Value) -> Vec<u8> {
    let text = serde_json::to_string(body).unwrap_or_else(|_| "{}".to_owned());
    let mut out = format!("Content-Length: {}\r\n\r\n", text.len()).into_bytes();
    out.extend_from_slice(text.as_bytes());
    out
}

/// Read one framed message. Returns `Ok(None)` on clean EOF.
pub fn read_message(
    reader: &mut impl BufRead,
) -> Result<Option<serde_json::Value>, McpError> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|e| {
            McpError::Parse(format!("header read failed: {e} (fix: reconnect stdio)"))
        })?;
        if n == 0 {
            return Ok(None);
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(rest) = line.strip_prefix("Content-Length:") {
            content_length = rest.trim().parse::<usize>().ok();
        }
    }
    let len = content_length.ok_or_else(|| {
        McpError::Parse("missing Content-Length header (fix: frame messages LSP-style)".to_owned())
    })?;
    let mut buf = vec![0u8; len];
    use std::io::Read;
    reader.read_exact(&mut buf).map_err(|e| {
        McpError::Parse(format!("body read failed: {e} (fix: reconnect stdio)"))
    })?;
    let text = String::from_utf8(buf).map_err(|e| {
        McpError::Parse(format!("body is not UTF-8: {e} (fix: send UTF-8 JSON)"))
    })?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| McpError::Parse(format!("body is not JSON: {e} (fix: send valid JSON-RPC)")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_round_trip() {
        let body = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
        let bytes = encode_message(&body);
        let mut cursor = Cursor::new(bytes);
        let back = read_message(&mut cursor).unwrap().unwrap();
        assert_eq!(back, body);
    }

    #[test]
    fn two_messages_sequential() {
        let a = serde_json::json!({"a": 1});
        let b = serde_json::json!({"b": 2});
        let mut bytes = encode_message(&a);
        bytes.extend_from_slice(&encode_message(&b));
        let mut cursor = Cursor::new(bytes);
        assert_eq!(read_message(&mut cursor).unwrap().unwrap(), a);
        assert_eq!(read_message(&mut cursor).unwrap().unwrap(), b);
        assert!(read_message(&mut cursor).unwrap().is_none());
    }

    #[test]
    fn missing_content_length_errors_with_fix() {
        let mut cursor = Cursor::new(b"\r\n{}".to_vec());
        let err = read_message(&mut cursor).unwrap_err();
        assert!(format!("{err}").contains("Content-Length"));
    }

    #[test]
    fn confirm_error_carries_token_and_fix() {
        let e = McpError::ConfirmRequired {
            token: "tok-1".to_owned(),
            summary: "trim clip".to_owned(),
        };
        assert_eq!(e.code(), 4001);
        let rpc = e.to_rpc();
        assert_eq!(rpc.data["confirm_token"], serde_json::json!("tok-1"));
        assert!(rpc.data.get("fix").is_some());
    }

    #[test]
    fn every_error_has_fix() {
        let errs = vec![
            McpError::Parse("x".into()),
            McpError::InvalidRequest("x".into()),
            McpError::MethodNotFound("x".into()),
            McpError::InvalidParams { method: "t".into(), message: "m".into(), fix: "f".into() },
            McpError::ToolFailed { tool: "t".into(), message: "m".into(), fix: "f".into() },
            McpError::Internal("x".into()),
        ];
        for e in errs {
            assert!(e.to_rpc().data.get("fix").is_some(), "{e:?}");
        }
    }
}

//! IPC request/response DTOs shared between Core and the WebView frontend.
//!
//! JSON field names are camelCase; error codes serialize as SCREAMING_SNAKE_CASE.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::IpcErrorCode;

/// A single tool call inside a `dispatch_batch` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRequest {
    /// Caller-generated request id, unique within a batch.
    pub id: String,
    /// Target tool id (matches `ToolManifest::id`).
    pub tool_id: String,
    /// Tool-specific arguments; defaults to JSON null.
    #[serde(default)]
    pub args: Value,
    /// Per-request timeout in milliseconds. `None` uses the dispatcher default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

impl ToolCallRequest {
    pub fn new(id: impl Into<String>, tool_id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            tool_id: tool_id.into(),
            args: Value::Null,
            timeout_ms: None,
        }
    }

    pub fn with_args(mut self, args: Value) -> Self {
        self.args = args;
        self
    }

    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = Some(timeout_ms);
        self
    }
}

/// Per-call outcome status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallStatus {
    Ok,
    Error,
}

/// Structured error crossing IPC. `code` is the stable contract; `message` is
/// for display/logging only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: IpcErrorCode,
    pub message: String,
}

impl IpcError {
    pub fn new(code: IpcErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Result of one tool call. `output` is set iff `status == Ok`; `error` is set
/// iff `status == Error`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallResponse {
    pub id: String,
    pub tool_id: String,
    pub status: CallStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<IpcError>,
}

impl ToolCallResponse {
    pub fn ok(id: impl Into<String>, tool_id: impl Into<String>, output: Value) -> Self {
        Self {
            id: id.into(),
            tool_id: tool_id.into(),
            status: CallStatus::Ok,
            output: (!output.is_null()).then_some(output),
            error: None,
        }
    }

    pub fn error(id: impl Into<String>, tool_id: impl Into<String>, error: IpcError) -> Self {
        Self {
            id: id.into(),
            tool_id: tool_id.into(),
            status: CallStatus::Error,
            output: None,
            error: Some(error),
        }
    }

    pub fn from_core_error(
        id: impl Into<String>,
        tool_id: impl Into<String>,
        err: &crate::error::CoreError,
    ) -> Self {
        Self::error(id, tool_id, err.ipc_error())
    }

    pub fn is_ok(&self) -> bool {
        self.status == CallStatus::Ok
    }
}

/// Response of `dispatch_batch`. `results` preserves the request order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchBatchResponse {
    pub results: Vec<ToolCallResponse>,
}

impl DispatchBatchResponse {
    pub fn new(results: Vec<ToolCallResponse>) -> Self {
        Self { results }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_json_uses_camel_case_and_defaults() {
        let req: ToolCallRequest = serde_json::from_str(r#"{"id":"r1","toolId":"snowshot"}"#)
            .expect("deserialize request");
        assert_eq!(req.id, "r1");
        assert_eq!(req.tool_id, "snowshot");
        assert_eq!(req.args, Value::Null);
        assert_eq!(req.timeout_ms, None);

        let json = serde_json::to_value(&req).expect("serialize request");
        assert_eq!(json["toolId"], "snowshot");
        assert!(json.get("timeoutMs").is_none());

        let req = req
            .with_timeout_ms(1500)
            .with_args(serde_json::json!({"k": 1}));
        let json = serde_json::to_value(&req).expect("serialize request");
        assert_eq!(json["timeoutMs"], 1500);
        assert_eq!(json["args"]["k"], 1);
    }

    #[test]
    fn response_json_shapes() {
        let ok = ToolCallResponse::ok("r1", "snowshot", serde_json::json!({"text": "hi"}));
        let v = serde_json::to_value(&ok).expect("serialize ok");
        assert_eq!(v["status"], "ok");
        assert!(v.get("error").is_none());
        assert_eq!(v["output"]["text"], "hi");

        let err = ToolCallResponse::from_core_error(
            "r2",
            "filee",
            &crate::error::CoreError::UnknownTool("filee".into()),
        );
        let v = serde_json::to_value(&err).expect("serialize err");
        assert_eq!(v["status"], "error");
        assert!(v.get("output").is_none());
        assert_eq!(v["error"]["code"], "UNKNOWN_TOOL");

        let back: ToolCallResponse = serde_json::from_value(v).expect("roundtrip");
        assert_eq!(back, err);
    }

    #[test]
    fn batch_response_round_trip() {
        let batch = DispatchBatchResponse::new(vec![
            ToolCallResponse::ok("a", "t1", Value::Null),
            ToolCallResponse::error("b", "t2", IpcError::new(IpcErrorCode::Timeout, "too slow")),
        ]);
        let json = serde_json::to_string(&batch).expect("serialize batch");
        let back: DispatchBatchResponse = serde_json::from_str(&json).expect("deserialize batch");
        assert_eq!(back, batch);
    }
}

//! Typed errors and their stable mapping to IPC error codes.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Stable error codes crossing the IPC boundary.
///
/// These strings are part of the frontend/backend contract. Do not rename or
/// remove existing variants; add new ones instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IpcErrorCode {
    /// Malformed batch/request shape (empty or duplicate request id, etc.).
    InvalidRequest,
    /// Request arguments are semantically invalid.
    InvalidArgument,
    /// No tool registered for the requested id.
    UnknownTool,
    /// `tools.toml` could not be parsed as TOML or failed deserialization.
    ManifestParseError,
    /// A required manifest field is absent or empty.
    MissingField,
    /// `execution` is not one of native/cli/wasm/system-process.
    UnknownExecution,
    /// Two tools declare the same id.
    DuplicateToolId,
    /// Two tools declare the same trigger.
    DuplicateTrigger,
    /// Request exceeded its timeout.
    Timeout,
    /// Request was cancelled.
    Cancelled,
    /// Tool handler returned an error.
    HandlerFailed,
    /// Requested resource was not found.
    NotFound,
    /// Filesystem or OS I/O failure.
    IoError,
    /// Configuration path or configuration content failure.
    ConfigError,
    /// Unclassified internal failure.
    InternalError,
}

impl IpcErrorCode {
    /// All stable codes, in declaration order.
    pub const ALL: &'static [IpcErrorCode] = &[
        IpcErrorCode::InvalidRequest,
        IpcErrorCode::InvalidArgument,
        IpcErrorCode::UnknownTool,
        IpcErrorCode::ManifestParseError,
        IpcErrorCode::MissingField,
        IpcErrorCode::UnknownExecution,
        IpcErrorCode::DuplicateToolId,
        IpcErrorCode::DuplicateTrigger,
        IpcErrorCode::Timeout,
        IpcErrorCode::Cancelled,
        IpcErrorCode::HandlerFailed,
        IpcErrorCode::NotFound,
        IpcErrorCode::IoError,
        IpcErrorCode::ConfigError,
        IpcErrorCode::InternalError,
    ];

    /// Stable wire representation (SCREAMING_SNAKE_CASE).
    pub fn as_str(self) -> &'static str {
        match self {
            IpcErrorCode::InvalidRequest => "INVALID_REQUEST",
            IpcErrorCode::InvalidArgument => "INVALID_ARGUMENT",
            IpcErrorCode::UnknownTool => "UNKNOWN_TOOL",
            IpcErrorCode::ManifestParseError => "MANIFEST_PARSE_ERROR",
            IpcErrorCode::MissingField => "MISSING_FIELD",
            IpcErrorCode::UnknownExecution => "UNKNOWN_EXECUTION",
            IpcErrorCode::DuplicateToolId => "DUPLICATE_TOOL_ID",
            IpcErrorCode::DuplicateTrigger => "DUPLICATE_TRIGGER",
            IpcErrorCode::Timeout => "TIMEOUT",
            IpcErrorCode::Cancelled => "CANCELLED",
            IpcErrorCode::HandlerFailed => "HANDLER_FAILED",
            IpcErrorCode::NotFound => "NOT_FOUND",
            IpcErrorCode::IoError => "IO_ERROR",
            IpcErrorCode::ConfigError => "CONFIG_ERROR",
            IpcErrorCode::InternalError => "INTERNAL_ERROR",
        }
    }
}

/// Internal typed error for Core logic. Never leaked raw across IPC; map it
/// with [`CoreError::ipc_error`] or [`CoreError::code`].
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("manifest parse error: {0}")]
    ManifestParse(String),
    #[error("missing required field `{0}`")]
    MissingField(String),
    #[error("invalid field `{field}`: {reason}")]
    InvalidField { field: String, reason: String },
    #[error("unknown execution kind `{0}`")]
    UnknownExecution(String),
    #[error("duplicate tool id `{0}`")]
    DuplicateId(String),
    #[error("duplicate tool trigger `{0}`")]
    DuplicateTrigger(String),
    #[error("unknown tool `{0}`")]
    UnknownTool(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("request timed out: {0}")]
    Timeout(String),
    #[error("request cancelled: {0}")]
    Cancelled(String),
    #[error("handler failed: {0}")]
    HandlerFailed(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("config error: {0}")]
    Config(String),
    #[error("i/o error: {0}")]
    Io(String),
    #[error("internal error: {0}")]
    Internal(String),
}

impl CoreError {
    /// Stable IPC error code for this error.
    pub fn code(&self) -> IpcErrorCode {
        match self {
            CoreError::ManifestParse(_) => IpcErrorCode::ManifestParseError,
            CoreError::MissingField(_) => IpcErrorCode::MissingField,
            CoreError::InvalidField { .. } => IpcErrorCode::InvalidArgument,
            CoreError::UnknownExecution(_) => IpcErrorCode::UnknownExecution,
            CoreError::DuplicateId(_) => IpcErrorCode::DuplicateToolId,
            CoreError::DuplicateTrigger(_) => IpcErrorCode::DuplicateTrigger,
            CoreError::UnknownTool(_) => IpcErrorCode::UnknownTool,
            CoreError::InvalidRequest(_) => IpcErrorCode::InvalidRequest,
            CoreError::InvalidArgument(_) => IpcErrorCode::InvalidArgument,
            CoreError::Timeout(_) => IpcErrorCode::Timeout,
            CoreError::Cancelled(_) => IpcErrorCode::Cancelled,
            CoreError::HandlerFailed(_) => IpcErrorCode::HandlerFailed,
            CoreError::NotFound(_) => IpcErrorCode::NotFound,
            CoreError::Config(_) => IpcErrorCode::ConfigError,
            CoreError::Io(_) => IpcErrorCode::IoError,
            CoreError::Internal(_) => IpcErrorCode::InternalError,
        }
    }

    /// Stable IPC error DTO for this error.
    pub fn ipc_error(&self) -> crate::ipc::IpcError {
        crate::ipc::IpcError::new(self.code(), self.to_string())
    }
}

impl From<std::io::Error> for CoreError {
    fn from(err: std::io::Error) -> Self {
        CoreError::Io(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_round_trip_as_stable_strings() {
        for &code in IpcErrorCode::ALL {
            let json = serde_json::to_string(&code).expect("serialize code");
            assert_eq!(json, format!("\"{}\"", code.as_str()));
            let back: IpcErrorCode = serde_json::from_str(&json).expect("deserialize code");
            assert_eq!(back, code);
        }
        assert_eq!(IpcErrorCode::ALL.len(), 15);
    }

    #[test]
    fn core_errors_map_to_stable_codes() {
        let cases = [
            (
                CoreError::ManifestParse("x".into()),
                IpcErrorCode::ManifestParseError,
            ),
            (
                CoreError::MissingField("tools[0].id".into()),
                IpcErrorCode::MissingField,
            ),
            (
                CoreError::InvalidField {
                    field: "tools[0].id".into(),
                    reason: "empty".into(),
                },
                IpcErrorCode::InvalidArgument,
            ),
            (
                CoreError::UnknownExecution("bogus".into()),
                IpcErrorCode::UnknownExecution,
            ),
            (
                CoreError::DuplicateId("a".into()),
                IpcErrorCode::DuplicateToolId,
            ),
            (
                CoreError::DuplicateTrigger("t".into()),
                IpcErrorCode::DuplicateTrigger,
            ),
            (
                CoreError::UnknownTool("a".into()),
                IpcErrorCode::UnknownTool,
            ),
            (
                CoreError::InvalidRequest("r".into()),
                IpcErrorCode::InvalidRequest,
            ),
            (
                CoreError::InvalidArgument("a".into()),
                IpcErrorCode::InvalidArgument,
            ),
            (CoreError::Timeout("r".into()), IpcErrorCode::Timeout),
            (CoreError::Cancelled("r".into()), IpcErrorCode::Cancelled),
            (
                CoreError::HandlerFailed("x".into()),
                IpcErrorCode::HandlerFailed,
            ),
            (CoreError::NotFound("x".into()), IpcErrorCode::NotFound),
            (CoreError::Config("x".into()), IpcErrorCode::ConfigError),
            (CoreError::Io("x".into()), IpcErrorCode::IoError),
            (CoreError::Internal("x".into()), IpcErrorCode::InternalError),
        ];
        for (err, expected) in cases {
            assert_eq!(err.code(), expected, "error: {err}");
            let ipc = err.ipc_error();
            assert_eq!(ipc.code, expected);
            assert!(!ipc.message.is_empty());
        }
    }
}

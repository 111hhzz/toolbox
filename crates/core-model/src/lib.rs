//! Pure, platform-independent contracts shared by the Core runtime and the frontend.
//!
//! This crate contains no Win32, WebView2, process-spawn, or I/O side effects.

pub mod config;
pub mod error;
pub mod ipc;
pub mod manifest;

pub use config::ConfigPaths;
pub use error::{CoreError, IpcErrorCode};
pub use ipc::{CallStatus, DispatchBatchResponse, IpcError, ToolCallRequest, ToolCallResponse};
pub use manifest::{parse_tools_manifest, Capability, ExecutionKind, ToolCatalog, ToolManifest};

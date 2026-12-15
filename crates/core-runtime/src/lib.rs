//! Pure Core runtime logic: tool registry, IPC routing, and process supervision.

pub mod dispatch;
pub mod inflight;
pub mod registry;

pub use dispatch::{CancelHandle, Dispatcher, DispatcherConfig, HandlerContext, ToolHandler};
pub use inflight::{InFlightEntry, InFlightTable};
pub use registry::ToolRegistry;

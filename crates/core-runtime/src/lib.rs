//! Pure Core runtime logic: tool registry, IPC routing, and process supervision.

pub mod dispatch;
pub mod inflight;
pub mod registry;
pub mod supervisor;

pub use dispatch::{CancelHandle, Dispatcher, DispatcherConfig, HandlerContext, ToolHandler};
pub use inflight::{InFlightEntry, InFlightTable};
pub use registry::ToolRegistry;
pub use supervisor::{
    backoff_delay, KillReason, ProcessEvent, ProcessSpec, RestartStrategy, StopReason, Supervisor,
    SupervisorAction, SupervisorConfig, SupervisorInput, SupervisorState,
};

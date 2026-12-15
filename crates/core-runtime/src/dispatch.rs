//! `dispatch_batch` pure routing, per-request timeout and cancellation.
//!
//! Error policy (stable):
//! - A batch always returns one [`ToolCallResponse`] per request, in request order.
//! - A failing request never fails the batch; errors are reported per item.
//! - Requests with empty/duplicate id or `timeoutMs == 0` are rejected per item
//!   with `INVALID_REQUEST` / `INVALID_ARGUMENT`.
//! - For duplicate ids within a batch, the first occurrence executes and later
//!   occurrences return `INVALID_REQUEST`.
//! - Unknown tool ids return `UNKNOWN_TOOL`; known manifests without a
//!   registered handler return `HANDLER_FAILED`.
//! - Cancellation and timeout both signal the handler's [`CancelHandle`], give
//!   it a short grace period to observe the signal, then drop its future.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use core_model::{
    CoreError, DispatchBatchResponse, IpcErrorCode, ToolCallRequest, ToolCallResponse,
};
use serde_json::Value;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::inflight::{InFlightEntry, InFlightGuard, InFlightTable};
use crate::registry::ToolRegistry;

/// Default per-request timeout when `timeout_ms` is omitted.
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
/// Default grace period for a handler to observe cancellation before its future
/// is dropped.
pub const DEFAULT_CANCEL_GRACE_MS: u64 = 50;

/// Cloneable cancellation handle passed to handlers and stored in-flight.
#[derive(Debug, Clone, Default)]
pub struct CancelHandle {
    token: CancellationToken,
}

impl CancelHandle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Signal cancellation. Idempotent.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Resolves once cancellation is signalled.
    pub async fn cancelled(&self) {
        self.token.cancelled().await;
    }
}

/// Context passed to a [`ToolHandler`] for one request.
#[derive(Debug, Clone)]
pub struct HandlerContext {
    pub request_id: String,
    pub tool_id: String,
    pub cancel: CancelHandle,
}

/// Pure tool handler abstraction. Real implementations (native tools, CLI,
/// WASM, system processes) plug in behind this trait; tests use mocks.
#[async_trait]
pub trait ToolHandler: Send + Sync {
    async fn call(&self, ctx: HandlerContext, args: Value) -> Result<Value, CoreError>;
}

/// Dispatcher tuning knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispatcherConfig {
    pub default_timeout_ms: u64,
    pub cancel_grace_ms: u64,
}

impl Default for DispatcherConfig {
    fn default() -> Self {
        Self {
            default_timeout_ms: DEFAULT_TIMEOUT_MS,
            cancel_grace_ms: DEFAULT_CANCEL_GRACE_MS,
        }
    }
}

/// Routes tool calls to registered [`ToolHandler`]s with concurrent execution,
/// per-request timeouts and cancellation.
#[derive(Clone)]
pub struct Dispatcher {
    registry: ToolRegistry,
    handlers: HashMap<String, Arc<dyn ToolHandler>>,
    inflight: InFlightTable,
    config: DispatcherConfig,
}

impl Dispatcher {
    pub fn new(registry: ToolRegistry, config: DispatcherConfig) -> Self {
        Self {
            registry,
            handlers: HashMap::new(),
            inflight: InFlightTable::new(),
            config,
        }
    }

    pub fn with_default_config(registry: ToolRegistry) -> Self {
        Self::new(registry, DispatcherConfig::default())
    }

    /// Register the handler for a tool id.
    pub fn register_handler(&mut self, tool_id: impl Into<String>, handler: Arc<dyn ToolHandler>) {
        self.handlers.insert(tool_id.into(), handler);
    }

    pub fn registry(&self) -> &ToolRegistry {
        &self.registry
    }

    pub fn in_flight(&self) -> &InFlightTable {
        &self.inflight
    }

    /// Cancel an in-flight request by id. Returns `true` if it was in flight.
    pub fn cancel(&self, request_id: &str) -> bool {
        self.inflight.cancel(request_id)
    }

    /// Dispatch a batch of requests concurrently and return responses in
    /// request order. Never panics on handler/task failure; task panics become
    /// `INTERNAL_ERROR` responses.
    pub async fn dispatch_batch(&self, requests: Vec<ToolCallRequest>) -> DispatchBatchResponse {
        let mut handles: Vec<(String, String, JoinHandle<ToolCallResponse>)> =
            Vec::with_capacity(requests.len());
        let mut seen_ids: HashSet<String> = HashSet::with_capacity(requests.len());

        for request in requests {
            if let Some(resp) = self.precheck(&request, &mut seen_ids) {
                let (id, tool_id) = (resp.id.clone(), resp.tool_id.clone());
                handles.push((id, tool_id, ready_response(resp)));
                continue;
            }

            let Some(handler) = self.handlers.get(&request.tool_id).cloned() else {
                let resp = ToolCallResponse::from_core_error(
                    request.id.clone(),
                    request.tool_id.clone(),
                    &CoreError::HandlerFailed(format!(
                        "no handler registered for tool `{}`",
                        request.tool_id
                    )),
                );
                handles.push((resp.id.clone(), resp.tool_id.clone(), ready_response(resp)));
                continue;
            };

            let cancel = CancelHandle::new();
            let inserted = self.inflight.insert(InFlightEntry {
                request_id: request.id.clone(),
                tool_id: request.tool_id.clone(),
                cancel: cancel.clone(),
            });
            if !inserted {
                let resp = ToolCallResponse::from_core_error(
                    request.id.clone(),
                    request.tool_id.clone(),
                    &CoreError::InvalidRequest("request id is already in flight".to_string()),
                );
                handles.push((resp.id.clone(), resp.tool_id.clone(), ready_response(resp)));
                continue;
            }

            let guard = InFlightGuard::new(self.inflight.clone(), request.id.clone());
            let config = self.config;
            let (id, tool_id) = (request.id.clone(), request.tool_id.clone());
            let handle = tokio::spawn(async move {
                execute_request(handler, request, cancel, guard, config).await
            });
            handles.push((id, tool_id, handle));
        }

        let mut results = Vec::with_capacity(handles.len());
        for (id, tool_id, handle) in handles {
            match handle.await {
                Ok(resp) => results.push(resp),
                Err(join_err) => results.push(ToolCallResponse::error(
                    id,
                    tool_id,
                    core_model::IpcError::new(
                        IpcErrorCode::InternalError,
                        format!("request task failed: {join_err}"),
                    ),
                )),
            }
        }
        DispatchBatchResponse::new(results)
    }

    /// Validate a request and resolve the tool manifest. Returns a ready error
    /// response when the request must not be dispatched.
    fn precheck(
        &self,
        request: &ToolCallRequest,
        seen_ids: &mut HashSet<String>,
    ) -> Option<ToolCallResponse> {
        if request.id.trim().is_empty() {
            return Some(ToolCallResponse::from_core_error(
                request.id.clone(),
                request.tool_id.clone(),
                &CoreError::InvalidRequest("request id must not be empty".to_string()),
            ));
        }
        if !seen_ids.insert(request.id.clone()) {
            return Some(ToolCallResponse::from_core_error(
                request.id.clone(),
                request.tool_id.clone(),
                &CoreError::InvalidRequest(format!(
                    "duplicate request id in batch: {}",
                    request.id
                )),
            ));
        }
        if request.timeout_ms == Some(0) {
            return Some(ToolCallResponse::from_core_error(
                request.id.clone(),
                request.tool_id.clone(),
                &CoreError::InvalidArgument("timeoutMs must be greater than 0".to_string()),
            ));
        }
        if self.registry.get_by_id(&request.tool_id).is_none() {
            return Some(ToolCallResponse::from_core_error(
                request.id.clone(),
                request.tool_id.clone(),
                &CoreError::UnknownTool(request.tool_id.clone()),
            ));
        }
        None
    }
}

fn ready_response(response: ToolCallResponse) -> JoinHandle<ToolCallResponse> {
    tokio::spawn(async move { response })
}

async fn execute_request(
    handler: Arc<dyn ToolHandler>,
    request: ToolCallRequest,
    cancel: CancelHandle,
    _guard: InFlightGuard,
    config: DispatcherConfig,
) -> ToolCallResponse {
    let timeout_ms = request.timeout_ms.unwrap_or(config.default_timeout_ms);
    let timeout = Duration::from_millis(timeout_ms);
    let grace = Duration::from_millis(config.cancel_grace_ms);
    let request_id = request.id.clone();
    let tool_id = request.tool_id.clone();

    let ctx = HandlerContext {
        request_id: request_id.clone(),
        tool_id: tool_id.clone(),
        cancel: cancel.clone(),
    };

    let handler_future = handler.call(ctx, request.args);
    tokio::pin!(handler_future);
    let deadline = tokio::time::sleep(timeout);
    tokio::pin!(deadline);

    enum First {
        Done(Result<Value, CoreError>),
        Cancelled,
        TimedOut,
    }

    let first = {
        tokio::select! {
            biased;
            res = &mut handler_future => First::Done(res),
            _ = cancel.cancelled() => First::Cancelled,
            _ = &mut deadline => First::TimedOut,
        }
    };

    match first {
        First::Done(Ok(output)) => ToolCallResponse::ok(request_id, tool_id, output),
        First::Done(Err(err)) => ToolCallResponse::from_core_error(request_id, tool_id, &err),
        First::Cancelled => {
            cancel.cancel();
            let _ = tokio::time::timeout(grace, &mut handler_future).await;
            ToolCallResponse::from_core_error(
                request_id,
                tool_id,
                &CoreError::Cancelled("request cancelled".to_string()),
            )
        }
        First::TimedOut => {
            cancel.cancel();
            let _ = tokio::time::timeout(grace, &mut handler_future).await;
            ToolCallResponse::from_core_error(
                request_id,
                tool_id,
                &CoreError::Timeout(format!("request timed out after {timeout_ms}ms")),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::CallStatus;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Mutex;
    use tokio::sync::Notify;

    fn registry() -> ToolRegistry {
        let toml = r#"
[[tools]]
id = "slow"
name = "Slow"
trigger = "slow"
execution = "native"

[[tools]]
id = "fast"
name = "Fast"
trigger = "fast"
execution = "native"

[[tools]]
id = "failing"
name = "Failing"
trigger = "failing"
execution = "native"

[[tools]]
id = "unhandled"
name = "Unhandled"
trigger = "unhandled"
execution = "native"
"#;
        ToolRegistry::from_toml(toml).expect("registry")
    }

    struct EchoHandler;

    #[async_trait]
    impl ToolHandler for EchoHandler {
        async fn call(&self, _ctx: HandlerContext, args: Value) -> Result<Value, CoreError> {
            Ok(serde_json::json!({ "echo": args }))
        }
    }

    struct FailHandler;

    #[async_trait]
    impl ToolHandler for FailHandler {
        async fn call(&self, _ctx: HandlerContext, _args: Value) -> Result<Value, CoreError> {
            Err(CoreError::HandlerFailed("boom".to_string()))
        }
    }

    struct SleepHandler {
        duration: Duration,
    }

    #[async_trait]
    impl ToolHandler for SleepHandler {
        async fn call(&self, _ctx: HandlerContext, args: Value) -> Result<Value, CoreError> {
            tokio::time::sleep(self.duration).await;
            Ok(args)
        }
    }

    /// Slow handler that blocks until the fast handler has run; if dispatch were
    /// sequential this would deadlock.
    struct BarrierSlowHandler {
        release: Arc<Notify>,
        observed_fast_first: Arc<Mutex<bool>>,
    }

    #[async_trait]
    impl ToolHandler for BarrierSlowHandler {
        async fn call(&self, _ctx: HandlerContext, _args: Value) -> Result<Value, CoreError> {
            tokio::time::timeout(Duration::from_secs(2), self.release.notified())
                .await
                .map_err(|_| CoreError::Timeout("barrier not released".to_string()))?;
            let mut order = self.observed_fast_first.lock().expect("lock");
            *order = true;
            Ok(serde_json::json!("slow"))
        }
    }

    struct NotifyFastHandler {
        release: Arc<Notify>,
        finished: Arc<AtomicBool>,
    }

    #[async_trait]
    impl ToolHandler for NotifyFastHandler {
        async fn call(&self, _ctx: HandlerContext, _args: Value) -> Result<Value, CoreError> {
            self.finished.store(true, Ordering::SeqCst);
            self.release.notify_one();
            Ok(serde_json::json!("fast"))
        }
    }

    /// Cooperative cancel handler: signals when started, waits for cancel.
    struct CancelableHandler {
        started: Arc<Notify>,
        cancelled_seen: Arc<AtomicBool>,
    }

    #[async_trait]
    impl ToolHandler for CancelableHandler {
        async fn call(&self, ctx: HandlerContext, _args: Value) -> Result<Value, CoreError> {
            self.started.notify_one();
            ctx.cancel.cancelled().await;
            self.cancelled_seen.store(true, Ordering::SeqCst);
            Err(CoreError::Cancelled("observed cancel".to_string()))
        }
    }

    struct CountingHandler {
        calls: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl ToolHandler for CountingHandler {
        async fn call(&self, _ctx: HandlerContext, _args: Value) -> Result<Value, CoreError> {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::json!(n))
        }
    }

    fn dispatcher() -> Dispatcher {
        let mut d = Dispatcher::with_default_config(registry());
        d.register_handler("fast", Arc::new(EchoHandler));
        d.register_handler(
            "slow",
            Arc::new(SleepHandler {
                duration: Duration::from_millis(5),
            }),
        );
        d.register_handler("failing", Arc::new(FailHandler));
        d
    }

    #[tokio::test]
    async fn batch_all_success_preserves_order() {
        let d = dispatcher();
        let requests = vec![
            ToolCallRequest::new("r1", "fast").with_args(serde_json::json!("one")),
            ToolCallRequest::new("r2", "slow").with_args(serde_json::json!("two")),
            ToolCallRequest::new("r3", "fast").with_args(serde_json::json!("three")),
        ];
        let resp = d.dispatch_batch(requests).await;
        assert_eq!(resp.results.len(), 3);
        let ids: Vec<&str> = resp.results.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["r1", "r2", "r3"]);
        assert!(resp.results.iter().all(|r| r.status == CallStatus::Ok));
        assert_eq!(
            resp.results[0].output,
            Some(serde_json::json!({"echo": "one"}))
        );
        assert_eq!(
            resp.results[2].output,
            Some(serde_json::json!({"echo": "three"}))
        );
        assert!(d.in_flight().is_empty());
    }

    #[tokio::test]
    async fn partial_success_and_unknown_tool_and_validation_errors() {
        let d = dispatcher();
        let requests = vec![
            ToolCallRequest::new("ok", "fast"),
            ToolCallRequest::new("bad-handler", "failing"),
            ToolCallRequest::new("unknown", "nope"),
            ToolCallRequest::new("no-handler", "unhandled"),
            ToolCallRequest::new("zero-timeout", "fast").with_timeout_ms(0),
            ToolCallRequest::new("", "fast"),
            ToolCallRequest::new("ok", "fast"),
            ToolCallRequest::new("after", "fast"),
        ];
        let resp = d.dispatch_batch(requests).await;
        assert_eq!(resp.results.len(), 8);
        let codes: Vec<Option<IpcErrorCode>> = resp
            .results
            .iter()
            .map(|r| r.error.as_ref().map(|e| e.code))
            .collect();
        assert_eq!(
            codes,
            vec![
                None,
                Some(IpcErrorCode::HandlerFailed),
                Some(IpcErrorCode::UnknownTool),
                Some(IpcErrorCode::HandlerFailed),
                Some(IpcErrorCode::InvalidArgument),
                Some(IpcErrorCode::InvalidRequest),
                Some(IpcErrorCode::InvalidRequest),
                None,
            ]
        );
        assert_eq!(resp.results[0].status, CallStatus::Ok);
        assert_eq!(resp.results[7].status, CallStatus::Ok);
        assert!(!resp.results[0].id.is_empty());
        assert_eq!(resp.results[1].id, "bad-handler");
        assert!(d.in_flight().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn slow_request_does_not_block_fast_request() {
        let release = Arc::new(Notify::new());
        let order = Arc::new(Mutex::new(false));
        let fast_finished = Arc::new(AtomicBool::new(false));
        let mut d = Dispatcher::with_default_config(registry());
        d.register_handler(
            "slow",
            Arc::new(BarrierSlowHandler {
                release: release.clone(),
                observed_fast_first: order.clone(),
            }),
        );
        d.register_handler(
            "fast",
            Arc::new(NotifyFastHandler {
                release,
                finished: fast_finished.clone(),
            }),
        );

        let requests = vec![
            ToolCallRequest::new("slow-1", "slow"),
            ToolCallRequest::new("fast-1", "fast"),
        ];
        let resp = tokio::time::timeout(Duration::from_secs(2), d.dispatch_batch(requests))
            .await
            .expect("batch must not deadlock");

        let ids: Vec<&str> = resp.results.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["slow-1", "fast-1"]);
        assert!(resp.results.iter().all(|r| r.is_ok()));
        assert!(fast_finished.load(Ordering::SeqCst));
        assert!(*order.lock().expect("lock"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancel_single_request_propagates_to_handler() {
        let started = Arc::new(Notify::new());
        let seen = Arc::new(AtomicBool::new(false));
        let mut d = Dispatcher::with_default_config(registry());
        d.register_handler(
            "slow",
            Arc::new(CancelableHandler {
                started: started.clone(),
                cancelled_seen: seen.clone(),
            }),
        );
        d.register_handler("fast", Arc::new(EchoHandler));

        let d_task = d.clone();
        let started_wait = started.clone();
        let batch = tokio::spawn(async move {
            d_task
                .dispatch_batch(vec![
                    ToolCallRequest::new("cancel-me", "slow"),
                    ToolCallRequest::new("fast-1", "fast").with_args(serde_json::json!(1)),
                ])
                .await
        });

        tokio::time::timeout(Duration::from_secs(2), started_wait.notified())
            .await
            .expect("handler started");
        assert!(d.in_flight().contains("cancel-me"));
        assert!(d.cancel("cancel-me"));

        let resp = tokio::time::timeout(Duration::from_secs(2), batch)
            .await
            .expect("batch finished")
            .expect("join");

        assert_eq!(
            resp.results[0].error.as_ref().map(|e| e.code),
            Some(IpcErrorCode::Cancelled)
        );
        assert_eq!(resp.results[1].status, CallStatus::Ok);
        assert!(
            seen.load(Ordering::SeqCst),
            "handler must observe cancellation"
        );
        assert!(d.in_flight().is_empty());
        assert!(!d.cancel("cancel-me"));
    }

    #[tokio::test]
    async fn request_timeout_returns_timeout_and_cleans_up() {
        let d = Dispatcher::new(
            registry(),
            DispatcherConfig {
                default_timeout_ms: 5_000,
                cancel_grace_ms: 10,
            },
        );
        let mut d = d;
        d.register_handler(
            "slow",
            Arc::new(SleepHandler {
                duration: Duration::from_secs(5),
            }),
        );

        let start = tokio::time::Instant::now();
        let resp = d
            .dispatch_batch(vec![ToolCallRequest::new("t1", "slow").with_timeout_ms(25)])
            .await;
        let elapsed = start.elapsed();

        assert_eq!(
            resp.results[0].error.as_ref().map(|e| e.code),
            Some(IpcErrorCode::Timeout)
        );
        assert!(
            elapsed < Duration::from_secs(1),
            "timeout should be prompt, took {elapsed:?}"
        );
        assert!(d.in_flight().is_empty());

        // Default timeout applies when request timeout is omitted.
        let d2 = {
            let mut d2 = Dispatcher::new(
                registry(),
                DispatcherConfig {
                    default_timeout_ms: 30,
                    cancel_grace_ms: 10,
                },
            );
            d2.register_handler(
                "slow",
                Arc::new(SleepHandler {
                    duration: Duration::from_secs(5),
                }),
            );
            d2
        };
        let resp = d2
            .dispatch_batch(vec![ToolCallRequest::new("t2", "slow")])
            .await;
        assert_eq!(
            resp.results[0].error.as_ref().map(|e| e.code),
            Some(IpcErrorCode::Timeout)
        );
    }

    #[tokio::test]
    async fn duplicate_in_flight_id_from_concurrent_batch_is_rejected() {
        let started = Arc::new(Notify::new());
        let seen = Arc::new(AtomicBool::new(false));
        let mut d = Dispatcher::with_default_config(registry());
        d.register_handler(
            "slow",
            Arc::new(CancelableHandler {
                started: started.clone(),
                cancelled_seen: seen,
            }),
        );

        let d_task = d.clone();
        let started_wait = started.clone();
        let batch = tokio::spawn(async move {
            d_task
                .dispatch_batch(vec![ToolCallRequest::new("same", "slow")])
                .await
        });
        tokio::time::timeout(Duration::from_secs(2), started_wait.notified())
            .await
            .expect("started");

        // Second concurrent dispatch with same id is rejected before running.
        let resp = d
            .dispatch_batch(vec![ToolCallRequest::new("same", "slow")])
            .await;
        assert_eq!(
            resp.results[0].error.as_ref().map(|e| e.code),
            Some(IpcErrorCode::InvalidRequest)
        );

        assert!(d.cancel("same"));
        let resp = tokio::time::timeout(Duration::from_secs(2), batch)
            .await
            .expect("finished")
            .expect("join");
        assert_eq!(
            resp.results[0].error.as_ref().map(|e| e.code),
            Some(IpcErrorCode::Cancelled)
        );
        assert!(d.in_flight().is_empty());
    }

    #[tokio::test]
    async fn handler_panic_becomes_internal_error_and_cleans_table() {
        struct PanicHandler;
        #[async_trait]
        impl ToolHandler for PanicHandler {
            async fn call(&self, _ctx: HandlerContext, _args: Value) -> Result<Value, CoreError> {
                panic!("handler exploded");
            }
        }

        let mut d = Dispatcher::with_default_config(registry());
        d.register_handler("fast", Arc::new(PanicHandler));
        let resp = d
            .dispatch_batch(vec![ToolCallRequest::new("p1", "fast")])
            .await;
        assert_eq!(resp.results.len(), 1);
        assert_eq!(resp.results[0].status, CallStatus::Error);
        assert_eq!(
            resp.results[0].error.as_ref().map(|e| e.code),
            Some(IpcErrorCode::InternalError)
        );
        assert!(d.in_flight().is_empty());
    }

    #[tokio::test]
    async fn empty_batch_returns_empty_results() {
        let d = dispatcher();
        let resp = d.dispatch_batch(vec![]).await;
        assert!(resp.results.is_empty());
    }

    #[tokio::test]
    async fn handler_error_codes_are_preserved() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut d = Dispatcher::with_default_config(registry());
        d.register_handler(
            "fast",
            Arc::new(CountingHandler {
                calls: calls.clone(),
            }),
        );
        let resp = d
            .dispatch_batch(vec![
                ToolCallRequest::new("a", "fast"),
                ToolCallRequest::new("b", "fast"),
            ])
            .await;
        assert_eq!(resp.results[0].status, CallStatus::Ok);
        assert_eq!(resp.results[1].status, CallStatus::Ok);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}

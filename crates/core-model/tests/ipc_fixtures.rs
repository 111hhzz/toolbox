//! Fixture-driven tests for IPC DTO wire shapes.
//!
//! These fixtures encode exactly what the frontend sends/receives:
//! - `ipc.batch.json`: `dispatch_batch { requests }` payload
//! - `ipc.cancel.json`: `cancel_request { requestId }` command payload
//! - `ipc.responses.json`: `ok` / `error` / `batch` response bodies
//!
//! No routing, timeout or cancellation behaviour is exercised here; those live
//! in `core-runtime`.

use core_model::{
    CallStatus, DispatchBatchResponse, IpcError, IpcErrorCode, ToolCallRequest, ToolCallResponse,
};
use serde_json::Value;

fn fixture(name: &str) -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    let raw = std::fs::read_to_string(format!("{path}{name}"))
        .unwrap_or_else(|err| panic!("read fixture {name}: {err}"));
    serde_json::from_str(&raw).unwrap_or_else(|err| panic!("parse fixture {name}: {err}"))
}

#[test]
fn batch_fixture_deserializes_into_requests() {
    let doc = fixture("ipc.batch.json");
    let requests: Vec<ToolCallRequest> =
        serde_json::from_value(doc["requests"].clone()).expect("deserialize requests");

    assert_eq!(requests.len(), 4);
    let ids: Vec<&str> = requests.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["r1", "r2", "r3", "r4"]);

    assert_eq!(requests[0].tool_id, "snowshot");
    assert_eq!(requests[0].args["region"][3], 480);
    assert_eq!(requests[0].timeout_ms, None);

    assert_eq!(requests[1].timeout_ms, Some(15_000));
    assert_eq!(requests[1].args["to"], "b.jpg");

    // Explicit JSON null collapses to the documented `Value::Null` default.
    assert_eq!(requests[2].args, Value::Null);
    assert_eq!(requests[3].args, Value::Null);
    assert_eq!(requests[3].timeout_ms, None);
}

#[test]
fn batch_fixture_round_trips_through_camel_case_json() {
    let doc = fixture("ipc.batch.json");
    let requests: Vec<ToolCallRequest> =
        serde_json::from_value(doc["requests"].clone()).expect("deserialize requests");

    for request in &requests {
        let json = serde_json::to_value(request).expect("serialize request");
        assert!(json.get("toolId").is_some(), "toolId must be camelCase");
        assert!(json.get("tool_id").is_none(), "snake_case must not leak");
        if request.timeout_ms.is_none() {
            assert!(json.get("timeoutMs").is_none());
        }
        let back: ToolCallRequest = serde_json::from_value(json).expect("roundtrip");
        assert_eq!(&back, request);
    }
}

#[test]
fn cancel_fixture_targets_one_request_in_the_batch() {
    let doc = fixture("ipc.cancel.json");
    assert_eq!(doc["command"], "cancel_request");

    let cancel_id = doc["requestId"].as_str().expect("requestId");
    assert!(!cancel_id.is_empty());

    let requests: Vec<ToolCallRequest> =
        serde_json::from_value(doc["batch"]["requests"].clone()).expect("deserialize requests");
    assert_eq!(requests.len(), 2);
    let targeted: Vec<&ToolCallRequest> = requests.iter().filter(|r| r.id == cancel_id).collect();
    assert_eq!(
        targeted.len(),
        1,
        "cancel id must match exactly one request"
    );
    assert_eq!(targeted[0].tool_id, "snowshot");
    assert_eq!(targeted[0].timeout_ms, Some(60_000));
    assert_eq!(requests[1].id, "quick-1");
}

#[test]
fn response_fixtures_match_dto_shapes() {
    let doc = fixture("ipc.responses.json");

    let ok: ToolCallResponse = serde_json::from_value(doc["ok"].clone()).expect("ok response");
    assert_eq!(ok.status, CallStatus::Ok);
    assert!(ok.is_ok());
    assert_eq!(
        ok.output.as_ref().and_then(|o| o.get("text")),
        Some(&Value::from("hello"))
    );
    assert!(ok.error.is_none());

    let err: ToolCallResponse =
        serde_json::from_value(doc["error"].clone()).expect("error response");
    assert_eq!(err.status, CallStatus::Error);
    assert!(!err.is_ok());
    assert!(err.output.is_none());
    assert_eq!(
        err.error.as_ref().map(|e| e.code),
        Some(IpcErrorCode::UnknownTool)
    );

    let batch: DispatchBatchResponse =
        serde_json::from_value(doc["batch"].clone()).expect("batch response");
    assert_eq!(batch.results.len(), 2);
    assert_eq!(batch.results[0].status, CallStatus::Ok);
    assert_eq!(
        batch.results[1].error.as_ref().map(|e| e.code),
        Some(IpcErrorCode::Timeout)
    );
}

#[test]
fn response_fixtures_reserialize_identically() {
    let doc = fixture("ipc.responses.json");

    let ok: ToolCallResponse = serde_json::from_value(doc["ok"].clone()).expect("ok response");
    assert_eq!(serde_json::to_value(&ok).expect("serialize"), doc["ok"]);

    let err: ToolCallResponse =
        serde_json::from_value(doc["error"].clone()).expect("error response");
    assert_eq!(serde_json::to_value(&err).expect("serialize"), doc["error"]);

    let batch: DispatchBatchResponse =
        serde_json::from_value(doc["batch"].clone()).expect("batch response");
    assert_eq!(
        serde_json::to_value(&batch).expect("serialize"),
        doc["batch"]
    );
}

#[test]
fn constructors_produce_the_same_wire_shape_as_the_fixture() {
    let doc = fixture("ipc.responses.json");

    let err = ToolCallResponse::error(
        "r2",
        "filee",
        IpcError::new(IpcErrorCode::UnknownTool, "unknown tool `filee`"),
    );
    assert_eq!(serde_json::to_value(&err).expect("serialize"), doc["error"]);

    let batch = DispatchBatchResponse::new(vec![
        ToolCallResponse::ok("a", "t1", Value::Null),
        ToolCallResponse::error("b", "t2", IpcError::new(IpcErrorCode::Timeout, "too slow")),
    ]);
    assert_eq!(
        serde_json::to_value(&batch).expect("serialize"),
        doc["batch"]
    );
}

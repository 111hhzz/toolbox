//! Fixture-driven tests for `tools.toml` parsing.
//!
//! Fixtures live in `tests/fixtures/`. These tests only exercise the public
//! `core-model` API; type definitions and serde fields are not touched.

use core_model::{parse_tools_manifest, Capability, CoreError, ExecutionKind, IpcErrorCode};

fn fixture(name: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read_to_string(format!("{path}{name}"))
        .unwrap_or_else(|err| panic!("read fixture {name}: {err}"))
}

fn error_code(input: &str) -> IpcErrorCode {
    parse_tools_manifest(input)
        .expect_err("fixture must fail to parse")
        .code()
}

#[test]
fn valid_fixture_parses_all_execution_kinds() {
    let catalog = parse_tools_manifest(&fixture("tools.valid.toml")).expect("valid fixture");
    assert_eq!(catalog.tools.len(), 4);

    let ids: Vec<&str> = catalog.tools.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["snowshot", "filee", "example-cli", "example-wasm"]);

    let executions: Vec<ExecutionKind> = catalog.tools.iter().map(|t| t.execution).collect();
    assert_eq!(
        executions,
        [
            ExecutionKind::Native,
            ExecutionKind::SystemProcess,
            ExecutionKind::Cli,
            ExecutionKind::Wasm,
        ]
    );

    assert_eq!(catalog.tools[0].description, "框选截图与 OCR");
    assert_eq!(catalog.tools[0].capabilities.len(), 3);
    assert!(catalog.tools[3].capabilities.contains(&Capability::Network));
    for tool in &catalog.tools {
        tool.validate().expect("fixture manifests must validate");
    }
}

#[test]
fn minimal_fixture_uses_defaults_for_optional_fields() {
    let catalog = parse_tools_manifest(&fixture("tools.minimal.toml")).expect("minimal fixture");
    assert_eq!(catalog.tools.len(), 1);
    let tool = &catalog.tools[0];
    assert_eq!(tool.id, "bare");
    assert_eq!(tool.description, "");
    assert!(tool.capabilities.is_empty());
}

#[test]
fn missing_field_fixture_reports_path_and_code() {
    let input = fixture("tools.missing-field.toml");
    assert_eq!(
        parse_tools_manifest(&input).unwrap_err(),
        CoreError::MissingField("tools[1].execution".to_string())
    );
    assert_eq!(error_code(&input), IpcErrorCode::MissingField);

    assert_eq!(
        parse_tools_manifest(&fixture("tools.missing-id.toml")).unwrap_err(),
        CoreError::MissingField("tools[0].id".to_string())
    );
}

#[test]
fn duplicate_id_fixture_is_rejected() {
    let input = fixture("tools.duplicate-id.toml");
    assert_eq!(
        parse_tools_manifest(&input).unwrap_err(),
        CoreError::DuplicateId("dup".to_string())
    );
    assert_eq!(error_code(&input), IpcErrorCode::DuplicateToolId);
}

#[test]
fn duplicate_trigger_fixture_is_accepted_by_manifest_parser() {
    // `parse_tools_manifest` validates ids only; duplicate triggers are a
    // registry-level concern. This test documents that boundary.
    let catalog = parse_tools_manifest(&fixture("tools.duplicate-trigger.toml"))
        .expect("duplicate triggers are not a manifest-level error");
    assert_eq!(catalog.tools.len(), 2);
    assert_eq!(
        catalog.tools[0].trigger_key(),
        catalog.tools[1].trigger_key()
    );
}

#[test]
fn unknown_execution_fixture_is_rejected() {
    let input = fixture("tools.unknown-execution.toml");
    assert_eq!(
        parse_tools_manifest(&input).unwrap_err(),
        CoreError::UnknownExecution("docker".to_string())
    );
    assert_eq!(error_code(&input), IpcErrorCode::UnknownExecution);
}

#[test]
fn malformed_fixture_is_parse_error() {
    let input = fixture("tools.malformed.toml");
    assert!(matches!(
        parse_tools_manifest(&input).unwrap_err(),
        CoreError::ManifestParse(_)
    ));
    assert_eq!(error_code(&input), IpcErrorCode::ManifestParseError);
}

#[test]
fn invalid_field_fixture_is_rejected() {
    let input = fixture("tools.invalid-field.toml");
    match parse_tools_manifest(&input).unwrap_err() {
        CoreError::InvalidField { field, .. } => assert_eq!(field, "tools[0].id"),
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(error_code(&input), IpcErrorCode::InvalidArgument);
}

#[test]
fn unknown_capability_fixture_is_parse_error() {
    let input = fixture("tools.unknown-capability.toml");
    assert!(matches!(
        parse_tools_manifest(&input).unwrap_err(),
        CoreError::ManifestParse(_)
    ));
}

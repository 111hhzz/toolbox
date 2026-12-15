//! Tool manifest types and `tools.toml` parsing.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

const MAX_ID_LEN: usize = 64;

/// How a tool is executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutionKind {
    Native,
    Cli,
    Wasm,
    SystemProcess,
}

impl ExecutionKind {
    pub const ALL: &'static [ExecutionKind] = &[
        ExecutionKind::Native,
        ExecutionKind::Cli,
        ExecutionKind::Wasm,
        ExecutionKind::SystemProcess,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ExecutionKind::Native => "native",
            ExecutionKind::Cli => "cli",
            ExecutionKind::Wasm => "wasm",
            ExecutionKind::SystemProcess => "system-process",
        }
    }
}

impl fmt::Display for ExecutionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ExecutionKind {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "native" => Ok(ExecutionKind::Native),
            "cli" => Ok(ExecutionKind::Cli),
            "wasm" => Ok(ExecutionKind::Wasm),
            "system-process" => Ok(ExecutionKind::SystemProcess),
            other => Err(CoreError::UnknownExecution(other.to_string())),
        }
    }
}

/// Capabilities a tool may request. The host decides whether to grant them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    FileRead,
    FileWrite,
    ProcessExec,
    ClipboardRead,
    ClipboardWrite,
    Network,
    ScreenCapture,
}

/// A single tool declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub trigger: String,
    pub execution: ExecutionKind,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

impl ToolManifest {
    /// Validate id/name/trigger and reject duplicate capabilities.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.id.is_empty() {
            return Err(CoreError::InvalidField {
                field: "id".to_string(),
                reason: "must not be empty".to_string(),
            });
        }
        if self.id.len() > MAX_ID_LEN {
            return Err(CoreError::InvalidField {
                field: "id".to_string(),
                reason: format!("must be at most {MAX_ID_LEN} characters"),
            });
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(CoreError::InvalidField {
                field: "id".to_string(),
                reason: "only ASCII letters, digits, '-', '_' and '.' are allowed".to_string(),
            });
        }
        if self.name.trim().is_empty() {
            return Err(CoreError::InvalidField {
                field: "name".to_string(),
                reason: "must not be empty".to_string(),
            });
        }
        if self.trigger.trim().is_empty() || self.trigger.chars().any(char::is_whitespace) {
            return Err(CoreError::InvalidField {
                field: "trigger".to_string(),
                reason: "must be non-empty and contain no whitespace".to_string(),
            });
        }
        Ok(())
    }

    /// Normalized trigger key used for lookup.
    pub fn trigger_key(&self) -> String {
        normalize_trigger(&self.trigger)
    }
}

/// Normalize a trigger for case-insensitive lookup.
pub fn normalize_trigger(trigger: &str) -> String {
    trigger.trim().to_ascii_lowercase()
}

/// All tool declarations parsed from `tools.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolCatalog {
    pub tools: Vec<ToolManifest>,
}

impl ToolCatalog {
    /// Parse and validate a `tools.toml` document.
    pub fn parse(input: &str) -> Result<Self, CoreError> {
        parse_tools_manifest(input)
    }
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    tools: Option<Vec<RawTool>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTool {
    id: Option<String>,
    name: Option<String>,
    description: Option<String>,
    trigger: Option<String>,
    execution: Option<String>,
    capabilities: Option<Vec<Capability>>,
}

/// Parse and validate a `tools.toml` document into a [`ToolCatalog`].
///
/// Errors:
/// - [`CoreError::ManifestParse`] for malformed TOML or wrong field types
/// - [`CoreError::MissingField`] for absent required fields
/// - [`CoreError::UnknownExecution`] for unknown `execution` values
/// - [`CoreError::DuplicateId`] for duplicate `id`
/// - [`CoreError::InvalidField`] for empty/malformed field values
pub fn parse_tools_manifest(input: &str) -> Result<ToolCatalog, CoreError> {
    let raw: RawCatalog =
        toml::from_str(input).map_err(|e| CoreError::ManifestParse(e.to_string()))?;

    let raw_tools = raw
        .tools
        .ok_or_else(|| CoreError::MissingField("tools".to_string()))?;

    let mut tools = Vec::with_capacity(raw_tools.len());
    let mut seen_ids = std::collections::HashSet::with_capacity(raw_tools.len());

    for (index, raw_tool) in raw_tools.into_iter().enumerate() {
        let path = |field: &str| format!("tools[{index}].{field}");

        let id = require_field(raw_tool.id, &path("id"))?;
        let name = require_field(raw_tool.name, &path("name"))?;
        let trigger = require_field(raw_tool.trigger, &path("trigger"))?;
        let execution_raw = require_field(raw_tool.execution, &path("execution"))?;
        let execution = ExecutionKind::from_str(&execution_raw)?;

        let manifest = ToolManifest {
            id,
            name,
            description: raw_tool.description.unwrap_or_default(),
            trigger,
            execution,
            capabilities: raw_tool.capabilities.unwrap_or_default(),
        };
        manifest.validate().map_err(|err| match err {
            CoreError::InvalidField { field, reason } => CoreError::InvalidField {
                field: path(&field),
                reason,
            },
            other => other,
        })?;

        if !seen_ids.insert(manifest.id.clone()) {
            return Err(CoreError::DuplicateId(manifest.id));
        }
        tools.push(manifest);
    }

    Ok(ToolCatalog { tools })
}

fn require_field(value: Option<String>, path: &str) -> Result<String, CoreError> {
    match value {
        Some(v) if !v.trim().is_empty() => Ok(v),
        Some(_) => Err(CoreError::MissingField(path.to_string())),
        None => Err(CoreError::MissingField(path.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_execution_kinds_and_capabilities() {
        let input = r#"
[[tools]]
id = "a"
name = "A"
description = "native tool"
trigger = "a"
execution = "native"
capabilities = ["screen-capture", "clipboard-write"]

[[tools]]
id = "b"
name = "B"
trigger = "b"
execution = "cli"

[[tools]]
id = "c"
name = "C"
trigger = "c"
execution = "wasm"
capabilities = ["network"]

[[tools]]
id = "d"
name = "D"
trigger = "d"
execution = "system-process"
capabilities = ["file-read", "file-write", "process-exec", "clipboard-read"]
"#;
        let catalog = parse_tools_manifest(input).expect("parse");
        assert_eq!(catalog.tools.len(), 4);
        assert_eq!(catalog.tools[0].execution, ExecutionKind::Native);
        assert_eq!(catalog.tools[0].description, "native tool");
        assert_eq!(
            catalog.tools[0].capabilities,
            vec![Capability::ScreenCapture, Capability::ClipboardWrite]
        );
        assert_eq!(catalog.tools[1].execution, ExecutionKind::Cli);
        assert_eq!(catalog.tools[1].description, "");
        assert!(catalog.tools[1].capabilities.is_empty());
        assert_eq!(catalog.tools[2].execution, ExecutionKind::Wasm);
        assert_eq!(catalog.tools[3].execution, ExecutionKind::SystemProcess);
    }

    #[test]
    fn missing_field_is_reported_with_path() {
        let missing_execution = r#"
[[tools]]
id = "a"
name = "A"
trigger = "a"
"#;
        assert_eq!(
            parse_tools_manifest(missing_execution).unwrap_err(),
            CoreError::MissingField("tools[0].execution".to_string())
        );

        let missing_id = r#"
[[tools]]
name = "A"
trigger = "a"
execution = "native"
"#;
        assert_eq!(
            parse_tools_manifest(missing_id).unwrap_err(),
            CoreError::MissingField("tools[0].id".to_string())
        );

        let empty_trigger = r#"
[[tools]]
id = "a"
name = "A"
trigger = "   "
execution = "native"
"#;
        assert_eq!(
            parse_tools_manifest(empty_trigger).unwrap_err(),
            CoreError::MissingField("tools[0].trigger".to_string())
        );

        assert_eq!(
            parse_tools_manifest("").unwrap_err(),
            CoreError::MissingField("tools".to_string())
        );
    }

    #[test]
    fn unknown_execution_is_rejected() {
        let input = r#"
[[tools]]
id = "a"
name = "A"
trigger = "a"
execution = "docker"
"#;
        assert_eq!(
            parse_tools_manifest(input).unwrap_err(),
            CoreError::UnknownExecution("docker".to_string())
        );
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let input = r#"
[[tools]]
id = "dup"
name = "A"
trigger = "a"
execution = "native"

[[tools]]
id = "dup"
name = "B"
trigger = "b"
execution = "cli"
"#;
        assert_eq!(
            parse_tools_manifest(input).unwrap_err(),
            CoreError::DuplicateId("dup".to_string())
        );
    }

    #[test]
    fn invalid_field_values_are_rejected() {
        let bad_id = r#"
[[tools]]
id = "bad id!"
name = "A"
trigger = "a"
execution = "native"
"#;
        match parse_tools_manifest(bad_id).unwrap_err() {
            CoreError::InvalidField { field, .. } => assert_eq!(field, "tools[0].id"),
            other => panic!("unexpected error: {other}"),
        }

        let bad_trigger = r#"
[[tools]]
id = "a"
name = "A"
trigger = "has space"
execution = "native"
"#;
        match parse_tools_manifest(bad_trigger).unwrap_err() {
            CoreError::InvalidField { field, .. } => assert_eq!(field, "tools[0].trigger"),
            other => panic!("unexpected error: {other}"),
        }

        let bad_capability = r#"
[[tools]]
id = "a"
name = "A"
trigger = "a"
execution = "native"
capabilities = ["root-access"]
"#;
        assert!(matches!(
            parse_tools_manifest(bad_capability).unwrap_err(),
            CoreError::ManifestParse(_)
        ));
    }

    #[test]
    fn malformed_toml_is_parse_error() {
        assert!(matches!(
            parse_tools_manifest("[[tools]\nid = ").unwrap_err(),
            CoreError::ManifestParse(_)
        ));
    }

    #[test]
    fn sample_tools_toml_is_valid() {
        let sample = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools.toml"));
        let catalog = parse_tools_manifest(sample).expect("sample tools.toml must parse");
        let ids: Vec<&str> = catalog.tools.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["snowshot", "filee", "example-cli", "example-wasm"]
        );
        assert_eq!(catalog.tools[0].execution, ExecutionKind::Native);
        assert_eq!(catalog.tools[1].execution, ExecutionKind::SystemProcess);
        assert_eq!(catalog.tools[2].execution, ExecutionKind::Cli);
        assert_eq!(catalog.tools[3].execution, ExecutionKind::Wasm);
    }

    #[test]
    fn manifest_serializes_to_camel_case() {
        let manifest = ToolManifest {
            id: "x".into(),
            name: "X".into(),
            description: "d".into(),
            trigger: "x".into(),
            execution: ExecutionKind::SystemProcess,
            capabilities: vec![Capability::FileRead],
        };
        let json = serde_json::to_value(&manifest).expect("serialize");
        assert_eq!(json["execution"], "system-process");
        assert_eq!(json["capabilities"][0], "file-read");
    }
}

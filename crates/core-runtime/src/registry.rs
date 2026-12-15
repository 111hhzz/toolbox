//! Tool Registry: lookup manifests by id or trigger.

use std::collections::HashMap;

use core_model::manifest::normalize_trigger;
use core_model::{CoreError, ToolCatalog, ToolManifest};

/// Immutable-after-build lookup table over validated tool manifests.
#[derive(Debug, Clone, Default)]
pub struct ToolRegistry {
    by_id: HashMap<String, ToolManifest>,
    by_trigger: HashMap<String, String>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse `tools.toml` and build a registry from it.
    pub fn from_toml(input: &str) -> Result<Self, CoreError> {
        let catalog = ToolCatalog::parse(input)?;
        Self::from_catalog(catalog)
    }

    /// Build a registry from an already-parsed catalog.
    pub fn from_catalog(catalog: ToolCatalog) -> Result<Self, CoreError> {
        let mut registry = Self::new();
        for manifest in catalog.tools {
            registry.register(manifest)?;
        }
        Ok(registry)
    }

    /// Register one tool, rejecting invalid manifests and duplicate id/trigger.
    pub fn register(&mut self, manifest: ToolManifest) -> Result<(), CoreError> {
        manifest.validate()?;
        if self.by_id.contains_key(&manifest.id) {
            return Err(CoreError::DuplicateId(manifest.id));
        }
        let trigger_key = normalize_trigger(&manifest.trigger);
        if self.by_trigger.contains_key(&trigger_key) {
            return Err(CoreError::DuplicateTrigger(manifest.trigger));
        }
        self.by_trigger.insert(trigger_key, manifest.id.clone());
        self.by_id.insert(manifest.id.clone(), manifest);
        Ok(())
    }

    pub fn get_by_id(&self, id: &str) -> Option<&ToolManifest> {
        self.by_id.get(id)
    }

    /// Lookup by trigger, case-insensitive and trimmed.
    pub fn get_by_trigger(&self, trigger: &str) -> Option<&ToolManifest> {
        let key = normalize_trigger(trigger);
        self.by_trigger.get(&key).and_then(|id| self.by_id.get(id))
    }

    pub fn contains_id(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// All tools in stable id-sorted order.
    pub fn tools_sorted_by_id(&self) -> Vec<&ToolManifest> {
        let mut tools: Vec<&ToolManifest> = self.by_id.values().collect();
        tools.sort_by(|a, b| a.id.cmp(&b.id));
        tools
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::ExecutionKind;

    fn sample() -> &'static str {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools.toml"))
    }

    #[test]
    fn lookup_by_id_and_trigger() {
        let registry = ToolRegistry::from_toml(sample()).expect("registry");
        assert_eq!(registry.len(), 4);
        assert!(!registry.is_empty());

        let by_id = registry.get_by_id("snowshot").expect("by id");
        assert_eq!(by_id.execution, ExecutionKind::Native);

        let by_trigger = registry.get_by_trigger("convert").expect("by trigger");
        assert_eq!(by_trigger.id, "filee");

        // Trigger lookup normalizes case and surrounding whitespace.
        assert_eq!(
            registry.get_by_trigger("  CONVERT ").map(|t| t.id.as_str()),
            Some("filee")
        );

        assert!(registry.get_by_id("missing").is_none());
        assert!(registry.get_by_trigger("missing").is_none());
    }

    #[test]
    fn tools_sorted_by_id_is_stable() {
        let registry = ToolRegistry::from_toml(sample()).expect("registry");
        let ids: Vec<&str> = registry
            .tools_sorted_by_id()
            .into_iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(
            ids,
            vec!["example-cli", "example-wasm", "filee", "snowshot"]
        );
    }

    #[test]
    fn duplicate_id_in_catalog_is_rejected() {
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
            ToolRegistry::from_toml(input).unwrap_err(),
            CoreError::DuplicateId("dup".to_string())
        );
    }

    #[test]
    fn duplicate_trigger_is_rejected_case_insensitively() {
        let input = r#"
[[tools]]
id = "a"
name = "A"
trigger = "Shot"
execution = "native"

[[tools]]
id = "b"
name = "B"
trigger = "shot"
execution = "cli"
"#;
        assert_eq!(
            ToolRegistry::from_toml(input).unwrap_err(),
            CoreError::DuplicateTrigger("shot".to_string())
        );
    }

    #[test]
    fn register_validates_manifest() {
        let mut registry = ToolRegistry::new();
        let bad = ToolManifest {
            id: "bad id".into(),
            name: "Bad".into(),
            description: String::new(),
            trigger: "bad".into(),
            execution: ExecutionKind::Native,
            capabilities: vec![],
        };
        assert!(matches!(
            registry.register(bad).unwrap_err(),
            CoreError::InvalidField { .. }
        ));
        assert!(registry.is_empty());
    }
}

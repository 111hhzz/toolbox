//! Pure configuration path resolution.
//!
//! No directory is created here; callers own filesystem side effects.

use std::path::{Path, PathBuf};

use crate::error::CoreError;

const APP_DIR: &str = "toolbox";

/// Resolved per-user configuration/data/cache/log directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
}

impl ConfigPaths {
    /// Resolve platform user directories via `dirs`, scoped under `toolbox/`.
    pub fn resolve_default() -> Result<Self, CoreError> {
        let config_base = dirs::config_dir()
            .ok_or_else(|| CoreError::Config("cannot resolve user config directory".to_string()))?;
        let data_base = dirs::data_dir()
            .ok_or_else(|| CoreError::Config("cannot resolve user data directory".to_string()))?;
        let cache_base = dirs::cache_dir()
            .ok_or_else(|| CoreError::Config("cannot resolve user cache directory".to_string()))?;

        let config_dir = config_base.join(APP_DIR);
        let data_dir = data_base.join(APP_DIR);
        let cache_dir = cache_base.join(APP_DIR);
        let log_dir = data_dir.join("logs");

        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            log_dir,
        })
    }

    /// Deterministic layout rooted at an explicit directory (used by tests and
    /// portable setups): `<root>/config`, `<root>/data`, `<root>/cache`,
    /// `<root>/data/logs`.
    pub fn for_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cache_dir = root.join("cache");
        let log_dir = data_dir.join("logs");
        Self {
            config_dir,
            data_dir,
            cache_dir,
            log_dir,
        }
    }

    /// Path to the user's `tools.toml` override/cache location.
    pub fn tools_manifest_path(&self) -> PathBuf {
        self.config_dir.join("tools.toml")
    }

    /// Path to the user settings file.
    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.toml")
    }

    /// Path to the primary log file.
    pub fn log_file_path(&self) -> PathBuf {
        self.log_dir.join("toolbox.log")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_root_layout_is_deterministic() {
        let paths = ConfigPaths::for_root("/tmp/tbx-test");
        assert_eq!(paths.config_dir, PathBuf::from("/tmp/tbx-test/config"));
        assert_eq!(paths.data_dir, PathBuf::from("/tmp/tbx-test/data"));
        assert_eq!(paths.cache_dir, PathBuf::from("/tmp/tbx-test/cache"));
        assert_eq!(paths.log_dir, PathBuf::from("/tmp/tbx-test/data/logs"));
        assert_eq!(
            paths.tools_manifest_path(),
            PathBuf::from("/tmp/tbx-test/config/tools.toml")
        );
        assert_eq!(
            paths.settings_path(),
            PathBuf::from("/tmp/tbx-test/config/settings.toml")
        );
        assert_eq!(
            paths.log_file_path(),
            PathBuf::from("/tmp/tbx-test/data/logs/toolbox.log")
        );
    }

    #[test]
    fn resolve_default_scopes_under_toolbox() {
        let paths = ConfigPaths::resolve_default().expect("resolve default dirs");
        assert!(paths.config_dir.ends_with("toolbox"));
        assert!(paths.data_dir.ends_with("toolbox"));
        assert!(paths.cache_dir.ends_with("toolbox"));
        assert!(paths.log_dir.ends_with("toolbox/logs"));
        assert_eq!(
            paths.tools_manifest_path(),
            paths.config_dir.join("tools.toml")
        );
    }
}

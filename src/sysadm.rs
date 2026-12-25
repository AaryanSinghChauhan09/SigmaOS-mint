//! System administration & boot/hosts policy planner (`mintsysadm` parity).
//!
//! Manages `/etc/hosts` custom entries and bootloader timeout tuning with
//! `..` path-traversal rejection and `--dry-run`/`--apply` safety.

use std::fs;
use std::path::{Component, Path};

/// Errors returned by system administration helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysadmError {
    /// Path contains `..` traversal.
    UnsafePath(String),
    /// Validation error.
    Validation(String),
    /// I/O error.
    Io(String),
}

impl std::fmt::Display for SysadmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsafePath(p) => write!(f, "unsafe path rejected: {p}"),
            Self::Validation(m) => write!(f, "sysadm validation error: {m}"),
            Self::Io(m) => write!(f, "I/O error: {m}"),
        }
    }
}

impl std::error::Error for SysadmError {}

/// Reject paths containing `..` parent traversal.
pub fn validate_safe_path(path: &Path) -> Result<(), SysadmError> {
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(SysadmError::UnsafePath(path.display().to_string()));
        }
    }
    Ok(())
}

/// Render a GRUB boot timeout snippet (`GRUB_TIMEOUT`) with bounded safety limits.
pub fn plan_boot_timeout(
    grub_default_path: &Path,
    timeout_secs: u16,
    dry_run: bool,
) -> Result<String, SysadmError> {
    validate_safe_path(grub_default_path)?;
    if timeout_secs > 600 {
        return Err(SysadmError::Validation(format!(
            "boot timeout {timeout_secs}s exceeds 600s limit"
        )));
    }
    let snippet = format!("GRUB_TIMEOUT={timeout_secs}\n");
    if !dry_run {
        if let Some(parent) = grub_default_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| SysadmError::Io(e.to_string()))?;
            }
        }
        fs::write(grub_default_path, &snippet).map_err(|e| SysadmError::Io(e.to_string()))?;
    }
    Ok(snippet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_boot_timeout_respects_dry_run_and_bounds() {
        // Arrange
        let dir = std::env::temp_dir().join("sigmaos_sysadm_test");
        let _ = fs::remove_dir_all(&dir);
        let cfg = dir.join("grub");

        // Act
        let dry = plan_boot_timeout(&cfg, 5, true).unwrap();
        let exists_dry = cfg.exists();
        plan_boot_timeout(&cfg, 5, false).unwrap();
        let exists_apply = cfg.exists();
        let bound_err = plan_boot_timeout(&cfg, 999, true).unwrap_err();
        let trav_err = validate_safe_path(Path::new("../etc/default/grub")).unwrap_err();
        let _ = fs::remove_dir_all(&dir);

        // Assert
        assert_eq!(dry, "GRUB_TIMEOUT=5\n");
        assert!(!exists_dry);
        assert!(exists_apply);
        assert!(matches!(bound_err, SysadmError::Validation(_)));
        assert!(matches!(trav_err, SysadmError::UnsafePath(_)));
    }
}

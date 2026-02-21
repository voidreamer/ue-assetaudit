use crate::config::AuditConfig;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Severity {
    Info = 0,
    Warning = 1,
    Error = 2,
}

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub severity: Severity,
    pub rule: String,
    pub asset: PathBuf,
    pub message: String,
}

/// Check naming conventions based on file path heuristics
pub fn check_naming(path: &Path, config: &AuditConfig) -> Option<Issue> {
    let stem = path.file_stem()?.to_str()?;

    // Infer asset type from directory structure
    let path_str = path.to_string_lossy().to_lowercase();
    let (asset_type, expected_prefix) = if path_str.contains("texture") || path_str.contains("/t_") {
        ("texture", config.naming.prefixes.get("texture"))
    } else if path_str.contains("mesh") && path_str.contains("skeletal") {
        ("skeletal_mesh", config.naming.prefixes.get("skeletal_mesh"))
    } else if path_str.contains("mesh") || path_str.contains("static") {
        ("static_mesh", config.naming.prefixes.get("static_mesh"))
    } else if path_str.contains("material") && path_str.contains("instance") {
        ("material_instance", config.naming.prefixes.get("material_instance"))
    } else if path_str.contains("material") {
        ("material", config.naming.prefixes.get("material"))
    } else if path_str.contains("blueprint") {
        ("blueprint", config.naming.prefixes.get("blueprint"))
    } else if path_str.contains("animation") || path_str.contains("anim") {
        ("animation", config.naming.prefixes.get("animation"))
    } else if path_str.contains("sound") || path_str.contains("audio") {
        ("sound_wave", config.naming.prefixes.get("sound_wave"))
    } else if path_str.contains("widget") || path_str.contains("ui") {
        ("widget", config.naming.prefixes.get("widget"))
    } else {
        return None; // Can't determine type
    };

    if let Some(prefix) = expected_prefix {
        if !stem.starts_with(prefix.as_str()) {
            return Some(Issue {
                severity: Severity::Warning,
                rule: "naming".into(),
                asset: path.to_path_buf(),
                message: format!(
                    "missing prefix (expected {} for {})",
                    prefix, asset_type
                ),
            });
        }
    }

    None
}

/// Check file size
pub fn check_size(path: &Path, config: &AuditConfig) -> Option<Issue> {
    let metadata = fs::metadata(path).ok()?;
    let size_mb = metadata.len() / (1024 * 1024);

    if size_mb >= config.size.max_asset_size_mb {
        Some(Issue {
            severity: Severity::Error,
            rule: "size".into(),
            asset: path.to_path_buf(),
            message: format!("asset {} MB exceeds max {} MB", size_mb, config.size.max_asset_size_mb),
        })
    } else if size_mb >= config.size.warn_asset_size_mb {
        Some(Issue {
            severity: Severity::Warning,
            rule: "size".into(),
            asset: path.to_path_buf(),
            message: format!("asset {} MB exceeds warning threshold {} MB", size_mb, config.size.warn_asset_size_mb),
        })
    } else {
        None
    }
}

/// Detect duplicate assets by content hash
pub fn check_duplicates(assets: &[PathBuf]) -> Vec<Issue> {
    let mut hash_map: HashMap<String, Vec<PathBuf>> = HashMap::new();

    for path in assets {
        if let Ok(data) = fs::read(path) {
            let hash = format!("{:x}", Sha256::digest(&data));
            hash_map.entry(hash).or_default().push(path.clone());
        }
    }

    let mut issues = Vec::new();
    for (_hash, paths) in &hash_map {
        if paths.len() > 1 {
            for path in &paths[1..] {
                issues.push(Issue {
                    severity: Severity::Warning,
                    rule: "duplicates".into(),
                    asset: path.clone(),
                    message: format!("duplicate of {}", paths[0].display()),
                });
            }
        }
    }

    issues
}

/// Find empty content folders
pub fn check_empty_folders(root: &Path) -> Vec<Issue> {
    let mut issues = Vec::new();

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_dir() {
            let has_files = fs::read_dir(entry.path())
                .map(|mut dir| dir.any(|e| e.map(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).unwrap_or(false)))
                .unwrap_or(false);

            let has_subdirs = fs::read_dir(entry.path())
                .map(|mut dir| dir.any(|e| e.map(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).unwrap_or(false)))
                .unwrap_or(false);

            if !has_files && !has_subdirs && entry.path() != root {
                issues.push(Issue {
                    severity: Severity::Info,
                    rule: "structure".into(),
                    asset: entry.path().to_path_buf(),
                    message: "empty directory".into(),
                });
            }
        }
    }

    issues
}

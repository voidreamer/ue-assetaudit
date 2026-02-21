use crate::config::AuditConfig;
use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub severity: Severity,
    pub rule: String,
    pub asset: PathBuf,
    pub message: String,
}

/// Infer asset type from filename and path
fn infer_asset_type(path: &Path) -> Option<&str> {
    let stem = path.file_stem()?.to_str()?;
    let path_str = path.to_string_lossy().to_lowercase();

    // Check prefix first
    if stem.starts_with("T_") { return Some("texture"); }
    if stem.starts_with("SM_") { return Some("static_mesh"); }
    if stem.starts_with("SK_") { return Some("skeletal_mesh"); }
    if stem.starts_with("M_") { return Some("material"); }
    if stem.starts_with("MI_") { return Some("material_instance"); }
    if stem.starts_with("BP_") { return Some("blueprint"); }
    if stem.starts_with("A_") { return Some("animation"); }
    if stem.starts_with("PS_") { return Some("particle_system"); }
    if stem.starts_with("WBP_") { return Some("widget"); }
    if stem.starts_with("SC_") { return Some("sound_cue"); }
    if stem.starts_with("SW_") { return Some("sound_wave"); }

    // Infer from directory
    if path_str.contains("texture") { return Some("texture"); }
    if path_str.contains("mesh") { return Some("static_mesh"); }
    if path_str.contains("material") { return Some("material"); }
    if path_str.contains("blueprint") { return Some("blueprint"); }
    if path_str.contains("animation") { return Some("animation"); }
    if path_str.contains("sound") || path_str.contains("audio") { return Some("sound_wave"); }

    None
}

/// Check naming conventions
pub fn check_naming(path: &Path, config: &AuditConfig) -> Option<Issue> {
    let stem = path.file_stem()?.to_str()?;
    let asset_type = infer_asset_type(path)?;

    if let Some(expected_prefix) = config.naming.prefixes.get(asset_type) {
        if !stem.starts_with(expected_prefix.as_str()) {
            return Some(Issue {
                severity: Severity::Warning,
                rule: "naming".into(),
                asset: path.to_path_buf(),
                message: format!(
                    "missing prefix (expected {} for {})",
                    expected_prefix, asset_type
                ),
            });
        }
    }

    None
}

/// Check asset file size
pub fn check_size(path: &Path, config: &AuditConfig) -> Option<Issue> {
    let metadata = fs::metadata(path).ok()?;
    let size_mb = metadata.len() / (1024 * 1024);

    if size_mb >= config.size.max_asset_size_mb {
        return Some(Issue {
            severity: Severity::Error,
            rule: "size".into(),
            asset: path.to_path_buf(),
            message: format!("asset size {} MB exceeds max {} MB", size_mb, config.size.max_asset_size_mb),
        });
    }

    if size_mb >= config.size.warn_asset_size_mb {
        return Some(Issue {
            severity: Severity::Warning,
            rule: "size".into(),
            asset: path.to_path_buf(),
            message: format!("asset size {} MB exceeds warning threshold {} MB", size_mb, config.size.warn_asset_size_mb),
        });
    }

    None
}

/// Find duplicate assets by content hash
pub fn check_duplicates(assets: &[PathBuf]) -> Vec<Issue> {
    // Hash all files in parallel
    let hashes: Vec<(PathBuf, String)> = assets
        .par_iter()
        .filter_map(|path| {
            let data = fs::read(path).ok()?;
            let mut hasher = Sha256::new();
            hasher.update(&data);
            let hash = format!("{:x}", hasher.finalize());
            Some((path.clone(), hash))
        })
        .collect();

    // Group by hash
    let mut hash_groups: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for (path, hash) in hashes {
        hash_groups.entry(hash).or_default().push(path);
    }

    // Report duplicates
    let mut issues = Vec::new();
    for (_hash, paths) in hash_groups {
        if paths.len() > 1 {
            for i in 1..paths.len() {
                issues.push(Issue {
                    severity: Severity::Warning,
                    rule: "duplicates".into(),
                    asset: paths[i].clone(),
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

    for entry in WalkDir::new(root).min_depth(1) {
        if let Ok(entry) = entry {
            if entry.file_type().is_dir() {
                let has_files = WalkDir::new(entry.path())
                    .min_depth(1)
                    .max_depth(1)
                    .into_iter()
                    .any(|e| e.map(|e| e.file_type().is_file()).unwrap_or(false));

                let has_subdirs = WalkDir::new(entry.path())
                    .min_depth(1)
                    .max_depth(1)
                    .into_iter()
                    .any(|e| e.map(|e| e.file_type().is_dir()).unwrap_or(false));

                if !has_files && !has_subdirs {
                    issues.push(Issue {
                        severity: Severity::Info,
                        rule: "structure".into(),
                        asset: entry.path().to_path_buf(),
                        message: "empty directory".into(),
                    });
                }
            }
        }
    }

    issues
}

use clap::Parser;
use colored::*;
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use walkdir::WalkDir;

mod config;
mod package;
mod rules;

use config::AuditConfig;
use rules::{Issue, Severity};

#[derive(Parser)]
#[command(name = "ue-assetaudit", version, about = "Fast CLI tool for auditing Unreal Engine project assets")]
struct Cli {
    /// Path to the Content directory to audit
    path: PathBuf,

    /// Comma-separated list of rules to check (default: all)
    #[arg(long, value_delimiter = ',')]
    rules: Option<Vec<String>>,

    /// Output format
    #[arg(long, default_value = "text")]
    format: String,

    /// Path to config file
    #[arg(long)]
    config: Option<PathBuf>,

    /// Scan subdirectories
    #[arg(long, default_value_t = true)]
    recursive: bool,

    /// Exit with error code if issues found at this severity or above
    #[arg(long)]
    fail_on: Option<String>,
}

fn main() {
    let cli = Cli::parse();
    let start = Instant::now();

    // Load config
    let config = if let Some(config_path) = &cli.config {
        AuditConfig::from_file(config_path).unwrap_or_else(|e| {
            eprintln!("{} Failed to load config: {}", "ERR".red().bold(), e);
            std::process::exit(1);
        })
    } else {
        // Look for audit.toml in parent directories
        find_config(&cli.path).unwrap_or_default()
    };

    println!(
        "{} v{} — scanning {}\n",
        "ue-assetaudit".bold(),
        env!("CARGO_PKG_VERSION"),
        cli.path.display()
    );

    // Discover assets
    let assets = discover_assets(&cli.path, cli.recursive, &config);
    let asset_count = assets.len();

    if asset_count == 0 {
        println!("{}", "No .uasset or .umap files found.".yellow());
        return;
    }

    // Run audit rules in parallel
    let active_rules = cli.rules.as_deref();
    let issues = run_audit(&assets, &config, active_rules);

    // Output results
    match cli.format.as_str() {
        "json" => output_json(&issues),
        _ => output_text(&issues),
    }

    let elapsed = start.elapsed();
    let (errors, warnings, infos) = count_severities(&issues);

    println!(
        "\nScanned {} assets in {:.1}s",
        asset_count.to_string().bold(),
        elapsed.as_secs_f64()
    );
    println!(
        "  {} errors, {} warnings, {} info",
        errors.to_string().red().bold(),
        warnings.to_string().yellow().bold(),
        infos.to_string().blue()
    );

    // Exit code
    if let Some(fail_on) = &cli.fail_on {
        let threshold = match fail_on.as_str() {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            _ => Severity::Info,
        };
        let should_fail = issues.iter().any(|i| i.severity >= threshold);
        if should_fail {
            std::process::exit(1);
        }
    }
}

/// Discover all .uasset and .umap files
fn discover_assets(path: &Path, recursive: bool, config: &AuditConfig) -> Vec<PathBuf> {
    let walker = if recursive {
        WalkDir::new(path)
    } else {
        WalkDir::new(path).max_depth(1)
    };

    walker
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let path = e.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            (ext == "uasset" || ext == "umap")
                && !config.should_ignore(path)
        })
        .map(|e| e.path().to_path_buf())
        .collect()
}

/// Run all applicable audit rules
fn run_audit(
    assets: &[PathBuf],
    config: &AuditConfig,
    active_rules: Option<&[String]>,
) -> Vec<Issue> {
    let mut issues: Vec<Issue> = Vec::new();

    let should_run = |rule: &str| -> bool {
        active_rules.map_or(true, |rules| rules.iter().any(|r| r == rule))
    };

    // Naming convention check
    if should_run("naming") {
        let naming_issues: Vec<Issue> = assets
            .par_iter()
            .filter_map(|path| rules::check_naming(path, config))
            .collect();
        issues.extend(naming_issues);
    }

    // Size check
    if should_run("size") {
        let size_issues: Vec<Issue> = assets
            .par_iter()
            .filter_map(|path| rules::check_size(path, config))
            .collect();
        issues.extend(size_issues);
    }

    // Duplicate detection
    if should_run("duplicates") {
        let dup_issues = rules::check_duplicates(assets);
        issues.extend(dup_issues);
    }

    // Empty folders
    if should_run("structure") {
        if let Some(parent) = assets.first().and_then(|p| p.parent()) {
            let struct_issues = rules::check_empty_folders(parent);
            issues.extend(struct_issues);
        }
    }

    issues.sort_by(|a, b| b.severity.cmp(&a.severity));
    issues
}

fn find_config(start: &Path) -> Option<AuditConfig> {
    let mut dir = start.to_path_buf();
    loop {
        let candidate = dir.join("audit.toml");
        if candidate.exists() {
            return AuditConfig::from_file(&candidate).ok();
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

fn output_text(issues: &[Issue]) {
    for issue in issues {
        let severity_str = match issue.severity {
            Severity::Error => "ERR ".red().bold(),
            Severity::Warning => "WARN".yellow().bold(),
            Severity::Info => "INFO".blue(),
        };
        println!(
            "  {}  {} — {}",
            severity_str,
            issue.asset.display().to_string().white(),
            issue.message
        );
    }
}

fn output_json(issues: &[Issue]) {
    let json = serde_json::to_string_pretty(issues).unwrap_or_default();
    println!("{}", json);
}

fn count_severities(issues: &[Issue]) -> (usize, usize, usize) {
    let errors = issues.iter().filter(|i| i.severity == Severity::Error).count();
    let warnings = issues.iter().filter(|i| i.severity == Severity::Warning).count();
    let infos = issues.iter().filter(|i| i.severity == Severity::Info).count();
    (errors, warnings, infos)
}

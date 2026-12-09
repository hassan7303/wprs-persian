//! End-to-end migration pipeline: ZIP → extract → analyze → report → codegen.

use crate::analyze::analyze_plugin_tree;
use crate::archive::{ArchiveLimits, extract_plugin_zip};
use crate::codegen::{GeneratedCrate, generate_rust_plugin};
use crate::compat::classify_analysis;
use crate::header::detect_plugin_header;
use crate::patch::{IntegrationPatch, generate_integration_patch};
use crate::report::{MigrationReport, build_report, render_markdown};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct MigrationOptions {
    pub limits: ArchiveLimits,
    /// Root containing `wp-content/` (INSTALL_ROOT). Jobs go under
    /// `wp-content/cache/php-migrations/<job-id>/`.
    pub site_root: PathBuf,
}

impl MigrationOptions {
    pub fn new(site_root: impl Into<PathBuf>) -> Self {
        Self {
            limits: ArchiveLimits::default(),
            site_root: site_root.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MigrationJob {
    pub job_id: String,
    pub job_dir: PathBuf,
    pub report: MigrationReport,
    pub report_json_path: PathBuf,
    pub report_md_path: PathBuf,
    pub generated: Option<GeneratedCrate>,
    pub patch: Option<IntegrationPatch>,
    pub patch_path: Option<PathBuf>,
}

#[derive(Debug)]
pub enum MigrationError {
    Archive(crate::archive::ArchiveError),
    Message(String),
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Archive(e) => write!(f, "{e}"),
            Self::Message(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for MigrationError {}

impl From<crate::archive::ArchiveError> for MigrationError {
    fn from(value: crate::archive::ArchiveError) -> Self {
        Self::Archive(value)
    }
}

impl From<String> for MigrationError {
    fn from(value: String) -> Self {
        Self::Message(value)
    }
}

/// Run the full offline migration pipeline on uploaded ZIP bytes.
pub fn migrate_zip_bytes(
    zip_bytes: &[u8],
    options: &MigrationOptions,
) -> Result<MigrationJob, MigrationError> {
    let job_id = new_job_id(zip_bytes);
    let migrations_root = migrations_dir(&options.site_root);
    fs::create_dir_all(&migrations_root).map_err(|e| e.to_string())?;
    let job_dir = migrations_root.join(&job_id);
    if job_dir.exists() {
        fs::remove_dir_all(&job_dir).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&job_dir).map_err(|e| e.to_string())?;

    let extracted = match extract_plugin_zip(zip_bytes, &job_dir, options.limits) {
        Ok(e) => e,
        Err(err) => {
            let _ = fs::remove_dir_all(&job_dir);
            return Err(err.into());
        }
    };

    let header = detect_plugin_header(&extracted.extract_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&job_dir);
        MigrationError::Message(e)
    })?;

    let analysis = analyze_plugin_tree(&extracted.extract_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&job_dir);
        MigrationError::Message(e)
    })?;

    let findings = classify_analysis(&analysis);
    let generated = generate_rust_plugin(
        &header,
        &analysis,
        &findings,
        &extracted.extract_dir,
        &job_dir,
    )
    .map_err(MigrationError::Message)?;

    let mut codegen_notes = Vec::new();
    let slug = generated.as_ref().map(|g| g.slug.clone());
    if let Some(g) = &generated {
        codegen_notes.extend(g.notes.clone());
    } else {
        codegen_notes.push(
            "No Rust crate generated — insufficient SUPPORTED v1 constructs.".into(),
        );
    }

    let report = build_report(
        &job_id,
        &extracted.zip_sha256,
        &header,
        analysis.summary.clone(),
        analysis.composer_dependencies.clone(),
        findings,
        slug,
        codegen_notes,
    );

    let report_json_path = job_dir.join("report.json");
    let report_md_path = job_dir.join("report.md");
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(&report_json_path, json).map_err(|e| e.to_string())?;
    fs::write(&report_md_path, render_markdown(&report)).map_err(|e| e.to_string())?;

    let (patch, patch_path) = if let Some(g) = &generated {
        let patch = generate_integration_patch(g);
        let path = job_dir.join("integration.patch");
        let mut body = patch.unified_diff.clone();
        body.push_str("\n# Instructions\n# ");
        body.push_str(&patch.instructions.replace('\n', "\n# "));
        body.push('\n');
        fs::write(&path, body).map_err(|e| e.to_string())?;
        (Some(patch), Some(path))
    } else {
        (None, None)
    };

    Ok(MigrationJob {
        job_id,
        job_dir,
        report,
        report_json_path,
        report_md_path,
        generated,
        patch,
        patch_path,
    })
}

/// Resolve the migrations storage directory under the site root.
pub fn migrations_dir(site_root: &Path) -> PathBuf {
    // Prefer writable wp-content/cache (Docker mounts data/cache here).
    let direct = site_root.join("wp-content").join("cache").join("php-migrations");
    if site_root.join("wp-content").is_dir() || site_root.join("wp-content").join("cache").exists()
    {
        return direct;
    }
    let assets_cache = site_root
        .join("assets")
        .join("wp-content")
        .join("cache")
        .join("php-migrations");
    if site_root.join("assets").join("wp-content").is_dir() {
        // Still write beside a writable overlay when possible; fall back to direct.
        let _ = assets_cache;
    }
    // Always prefer creating under wp-content/cache relative to root.
    direct
}

/// List job IDs under the migrations directory (newest first by name).
pub fn list_jobs(site_root: &Path) -> Vec<String> {
    let dir = migrations_dir(site_root);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut jobs: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter(|e| e.path().join("report.json").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    jobs.sort();
    jobs.reverse();
    jobs
}

/// Load a previously written report by job id.
pub fn load_report(site_root: &Path, job_id: &str) -> Result<MigrationReport, String> {
    validate_job_id(job_id)?;
    let path = migrations_dir(site_root).join(job_id).join("report.json");
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Resolve a downloadable artifact path within a job directory (path-safe).
pub fn job_artifact_path(
    site_root: &Path,
    job_id: &str,
    artifact: &str,
) -> Result<PathBuf, String> {
    validate_job_id(job_id)?;
    let allowed = matches!(
        artifact,
        "report.json" | "report.md" | "integration.patch" | "original.zip"
    );
    if !allowed {
        return Err("unknown artifact".into());
    }
    let path = migrations_dir(site_root).join(job_id).join(artifact);
    if !path.is_file() {
        return Err("artifact not found".into());
    }
    Ok(path)
}

fn validate_job_id(job_id: &str) -> Result<(), String> {
    if job_id.is_empty()
        || job_id.len() > 80
        || !job_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid job id".into());
    }
    Ok(())
}

fn new_job_id(zip_bytes: &[u8]) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let digest = crate::hash::sha256(zip_bytes);
    let short: String = digest.iter().take(4).map(|b| format!("{b:02x}")).collect();
    format!("job-{nanos}-{short}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_store_zip(name: &str, content: &[u8]) -> Vec<u8> {
        // Re-implement minimal store ZIP for pipeline test (mirrors archive tests).
        const ZIP_LOCAL_SIG: u32 = 0x0403_4b50;
        const ZIP_CENTRAL_SIG: u32 = 0x0201_4b50;
        const ZIP_EOCD_SIG: u32 = 0x0605_4b50;
        let mut local = Vec::new();
        local.extend_from_slice(&ZIP_LOCAL_SIG.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u32.to_le_bytes());
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(name.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(name.as_bytes());
        local.extend_from_slice(content);
        let mut central = Vec::new();
        central.extend_from_slice(&ZIP_CENTRAL_SIG.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
        let mut out = local;
        let cd_offset = out.len() as u32;
        out.extend_from_slice(&central);
        let cd_size = central.len() as u32;
        out.extend_from_slice(&ZIP_EOCD_SIG.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn migration_test_plugin_vertical_slice() {
        let php = br#"<?php
/**
 * Plugin Name: Migration Test
 * Version: 1.0.0
 */

add_filter('the_content', function ($content) {
    return $content . '<p>Generated by migrated plugin</p>';
});
"#;
        let zip = make_store_zip("migration-test/migration-test.php", php);
        let root = std::env::temp_dir().join(format!(
            "wprs-migrate-root-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("wp-content/cache")).unwrap();
        let opts = MigrationOptions::new(&root);
        let job = migrate_zip_bytes(&zip, &opts).expect("migrate");
        assert_eq!(
            job.report.plugin.name.as_deref(),
            Some("Migration Test")
        );
        assert!(
            job.report
                .findings
                .iter()
                .any(|f| f.detected_api.contains("the_content")),
            "missing the_content finding: {:?}",
            job.report.findings
        );
        let generated = job.generated.expect("expected generated crate");
        let lib = fs::read_to_string(generated.output_dir.join("src/lib.rs")).unwrap();
        assert!(lib.contains("THE_CONTENT"));
        assert!(lib.contains("Generated by migrated plugin"));
        assert!(lib.contains("// from:"));
        assert!(job.patch.is_some());
        assert!(job.report_json_path.is_file());
        assert!(job.report_md_path.is_file());
        let _ = fs::remove_dir_all(root);
    }
}

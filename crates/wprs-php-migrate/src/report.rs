//! Migration report structures, scoring, JSON, and Markdown rendering.

use crate::analyze::PhpAstSummary;
use crate::compat::{CompatClass, CompatFinding};
use crate::header::PluginHeader;
use serde::{Deserialize, Serialize};

/// Full migration report written as `report.json` and rendered to Markdown.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub schema_version: u32,
    pub job_id: String,
    pub zip_sha256: String,
    pub plugin: PluginMetaReport,
    pub summary: PhpAstSummary,
    pub composer_dependencies: Vec<String>,
    pub findings: Vec<CompatFinding>,
    pub counts: FindingCounts,
    /// Present only when the documented scoring algorithm can run (denom > 0).
    pub compatibility_percent: Option<f64>,
    pub scoring_algorithm: String,
    pub generated_crate_slug: Option<String>,
    pub codegen_notes: Vec<String>,
    pub manual_rewrite_requirements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetaReport {
    pub name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub requires_plugins: Option<String>,
    pub main_file: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FindingCounts {
    pub supported: usize,
    pub partial: usize,
    pub missing: usize,
    pub unsupported: usize,
    pub unknown: usize,
}

pub const SCORING_ALGORITHM: &str = "Among findings classified as SUPPORTED, PARTIAL, MISSING, or \
UNSUPPORTED (UNKNOWN excluded), score = 100 * (supported + 0.5 * partial) / total. \
Rounded to one decimal place. No other heuristics are applied.";

/// Compute compatibility percent using the documented algorithm.
pub fn compatibility_score_percent(findings: &[CompatFinding]) -> Option<f64> {
    let mut supported = 0usize;
    let mut partial = 0usize;
    let mut total = 0usize;
    for f in findings {
        match f.classification {
            CompatClass::Supported => {
                supported += 1;
                total += 1;
            }
            CompatClass::Partial => {
                partial += 1;
                total += 1;
            }
            CompatClass::Missing | CompatClass::Unsupported => {
                total += 1;
            }
            CompatClass::Unknown => {}
        }
    }
    if total == 0 {
        return None;
    }
    let score = 100.0 * (supported as f64 + 0.5 * partial as f64) / total as f64;
    Some((score * 10.0).round() / 10.0)
}

pub fn count_findings(findings: &[CompatFinding]) -> FindingCounts {
    let mut c = FindingCounts::default();
    for f in findings {
        match f.classification {
            CompatClass::Supported => c.supported += 1,
            CompatClass::Partial => c.partial += 1,
            CompatClass::Missing => c.missing += 1,
            CompatClass::Unsupported => c.unsupported += 1,
            CompatClass::Unknown => c.unknown += 1,
        }
    }
    c
}

pub fn build_report(
    job_id: &str,
    zip_sha256: &str,
    header: &PluginHeader,
    summary: PhpAstSummary,
    composer_dependencies: Vec<String>,
    findings: Vec<CompatFinding>,
    generated_crate_slug: Option<String>,
    codegen_notes: Vec<String>,
) -> MigrationReport {
    let counts = count_findings(&findings);
    let compatibility_percent = compatibility_score_percent(&findings);
    let manual_rewrite_requirements: Vec<String> = findings
        .iter()
        .filter(|f| {
            matches!(
                f.classification,
                CompatClass::Missing | CompatClass::Unsupported | CompatClass::Unknown
            )
        })
        .map(|f| {
            format!(
                "{}:{} {} — {}",
                f.file, f.line, f.detected_api, f.required_migration
            )
        })
        .collect();

    MigrationReport {
        schema_version: 1,
        job_id: job_id.to_string(),
        zip_sha256: zip_sha256.to_string(),
        plugin: PluginMetaReport {
            name: header.name.clone(),
            version: header.version.clone(),
            author: header.author.clone(),
            description: header.description.clone(),
            requires_plugins: header.requires_plugins.clone(),
            main_file: header.relative_main_file.clone(),
        },
        summary,
        composer_dependencies,
        findings,
        counts,
        compatibility_percent,
        scoring_algorithm: SCORING_ALGORITHM.to_string(),
        generated_crate_slug,
        codegen_notes,
        manual_rewrite_requirements,
    }
}

/// Render a human-readable Markdown report.
pub fn render_markdown(report: &MigrationReport) -> String {
    let mut md = String::new();
    md.push_str("# WPRS PHP Plugin Migration Report\n\n");
    md.push_str(&format!("- **Job ID:** `{}`\n", report.job_id));
    md.push_str(&format!("- **ZIP SHA-256:** `{}`\n", report.zip_sha256));
    if let Some(name) = &report.plugin.name {
        md.push_str(&format!("- **Plugin:** {name}\n"));
    }
    if let Some(version) = &report.plugin.version {
        md.push_str(&format!("- **Version:** {version}\n"));
    }
    if let Some(author) = &report.plugin.author {
        md.push_str(&format!("- **Author:** {author}\n"));
    }
    md.push_str(&format!(
        "- **Main file:** `{}`\n\n",
        report.plugin.main_file
    ));

    md.push_str("## Summary\n\n");
    md.push_str(&format!(
        "| Metric | Count |\n| --- | ---: |\n| PHP files | {} |\n| Functions | {} |\n| Classes | {} |\n| Interfaces | {} |\n| Traits | {} |\n| Namespaces | {} |\n| Closures | {} |\n\n",
        report.summary.php_file_count,
        report.summary.function_count,
        report.summary.class_count,
        report.summary.interface_count,
        report.summary.trait_count,
        report.summary.namespace_count,
        report.summary.closure_count,
    ));

    if let Some(score) = report.compatibility_percent {
        md.push_str(&format!(
            "**Compatibility:** {score}%\n\nAlgorithm: {}\n\n",
            report.scoring_algorithm
        ));
    } else {
        md.push_str(
            "**Compatibility:** not scored (no SUPPORTED/PARTIAL/MISSING/UNSUPPORTED findings).\n\n",
        );
    }

    md.push_str("## Classification counts\n\n");
    md.push_str(&format!(
        "- SUPPORTED: {}\n- PARTIAL: {}\n- MISSING: {}\n- UNSUPPORTED: {}\n- UNKNOWN: {}\n\n",
        report.counts.supported,
        report.counts.partial,
        report.counts.missing,
        report.counts.unsupported,
        report.counts.unknown,
    ));

    if !report.composer_dependencies.is_empty() {
        md.push_str("## Composer dependencies\n\n");
        for dep in &report.composer_dependencies {
            md.push_str(&format!("- `{dep}`\n"));
        }
        md.push('\n');
    }

    md.push_str("## Findings\n\n");
    md.push_str(
        "| File | Line | API | Class | WPRS equivalent | Migration | Reason |\n| --- | ---: | --- | --- | --- | --- | --- |\n",
    );
    for f in &report.findings {
        md.push_str(&format!(
            "| `{}` | {} | `{}` | {:?} | {} | {} | {} |\n",
            f.file,
            f.line,
            escape_pipes(&f.detected_api),
            f.classification,
            f.wprs_equivalent
                .as_deref()
                .map(escape_pipes)
                .unwrap_or_else(|| "—".to_string()),
            escape_pipes(&f.required_migration),
            escape_pipes(&f.reason),
        ));
    }
    md.push('\n');

    if !report.codegen_notes.is_empty() {
        md.push_str("## Code generation notes\n\n");
        for note in &report.codegen_notes {
            md.push_str(&format!("- {note}\n"));
        }
        md.push('\n');
    }

    if !report.manual_rewrite_requirements.is_empty() {
        md.push_str("## Manual rewrite requirements\n\n");
        for req in &report.manual_rewrite_requirements {
            md.push_str(&format!("- {req}\n"));
        }
        md.push('\n');
    }

    if let Some(slug) = &report.generated_crate_slug {
        md.push_str(&format!(
            "## Generated crate\n\nSlug: `{slug}` (under `generated/` in the job directory).\n\n\
             Integration requires reviewing and applying `integration.patch` then rebuilding WPRS. \
             No automatic rebuild is performed.\n"
        ));
    }

    md
}

fn escape_pipes(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

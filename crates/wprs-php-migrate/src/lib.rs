#![forbid(unsafe_code)]
//! Offline WordPress PHP plugin ZIP analysis and Rust migration for WPRS.
//!
//! Uploaded PHP is **never executed**. This crate extracts, parses (AST),
//! classifies against the real `wprs-sdk` surface, emits JSON/Markdown reports,
//! and optionally generates a reviewable native Rust plugin crate + patch.

pub mod analyze;
pub mod archive;
pub mod codegen;
pub mod compat;
pub mod hash;
pub mod header;
pub mod patch;
pub mod pipeline;
pub mod report;

pub use analyze::{PhpAnalysis, PhpAstSummary, SourceFinding};
pub use archive::{ArchiveLimits, ExtractedArchive, extract_plugin_zip};
pub use codegen::{GeneratedCrate, generate_rust_plugin};
pub use compat::{CompatClass, CompatFinding, classify_analysis};
pub use header::{PluginHeader, detect_plugin_header};
pub use patch::{IntegrationPatch, generate_integration_patch};
pub use pipeline::{MigrationJob, MigrationOptions, migrate_zip_bytes};
// `pipeline` helpers used by the admin screen for job listing/downloads.
pub use report::{MigrationReport, compatibility_score_percent, render_markdown};

/// Crate version string mirrored from Cargo package metadata.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

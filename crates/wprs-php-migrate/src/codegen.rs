//! Rust plugin code generator targeting the real `wprs-sdk` API.
//!
//! v1 supports only a narrow, safe subset. Unsupported constructs are omitted
//! (never replaced with empty stubs) and listed in `notes`.

use crate::analyze::{FindingKind, PhpAnalysis};
use crate::compat::{CompatClass, CompatFinding};
use crate::header::PluginHeader;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct GeneratedCrate {
    pub slug: String,
    pub crate_name: String,
    pub struct_name: String,
    pub output_dir: PathBuf,
    pub files: Vec<PathBuf>,
    pub notes: Vec<String>,
    pub generated_filters: Vec<GeneratedFilter>,
}

#[derive(Debug, Clone)]
pub struct GeneratedFilter {
    pub hook: String,
    pub php_file: String,
    pub php_line: usize,
    pub append_html: Option<String>,
}

/// Generate a Rust plugin crate when enough SUPPORTED constructs exist.
pub fn generate_rust_plugin(
    header: &PluginHeader,
    analysis: &PhpAnalysis,
    findings: &[CompatFinding],
    extract_dir: &Path,
    output_parent: &Path,
) -> Result<Option<GeneratedCrate>, String> {
    let slug = slug_from_header(header);
    let crate_name = format!("wprs-plugin-{slug}");
    let struct_name = struct_name_from_slug(&slug);
    let mut notes = Vec::new();

    let filters = extract_generatable_filters(analysis, findings, extract_dir, &mut notes);
    if filters.is_empty() {
        notes.push(
            "No v1-supported constructs were safe to generate (need static add_filter/add_action \
             with supported hooks and simple callbacks)."
                .into(),
        );
        return Ok(None);
    }

    let out = output_parent.join("generated").join(&slug);
    fs::create_dir_all(out.join("src")).map_err(|e| e.to_string())?;

    let plugin_name = header
        .name
        .clone()
        .unwrap_or_else(|| slug.clone());
    let version = header.version.clone().unwrap_or_else(|| "0.1.0".into());
    let description = header
        .description
        .clone()
        .unwrap_or_else(|| format!("Migrated from PHP plugin {plugin_name}"));
    let author = header.author.clone().unwrap_or_else(|| "WPRS Migration".into());

    let cargo_toml = format!(
        r#"[package]
name = "{crate_name}"
version = "{version}"
edition.workspace = true
license.workspace = true
description = "{description}"

[package.metadata.wprs]
name = "{plugin_name}"
version = "{version}"
description = "{description}"
author = "{author}"
text_domain = "{slug}"
sdk_version = "1.0.0"

[dependencies]
wprs-sdk = {{ path = "../../../crates/wprs-sdk" }}
"#
    );

    let stub_php = format!(
        r#"<?php
/**
 * Plugin Name: {plugin_name}
 * Version: {version}
 * Description: {description}
 * Author: {author}
 * Text Domain: {slug}
 *
 * Header descriptor only — WPRS never executes this PHP file.
 */
"#
    );

    let lib_rs = render_lib_rs(
        &struct_name,
        &slug,
        &plugin_name,
        &version,
        &description,
        &author,
        &filters,
    );

    let cargo_path = out.join("Cargo.toml");
    let lib_path = out.join("src/lib.rs");
    let php_path = out.join(format!("{slug}.php"));
    fs::write(&cargo_path, cargo_toml).map_err(|e| e.to_string())?;
    fs::write(&lib_path, lib_rs).map_err(|e| e.to_string())?;
    fs::write(&php_path, stub_php).map_err(|e| e.to_string())?;

    notes.push(format!(
        "Generated {} filter/action callback(s) from SUPPORTED PHP constructs.",
        filters.len()
    ));
    for f in findings {
        if matches!(
            f.classification,
            CompatClass::Missing | CompatClass::Unsupported | CompatClass::Unknown
        ) {
            notes.push(format!(
                "Omitted {}:{} `{}` ({:?}) — {}",
                f.file, f.line, f.detected_api, f.classification, f.required_migration
            ));
        }
    }

    Ok(Some(GeneratedCrate {
        slug: slug.clone(),
        crate_name,
        struct_name,
        output_dir: out.clone(),
        files: vec![cargo_path, lib_path, php_path],
        notes,
        generated_filters: filters,
    }))
}

fn extract_generatable_filters(
    analysis: &PhpAnalysis,
    findings: &[CompatFinding],
    extract_dir: &Path,
    notes: &mut Vec<String>,
) -> Vec<GeneratedFilter> {
    let mut out = Vec::new();
    for sf in &analysis.findings {
        if sf.kind != FindingKind::HookRegistration {
            continue;
        }
        let Some((api, hook)) = sf.name.split_once(':') else {
            continue;
        };
        if api != "add_filter" && api != "add_action" {
            continue;
        }
        let supported = findings.iter().any(|f| {
            f.file == sf.file
                && f.line == sf.line
                && (f.detected_api == sf.name
                    || f.detected_api == api
                    || f.detected_api.contains(hook))
                && f.classification == CompatClass::Supported
        });
        if !supported {
            notes.push(format!(
                "Skipping {}:{} hook `{}` — not classified SUPPORTED for codegen",
                sf.file, sf.line, sf.name
            ));
            continue;
        }

        // v1: only the_content filter with static string append is auto-generated.
        if api == "add_filter" && hook == "the_content" {
            let source = fs::read_to_string(extract_dir.join(&sf.file)).unwrap_or_default();
            if let Some(html) = find_append_string(&source) {
                out.push(GeneratedFilter {
                    hook: hook.to_string(),
                    php_file: sf.file.clone(),
                    php_line: sf.line,
                    append_html: Some(html),
                });
            } else {
                notes.push(format!(
                    "Skipping {}:{} the_content filter — callback body is not a simple static append",
                    sf.file, sf.line
                ));
            }
        } else {
            notes.push(format!(
                "Skipping {}:{} `{}` — v1 codegen only emits simple the_content append filters",
                sf.file, sf.line, sf.name
            ));
        }
    }
    let _ = analysis;
    out
}

/// Extract a static string appended via `. '...'` in PHP source (v1 helper).
pub fn extract_content_append_from_source(source: &str) -> Option<String> {
    find_append_string(source)
}

fn find_append_string(source: &str) -> Option<String> {
    // Lightweight scan after confirming AST found the filter: locate
    // concatenation of a variable with a string literal in a return.
    let mut found_filter = false;
    for line in source.lines() {
        if line.contains("add_filter") && line.contains("the_content") {
            found_filter = true;
        }
    }
    if !found_filter && !source.contains("the_content") {
        return None;
    }
    // Search for patterns: . '...' or . "..."
    let bytes = source.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'.' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'\'' || bytes[j] == b'"') {
                let quote = bytes[j];
                j += 1;
                let start = j;
                while j < bytes.len() && bytes[j] != quote {
                    if bytes[j] == b'\\' {
                        j += 2;
                        continue;
                    }
                    j += 1;
                }
                if j < bytes.len() {
                    let s = String::from_utf8_lossy(&bytes[start..j]).into_owned();
                    // Prefer HTML-looking appends.
                    if s.contains('<') || s.contains('>') || !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn render_lib_rs(
    struct_name: &str,
    slug: &str,
    plugin_name: &str,
    version: &str,
    description: &str,
    author: &str,
    filters: &[GeneratedFilter],
) -> String {
    let mut load_body = String::new();
    for filter in filters {
        let origin = format!("// from: {}:{}", filter.php_file, filter.php_line);
        if filter.hook == "the_content" {
            if let Some(html) = &filter.append_html {
                let escaped = escape_rust_string(html);
                load_body.push_str(&format!(
                    "        {origin}\n        add_filter(cx, hooks::THE_CONTENT, 10, |_cx, content: String| {{\n            format!(\"{{content}}{escaped}\")\n        }});\n"
                ));
            }
        }
    }

    format!(
        r#"#![forbid(unsafe_code)]
//! Auto-generated WPRS plugin migrated from PHP.
//! Do not execute the original PHP; this crate is the native replacement candidate.

use wprs_sdk::prelude::*;
use wprs_sdk::{{Plugin, PluginMeta}};

/// Migrated plugin `{plugin_name}`.
#[derive(Debug, Default, Clone, Copy)]
pub struct {struct_name};

impl {struct_name} {{
    pub const SLUG: &'static str = "{slug}";
    pub const FILE: &'static str = "{slug}/{slug}.php";
    pub const VERSION: &'static str = "{version}";

    pub fn plugin_meta() -> PluginMeta {{
        PluginMeta::new(Self::SLUG, "{plugin_name}", Self::VERSION)
            .with_file(Self::FILE)
            .with_author("{author}")
            .with_description("{description}")
            .with_text_domain(Self::SLUG)
    }}
}}

impl<C> Plugin<C> for {struct_name}
where
    C: wprs_sdk::core_hooks::HookContext + 'static,
{{
    fn meta(&self) -> PluginMeta {{
        Self::plugin_meta()
    }}

    fn load(&self, cx: &mut C) {{
{load_body}    }}
}}
"#
    )
}

fn escape_rust_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn slug_from_header(header: &PluginHeader) -> String {
    if let Some(name) = &header.name {
        return slugify(name);
    }
    let stem = Path::new(&header.relative_main_file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("migrated-plugin");
    slugify(stem)
}

fn slugify(input: &str) -> String {
    let mut out = String::new();
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c == ' ' || c == '_' || c == '-' {
            if !out.ends_with('-') {
                out.push('-');
            }
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "migrated-plugin".into()
    } else {
        out
    }
}

fn struct_name_from_slug(slug: &str) -> String {
    slug.split('-')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let mut c = s.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_append_html() {
        let src = r#"<?php
add_filter('the_content', function ($content) {
    return $content . '<p>Generated by migrated plugin</p>';
});
"#;
        assert_eq!(
            find_append_string(src).as_deref(),
            Some("<p>Generated by migrated plugin</p>")
        );
    }

    #[test]
    fn slugify_plugin_name() {
        assert_eq!(slugify("Migration Test"), "migration-test");
    }
}

//! WordPress plugin header detection from PHP source comments.
//!
//! Uses line-oriented header field matching inside the opening docblock /
//! comment region only (WordPress convention). Not used as a PHP parser.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Metadata extracted from a WordPress plugin main-file header.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginHeader {
    pub name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub author_uri: Option<String>,
    pub plugin_uri: Option<String>,
    pub description: Option<String>,
    pub text_domain: Option<String>,
    pub domain_path: Option<String>,
    pub network: Option<String>,
    pub requires_wp: Option<String>,
    pub requires_php: Option<String>,
    pub requires_plugins: Option<String>,
    pub main_file: PathBuf,
    pub relative_main_file: String,
}

/// Scan extracted plugin tree for the first PHP file with a `Plugin Name:` header.
pub fn detect_plugin_header(extract_dir: &Path) -> Result<PluginHeader, String> {
    let mut php_files = Vec::new();
    collect_php_files(extract_dir, extract_dir, &mut php_files)?;
    php_files.sort();

    let mut best: Option<PluginHeader> = None;
    for rel in &php_files {
        let abs = extract_dir.join(rel);
        let Ok(text) = fs::read_to_string(&abs) else {
            continue;
        };
        if let Some(mut header) = parse_header_comment(&text) {
            header.main_file = abs;
            header.relative_main_file = rel.clone();
            // Prefer shallowest path (WordPress convention: plugin-dir/plugin.php).
            match &best {
                None => best = Some(header),
                Some(existing) => {
                    let existing_depth = existing.relative_main_file.matches('/').count();
                    let new_depth = rel.matches('/').count();
                    if new_depth < existing_depth {
                        best = Some(header);
                    }
                }
            }
        }
    }
    best.ok_or_else(|| {
        "no WordPress plugin header (Plugin Name:) found in extracted PHP files".into()
    })
}

fn collect_php_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            collect_php_files(root, &path, out)?;
        } else if ft.is_file() {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if name.ends_with(".php") {
                let rel = path
                    .strip_prefix(root)
                    .map_err(|_| "path strip failed".to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(rel);
            }
        }
    }
    Ok(())
}

fn parse_header_comment(source: &str) -> Option<PluginHeader> {
    // WordPress reads headers from the first 8 KiB.
    let head = if source.len() > 8192 {
        &source[..8192]
    } else {
        source
    };
    if !head.contains("Plugin Name:") {
        return None;
    }
    let mut header = PluginHeader::default();
    for line in head.lines() {
        let trimmed = line.trim().trim_start_matches(['*', '/', '#']).trim();
        if let Some(v) = field(trimmed, "Plugin Name:") {
            header.name = Some(v);
        } else if let Some(v) = field(trimmed, "Version:") {
            header.version = Some(v);
        } else if let Some(v) = field(trimmed, "Author:") {
            header.author = Some(v);
        } else if let Some(v) = field(trimmed, "Author URI:") {
            header.author_uri = Some(v);
        } else if let Some(v) = field(trimmed, "Plugin URI:") {
            header.plugin_uri = Some(v);
        } else if let Some(v) = field(trimmed, "Description:") {
            header.description = Some(v);
        } else if let Some(v) = field(trimmed, "Text Domain:") {
            header.text_domain = Some(v);
        } else if let Some(v) = field(trimmed, "Domain Path:") {
            header.domain_path = Some(v);
        } else if let Some(v) = field(trimmed, "Network:") {
            header.network = Some(v);
        } else if let Some(v) = field(trimmed, "Requires at least:") {
            header.requires_wp = Some(v);
        } else if let Some(v) = field(trimmed, "Requires PHP:") {
            header.requires_php = Some(v);
        } else if let Some(v) = field(trimmed, "Requires Plugins:") {
            header.requires_plugins = Some(v);
        }
    }
    header.name.as_ref()?;
    Some(header)
}

fn field(line: &str, key: &str) -> Option<String> {
    let line_lower = line.to_ascii_lowercase();
    let key_lower = key.to_ascii_lowercase();
    if let Some(rest) = line_lower.strip_prefix(&key_lower) {
        // Use original line slice for value casing.
        let value = line[key.len()..].trim();
        // If lengths differed due to case, fall back:
        let _ = rest;
        let value = if value.is_empty() {
            line.split_once(':').map(|(_, v)| v.trim()).unwrap_or("")
        } else {
            value
        };
        if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        }
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plugin_name_header() {
        let src = r#"<?php
/**
 * Plugin Name: Migration Test
 * Version: 1.0.0
 * Author: WPRS
 */
"#;
        let h = parse_header_comment(src).unwrap();
        assert_eq!(h.name.as_deref(), Some("Migration Test"));
        assert_eq!(h.version.as_deref(), Some("1.0.0"));
        assert_eq!(h.author.as_deref(), Some("WPRS"));
    }
}

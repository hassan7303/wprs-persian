//! Compatibility classification against the real `wprs-sdk` API surface.
//!
//! Catalog entries are derived only from APIs that exist in `wprs-sdk`
//! (hooks, options, shortcodes, formatting). Unknown calls are UNKNOWN — never
//! invented as supported.

use crate::analyze::{FindingKind, PhpAnalysis, SourceFinding};
use serde::{Deserialize, Serialize};

/// Compatibility classification for a single finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CompatClass {
    Supported,
    Partial,
    Missing,
    Unsupported,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatFinding {
    pub file: String,
    pub line: usize,
    pub detected_api: String,
    pub classification: CompatClass,
    pub wprs_equivalent: Option<String>,
    pub required_migration: String,
    pub reason: String,
    pub source_kind: String,
}

#[derive(Clone, Copy)]
struct CatalogEntry {
    php_api: &'static str,
    class: CompatClass,
    wprs: Option<&'static str>,
    migration: &'static str,
    reason: &'static str,
}

/// Catalog of WordPress / PHP APIs mapped to verified `wprs-sdk` capabilities.
const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        php_api: "add_filter",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::hooks::add_filter / add_filter_dynamic"),
        migration: "Register typed or dynamic filter in Plugin::load",
        reason: "wprs-sdk exposes add_filter with typed hooks including THE_CONTENT",
    },
    CatalogEntry {
        php_api: "add_action",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::hooks::add_action / add_action_dynamic"),
        migration: "Register typed or dynamic action in Plugin::load",
        reason: "wprs-sdk exposes add_action for core and dynamic hooks",
    },
    CatalogEntry {
        php_api: "apply_filters",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::hooks::apply_filters"),
        migration: "Call apply_filters with the matching typed hook",
        reason: "SDK apply_filters mirrors WordPress filter application",
    },
    CatalogEntry {
        php_api: "do_action",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::hooks::do_action"),
        migration: "Call do_action / do_action_ref_array equivalents",
        reason: "SDK do_action mirrors WordPress actions",
    },
    CatalogEntry {
        php_api: "remove_filter",
        class: CompatClass::Partial,
        wprs: Some("wprs_sdk::hooks::remove_hook"),
        migration: "Retain HookHandle from add_filter and call remove_hook",
        reason: "Removal uses handle-based remove_hook rather than callback identity",
    },
    CatalogEntry {
        php_api: "remove_action",
        class: CompatClass::Partial,
        wprs: Some("wprs_sdk::hooks::remove_hook"),
        migration: "Retain HookHandle from add_action and call remove_hook",
        reason: "Removal uses handle-based remove_hook rather than callback identity",
    },
    CatalogEntry {
        php_api: "get_option",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::options::get_option / get_option_as"),
        migration: "Replace with get_option or get_option_as",
        reason: "Options helpers are part of wprs-sdk",
    },
    CatalogEntry {
        php_api: "update_option",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::options::update_option"),
        migration: "Replace with update_option",
        reason: "Options write helpers are part of wprs-sdk",
    },
    CatalogEntry {
        php_api: "add_option",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::options::add_option"),
        migration: "Replace with add_option",
        reason: "Options write helpers are part of wprs-sdk",
    },
    CatalogEntry {
        php_api: "delete_option",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::options::delete_option"),
        migration: "Replace with delete_option",
        reason: "Options delete helper is part of wprs-sdk",
    },
    CatalogEntry {
        php_api: "add_shortcode",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::register_shortcode"),
        migration: "Register ShortcodeRegistration in Plugin::load",
        reason: "SDK register_shortcode maps to host shortcode table",
    },
    CatalogEntry {
        php_api: "esc_html",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::formatting::esc_html"),
        migration: "Use esc_html from the SDK prelude",
        reason: "Formatting helpers are re-exported by wprs-sdk",
    },
    CatalogEntry {
        php_api: "esc_attr",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::formatting::esc_attr"),
        migration: "Use esc_attr from the SDK prelude",
        reason: "Formatting helpers are re-exported by wprs-sdk",
    },
    CatalogEntry {
        php_api: "esc_url",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::formatting::esc_url"),
        migration: "Use esc_url from the SDK prelude",
        reason: "Formatting helpers are re-exported by wprs-sdk",
    },
    CatalogEntry {
        php_api: "sanitize_text_field",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::formatting::sanitize_text_field"),
        migration: "Use sanitize_text_field from the SDK",
        reason: "Sanitize helpers are part of wprs-sdk formatting",
    },
    CatalogEntry {
        php_api: "wp_strip_all_tags",
        class: CompatClass::Supported,
        wprs: Some("wprs_sdk::formatting::wp_strip_all_tags"),
        migration: "Use wp_strip_all_tags",
        reason: "Present in wprs-sdk formatting module",
    },
    CatalogEntry {
        php_api: "register_rest_route",
        class: CompatClass::Missing,
        wprs: None,
        migration: "Manual REST controller in wprs-rest or host extension; no generic SDK route helper",
        reason: "wprs-sdk has REST post field registration only, not arbitrary routes",
    },
    CatalogEntry {
        php_api: "register_post_type",
        class: CompatClass::Missing,
        wprs: None,
        migration: "Manual model/query integration required",
        reason: "No CPT registration API in wprs-sdk PluginHost surface",
    },
    CatalogEntry {
        php_api: "wp_schedule_event",
        class: CompatClass::Missing,
        wprs: None,
        migration: "Use wprs-cron from core carefully; not exposed via SDK plugin helpers",
        reason: "Cron scheduling is not part of the published SDK plugin API",
    },
    CatalogEntry {
        php_api: "wp_schedule_single_event",
        class: CompatClass::Missing,
        wprs: None,
        migration: "Manual cron integration required",
        reason: "Cron scheduling is not part of the published SDK plugin API",
    },
    CatalogEntry {
        php_api: "$wpdb",
        class: CompatClass::Unsupported,
        wprs: None,
        migration: "Rewrite data access against typed host/query APIs; no automatic migration",
        reason: "Direct $wpdb access cannot be safely auto-migrated",
    },
    CatalogEntry {
        php_api: "eval",
        class: CompatClass::Unsupported,
        wprs: None,
        migration: "Remove eval; rewrite logic in Rust",
        reason: "Dynamic code execution is unsupported",
    },
    CatalogEntry {
        php_api: "create_function",
        class: CompatClass::Unsupported,
        wprs: None,
        migration: "Replace with a named Rust closure/function",
        reason: "create_function is removed in modern PHP and unsupported here",
    },
    CatalogEntry {
        php_api: "variable_function_call",
        class: CompatClass::Unsupported,
        wprs: None,
        migration: "Replace with static function calls",
        reason: "Variable callables cannot be resolved statically",
    },
    CatalogEntry {
        php_api: "variable_variable",
        class: CompatClass::Unsupported,
        wprs: None,
        migration: "Replace with explicit bindings",
        reason: "Variable-variables cannot be migrated automatically",
    },
];

/// Classify every analysis finding against the SDK catalog.
pub fn classify_analysis(analysis: &PhpAnalysis) -> Vec<CompatFinding> {
    let mut out = Vec::new();
    for finding in &analysis.findings {
        out.push(classify_finding(finding));
    }
    // Deduplicate identical (file,line,api,class) rows while preserving order.
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| {
        seen.insert((
            f.file.clone(),
            f.line,
            f.detected_api.clone(),
            format!("{:?}", f.classification),
        ))
    });
    out
}

fn classify_finding(finding: &SourceFinding) -> CompatFinding {
    let api_key = catalog_key(finding);
    if let Some(entry) = CATALOG.iter().find(|e| e.php_api == api_key) {
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: display_api(finding),
            classification: entry.class,
            wprs_equivalent: entry.wprs.map(str::to_string),
            required_migration: entry.migration.to_string(),
            reason: entry.reason.to_string(),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    // Hook-specific: add_filter:the_content is SUPPORTED via THE_CONTENT constant.
    if finding.kind == FindingKind::HookRegistration {
        if let Some(hook) = finding.name.split_once(':').map(|(_, h)| h)
            && hook == "the_content"
        {
            return CompatFinding {
                file: finding.file.clone(),
                line: finding.line,
                detected_api: finding.name.clone(),
                classification: CompatClass::Supported,
                wprs_equivalent: Some("wprs_sdk::hooks::THE_CONTENT + add_filter".into()),
                required_migration: "add_filter(cx, hooks::THE_CONTENT, priority, callback)".into(),
                reason: "THE_CONTENT is a typed FilterHook in wprs-sdk".into(),
                source_kind: format!("{:?}", finding.kind),
            };
        }
        if finding.name.contains(":<dynamic>") {
            return CompatFinding {
                file: finding.file.clone(),
                line: finding.line,
                detected_api: finding.name.clone(),
                classification: CompatClass::Unsupported,
                wprs_equivalent: Some("add_filter_dynamic / add_action_dynamic".into()),
                required_migration: "Resolve dynamic hook names manually before codegen".into(),
                reason: "Hook name is not a static string".into(),
                source_kind: format!("{:?}", finding.kind),
            };
        }
        // Other static hooks: PARTIAL via dynamic registration.
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: finding.name.clone(),
            classification: CompatClass::Partial,
            wprs_equivalent: Some("add_filter_dynamic / add_action_dynamic".into()),
            required_migration: "Use dynamic hook helpers; typed constant may be missing".into(),
            reason: "Hook name is static but may lack a typed SDK constant".into(),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    if finding.kind == FindingKind::DynamicFeature {
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: finding.name.clone(),
            classification: CompatClass::Unsupported,
            wprs_equivalent: None,
            required_migration: "Rewrite without dynamic PHP features".into(),
            reason: finding.detail.clone(),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    if finding.kind == FindingKind::DatabaseAccess {
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: finding.name.clone(),
            classification: CompatClass::Unsupported,
            wprs_equivalent: None,
            required_migration: "Rewrite data access; no $wpdb auto-migration".into(),
            reason: "Direct database access is unsupported for automatic migration".into(),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    if matches!(
        finding.kind,
        FindingKind::RestRoute | FindingKind::CustomPostType | FindingKind::CronTask
    ) {
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: display_api(finding),
            classification: CompatClass::Missing,
            wprs_equivalent: None,
            required_migration: "Manual implementation required; no SDK helper in v1".into(),
            reason: format!("{:?} has no direct wprs-sdk plugin helper", finding.kind),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    if finding.kind == FindingKind::AjaxHandler {
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: display_api(finding),
            classification: CompatClass::Missing,
            wprs_equivalent: None,
            required_migration: "Implement admin-ajax handler in host; not auto-generated".into(),
            reason: "AJAX handlers are not covered by wprs-sdk shortcode/hook helpers alone".into(),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    if finding.kind == FindingKind::Shortcode {
        return CompatFinding {
            file: finding.file.clone(),
            line: finding.line,
            detected_api: format!("add_shortcode:{}", finding.name),
            classification: CompatClass::Supported,
            wprs_equivalent: Some("wprs_sdk::register_shortcode".into()),
            required_migration: "register_shortcode with a Rust callback".into(),
            reason: "Shortcode registration is supported by the SDK".into(),
            source_kind: format!("{:?}", finding.kind),
        };
    }

    CompatFinding {
        file: finding.file.clone(),
        line: finding.line,
        detected_api: display_api(finding),
        classification: CompatClass::Unknown,
        wprs_equivalent: None,
        required_migration: "Manual inspection required".into(),
        reason: "API is not present in the verified wprs-sdk compatibility catalog".into(),
        source_kind: format!("{:?}", finding.kind),
    }
}

fn catalog_key(finding: &SourceFinding) -> String {
    if finding.kind == FindingKind::HookRegistration {
        finding
            .name
            .split_once(':')
            .map(|(api, _)| api.to_string())
            .unwrap_or_else(|| finding.name.clone())
    } else {
        finding.name.to_ascii_lowercase()
    }
}

fn display_api(finding: &SourceFinding) -> String {
    finding.name.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::analyze_source_string;

    #[test]
    fn classifies_the_content_filter_as_supported() {
        let src = r#"<?php
add_filter('the_content', function ($content) {
    return $content . '<p>x</p>';
});
"#;
        let (_, findings) = analyze_source_string("t.php", src).unwrap();
        let analysis = PhpAnalysis {
            findings,
            ..Default::default()
        };
        let classified = classify_analysis(&analysis);
        assert!(
            classified.iter().any(|c| {
                c.detected_api.contains("the_content")
                    && c.classification == CompatClass::Supported
            }),
            "{classified:?}"
        );
    }
}

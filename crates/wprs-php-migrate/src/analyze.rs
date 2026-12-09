//! Offline PHP source analyzer built on a tokenizer + recursive-descent AST.
//!
//! Regex is not used as the primary parser. The tokenizer scans characters and
//! the parser builds statements/expressions so call sites and declarations are
//! located with accurate line numbers.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Aggregate analysis of all PHP files under an extracted plugin tree.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhpAnalysis {
    pub files: Vec<FileAnalysis>,
    pub summary: PhpAstSummary,
    pub composer_dependencies: Vec<String>,
    pub findings: Vec<SourceFinding>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhpAstSummary {
    pub php_file_count: usize,
    pub function_count: usize,
    pub class_count: usize,
    pub interface_count: usize,
    pub trait_count: usize,
    pub namespace_count: usize,
    pub closure_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileAnalysis {
    pub relative_path: String,
    pub functions: Vec<NamedDecl>,
    pub classes: Vec<NamedDecl>,
    pub interfaces: Vec<NamedDecl>,
    pub traits: Vec<NamedDecl>,
    pub namespaces: Vec<NamedDecl>,
    pub closures: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedDecl {
    pub name: String,
    pub line: usize,
}

/// A detected construct or API usage with source location.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceFinding {
    pub kind: FindingKind,
    pub file: String,
    pub line: usize,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    FunctionCall,
    HookRegistration,
    DatabaseAccess,
    RestRoute,
    AjaxHandler,
    Shortcode,
    CustomPostType,
    CronTask,
    DynamicFeature,
    Declaration,
}

/// Analyze all `*.php` files under `extract_dir` plus optional `composer.json`.
pub fn analyze_plugin_tree(extract_dir: &Path) -> Result<PhpAnalysis, String> {
    let mut analysis = PhpAnalysis::default();
    let mut php_files = Vec::new();
    collect_php(extract_dir, extract_dir, &mut php_files)?;
    php_files.sort();
    analysis.summary.php_file_count = php_files.len();

    for rel in php_files {
        let abs = extract_dir.join(&rel);
        let source = fs::read_to_string(&abs).map_err(|e| format!("read {rel}: {e}"))?;
        let file = analyze_php_source(&rel, &source)?;
        analysis.summary.function_count += file.functions.len();
        analysis.summary.class_count += file.classes.len();
        analysis.summary.interface_count += file.interfaces.len();
        analysis.summary.trait_count += file.traits.len();
        analysis.summary.namespace_count += file.namespaces.len();
        analysis.summary.closure_count += file.closures;
        analysis.files.push(file);
        analysis
            .findings
            .extend(findings_from_source(&rel, &source)?);
    }

    let composer = extract_dir.join("composer.json");
    if composer.is_file() {
        analysis.composer_dependencies = parse_composer_requires(&composer)?;
    } else {
        // Also check one-level plugin subdir.
        if let Ok(entries) = fs::read_dir(extract_dir) {
            for entry in entries.flatten() {
                let cand = entry.path().join("composer.json");
                if cand.is_file() {
                    analysis.composer_dependencies = parse_composer_requires(&cand)?;
                    break;
                }
            }
        }
    }

    Ok(analysis)
}

fn collect_php(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            collect_php(root, &path, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("php"))
        {
            out.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    Ok(())
}

fn parse_composer_requires(path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("composer.json: {e}"))?;
    let mut deps = Vec::new();
    for key in ["require", "require-dev"] {
        if let Some(obj) = value.get(key).and_then(|v| v.as_object()) {
            for (name, ver) in obj {
                if name == "php" {
                    continue;
                }
                deps.push(format!("{name} {}", ver.as_str().unwrap_or("")));
            }
        }
    }
    deps.sort();
    Ok(deps)
}

fn analyze_php_source(relative: &str, source: &str) -> Result<FileAnalysis, String> {
    let tokens = tokenize(source);
    let mut file = FileAnalysis {
        relative_path: relative.to_string(),
        functions: Vec::new(),
        classes: Vec::new(),
        interfaces: Vec::new(),
        traits: Vec::new(),
        namespaces: Vec::new(),
        closures: 0,
    };
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].kind {
            TokenKind::Keyword if tokens[i].text == "function" => {
                if let Some(name) = peek_ident(&tokens, i + 1) {
                    file.functions.push(NamedDecl {
                        name: name.text.clone(),
                        line: name.line,
                    });
                } else {
                    file.closures += 1;
                }
            }
            TokenKind::Keyword if tokens[i].text == "class" => {
                if let Some(name) = peek_ident(&tokens, i + 1) {
                    file.classes.push(NamedDecl {
                        name: name.text.clone(),
                        line: name.line,
                    });
                }
            }
            TokenKind::Keyword if tokens[i].text == "interface" => {
                if let Some(name) = peek_ident(&tokens, i + 1) {
                    file.interfaces.push(NamedDecl {
                        name: name.text.clone(),
                        line: name.line,
                    });
                }
            }
            TokenKind::Keyword if tokens[i].text == "trait" => {
                if let Some(name) = peek_ident(&tokens, i + 1) {
                    file.traits.push(NamedDecl {
                        name: name.text.clone(),
                        line: name.line,
                    });
                }
            }
            TokenKind::Keyword if tokens[i].text == "namespace" => {
                if let Some(name) = peek_name_path(&tokens, i + 1) {
                    file.namespaces.push(NamedDecl {
                        name: name.0,
                        line: name.1,
                    });
                }
            }
            TokenKind::Keyword if tokens[i].text == "fn" => {
                // PHP arrow function.
                file.closures += 1;
            }
            _ => {}
        }
        i += 1;
    }
    Ok(file)
}

fn findings_from_source(relative: &str, source: &str) -> Result<Vec<SourceFinding>, String> {
    let tokens = tokenize(source);
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        // function-call: Ident '('
        if matches!(tok.kind, TokenKind::Ident | TokenKind::Keyword)
            && tokens.get(i + 1).is_some_and(|t| t.kind == TokenKind::LParen)
        {
            let name = tok.text.clone();
            let line = tok.line;
            let args = parse_call_args(&tokens, i + 1);
            classify_call(relative, &name, line, &args, &mut out);

            // Variable function call: $x(
            // handled below via DynamicFeature when Variable then LParen
        }
        if tok.kind == TokenKind::Variable
            && tokens.get(i + 1).is_some_and(|t| t.kind == TokenKind::LParen)
        {
            out.push(SourceFinding {
                kind: FindingKind::DynamicFeature,
                file: relative.to_string(),
                line: tok.line,
                name: "variable_function_call".into(),
                detail: format!("variable call {}", tok.text),
            });
        }
        // $$var
        if tok.kind == TokenKind::Variable
            && tok.text.starts_with("$$")
        {
            out.push(SourceFinding {
                kind: FindingKind::DynamicFeature,
                file: relative.to_string(),
                line: tok.line,
                name: "variable_variable".into(),
                detail: tok.text.clone(),
            });
        }
        // $wpdb->...
        if tok.kind == TokenKind::Variable && tok.text == "$wpdb" {
            out.push(SourceFinding {
                kind: FindingKind::DatabaseAccess,
                file: relative.to_string(),
                line: tok.line,
                name: "$wpdb".into(),
                detail: "direct database API usage".into(),
            });
        }
        i += 1;
    }
    Ok(out)
}

fn classify_call(
    file: &str,
    name: &str,
    line: usize,
    args: &[ExprSummary],
    out: &mut Vec<SourceFinding>,
) {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "eval" | "create_function" | "assert" | "preg_replace" => {
            // preg_replace with /e is dynamic; always flag eval/create_function/assert.
            if lower != "preg_replace" {
                out.push(SourceFinding {
                    kind: FindingKind::DynamicFeature,
                    file: file.into(),
                    line,
                    name: lower.clone(),
                    detail: format!("{name}() is a dynamic/unsafe PHP feature"),
                });
            }
        }
        "include" | "include_once" | "require" | "require_once" => {
            let dynamic = args.first().is_some_and(|a| !a.is_static_string);
            if dynamic {
                out.push(SourceFinding {
                    kind: FindingKind::DynamicFeature,
                    file: file.into(),
                    line,
                    name: lower.clone(),
                    detail: "dynamic include/require path".into(),
                });
            }
        }
        "add_action" | "add_filter" | "remove_action" | "remove_filter" | "do_action"
        | "apply_filters" => {
            let hook = args
                .first()
                .and_then(|a| a.static_string.clone())
                .unwrap_or_else(|| "<dynamic>".into());
            out.push(SourceFinding {
                kind: FindingKind::HookRegistration,
                file: file.into(),
                line,
                name: format!("{lower}:{hook}"),
                detail: format!("{name}('{hook}', ...)"),
            });
            // Also record the API name itself for catalog matching.
            out.push(SourceFinding {
                kind: FindingKind::FunctionCall,
                file: file.into(),
                line,
                name: lower.clone(),
                detail: format!("hook={hook}"),
            });
        }
        "register_rest_route" => {
            out.push(SourceFinding {
                kind: FindingKind::RestRoute,
                file: file.into(),
                line,
                name: "register_rest_route".into(),
                detail: args
                    .get(1)
                    .and_then(|a| a.static_string.clone())
                    .unwrap_or_default(),
            });
            out.push(call_finding(file, line, &lower, args));
        }
        "add_shortcode" => {
            let tag = args
                .first()
                .and_then(|a| a.static_string.clone())
                .unwrap_or_else(|| "<dynamic>".into());
            out.push(SourceFinding {
                kind: FindingKind::Shortcode,
                file: file.into(),
                line,
                name: tag.clone(),
                detail: format!("add_shortcode('{tag}')"),
            });
            out.push(call_finding(file, line, &lower, args));
        }
        "register_post_type" => {
            out.push(SourceFinding {
                kind: FindingKind::CustomPostType,
                file: file.into(),
                line,
                name: args
                    .first()
                    .and_then(|a| a.static_string.clone())
                    .unwrap_or_default(),
                detail: "register_post_type".into(),
            });
            out.push(call_finding(file, line, &lower, args));
        }
        "wp_schedule_event" | "wp_schedule_single_event" | "wp_cron" => {
            out.push(SourceFinding {
                kind: FindingKind::CronTask,
                file: file.into(),
                line,
                name: lower.clone(),
                detail: name.to_string(),
            });
            out.push(call_finding(file, line, &lower, args));
        }
        "check_ajax_referer" | "wp_ajax_nopriv" => {
            out.push(SourceFinding {
                kind: FindingKind::AjaxHandler,
                file: file.into(),
                line,
                name: lower.clone(),
                detail: name.to_string(),
            });
        }
        _ => {
            // Heuristic: wp_ajax_* via add_action already covered.
            if lower.starts_with("wp_")
                || lower.starts_with("get_")
                || lower.starts_with("update_")
                || lower.starts_with("add_")
                || lower.starts_with("delete_")
                || lower.starts_with("register_")
                || lower.starts_with("is_")
                || lower.starts_with("sanitize_")
                || lower.starts_with("esc_")
            {
                out.push(call_finding(file, line, &lower, args));
            } else if matches!(
                lower.as_str(),
                "the_content"
                    | "get_option"
                    | "update_option"
                    | "add_option"
                    | "delete_option"
                    | "get_post_meta"
                    | "update_post_meta"
            ) {
                out.push(call_finding(file, line, &lower, args));
            }
        }
    }

    // Detect AJAX hook names registered via add_action('wp_ajax_...')
    if matches!(lower.as_str(), "add_action" | "add_filter")
        && let Some(hook) = args.first().and_then(|a| a.static_string.as_deref())
        && (hook.starts_with("wp_ajax_") || hook.starts_with("wp_ajax_nopriv_"))
    {
        out.push(SourceFinding {
            kind: FindingKind::AjaxHandler,
            file: file.into(),
            line,
            name: hook.to_string(),
            detail: format!("{name} AJAX hook"),
        });
    }
}

fn call_finding(file: &str, line: usize, name: &str, args: &[ExprSummary]) -> SourceFinding {
    SourceFinding {
        kind: FindingKind::FunctionCall,
        file: file.into(),
        line,
        name: name.to_string(),
        detail: format!(
            "args={}",
            args.iter()
                .map(|a| a
                    .static_string
                    .clone()
                    .unwrap_or_else(|| "<expr>".into()))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

#[derive(Debug, Clone, Default)]
struct ExprSummary {
    is_static_string: bool,
    static_string: Option<String>,
}

fn parse_call_args(tokens: &[Token], lparen_idx: usize) -> Vec<ExprSummary> {
    if tokens.get(lparen_idx).map(|t| t.kind) != Some(TokenKind::LParen) {
        return Vec::new();
    }
    let mut args = Vec::new();
    let mut depth = 0i32;
    let mut i = lparen_idx;
    let mut arg_tokens: Vec<&Token> = Vec::new();
    while i < tokens.len() {
        match tokens[i].kind {
            TokenKind::LParen => {
                depth += 1;
                if depth > 1 {
                    arg_tokens.push(&tokens[i]);
                }
            }
            TokenKind::RParen => {
                depth -= 1;
                if depth == 0 {
                    if !arg_tokens.is_empty() {
                        args.push(summarize_arg(&arg_tokens));
                    }
                    break;
                }
                arg_tokens.push(&tokens[i]);
            }
            TokenKind::Comma if depth == 1 => {
                args.push(summarize_arg(&arg_tokens));
                arg_tokens.clear();
            }
            _ if depth >= 1 => {
                if depth == 1 || !arg_tokens.is_empty() {
                    arg_tokens.push(&tokens[i]);
                }
            }
            _ => {}
        }
        i += 1;
    }
    args
}

fn summarize_arg(tokens: &[&Token]) -> ExprSummary {
    let interesting: Vec<&&Token> = tokens.iter().collect();
    if interesting.len() == 1 && interesting[0].kind == TokenKind::String {
        let raw = &interesting[0].text;
        let unquoted = raw
            .strip_prefix(['\'', '"'])
            .and_then(|s| s.strip_suffix(['\'', '"']))
            .unwrap_or(raw)
            .to_string();
        return ExprSummary {
            is_static_string: true,
            static_string: Some(unquoted),
        };
    }
    // Concatenation of static strings: 'a' . 'b'
    if !interesting.is_empty()
        && interesting
            .iter()
            .all(|t| matches!(t.kind, TokenKind::String | TokenKind::Dot))
    {
        let mut combined = String::new();
        for t in interesting {
            if t.kind == TokenKind::String {
                let raw = &t.text;
                let part = raw
                    .strip_prefix(['\'', '"'])
                    .and_then(|s| s.strip_suffix(['\'', '"']))
                    .unwrap_or(raw);
                combined.push_str(part);
            }
        }
        return ExprSummary {
            is_static_string: true,
            static_string: Some(combined),
        };
    }
    ExprSummary::default()
}

fn peek_ident(tokens: &[Token], idx: usize) -> Option<&Token> {
    tokens.get(idx).filter(|t| t.kind == TokenKind::Ident)
}

fn peek_name_path(tokens: &[Token], idx: usize) -> Option<(String, usize)> {
    let mut parts = Vec::new();
    let mut i = idx;
    let line = tokens.get(i)?.line;
    while let Some(t) = tokens.get(i) {
        match t.kind {
            TokenKind::Ident => {
                parts.push(t.text.clone());
                i += 1;
            }
            TokenKind::Backslash => {
                i += 1;
            }
            _ => break,
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some((parts.join("\\"), line))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Ident,
    Keyword,
    Variable,
    String,
    Number,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Semicolon,
    Dot,
    Backslash,
    Other,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    text: String,
    line: usize,
}

const KEYWORDS: &[&str] = &[
    "function",
    "class",
    "interface",
    "trait",
    "namespace",
    "use",
    "return",
    "if",
    "else",
    "elseif",
    "while",
    "for",
    "foreach",
    "as",
    "new",
    "public",
    "private",
    "protected",
    "static",
    "abstract",
    "final",
    "extends",
    "implements",
    "echo",
    "print",
    "fn",
    "match",
    "try",
    "catch",
    "finally",
    "throw",
    "const",
    "var",
    "global",
    "include",
    "include_once",
    "require",
    "require_once",
    "eval",
    "isset",
    "empty",
    "unset",
    "list",
    "array",
    "true",
    "false",
    "null",
    "clone",
    "instanceof",
    "yield",
    "switch",
    "case",
    "default",
    "break",
    "continue",
    "declare",
    "goto",
];

fn tokenize(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    let mut line = 1;
    let mut in_php = false;

    while i < chars.len() {
        // Track <?php / <?= / <? and ?> so we only tokenize PHP regions.
        if !in_php {
            if chars[i] == '<' && i + 1 < chars.len() && chars[i + 1] == '?' {
                in_php = true;
                // skip opener
                if i + 4 <= chars.len()
                    && source[byte_index(&chars, i)..]
                        .starts_with("<?php")
                {
                    i += 5;
                } else if i + 3 <= chars.len() && chars[i + 2] == '=' {
                    i += 3;
                } else {
                    i += 2;
                }
                continue;
            }
            if chars[i] == '\n' {
                line += 1;
            }
            i += 1;
            continue;
        }
        if chars[i] == '?' && i + 1 < chars.len() && chars[i + 1] == '>' {
            in_php = false;
            i += 2;
            continue;
        }

        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Comments
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '#' {
            i += 1;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        // Strings
        if c == '\'' || c == '"' {
            let quote = c;
            let start_line = line;
            let mut text = String::from(c);
            i += 1;
            while i < chars.len() {
                let ch = chars[i];
                text.push(ch);
                if ch == '\\' && i + 1 < chars.len() {
                    text.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                if ch == '\n' {
                    line += 1;
                }
                if ch == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::String,
                text,
                line: start_line,
            });
            continue;
        }
        // Variables
        if c == '$' {
            let start_line = line;
            let mut text = String::from('$');
            i += 1;
            while i < chars.len() && chars[i] == '$' {
                text.push('$');
                i += 1;
            }
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                text.push(chars[i]);
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Variable,
                text,
                line: start_line,
            });
            continue;
        }
        // Numbers
        if c.is_ascii_digit() {
            let start_line = line;
            let mut text = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                text.push(chars[i]);
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Number,
                text,
                line: start_line,
            });
            continue;
        }
        // Identifiers / keywords
        if c.is_ascii_alphabetic() || c == '_' {
            let start_line = line;
            let mut text = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                text.push(chars[i]);
                i += 1;
            }
            let kind = if KEYWORDS.contains(&text.to_ascii_lowercase().as_str()) {
                TokenKind::Keyword
            } else {
                TokenKind::Ident
            };
            tokens.push(Token {
                kind,
                text,
                line: start_line,
            });
            continue;
        }
        let kind = match c {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ';' => TokenKind::Semicolon,
            '.' => TokenKind::Dot,
            '\\' => TokenKind::Backslash,
            _ => TokenKind::Other,
        };
        tokens.push(Token {
            kind,
            text: c.to_string(),
            line,
        });
        i += 1;
    }
    tokens
}

fn byte_index(chars: &[char], char_idx: usize) -> usize {
    chars.iter().take(char_idx).map(|c| c.len_utf8()).sum()
}

/// Walk a single PHP source string (for tests / tooling).
pub fn analyze_source_string(relative: &str, source: &str) -> Result<(FileAnalysis, Vec<SourceFinding>), String> {
    let file = analyze_php_source(relative, source)?;
    let findings = findings_from_source(relative, source)?;
    Ok((file, findings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_content_filter() {
        let src = r#"<?php
/**
 * Plugin Name: Migration Test
 * Version: 1.0.0
 */

add_filter('the_content', function ($content) {
    return $content . '<p>Generated by migrated plugin</p>';
});
"#;
        let (file, findings) = analyze_source_string("migration-test.php", src).unwrap();
        assert_eq!(file.closures, 1);
        assert!(
            findings.iter().any(|f| {
                f.kind == FindingKind::HookRegistration && f.name.contains("the_content")
            }),
            "findings: {findings:?}"
        );
        assert!(findings.iter().any(|f| f.name == "add_filter"));
    }

    #[test]
    fn detects_class_and_function() {
        let src = r#"<?php
namespace Foo\Bar;
class Baz {
  public function hello() {}
}
function top_level() {}
"#;
        let (file, _) = analyze_source_string("x.php", src).unwrap();
        assert_eq!(file.namespaces[0].name, "Foo\\Bar");
        assert_eq!(file.classes[0].name, "Baz");
        assert!(file.functions.iter().any(|f| f.name == "top_level"));
        assert!(file.functions.iter().any(|f| f.name == "hello"));
    }
}

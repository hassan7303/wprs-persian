//! Full WoodMart theme options catalog for the RTL Rust theme.
//!
//! Defaults are generated from `woodmart/inc/admin/settings/*.php` (664 unique
//! option ids). Runtime overrides live in `wp_options` key [`OPTION_THEME`].

use serde_json::{Map, Value as JsonValue};
use wprs_options::{OptionsContext, OptionsWriteContext};
use wprs_php::Value;

pub const OPTION_THEME: &str = "woodmart_rtl_theme_options";
pub const OPTION_HEADER: &str = "woodmart_rtl_header_structure";

const DEFAULTS_JSON: &str = include_str!("../data/woodmart-options-defaults.json");

/// Merged theme options (defaults + saved overrides).
#[derive(Debug, Clone)]
pub struct ThemeOptions {
    pub map: Map<String, JsonValue>,
}

impl ThemeOptions {
    pub fn get(&self, id: &str) -> Option<&JsonValue> {
        self.map.get(id)
    }

    pub fn bool(&self, id: &str) -> bool {
        match self.get(id) {
            Some(JsonValue::Bool(b)) => *b,
            Some(JsonValue::String(s)) => s == "1" || s.eq_ignore_ascii_case("true") || s == "yes",
            Some(JsonValue::Number(n)) => n.as_i64().unwrap_or(0) != 0,
            _ => false,
        }
    }

    pub fn str(&self, id: &str) -> String {
        match self.get(id) {
            Some(JsonValue::String(s)) => s.clone(),
            Some(JsonValue::Number(n)) => n.to_string(),
            Some(JsonValue::Bool(true)) => "1".into(),
            Some(JsonValue::Bool(false)) => "0".into(),
            Some(JsonValue::Object(o)) => o
                .get("idle")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            _ => String::new(),
        }
    }

    pub fn color(&self, id: &str, fallback: &str) -> String {
        let v = self.str(id);
        if v.is_empty() {
            fallback.into()
        } else {
            v
        }
    }

    pub fn i64(&self, id: &str, fallback: i64) -> i64 {
        match self.get(id) {
            Some(JsonValue::Number(n)) => n.as_i64().unwrap_or(fallback),
            Some(JsonValue::String(s)) => s.parse().unwrap_or(fallback),
            _ => fallback,
        }
    }

    pub fn typography_family(&self, id: &str, fallback: &str) -> String {
        match self.get(id) {
            Some(JsonValue::Object(o)) => o
                .get("font-family")
                .and_then(|v| v.as_str())
                .unwrap_or(fallback)
                .to_string(),
            Some(JsonValue::Array(a)) => a
                .first()
                .and_then(|v| v.get("font-family"))
                .and_then(|v| v.as_str())
                .unwrap_or(fallback)
                .to_string(),
            _ => fallback.into(),
        }
    }

    pub fn typography_field(&self, id: &str, field: &str, fallback: &str) -> String {
        match self.get(id) {
            Some(JsonValue::Object(o)) => o
                .get(field)
                .and_then(|v| v.as_str())
                .unwrap_or(fallback)
                .to_string(),
            Some(JsonValue::Array(a)) => a
                .first()
                .and_then(|v| v.get(field))
                .and_then(|v| v.as_str())
                .unwrap_or(fallback)
                .to_string(),
            _ => fallback.into(),
        }
    }
}

fn defaults_map() -> Map<String, JsonValue> {
    serde_json::from_str::<Map<String, JsonValue>>(DEFAULTS_JSON).unwrap_or_default()
}

pub fn load_options<C: OptionsContext>(ctx: &mut C) -> ThemeOptions {
    let mut map = defaults_map();
    if let Ok(Value::String(bytes)) = wprs_options::get(ctx, OPTION_THEME, None) {
        if let Ok(JsonValue::Object(over)) = serde_json::from_slice::<JsonValue>(&bytes) {
            for (k, v) in over {
                map.insert(k, v);
            }
        }
    }
    // RTL site defaults that override upstream LTR WoodMart defaults.
    map.insert("dark_version".into(), JsonValue::Bool(false));
    if map
        .get("text-font")
        .and_then(|v| v.get("font-family"))
        .and_then(|v| v.as_str())
        == Some("System font stack")
    {
        if let Some(JsonValue::Object(o)) = map.get_mut("text-font") {
            o.insert("font-family".into(), JsonValue::String("Shabnam".into()));
        }
    }
    ThemeOptions { map }
}

pub fn save_options<C: OptionsWriteContext>(
    ctx: &mut C,
    options: &ThemeOptions,
) -> Result<(), String> {
    let json = serde_json::to_string(&options.map).map_err(|e| e.to_string())?;
    wprs_options::update(
        ctx,
        OPTION_THEME,
        Value::String(json.into_bytes()),
        &Value::Bool(true),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn option_ids() -> Vec<String> {
    defaults_map().keys().cloned().collect()
}

pub fn options_count() -> usize {
    defaults_map().len()
}

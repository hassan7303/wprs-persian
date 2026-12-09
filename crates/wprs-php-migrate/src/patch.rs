//! Reviewable integration patch for compile-time plugin wiring.
//!
//! Never applied automatically. The user must review and approve before
//! rebuilding WPRS.

use crate::codegen::GeneratedCrate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationPatch {
    pub slug: String,
    pub crate_name: String,
    pub struct_name: String,
    pub unified_diff: String,
    pub instructions: String,
}

/// Generate a unified diff describing the workspace wiring changes.
pub fn generate_integration_patch(generated: &GeneratedCrate) -> IntegrationPatch {
    let slug = &generated.slug;
    let crate_name = &generated.crate_name;
    let struct_name = &generated.struct_name;
    let member_path = format!("wp-content/plugins/{slug}");
    let dep_line = format!(
        "{crate_name} = {{ path = \"../../wp-content/plugins/{slug}\" }}"
    );
    let rust_name = crate_name.replace('-', "_");

    let unified_diff = format!(
        r#"diff --git a/Cargo.toml b/Cargo.toml
--- a/Cargo.toml
+++ b/Cargo.toml
@@
     "wp-content/plugins/wprs-security",
+    "{member_path}",
     "wp-content/themes/twentytwentyone",

diff --git a/crates/wprs/Cargo.toml b/crates/wprs/Cargo.toml
--- a/crates/wprs/Cargo.toml
+++ b/crates/wprs/Cargo.toml
@@
 wprs-plugin-security = {{ path = "../../wp-content/plugins/wprs-security" }}
+{dep_line}

diff --git a/crates/wprs/src/main.rs b/crates/wprs/src/main.rs
--- a/crates/wprs/src/main.rs
+++ b/crates/wprs/src/main.rs
@@
     registry
         .register(Arc::new(wprs_plugin_security::WprsSecurityPlugin))
         .expect("register WPRS Security plugin");
+    registry
+        .register(Arc::new({rust_name}::{struct_name}))
+        .expect("register migrated {slug} plugin");
     Arc::new(registry)
 }}
"#
    );

    let instructions = format!(
        "Review this patch, then:\n\
         1. Copy `generated/{slug}/` to `wp-content/plugins/{slug}/` in the WPRS source tree.\n\
         2. Apply the workspace wiring changes above (or `patch -p1 < integration.patch` after adjusting paths).\n\
         3. Run `cargo check -p {crate_name}` and `cargo build -p wprs` only after explicit approval.\n\
         4. Restart/redeploy the WPRS binary only after you approve.\n\
         Do not install Composer or Cargo dependencies from the uploaded PHP source."
    );

    IntegrationPatch {
        slug: slug.clone(),
        crate_name: crate_name.clone(),
        struct_name: struct_name.clone(),
        unified_diff,
        instructions,
    }
}

//! wp-admin/php-migrate.php — offline WordPress PHP plugin ZIP migration.
//!
//! Uploaded PHP is never executed. The screen extracts, analyzes, reports, and
//! may generate a reviewable Rust plugin crate + integration patch.
use super::page::{self, esc_attr, esc_html, nonce};
use super::routes::Screen;
use super::{Result, unsupported};
use crate::Ctx;
use wprs_feeds::Response;
use wprs_php::{Key, Value};

/// The screens this module serves.
pub(crate) const SCREENS: &[Screen] = &[Screen::get_post("php-migrate.php", serve)];

const NONCE_ACTION: &str = "wprs-php-migrate-upload";

pub(crate) fn serve(ctx: &mut Ctx, _pagenow: &'static str, query: &str) -> Result<Response> {
    let get = wprs_php::functions::parse_str(query.as_bytes()).ok_or("unparseable query")?;
    let mut admin = match super::screens::bootstrap(ctx, "php-migrate.php", "")? {
        Ok(admin) => admin,
        Err(denied) => return Ok(denied),
    };
    if !admin.can(ctx, "activate_plugins")? {
        return super::screens::die(
            ctx,
            &admin,
            "Sorry, you are not allowed to manage plugins for this site.",
            None,
            403,
        );
    }

    admin.title = "PHP Migration".into();
    admin.parent_file = "plugins.php".into();
    admin.submenu_file = Some("php-migrate.php".into());

    // Authenticated artifact download (never public static).
    if let Some(Value::String(job)) = get.get(&Key::from_bytes(b"job".to_vec()))
        && let Some(Value::String(artifact)) = get.get(&Key::from_bytes(b"download".to_vec()))
    {
        let job_id = String::from_utf8_lossy(job).into_owned();
        let artifact = String::from_utf8_lossy(artifact).into_owned();
        return serve_download(ctx, &admin, &job_id, &artifact);
    }

    let mut notice = String::new();
    let mut job_id_focus: Option<String> = None;

    if ctx.method == "POST" {
        let multipart = parse_plugin_multipart(ctx)?;
        let Some(mp) = multipart else {
            return unsupported("php-migrate.php POST without multipart body");
        };
        let nonce_val = mp
            .fields
            .iter()
            .rev()
            .find(|(k, _)| k == b"_wpnonce")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if !super::media_ajax::verify_nonce(ctx, &nonce_val, NONCE_ACTION)? {
            return super::options::nonce_ays(ctx, &admin, None);
        }
        let Some((_, zip_bytes)) = mp.zip_file.as_ref() else {
            notice = error_notice("Please select a plugin .zip file.");
            return render_page(ctx, &mut admin, &notice, None);
        };
        if zip_bytes.is_empty() {
            notice = error_notice("Please select a plugin .zip file.");
            return render_page(ctx, &mut admin, &notice, None);
        }
        let Some(root) = crate::login::INSTALL_ROOT.get() else {
            return unsupported("php-migrate.php without an installation root");
        };
        let options = wprs_php_migrate::MigrationOptions::new(root);
        match wprs_php_migrate::migrate_zip_bytes(zip_bytes, &options) {
            Ok(job) => {
                job_id_focus = Some(job.job_id.clone());
                notice = success_notice(&format!(
                    "Analyzed plugin ZIP. Job <code>{}</code> created. PHP was not executed.",
                    esc_html(ctx, job.job_id.as_bytes())?
                ));
            }
            Err(err) => {
                notice = error_notice(&format!("Migration failed: {}", err));
            }
        }
    }

    if job_id_focus.is_none()
        && let Some(Value::String(job)) = get.get(&Key::from_bytes(b"job".to_vec()))
    {
        job_id_focus = Some(String::from_utf8_lossy(job).into_owned());
    }

    render_page(ctx, &mut admin, &notice, job_id_focus.as_deref())
}

fn render_page(
    ctx: &mut Ctx,
    admin: &mut page::Admin,
    notice: &str,
    job_id: Option<&str>,
) -> Result<Response> {
    let menu_html = super::menu::output(ctx, admin)?;
    let mut body = page::header(ctx, admin, &menu_html)?;
    let action = crate::login::admin_url(ctx, "php-migrate.php", "admin")?;
    let action = super::page::esc_url(ctx, action.as_slice())?;
    let upload_nonce_raw = nonce(ctx, NONCE_ACTION)?;
    let upload_nonce = esc_attr(ctx, upload_nonce_raw.as_bytes())?;

    let mut out = String::from(
        "<div class=\"wrap\">\n<h1>PHP Plugin Migration</h1>\n\
         <p>Upload an ordinary WordPress plugin <code>.zip</code> for offline analysis and \
         optional native Rust codegen targeting <code>wprs-sdk</code>. \
         <strong>Uploaded PHP is never executed.</strong></p>\n",
    );
    out.push_str(notice);
    out.push_str(&format!(
        "<div class=\"upload-plugin\" style=\"margin:1em 0;padding:1em;border:1px solid #c3c4c7;background:#fff;\">\n\
         <form method=\"post\" enctype=\"multipart/form-data\" class=\"wp-upload-form\" action=\"{action}\">\n\
         <input type=\"hidden\" id=\"_wpnonce\" name=\"_wpnonce\" value=\"{upload_nonce}\" />\n\
         <p><label for=\"pluginzip\">Plugin zip file</label><br />\n\
         <input type=\"file\" id=\"pluginzip\" name=\"pluginzip\" accept=\".zip\" required /></p>\n\
         <p class=\"submit\"><input type=\"submit\" class=\"button button-primary\" value=\"Analyze &amp; Migrate\" /></p>\n\
         </form>\n\
         <p class=\"description\">Limits: 10&nbsp;MiB ZIP, 500 files, 50&nbsp;MiB uncompressed. Symlinks and path traversal are rejected.</p>\n\
         </div>\n"
    ));

    let Some(root) = crate::login::INSTALL_ROOT.get() else {
        out.push_str("<div class=\"notice notice-error\"><p>Installation root is not available.</p></div>\n");
        out.push_str("</div>\n");
        body.extend(out.into_bytes());
        body.extend(page::footer(ctx, admin)?);
        let headers = page::response_headers(ctx, admin)?;
        return Ok(Response {
            status: 200,
            headers,
            body,
        });
    };

    if let Some(job_id) = job_id {
        match wprs_php_migrate::pipeline::load_report(root, job_id) {
            Ok(report) => {
                out.push_str(&render_report_html(ctx, root, &report)?);
            }
            Err(err) => {
                out.push_str(&error_notice(&format!("Could not load job: {err}")));
            }
        }
    }

    let jobs = wprs_php_migrate::pipeline::list_jobs(root);
    if !jobs.is_empty() {
        out.push_str("<h2>Recent migration jobs</h2>\n<ul>\n");
        for id in jobs.iter().take(20) {
            let url = crate::login::admin_url(
                ctx,
                &format!("php-migrate.php?job={}", urlencode(id)),
                "admin",
            )?;
            let url = super::page::esc_url(ctx, url.as_slice())?;
            let id_esc = esc_html(ctx, id.as_bytes())?;
            out.push_str(&format!("<li><a href=\"{url}\"><code>{id_esc}</code></a></li>\n"));
        }
        out.push_str("</ul>\n");
    }

    out.push_str("</div>\n");
    body.extend(out.into_bytes());
    body.extend(page::footer(ctx, admin)?);
    let headers = page::response_headers(ctx, admin)?;
    Ok(Response {
        status: 200,
        headers,
        body,
    })
}

fn render_report_html(
    ctx: &mut Ctx,
    root: &std::path::Path,
    report: &wprs_php_migrate::MigrationReport,
) -> Result<String> {
    let mut out = String::from("<h2>Migration report</h2>\n");
    out.push_str("<table class=\"widefat striped\" style=\"max-width:960px\"><tbody>\n");
    row(
        &mut out,
        "Plugin",
        report.plugin.name.as_deref().unwrap_or("(unknown)"),
    );
    row(
        &mut out,
        "Version",
        report.plugin.version.as_deref().unwrap_or("—"),
    );
    row(
        &mut out,
        "Author",
        report.plugin.author.as_deref().unwrap_or("—"),
    );
    row(&mut out, "Main file", &report.plugin.main_file);
    row(
        &mut out,
        "PHP files",
        &report.summary.php_file_count.to_string(),
    );
    row(
        &mut out,
        "Functions",
        &report.summary.function_count.to_string(),
    );
    row(
        &mut out,
        "Classes",
        &report.summary.class_count.to_string(),
    );
    row(
        &mut out,
        "Closures",
        &report.summary.closure_count.to_string(),
    );
    if let Some(score) = report.compatibility_percent {
        row(&mut out, "Compatibility", &format!("{score}%"));
    } else {
        row(&mut out, "Compatibility", "not scored");
    }
    row(
        &mut out,
        "SUPPORTED / PARTIAL / MISSING / UNSUPPORTED / UNKNOWN",
        &format!(
            "{}/{}/{}/{}/{}",
            report.counts.supported,
            report.counts.partial,
            report.counts.missing,
            report.counts.unsupported,
            report.counts.unknown
        ),
    );
    out.push_str("</tbody></table>\n");
    out.push_str(&format!(
        "<p class=\"description\">{}</p>\n",
        esc_html(ctx, report.scoring_algorithm.as_bytes())?
    ));

    out.push_str("<h3>Downloads</h3>\n<ul>\n");
    for artifact in ["report.json", "report.md", "integration.patch", "original.zip"] {
        let path = wprs_php_migrate::pipeline::job_artifact_path(root, &report.job_id, artifact);
        if path.is_ok() {
            let url = crate::login::admin_url(
                ctx,
                &format!(
                    "php-migrate.php?job={}&download={}",
                    urlencode(&report.job_id),
                    urlencode(artifact)
                ),
                "admin",
            )?;
            let url = super::page::esc_url(ctx, url.as_slice())?;
            out.push_str(&format!(
                "<li><a href=\"{url}\"><code>{}</code></a></li>\n",
                esc_html(ctx, artifact.as_bytes())?
            ));
        }
    }
    out.push_str("</ul>\n");

    if let Some(slug) = &report.generated_crate_slug {
        out.push_str(&format!(
            "<div class=\"notice notice-info inline\"><p>Generated Rust crate slug: <code>{}</code> \
             (under the job <code>generated/</code> directory). Review <code>integration.patch</code> \
             before any rebuild. WPRS does not apply the patch or rebuild automatically.</p></div>\n",
            esc_html(ctx, slug.as_bytes())?
        ));
    }

    if !report.composer_dependencies.is_empty() {
        out.push_str("<h3>Composer dependencies</h3>\n<ul>\n");
        for dep in &report.composer_dependencies {
            out.push_str(&format!(
                "<li><code>{}</code></li>\n",
                esc_html(ctx, dep.as_bytes())?
            ));
        }
        out.push_str("</ul>\n");
    }

    out.push_str("<h3>Findings</h3>\n");
    out.push_str(
        "<table class=\"widefat striped\"><thead><tr>\
         <th>File</th><th>Line</th><th>API</th><th>Class</th><th>WPRS equivalent</th><th>Migration</th>\
         </tr></thead><tbody>\n",
    );
    for f in &report.findings {
        out.push_str(&format!(
            "<tr><td><code>{}</code></td><td>{}</td><td><code>{}</code></td><td>{:?}</td><td>{}</td><td>{}</td></tr>\n",
            esc_html(ctx, f.file.as_bytes())?,
            f.line,
            esc_html(ctx, f.detected_api.as_bytes())?,
            f.classification,
            esc_html(
                ctx,
                f.wprs_equivalent.as_deref().unwrap_or("—").as_bytes()
            )?,
            esc_html(ctx, f.required_migration.as_bytes())?,
        ));
    }
    out.push_str("</tbody></table>\n");

    if !report.manual_rewrite_requirements.is_empty() {
        out.push_str("<h3>Manual rewrite requirements</h3>\n<ul>\n");
        for req in &report.manual_rewrite_requirements {
            out.push_str(&format!("<li>{}</li>\n", esc_html(ctx, req.as_bytes())?));
        }
        out.push_str("</ul>\n");
    }

    if !report.codegen_notes.is_empty() {
        out.push_str("<h3>Codegen notes</h3>\n<ul>\n");
        for note in &report.codegen_notes {
            out.push_str(&format!("<li>{}</li>\n", esc_html(ctx, note.as_bytes())?));
        }
        out.push_str("</ul>\n");
    }

    Ok(out)
}

fn row(out: &mut String, label: &str, value: &str) {
    out.push_str(&format!(
        "<tr><th scope=\"row\">{label}</th><td>{value}</td></tr>\n"
    ));
}

fn serve_download(
    ctx: &mut Ctx,
    admin: &page::Admin,
    job_id: &str,
    artifact: &str,
) -> Result<Response> {
    let Some(root) = crate::login::INSTALL_ROOT.get() else {
        return unsupported("php-migrate download without installation root");
    };
    let path = match wprs_php_migrate::pipeline::job_artifact_path(root, job_id, artifact) {
        Ok(p) => p,
        Err(err) => {
            return super::screens::die(ctx, admin, &err, None, 404);
        }
    };
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut headers = page::response_headers(ctx, admin)?;
    let ctype = match artifact {
        "report.json" => "application/json; charset=utf-8",
        "report.md" => "text/markdown; charset=utf-8",
        "integration.patch" => "text/x-diff; charset=utf-8",
        "original.zip" => "application/zip",
        _ => "application/octet-stream",
    };
    headers.push(("Content-Type".into(), ctype.into()));
    headers.push((
        "Content-Disposition".into(),
        format!("attachment; filename=\"{artifact}\""),
    ));
    headers.push(("X-Content-Type-Options".into(), "nosniff".into()));
    Ok(Response {
        status: 200,
        headers,
        body: bytes,
    })
}

struct PluginMultipart {
    fields: Vec<(Vec<u8>, Vec<u8>)>,
    zip_file: Option<(Vec<u8>, Vec<u8>)>,
}

fn parse_plugin_multipart(ctx: &Ctx) -> Result<Option<PluginMultipart>> {
    let Some(content_type) = ctx.rest_body.1.as_ref() else {
        return Ok(None);
    };
    let is_multipart = content_type
        .split(|b| *b == b';')
        .next()
        .is_some_and(|t| t.trim_ascii().eq_ignore_ascii_case(b"multipart/form-data"));
    if !is_multipart {
        return Ok(None);
    }
    let Some(boundary) = header_param(content_type, "boundary") else {
        return unsupported("multipart bodies without a boundary");
    };
    let body = &ctx.rest_body.0;
    let delimiter = [b"--".as_slice(), &boundary].concat();
    let Some(start) = find_bytes(body, &delimiter) else {
        return unsupported("malformed multipart bodies");
    };
    let mut rest = &body[start + delimiter.len()..];
    let mut out = PluginMultipart {
        fields: Vec::new(),
        zip_file: None,
    };
    loop {
        if rest.starts_with(b"--") {
            break;
        }
        let rest_after = rest.strip_prefix(b"\r\n").unwrap_or(rest);
        let Some(head_end) = find_bytes(rest_after, b"\r\n\r\n") else {
            return unsupported("malformed multipart part headers");
        };
        let headers = &rest_after[..head_end];
        let content = &rest_after[head_end + 4..];
        let end_marker = [b"\r\n".as_slice(), &delimiter].concat();
        let Some(end) = find_bytes(content, &end_marker) else {
            return unsupported("unterminated multipart parts");
        };
        let value = &content[..end];
        rest = &content[end + end_marker.len()..];

        let mut disposition = None;
        for line in headers.split(|b| *b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let Some(colon) = line.iter().position(|b| *b == b':') else {
                continue;
            };
            if line[..colon]
                .trim_ascii()
                .eq_ignore_ascii_case(b"content-disposition")
            {
                disposition = Some(line[colon + 1..].trim_ascii().to_vec());
            }
        }
        let Some(disposition) = disposition else {
            continue;
        };
        let Some(name) = header_param(&disposition, "name") else {
            continue;
        };
        if let Some(filename) = header_param(&disposition, "filename") {
            if name == b"pluginzip" {
                out.zip_file = Some((filename, value.to_vec()));
            }
        } else {
            out.fields.push((name, value.to_vec()));
        }
    }
    Ok(Some(out))
}

fn header_param(header: &[u8], name: &str) -> Option<Vec<u8>> {
    let lower = header.to_ascii_lowercase();
    let needle = format!("{name}=");
    let idx = lower
        .windows(needle.len())
        .position(|w| w == needle.as_bytes())?;
    let mut rest = &header[idx + needle.len()..];
    if rest.first() == Some(&b'"') {
        rest = &rest[1..];
        let end = rest.iter().position(|b| *b == b'"')?;
        Some(rest[..end].to_vec())
    } else {
        let end = rest
            .iter()
            .position(|b| *b == b';' || *b == b' ' || *b == b'\r')
            .unwrap_or(rest.len());
        Some(rest[..end].to_vec())
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn error_notice(msg: &str) -> String {
    format!("<div class=\"notice notice-error\"><p>{msg}</p></div>\n")
}

fn success_notice(msg: &str) -> String {
    format!("<div class=\"notice notice-success is-dismissible\"><p>{msg}</p></div>\n")
}

fn urlencode(s: &str) -> String {
    String::from_utf8_lossy(&wprs_formatting::query_arg::urlencode(s.as_bytes())).into_owned()
}

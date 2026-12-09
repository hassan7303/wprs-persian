//! Secure ZIP extraction for untrusted WordPress plugin packages.
//!
//! Supports stored (0) and deflate (8) entries only. Rejects traversal,
//! absolute paths, symlinks, and oversized archives. Never executes contents.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

/// Default safety limits for untrusted plugin ZIPs.
#[derive(Debug, Clone, Copy)]
pub struct ArchiveLimits {
    pub max_compressed_bytes: u64,
    pub max_uncompressed_bytes: u64,
    pub max_files: usize,
    pub max_single_file_bytes: u64,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_compressed_bytes: 10 * 1024 * 1024,
            max_uncompressed_bytes: 50 * 1024 * 1024,
            max_files: 500,
            max_single_file_bytes: 2 * 1024 * 1024,
        }
    }
}

/// Result of a successful secure extraction.
#[derive(Debug, Clone)]
pub struct ExtractedArchive {
    pub job_dir: PathBuf,
    pub extract_dir: PathBuf,
    pub zip_path: PathBuf,
    pub zip_sha256: String,
    pub file_count: usize,
    pub uncompressed_bytes: u64,
}

#[derive(Debug)]
pub enum ArchiveError {
    Io(io::Error),
    InvalidZip(&'static str),
    TooLarge(&'static str),
    UnsafeEntry(String),
    LimitExceeded(String),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::InvalidZip(m) => write!(f, "invalid ZIP: {m}"),
            Self::TooLarge(m) => write!(f, "archive too large: {m}"),
            Self::UnsafeEntry(m) => write!(f, "unsafe archive entry: {m}"),
            Self::LimitExceeded(m) => write!(f, "limit exceeded: {m}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

impl From<io::Error> for ArchiveError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

const ZIP_LOCAL_SIG: u32 = 0x0403_4b50;
const ZIP_CENTRAL_SIG: u32 = 0x0201_4b50;
const ZIP_EOCD_SIG: u32 = 0x0605_4b50;
const MADE_BY_UNIX: u16 = 3;
const S_IFLNK: u32 = 0o120_000;

/// Extract `zip_bytes` into `job_dir` under `extracted/` and store `original.zip`.
pub fn extract_plugin_zip(
    zip_bytes: &[u8],
    job_dir: &Path,
    limits: ArchiveLimits,
) -> Result<ExtractedArchive, ArchiveError> {
    if zip_bytes.len() as u64 > limits.max_compressed_bytes {
        return Err(ArchiveError::TooLarge("compressed size exceeds limit"));
    }
    if zip_bytes.len() < 22 {
        return Err(ArchiveError::InvalidZip("file too small"));
    }
    // ZIP local header magic or empty archive still needs EOCD; accept PK\x03\x04 or EOCD-only.
    if !(zip_bytes.starts_with(b"PK\x03\x04") || zip_bytes.windows(4).any(|w| w == b"PK\x05\x06")) {
        return Err(ArchiveError::InvalidZip("missing ZIP signature"));
    }

    fs::create_dir_all(job_dir)?;
    let zip_path = job_dir.join("original.zip");
    {
        let mut f = File::create(&zip_path)?;
        f.write_all(zip_bytes)?;
    }
    let zip_sha256 = hex_sha256(zip_bytes);

    let extract_dir = job_dir.join("extracted");
    if extract_dir.exists() {
        fs::remove_dir_all(&extract_dir)?;
    }
    fs::create_dir_all(&extract_dir)?;

    let entries = parse_central_directory(zip_bytes)?;
    if entries.len() > limits.max_files {
        return Err(ArchiveError::LimitExceeded(format!(
            "file count {} exceeds limit {}",
            entries.len(),
            limits.max_files
        )));
    }

    let mut uncompressed_total = 0u64;
    let mut written_files = 0usize;

    for entry in &entries {
        validate_entry_path(&entry.name)?;
        if entry.is_symlink {
            return Err(ArchiveError::UnsafeEntry(format!(
                "symbolic link rejected: {}",
                entry.name
            )));
        }
        if entry.uncompressed_size > limits.max_single_file_bytes {
            return Err(ArchiveError::LimitExceeded(format!(
                "file {} exceeds single-file limit",
                entry.name
            )));
        }
        uncompressed_total = uncompressed_total
            .checked_add(entry.uncompressed_size)
            .ok_or(ArchiveError::TooLarge("uncompressed size overflow"))?;
        if uncompressed_total > limits.max_uncompressed_bytes {
            return Err(ArchiveError::TooLarge("uncompressed size exceeds limit"));
        }

        let dest = safe_join(&extract_dir, &entry.name)?;
        if entry.name.ends_with('/') {
            fs::create_dir_all(&dest)?;
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = inflate_entry(zip_bytes, entry)?;
        if data.len() as u64 != entry.uncompressed_size && entry.method != 0 {
            // Some producers lie about sizes; enforce decoded upper bound already checked.
            if data.len() as u64 > limits.max_single_file_bytes {
                return Err(ArchiveError::LimitExceeded(
                    "decoded file exceeds single-file limit".into(),
                ));
            }
        }
        let mut out = File::create(&dest)?;
        out.write_all(&data)?;
        written_files += 1;
    }

    Ok(ExtractedArchive {
        job_dir: job_dir.to_path_buf(),
        extract_dir,
        zip_path,
        zip_sha256,
        file_count: written_files,
        uncompressed_bytes: uncompressed_total,
    })
}

#[derive(Debug)]
struct ZipEntry {
    name: String,
    method: u16,
    compressed_size: u64,
    uncompressed_size: u64,
    local_header_offset: u64,
    is_symlink: bool,
}

fn parse_central_directory(data: &[u8]) -> Result<Vec<ZipEntry>, ArchiveError> {
    let eocd = find_eocd(data)?;
    let cd_offset = u32::from_le_bytes(data[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let cd_size = u32::from_le_bytes(data[eocd + 12..eocd + 16].try_into().unwrap()) as usize;
    let total_entries = u16::from_le_bytes(data[eocd + 10..eocd + 12].try_into().unwrap()) as usize;
    if cd_offset + cd_size > data.len() {
        return Err(ArchiveError::InvalidZip("central directory out of bounds"));
    }

    let mut entries = Vec::with_capacity(total_entries);
    let mut pos = cd_offset;
    let end = cd_offset + cd_size;
    while pos + 46 <= end {
        let sig = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap());
        if sig != ZIP_CENTRAL_SIG {
            break;
        }
        let version_made_by = u16::from_le_bytes(data[pos + 4..pos + 6].try_into().unwrap());
        let external_attr = u32::from_le_bytes(data[pos + 38..pos + 42].try_into().unwrap());
        let method = u16::from_le_bytes(data[pos + 10..pos + 12].try_into().unwrap());
        let compressed_size =
            u32::from_le_bytes(data[pos + 20..pos + 24].try_into().unwrap()) as u64;
        let uncompressed_size =
            u32::from_le_bytes(data[pos + 24..pos + 28].try_into().unwrap()) as u64;
        let name_len = u16::from_le_bytes(data[pos + 28..pos + 30].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(data[pos + 30..pos + 32].try_into().unwrap()) as usize;
        let comment_len = u16::from_le_bytes(data[pos + 32..pos + 34].try_into().unwrap()) as usize;
        let local_header_offset =
            u32::from_le_bytes(data[pos + 42..pos + 46].try_into().unwrap()) as u64;
        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end + extra_len + comment_len > data.len() {
            return Err(ArchiveError::InvalidZip("entry name out of bounds"));
        }
        let name = String::from_utf8_lossy(&data[name_start..name_end]).into_owned();
        let is_symlink = (version_made_by >> 8) == MADE_BY_UNIX
            && ((external_attr >> 16) & S_IFLNK) == S_IFLNK;
        entries.push(ZipEntry {
            name,
            method,
            compressed_size,
            uncompressed_size,
            local_header_offset,
            is_symlink,
        });
        pos = name_end + extra_len + comment_len;
    }
    Ok(entries)
}

fn find_eocd(data: &[u8]) -> Result<usize, ArchiveError> {
    // EOCD is at least 22 bytes; comment max 65535.
    let min_start = data.len().saturating_sub(22 + 65535);
    for i in (min_start..=data.len().saturating_sub(22)).rev() {
        if u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) == ZIP_EOCD_SIG {
            return Ok(i);
        }
    }
    Err(ArchiveError::InvalidZip("end of central directory not found"))
}

fn inflate_entry(data: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, ArchiveError> {
    let offset = entry.local_header_offset as usize;
    if offset + 30 > data.len() {
        return Err(ArchiveError::InvalidZip("local header out of bounds"));
    }
    let sig = u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
    if sig != ZIP_LOCAL_SIG {
        return Err(ArchiveError::InvalidZip("bad local header signature"));
    }
    let name_len = u16::from_le_bytes(data[offset + 26..offset + 28].try_into().unwrap()) as usize;
    let extra_len = u16::from_le_bytes(data[offset + 28..offset + 30].try_into().unwrap()) as usize;
    let data_start = offset + 30 + name_len + extra_len;
    let data_end = data_start + entry.compressed_size as usize;
    if data_end > data.len() {
        return Err(ArchiveError::InvalidZip("compressed data out of bounds"));
    }
    let payload = &data[data_start..data_end];
    match entry.method {
        0 => Ok(payload.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec(payload)
            .map_err(|_| ArchiveError::InvalidZip("deflate decode failed")),
        _ => Err(ArchiveError::InvalidZip(
            "unsupported compression method (only store/deflate)",
        )),
    }
}

fn validate_entry_path(name: &str) -> Result<(), ArchiveError> {
    if name.is_empty() {
        return Err(ArchiveError::UnsafeEntry("empty entry name".into()));
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err(ArchiveError::UnsafeEntry(format!(
            "absolute path rejected: {name}"
        )));
    }
    // Reject Windows drive paths and NUL.
    if name.contains('\0') || name.contains(':') {
        return Err(ArchiveError::UnsafeEntry(format!(
            "illegal characters in path: {name}"
        )));
    }
    let path = Path::new(name);
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => {}
            _ => {
                return Err(ArchiveError::UnsafeEntry(format!(
                    "path traversal rejected: {name}"
                )));
            }
        }
    }
    Ok(())
}

fn safe_join(base: &Path, relative: &str) -> Result<PathBuf, ArchiveError> {
    validate_entry_path(relative)?;
    let mut out = base.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => {
                return Err(ArchiveError::UnsafeEntry(format!(
                    "path traversal rejected: {relative}"
                )));
            }
        }
    }
    // Ensure result stays under base even if base is not yet canonical.
    let base_canon = fs::canonicalize(base).unwrap_or_else(|_| base.to_path_buf());
    if let Ok(out_canon) = fs::canonicalize(&out)
        && !out_canon.starts_with(&base_canon)
    {
        return Err(ArchiveError::UnsafeEntry(format!(
            "resolved path escapes extract dir: {relative}"
        )));
    }
    if !out.starts_with(base) {
        return Err(ArchiveError::UnsafeEntry(format!(
            "path escapes extract dir: {relative}"
        )));
    }
    Ok(out)
}

fn hex_sha256(bytes: &[u8]) -> String {
    crate::hash::sha256_hex(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_job() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("wprs-migrate-archive-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Minimal stored (method 0) ZIP with one file `plugin/main.php`.
    fn make_store_zip(name: &str, content: &[u8]) -> Vec<u8> {
        let mut local = Vec::new();
        local.extend_from_slice(&ZIP_LOCAL_SIG.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes()); // version needed
        local.extend_from_slice(&0u16.to_le_bytes()); // flags
        local.extend_from_slice(&0u16.to_le_bytes()); // method store
        local.extend_from_slice(&0u16.to_le_bytes()); // time
        local.extend_from_slice(&0u16.to_le_bytes()); // date
        local.extend_from_slice(&0u32.to_le_bytes()); // crc
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(name.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // extra
        local.extend_from_slice(name.as_bytes());
        local.extend_from_slice(content);
        let local_offset = 0u32;

        let mut central = Vec::new();
        central.extend_from_slice(&ZIP_CENTRAL_SIG.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // ver made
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
        central.extend_from_slice(&local_offset.to_le_bytes());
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
    fn extracts_simple_plugin_zip() {
        let job = tmp_job();
        let zip = make_store_zip(
            "migration-test/migration-test.php",
            b"<?php\n/**\n * Plugin Name: Migration Test\n */\n",
        );
        let extracted = extract_plugin_zip(&zip, &job, ArchiveLimits::default()).unwrap();
        assert_eq!(extracted.file_count, 1);
        let path = extracted
            .extract_dir
            .join("migration-test/migration-test.php");
        assert!(path.is_file());
        let _ = fs::remove_dir_all(job);
    }

    #[test]
    fn rejects_path_traversal() {
        let job = tmp_job();
        let zip = make_store_zip("../evil.php", b"<?php");
        let err = extract_plugin_zip(&zip, &job, ArchiveLimits::default()).unwrap_err();
        assert!(matches!(err, ArchiveError::UnsafeEntry(_)));
        let _ = fs::remove_dir_all(job);
    }
}

//! `.pg*` ZIP package container builder, inspector, validator, and safe extractor.
//!
//! Supports `.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, and `.pgpack`.

use crate::branding::PackageKind;
use crate::error::{PargetError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Maximum allowed archive entry count (ZIP-bomb mitigation).
pub const MAX_ARCHIVE_ENTRIES: usize = 1024;

/// Maximum allowed uncompressed size in bytes (256 MiB).
pub const MAX_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

/// Manifest filename expected at the root of every `.pg*` archive.
pub const MANIFEST_FILE: &str = "manifest.toml";

/// Explicit capability permissions for `.pgplug` plugins and reactive skins.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Read hardware sensor metrics (CPU, RAM, GPU, disk, battery).
    ReadSensors,
    /// Read real-time audio FFT spectrum data.
    AudioFft,
    /// Perform HTTP GET requests limited to the specified domain.
    HttpGet(String),
    /// Control active media playback (play/pause/skip).
    MediaControl,
    /// Read clipboard history entries.
    ClipboardRead,
    /// Read desktop notifications.
    NotificationRead,
    /// Read files under a scoped virtual path.
    FilesystemRead(String),
}

/// Risk level displayed in the Package Installer modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CapabilityRisk {
    /// Read-only local telemetry.
    Low,
    /// External network or media control.
    Medium,
    /// Sensitive local data access.
    High,
}

impl Capability {
    /// Human-readable description shown in the `.pg*` Installer modal.
    #[must_use]
    pub fn description(&self) -> String {
        match self {
            Self::ReadSensors => "Read hardware sensors (CPU, GPU, RAM, disk, battery)".to_string(),
            Self::AudioFft => "Read real-time audio spectrum (FFT)".to_string(),
            Self::HttpGet(domain) => format!("Fetch HTTP GET data from '{domain}'"),
            Self::MediaControl => "Control active media playback".to_string(),
            Self::ClipboardRead => "Read clipboard history".to_string(),
            Self::NotificationRead => "Read desktop notifications".to_string(),
            Self::FilesystemRead(scope) => format!("Read local files inside '{scope}'"),
        }
    }

    /// Risk classification for user consent UI.
    #[must_use]
    pub const fn risk_level(&self) -> CapabilityRisk {
        match self {
            Self::ReadSensors | Self::AudioFft => CapabilityRisk::Low,
            Self::HttpGet(_) | Self::MediaControl => CapabilityRisk::Medium,
            Self::ClipboardRead | Self::NotificationRead | Self::FilesystemRead(_) => {
                CapabilityRisk::High
            }
        }
    }
}

/// Auto-generated UI setting schema for `.pgwall` and `.pgplug` packages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SettingSchema {
    /// Numeric slider.
    Slider {
        /// Key identifier.
        key: String,
        /// Display label.
        label: String,
        /// Minimum value.
        min: f64,
        /// Maximum value.
        max: f64,
        /// Default value.
        default: f64,
    },
    /// Boolean toggle switch.
    Toggle {
        /// Key identifier.
        key: String,
        /// Display label.
        label: String,
        /// Default value.
        default: bool,
    },
    /// Hex color picker.
    Color {
        /// Key identifier.
        key: String,
        /// Display label.
        label: String,
        /// Default hex string (e.g. `#38BDF8`).
        default: String,
    },
    /// Dropdown selector.
    Select {
        /// Key identifier.
        key: String,
        /// Display label.
        label: String,
        /// Allowed options.
        options: Vec<String>,
        /// Default selection.
        default: String,
    },
    /// Text input field.
    Text {
        /// Key identifier.
        key: String,
        /// Display label.
        label: String,
        /// Default text value.
        default: String,
    },
}

/// Manifest stored as `manifest.toml` inside every `.pg*` archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageManifest {
    /// Package kind (`.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, `.pgpack`).
    pub kind: PackageKind,
    /// Unique reverse-DNS or slug identifier.
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Semantic version string.
    pub version: String,
    /// Package author.
    pub author: String,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// SPDX license identifier.
    #[serde(default = "default_license")]
    pub license: String,
    /// Primary entry file inside the archive (e.g., `shader.wgsl`, `skin.toml`, `plugin.rhai`).
    pub entry: String,
    /// Optional preview image entry inside the archive.
    #[serde(default)]
    pub preview: Option<String>,
    /// Optional minimum Parget version required.
    #[serde(default)]
    pub min_parget_version: Option<String>,
    /// Requested runtime capability permissions.
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    /// Auto-generated settings schema.
    #[serde(default)]
    pub settings: Vec<SettingSchema>,
    /// Discovery tags for the Community Registry.
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_license() -> String {
    "MIT".to_string()
}

/// Summary metadata returned by [`inspect_package`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageInfo {
    /// Parsed manifest.
    pub manifest: PackageManifest,
    /// List of normalized entry paths inside the archive.
    pub files: Vec<String>,
    /// Total uncompressed payload bytes.
    pub total_uncompressed_bytes: u64,
    /// SHA-256 hex digest of the package file.
    pub sha256: String,
}

/// Report returned by [`validate_package`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// Whether the package passed all validation checks.
    pub valid: bool,
    /// Inspected package info if manifest could be read.
    pub info: Option<PackageInfo>,
    /// Non-fatal warnings.
    pub warnings: Vec<String>,
    /// Fatal validation errors.
    pub errors: Vec<String>,
}

/// Validates that an archive entry path is relative and contains no traversal segments.
pub fn sanitize_archive_path(raw: &str) -> Result<PathBuf> {
    if raw.is_empty() || raw.contains('\0') {
        return Err(PargetError::UnsafePath(raw.to_string()));
    }
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute() {
        return Err(PargetError::UnsafePath(raw.to_string()));
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(PargetError::UnsafePath(raw.to_string()));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(PargetError::UnsafePath(raw.to_string()));
    }
    Ok(clean)
}

/// Builds a `.pg*` ZIP package from a manifest and a map of relative paths to file bytes.
pub fn build_package(
    output_path: &Path,
    manifest: &PackageManifest,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    validate_manifest(manifest)?;
    if !files.contains_key(&manifest.entry) {
        return Err(PargetError::InvalidPackage(format!(
            "entry file '{}' missing from package payload",
            manifest.entry
        )));
    }
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let file = File::create(output_path)?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let manifest_toml = toml::to_string_pretty(manifest)?;
    writer.start_file(MANIFEST_FILE, options)?;
    writer.write_all(manifest_toml.as_bytes())?;

    for (name, bytes) in files {
        let clean = sanitize_archive_path(name)?;
        let entry_name = clean.to_string_lossy().replace('\\', "/");
        if entry_name == MANIFEST_FILE {
            continue;
        }
        writer.start_file(entry_name, options)?;
        writer.write_all(bytes)?;
    }

    writer.finish()?;
    Ok(())
}

/// Computes SHA-256 hex digest of a file.
pub fn file_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Validates manifest fields independently of archive extraction.
pub fn validate_manifest(manifest: &PackageManifest) -> Result<()> {
    if manifest.id.trim().is_empty() {
        return Err(PargetError::InvalidPackage(
            "manifest.id must not be empty".to_string(),
        ));
    }
    if manifest.name.trim().is_empty() {
        return Err(PargetError::InvalidPackage(
            "manifest.name must not be empty".to_string(),
        ));
    }
    if manifest.author.trim().is_empty() {
        return Err(PargetError::InvalidPackage(
            "manifest.author must not be empty".to_string(),
        ));
    }
    if manifest.version.trim().is_empty() {
        return Err(PargetError::InvalidPackage(
            "manifest.version must not be empty".to_string(),
        ));
    }
    sanitize_archive_path(&manifest.entry)?;
    if let Some(preview) = &manifest.preview {
        sanitize_archive_path(preview)?;
    }
    Ok(())
}

/// Inspects a `.pg*` package without extracting files to disk.
pub fn inspect_package(path: &Path) -> Result<PackageInfo> {
    if !path.exists() {
        return Err(PargetError::FileNotFound(path.to_path_buf()));
    }
    let sha256 = file_sha256(path)?;
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)?;

    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(PargetError::ArchiveLimit(format!(
            "archive has {} entries (max {MAX_ARCHIVE_ENTRIES})",
            archive.len()
        )));
    }

    let mut files = Vec::with_capacity(archive.len());
    let mut total_uncompressed_bytes = 0u64;
    let mut manifest_raw = None;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry.name()?;
        let clean = sanitize_archive_path(&entry_name)?;
        let normalized = clean.to_string_lossy().replace('\\', "/");
        total_uncompressed_bytes = total_uncompressed_bytes.saturating_add(entry.size());
        if total_uncompressed_bytes > MAX_UNCOMPRESSED_BYTES {
            return Err(PargetError::ArchiveLimit(format!(
                "uncompressed size exceeds {MAX_UNCOMPRESSED_BYTES} bytes"
            )));
        }
        if normalized == MANIFEST_FILE {
            let mut content = String::new();
            entry.read_to_string(&mut content)?;
            manifest_raw = Some(content);
        }
        files.push(normalized);
    }

    let manifest_str = manifest_raw.ok_or_else(|| {
        PargetError::InvalidPackage(format!("missing root '{MANIFEST_FILE}' in archive"))
    })?;
    let manifest: PackageManifest = toml::from_str(&manifest_str)?;
    validate_manifest(&manifest)?;

    files.sort();
    Ok(PackageInfo {
        manifest,
        files,
        total_uncompressed_bytes,
        sha256,
    })
}

/// Performs comprehensive validation on a `.pg*` archive.
#[must_use]
pub fn validate_package(path: &Path) -> ValidationReport {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    let info = match inspect_package(path) {
        Ok(i) => i,
        Err(err) => {
            errors.push(err.to_string());
            return ValidationReport {
                valid: false,
                info: None,
                warnings,
                errors,
            };
        }
    };

    if let Some(ext_kind) = PackageKind::from_path(path) {
        if ext_kind != info.manifest.kind {
            errors.push(format!(
                "file extension '{}' does not match manifest kind '{}'",
                ext_kind, info.manifest.kind
            ));
        }
    } else {
        warnings.push(
            "unrecognized file extension; expected .pgskin/.pgwall/.pgtheme/.pgplug/.pgpack"
                .to_string(),
        );
    }

    if !info.files.contains(&info.manifest.entry) {
        errors.push(format!(
            "manifest entry '{}' not found inside archive",
            info.manifest.entry
        ));
    }

    if let Some(preview) = &info.manifest.preview
        && !info.files.contains(preview)
    {
        warnings.push(format!(
            "preview asset '{preview}' not found inside archive"
        ));
    }

    if info.manifest.description.trim().is_empty() {
        warnings.push("manifest.description is empty".to_string());
    }

    if info
        .manifest
        .capabilities
        .iter()
        .any(|c| matches!(c.risk_level(), CapabilityRisk::High))
    {
        warnings.push("package requests high-risk capability permissions".to_string());
    }

    ValidationReport {
        valid: errors.is_empty(),
        info: Some(info),
        warnings,
        errors,
    }
}

/// Safely extracts a `.pg*` archive into `dest_dir`.
pub fn extract_package(path: &Path, dest_dir: &Path) -> Result<PackageInfo> {
    let report = validate_package(path);
    if !report.valid {
        return Err(PargetError::InvalidPackage(report.errors.join("; ")));
    }
    let info = report
        .info
        .ok_or_else(|| PargetError::InvalidPackage("missing package info".to_string()))?;

    fs::create_dir_all(dest_dir)?;
    let canon_dest = dest_dir.canonicalize()?;

    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut extracted_bytes = 0u64;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry.name()?;
        let rel = sanitize_archive_path(&entry_name)?;
        let out_path = canon_dest.join(&rel);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
            let canon_parent = parent.canonicalize()?;
            if !canon_parent.starts_with(&canon_dest) {
                return Err(PargetError::UnsafePath(entry_name.into_owned()));
            }
        }
        let mut out_file = File::create(&out_path)?;
        let copied = std::io::copy(&mut entry, &mut out_file)?;
        extracted_bytes = extracted_bytes.saturating_add(copied);
        if extracted_bytes > MAX_UNCOMPRESSED_BYTES {
            return Err(PargetError::ArchiveLimit(
                "extracted bytes exceeded safety limit".to_string(),
            ));
        }
    }

    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_rejects_traversal() {
        assert!(sanitize_archive_path("../evil.txt").is_err());
        assert!(sanitize_archive_path("/etc/passwd").is_err());
        assert!(sanitize_archive_path("a\\..\\b").is_err());
        assert_eq!(
            sanitize_archive_path("assets/icon.png").expect("valid"),
            PathBuf::from("assets/icon.png")
        );
    }

    #[test]
    fn build_validate_and_extract_pgwall() {
        let dir = tempfile::tempdir().expect("tempdir");
        let pkg_path = dir.path().join("aurora.pgwall");
        let manifest = PackageManifest {
            kind: PackageKind::Wall,
            id: "com.mayank.aurora".to_string(),
            name: "Aurora Mesh".to_string(),
            version: "1.0.0".to_string(),
            author: "Mayank Meena".to_string(),
            description: "GPU WGSL shader wallpaper".to_string(),
            license: "MIT".to_string(),
            entry: "shader.wgsl".to_string(),
            preview: None,
            min_parget_version: Some("0.1.0".to_string()),
            capabilities: vec![Capability::AudioFft],
            settings: vec![SettingSchema::Slider {
                key: "speed".to_string(),
                label: "Flow Speed".to_string(),
                min: 0.1,
                max: 3.0,
                default: 1.0,
            }],
            tags: vec!["shader".to_string(), "wgsl".to_string()],
        };
        let mut files = BTreeMap::new();
        files.insert(
            "shader.wgsl".to_string(),
            b"@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4(0.2, 0.7, 1.0, 1.0); }"
                .to_vec(),
        );
        build_package(&pkg_path, &manifest, &files).expect("build");

        let report = validate_package(&pkg_path);
        assert!(report.valid, "errors: {:?}", report.errors);

        let extract_dir = dir.path().join("out");
        let info = extract_package(&pkg_path, &extract_dir).expect("extract");
        assert_eq!(info.manifest.id, "com.mayank.aurora");
        assert!(extract_dir.join("shader.wgsl").exists());
        assert!(extract_dir.join("manifest.toml").exists());
    }
}

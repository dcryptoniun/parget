//! All-in-one `.pgpack` suite export, inspection, and application engine.
//!
//! Bundles `PargetConfig`, `ThemeConfig`, widget skin TOML, optional shader source,
//! and optional plugin payloads into a single double-clickable `.pgpack` archive.

use crate::branding::PackageKind;
use crate::config::{PargetConfig, ThemeConfig};
use crate::error::{PargetError, Result};
use crate::package::{
    Capability, PackageManifest, build_package, extract_package, inspect_package,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Payload options bundled when creating a `.pgpack` suite preset.
#[derive(Debug, Clone)]
pub struct SuiteBundle<'a> {
    /// Package ID (e.g., `custom.my-desk`).
    pub id: &'a str,
    /// Display name.
    pub name: &'a str,
    /// Semantic version.
    pub version: &'a str,
    /// Author name.
    pub author: &'a str,
    /// Description.
    pub description: &'a str,
    /// Full Parget config to save inside `preset.toml`.
    pub config: &'a PargetConfig,
    /// Optional raw `skin.toml` content.
    pub skin_toml: Option<&'a str>,
    /// Optional WGSL shader source.
    pub shader_wgsl: Option<&'a str>,
    /// Optional discovery tags.
    pub tags: Vec<String>,
}

/// Summary returned after unpacking and applying a `.pgpack` suite archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedSuite {
    /// Installed package ID.
    pub id: String,
    /// Installed package display name.
    pub name: String,
    /// Restored config.
    pub config: PargetConfig,
    /// Theme extracted from bundle.
    pub theme: ThemeConfig,
    /// Whether `skin.toml` was included.
    pub has_skin: bool,
    /// Whether `shader.wgsl` was included.
    pub has_shader: bool,
}

/// Builds a complete `.pgpack` archive bundling config, theme, optional skin, and optional shader.
pub fn export_suite_pack(output_path: &Path, bundle: &SuiteBundle<'_>) -> Result<()> {
    let mut files = BTreeMap::new();
    files.insert(
        "preset.toml".to_string(),
        toml::to_string_pretty(bundle.config)?.into_bytes(),
    );
    files.insert(
        "theme.toml".to_string(),
        toml::to_string_pretty(&bundle.config.theme)?.into_bytes(),
    );

    let mut caps = Vec::new();
    if let Some(skin) = bundle.skin_toml {
        files.insert("skin.toml".to_string(), skin.as_bytes().to_vec());
        caps.push(Capability::ReadSensors);
    }
    if let Some(shader) = bundle.shader_wgsl {
        files.insert("shader.wgsl".to_string(), shader.as_bytes().to_vec());
        caps.push(Capability::AudioFft);
    }

    let manifest = PackageManifest {
        kind: PackageKind::Pack,
        id: bundle.id.to_string(),
        name: bundle.name.to_string(),
        version: bundle.version.to_string(),
        author: bundle.author.to_string(),
        description: bundle.description.to_string(),
        license: "MIT".to_string(),
        entry: "preset.toml".to_string(),
        preview: None,
        min_parget_version: Some("0.1.0".to_string()),
        capabilities: caps,
        settings: vec![],
        tags: bundle.tags.clone(),
    };
    build_package(output_path, &manifest, &files)
}

/// Unpacks a `.pgpack` archive into `extract_dir` and returns the parsed config/theme bundle.
pub fn apply_suite_pack(pack_path: &Path, extract_dir: &Path) -> Result<AppliedSuite> {
    let info = inspect_package(pack_path)?;
    if info.manifest.kind != PackageKind::Pack {
        return Err(PargetError::InvalidPackage(format!(
            "expected .pgpack archive, got {}",
            info.manifest.kind
        )));
    }
    extract_package(pack_path, extract_dir)?;

    let preset_raw = fs::read_to_string(extract_dir.join(&info.manifest.entry))?;
    let mut config: PargetConfig = toml::from_str(&preset_raw)?;
    config.validate()?;

    let theme_path = extract_dir.join("theme.toml");
    let theme = if theme_path.exists() {
        let raw = fs::read_to_string(theme_path)?;
        let parsed: ThemeConfig = toml::from_str(&raw)?;
        config.theme = parsed.clone();
        parsed
    } else {
        config.theme.clone()
    };

    Ok(AppliedSuite {
        id: info.manifest.id,
        name: info.manifest.name,
        config,
        theme,
        has_skin: extract_dir.join("skin.toml").exists(),
        has_shader: extract_dir.join("shader.wgsl").exists(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_pack_exports_and_applies() {
        let dir = tempfile::tempdir().expect("tempdir");
        let pack_path = dir.path().join("creator.pgpack");
        let cfg = PargetConfig::default();

        export_suite_pack(
            &pack_path,
            &SuiteBundle {
                id: "test.creator",
                name: "Creator Suite",
                version: "1.0.0",
                author: "Mayank Meena",
                description: "Full setup backup",
                config: &cfg,
                skin_toml: Some("name = \"Pulse\"\nauthor = \"Mayank\"\nwidgets = []\n"),
                shader_wgsl: Some(
                    "@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4(0.0); }",
                ),
                tags: vec!["suite".to_string()],
            },
        )
        .expect("export");

        let applied = apply_suite_pack(&pack_path, &dir.path().join("out")).expect("apply");
        assert_eq!(applied.id, "test.creator");
        assert!(applied.has_skin);
        assert!(applied.has_shader);
        assert_eq!(applied.config.package_id, "com.mayank.parget");
    }
}

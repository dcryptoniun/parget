//! Git-backed Community Registry (`mayank/parget-registry`) index and query engine.

use crate::branding::{COMMUNITY_REGISTRY_REPO, PackageKind};
use crate::package::Capability;
use serde::{Deserialize, Serialize};

/// Single package listing in the Community Registry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegistryEntry {
    /// Package identifier.
    pub id: String,
    /// Package kind (`.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, `.pgpack`).
    pub kind: PackageKind,
    /// Display name.
    pub name: String,
    /// Author name.
    pub author: String,
    /// Latest semantic version.
    pub version: String,
    /// Short summary.
    pub description: String,
    /// Search tags.
    pub tags: Vec<String>,
    /// Declared capability permissions.
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    /// Download URL for the `.pg*` archive.
    pub download_url: String,
    /// Expected SHA-256 hex digest.
    pub sha256: String,
    /// Approximate download count.
    #[serde(default)]
    pub downloads: u64,
    /// True if reviewed/featured by registry maintainers.
    #[serde(default)]
    pub verified: bool,
}

/// Complete registry index file (`index.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegistryIndex {
    /// Schema version.
    pub schema_version: u32,
    /// Source repository identifier.
    pub repository: String,
    /// ISO-8601 timestamp of last index update.
    pub updated_at: String,
    /// Package entries.
    pub entries: Vec<RegistryEntry>,
}

/// Filter criteria for browsing the Community Registry.
#[derive(Debug, Clone, Default)]
pub struct RegistryQuery {
    /// Free-text search matched against name, description, author, and tags.
    pub text: String,
    /// Optional package kind filter.
    pub kind: Option<PackageKind>,
    /// Optional tag filter.
    pub tag: Option<String>,
    /// Only show verified entries.
    pub verified_only: bool,
}

impl RegistryIndex {
    /// Returns a curated offline starter index so the Control Hub works out of the box.
    #[must_use]
    pub fn starter_index() -> Self {
        Self {
            schema_version: 1,
            repository: COMMUNITY_REGISTRY_REPO.to_string(),
            updated_at: "2026-12-25T00:00:00Z".to_string(),
            entries: vec![
                RegistryEntry {
                    id: "core.system-pulse".to_string(),
                    kind: PackageKind::Skin,
                    name: "System Pulse".to_string(),
                    author: "Mayank Meena".to_string(),
                    version: "1.0.0".to_string(),
                    description: "Clean CPU, RAM, GPU, and audio FFT bar gauges.".to_string(),
                    tags: vec!["system".to_string(), "minimal".to_string(), "fft".to_string()],
                    capabilities: vec![Capability::ReadSensors, Capability::AudioFft],
                    download_url: "https://github.com/mayank/parget-registry/releases/download/v1/core.system-pulse.pgskin".to_string(),
                    sha256: String::new(),
                    downloads: 1240,
                    verified: true,
                },
                RegistryEntry {
                    id: "core.aurora-mesh".to_string(),
                    kind: PackageKind::Wall,
                    name: "Aurora Mesh".to_string(),
                    author: "Mayank Meena".to_string(),
                    version: "1.0.0".to_string(),
                    description: "Smooth 120Hz audio-reactive WGSL aurora wave shader.".to_string(),
                    tags: vec!["shader".to_string(), "wgsl".to_string(), "oled".to_string()],
                    capabilities: vec![Capability::AudioFft],
                    download_url: "https://github.com/mayank/parget-registry/releases/download/v1/core.aurora-mesh.pgwall".to_string(),
                    sha256: String::new(),
                    downloads: 2980,
                    verified: true,
                },
                RegistryEntry {
                    id: "core.obsidian-sky".to_string(),
                    kind: PackageKind::Theme,
                    name: "Obsidian Sky".to_string(),
                    author: "GerStudio".to_string(),
                    version: "1.0.0".to_string(),
                    description: "Deep slate Acrylic palette with sky-blue and indigo accents.".to_string(),
                    tags: vec!["dark".to_string(), "acrylic".to_string(), "oled".to_string()],
                    capabilities: vec![],
                    download_url: "https://github.com/mayank/parget-registry/releases/download/v1/core.obsidian-sky.pgtheme".to_string(),
                    sha256: String::new(),
                    downloads: 1850,
                    verified: true,
                },
                RegistryEntry {
                    id: "core.pomodoro-buddy".to_string(),
                    kind: PackageKind::Plug,
                    name: "Focus Companion".to_string(),
                    author: "GerStudio".to_string(),
                    version: "0.9.0".to_string(),
                    description: "Sandboxed Rhai plugin rendering focus stats in the Island.".to_string(),
                    tags: vec!["productivity".to_string(), "rhai".to_string()],
                    capabilities: vec![Capability::ReadSensors],
                    download_url: "https://github.com/mayank/parget-registry/releases/download/v1/core.pomodoro-buddy.pgplug".to_string(),
                    sha256: String::new(),
                    downloads: 640,
                    verified: true,
                },
                RegistryEntry {
                    id: "core.creator-desk".to_string(),
                    kind: PackageKind::Pack,
                    name: "Creator Desk Preset".to_string(),
                    author: "Mayank Meena".to_string(),
                    version: "1.0.0".to_string(),
                    description: "Complete suite preset combining Obsidian Sky, Aurora Mesh, and System Pulse.".to_string(),
                    tags: vec!["bundle".to_string(), "desk".to_string(), "verified".to_string()],
                    capabilities: vec![Capability::ReadSensors, Capability::AudioFft],
                    download_url: "https://github.com/mayank/parget-registry/releases/download/v1/core.creator-desk.pgpack".to_string(),
                    sha256: String::new(),
                    downloads: 910,
                    verified: true,
                },
            ],
        }
    }

    /// Filters entries using [`RegistryQuery`], ordered by download count descending.
    #[must_use]
    pub fn search(&self, query: &RegistryQuery) -> Vec<&RegistryEntry> {
        let needle = query.text.trim().to_ascii_lowercase();
        let tag_filter = query.tag.as_deref().map(|t| t.trim().to_ascii_lowercase());
        let mut results: Vec<&RegistryEntry> = self
            .entries
            .iter()
            .filter(|e| {
                if query.verified_only && !e.verified {
                    return false;
                }
                if let Some(kind) = query.kind
                    && e.kind != kind
                {
                    return false;
                }
                if let Some(ref tag) = tag_filter
                    && !e.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                e.name.to_ascii_lowercase().contains(&needle)
                    || e.description.to_ascii_lowercase().contains(&needle)
                    || e.author.to_ascii_lowercase().contains(&needle)
                    || e.id.to_ascii_lowercase().contains(&needle)
                    || e.tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains(&needle))
            })
            .collect();
        results.sort_by_key(|e| std::cmp::Reverse(e.downloads));
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_search_filters_by_kind_and_text() {
        let index = RegistryIndex::starter_index();
        let walls = index.search(&RegistryQuery {
            kind: Some(PackageKind::Wall),
            ..RegistryQuery::default()
        });
        assert_eq!(walls.len(), 1);
        assert_eq!(walls[0].id, "core.aurora-mesh");

        let oled = index.search(&RegistryQuery {
            tag: Some("oled".to_string()),
            ..RegistryQuery::default()
        });
        assert_eq!(oled.len(), 2);
    }
}

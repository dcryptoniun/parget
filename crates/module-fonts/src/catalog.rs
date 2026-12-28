//! Curated open-source font family profiles and optional remote catalog descriptors.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Metadata describing a single downloadable `.ttf` font file in a remote catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteFontEntry {
    /// Repository-relative path (e.g., `Inter/Inter-Regular.ttf`).
    pub repo_path: String,
    /// Filename (e.g., `Inter-Regular.ttf`).
    pub filename: String,
    /// Parent family folder name.
    pub folder: String,
    /// Direct download URL.
    pub download_url: String,
    /// File size in bytes when known.
    pub size_bytes: u64,
}

impl RemoteFontEntry {
    /// Human-readable display label (`Folder / File.ttf`).
    #[must_use]
    pub fn display_label(&self) -> String {
        if self.folder.is_empty() {
            self.filename.clone()
        } else {
            format!("{} / {}", self.folder, self.filename)
        }
    }
}

/// Built-in metadata profile for a curated open-source font family suitable for Windows UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedFontFamily {
    /// Stable catalog identifier.
    pub id: String,
    /// Family display name.
    pub name: String,
    /// Category (`UI Sans`, `Monospace`, `Accessibility`).
    pub category: String,
    /// License identifier (`OFL-1.1` or `Apache-2.0`).
    pub license: String,
    /// Recommended weight slots covered by the upstream release.
    pub weights_summary: String,
    /// Short note about readability and Windows rendering characteristics.
    pub notes: String,
    /// Upstream official project homepage URL.
    pub homepage_url: String,
    /// Optional suggested monospace pairing ID.
    pub paired_mono: Option<String>,
}

/// Returns Parget's built-in curated list of open-source, permissively licensed font families.
#[must_use]
pub fn builtin_curated_families() -> Vec<CuratedFontFamily> {
    vec![
        CuratedFontFamily {
            id: "inter".to_string(),
            name: "Inter".to_string(),
            category: "UI Sans".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Thin → Black + Italic (Static & Variable)".to_string(),
            notes: "Tall x-height tuned specifically for high-DPI computer screens and crisp UI legibility.".to_string(),
            homepage_url: "https://rsms.me/inter/".to_string(),
            paired_mono: Some("jetbrains-mono".to_string()),
        },
        CuratedFontFamily {
            id: "geist".to_string(),
            name: "Geist".to_string(),
            category: "UI Sans".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Thin → Black (Static & Variable)".to_string(),
            notes: "Modern geometric grotesk designed for developer tools, dashboards, and compact chrome.".to_string(),
            homepage_url: "https://vercel.com/font".to_string(),
            paired_mono: Some("geist-mono".to_string()),
        },
        CuratedFontFamily {
            id: "ibm-plex-sans".to_string(),
            name: "IBM Plex Sans".to_string(),
            category: "UI Sans".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Thin → Bold + Italic".to_string(),
            notes: "Balanced humanist grotesque with excellent distinction between I, l, and 1.".to_string(),
            homepage_url: "https://www.ibm.com/plex/".to_string(),
            paired_mono: Some("ibm-plex-mono".to_string()),
        },
        CuratedFontFamily {
            id: "fira-sans".to_string(),
            name: "Fira Sans".to_string(),
            category: "UI Sans".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Light → Heavy + Italic".to_string(),
            notes: "Originally crafted for OS UI readability across desktop and small displays.".to_string(),
            homepage_url: "https://github.com/mozilla/Fira".to_string(),
            paired_mono: Some("jetbrains-mono".to_string()),
        },
        CuratedFontFamily {
            id: "source-sans-3".to_string(),
            name: "Source Sans 3".to_string(),
            category: "UI Sans".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "ExtraLight → Black + Italic".to_string(),
            notes: "Neutral, comfortable reading rhythm for long documents and system menus.".to_string(),
            homepage_url: "https://github.com/adobe-fonts/source-sans".to_string(),
            paired_mono: Some("jetbrains-mono".to_string()),
        },
        CuratedFontFamily {
            id: "atkinson-hyperlegible".to_string(),
            name: "Atkinson Hyperlegible Next".to_string(),
            category: "Accessibility".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "ExtraLight → ExtraBold + Italic".to_string(),
            notes: "Maximizes character differentiation for low-vision clarity and effortless scanning.".to_string(),
            homepage_url: "https://www.brailleinstitute.org/freefont/".to_string(),
            paired_mono: Some("jetbrains-mono".to_string()),
        },
        CuratedFontFamily {
            id: "jetbrains-mono".to_string(),
            name: "JetBrains Mono".to_string(),
            category: "Monospace".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Regular, Bold, Italic, Bold Italic".to_string(),
            notes: "Ideal Consolas replacement for Windows Terminal, editors, and code dialogs.".to_string(),
            homepage_url: "https://www.jetbrains.com/lp/mono/".to_string(),
            paired_mono: None,
        },
        CuratedFontFamily {
            id: "geist-mono".to_string(),
            name: "Geist Mono".to_string(),
            category: "Monospace".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Regular, Bold, Italic, Bold Italic".to_string(),
            notes: "Clean monospaced companion tailored to pair seamlessly with Geist UI.".to_string(),
            homepage_url: "https://vercel.com/font".to_string(),
            paired_mono: None,
        },
        CuratedFontFamily {
            id: "ibm-plex-mono".to_string(),
            name: "IBM Plex Mono".to_string(),
            category: "Monospace".to_string(),
            license: "OFL-1.1".to_string(),
            weights_summary: "Regular, Bold, Italic, Bold Italic".to_string(),
            notes: "Warm engineered monospace pairing cleanly with IBM Plex Sans.".to_string(),
            homepage_url: "https://www.ibm.com/plex/".to_string(),
            paired_mono: None,
        },
    ]
}

/// Sanitizes a family folder name for safe local cache storage (keeping siblings side-by-side).
#[must_use]
pub fn safe_family_folder_name(folder: &str) -> String {
    let cleaned: String = folder
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '&' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "default".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Returns the local family cache path inside `cache_root` so sibling detection works automatically.
#[must_use]
pub fn catalog_cache_dir(cache_root: &Path, family_folder: &str) -> PathBuf {
    cache_root.join(safe_family_folder_name(family_folder))
}

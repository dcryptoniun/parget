//! Centralized branding, identity, and `.pg*` package extension definitions.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Display name of the application.
pub const APP_NAME: &str = "Parget";

/// Application tagline.
pub const TAGLINE: &str = "Sculpt your Windows desktop. 100% Native Rust.";

/// Studio / publisher display name.
pub const STUDIO_NAME: &str = "GerStudio";

/// Lead developer name.
pub const LEAD_DEVELOPER: &str = "Mayank Meena";

/// Reverse-DNS package identifier.
pub const PACKAGE_ID: &str = "com.mayank.parget";

/// MSIX package identity name.
pub const MSIX_IDENTITY: &str = "mayank.parget";

/// Windows Explorer ProgID prefix (`mayank.parget.<ext>`).
pub const PROGID_PREFIX: &str = "mayank.parget";

/// CLI binary name (`parget.exe` on Windows).
pub const CLI_BINARY: &str = "parget";

/// Screensaver binary name (`parget-saver.scr` on Windows).
pub const SCREENSAVER_BINARY: &str = "parget-saver";

/// Default community registry repository identifier.
pub const COMMUNITY_REGISTRY_REPO: &str = "mayank/parget-registry";

/// Global panic hotkey that immediately restores the stock Windows taskbar.
pub const PANIC_HOTKEY: &str = "Ctrl+Alt+Shift+R";

/// Global hotkey for the optional Quick Command Palette.
pub const PALETTE_HOTKEY: &str = "Alt+Space";

/// Custom `.pg*` package extensions supported by Parget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageKind {
    /// `.pgskin` — Desktop Widget & Meter Pack (Rainmeter `.rmskin` equivalent).
    Skin,
    /// `.pgwall` — Live Wallpaper Bundle (WGSL shader / video / 2.5D depth-map).
    Wall,
    /// `.pgtheme` — Global Theme & Design Tokens.
    Theme,
    /// `.pgplug` — Native Sandboxed Plugin (`.wasm` or `.rhai`).
    Plug,
    /// `.pgpack` — All-in-One Suite Preset / Backup.
    Pack,
}

impl PackageKind {
    /// All supported package kinds.
    pub const ALL: [Self; 5] = [Self::Skin, Self::Wall, Self::Theme, Self::Plug, Self::Pack];

    /// File extension without leading dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Skin => "pgskin",
            Self::Wall => "pgwall",
            Self::Theme => "pgtheme",
            Self::Plug => "pgplug",
            Self::Pack => "pgpack",
        }
    }

    /// Windows Explorer ProgID (`mayank.parget.<ext>`).
    #[must_use]
    pub const fn prog_id(self) -> &'static str {
        match self {
            Self::Skin => "mayank.parget.pgskin",
            Self::Wall => "mayank.parget.pgwall",
            Self::Theme => "mayank.parget.pgtheme",
            Self::Plug => "mayank.parget.pgplug",
            Self::Pack => "mayank.parget.pgpack",
        }
    }

    /// Human-readable package type name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Skin => "Widget Skin Pack",
            Self::Wall => "Live Wallpaper Bundle",
            Self::Theme => "Theme & Design Tokens",
            Self::Plug => "Sandboxed Plugin",
            Self::Pack => "All-in-One Suite Pack",
        }
    }

    /// MIME type for registry and file handling.
    #[must_use]
    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Skin => "application/vnd.mayank.parget.skin+zip",
            Self::Wall => "application/vnd.mayank.parget.wallpaper+zip",
            Self::Theme => "application/vnd.mayank.parget.theme+zip",
            Self::Plug => "application/vnd.mayank.parget.plugin+zip",
            Self::Pack => "application/vnd.mayank.parget.pack+zip",
        }
    }

    /// Parse a package kind from its extension (with or without leading dot).
    #[must_use]
    pub fn from_extension(ext: &str) -> Option<Self> {
        let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match clean.as_str() {
            "pgskin" => Some(Self::Skin),
            "pgwall" => Some(Self::Wall),
            "pgtheme" => Some(Self::Theme),
            "pgplug" => Some(Self::Plug),
            "pgpack" => Some(Self::Pack),
            _ => None,
        }
    }

    /// Infer package kind from a filesystem path.
    #[must_use]
    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|s| s.to_str())
            .and_then(Self::from_extension)
    }
}

impl std::fmt::Display for PackageKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, ".{}", self.extension())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_branding_uses_mayank_parget() {
        assert_eq!(PACKAGE_ID, "com.mayank.parget");
        assert_eq!(MSIX_IDENTITY, "mayank.parget");
        assert_eq!(PROGID_PREFIX, "mayank.parget");
        for kind in PackageKind::ALL {
            assert!(kind.prog_id().starts_with("mayank.parget."));
            assert_eq!(PackageKind::from_extension(kind.extension()), Some(kind));
            assert_eq!(
                PackageKind::from_extension(&format!(".{}", kind.extension())),
                Some(kind)
            );
        }
    }
}

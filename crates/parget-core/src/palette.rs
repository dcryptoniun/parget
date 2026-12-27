//! Flow-Launcher-class Quick Command Palette (`Alt+Space`) engine.
//!
//! Supports fuzzy subsequence search, instant unit conversion, web search bangs
//! (`g `, `gh `, `yt `, `ddg `), profile switching, system actions, and app launching.

use serde::{Deserialize, Serialize};

/// Kind of result item returned by [`PaletteEngine::search`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaletteAction {
    /// Switch active Parget profile.
    LoadProfile {
        /// Profile ID (e.g., `gaming`).
        id: String,
    },
    /// Toggle live wallpaper pause/resume.
    ToggleWallpaper,
    /// Advance to the next wallpaper in the playlist.
    NextWallpaper,
    /// Open native keyboard-first Power Menu Flyout.
    OpenPowerFlyout,
    /// Open optional custom Start Menu.
    OpenStartMenu,
    /// Toggle Windows desktop icon visibility.
    ToggleDesktopIcons,
    /// Open the procedural Ambient Scenes gallery.
    OpenScenes,
    /// Snap the focused window (`left`, `right`, `top`, `bottom`, `max`, `center`).
    SnapWindow {
        /// Snap region identifier.
        position: String,
    },
    /// Restore the backed-up original desktop wallpaper.
    RestoreOriginalWallpaper,
    /// Restore stock Windows taskbar immediately.
    RestoreTaskbar,
    /// Lock the workstation.
    LockWorkstation,
    /// Toggle Reduce Motion accessibility mode.
    ToggleReduceMotion,
    /// Open Control Hub tab.
    OpenTab {
        /// Tab name.
        tab: String,
    },
    /// Launch an installed desktop app or URI.
    LaunchApp {
        /// Executable or shell URI.
        command: String,
    },
    /// Open a web search URL.
    OpenUrl {
        /// Full URL.
        url: String,
    },
    /// Copy computed result (calculator or unit conversion).
    CopyResult {
        /// Value string to copy.
        value: String,
    },
}

/// Ranked command palette entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteItem {
    /// Unique identifier.
    pub id: String,
    /// Primary title.
    pub title: String,
    /// Secondary subtitle / description.
    pub subtitle: String,
    /// Search keywords.
    pub keywords: Vec<String>,
    /// Execution action.
    pub action: PaletteAction,
    /// Match relevance score (higher is better).
    pub score: i32,
}

/// Stateful fuzzy command palette indexer.
#[derive(Debug, Clone)]
pub struct PaletteEngine {
    items: Vec<PaletteItem>,
}

impl Default for PaletteEngine {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl PaletteEngine {
    /// Builds the default Parget command palette index.
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut items = Vec::new();
        let builtins = [
            (
                "prof-work",
                "Profile: Work",
                "Balanced Acrylic dock, compact Island",
                vec!["profile", "work", "acrylic"],
                PaletteAction::LoadProfile {
                    id: "work".to_string(),
                },
            ),
            (
                "prof-gaming",
                "Profile: Gaming",
                "Pause wallpapers, thin-line Island, zero GPU overhead",
                vec!["profile", "gaming", "fps", "pause"],
                PaletteAction::LoadProfile {
                    id: "gaming".to_string(),
                },
            ),
            (
                "prof-oled",
                "Profile: OLED Night",
                "Auto-hidden Island, true-black theme",
                vec!["profile", "oled", "night", "dark", "burn"],
                PaletteAction::LoadProfile {
                    id: "oled-night".to_string(),
                },
            ),
            (
                "prof-battery",
                "Profile: Battery",
                "Solid dock, paused wallpapers, reduce motion",
                vec!["profile", "battery", "saver", "eco"],
                PaletteAction::LoadProfile {
                    id: "battery".to_string(),
                },
            ),
            (
                "wall-toggle",
                "Toggle Live Wallpaper",
                "Pause or resume active shader/video wallpaper",
                vec!["wallpaper", "pause", "resume"],
                PaletteAction::ToggleWallpaper,
            ),
            (
                "wall-next",
                "Next Wallpaper",
                "Advance active wallpaper playlist (Ctrl+Alt+N)",
                vec!["wallpaper", "next", "playlist", "skip"],
                PaletteAction::NextWallpaper,
            ),
            (
                "flyout-power",
                "Open Power Menu Flyout",
                "Lock, Sleep, Hibernate, Restart, Shut down (Alt+Q)",
                vec![
                    "power",
                    "flyout",
                    "shutdown",
                    "restart",
                    "sleep",
                    "hibernate",
                ],
                PaletteAction::OpenPowerFlyout,
            ),
            (
                "startmenu-toggle",
                "Open Custom Start Menu",
                "Pinned apps, quick file browser & power strip",
                vec!["start", "menu", "launcher", "apps", "files"],
                PaletteAction::OpenStartMenu,
            ),
            (
                "desktop-icons",
                "Toggle Desktop Icons",
                "Hide or show Windows desktop icons cleanly",
                vec!["desktop", "icons", "hide", "show", "clean"],
                PaletteAction::ToggleDesktopIcons,
            ),
            (
                "ambient-scenes",
                "Open Ambient Scenes Gallery",
                "12 procedural time-of-day painted scenes & depth clock",
                vec!["scenes", "clock", "depth", "palette", "ambient"],
                PaletteAction::OpenScenes,
            ),
            (
                "snap-left",
                "Snap Window Left",
                "Tile focused window to left half (Ctrl+Alt+Left)",
                vec!["snap", "tile", "left", "window"],
                PaletteAction::SnapWindow {
                    position: "left".to_string(),
                },
            ),
            (
                "snap-right",
                "Snap Window Right",
                "Tile focused window to right half (Ctrl+Alt+Right)",
                vec!["snap", "tile", "right", "window"],
                PaletteAction::SnapWindow {
                    position: "right".to_string(),
                },
            ),
            (
                "snap-center",
                "Center Window",
                "Center focused window cleanly (Ctrl+Alt+C)",
                vec!["snap", "center", "window"],
                PaletteAction::SnapWindow {
                    position: "center".to_string(),
                },
            ),
            (
                "wall-restore-orig",
                "Restore My Old Wallpaper",
                "Revert to your backed-up original desktop wallpaper",
                vec!["wallpaper", "restore", "original", "backup"],
                PaletteAction::RestoreOriginalWallpaper,
            ),
            (
                "taskbar-restore",
                "Restore Stock Taskbar",
                "Emergency restore of Shell_TrayWnd (Ctrl+Alt+Shift+R)",
                vec!["panic", "restore", "taskbar", "explorer", "reset"],
                PaletteAction::RestoreTaskbar,
            ),
            (
                "sys-lock",
                "Lock Workstation",
                "Immediately lock Windows session",
                vec!["lock", "sleep", "security"],
                PaletteAction::LockWorkstation,
            ),
            (
                "a11y-motion",
                "Toggle Reduce Motion",
                "Snap spring animations immediately",
                vec!["motion", "accessibility", "snap", "animation"],
                PaletteAction::ToggleReduceMotion,
            ),
            (
                "tab-startmenu",
                "Customize Start Menu",
                "Layouts, quick file browser, color tags & pins",
                vec!["start", "menu", "customize", "pins", "browser"],
                PaletteAction::OpenTab {
                    tab: "start-menu".to_string(),
                },
            ),
            (
                "tab-flyouts",
                "Customize Flyouts",
                "Power menu, volume, brightness, lock keys & media flyouts",
                vec!["flyouts", "power", "volume", "brightness", "caps"],
                PaletteAction::OpenTab {
                    tab: "flyouts".to_string(),
                },
            ),
            (
                "tab-widgets",
                "Open Widget Studio",
                "Design, drag, and export .pgskin layouts",
                vec!["widgets", "studio", "pgskin", "meters"],
                PaletteAction::OpenTab {
                    tab: "widgets".to_string(),
                },
            ),
            (
                "tab-wallpapers",
                "Open Wallpaper Engine",
                "Switch WGSL shaders, parallax & smart pause rules",
                vec!["wallpapers", "shader", "wgsl", "pgwall"],
                PaletteAction::OpenTab {
                    tab: "wallpapers".to_string(),
                },
            ),
            (
                "tab-store",
                "Open Community Registry",
                "Browse verified .pg* skins, walls, themes & plugins",
                vec!["store", "registry", "community", "install"],
                PaletteAction::OpenTab {
                    tab: "store".to_string(),
                },
            ),
            (
                "app-terminal",
                "Launch Terminal",
                "wt.exe",
                vec!["terminal", "wt", "powershell", "cmd", "shell"],
                PaletteAction::LaunchApp {
                    command: "wt.exe".to_string(),
                },
            ),
            (
                "app-explorer",
                "Launch File Explorer",
                "explorer.exe",
                vec!["files", "explorer", "folder"],
                PaletteAction::LaunchApp {
                    command: "explorer.exe".to_string(),
                },
            ),
            (
                "app-settings",
                "Open Windows Settings",
                "ms-settings:",
                vec!["settings", "system", "windows"],
                PaletteAction::LaunchApp {
                    command: "ms-settings:".to_string(),
                },
            ),
        ];

        for (id, title, sub, kw, action) in builtins {
            items.push(PaletteItem {
                id: id.to_string(),
                title: title.to_string(),
                subtitle: sub.to_string(),
                keywords: kw.into_iter().map(str::to_string).collect(),
                action,
                score: 0,
            });
        }
        Self { items }
    }

    /// Registers an additional custom app or plugin command.
    pub fn register_item(&mut self, item: PaletteItem) {
        self.items.retain(|i| i.id != item.id);
        self.items.push(item);
    }

    /// Returns ranked palette items matching `query`, including unit conversions and web bangs.
    #[must_use]
    pub fn search(&self, query: &str, max_results: usize) -> Vec<PaletteItem> {
        let q = query.trim();
        let mut results = Vec::new();

        if let Some(conv) = try_unit_conversion(q) {
            results.push(PaletteItem {
                id: "conv".to_string(),
                title: conv.clone(),
                subtitle: "Press Enter to copy conversion".to_string(),
                keywords: vec![],
                action: PaletteAction::CopyResult { value: conv },
                score: 1000,
            });
        }

        if let Some((label, url)) = try_web_bang(q) {
            results.push(PaletteItem {
                id: "web-bang".to_string(),
                title: label,
                subtitle: url.clone(),
                keywords: vec![],
                action: PaletteAction::OpenUrl { url },
                score: 950,
            });
        }

        let needle = q.to_ascii_lowercase();
        for item in &self.items {
            if needle.is_empty() {
                let mut cloned = item.clone();
                cloned.score = 10;
                results.push(cloned);
                continue;
            }
            let title_score = fuzzy_score(&needle, &item.title.to_ascii_lowercase());
            let sub_score = fuzzy_score(&needle, &item.subtitle.to_ascii_lowercase()) / 2;
            let kw_score = item
                .keywords
                .iter()
                .map(|k| fuzzy_score(&needle, &k.to_ascii_lowercase()))
                .max()
                .unwrap_or(0);
            let best = title_score.max(sub_score).max(kw_score);
            if best > 0 {
                let mut cloned = item.clone();
                cloned.score = best;
                results.push(cloned);
            }
        }

        results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
        results.truncate(max_results.max(1));
        results
    }
}

/// Computes weighted fuzzy subsequence score (`0` if no match).
#[must_use]
pub fn fuzzy_score(needle: &str, haystack: &str) -> i32 {
    if needle.is_empty() {
        return 0;
    }
    if haystack == needle {
        return 500;
    }
    if haystack.starts_with(needle) {
        return 350 - (haystack.len() as i32 - needle.len() as i32).min(50);
    }
    if haystack.contains(needle) {
        return 220;
    }
    let mut score = 0i32;
    let mut h_chars = haystack.char_indices();
    let mut last_idx = 0usize;
    let mut consecutive = 0i32;
    for nc in needle.chars() {
        let mut found = false;
        for (idx, hc) in h_chars.by_ref() {
            if hc == nc {
                if idx == last_idx + 1 {
                    consecutive += 1;
                    score += 12 + consecutive * 4;
                } else {
                    consecutive = 0;
                    score += 6;
                }
                last_idx = idx;
                found = true;
                break;
            }
        }
        if !found {
            return 0;
        }
    }
    score
}

/// Parses quick unit conversions like `100 c to f`, `24 px to rem`, `16 gib to mib`, `10 km to mi`.
#[must_use]
pub fn try_unit_conversion(query: &str) -> Option<String> {
    let lower = query.trim().to_ascii_lowercase();
    let parts: Vec<&str> = lower.split_whitespace().collect();
    if parts.len() != 4 || (parts[2] != "to" && parts[2] != "in") {
        return None;
    }
    let value: f64 = parts[0].parse().ok()?;
    let (res, unit) = match (parts[1], parts[3]) {
        ("c", "f") => (value * 9.0 / 5.0 + 32.0, "°F"),
        ("f", "c") => ((value - 32.0) * 5.0 / 9.0, "°C"),
        ("px", "rem") => (value / 16.0, "rem"),
        ("rem", "px") => (value * 16.0, "px"),
        ("km", "mi") => (value * 0.621_371, "mi"),
        ("mi", "km") => (value * 1.609_344, "km"),
        ("kg", "lb") => (value * 2.204_623, "lb"),
        ("lb", "kg") => (value / 2.204_623, "kg"),
        ("gib", "mib") => (value * 1024.0, "MiB"),
        ("mib", "gib") => (value / 1024.0, "GiB"),
        ("ms", "hz") if value.abs() > 1e-9 => (1000.0 / value, "Hz"),
        ("hz", "ms") if value.abs() > 1e-9 => (1000.0 / value, "ms"),
        _ => return None,
    };
    Some(format!("{value} {} = {res:.2} {unit}", parts[1]))
}

/// Parses web search shortcuts (`g `, `gh `, `yt `, `ddg `).
#[must_use]
pub fn try_web_bang(query: &str) -> Option<(String, String)> {
    let trimmed = query.trim();
    let (prefix, rest) = trimmed.split_once(' ')?;
    let q = rest.trim();
    if q.is_empty() {
        return None;
    }
    let encoded = q.replace(' ', "+");
    match prefix.to_ascii_lowercase().as_str() {
        "g" => Some((
            format!("Google: {q}"),
            format!("https://www.google.com/search?q={encoded}"),
        )),
        "gh" => Some((
            format!("GitHub: {q}"),
            format!("https://github.com/search?q={encoded}"),
        )),
        "yt" => Some((
            format!("YouTube: {q}"),
            format!("https://www.youtube.com/results?search_query={encoded}"),
        )),
        "ddg" => Some((
            format!("DuckDuckGo: {q}"),
            format!("https://duckduckgo.com/?q={encoded}"),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_fuzzy_search_conversions_and_bangs() {
        let engine = PaletteEngine::with_defaults();
        let hits = engine.search("gmg", 5);
        assert!(hits.iter().any(|h| h.id == "prof-gaming"));

        let conv = engine.search("100 c to f", 3);
        assert!(conv[0].title.contains("212.00 °F"));

        let bang = engine.search("gh parget rust", 3);
        assert!(bang[0].title.starts_with("GitHub:"));

        let hz = try_unit_conversion("8.333 ms to hz").expect("hz");
        assert!(hz.contains("120.00 Hz"));
    }
}

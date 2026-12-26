//! Start Menu state controller managing pinned app groups, color tags, quick folders,
//! instant search filtering, and embedded quick file browser state.

use crate::browser::QuickFileBrowser;
use parget_core::{QuickFolderKind, StartMenuConfig, StartPinEntry};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Interactive controller for Parget's optional custom Start Menu replacement.
#[derive(Debug, Clone, Default)]
pub struct StartMenuController {
    /// True when the floating custom Start Menu overlay is visible.
    pub open: bool,
    /// Instant search query typed at the top of the menu.
    pub search_query: String,
    /// Optional active color tag filter ID.
    pub active_tag_filter: Option<String>,
    /// Active tab inside Start Menu (`false` = Apps & Pins, `true` = Quick Files).
    pub files_mode: bool,
    /// Embedded fast multi-tab / dual-pane file browser.
    pub browser: QuickFileBrowser,
}

impl StartMenuController {
    /// Toggles Start Menu overlay visibility.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Returns pinned entries filtered by `search_query` and `active_tag_filter`.
    #[must_use]
    pub fn filtered_pins<'a>(&self, cfg: &'a StartMenuConfig) -> Vec<&'a StartPinEntry> {
        let q = self.search_query.trim().to_ascii_lowercase();
        cfg.pins
            .iter()
            .filter(|p| {
                let tag_ok = self
                    .active_tag_filter
                    .as_deref()
                    .is_none_or(|t| p.tag_id.as_deref() == Some(t));
                let query_ok = q.is_empty()
                    || p.label.to_ascii_lowercase().contains(&q)
                    || p.command.to_ascii_lowercase().contains(&q)
                    || p.group.to_ascii_lowercase().contains(&q);
                tag_ok && query_ok
            })
            .collect()
    }

    /// Groups filtered pins by `group` name for Category / Folder rendering.
    #[must_use]
    pub fn grouped_pins<'a>(
        &self,
        cfg: &'a StartMenuConfig,
    ) -> BTreeMap<String, Vec<&'a StartPinEntry>> {
        let mut map: BTreeMap<String, Vec<&'a StartPinEntry>> = BTreeMap::new();
        for p in self.filtered_pins(cfg) {
            map.entry(p.group.clone()).or_default().push(p);
        }
        map
    }
}

/// Adds or updates a pinned entry inside `cfg.pins`.
pub fn upsert_pin(cfg: &mut StartMenuConfig, pin: StartPinEntry) {
    if let Some(existing) = cfg.pins.iter_mut().find(|p| p.id == pin.id) {
        *existing = pin;
    } else {
        cfg.pins.push(pin);
    }
}

/// Removes a pinned entry by ID.
pub fn remove_pin(cfg: &mut StartMenuConfig, id: &str) -> bool {
    let before = cfg.pins.len();
    cfg.pins.retain(|p| p.id != id);
    cfg.pins.len() < before
}

/// Moves a pinned entry left or right in order.
pub fn reorder_pin(cfg: &mut StartMenuConfig, id: &str, move_right: bool) {
    if let Some(idx) = cfg.pins.iter().position(|p| p.id == id) {
        if move_right && idx + 1 < cfg.pins.len() {
            cfg.pins.swap(idx, idx + 1);
        } else if !move_right && idx > 0 {
            cfg.pins.swap(idx, idx - 1);
        }
    }
}

/// Renames a user color tag by ID.
pub fn rename_color_tag(cfg: &mut StartMenuConfig, tag_id: &str, new_name: &str) -> bool {
    let clean = new_name.trim();
    if clean.is_empty() {
        return false;
    }
    if let Some(tag) = cfg.color_tags.iter_mut().find(|t| t.id == tag_id) {
        tag.name = clean.to_string();
        return true;
    }
    false
}

/// Resolves a [`QuickFolderKind`] to the current user's filesystem directory path.
#[must_use]
pub fn resolve_quick_folder(kind: QuickFolderKind) -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    match kind {
        QuickFolderKind::Home => home,
        QuickFolderKind::Desktop => home.join("Desktop"),
        QuickFolderKind::Documents => home.join("Documents"),
        QuickFolderKind::Downloads => home.join("Downloads"),
        QuickFolderKind::Pictures => home.join("Pictures"),
        QuickFolderKind::Music => home.join("Music"),
        QuickFolderKind::Videos => home.join("Videos"),
    }
}

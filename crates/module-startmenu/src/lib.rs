#![forbid(unsafe_code)]
//! Optional custom Start Menu replacement with pinned app groups, user-renameable
//! color tags, quick user folders, power strip, and fast tabbed/dual-pane file browser
//! with archive peek and Quick Look previews.

pub mod browser;
pub mod menu;

pub use browser::{
    BrowserTab, FileEntry, FileEntryKind, FileSortMode, MAX_BROWSER_ENTRIES, QuickFileBrowser,
    QuickLookPreview, build_quick_look, is_zip_archive, peek_zip_entries,
};
pub use menu::{
    StartMenuController, remove_pin, rename_color_tag, reorder_pin, resolve_quick_folder,
    upsert_pin,
};

#[cfg(test)]
mod tests {
    use super::*;
    use parget_core::{StartMenuConfig, StartPinEntry};
    use std::io::Write;

    #[test]
    fn start_menu_pins_tags_and_grouping_work() {
        let mut cfg = StartMenuConfig::default();
        let ctrl = StartMenuController {
            active_tag_filter: Some("dev".to_string()),
            ..StartMenuController::default()
        };
        assert!(
            ctrl.filtered_pins(&cfg)
                .iter()
                .all(|p| p.tag_id.as_deref() == Some("dev"))
        );

        upsert_pin(
            &mut cfg,
            StartPinEntry {
                id: "rust".to_string(),
                label: "Cargo".to_string(),
                command: "wt.exe".to_string(),
                group: "Dev".to_string(),
                color_hex: "#38BDF8".to_string(),
                tag_id: Some("dev".to_string()),
                is_folder: false,
            },
        );
        let groups = ctrl.grouped_pins(&cfg);
        assert!(groups.contains_key("Dev"));
        assert!(rename_color_tag(&mut cfg, "dev", "Engineering"));
        assert!(remove_pin(&mut cfg, "rust"));
    }

    #[test]
    fn quick_file_browser_tabs_dual_pane_zip_peek_and_quick_look() {
        let dir = tempfile::tempdir().expect("tempdir");
        let note_path = dir.path().join("hello.md");
        std::fs::write(&note_path, "# Parget Start Menu\nFast preview").expect("write");

        let zip_path = dir.path().join("bundle.pgskin");
        {
            let file = std::fs::File::create(&zip_path).expect("zip file");
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("skin.toml", opts).expect("start");
            zw.write_all(b"name = \"Demo\"").expect("write");
            zw.start_file("../escape.txt", opts).expect("start bad");
            zw.write_all(b"bad").expect("write bad");
            zw.finish().expect("finish");
        }

        let mut browser = QuickFileBrowser::default();
        browser.new_tab(dir.path().to_path_buf(), false);
        assert!(browser.active_tab_mut().entries.len() >= 2);
        browser.set_dual_pane(true, false);
        assert!(browser.secondary_pane.is_some());

        // Peek inside archive cleanly blocks traversal entries.
        let entries = peek_zip_entries(&zip_path).expect("peek");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "skin.toml");

        browser.preview_item(&note_path);
        let preview = browser.quick_look.as_ref().expect("preview");
        assert_eq!(preview.badge, "Text");
        assert!(preview.snippet.contains("Fast preview"));
    }
}

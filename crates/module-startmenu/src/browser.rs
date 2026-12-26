//! Fast, non-freezing tabbed & dual-pane quick file browser with archive peek,
//! sorting, history navigation, color-tag support, and Quick Look text/metadata previews.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Maximum directory entries returned per refresh so huge folders stay responsive.
pub const MAX_BROWSER_ENTRIES: usize = 500;
/// Maximum bytes read for Quick Look text previews.
pub const MAX_PREVIEW_BYTES: usize = 4096;

/// Sort mode for browser entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FileSortMode {
    /// Alphabetical by name (folders first).
    #[default]
    Name,
    /// Largest files first.
    Size,
    /// Grouped by file extension.
    Extension,
}

/// Entry kind shown in the quick file browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileEntryKind {
    /// Standard directory.
    Directory,
    /// Regular file.
    File,
    /// Archive file inspectable directly without extraction.
    Archive,
}

/// Single row in a directory or archive listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Display name.
    pub name: String,
    /// Full path (or virtual archive entry name).
    pub path: PathBuf,
    /// Entry classification.
    pub kind: FileEntryKind,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Lowercase file extension without dot.
    pub extension: String,
    /// True for dotfiles / hidden entries.
    pub hidden: bool,
}

/// Metadata + optional text snippet produced by Quick Look preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLookPreview {
    /// Target path.
    pub path: PathBuf,
    /// Human-readable title.
    pub title: String,
    /// Size summary.
    pub size_label: String,
    /// Classification badge (`Folder`, `Archive`, `Text`, `Image`, `Binary`).
    pub badge: String,
    /// Optional UTF-8 text preview (or archive entry list summary).
    pub snippet: String,
}

/// Single browsing tab with back/forward history and filter query.
#[derive(Debug, Clone)]
pub struct BrowserTab {
    /// Current directory or archive path.
    pub current_path: PathBuf,
    /// True when peeking inside a ZIP/archive file instead of a directory.
    pub inside_archive: bool,
    /// Cached listing entries.
    pub entries: Vec<FileEntry>,
    /// Case-insensitive name filter.
    pub filter: String,
    /// Active sort mode.
    pub sort: FileSortMode,
    /// Back history stack.
    back_stack: Vec<PathBuf>,
    /// Forward history stack.
    forward_stack: Vec<PathBuf>,
    /// Last non-fatal error message.
    pub last_error: Option<String>,
}

impl BrowserTab {
    /// Opens a tab at `path` and loads its contents safely.
    #[must_use]
    pub fn open(path: PathBuf, show_hidden: bool) -> Self {
        let mut tab = Self {
            current_path: path,
            inside_archive: false,
            entries: Vec::new(),
            filter: String::new(),
            sort: FileSortMode::Name,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            last_error: None,
        };
        tab.refresh(show_hidden);
        tab
    }

    /// Reloads entries for `current_path` (supports both directories and ZIP/Parget archives).
    pub fn refresh(&mut self, show_hidden: bool) {
        self.last_error = None;
        if self.current_path.is_file() && is_zip_archive(&self.current_path) {
            self.inside_archive = true;
            match peek_zip_entries(&self.current_path) {
                Ok(list) => {
                    self.entries = list;
                    self.sort_entries();
                }
                Err(e) => {
                    self.entries.clear();
                    self.last_error = Some(e);
                }
            }
            return;
        }
        self.inside_archive = false;
        match read_dir_bounded(&self.current_path, show_hidden) {
            Ok(list) => {
                self.entries = list;
                self.sort_entries();
            }
            Err(e) => {
                self.entries.clear();
                self.last_error = Some(e);
            }
        }
    }

    /// Navigates to `next` directory or archive path, pushing current onto back stack.
    pub fn navigate(&mut self, next: PathBuf, show_hidden: bool) {
        if next == self.current_path {
            self.refresh(show_hidden);
            return;
        }
        self.back_stack.push(self.current_path.clone());
        self.forward_stack.clear();
        self.current_path = next;
        self.refresh(show_hidden);
    }

    /// Moves up to the parent directory if one exists.
    pub fn go_up(&mut self, show_hidden: bool) {
        if let Some(parent) = self.current_path.parent().map(Path::to_path_buf) {
            self.navigate(parent, show_hidden);
        }
    }

    /// Steps backward in tab history.
    pub fn go_back(&mut self, show_hidden: bool) {
        if let Some(prev) = self.back_stack.pop() {
            self.forward_stack.push(self.current_path.clone());
            self.current_path = prev;
            self.refresh(show_hidden);
        }
    }

    /// Steps forward in tab history.
    pub fn go_forward(&mut self, show_hidden: bool) {
        if let Some(next) = self.forward_stack.pop() {
            self.back_stack.push(self.current_path.clone());
            self.current_path = next;
            self.refresh(show_hidden);
        }
    }

    /// Returns filtered entries matching `self.filter`.
    #[must_use]
    pub fn filtered_entries(&self) -> Vec<&FileEntry> {
        let q = self.filter.trim().to_ascii_lowercase();
        self.entries
            .iter()
            .filter(|e| q.is_empty() || e.name.to_ascii_lowercase().contains(&q))
            .collect()
    }

    /// Re-sorts cached entries using `self.sort` (directories always appear first).
    pub fn sort_entries(&mut self) {
        let mode = self.sort;
        self.entries.sort_by(|a, b| {
            let dir_a = a.kind == FileEntryKind::Directory;
            let dir_b = b.kind == FileEntryKind::Directory;
            dir_b.cmp(&dir_a).then_with(|| match mode {
                FileSortMode::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
                FileSortMode::Size => b.size_bytes.cmp(&a.size_bytes),
                FileSortMode::Extension => a.extension.cmp(&b.extension).then_with(|| {
                    a.name
                        .to_ascii_lowercase()
                        .cmp(&b.name.to_ascii_lowercase())
                }),
            })
        });
    }
}

/// Multi-tab & optional dual-pane file browser embedded inside the custom Start Menu.
#[derive(Debug, Clone)]
pub struct QuickFileBrowser {
    /// Open primary tabs.
    pub tabs: Vec<BrowserTab>,
    /// Index of active primary tab.
    pub active_tab: usize,
    /// Optional secondary pane tab for side-by-side browsing.
    pub secondary_pane: Option<BrowserTab>,
    /// Currently previewed Quick Look item.
    pub quick_look: Option<QuickLookPreview>,
}

impl Default for QuickFileBrowser {
    fn default() -> Self {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        Self {
            tabs: vec![BrowserTab::open(home, false)],
            active_tab: 0,
            secondary_pane: None,
            quick_look: None,
        }
    }
}

impl QuickFileBrowser {
    /// Returns a mutable reference to the currently active primary tab.
    pub fn active_tab_mut(&mut self) -> &mut BrowserTab {
        if self.tabs.is_empty() {
            let home = std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map_or_else(|| PathBuf::from("."), PathBuf::from);
            self.tabs.push(BrowserTab::open(home, false));
            self.active_tab = 0;
        }
        let idx = self.active_tab.min(self.tabs.len() - 1);
        &mut self.tabs[idx]
    }

    /// Opens a new tab at `path` and activates it (capped at 8 tabs).
    pub fn new_tab(&mut self, path: PathBuf, show_hidden: bool) {
        if self.tabs.len() >= 8 {
            return;
        }
        self.tabs.push(BrowserTab::open(path, show_hidden));
        self.active_tab = self.tabs.len() - 1;
    }

    /// Closes tab at `index` (always keeping at least one tab open).
    pub fn close_tab(&mut self, index: usize) {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
    }

    /// Enables or disables the side-by-side secondary pane.
    pub fn set_dual_pane(&mut self, enabled: bool, show_hidden: bool) {
        if enabled && self.secondary_pane.is_none() {
            let path = self.active_tab_mut().current_path.clone();
            self.secondary_pane = Some(BrowserTab::open(path, show_hidden));
        } else if !enabled {
            self.secondary_pane = None;
        }
    }

    /// Populates Quick Look preview metadata for `path` (bounded read, zero panics).
    pub fn preview_item(&mut self, path: &Path) {
        self.quick_look = Some(build_quick_look(path));
    }
}

/// Checks if a file extension corresponds to a ZIP-based archive supported for peek browsing.
#[must_use]
pub fn is_zip_archive(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "zip" | "pgskin" | "pgwall" | "pgtheme" | "pgplug" | "pgpack" | "rmskin"
            )
        })
}

fn read_dir_bounded(dir: &Path, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    let iter = fs::read_dir(dir).map_err(|e| format!("Cannot read {}: {e}", dir.display()))?;
    let mut out = Vec::new();
    for entry_res in iter {
        if out.len() >= MAX_BROWSER_ENTRIES {
            break;
        }
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let hidden = name.starts_with('.');
        if hidden && !show_hidden {
            continue;
        }
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size_bytes = meta.as_ref().map_or(0, |m| m.len());
        let extension = if is_dir {
            String::new()
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default()
        };
        let kind = if is_dir {
            FileEntryKind::Directory
        } else if is_zip_archive(&path) {
            FileEntryKind::Archive
        } else {
            FileEntryKind::File
        };
        out.push(FileEntry {
            name,
            path,
            kind,
            size_bytes,
            extension,
            hidden,
        });
    }
    Ok(out)
}

/// Safely lists entries inside a ZIP/Parget archive without extracting (rejects traversal entries).
pub fn peek_zip_entries(archive_path: &Path) -> Result<Vec<FileEntry>, String> {
    let file = fs::File::open(archive_path)
        .map_err(|e| format!("Cannot open archive {}: {e}", archive_path.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("Invalid archive {}: {e}", archive_path.display()))?;
    let mut out = Vec::new();
    for i in 0..zip.len().min(MAX_BROWSER_ENTRIES) {
        let Ok(entry) = zip.by_index(i) else {
            continue;
        };
        let Ok(name_cow) = entry.name() else {
            continue;
        };
        let name = name_cow.to_string();
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            continue;
        }
        let is_dir = entry.is_dir();
        let extension = if is_dir {
            String::new()
        } else {
            Path::new(&name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default()
        };
        out.push(FileEntry {
            name: name.clone(),
            path: archive_path.join(name),
            kind: if is_dir {
                FileEntryKind::Directory
            } else {
                FileEntryKind::File
            },
            size_bytes: entry.size(),
            extension,
            hidden: false,
        });
    }
    Ok(out)
}

/// Builds a bounded Quick Look preview for a file, folder, or archive.
#[must_use]
pub fn build_quick_look(path: &Path) -> QuickLookPreview {
    let title = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Item")
        .to_string();
    if path.is_dir() {
        let count = fs::read_dir(path).map(|it| it.count()).unwrap_or(0);
        return QuickLookPreview {
            path: path.to_path_buf(),
            title,
            size_label: format!("{count} items"),
            badge: "Folder".to_string(),
            snippet: format!("Directory: {}", path.display()),
        };
    }
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let size_label = format_size(size);
    if is_zip_archive(path) {
        let snippet = match peek_zip_entries(path) {
            Ok(list) => list
                .iter()
                .take(12)
                .map(|e| format!("• {} ({})", e.name, format_size(e.size_bytes)))
                .collect::<Vec<_>>()
                .join("\n"),
            Err(e) => e,
        };
        return QuickLookPreview {
            path: path.to_path_buf(),
            title,
            size_label,
            badge: "Archive".to_string(),
            snippet,
        };
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif"
    ) {
        return QuickLookPreview {
            path: path.to_path_buf(),
            title,
            size_label,
            badge: "Image".to_string(),
            snippet: format!("Image asset ({ext}) — {}", path.display()),
        };
    }

    let is_text = matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "toml"
            | "json"
            | "rs"
            | "wgsl"
            | "ftl"
            | "ini"
            | "yaml"
            | "yml"
            | "csv"
            | "log"
    );
    if is_text && let Ok(f) = fs::File::open(path) {
        let mut buf = String::new();
        let _ = f.take(MAX_PREVIEW_BYTES as u64).read_to_string(&mut buf);
        return QuickLookPreview {
            path: path.to_path_buf(),
            title,
            size_label,
            badge: "Text".to_string(),
            snippet: buf,
        };
    }

    QuickLookPreview {
        path: path.to_path_buf(),
        title,
        size_label,
        badge: "Binary".to_string(),
        snippet: format!("File: {}", path.display()),
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GiB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

//! Windows system font weight slots, companion targets, registry names, substitutes,
//! managed filename generation, and runtime directory layout.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Managed filename marker used to identify Parget-compiled system font files.
pub const MANAGED_FONT_SUFFIX: &str = "_parget";

/// Minimum supported Windows major version (Windows 10/11).
pub const SUPPORTED_WINDOWS_MAJOR: u32 = 10;
/// Minimum supported Windows 10 build number.
pub const WINDOWS_10_MIN_BUILD: u32 = 10240;
/// First Windows 11 build number.
pub const WINDOWS_11_BUILD: u32 = 22000;

/// Minimum recommended free disk space for core font replacement (MB).
pub const PREFLIGHT_MIN_DISK_CORE_MB: u64 = 180;
/// Minimum recommended free disk space when including regional CJK stacks (MB).
pub const PREFLIGHT_MIN_DISK_CJK_MB: u64 = 1200;
/// Minimum recommended free disk space for restore operations (MB).
pub const PREFLIGHT_MIN_DISK_RESTORE_MB: u64 = 400;

/// Static UI font slots mapping slot key → canonical Windows font filename.
pub const STATIC_WEIGHTS: &[(&str, &str)] = &[
    ("regular", "segoeui.ttf"),
    ("bold", "segoeuib.ttf"),
    ("italic", "segoeuii.ttf"),
    ("bold_italic", "segoeuiz.ttf"),
    ("light", "segoeuil.ttf"),
    ("semilight", "segoeuisl.ttf"),
    ("semibold", "seguisb.ttf"),
    ("black", "seguibl.ttf"),
    ("black_italic", "seguibli.ttf"),
    ("light_italic", "seguili.ttf"),
    ("semibold_italic", "seguisbi.ttf"),
    ("semilight_italic", "seguisli.ttf"),
];

/// Variable UI font slot mapping.
pub const VARIABLE_WEIGHTS: &[(&str, &str)] = &[("variable", "SegUIVar.ttf")];

/// Monospace font slots mapping slot key → canonical Windows Consolas filename.
pub const CONSOLAS_WEIGHTS: &[(&str, &str)] = &[
    ("consolas_regular", "consola.ttf"),
    ("consolas_bold", "consolab.ttf"),
    ("consolas_italic", "consolai.ttf"),
    ("consolas_bold_italic", "consolaz.ttf"),
];

/// Additional monospace companion system files mapped to their default registry value names.
pub const MONO_COMPANION_FILES: &[(&str, &str)] = &[
    ("lucon.ttf", "Lucida Console (TrueType)"),
    ("CascadiaCode.ttf", "Cascadia Code Regular (TrueType)"),
    ("CascadiaMono.ttf", "Cascadia Mono Regular (TrueType)"),
];

/// Legacy UI companion system files mapped to their default registry value names.
pub const UI_COMPANION_FILES: &[(&str, &str)] = &[
    ("tahoma.ttf", "Tahoma (TrueType)"),
    ("tahomabd.ttf", "Tahoma Bold (TrueType)"),
    ("micross.ttf", "Microsoft Sans Serif (TrueType)"),
];

/// Optional regional East-Asian font collection files and the UI weights they pair with.
pub const REGIONAL_TARGET_FILES: &[(&str, &[&str])] = &[
    ("msyh.ttc", &["regular"]),
    ("msyhbd.ttc", &["bold"]),
    ("msyhl.ttc", &["light"]),
    ("msjh.ttc", &["regular"]),
    ("msjhbd.ttc", &["bold"]),
    ("msjhl.ttc", &["light"]),
    ("YuGothR.ttc", &["regular", "semilight"]),
    ("YuGothB.ttc", &["bold", "bold", "semibold"]),
    ("YuGothM.ttc", &["medium", "regular"]),
    ("YuGothL.ttc", &["light", "light"]),
    ("malgun.ttf", &["regular"]),
    ("malgunbd.ttf", &["bold"]),
    ("malgunsl.ttf", &["semilight"]),
];

/// `Segoe WPC` alias registry names paired with core weight slots.
pub const WPC_REGISTRY_NAMES: &[(&str, &str)] = &[
    ("regular", "Segoe WPC (TrueType)"),
    ("bold", "Segoe WPC Bold (TrueType)"),
    ("semibold", "Segoe WPC Semibold (TrueType)"),
    ("light", "Segoe WPC Light (TrueType)"),
    ("italic", "Segoe WPC Italic (TrueType)"),
];

/// `FontSubstitutes` entries applied so legacy Win32 dialogs & terminals follow the active font.
pub const FONT_SUBSTITUTES_APPLY: &[(&str, &str)] = &[
    ("MS Shell Dlg", "Segoe UI"),
    ("MS Shell Dlg 2", "Segoe UI"),
    ("MS Sans Serif", "Segoe UI"),
    ("Microsoft Sans Serif", "Segoe UI"),
    ("Tahoma", "Segoe UI"),
    ("Segoe WPC", "Segoe UI"),
    ("Cascadia Code", "Consolas"),
    ("Cascadia Mono", "Consolas"),
];

/// Default `FontSubstitutes` values restored during rollback.
pub const FONT_SUBSTITUTES_RESTORE: &[(&str, &str)] = &[
    ("MS Shell Dlg", "Microsoft Sans Serif"),
    ("MS Shell Dlg 2", "Tahoma"),
];

/// Additional `FontSubstitutes` values deleted during rollback.
pub const FONT_SUBSTITUTES_DELETE_ON_RESTORE: &[&str] = &[
    "MS Sans Serif",
    "Microsoft Sans Serif",
    "Tahoma",
    "Segoe WPC",
    "Segoe WPC Semibold",
    "Segoe UI Variable Text",
    "Segoe UI Variable Display",
    "Segoe UI Variable Small",
    "Cascadia Code",
    "Cascadia Mono",
];

/// Descriptor of a single system font weight slot shown in UI and CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontWeightSlot {
    /// Stable slot identifier (e.g., `regular`, `semibold`, `consolas_bold`).
    pub key: String,
    /// Human-friendly display title.
    pub label: String,
    /// Canonical Windows font filename (e.g., `segoeui.ttf`).
    pub system_filename: String,
    /// Windows `Fonts` registry value name.
    pub registry_name: String,
    /// Target OS/2 weight class.
    pub target_weight: u16,
    /// True when the slot expects an italic/oblique face.
    pub target_italic: bool,
    /// True when the slot belongs to the monospace group.
    pub is_mono: bool,
    /// True when the slot targets the Variable UI font.
    pub is_variable: bool,
}

/// Returns the Windows `Fonts` registry value name for a slot key.
#[must_use]
pub fn registry_name_for_slot(slot: &str) -> Option<&'static str> {
    match slot {
        "regular" => Some("Segoe UI (TrueType)"),
        "bold" => Some("Segoe UI Bold (TrueType)"),
        "italic" => Some("Segoe UI Italic (TrueType)"),
        "bold_italic" => Some("Segoe UI Bold Italic (TrueType)"),
        "light" => Some("Segoe UI Light (TrueType)"),
        "semilight" => Some("Segoe UI Semilight (TrueType)"),
        "semibold" => Some("Segoe UI Semibold (TrueType)"),
        "black" => Some("Segoe UI Black (TrueType)"),
        "black_italic" => Some("Segoe UI Black Italic (TrueType)"),
        "light_italic" => Some("Segoe UI Light Italic (TrueType)"),
        "semibold_italic" => Some("Segoe UI Semibold Italic (TrueType)"),
        "semilight_italic" => Some("Segoe UI Semilight Italic (TrueType)"),
        "variable" => Some("Segoe UI Variable (TrueType)"),
        "consolas_regular" => Some("Consolas (TrueType)"),
        "consolas_bold" => Some("Consolas Bold (TrueType)"),
        "consolas_italic" => Some("Consolas Italic (TrueType)"),
        "consolas_bold_italic" => Some("Consolas Bold Italic (TrueType)"),
        _ => None,
    }
}

/// Returns `(os2_weight_class, is_italic)` target for a static or monospace slot key.
#[must_use]
pub fn weight_target(slot: &str) -> Option<(u16, bool)> {
    match slot {
        "regular" | "consolas_regular" => Some((400, false)),
        "bold" | "consolas_bold" => Some((700, false)),
        "italic" | "consolas_italic" => Some((400, true)),
        "bold_italic" | "consolas_bold_italic" => Some((700, true)),
        "light" => Some((300, false)),
        "semilight" => Some((350, false)),
        "semibold" => Some((600, false)),
        "black" => Some((900, false)),
        "black_italic" => Some((900, true)),
        "light_italic" => Some((300, true)),
        "semibold_italic" => Some((600, true)),
        "semilight_italic" => Some((350, true)),
        _ => None,
    }
}

/// Returns human-friendly label for a slot key.
#[must_use]
pub fn slot_display_label(slot: &str) -> &'static str {
    match slot {
        "regular" => "Regular",
        "bold" => "Bold",
        "italic" => "Italic",
        "bold_italic" => "Bold Italic",
        "light" => "Light",
        "semilight" => "Semilight",
        "semibold" => "Semibold",
        "black" => "Black",
        "black_italic" => "Black Italic",
        "light_italic" => "Light Italic",
        "semibold_italic" => "Semibold Italic",
        "semilight_italic" => "Semilight Italic",
        "variable" => "Variable UI",
        "consolas_regular" => "Consolas Regular",
        "consolas_bold" => "Consolas Bold",
        "consolas_italic" => "Consolas Italic",
        "consolas_bold_italic" => "Consolas Bold Italic",
        _ => "Custom Slot",
    }
}

/// Returns the ordered list of all known system font weight slots.
#[must_use]
pub fn all_weight_slots() -> Vec<FontWeightSlot> {
    let mut slots =
        Vec::with_capacity(STATIC_WEIGHTS.len() + VARIABLE_WEIGHTS.len() + CONSOLAS_WEIGHTS.len());
    for &(key, filename) in STATIC_WEIGHTS {
        let (target_weight, target_italic) = weight_target(key).unwrap_or((400, false));
        slots.push(FontWeightSlot {
            key: key.to_string(),
            label: slot_display_label(key).to_string(),
            system_filename: filename.to_string(),
            registry_name: registry_name_for_slot(key).unwrap_or_default().to_string(),
            target_weight,
            target_italic,
            is_mono: false,
            is_variable: false,
        });
    }
    for &(key, filename) in VARIABLE_WEIGHTS {
        slots.push(FontWeightSlot {
            key: key.to_string(),
            label: slot_display_label(key).to_string(),
            system_filename: filename.to_string(),
            registry_name: registry_name_for_slot(key).unwrap_or_default().to_string(),
            target_weight: 400,
            target_italic: false,
            is_mono: false,
            is_variable: true,
        });
    }
    for &(key, filename) in CONSOLAS_WEIGHTS {
        let (target_weight, target_italic) = weight_target(key).unwrap_or((400, false));
        slots.push(FontWeightSlot {
            key: key.to_string(),
            label: slot_display_label(key).to_string(),
            system_filename: filename.to_string(),
            registry_name: registry_name_for_slot(key).unwrap_or_default().to_string(),
            target_weight,
            target_italic,
            is_mono: true,
            is_variable: false,
        });
    }
    slots
}

/// Returns active system weight slots present inside `fonts_dir` (always includes static UI weights).
#[must_use]
pub fn get_system_weights(fonts_dir: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for &(key, filename) in STATIC_WEIGHTS {
        map.insert(key.to_string(), filename.to_string());
    }
    if fonts_dir.join("SegUIVar.ttf").exists() {
        for &(key, filename) in VARIABLE_WEIGHTS {
            map.insert(key.to_string(), filename.to_string());
        }
    }
    for &(key, filename) in CONSOLAS_WEIGHTS {
        if fonts_dir.join(filename).exists() {
            map.insert(key.to_string(), filename.to_string());
        }
    }
    map
}

/// Returns existing monospace companion files present in `fonts_dir`.
#[must_use]
pub fn get_existing_mono_companions(fonts_dir: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for &(fname, reg_name) in MONO_COMPANION_FILES {
        if fonts_dir.join(fname).exists() {
            map.insert(fname.to_string(), reg_name.to_string());
        }
    }
    map
}

/// Returns existing legacy UI companion files present in `fonts_dir`.
#[must_use]
pub fn get_existing_ui_companions(fonts_dir: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for &(fname, reg_name) in UI_COMPANION_FILES {
        if fonts_dir.join(fname).exists() {
            map.insert(fname.to_string(), reg_name.to_string());
        }
    }
    map
}

/// Returns existing regional East-Asian font targets present in `fonts_dir`.
#[must_use]
pub fn get_existing_regional_targets(fonts_dir: &Path) -> BTreeMap<String, Vec<String>> {
    let mut map = BTreeMap::new();
    for &(fname, weights) in REGIONAL_TARGET_FILES {
        if fonts_dir.join(fname).exists() {
            map.insert(
                fname.to_string(),
                weights.iter().map(|w| (*w).to_string()).collect(),
            );
        }
    }
    map
}

/// Computes the canonical Windows `Fonts` registry target map for the active weight set.
#[must_use]
pub fn default_registry_targets(
    weights: Option<&BTreeMap<String, String>>,
    fonts_dir: &Path,
) -> BTreeMap<String, String> {
    let owned;
    let active = match weights {
        Some(w) => w,
        None => {
            owned = get_system_weights(fonts_dir);
            &owned
        }
    };

    let mut targets = BTreeMap::new();
    for (weight, filename) in active {
        if let Some(reg_name) = registry_name_for_slot(weight) {
            targets.insert(reg_name.to_string(), filename.clone());
        }
    }
    for &(weight, reg_name) in WPC_REGISTRY_NAMES {
        if let Some(filename) = active.get(weight) {
            targets.insert(reg_name.to_string(), filename.clone());
        }
    }
    for (fname, reg_name) in get_existing_mono_companions(fonts_dir) {
        targets.insert(reg_name, fname);
    }
    targets
}

/// Returns the deterministic managed font output filename (`<stem>_parget_<sha6>.ttf`).
#[must_use]
pub fn managed_filename(system_file: &str, source_path: Option<&Path>) -> String {
    let sys_path = Path::new(system_file);
    let stem = sys_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("font");
    let ext = source_path
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|s| format!(".{}", s.to_ascii_lowercase()))
        .or_else(|| {
            sys_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| format!(".{}", s.to_ascii_lowercase()))
        })
        .unwrap_or_else(|| ".ttf".to_string());

    let mut hasher = Sha256::new();
    if let Some(src) = source_path {
        let canonical = src.canonicalize().unwrap_or_else(|_| src.to_path_buf());
        hasher.update(canonical.to_string_lossy().as_bytes());
    } else {
        hasher.update(system_file.as_bytes());
    }
    let digest = hex::encode(hasher.finalize());
    let short_id = &digest[..6];
    format!("{stem}{MANAGED_FONT_SUFFIX}_{short_id}{ext}")
}

/// Resolves the `FontSubstitutes` key/value pairs to write when applying custom fonts.
#[must_use]
pub fn font_substitutes_for_apply(fonts_dir: &Path) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = FONT_SUBSTITUTES_APPLY
        .iter()
        .map(|&(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let var_target = if fonts_dir.join("SegUIVar.ttf").exists() {
        "Segoe UI Variable"
    } else {
        "Segoe UI"
    };
    entries.push(("Segoe UI Variable Text".to_string(), var_target.to_string()));
    entries.push((
        "Segoe UI Variable Display".to_string(),
        var_target.to_string(),
    ));
    entries.push((
        "Segoe UI Variable Small".to_string(),
        var_target.to_string(),
    ));
    entries
}

/// Filesystem paths managed by Parget's System Fonts subsystem.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontRuntimePaths {
    /// Directory containing active OS font files (e.g., `C:\Windows\Fonts`).
    pub fonts_dir: PathBuf,
    /// Persistent backup directory for verified original font files.
    pub backup_dir: PathBuf,
    /// Persistent staging directory for compiled `.ttf` outputs.
    pub staging_dir: PathBuf,
    /// Local cache directory for downloaded font packs.
    pub cache_dir: PathBuf,
    /// JSON state manifest path.
    pub state_path: PathBuf,
}

impl FontRuntimePaths {
    /// Discovers platform-appropriate default directories.
    #[must_use]
    pub fn discover() -> Self {
        #[cfg(target_os = "windows")]
        let fonts_dir = {
            let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
            PathBuf::from(windir).join("Fonts")
        };
        #[cfg(not(target_os = "windows"))]
        let fonts_dir = {
            let candidate = PathBuf::from("/usr/share/fonts/truetype");
            if candidate.is_dir() {
                candidate
            } else {
                std::env::temp_dir().join("parget-sim-fonts")
            }
        };

        #[cfg(target_os = "windows")]
        let root = {
            let pd = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".to_string());
            PathBuf::from(pd).join("Parget").join("fonts")
        };
        #[cfg(not(target_os = "windows"))]
        let root = {
            let base = std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
                    PathBuf::from(home).join(".local/share")
                });
            base.join("parget").join("fonts")
        };

        Self::from_roots(fonts_dir, root)
    }

    /// Creates a [`FontRuntimePaths`] layout anchored at custom directories (useful for CLI & tests).
    #[must_use]
    pub fn from_roots(fonts_dir: PathBuf, state_root: PathBuf) -> Self {
        Self {
            fonts_dir,
            backup_dir: state_root.join("backup"),
            staging_dir: state_root.join("staging"),
            cache_dir: state_root.join("cache"),
            state_path: state_root.join("state.json"),
        }
    }

    /// Ensures all mutable runtime directories exist.
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.backup_dir)?;
        std::fs::create_dir_all(&self.staging_dir)?;
        std::fs::create_dir_all(&self.cache_dir)?;
        if let Some(parent) = self.state_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }
}

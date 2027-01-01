use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Display behavior for the top shortcut bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarMode {
    /// Reserves screen space at the top edge via SHAppBarMessage so maximized windows stay below it.
    Docked,
    /// Floats topmost as a thin invisible trigger strip until the cursor hits the top edge.
    AutoHide,
}

/// Single shortcut pinned to the bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutEntry {
    pub path: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_icon: Option<String>,
}

/// Default hover delay before expanding the bar in Auto-hide mode (prevents accidental reveals).
pub const DEFAULT_AUTOHIDE_SHOW_DELAY_MS: u32 = 500;

fn default_autohide_show_delay_ms() -> u32 {
    DEFAULT_AUTOHIDE_SHOW_DELAY_MS
}

/// Persistent user configuration stored as JSON under `%APPDATA%\BockBar\config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarConfig {
    pub mode: BarMode,
    pub icon_size: i32,
    pub bar_height: i32,
    pub start_with_windows: bool,
    #[serde(default = "default_autohide_show_delay_ms")]
    pub autohide_show_delay_ms: u32,
    pub shortcuts: Vec<ShortcutEntry>,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            mode: BarMode::Docked,
            icon_size: 28,
            bar_height: 44,
            start_with_windows: true,
            autohide_show_delay_ms: DEFAULT_AUTOHIDE_SHOW_DELAY_MS,
            shortcuts: Vec::new(),
        }
    }
}

/// Derives a readable tooltip label from a file, shortcut, or directory path.
pub fn derive_shortcut_label(raw_path: &str) -> String {
    let trimmed = raw_path.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return raw_path.trim().to_string();
    }

    let path = Path::new(trimmed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(trimmed);

    let lower = file_name.to_ascii_lowercase();
    for ext in [".lnk", ".exe", ".url", ".bat", ".cmd"] {
        if let Some(stem) = file_name.len().checked_sub(ext.len()) {
            if lower.ends_with(ext) && stem > 0 {
                return file_name[..stem].to_string();
            }
        }
    }

    file_name.to_string()
}

/// Resolves the directory storing `config.json` (`%APPDATA%\BockBar`, with exe-dir fallback).
pub fn resolve_config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("BockBar");
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            return parent.to_path_buf();
        }
    }

    PathBuf::from(".")
}

/// Returns the full path to `config.json` inside `resolve_config_dir()`.
pub fn resolve_config_file_path() -> PathBuf {
    resolve_config_dir().join("config.json")
}

/// Loads `BarConfig` from disk; returns defaults when the file is missing or unreadable.
pub fn load_bar_config(config_path: &Path) -> (BarConfig, bool) {
    let content = match fs::read_to_string(config_path) {
        Ok(text) => text,
        Err(_) => return (BarConfig::default(), false),
    };

    match serde_json::from_str::<BarConfig>(&content) {
        Ok(mut config) => {
            // Clamp dimensions and delay so a hand-edited JSON file cannot break the bar.
            config.icon_size = config.icon_size.clamp(16, 48);
            config.bar_height = config.bar_height.clamp(28, 80);
            config.autohide_show_delay_ms = config.autohide_show_delay_ms.min(3000);
            (config, true)
        }
        Err(_) => (BarConfig::default(), false),
    }
}

/// Saves `BarConfig` atomically using a temporary sibling file followed by rename/replace.
pub fn save_bar_config(config_path: &Path, config: &BarConfig) -> io::Result<()> {
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let serialized = serde_json::to_string_pretty(config)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

    let tmp_path = config_path.with_extension("json.tmp");
    fs::write(&tmp_path, serialized)?;

    // On Windows `fs::rename` fails if the destination exists, so remove it after staging `.tmp`.
    if config_path.exists() {
        fs::remove_file(config_path)?;
    }
    fs::rename(&tmp_path, config_path)
}

/// Inserts a shortcut at `index` (or appends when `None`), ignoring case-insensitive duplicates.
pub fn add_shortcut_at(
    shortcuts: &mut Vec<ShortcutEntry>,
    raw_path: String,
    index: Option<usize>,
) -> bool {
    let normalized = raw_path.trim().to_string();
    if normalized.is_empty() {
        return false;
    }

    let already_exists = shortcuts
        .iter()
        .any(|item| item.path.eq_ignore_ascii_case(&normalized));
    if already_exists {
        return false;
    }

    let entry = ShortcutEntry {
        label: derive_shortcut_label(&normalized),
        path: normalized,
        custom_icon: None,
    };

    match index {
        Some(pos) => shortcuts.insert(pos.min(shortcuts.len()), entry),
        None => shortcuts.push(entry),
    }
    true
}

/// Counts shortcuts whose resolved target path does not exist on disk.
pub fn count_broken_shortcuts(shortcuts: &[ShortcutEntry], base_dir: &Path) -> usize {
    shortcuts
        .iter()
        .filter(|entry| !crate::portable_storage::resolve_stored_path(&entry.path, base_dir).exists())
        .count()
}

/// Removes shortcuts whose resolved target path does not exist on disk and returns how many were removed.
pub fn remove_broken_shortcuts(shortcuts: &mut Vec<ShortcutEntry>, base_dir: &Path) -> usize {
    let before = shortcuts.len();
    shortcuts.retain(|entry| crate::portable_storage::resolve_stored_path(&entry.path, base_dir).exists());
    before - shortcuts.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_uses_docked_autostart() {
        let cfg = BarConfig::default();
        assert_eq!(cfg.mode, BarMode::Docked);
        assert_eq!(cfg.icon_size, 28);
        assert_eq!(cfg.bar_height, 44);
        assert!(cfg.start_with_windows);
        assert_eq!(cfg.autohide_show_delay_ms, DEFAULT_AUTOHIDE_SHOW_DELAY_MS);
        assert!(cfg.shortcuts.is_empty());
    }

    #[test]
    fn legacy_config_without_delay_defaults_to_500ms() {
        let temp_dir =
            std::env::temp_dir().join(format!("bockbar_legacy_{}", std::process::id()));
        let config_path = temp_dir.join("config.json");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).expect("create temp dir");
        fs::write(
            &config_path,
            r#"{"mode":"AutoHide","icon_size":28,"bar_height":44,"start_with_windows":true,"shortcuts":[]}"#,
        )
        .expect("write legacy config");

        let (loaded, existed) = load_bar_config(&config_path);
        assert!(existed);
        assert_eq!(loaded.autohide_show_delay_ms, 500);
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn derive_label_strips_known_extensions_and_slashes() {
        assert_eq!(
            derive_shortcut_label(r"C:\Users\Public\Desktop\Firefox.lnk"),
            "Firefox"
        );
        assert_eq!(derive_shortcut_label(r"C:\Windows\notepad.exe"), "notepad");
        assert_eq!(derive_shortcut_label(r"C:\Projects\MyApp\"), "MyApp");
        assert_eq!(derive_shortcut_label(r"C:\"), "C:");
    }

    #[test]
    fn add_shortcut_deduplicates_case_insensitively() {
        let mut items = Vec::new();
        assert!(add_shortcut_at(
            &mut items,
            r"C:\Windows\Notepad.exe".to_string(),
            None
        ));
        assert!(!add_shortcut_at(
            &mut items,
            r"c:\windows\notepad.exe".to_string(),
            Some(0)
        ));
        assert!(add_shortcut_at(
            &mut items,
            r"C:\Windows\explorer.exe".to_string(),
            Some(0)
        ));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "explorer");
        assert_eq!(items[1].label, "Notepad");
    }

    #[test]
    fn atomic_save_and_load_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("bockbar_test_{}", std::process::id()));
        let config_path = temp_dir.join("config.json");
        let _ = fs::remove_dir_all(&temp_dir);

        let mut cfg = BarConfig::default();
        cfg.mode = BarMode::AutoHide;
        add_shortcut_at(&mut cfg.shortcuts, r"C:\Windows\notepad.exe".to_string(), None);

        save_bar_config(&config_path, &cfg).expect("save config should succeed");
        let (loaded, existed) = load_bar_config(&config_path);
        assert!(existed);
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

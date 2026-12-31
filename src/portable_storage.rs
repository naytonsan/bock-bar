use crate::shortcut_config::{derive_shortcut_label, resolve_config_dir};
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READWRITE,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

/// Folder name storing managed shortcuts next to `BockBar.exe`.
pub const SHORTCUTS_FOLDER_NAME: &str = "Atalhos";
/// Folder name storing generated or imported `.ico` files next to `BockBar.exe`.
pub const ICONS_FOLDER_NAME: &str = "ico";

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

/// Returns the portable base directory (exe folder if writable, else `%APPDATA%\BockBar`).
pub fn resolve_portable_base_dir(exe_path: &Path) -> PathBuf {
    if let Some(parent) = exe_path.parent() {
        if !parent.as_os_str().is_empty() && is_directory_writable(parent) {
            return parent.to_path_buf();
        }
    }
    resolve_config_dir()
}

fn is_directory_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".bockbar_write_probe_{}", std::process::id()));
    if fs::write(&probe, b"").is_ok() {
        let _ = fs::remove_file(&probe);
        true
    } else {
        false
    }
}

/// Returns `<base_dir>\Atalhos`.
pub fn shortcuts_folder(base_dir: &Path) -> PathBuf {
    base_dir.join(SHORTCUTS_FOLDER_NAME)
}

/// Returns `<base_dir>\ico`.
pub fn icons_folder(base_dir: &Path) -> PathBuf {
    base_dir.join(ICONS_FOLDER_NAME)
}

/// Ensures both `Atalhos` and `ico` directories exist and returns `(shortcuts_dir, icons_dir)`.
pub fn ensure_storage_folders(base_dir: &Path) -> (PathBuf, PathBuf) {
    let shortcuts_dir = shortcuts_folder(base_dir);
    let icons_dir = icons_folder(base_dir);
    let _ = fs::create_dir_all(&shortcuts_dir);
    let _ = fs::create_dir_all(&icons_dir);
    (shortcuts_dir, icons_dir)
}

/// Converts an absolute path inside `base_dir` to a portable relative path string.
pub fn to_portable_stored_path(abs_path: &Path, base_dir: &Path) -> String {
    if let Ok(rel) = abs_path.strip_prefix(base_dir) {
        return rel.to_string_lossy().to_string();
    }
    let abs_norm = normalize_for_compare(abs_path);
    let base_norm = normalize_for_compare(base_dir);
    let prefix = if base_norm.ends_with('\\') {
        base_norm
    } else {
        format!("{base_norm}\\")
    };
    if abs_norm.starts_with(&prefix) {
        let raw = abs_path.to_string_lossy();
        let trimmed = raw.get(prefix.len()..).unwrap_or(&raw);
        return trimmed.to_string();
    }
    abs_path.to_string_lossy().to_string()
}

/// Resolves a stored relative or absolute path against `base_dir`.
pub fn resolve_stored_path(stored: &str, base_dir: &Path) -> PathBuf {
    let path = Path::new(stored);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

fn normalize_for_compare(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Returns true when `candidate` resides inside `parent_dir` (case-insensitive on Windows).
pub fn is_path_inside_dir(candidate: &Path, parent_dir: &Path) -> bool {
    let cand = normalize_for_compare(candidate);
    let parent = normalize_for_compare(parent_dir);
    if parent.is_empty() {
        return false;
    }
    let prefix = format!("{parent}\\");
    cand.starts_with(&prefix)
}

/// Returns a collision-safe file path inside `dir` preserving `stem` and `ext`.
pub fn unique_destination_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let clean_stem = sanitize_filename(stem);
    let clean_ext = ext.trim_start_matches('.');
    let first = dir.join(format!("{clean_stem}.{clean_ext}"));
    if !first.exists() {
        return first;
    }

    for counter in 2..=999 {
        let candidate = dir.join(format!("{clean_stem} ({counter}).{clean_ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

/// Strips Windows-forbidden filename characters so generated names are always valid.
pub fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|ch| match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => ch,
        })
        .collect();
    let trimmed = cleaned.trim_matches([' ', '.']);
    if trimmed.is_empty() {
        "atalho".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Imports a dropped or selected item into `shortcuts_dir`.
///
/// `.lnk` and `.url` files are copied verbatim so deleting the original Desktop shortcut never
/// breaks the bar. Executables, files, and folders get a lightweight generated `.lnk` instead
/// of duplicating large binaries or directories.
pub fn import_shortcut_into_store(source: &Path, shortcuts_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(shortcuts_dir).map_err(|err| format!("create Atalhos failed: {err}"))?;

    if is_path_inside_dir(source, shortcuts_dir) {
        return Ok(source.to_path_buf());
    }

    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "lnk" || ext == "url" {
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("atalho");
        let dest = unique_destination_path(shortcuts_dir, stem, &ext);
        fs::copy(source, &dest).map_err(|err| format!("copy shortcut failed: {err}"))?;
        return Ok(dest);
    }

    let label = derive_shortcut_label(&source.to_string_lossy());
    let dest = unique_destination_path(shortcuts_dir, &label, "lnk");
    create_shell_shortcut(source, &dest)?;
    Ok(dest)
}

fn create_shell_shortcut(target: &Path, lnk_dest: &Path) -> Result<(), String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|err| format!("CoCreateInstance(ShellLink) failed: {err}"))?;
        let target_wide = to_wide_null(&target.to_string_lossy());
        link.SetPath(PCWSTR(target_wide.as_ptr()))
            .map_err(|err| format!("SetPath failed: {err}"))?;

        if target.is_file() {
            if let Some(parent) = target.parent() {
                let dir_wide = to_wide_null(&parent.to_string_lossy());
                let _ = link.SetWorkingDirectory(PCWSTR(dir_wide.as_ptr()));
            }
        }

        let persist: IPersistFile = link
            .cast()
            .map_err(|err| format!("cast to IPersistFile failed: {err}"))?;
        let dest_wide = to_wide_null(&lnk_dest.to_string_lossy());
        persist
            .Save(PCWSTR(dest_wide.as_ptr()), true)
            .map_err(|err| format!("IPersistFile::Save failed: {err}"))?;
    }
    Ok(())
}

/// Updates the icon location embedded inside a `.lnk` file on disk.
pub fn update_lnk_icon(lnk_path: &Path, ico_path: &Path) -> Result<(), String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|err| format!("CoCreateInstance(ShellLink) failed: {err}"))?;
        let persist: IPersistFile = link
            .cast()
            .map_err(|err| format!("cast to IPersistFile failed: {err}"))?;

        let lnk_wide = to_wide_null(&lnk_path.to_string_lossy());
        persist
            .Load(PCWSTR(lnk_wide.as_ptr()), STGM_READWRITE)
            .map_err(|err| format!("IPersistFile::Load failed: {err}"))?;

        let ico_wide = to_wide_null(&ico_path.to_string_lossy());
        link.SetIconLocation(PCWSTR(ico_wide.as_ptr()), 0)
            .map_err(|err| format!("SetIconLocation failed: {err}"))?;

        persist
            .Save(PCWSTR::null(), true)
            .map_err(|err| format!("IPersistFile::Save failed: {err}"))?;
    }
    Ok(())
}

/// Deletes a shortcut file ONLY if it is safely located inside `shortcuts_dir`.
pub fn delete_managed_shortcut_file(abs_path: &Path, shortcuts_dir: &Path) -> bool {
    if !is_path_inside_dir(abs_path, shortcuts_dir) {
        return false;
    }
    if abs_path.exists() {
        fs::remove_file(abs_path).is_ok()
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bockbar_store_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn portable_relative_and_resolve_roundtrip() {
        let base = Path::new(r"C:\Tools\BockBar");
        let inside = Path::new(r"C:\Tools\BockBar\Atalhos\Editor.lnk");
        let stored = to_portable_stored_path(inside, base);
        assert_eq!(stored, r"Atalhos\Editor.lnk");
        assert_eq!(resolve_stored_path(&stored, base), inside);

        let outside = Path::new(r"D:\Apps\Other.exe");
        assert_eq!(to_portable_stored_path(outside, base), r"D:\Apps\Other.exe");
    }

    #[test]
    fn unique_destination_handles_collisions() {
        let dir = temp_dir("unique");
        let first = unique_destination_path(&dir, "App", "lnk");
        assert!(first.ends_with("App.lnk"));
        fs::write(&first, b"1").expect("write first");

        let second = unique_destination_path(&dir, "App", "lnk");
        assert!(second.ends_with("App (2).lnk"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_copies_lnk_and_url_without_touching_original() {
        let root = temp_dir("import");
        let external = root.join("external");
        let store = root.join("Atalhos");
        fs::create_dir_all(&external).expect("create external");

        let src_url = external.join("Site.url");
        fs::write(&src_url, b"[InternetShortcut]\r\nURL=https://example.com\r\n").expect("write");

        let imported = import_shortcut_into_store(&src_url, &store).expect("import url");
        assert!(imported.exists());
        assert!(is_path_inside_dir(&imported, &store));

        fs::remove_file(&src_url).expect("remove original");
        assert!(imported.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_managed_refuses_files_outside_store() {
        let root = temp_dir("delete_guard");
        let external_file = root.join("keep_me.lnk");
        let store = root.join("Atalhos");
        fs::create_dir_all(&store).expect("create store");
        fs::write(&external_file, b"x").expect("write external");

        assert!(!delete_managed_shortcut_file(&external_file, &store));
        assert!(external_file.exists());

        let managed_file = store.join("remove_me.lnk");
        fs::write(&managed_file, b"x").expect("write managed");
        assert!(delete_managed_shortcut_file(&managed_file, &store));
        assert!(!managed_file.exists());

        let _ = fs::remove_dir_all(&root);
    }
}

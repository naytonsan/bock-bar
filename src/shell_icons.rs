use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHGetImageList, ShellExecuteW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    SHGFI_SYSICONINDEX, SHIL_EXTRALARGE, SHIL_LARGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, LoadImageW, MessageBoxW, HICON, IMAGE_ICON, LR_LOADFROMFILE, MB_ICONERROR, MB_OK,
    SW_SHOWNORMAL,
};

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

/// RAII wrapper ensuring Win32 `HICON` handles are always destroyed on drop.
pub struct OwnedIcon(pub HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }
}

/// Cache of extracted shell icons keyed by lowercase shortcut path.
#[derive(Default)]
pub struct ShortcutIconCache {
    entries: HashMap<String, OwnedIcon>,
}

/// Extracts the pure base icon from the Windows System Image List without shortcut overlays.
///
/// Using `SHGFI_SYSICONINDEX` + `IImageList::GetIcon` avoids the `.lnk` shortcut arrow overlay
/// that `SHGFI_ICON` can bake in, and retrieves crisp 48x48 (`SHIL_EXTRALARGE`) artwork.
fn load_clean_shell_icon(wide_path: &[u16]) -> Option<HICON> {
    let mut info = SHFILEINFOW::default();
    let index_ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide_path.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        )
    };
    if index_ok != 0 {
        for size_id in [SHIL_EXTRALARGE as i32, SHIL_LARGE as i32] {
            if let Ok(image_list) = unsafe { SHGetImageList::<IImageList>(size_id) } {
                if let Ok(icon) = unsafe { image_list.GetIcon(info.iIcon, ILD_TRANSPARENT.0) } {
                    if !icon.is_invalid() {
                        return Some(icon);
                    }
                }
            }
        }
    }

    let mut fallback = SHFILEINFOW::default();
    let result = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide_path.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut fallback),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if result == 0 || fallback.hIcon.is_invalid() {
        None
    } else {
        Some(fallback.hIcon)
    }
}

impl ShortcutIconCache {
    /// Returns the cached icon for a shortcut, preferring `custom_ico` when present on disk.
    pub fn get_or_load_with_override(
        &mut self,
        resolved_path: &Path,
        custom_ico: Option<&Path>,
        icon_px: i32,
    ) -> Option<HICON> {
        let key = format!(
            "{}|{}|{icon_px}",
            resolved_path.to_string_lossy().to_ascii_lowercase(),
            custom_ico
                .map(|p| p.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        );
        if let Some(owned) = self.entries.get(&key) {
            return Some(owned.0);
        }

        let handle = if let Some(ico_path) = custom_ico.filter(|p| p.exists()) {
            load_custom_ico_file(ico_path, icon_px)?
        } else {
            if !resolved_path.exists() {
                return None;
            }
            let wide_path = to_wide_null(&resolved_path.to_string_lossy());
            load_clean_shell_icon(&wide_path)?
        };

        self.entries.insert(key, OwnedIcon(handle));
        Some(handle)
    }

    /// Clears all cached icons so newly updated custom icons repaint immediately.
    pub fn clear_all(&mut self) {
        self.entries.clear();
    }

    /// Evicts cached icons associated with a shortcut path.
    pub fn remove(&mut self, resolved_path: &str) {
        let prefix = format!("{}|", resolved_path.to_ascii_lowercase());
        self.entries.retain(|key, _| !key.starts_with(&prefix));
    }
}

fn load_custom_ico_file(ico_path: &Path, icon_px: i32) -> Option<HICON> {
    let wide = to_wide_null(&ico_path.to_string_lossy());
    let size = icon_px.max(16);
    let handle = unsafe {
        LoadImageW(
            None,
            PCWSTR(wide.as_ptr()),
            IMAGE_ICON,
            size,
            size,
            LR_LOADFROMFILE,
        )
    }
    .ok()?;
    let hicon = HICON(handle.0);
    if hicon.is_invalid() {
        None
    } else {
        Some(hicon)
    }
}

/// Launches a file, folder, shortcut, or URL using the Windows shell default verb.
pub fn launch_shortcut(hwnd: HWND, path: &str) {
    let wide_path = to_wide_null(path);
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            w!("open"),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) <= 32 {
        let message = to_wide_null(&format!("Não foi possível abrir:\n{path}"));
        unsafe {
            let _ = MessageBoxW(
                hwnd,
                PCWSTR(message.as_ptr()),
                w!("Bock Bar"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

/// Opens Windows Explorer with the specified shortcut or file selected.
pub fn reveal_shortcut_in_explorer(hwnd: HWND, path: &str) {
    let args = to_wide_null(&format!("/select,\"{path}\""));
    unsafe {
        let _ = ShellExecuteW(
            hwnd,
            w!("open"),
            w!("explorer.exe"),
            PCWSTR(args.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Opens a folder path in Windows Explorer.
pub fn open_directory(hwnd: HWND, dir: &Path) {
    let wide = to_wide_null(&dir.to_string_lossy());
    unsafe {
        let _ = ShellExecuteW(
            hwnd,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Prompts the user to pick an executable, shortcut, or file without dereferencing `.lnk` files.
pub fn pick_shortcut_file(hwnd: HWND) -> Option<String> {
    open_file_dialog(
        hwnd,
        "Atalhos e Programas\0*.lnk;*.exe;*.url;*.bat;*.cmd\0Todos os arquivos\0*.*\0\0",
        "Adicionar atalho ao Bock Bar",
        None,
    )
}

/// Prompts the user to choose a PNG or SVG image for `.ico` conversion.
pub fn pick_image_for_ico(hwnd: HWND) -> Option<String> {
    open_file_dialog(
        hwnd,
        "Imagens PNG ou SVG\0*.png;*.svg\0PNG (*.png)\0*.png\0SVG (*.svg)\0*.svg\0\0",
        "Escolher imagem PNG ou SVG",
        None,
    )
}

/// Prompts the user to choose a PNG, SVG, or ICO file to apply directly to a shortcut.
pub fn pick_icon_or_image(hwnd: HWND) -> Option<String> {
    open_file_dialog(
        hwnd,
        "Ícones e Imagens\0*.png;*.svg;*.ico\0PNG/SVG (*.png;*.svg)\0*.png;*.svg\0Ícone (*.ico)\0*.ico\0\0",
        "Alterar ícone do atalho",
        None,
    )
}

/// Prompts the user for the output `.ico` file path, defaulting to `initial_dir`.
pub fn pick_save_ico_path(hwnd: HWND, initial_dir: &Path, default_name: &str) -> Option<String> {
    let filter: Vec<u16> = "Ícone do Windows (*.ico)\0*.ico\0\0".encode_utf16().collect();
    let title = to_wide_null("Salvar ícone (.ico)");
    let init_dir = to_wide_null(&initial_dir.to_string_lossy());
    let def_ext = to_wide_null("ico");
    let mut file_buf = vec![0u16; 1024];
    for (idx, ch) in default_name.encode_utf16().take(file_buf.len() - 1).enumerate() {
        file_buf[idx] = ch;
    }

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrInitialDir: PCWSTR(init_dir.as_ptr()),
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrDefExt: PCWSTR(def_ext.as_ptr()),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    extract_wide_cstring(&file_buf)
}

fn open_file_dialog(
    hwnd: HWND,
    raw_filter: &str,
    dialog_title: &str,
    initial_dir: Option<&Path>,
) -> Option<String> {
    let filter: Vec<u16> = raw_filter.encode_utf16().collect();
    let title = to_wide_null(dialog_title);
    let init_dir = initial_dir.map(|d| to_wide_null(&d.to_string_lossy()));
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrInitialDir: init_dir
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null()),
        lpstrTitle: PCWSTR(title.as_ptr()),
        // OFN_NODEREFERENCELINKS preserves `.lnk` paths instead of resolving them to targets.
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NODEREFERENCELINKS | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let selected = unsafe { GetOpenFileNameW(&mut ofn) }.as_bool();
    if !selected {
        return None;
    }
    extract_wide_cstring(&file_buf)
}

fn extract_wide_cstring(buf: &[u16]) -> Option<String> {
    let end = buf.iter().position(|&ch| ch == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..end]);
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

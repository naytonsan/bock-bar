use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHGetImageList, ShellExecuteW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    SHGFI_SYSICONINDEX, SHIL_EXTRALARGE, SHIL_LARGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, MessageBoxW, HICON, MB_ICONERROR, MB_OK, SW_SHOWNORMAL,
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
    /// Returns the cached icon for `path`, extracting a clean base icon on first access.
    pub fn get_or_load(&mut self, path: &str) -> Option<HICON> {
        let key = path.to_ascii_lowercase();
        if let Some(owned) = self.entries.get(&key) {
            return Some(owned.0);
        }

        let wide_path = to_wide_null(path);
        let handle = load_clean_shell_icon(&wide_path)?;
        self.entries.insert(key, OwnedIcon(handle));
        Some(handle)
    }

    /// Evicts a single cached icon when its shortcut is removed.
    pub fn remove(&mut self, path: &str) {
        let key = path.to_ascii_lowercase();
        self.entries.remove(&key);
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
    let filter: Vec<u16> =
        "Atalhos e Programas\0*.lnk;*.exe;*.url;*.bat;*.cmd\0Todos os arquivos\0*.*\0\0"
            .encode_utf16()
            .collect();
    let title = to_wide_null("Adicionar atalho ao Bock Bar");
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        // OFN_NODEREFERENCELINKS preserves `.lnk` paths instead of resolving them to targets.
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NODEREFERENCELINKS | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let selected = unsafe { GetOpenFileNameW(&mut ofn) }.as_bool();
    if !selected {
        return None;
    }

    let end = file_buf
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..end]);
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

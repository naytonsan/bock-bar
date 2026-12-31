#![cfg_attr(not(test), windows_subsystem = "windows")]

mod appbar_docking;
mod bar_layout;
mod bar_renderer;
mod bar_window;
mod context_menu;
mod ico_dialog;
mod ico_generator;
mod portable_storage;
mod shell_icons;
mod shortcut_config;
mod windows_autostart;
mod windows_theme;

use crate::bar_window::create_bar_window;
use crate::portable_storage::{
    ensure_storage_folders, import_shortcut_into_store, is_path_inside_dir,
    resolve_portable_base_dir, resolve_stored_path, to_portable_stored_path,
};
use crate::shortcut_config::{load_bar_config, resolve_config_file_path, save_bar_config, BarConfig};
use crate::windows_autostart::set_autostart_enabled;
use std::path::Path;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

/// Migrates existing valid external shortcuts into the portable `Atalhos` folder once on startup.
fn migrate_external_shortcuts(config: &mut BarConfig, base_dir: &Path, shortcuts_dir: &Path) -> bool {
    let mut changed = false;
    for entry in &mut config.shortcuts {
        let resolved = resolve_stored_path(&entry.path, base_dir);
        if !resolved.exists() || is_path_inside_dir(&resolved, shortcuts_dir) {
            continue;
        }
        if let Ok(imported) = import_shortcut_into_store(&resolved, shortcuts_dir) {
            let stored = to_portable_stored_path(&imported, base_dir);
            if stored != entry.path {
                entry.path = stored;
                changed = true;
            }
        }
    }
    changed
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--gen-ico" {
        if ico_generator::generate_ico_from_file(Path::new(&args[2]), Path::new(&args[3]), false).is_err() {
            std::process::exit(1);
        }
        return;
    }

    unsafe {
        // Keep only one instance active so Windows autostart + manual launches never duplicate bars.
        let mutex = CreateMutexW(None, true, w!("Local\\BockBarSingleInstanceMutex"));
        if mutex.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);
    }

    let config_path = resolve_config_file_path();
    let (mut config, existed) = load_bar_config(&config_path);
    let exe_path = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("BockBar.exe"));
    let base_dir = resolve_portable_base_dir(&exe_path);
    let (shortcuts_dir, _) = ensure_storage_folders(&base_dir);

    let migrated = migrate_external_shortcuts(&mut config, &base_dir, &shortcuts_dir);
    if !existed || migrated {
        let _ = save_bar_config(&config_path, &config);
    }
    if config.start_with_windows {
        let _ = set_autostart_enabled(true, &exe_path);
    }

    if create_bar_window(config, config_path, base_dir, exe_path).is_err() {
        unsafe {
            CoUninitialize();
        }
        return;
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CoUninitialize();
    }
}

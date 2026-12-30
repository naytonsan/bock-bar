#![cfg_attr(not(test), windows_subsystem = "windows")]

mod appbar_docking;
mod bar_layout;
mod bar_renderer;
mod bar_window;
mod context_menu;
mod shell_icons;
mod shortcut_config;
mod windows_autostart;
mod windows_theme;

use crate::bar_window::create_bar_window;
use crate::shortcut_config::{load_bar_config, resolve_config_file_path, save_bar_config};
use crate::windows_autostart::set_autostart_enabled;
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

fn main() {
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
    let (config, existed) = load_bar_config(&config_path);
    let exe_path = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("BockBar.exe"));

    if !existed {
        let _ = save_bar_config(&config_path, &config);
    }
    if config.start_with_windows {
        let _ = set_autostart_enabled(true, &exe_path);
    }

    if create_bar_window(config, config_path, exe_path).is_err() {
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

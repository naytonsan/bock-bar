use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, ERROR_SUCCESS};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

const PERSONALIZE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APPS_LIGHT_VALUE: &str = "AppsUseLightTheme";

/// Color palette matching Windows 11 light or dark taskbar surfaces.
#[derive(Debug, Clone, Copy)]
pub struct BarColorPalette {
    pub background: COLORREF,
    pub bottom_border: COLORREF,
    pub hover_fill: COLORREF,
    pub pressed_fill: COLORREF,
    pub drop_indicator: COLORREF,
    pub hint_text: COLORREF,
    pub window_alpha: u8,
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

/// Reads Windows' `AppsUseLightTheme` preference; defaults to dark theme if unavailable.
pub fn is_windows_light_theme() -> bool {
    let subkey = to_wide_null(PERSONALIZE_SUBKEY);
    let value_name = to_wide_null(APPS_LIGHT_VALUE);
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;

    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value_name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    status == ERROR_SUCCESS && data != 0
}

/// Builds the active `BarColorPalette` following the current Windows theme.
pub fn load_active_palette() -> BarColorPalette {
    if is_windows_light_theme() {
        BarColorPalette {
            background: rgb(243, 243, 243),
            bottom_border: rgb(214, 214, 214),
            hover_fill: rgb(225, 225, 225),
            pressed_fill: rgb(206, 206, 206),
            drop_indicator: rgb(0, 103, 192),
            hint_text: rgb(92, 92, 92),
            window_alpha: 240,
        }
    } else {
        BarColorPalette {
            background: rgb(32, 32, 32),
            bottom_border: rgb(56, 56, 56),
            hover_fill: rgb(54, 54, 54),
            pressed_fill: rgb(72, 72, 72),
            drop_indicator: rgb(96, 205, 255),
            hint_text: rgb(176, 176, 176),
            window_alpha: 238,
        }
    }
}

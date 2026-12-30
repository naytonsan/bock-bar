use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_VALUE_NAME: &str = "BockBar";

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

/// Formats an executable path as a quoted command string safe for paths containing spaces.
pub fn format_autostart_command(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    format!("\"{}\"", strip_wrapping_quotes(&raw))
}

/// Removes a matching pair of outer double quotes from a registry command string.
pub fn strip_wrapping_quotes(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    }
}

/// Checks whether the `HKCU\...\Run\BockBar` entry currently exists.
pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(AUTOSTART_VALUE_NAME);
    let mut size_bytes: u32 = 0;

    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value_name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size_bytes),
        )
    };
    status == ERROR_SUCCESS && size_bytes > 0
}

/// Creates or removes the per-user Windows autostart entry under `HKCU\...\Run`.
pub fn set_autostart_enabled(enabled: bool, exe_path: &Path) -> Result<(), String> {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(AUTOSTART_VALUE_NAME);
    let mut hkey = HKEY::default();

    let open_status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
    };
    if open_status != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW failed with {open_status:?}"));
    }

    let result = if enabled {
        let command = format_autostart_command(exe_path);
        let wide_cmd = to_wide_null(&command);
        let bytes = unsafe {
            std::slice::from_raw_parts(wide_cmd.as_ptr() as *const u8, wide_cmd.len() * 2)
        };
        let status = unsafe {
            RegSetValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                0,
                REG_SZ,
                Some(bytes),
            )
        };
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("RegSetValueExW failed with {status:?}"))
        }
    } else {
        let status = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed with {status:?}"))
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_autostart_command_quotes_paths_with_spaces() {
        let path = Path::new(r"C:\Users\Nayton\Downloads\bock Bar\BockBar.exe");
        assert_eq!(
            format_autostart_command(path),
            r#""C:\Users\Nayton\Downloads\bock Bar\BockBar.exe""#
        );
    }

    #[test]
    fn strip_wrapping_quotes_handles_quoted_and_plain_strings() {
        assert_eq!(strip_wrapping_quotes(r#""C:\App\bar.exe""#), r"C:\App\bar.exe");
        assert_eq!(strip_wrapping_quotes(r"C:\App\bar.exe"), r"C:\App\bar.exe");
        assert_eq!(strip_wrapping_quotes(r#"""#), r#"""#);
    }
}

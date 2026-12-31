use crate::shortcut_config::BarMode;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, PostMessageW, SetForegroundWindow, TrackPopupMenu,
    HMENU, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_LEFTALIGN,
    TPM_RETURNCMD, TPM_TOPALIGN, WM_NULL,
};

const CMD_OPEN: usize = 1001;
const CMD_CHANGE_ICON: usize = 1006;
const CMD_REVEAL: usize = 1002;
const CMD_MOVE_LEFT: usize = 1003;
const CMD_MOVE_RIGHT: usize = 1004;
const CMD_REMOVE: usize = 1005;
const CMD_ADD: usize = 1010;
const CMD_ICO_GENERATOR: usize = 1011;
const CMD_CLEAN_BROKEN: usize = 1012;
const CMD_MODE_DOCKED: usize = 1020;
const CMD_MODE_AUTOHIDE: usize = 1021;
const CMD_TOGGLE_AUTOSTART: usize = 1030;
const CMD_OPEN_SHORTCUTS_DIR: usize = 1038;
const CMD_OPEN_ICONS_DIR: usize = 1039;
const CMD_OPEN_CONFIG_DIR: usize = 1040;
const CMD_EXIT: usize = 1099;

/// Action selected by the user from the native right-click popup menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    OpenShortcut(usize),
    ChangeShortcutIcon(usize),
    RevealShortcut(usize),
    MoveShortcutLeft(usize),
    MoveShortcutRight(usize),
    RemoveShortcut(usize),
    AddShortcut,
    OpenIcoGenerator,
    CleanBrokenShortcuts,
    SetMode(BarMode),
    ToggleAutostart,
    OpenShortcutsFolder,
    OpenIconsFolder,
    OpenConfigFolder,
    Exit,
}

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

unsafe fn append_item(menu: HMENU, id: usize, label: &str, checked: Option<bool>, enabled: bool) {
    let wide = to_wide_null(label);
    let mut flags = MF_STRING;
    if let Some(is_checked) = checked {
        flags |= if is_checked { MF_CHECKED } else { MF_UNCHECKED };
    }
    if !enabled {
        flags |= MF_GRAYED;
    }
    let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
}

/// Displays the native Win32 context menu at screen coordinates `(screen_x, screen_y)`.
#[allow(clippy::too_many_arguments)]
pub fn show_bar_context_menu(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    shortcut_index: Option<usize>,
    shortcut_count: usize,
    broken_count: usize,
    mode: BarMode,
    autostart_enabled: bool,
) -> Option<MenuAction> {
    let menu = unsafe { CreatePopupMenu() }.ok()?;

    unsafe {
        if let Some(idx) = shortcut_index {
            append_item(menu, CMD_OPEN, "Abrir", None, true);
            append_item(
                menu,
                CMD_CHANGE_ICON,
                "Alterar ícone (PNG/SVG/ICO)...",
                None,
                true,
            );
            append_item(menu, CMD_REVEAL, "Abrir local do arquivo", None, true);
            append_item(menu, CMD_MOVE_LEFT, "Mover para a esquerda", None, idx > 0);
            append_item(
                menu,
                CMD_MOVE_RIGHT,
                "Mover para a direita",
                None,
                idx + 1 < shortcut_count,
            );
            append_item(menu, CMD_REMOVE, "Remover atalho", None, true);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }

        append_item(menu, CMD_ADD, "Adicionar atalho...", None, true);
        append_item(menu, CMD_ICO_GENERATOR, "Gerar ícone (.ico)...", None, true);
        if broken_count > 0 {
            let label = format!("Limpar atalhos quebrados ({broken_count})");
            append_item(menu, CMD_CLEAN_BROKEN, &label, None, true);
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        append_item(
            menu,
            CMD_MODE_DOCKED,
            "Fixa no topo (reservar espaço)",
            Some(mode == BarMode::Docked),
            true,
        );
        append_item(
            menu,
            CMD_MODE_AUTOHIDE,
            "Auto-ocultar",
            Some(mode == BarMode::AutoHide),
            true,
        );
        append_item(
            menu,
            CMD_TOGGLE_AUTOSTART,
            "Iniciar com o Windows",
            Some(autostart_enabled),
            true,
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        append_item(menu, CMD_OPEN_SHORTCUTS_DIR, "Abrir pasta de atalhos", None, true);
        append_item(menu, CMD_OPEN_ICONS_DIR, "Abrir pasta de ícones (ico)", None, true);
        append_item(menu, CMD_OPEN_CONFIG_DIR, "Abrir pasta de configuração", None, true);
        append_item(menu, CMD_EXIT, "Sair do Bock Bar", None, true);

        // Required by Win32 so clicking outside reliably dismisses the popup menu.
        let _ = SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            screen_x,
            screen_y,
            0,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        map_command_id(selected, shortcut_index)
    }
}

fn map_command_id(cmd_id: usize, shortcut_index: Option<usize>) -> Option<MenuAction> {
    match cmd_id {
        CMD_OPEN => shortcut_index.map(MenuAction::OpenShortcut),
        CMD_CHANGE_ICON => shortcut_index.map(MenuAction::ChangeShortcutIcon),
        CMD_REVEAL => shortcut_index.map(MenuAction::RevealShortcut),
        CMD_MOVE_LEFT => shortcut_index.map(MenuAction::MoveShortcutLeft),
        CMD_MOVE_RIGHT => shortcut_index.map(MenuAction::MoveShortcutRight),
        CMD_REMOVE => shortcut_index.map(MenuAction::RemoveShortcut),
        CMD_ADD => Some(MenuAction::AddShortcut),
        CMD_ICO_GENERATOR => Some(MenuAction::OpenIcoGenerator),
        CMD_CLEAN_BROKEN => Some(MenuAction::CleanBrokenShortcuts),
        CMD_MODE_DOCKED => Some(MenuAction::SetMode(BarMode::Docked)),
        CMD_MODE_AUTOHIDE => Some(MenuAction::SetMode(BarMode::AutoHide)),
        CMD_TOGGLE_AUTOSTART => Some(MenuAction::ToggleAutostart),
        CMD_OPEN_SHORTCUTS_DIR => Some(MenuAction::OpenShortcutsFolder),
        CMD_OPEN_ICONS_DIR => Some(MenuAction::OpenIconsFolder),
        CMD_OPEN_CONFIG_DIR => Some(MenuAction::OpenConfigFolder),
        CMD_EXIT => Some(MenuAction::Exit),
        _ => None,
    }
}

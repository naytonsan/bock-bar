use crate::appbar_docking::{AppBarDockController, APPBAR_CALLBACK_MSG, AUTOHIDE_TRIGGER_PX};
use crate::bar_layout::{
    compute_bar_layout, compute_drop_slot_index, hit_test_bar, reorder_shortcut_slice,
    scale_for_dpi, BarHitTarget, BarLayoutMetrics,
};
use crate::bar_renderer::{paint_bar_double_buffered, BarRenderParams};
use crate::context_menu::{show_bar_context_menu, MenuAction};
use crate::ico_dialog::open_ico_generator_dialog;
use crate::ico_generator::{detect_source_kind, generate_ico_from_file};
use crate::portable_storage::{
    delete_managed_shortcut_file, ensure_storage_folders, icons_folder, import_shortcut_into_store,
    resolve_stored_path, sanitize_filename, shortcuts_folder, to_portable_stored_path,
    update_lnk_icon,
};
use crate::shell_icons::{
    launch_shortcut, open_directory, pick_icon_or_image, pick_shortcut_file,
    reveal_shortcut_in_explorer, ShortcutIconCache,
};
use crate::shortcut_config::{
    add_shortcut_at, count_broken_shortcuts, remove_broken_shortcuts, resolve_config_dir,
    save_bar_config, BarConfig, BarMode,
};
use crate::windows_autostart::{is_autostart_enabled, set_autostart_enabled};
use crate::windows_theme::{load_active_palette, BarColorPalette};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::rc::Rc;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, InvalidateRect, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP,
    TTS_NOPREFIX, TTTOOLINFOW, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetCursorPos,
    GetWindowLongPtrW, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SendMessageW, SetTimer, SetWindowLongPtrW, GWLP_USERDATA,
    IDC_ARROW, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT,
    WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_EX_ACCEPTFILES, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

const WINDOW_CLASS_NAME: PCWSTR = w!("BockBarTopToolbarClass");
const AUTOHIDE_COLLAPSE_TIMER_ID: usize = 1;
const AUTOHIDE_REVEAL_TIMER_ID: usize = 2;
const AUTOHIDE_COLLAPSE_MS: u32 = 350;
const DRAG_THRESHOLD_PX: i32 = 6;
const ABN_POSCHANGED: usize = 1;

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

fn loword_i32(value: usize) -> i32 {
    (value & 0xFFFF) as i16 as i32
}

fn hiword_i32(value: usize) -> i32 {
    ((value >> 16) & 0xFFFF) as i16 as i32
}

struct BarWindowState {
    config: BarConfig,
    config_path: PathBuf,
    base_dir: PathBuf,
    exe_path: PathBuf,
    dock: AppBarDockController,
    icons: ShortcutIconCache,
    palette: BarColorPalette,
    tooltip_hwnd: HWND,
    taskbar_created_msg: u32,
    dpi: u32,
    hovered: BarHitTarget,
    pressed: BarHitTarget,
    drag_source: Option<usize>,
    drag_start_x: i32,
    is_dragging: bool,
    drop_indicator_index: Option<usize>,
    tracking_mouse_leave: bool,
    autohide_expanded: bool,
    autohide_reveal_pending: bool,
}

impl BarWindowState {
    fn scaled_bar_height(&self) -> i32 {
        scale_for_dpi(self.config.bar_height, self.dpi)
    }

    fn current_layout(&self, hwnd: HWND) -> BarLayoutMetrics {
        let mut client = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut client);
        }
        compute_bar_layout(
            client.right - client.left,
            client.bottom - client.top,
            self.config.icon_size,
            self.config.shortcuts.len(),
            self.dpi,
        )
    }

    fn persist_config(&self) {
        let _ = save_bar_config(&self.config_path, &self.config);
    }

    fn apply_window_position(&mut self, hwnd: HWND) {
        let height = self.scaled_bar_height();
        let alpha = self.palette.window_alpha;
        match self.config.mode {
            BarMode::Docked => {
                self.autohide_expanded = true;
                self.autohide_reveal_pending = false;
                let _ = unsafe { KillTimer(hwnd, AUTOHIDE_COLLAPSE_TIMER_ID) };
                let _ = unsafe { KillTimer(hwnd, AUTOHIDE_REVEAL_TIMER_ID) };
                self.dock.dock_top(hwnd, height, alpha);
            }
            BarMode::AutoHide => {
                self.dock
                    .position_autohide_strip(hwnd, self.autohide_expanded, height, alpha);
            }
        }
    }

    fn update_tooltip_for_target(&self, hwnd: HWND, target: BarHitTarget) {
        if self.tooltip_hwnd.is_invalid() {
            return;
        }
        let text = match target {
            BarHitTarget::Shortcut(idx) => self
                .config
                .shortcuts
                .get(idx)
                .map(|entry| entry.label.as_str())
                .unwrap_or(""),
            BarHitTarget::EmptyArea => "",
        };
        let mut wide = to_wide_null(text);
        let tool = TTTOOLINFOW {
            cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            hwnd,
            uId: hwnd.0 as usize,
            lpszText: PWSTR(wide.as_mut_ptr()),
            ..Default::default()
        };
        unsafe {
            let _ = SendMessageW(
                self.tooltip_hwnd,
                TTM_UPDATETIPTEXTW,
                WPARAM(0),
                LPARAM(&tool as *const TTTOOLINFOW as isize),
            );
        }
    }
}

type SharedBarState = Rc<RefCell<BarWindowState>>;

fn get_shared_state(hwnd: HWND) -> Option<SharedBarState> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<BarWindowState>;
    if ptr.is_null() {
        return None;
    }
    unsafe {
        Rc::increment_strong_count(ptr);
        Some(Rc::from_raw(ptr))
    }
}

unsafe fn create_tooltip_window(owner_hwnd: HWND) -> HWND {
    let hinstance = GetModuleHandleW(None).unwrap_or_default();
    let tip = CreateWindowExW(
        WS_EX_TOPMOST,
        TOOLTIPS_CLASSW,
        PCWSTR::null(),
        WS_POPUP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
        0,
        0,
        0,
        0,
        owner_hwnd,
        None,
        hinstance,
        None,
    )
    .unwrap_or_default();
    if tip.is_invalid() {
        return tip;
    }

    let mut empty = to_wide_null("");
    let tool = TTTOOLINFOW {
        cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_IDISHWND | TTF_SUBCLASS,
        hwnd: owner_hwnd,
        uId: owner_hwnd.0 as usize,
        lpszText: PWSTR(empty.as_mut_ptr()),
        ..Default::default()
    };
    let _ = SendMessageW(
        tip,
        TTM_ADDTOOLW,
        WPARAM(0),
        LPARAM(&tool as *const TTTOOLINFOW as isize),
    );
    tip
}

/// Registers the window class and creates the native top bar window.
pub fn create_bar_window(
    config: BarConfig,
    config_path: PathBuf,
    base_dir: PathBuf,
    exe_path: PathBuf,
) -> Result<HWND, String> {
    let hinstance = unsafe { GetModuleHandleW(None) }.map_err(|err| err.to_string())?;
    let wc = WNDCLASSW {
        lpfnWndProc: Some(bar_wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        lpszClassName: WINDOW_CLASS_NAME,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let autohide_expanded = config.mode == BarMode::Docked;
    let state = Rc::new(RefCell::new(BarWindowState {
        config,
        config_path,
        base_dir,
        exe_path,
        dock: AppBarDockController::default(),
        icons: ShortcutIconCache::default(),
        palette: load_active_palette(),
        tooltip_hwnd: HWND::default(),
        taskbar_created_msg,
        dpi: 96,
        hovered: BarHitTarget::EmptyArea,
        pressed: BarHitTarget::EmptyArea,
        drag_source: None,
        drag_start_x: 0,
        is_dragging: false,
        drop_indicator_index: None,
        tracking_mouse_leave: false,
        autohide_expanded,
        autohide_reveal_pending: false,
    }));

    let raw_state = Rc::into_raw(state);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_ACCEPTFILES | WS_EX_LAYERED,
            WINDOW_CLASS_NAME,
            w!("Bock Bar"),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            800,
            44,
            None,
            None,
            hinstance,
            None,
        )
    }
    .map_err(|err| {
        unsafe {
            let _ = Rc::from_raw(raw_state);
        }
        err.to_string()
    })?;

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_state as isize);
        DragAcceptFiles(hwnd, true);
    }

    let tooltip = unsafe { create_tooltip_window(hwnd) };
    if let Some(shared) = get_shared_state(hwnd) {
        let mut st = shared.borrow_mut();
        st.tooltip_hwnd = tooltip;
        let detected_dpi = unsafe { GetDpiForWindow(hwnd) };
        st.dpi = if detected_dpi > 0 { detected_dpi } else { 96 };
        st.apply_window_position(hwnd);
        unsafe {
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
    Ok(hwnd)
}

unsafe extern "system" fn bar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(shared) = get_shared_state(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    if msg == APPBAR_CALLBACK_MSG {
        if wparam.0 == ABN_POSCHANGED {
            if let Ok(mut st) = shared.try_borrow_mut() {
                if st.config.mode == BarMode::Docked {
                    st.apply_window_position(hwnd);
                }
            }
        }
        return LRESULT(0);
    }

    let taskbar_created = shared.try_borrow().map(|st| st.taskbar_created_msg).unwrap_or(0);
    if taskbar_created != 0 && msg == taskbar_created {
        if let Ok(mut st) = shared.try_borrow_mut() {
            st.apply_window_position(hwnd);
        }
        return LRESULT(0);
    }

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            handle_paint(hwnd, &shared);
            LRESULT(0)
        }
        WM_DROPFILES => {
            handle_drop_files(hwnd, &shared, HDROP(wparam.0 as *mut core::ffi::c_void));
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            handle_mouse_move(hwnd, &shared, loword_i32(lparam.0 as usize), hiword_i32(lparam.0 as usize));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            handle_mouse_leave(hwnd, &shared);
            LRESULT(0)
        }
        WM_TIMER => {
            handle_timer(hwnd, &shared, wparam.0);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            handle_left_down(hwnd, &shared, loword_i32(lparam.0 as usize), hiword_i32(lparam.0 as usize));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            handle_left_up(hwnd, &shared, loword_i32(lparam.0 as usize), hiword_i32(lparam.0 as usize));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            handle_right_up(hwnd, &shared, loword_i32(lparam.0 as usize), hiword_i32(lparam.0 as usize));
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if let Ok(mut st) = shared.try_borrow_mut() {
                st.palette = load_active_palette();
                st.apply_window_position(hwnd);
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            if let Ok(mut st) = shared.try_borrow_mut() {
                let new_dpi = GetDpiForWindow(hwnd);
                if new_dpi > 0 {
                    st.dpi = new_dpi;
                }
                st.apply_window_position(hwnd);
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Ok(mut st) = shared.try_borrow_mut() {
                st.dock.undock(hwnd);
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<BarWindowState>;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !ptr.is_null() {
                let _ = Rc::from_raw(ptr);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_paint(hwnd: HWND, shared: &SharedBarState) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    if let Ok(mut st) = shared.try_borrow_mut() {
        let layout = st.current_layout(hwnd);
        let BarWindowState {
            config,
            base_dir,
            icons,
            palette,
            hovered,
            pressed,
            drop_indicator_index,
            dpi,
            ..
        } = &mut *st;
        let mut params = BarRenderParams {
            layout: &layout,
            shortcuts: &config.shortcuts,
            base_dir,
            icons,
            palette,
            hovered: *hovered,
            pressed: *pressed,
            drop_indicator_index: *drop_indicator_index,
            dpi: *dpi,
        };
        paint_bar_double_buffered(dc, &mut params);
    }
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn handle_drop_files(hwnd: HWND, shared: &SharedBarState, hdrop: HDROP) {
    let mut point = POINT::default();
    let _ = DragQueryPoint(hdrop, &mut point);
    let file_count = DragQueryFileW(hdrop, u32::MAX, None);

    if let Ok(mut st) = shared.try_borrow_mut() {
        let layout = st.current_layout(hwnd);
        let mut insert_at = compute_drop_slot_index(&layout, point.x);
        let (shortcuts_dir, _) = ensure_storage_folders(&st.base_dir);
        let mut changed = false;

        for idx in 0..file_count {
            let len = DragQueryFileW(hdrop, idx, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(hdrop, idx, Some(&mut buf));
            let raw_path = String::from_utf16_lossy(&buf[..len]);
            let stored_path = match import_shortcut_into_store(std::path::Path::new(&raw_path), &shortcuts_dir) {
                Ok(imported) => to_portable_stored_path(&imported, &st.base_dir),
                Err(_) => raw_path,
            };
            if add_shortcut_at(&mut st.config.shortcuts, stored_path, Some(insert_at)) {
                insert_at += 1;
                changed = true;
            }
        }

        if changed {
            st.persist_config();
        }
    }

    DragFinish(hdrop);
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe fn handle_mouse_move(hwnd: HWND, shared: &SharedBarState, x: i32, y: i32) {
    let mut needs_repaint = false;
    if let Ok(mut st) = shared.try_borrow_mut() {
        if !st.tracking_mouse_leave {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
            st.tracking_mouse_leave = true;
        }

        if st.config.mode == BarMode::AutoHide && !st.autohide_expanded {
            if st.config.autohide_show_delay_ms == 0 {
                st.autohide_expanded = true;
                st.autohide_reveal_pending = false;
                let _ = KillTimer(hwnd, AUTOHIDE_COLLAPSE_TIMER_ID);
                let _ = KillTimer(hwnd, AUTOHIDE_REVEAL_TIMER_ID);
                st.apply_window_position(hwnd);
                needs_repaint = true;
            } else if !st.autohide_reveal_pending {
                // Require the cursor to stay on the top strip for the configured delay.
                st.autohide_reveal_pending = true;
                let _ = SetTimer(
                    hwnd,
                    AUTOHIDE_REVEAL_TIMER_ID,
                    st.config.autohide_show_delay_ms,
                    None,
                );
            }
            if needs_repaint {
                let _ = InvalidateRect(hwnd, None, false);
            }
            return;
        }

        let layout = st.current_layout(hwnd);
        if let Some(src) = st.drag_source {
            if !st.is_dragging && (x - st.drag_start_x).abs() >= DRAG_THRESHOLD_PX {
                st.is_dragging = true;
            }
            if st.is_dragging {
                let target_slot = compute_drop_slot_index(&layout, x);
                if st.drop_indicator_index != Some(target_slot) {
                    st.drop_indicator_index = Some(target_slot);
                    needs_repaint = true;
                }
                let _ = src;
            }
        } else {
            let hit = hit_test_bar(&layout, x, y);
            if st.hovered != hit {
                st.hovered = hit;
                st.update_tooltip_for_target(hwnd, hit);
                needs_repaint = true;
            }
        }
    }

    if needs_repaint {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

unsafe fn handle_mouse_leave(hwnd: HWND, shared: &SharedBarState) {
    if let Ok(mut st) = shared.try_borrow_mut() {
        st.tracking_mouse_leave = false;
        st.hovered = BarHitTarget::EmptyArea;
        st.update_tooltip_for_target(hwnd, BarHitTarget::EmptyArea);
        if st.autohide_reveal_pending {
            let _ = KillTimer(hwnd, AUTOHIDE_REVEAL_TIMER_ID);
            st.autohide_reveal_pending = false;
        }
        if st.config.mode == BarMode::AutoHide && st.autohide_expanded && !st.is_dragging {
            let _ = SetTimer(hwnd, AUTOHIDE_COLLAPSE_TIMER_ID, AUTOHIDE_COLLAPSE_MS, None);
        }
    }
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe fn handle_timer(hwnd: HWND, shared: &SharedBarState, timer_id: usize) {
    match timer_id {
        AUTOHIDE_REVEAL_TIMER_ID => {
            let _ = KillTimer(hwnd, AUTOHIDE_REVEAL_TIMER_ID);
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let monitor = AppBarDockController::primary_monitor_rect(hwnd);
            let mut should_repaint = false;

            if let Ok(mut st) = shared.try_borrow_mut() {
                st.autohide_reveal_pending = false;
                if st.config.mode == BarMode::AutoHide
                    && !st.autohide_expanded
                    && cursor.y <= monitor.top + AUTOHIDE_TRIGGER_PX
                {
                    st.autohide_expanded = true;
                    st.apply_window_position(hwnd);
                    should_repaint = true;
                }
            }
            if should_repaint {
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        AUTOHIDE_COLLAPSE_TIMER_ID => {
            let _ = KillTimer(hwnd, AUTOHIDE_COLLAPSE_TIMER_ID);
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let monitor = AppBarDockController::primary_monitor_rect(hwnd);

            if let Ok(mut st) = shared.try_borrow_mut() {
                if st.config.mode == BarMode::AutoHide
                    && cursor.y >= monitor.top + st.scaled_bar_height()
                {
                    st.autohide_expanded = false;
                    st.apply_window_position(hwnd);
                }
            }
        }
        _ => {}
    }
}

unsafe fn handle_left_down(hwnd: HWND, shared: &SharedBarState, x: i32, y: i32) {
    if let Ok(mut st) = shared.try_borrow_mut() {
        let layout = st.current_layout(hwnd);
        let hit = hit_test_bar(&layout, x, y);
        st.pressed = hit;
        if let BarHitTarget::Shortcut(idx) = hit {
            st.drag_source = Some(idx);
            st.drag_start_x = x;
            st.is_dragging = false;
            SetCapture(hwnd);
        }
    }
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe fn handle_left_up(hwnd: HWND, shared: &SharedBarState, x: i32, y: i32) {
    let mut launch_path: Option<String> = None;

    if let Ok(mut st) = shared.try_borrow_mut() {
        let layout = st.current_layout(hwnd);
        let was_dragging = st.is_dragging;
        let drag_src = st.drag_source.take();
        let pressed = st.pressed;
        st.pressed = BarHitTarget::EmptyArea;
        st.is_dragging = false;
        st.drop_indicator_index = None;
        if drag_src.is_some() {
            let _ = ReleaseCapture();
        }

        if was_dragging {
            if let Some(src) = drag_src {
                let target_slot = compute_drop_slot_index(&layout, x);
                if reorder_shortcut_slice(&mut st.config.shortcuts, src, target_slot) {
                    st.persist_config();
                }
            }
        } else {
            let hit = hit_test_bar(&layout, x, y);
            if hit == pressed {
                if let BarHitTarget::Shortcut(idx) = hit {
                    launch_path = st
                        .config
                        .shortcuts
                        .get(idx)
                        .map(|entry| resolve_stored_path(&entry.path, &st.base_dir).to_string_lossy().to_string());
                }
            }
        }
    }

    let _ = InvalidateRect(hwnd, None, false);

    // Invoke shell launches outside the RefCell borrow.
    if let Some(path) = launch_path {
        launch_shortcut(hwnd, &path);
    }
}

unsafe fn handle_right_up(hwnd: HWND, shared: &SharedBarState, x: i32, y: i32) {
    let (shortcut_index, count, broken_count, mode, autostart) = {
        let Ok(st) = shared.try_borrow() else {
            return;
        };
        let layout = st.current_layout(hwnd);
        let idx = match hit_test_bar(&layout, x, y) {
            BarHitTarget::Shortcut(i) => Some(i),
            _ => None,
        };
        (
            idx,
            st.config.shortcuts.len(),
            count_broken_shortcuts(&st.config.shortcuts, &st.base_dir),
            st.config.mode,
            is_autostart_enabled(),
        )
    };

    let mut screen = POINT { x, y };
    let _ = ClientToScreen(hwnd, &mut screen);

    let Some(action) = show_bar_context_menu(
        hwnd,
        screen.x,
        screen.y,
        shortcut_index,
        count,
        broken_count,
        mode,
        autostart,
    ) else {
        return;
    };

    execute_menu_action(hwnd, shared, action);
}

unsafe fn prompt_and_add_shortcut(hwnd: HWND, shared: &SharedBarState) {
    if let Some(raw_path) = pick_shortcut_file(hwnd) {
        if let Ok(mut st) = shared.try_borrow_mut() {
            let (shortcuts_dir, _) = ensure_storage_folders(&st.base_dir);
            let stored_path = match import_shortcut_into_store(std::path::Path::new(&raw_path), &shortcuts_dir) {
                Ok(imported) => to_portable_stored_path(&imported, &st.base_dir),
                Err(_) => raw_path,
            };
            if add_shortcut_at(&mut st.config.shortcuts, stored_path, None) {
                st.persist_config();
            }
        }
        let _ = InvalidateRect(hwnd, None, false);
    }
}

unsafe fn prompt_and_change_icon(hwnd: HWND, shared: &SharedBarState, idx: usize) {
    let Some(selected) = pick_icon_or_image(hwnd) else {
        return;
    };
    let src_path = std::path::PathBuf::from(&selected);

    let (base_dir, resolved_shortcut, label) = {
        let Ok(st) = shared.try_borrow() else { return };
        let Some(entry) = st.config.shortcuts.get(idx) else {
            return;
        };
        (
            st.base_dir.clone(),
            resolve_stored_path(&entry.path, &st.base_dir),
            entry.label.clone(),
        )
    };

    let (_, icons_dir) = ensure_storage_folders(&base_dir);
    let target_ico = icons_dir.join(format!("{}.ico", sanitize_filename(&label)));

    let save_ok = if detect_source_kind(&src_path).is_some() {
        generate_ico_from_file(&src_path, &target_ico, false).is_ok()
    } else if src_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
    {
        if src_path == target_ico {
            true
        } else {
            std::fs::copy(&src_path, &target_ico).is_ok()
        }
    } else {
        false
    };

    if !save_ok {
        return;
    }

    if resolved_shortcut
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
    {
        let _ = update_lnk_icon(&resolved_shortcut, &target_ico);
    }

    if let Ok(mut st) = shared.try_borrow_mut() {
        if let Some(entry) = st.config.shortcuts.get_mut(idx) {
            entry.custom_icon = Some(to_portable_stored_path(&target_ico, &base_dir));
        }
        st.icons.clear_all();
        st.persist_config();
    }
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe fn execute_menu_action(hwnd: HWND, shared: &SharedBarState, action: MenuAction) {
    match action {
        MenuAction::OpenShortcut(idx) => {
            let path = {
                let st = shared.borrow();
                st.config
                    .shortcuts
                    .get(idx)
                    .map(|s| resolve_stored_path(&s.path, &st.base_dir).to_string_lossy().to_string())
            };
            if let Some(p) = path {
                launch_shortcut(hwnd, &p);
            }
        }
        MenuAction::ChangeShortcutIcon(idx) => prompt_and_change_icon(hwnd, shared, idx),
        MenuAction::RevealShortcut(idx) => {
            let path = {
                let st = shared.borrow();
                st.config
                    .shortcuts
                    .get(idx)
                    .map(|s| resolve_stored_path(&s.path, &st.base_dir).to_string_lossy().to_string())
            };
            if let Some(p) = path {
                reveal_shortcut_in_explorer(hwnd, &p);
            }
        }
        MenuAction::MoveShortcutLeft(idx) => {
            if idx > 0 {
                let mut st = shared.borrow_mut();
                st.config.shortcuts.swap(idx, idx - 1);
                st.persist_config();
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
        MenuAction::MoveShortcutRight(idx) => {
            {
                let mut st = shared.borrow_mut();
                if idx + 1 < st.config.shortcuts.len() {
                    st.config.shortcuts.swap(idx, idx + 1);
                    st.persist_config();
                }
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
        MenuAction::RemoveShortcut(idx) => {
            {
                let mut st = shared.borrow_mut();
                if idx < st.config.shortcuts.len() {
                    let removed = st.config.shortcuts.remove(idx);
                    let resolved = resolve_stored_path(&removed.path, &st.base_dir);
                    let shortcuts_dir = shortcuts_folder(&st.base_dir);
                    let _ = delete_managed_shortcut_file(&resolved, &shortcuts_dir);
                    st.icons.remove(&resolved.to_string_lossy());
                    st.persist_config();
                }
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
        MenuAction::AddShortcut => prompt_and_add_shortcut(hwnd, shared),
        MenuAction::OpenIcoGenerator => {
            let dir = icons_folder(&shared.borrow().base_dir);
            let _ = std::fs::create_dir_all(&dir);
            open_ico_generator_dialog(hwnd, dir);
        }
        MenuAction::CleanBrokenShortcuts => {
            {
                let mut st = shared.borrow_mut();
                let base_dir = st.base_dir.clone();
                if remove_broken_shortcuts(&mut st.config.shortcuts, &base_dir) > 0 {
                    st.icons.clear_all();
                    st.persist_config();
                }
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
        MenuAction::SetMode(new_mode) => {
            {
                let mut st = shared.borrow_mut();
                st.config.mode = new_mode;
                st.autohide_expanded = true;
                st.apply_window_position(hwnd);
                st.persist_config();
            }
            let _ = InvalidateRect(hwnd, None, false);
        }
        MenuAction::ToggleAutostart => {
            let mut st = shared.borrow_mut();
            let next = !st.config.start_with_windows;
            if set_autostart_enabled(next, &st.exe_path).is_ok() {
                st.config.start_with_windows = next;
                st.persist_config();
            }
        }
        MenuAction::OpenShortcutsFolder => {
            let (dir, _) = ensure_storage_folders(&shared.borrow().base_dir);
            open_directory(hwnd, &dir);
        }
        MenuAction::OpenIconsFolder => {
            let (_, dir) = ensure_storage_folders(&shared.borrow().base_dir);
            open_directory(hwnd, &dir);
        }
        MenuAction::OpenConfigFolder => open_directory(hwnd, &resolve_config_dir()),
        MenuAction::Exit => {
            let _ = DestroyWindow(hwnd);
        }
    }
}

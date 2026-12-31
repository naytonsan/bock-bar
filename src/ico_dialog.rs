use crate::bar_layout::scale_for_dpi;
use crate::ico_generator::{
    default_ico_output_path, detect_source_kind, generate_ico_from_file, render_preview_bgra,
};
use crate::shell_icons::{open_directory, pick_image_for_ico, pick_save_ico_path};
use crate::windows_theme::is_windows_light_theme;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, StretchDIBits,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_VCENTER,
    FF_DONTCARE, FW_NORMAL, HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, LoadCursorW, RegisterClassW,
    SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, BM_GETCHECK,
    BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, GWLP_USERDATA, HMENU, IDC_ARROW, WM_COMMAND,
    WM_DROPFILES, WM_ERASEBKGND, WM_NCDESTROY, WM_PAINT, WM_SETFONT, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_EX_ACCEPTFILES, WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
};

const DIALOG_CLASS: PCWSTR = w!("BockBarIcoGeneratorClass");
const ID_BTN_PICK: usize = 2001;
const ID_CHK_PADDING: usize = 2002;
const ID_BTN_SAVE: usize = 2003;
const ID_BTN_OPEN_FOLDER: usize = 2004;
const BST_CHECKED_VALUE: usize = 1;

static ACTIVE_DIALOG_HWND: AtomicIsize = AtomicIsize::new(0);

fn to_wide_null(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

fn to_wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().collect()
}

struct IcoDialogState {
    icons_dir: PathBuf,
    source_path: Option<PathBuf>,
    apply_padding: bool,
    preview_bgra: Option<Vec<u8>>,
    preview_size: u32,
    status_text: String,
    status_label_hwnd: HWND,
    chk_padding_hwnd: HWND,
    dpi: u32,
    dark_mode: bool,
}

impl IcoDialogState {
    fn preview_rect(&self) -> RECT {
        let pad = scale_for_dpi(18, self.dpi);
        let box_sz = scale_for_dpi(156, self.dpi);
        RECT {
            left: pad,
            top: pad,
            right: pad + box_sz,
            bottom: pad + box_sz,
        }
    }

    fn refresh_preview(&mut self) {
        let Some(ref path) = self.source_path else {
            self.preview_bgra = None;
            return;
        };
        let sz = scale_for_dpi(148, self.dpi).max(64) as u32;
        match render_preview_bgra(path, sz, self.apply_padding, !self.dark_mode) {
            Ok(buf) => {
                self.preview_bgra = Some(buf);
                self.preview_size = sz;
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("imagem");
                self.status_text = format!("Pronto: {name} → 256, 64, 48, 32, 24, 16 px");
            }
            Err(err) => {
                self.preview_bgra = None;
                self.status_text = err;
            }
        }
        self.push_status_label();
    }

    fn push_status_label(&self) {
        if self.status_label_hwnd.is_invalid() {
            return;
        }
        let wide = to_wide_null(&self.status_text);
        unsafe {
            let _ = SetWindowTextW(self.status_label_hwnd, PCWSTR(wide.as_ptr()));
        }
    }
}

type SharedDialogState = Rc<RefCell<IcoDialogState>>;

fn get_dialog_state(hwnd: HWND) -> Option<SharedDialogState> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<IcoDialogState>;
    if ptr.is_null() {
        return None;
    }
    unsafe {
        Rc::increment_strong_count(ptr);
        Some(Rc::from_raw(ptr))
    }
}

/// Opens the PNG/SVG → `.ico` generator window, or focuses it if already open.
pub fn open_ico_generator_dialog(owner_hwnd: HWND, icons_dir: PathBuf) {
    let existing = ACTIVE_DIALOG_HWND.load(Ordering::Acquire);
    if existing != 0 {
        let hwnd = HWND(existing as *mut core::ffi::c_void);
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }

    let hinstance = match unsafe { GetModuleHandleW(None) } {
        Ok(h) => h,
        Err(_) => return,
    };

    let wc = WNDCLASSW {
        lpfnWndProc: Some(ico_dialog_wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        lpszClassName: DIALOG_CLASS,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let dpi = {
        let d = unsafe { GetDpiForWindow(owner_hwnd) };
        if d > 0 { d } else { 96 }
    };
    let dark_mode = !is_windows_light_theme();
    let win_w = scale_for_dpi(460, dpi);
    let win_h = scale_for_dpi(262, dpi);

    let state = Rc::new(RefCell::new(IcoDialogState {
        icons_dir,
        source_path: None,
        apply_padding: true,
        preview_bgra: None,
        preview_size: 0,
        status_text: "6 tamanhos: 256, 64, 48, 32, 24, 16 px (32-bit RGBA)".to_string(),
        status_label_hwnd: HWND::default(),
        chk_padding_hwnd: HWND::default(),
        dpi,
        dark_mode,
    }));
    let raw_state = Rc::into_raw(state);

    let hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_ACCEPTFILES,
            DIALOG_CLASS,
            w!("Bock Bar — Gerador de ícone (.ico)"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            240,
            180,
            win_w,
            win_h,
            None,
            None,
            hinstance,
            None,
        )
    } {
        Ok(h) => h,
        Err(_) => {
            unsafe {
                let _ = Rc::from_raw(raw_state);
            }
            return;
        }
    };

    ACTIVE_DIALOG_HWND.store(hwnd.0 as isize, Ordering::Release);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_state as isize);
        DragAcceptFiles(hwnd, true);
        populate_dialog_controls(hwnd, hinstance.into(), dpi);
        let _ = SetForegroundWindow(hwnd);
        let _ = InvalidateRect(hwnd, None, true);
    }
}

unsafe fn populate_dialog_controls(
    hwnd: HWND,
    hinst: windows::Win32::Foundation::HINSTANCE,
    dpi: u32,
) {
    let font_face = to_wide_null("Segoe UI");
    let font = CreateFontW(
        -scale_for_dpi(13, dpi),
        0,
        0,
        0,
        FW_NORMAL.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
        PCWSTR(font_face.as_ptr()),
    );

    let col_x = scale_for_dpi(192, dpi);
    let btn_w = scale_for_dpi(236, dpi);
    let btn_h = scale_for_dpi(30, dpi);
    let gap = scale_for_dpi(10, dpi);
    let mut y = scale_for_dpi(18, dpi);

    let btn_pick = create_ctrl(hwnd, hinst, w!("BUTTON"), "Escolher PNG ou SVG...", BS_PUSHBUTTON, col_x, y, btn_w, btn_h, ID_BTN_PICK, font);
    let _ = btn_pick;
    y += btn_h + gap;

    let chk_pad = create_ctrl(hwnd, hinst, w!("BUTTON"), "Margem de respiro 10% (Win 11)", BS_AUTOCHECKBOX, col_x, y, btn_w, scale_for_dpi(24, dpi), ID_CHK_PADDING, font);
    let _ = SendMessageW(chk_pad, BM_SETCHECK, WPARAM(BST_CHECKED_VALUE), LPARAM(0));
    y += scale_for_dpi(24, dpi) + gap;

    let _btn_save = create_ctrl(hwnd, hinst, w!("BUTTON"), "Gerar e salvar .ico...", BS_PUSHBUTTON, col_x, y, btn_w, btn_h, ID_BTN_SAVE, font);
    y += btn_h + gap;

    let _btn_open = create_ctrl(hwnd, hinst, w!("BUTTON"), "Abrir pasta ico", BS_PUSHBUTTON, col_x, y, btn_w, btn_h, ID_BTN_OPEN_FOLDER, font);

    let status_lbl = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        w!("6 tamanhos: 256, 64, 48, 32, 24, 16 px (32-bit RGBA)"),
        WS_CHILD | WS_VISIBLE,
        scale_for_dpi(18, dpi),
        scale_for_dpi(188, dpi),
        scale_for_dpi(412, dpi),
        scale_for_dpi(26, dpi),
        hwnd,
        None,
        hinst,
        None,
    )
    .unwrap_or_default();
    let _ = SendMessageW(status_lbl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));

    if let Some(shared) = get_dialog_state(hwnd) {
        let mut st = shared.borrow_mut();
        st.status_label_hwnd = status_lbl;
        st.chk_padding_hwnd = chk_pad;
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn create_ctrl(
    parent: HWND,
    hinst: windows::Win32::Foundation::HINSTANCE,
    class: PCWSTR,
    label: &str,
    style_flag: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: windows::Win32::Graphics::Gdi::HFONT,
) -> HWND {
    let text = to_wide_null(label);
    let ctrl = CreateWindowExW(
        Default::default(),
        class,
        PCWSTR(text.as_ptr()),
        WS_CHILD | WS_VISIBLE | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(style_flag as u32),
        x,
        y,
        w,
        h,
        parent,
        HMENU(id as *mut core::ffi::c_void),
        hinst,
        None,
    )
    .unwrap_or_default();
    let _ = SendMessageW(ctrl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    ctrl
}

unsafe extern "system" fn ico_dialog_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(shared) = get_dialog_state(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_ERASEBKGND => LRESULT(0),
        WM_PAINT => {
            paint_dialog_preview(hwnd, &shared);
            LRESULT(0)
        }
        WM_DROPFILES => {
            handle_dialog_drop(hwnd, &shared, HDROP(wparam.0 as *mut core::ffi::c_void));
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd_id = wparam.0 & 0xFFFF;
            handle_dialog_command(hwnd, &shared, cmd_id);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            ACTIVE_DIALOG_HWND.store(0, Ordering::Release);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<IcoDialogState>;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !ptr.is_null() {
                let _ = Rc::from_raw(ptr);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_dialog_preview(hwnd: HWND, shared: &SharedDialogState) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    if let Ok(st) = shared.try_borrow() {
        let mut client = RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
        let bg = CreateSolidBrush(COLORREF(0x00FFFFFF));
        FillRect(dc, &client, bg);
        let _ = DeleteObject(bg);

        let mut rect = st.preview_rect();
        let border_col = COLORREF(0x00888888);
        let fill_col = COLORREF(0x00F4F4F4);
        let brush = CreateSolidBrush(fill_col);
        let pen = CreatePen(PS_SOLID, 1, border_col);
        let old_b = SelectObject(dc, brush);
        let old_p = SelectObject(dc, pen);
        let radius = scale_for_dpi(8, st.dpi);
        let _ = RoundRect(dc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);
        SelectObject(dc, old_b);
        SelectObject(dc, old_p);
        let _ = DeleteObject(brush);
        let _ = DeleteObject(pen);

        if let Some(ref bgra) = st.preview_bgra {
            blit_preview_bgra(dc, &rect, bgra, st.preview_size);
        } else {
            let hint = "Arraste um PNG\nou SVG aqui";
            let mut wide = to_wide(hint);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00666666));
            let _ = DrawTextW(dc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_NOPREFIX);
        }
    }
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn blit_preview_bgra(dc: HDC, box_rect: &RECT, bgra: &[u8], size: u32) {
    let pad = 4;
    let dst_x = box_rect.left + pad;
    let dst_y = box_rect.top + pad;
    let dst_w = (box_rect.right - box_rect.left - pad * 2).max(1);
    let dst_h = (box_rect.bottom - box_rect.top - pad * 2).max(1);

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let _ = StretchDIBits(
        dc,
        dst_x,
        dst_y,
        dst_w,
        dst_h,
        0,
        0,
        size as i32,
        size as i32,
        Some(bgra.as_ptr() as *const core::ffi::c_void),
        &bmi,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
}

unsafe fn handle_dialog_drop(hwnd: HWND, shared: &SharedDialogState, hdrop: HDROP) {
    let count = DragQueryFileW(hdrop, u32::MAX, None);
    let mut dropped_path: Option<PathBuf> = None;
    if count > 0 {
        let len = DragQueryFileW(hdrop, 0, None) as usize;
        let mut buf = vec![0u16; len + 1];
        DragQueryFileW(hdrop, 0, Some(&mut buf));
        dropped_path = Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
    }
    DragFinish(hdrop);

    if let Some(path) = dropped_path {
        if let Ok(mut st) = shared.try_borrow_mut() {
            if detect_source_kind(&path).is_some() {
                st.source_path = Some(path);
                st.refresh_preview();
            } else {
                st.status_text = "Selecione um arquivo .png ou .svg.".to_string();
                st.push_status_label();
            }
        }
        let _ = InvalidateRect(hwnd, None, true);
    }
}

unsafe fn handle_dialog_command(hwnd: HWND, shared: &SharedDialogState, cmd_id: usize) {
    match cmd_id {
        ID_BTN_PICK => {
            if let Some(selected) = pick_image_for_ico(hwnd) {
                if let Ok(mut st) = shared.try_borrow_mut() {
                    st.source_path = Some(PathBuf::from(selected));
                    st.refresh_preview();
                }
                let _ = InvalidateRect(hwnd, None, true);
            }
        }
        ID_CHK_PADDING => {
            if let Ok(mut st) = shared.try_borrow_mut() {
                let checked = SendMessageW(st.chk_padding_hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize;
                st.apply_padding = checked == BST_CHECKED_VALUE;
                st.refresh_preview();
            }
            let _ = InvalidateRect(hwnd, None, true);
        }
        ID_BTN_SAVE => {
            let (source, icons_dir, apply_padding) = {
                let Ok(st) = shared.try_borrow() else { return };
                (st.source_path.clone(), st.icons_dir.clone(), st.apply_padding)
            };
            let Some(src) = source else {
                if let Ok(mut st) = shared.try_borrow_mut() {
                    st.status_text = "Escolha ou arraste um PNG/SVG primeiro.".to_string();
                    st.push_status_label();
                }
                return;
            };
            let default_path = default_ico_output_path(&src, &icons_dir);
            let default_name = default_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("icone.ico");
            if let Some(save_str) = pick_save_ico_path(hwnd, &icons_dir, default_name) {
                let save_path = PathBuf::from(&save_str);
                let result = generate_ico_from_file(&src, &save_path, apply_padding);
                if let Ok(mut st) = shared.try_borrow_mut() {
                    st.status_text = match result {
                        Ok(layers) => format!(
                            "Salvo ({layers} camadas): {}",
                            save_path.file_name().and_then(|n| n.to_str()).unwrap_or("icone.ico")
                        ),
                        Err(err) => err,
                    };
                    st.push_status_label();
                }
            }
        }
        ID_BTN_OPEN_FOLDER => {
            let dir = shared.borrow().icons_dir.clone();
            let _ = std::fs::create_dir_all(&dir);
            open_directory(hwnd, &dir);
        }
        _ => {}
    }
}

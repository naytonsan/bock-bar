use crate::bar_layout::{scale_for_dpi, BarHitTarget, BarLayoutMetrics, PixelRect};
use crate::portable_storage::resolve_stored_path;
use crate::shell_icons::ShortcutIconCache;
use crate::shortcut_config::ShortcutEntry;
use crate::windows_theme::BarColorPalette;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, FillRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_NORMAL, HDC, OUT_DEFAULT_PRECIS, PS_SOLID, SRCCOPY,
    TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{DrawIconEx, DI_NORMAL};

/// Inputs needed to render one complete frame of the top bar.
pub struct BarRenderParams<'a> {
    pub layout: &'a BarLayoutMetrics,
    pub shortcuts: &'a [ShortcutEntry],
    pub base_dir: &'a Path,
    pub icons: &'a mut ShortcutIconCache,
    pub palette: &'a BarColorPalette,
    pub hovered: BarHitTarget,
    pub pressed: BarHitTarget,
    pub drop_indicator_index: Option<usize>,
    pub dpi: u32,
}

fn to_wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().collect()
}

/// Renders the entire bar into an off-screen bitmap and blits it atomically to prevent flicker.
pub fn paint_bar_double_buffered(target_dc: HDC, params: &mut BarRenderParams<'_>) {
    let width = params.layout.bar_width.max(1);
    let height = params.layout.bar_height.max(1);

    unsafe {
        let mem_dc = CreateCompatibleDC(target_dc);
        let bitmap = CreateCompatibleBitmap(target_dc, width, height);
        let old_bitmap = SelectObject(mem_dc, bitmap);

        draw_background_and_border(mem_dc, width, height, params.palette);
        draw_shortcuts(mem_dc, params);

        if let Some(insert_idx) = params.drop_indicator_index {
            draw_drop_indicator(mem_dc, params.layout, insert_idx, params.palette, params.dpi);
        }

        if params.shortcuts.is_empty() {
            draw_empty_hint(mem_dc, params.layout, params.palette, params.dpi);
        }

        let _ = BitBlt(target_dc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bitmap);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(mem_dc);
    }
}

unsafe fn draw_background_and_border(
    dc: HDC,
    width: i32,
    height: i32,
    palette: &BarColorPalette,
) {
    let bg_brush = CreateSolidBrush(palette.background);
    let full = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    FillRect(dc, &full, bg_brush);
    let _ = DeleteObject(bg_brush);

    let border_brush = CreateSolidBrush(palette.bottom_border);
    let border = RECT {
        left: 0,
        top: (height - 1).max(0),
        right: width,
        bottom: height,
    };
    FillRect(dc, &border, border_brush);
    let _ = DeleteObject(border_brush);
}

unsafe fn draw_slot_pill(dc: HDC, rect: PixelRect, fill: windows::Win32::Foundation::COLORREF, dpi: u32) {
    let radius = scale_for_dpi(6, dpi);
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, fill);
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, pen);
    let _ = RoundRect(dc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    let _ = DeleteObject(brush);
    let _ = DeleteObject(pen);
}

unsafe fn draw_shortcuts(dc: HDC, params: &mut BarRenderParams<'_>) {
    let icon_size = params.layout.icon_size;
    for (index, entry) in params.shortcuts.iter().enumerate() {
        let Some(&rect) = params.layout.slot_rects.get(index) else {
            continue;
        };
        let target = BarHitTarget::Shortcut(index);
        if params.pressed == target {
            draw_slot_pill(dc, rect, params.palette.pressed_fill, params.dpi);
        } else if params.hovered == target {
            draw_slot_pill(dc, rect, params.palette.hover_fill, params.dpi);
        }

        let resolved_path = resolve_stored_path(&entry.path, params.base_dir);
        let resolved_custom = entry
            .custom_icon
            .as_deref()
            .map(|rel| resolve_stored_path(rel, params.base_dir));

        if let Some(icon) = params.icons.get_or_load_with_override(
            &resolved_path,
            resolved_custom.as_deref(),
            icon_size,
        ) {
            let draw_x = rect.left + ((rect.right - rect.left) - icon_size) / 2;
            let draw_y = rect.top + ((rect.bottom - rect.top) - icon_size) / 2;
            // DrawIconEx into an opaque memory DC avoids DWM alpha-channel holes.
            let _ = DrawIconEx(
                dc,
                draw_x,
                draw_y,
                icon,
                icon_size,
                icon_size,
                0,
                None,
                DI_NORMAL,
            );
        } else {
            draw_broken_placeholder(dc, rect, params.palette, params.dpi);
        }
    }
}

unsafe fn draw_broken_placeholder(
    dc: HDC,
    rect: PixelRect,
    palette: &BarColorPalette,
    dpi: u32,
) {
    let inset = scale_for_dpi(6, dpi);
    let badge = PixelRect {
        left: rect.left + inset,
        top: rect.top + inset,
        right: rect.right - inset,
        bottom: rect.bottom - inset,
    };
    let pen = CreatePen(PS_SOLID, 1, palette.hint_text);
    let brush = CreateSolidBrush(palette.hover_fill);
    let old_p = SelectObject(dc, pen);
    let old_b = SelectObject(dc, brush);
    let radius = scale_for_dpi(6, dpi);
    let _ = RoundRect(dc, badge.left, badge.top, badge.right, badge.bottom, radius, radius);
    SelectObject(dc, old_p);
    SelectObject(dc, old_b);
    let _ = DeleteObject(pen);
    let _ = DeleteObject(brush);

    let mut mark = to_wide("!");
    let mut text_rect = RECT {
        left: badge.left,
        top: badge.top,
        right: badge.right,
        bottom: badge.bottom,
    };
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, palette.hint_text);
    let _ = DrawTextW(
        dc,
        &mut mark,
        &mut text_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

unsafe fn draw_drop_indicator(
    dc: HDC,
    layout: &BarLayoutMetrics,
    insert_idx: usize,
    palette: &BarColorPalette,
    dpi: u32,
) {
    let half_gap = (layout.slot_gap / 2).max(1);
    let line_x = if let Some(rect) = layout.slot_rects.get(insert_idx) {
        rect.left - half_gap
    } else if let Some(last) = layout.slot_rects.last() {
        last.right + half_gap
    } else {
        layout.bar_width / 2
    };

    let bar_w = scale_for_dpi(2, dpi).max(2);
    let pad_y = scale_for_dpi(6, dpi);
    let brush = CreateSolidBrush(palette.drop_indicator);
    let rect = RECT {
        left: line_x - bar_w / 2,
        top: pad_y,
        right: line_x + (bar_w + 1) / 2,
        bottom: (layout.bar_height - pad_y).max(pad_y + 1),
    };
    FillRect(dc, &rect, brush);
    let _ = DeleteObject(brush);
}

unsafe fn draw_empty_hint(
    dc: HDC,
    layout: &BarLayoutMetrics,
    palette: &BarColorPalette,
    dpi: u32,
) {
    let text = "Arraste atalhos para cá (ou clique com o botão direito)";
    let mut wide = to_wide(text);
    let font_height = -scale_for_dpi(12, dpi);
    let face = to_wide("Segoe UI\0");
    let font = CreateFontW(
        font_height,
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
        windows::core::PCWSTR(face.as_ptr()),
    );
    let old_font = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, palette.hint_text);

    let mut rect = RECT {
        left: scale_for_dpi(16, dpi),
        top: 0,
        right: (layout.bar_width - scale_for_dpi(16, dpi)).max(scale_for_dpi(120, dpi)),
        bottom: layout.bar_height,
    };
    let _ = DrawTextW(
        dc,
        &mut wide,
        &mut rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    SelectObject(dc, old_font);
    let _ = DeleteObject(font);
}

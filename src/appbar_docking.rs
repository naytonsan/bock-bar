use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SetLayeredWindowAttributes, SetWindowPos, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, WM_USER,
};

/// Custom window message sent by the Windows shell for AppBar notifications.
pub const APPBAR_CALLBACK_MSG: u32 = WM_USER + 101;
/// Invisible top-edge trigger strip thickness in pixels while auto-hidden.
pub const AUTOHIDE_TRIGGER_PX: i32 = 3;

/// Manages AppBar registration and topmost placement on the primary monitor.
pub struct AppBarDockController {
    is_registered: bool,
    callback_msg: u32,
}

impl Default for AppBarDockController {
    fn default() -> Self {
        Self::new(APPBAR_CALLBACK_MSG)
    }
}

impl AppBarDockController {
    /// Creates a new controller using `callback_msg` for shell AppBar events.
    pub fn new(callback_msg: u32) -> Self {
        Self {
            is_registered: false,
            callback_msg,
        }
    }

    /// Returns the primary monitor bounds `(left, top, right, bottom)`.
    pub fn primary_monitor_rect(hwnd: HWND) -> RECT {
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let ok = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
        if ok {
            info.rcMonitor
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            }
        }
    }

    fn base_appbar_data(&self, hwnd: HWND) -> APPBARDATA {
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: self.callback_msg,
            ..Default::default()
        }
    }

    /// Docks the window at the top edge of the primary monitor, reserving desktop work area.
    pub fn dock_top(&mut self, hwnd: HWND, height_px: i32, alpha: u8) {
        if !self.is_registered {
            let mut abd = self.base_appbar_data(hwnd);
            let registered = unsafe { SHAppBarMessage(ABM_NEW, &mut abd) };
            self.is_registered = registered != 0;
        }

        let monitor = Self::primary_monitor_rect(hwnd);
        let mut abd = self.base_appbar_data(hwnd);
        abd.uEdge = ABE_TOP;
        abd.rc = RECT {
            left: monitor.left,
            top: monitor.top,
            right: monitor.right,
            bottom: monitor.top + height_px,
        };

        if self.is_registered {
            // ABM_QUERYPOS adjusts `abd.rc` if another AppBar already occupies the edge.
            unsafe {
                SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            }
            abd.rc.bottom = abd.rc.top + height_px;
            unsafe {
                SHAppBarMessage(ABM_SETPOS, &mut abd);
            }
        }

        let width = abd.rc.right - abd.rc.left;
        let height = abd.rc.bottom - abd.rc.top;
        unsafe {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                abd.rc.left,
                abd.rc.top,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    /// Removes AppBar registration so the Windows desktop work area is restored.
    pub fn undock(&mut self, hwnd: HWND) {
        if !self.is_registered {
            return;
        }
        let mut abd = self.base_appbar_data(hwnd);
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
        self.is_registered = false;
    }

    /// Positions the bar in auto-hide mode (full height when expanded, thin strip when collapsed).
    pub fn position_autohide_strip(
        &mut self,
        hwnd: HWND,
        expanded: bool,
        height_px: i32,
        expanded_alpha: u8,
    ) {
        self.undock(hwnd);
        let monitor = Self::primary_monitor_rect(hwnd);
        let width = monitor.right - monitor.left;
        let strip_height = if expanded {
            height_px
        } else {
            AUTOHIDE_TRIGGER_PX
        };
        // Alpha 2 keeps the collapsed strip visually invisible while still receiving mouse hits.
        let alpha = if expanded { expanded_alpha } else { 2 };

        unsafe {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                monitor.left,
                monitor.top,
                width,
                strip_height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

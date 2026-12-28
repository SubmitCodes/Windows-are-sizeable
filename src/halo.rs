use std::sync::Once;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindow, GetWindowLongPtrW,
    KillTimer, LoadCursorW, PostMessageW, RegisterClassExW, SetCursor, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, UpdateLayeredWindow, GWLP_USERDATA, GW_HWNDNEXT, GW_HWNDPREV,
    HTCLIENT, HTTRANSPARENT, HWND_TOP, HWND_TOPMOST, IDC_ARROW, IDC_SIZENESW, IDC_SIZENS,
    IDC_SIZENWSE, IDC_SIZEWE, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_CAPTURECHANGED,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_SETCURSOR,
    WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use crate::geometry::{classify_point, HaloMetrics, Point, Rect, ResizeZone};
use crate::resizer::DragSession;

pub const WM_APP_DRAG_STARTED: u32 = WM_APP + 20;
pub const WM_APP_DRAG_ENDED: u32 = WM_APP + 21;

const HALO_CLASS_NAME: PCWSTR = w!("WindowsAreSizeableHalo");
const ESC_POLL_TIMER_ID: usize = 1;
const ESC_POLL_INTERVAL_MS: u32 = 25;

// Premultiplied BGRA pixel values (0xAARRGGBB in u32 little-endian memory).
// Normal mode: alpha = 1, RGB = 0 -> visually invisible, catches mouse input.
const PIXEL_INVISIBLE_CATCHER: u32 = 0x0100_0000;
// Debug mode: translucent cyan for edges, warm orange/coral for corners.
const PIXEL_DEBUG_EDGE: u32 = 0x600C_4060;
const PIXEL_DEBUG_CORNER: u32 = 0x8782_3A10;

static REGISTER_CLASS: Once = Once::new();

pub fn register_halo_class() {
    REGISTER_CLASS.call_once(|| unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(halo_wnd_proc),
            hInstance: hinstance,
            lpszClassName: HALO_CLASS_NAME,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SurfaceKey {
    halo_w: i32,
    halo_h: i32,
    hole_left: i32,
    hole_top: i32,
    hole_right: i32,
    hole_bottom: i32,
    corner_px: i32,
    debug_visible: bool,
}

struct HaloState {
    target: HWND,
    visible_rect: Rect,
    halo_rect: Rect,
    metrics: HaloMetrics,
    debug_visible: bool,
    min_drag_interval_ms: u64,
    active_drag: Option<DragSession>,
    notify_hwnd: HWND,
}

#[derive(Debug, Clone, Copy)]
pub struct HaloParams {
    pub visible_rect: Rect,
    pub halo_rect: Rect,
    pub metrics: HaloMetrics,
    pub debug_visible: bool,
    pub min_drag_interval_ms: u64,
    pub topmost: bool,
}

pub struct HaloWindow {
    hwnd: HWND,
    state: Box<HaloState>,
    last_surface: Option<SurfaceKey>,
    shown: bool,
}

impl HaloWindow {
    pub fn create(target: HWND, notify_hwnd: HWND, params: HaloParams) -> Option<Self> {
        register_halo_class();

        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None).ok()?.into() };
        let mut ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if params.topmost {
            ex_style |= WS_EX_TOPMOST;
        }

        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                HALO_CLASS_NAME,
                w!(""),
                WS_POPUP,
                params.halo_rect.left,
                params.halo_rect.top,
                params.halo_rect.width(),
                params.halo_rect.height(),
                None,
                None,
                hinstance,
                None,
            )
            .ok()?
        };

        let mut state = Box::new(HaloState {
            target,
            visible_rect: params.visible_rect,
            halo_rect: params.halo_rect,
            metrics: params.metrics,
            debug_visible: params.debug_visible,
            min_drag_interval_ms: params.min_drag_interval_ms,
            active_drag: None,
            notify_hwnd,
        });

        let state_ptr = (&mut *state) as *mut HaloState as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
        }

        let mut halo = Self {
            hwnd,
            state,
            last_surface: None,
            shown: false,
        };
        halo.update_surface();
        halo.sync_z_order(params.topmost);
        halo.show();
        Some(halo)
    }

    pub fn is_dragging(&self) -> bool {
        self.state.active_drag.is_some()
    }

    pub fn update(&mut self, params: HaloParams) {
        if self.is_dragging() {
            return;
        }

        let visible_rect = params.visible_rect;
        let halo_rect = params.halo_rect;
        let metrics = params.metrics;
        let debug_visible = params.debug_visible;
        let min_drag_interval_ms = params.min_drag_interval_ms;
        let topmost = params.topmost;

        let moved_only = self.state.halo_rect.width() == halo_rect.width()
            && self.state.halo_rect.height() == halo_rect.height()
            && (self.state.visible_rect.left - self.state.halo_rect.left)
                == (visible_rect.left - halo_rect.left)
            && (self.state.visible_rect.top - self.state.halo_rect.top)
                == (visible_rect.top - halo_rect.top)
            && (self.state.visible_rect.right - self.state.halo_rect.left)
                == (visible_rect.right - halo_rect.left)
            && (self.state.visible_rect.bottom - self.state.halo_rect.top)
                == (visible_rect.bottom - halo_rect.top)
            && self.state.metrics == metrics
            && self.state.debug_visible == debug_visible;

        let pos_changed = self.state.halo_rect.left != halo_rect.left
            || self.state.halo_rect.top != halo_rect.top;

        self.state.visible_rect = visible_rect;
        self.state.halo_rect = halo_rect;
        self.state.metrics = metrics;
        self.state.debug_visible = debug_visible;
        self.state.min_drag_interval_ms = min_drag_interval_ms;

        if moved_only {
            if pos_changed {
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        None,
                        halo_rect.left,
                        halo_rect.top,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                    );
                }
            }
        } else {
            self.update_surface();
        }

        self.sync_z_order(topmost);
        if !self.shown {
            self.show();
        }
    }

    pub fn show(&mut self) {
        if !self.shown {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.shown = true;
        }
    }

    pub fn hide(&mut self) {
        if self.shown && !self.is_dragging() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
    }

    /// Position this halo directly above its target window while remaining strictly below
    /// any higher overlapping window.
    pub fn sync_z_order(&self, topmost: bool) {
        if self.is_dragging() {
            return;
        }
        unsafe {
            // Already immediately above target -> no Z-order call needed.
            if let Ok(next_below_halo) = GetWindow(self.hwnd, GW_HWNDNEXT) {
                if next_below_halo == self.state.target {
                    return;
                }
            }

            let insert_after = match GetWindow(self.state.target, GW_HWNDPREV) {
                Ok(prev) if !prev.0.is_null() && prev != self.hwnd => prev,
                _ => {
                    if topmost {
                        HWND_TOPMOST
                    } else {
                        HWND_TOP
                    }
                }
            };

            let _ = SetWindowPos(
                self.hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }

    fn update_surface(&mut self) {
        let halo = self.state.halo_rect;
        let vis = self.state.visible_rect;
        let w = halo.width();
        let h = halo.height();
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 {
            return;
        }

        let hole_left = (vis.left - halo.left).clamp(0, w);
        let hole_top = (vis.top - halo.top).clamp(0, h);
        let hole_right = (vis.right - halo.left).clamp(hole_left, w);
        let hole_bottom = (vis.bottom - halo.top).clamp(hole_top, h);

        let key = SurfaceKey {
            halo_w: w,
            halo_h: h,
            hole_left,
            hole_top,
            hole_right,
            hole_bottom,
            corner_px: self.state.metrics.corner_px,
            debug_visible: self.state.debug_visible,
        };

        if self.last_surface == Some(key) {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    halo.left,
                    halo.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
            return;
        }

        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.0.is_null() {
                ReleaseDC(None, screen_dc);
                return;
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) => bmp,
                Err(_) => {
                    let _ = DeleteDC(mem_dc);
                    ReleaseDC(None, screen_dc);
                    return;
                }
            };

            if !bits.is_null() {
                let total_pixels = (w as usize) * (h as usize);
                let buf = std::slice::from_raw_parts_mut(bits as *mut u32, total_pixels);
                // DIB memory from CreateDIBSection is zeroed (alpha=0 click-through interior).
                // Paint only the four outer ring strips to avoid touching interior pixels.
                paint_outer_strips(
                    buf,
                    w,
                    h,
                    hole_left,
                    hole_top,
                    hole_right,
                    hole_bottom,
                    halo,
                    vis,
                    self.state.metrics.corner_px,
                    self.state.debug_visible,
                );
            }

            let old_obj = SelectObject(mem_dc, bitmap);
            let pt_dst = POINT {
                x: halo.left,
                y: halo.top,
            };
            let size = SIZE { cx: w, cy: h };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };

            let _ = UpdateLayeredWindow(
                self.hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&size),
                mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );

            SelectObject(mem_dc, old_obj);
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
        }

        self.last_surface = Some(key);
    }
}

impl Drop for HaloWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, ESC_POLL_TIMER_ID);
            if self.state.active_drag.take().is_some() {
                let _ = ReleaseCapture();
            }
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_outer_strips(
    buf: &mut [u32],
    w: i32,
    h: i32,
    hole_left: i32,
    hole_top: i32,
    hole_right: i32,
    hole_bottom: i32,
    halo: Rect,
    vis: Rect,
    corner_px: i32,
    debug_visible: bool,
) {
    let stride = w as usize;
    let pixel_at = |lx: i32, ly: i32| -> u32 {
        if !debug_visible {
            return PIXEL_INVISIBLE_CATCHER;
        }
        let pt = Point {
            x: halo.left + lx,
            y: halo.top + ly,
        };
        match classify_point(pt, vis, halo, corner_px) {
            Some(zone) if zone.is_corner() => PIXEL_DEBUG_CORNER,
            Some(_) => PIXEL_DEBUG_EDGE,
            None => 0,
        }
    };

    // Top strip
    for y in 0..hole_top {
        let row = (y as usize) * stride;
        for x in 0..w {
            buf[row + x as usize] = pixel_at(x, y);
        }
    }
    // Bottom strip
    for y in hole_bottom..h {
        let row = (y as usize) * stride;
        for x in 0..w {
            buf[row + x as usize] = pixel_at(x, y);
        }
    }
    // Left and right strips alongside the interior hole
    for y in hole_top..hole_bottom {
        let row = (y as usize) * stride;
        for x in 0..hole_left {
            buf[row + x as usize] = pixel_at(x, y);
        }
        for x in hole_right..w {
            buf[row + x as usize] = pixel_at(x, y);
        }
    }
}

fn cursor_for_zone(zone: ResizeZone) -> PCWSTR {
    match zone {
        ResizeZone::Left | ResizeZone::Right => IDC_SIZEWE,
        ResizeZone::Top | ResizeZone::Bottom => IDC_SIZENS,
        ResizeZone::TopLeft | ResizeZone::BottomRight => IDC_SIZENWSE,
        ResizeZone::TopRight | ResizeZone::BottomLeft => IDC_SIZENESW,
    }
}

fn current_cursor_point() -> Option<Point> {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt).ok()? };
    Some(Point { x: pt.x, y: pt.y })
}

fn get_x_lparam(lparam: LPARAM) -> i32 {
    (lparam.0 & 0xFFFF) as i16 as i32
}

fn get_y_lparam(lparam: LPARAM) -> i32 {
    ((lparam.0 >> 16) & 0xFFFF) as i16 as i32
}

fn is_escape_pressed() -> bool {
    unsafe { (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 }
}

unsafe extern "system" fn halo_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HaloState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),

        WM_NCHITTEST => {
            let pt = Point {
                x: get_x_lparam(lparam),
                y: get_y_lparam(lparam),
            };
            if classify_point(pt, state.visible_rect, state.halo_rect, state.metrics.corner_px)
                .is_some()
            {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTTRANSPARENT as isize)
            }
        }

        WM_SETCURSOR => {
            let cursor_id = current_cursor_point()
                .and_then(|pt| {
                    classify_point(pt, state.visible_rect, state.halo_rect, state.metrics.corner_px)
                })
                .map(cursor_for_zone)
                .unwrap_or(IDC_ARROW);
            if let Ok(hcursor) = LoadCursorW(None, cursor_id) {
                SetCursor(hcursor);
            }
            LRESULT(1)
        }

        WM_LBUTTONDOWN => {
            if let Some(pt) = current_cursor_point() {
                if let Some(zone) =
                    classify_point(pt, state.visible_rect, state.halo_rect, state.metrics.corner_px)
                {
                    if let Some(session) =
                        DragSession::begin(state.target, zone, pt, state.min_drag_interval_ms)
                    {
                        state.active_drag = Some(session);
                        SetCapture(hwnd);
                        let _ = SetTimer(hwnd, ESC_POLL_TIMER_ID, ESC_POLL_INTERVAL_MS, None);
                        if !state.notify_hwnd.0.is_null() {
                            let _ = PostMessageW(
                                state.notify_hwnd,
                                WM_APP_DRAG_STARTED,
                                WPARAM(state.target.0 as usize),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
            LRESULT(0)
        }

        WM_MOUSEMOVE => {
            if state.active_drag.is_some() {
                if is_escape_pressed() {
                    cancel_active_drag(hwnd, state);
                } else if let Some(pt) = current_cursor_point() {
                    if let Some(drag) = state.active_drag.as_mut() {
                        drag.update(pt, false);
                    }
                }
            }
            LRESULT(0)
        }

        WM_TIMER => {
            if wparam.0 == ESC_POLL_TIMER_ID && state.active_drag.is_some() {
                if is_escape_pressed() {
                    cancel_active_drag(hwnd, state);
                } else if let Some(pt) = current_cursor_point() {
                    if let Some(drag) = state.active_drag.as_mut() {
                        drag.reconcile_anchor_if_drifted(pt);
                    }
                }
            }
            LRESULT(0)
        }

        WM_LBUTTONUP => {
            if let Some(drag) = state.active_drag.take() {
                let _ = KillTimer(hwnd, ESC_POLL_TIMER_ID);
                let _ = ReleaseCapture();
                if let Some(pt) = current_cursor_point() {
                    drag.finish(pt);
                }
                notify_drag_ended(state);
            }
            LRESULT(0)
        }

        WM_CAPTURECHANGED => {
            if let Some(drag) = state.active_drag.take() {
                let _ = KillTimer(hwnd, ESC_POLL_TIMER_ID);
                if let Some(pt) = current_cursor_point() {
                    drag.finish(pt);
                }
                notify_drag_ended(state);
            }
            LRESULT(0)
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn cancel_active_drag(hwnd: HWND, state: &mut HaloState) {
    if let Some(drag) = state.active_drag.take() {
        let _ = KillTimer(hwnd, ESC_POLL_TIMER_ID);
        let _ = ReleaseCapture();
        drag.cancel();
        notify_drag_ended(state);
    }
}

unsafe fn notify_drag_ended(state: &HaloState) {
    if !state.notify_hwnd.0.is_null() {
        let _ = PostMessageW(
            state.notify_hwnd,
            WM_APP_DRAG_ENDED,
            WPARAM(state.target.0 as usize),
            LPARAM(0),
        );
    }
}

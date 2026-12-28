use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SetForegroundWindow, SetWindowPos, HWND_TOP, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
};

use crate::geometry::{
    compute_resized_visible_rect, observe_min_size_clamp, FramePadding, Point, Rect, ResizeZone,
};

pub fn rect_from_win32(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

pub fn get_raw_rect(hwnd: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r).ok()? };
    Some(rect_from_win32(r))
}

pub fn get_visible_rect(hwnd: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    let dwm_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
    };
    if dwm_ok {
        let rect = rect_from_win32(r);
        if !rect.is_empty() {
            return Some(rect);
        }
    }
    get_raw_rect(hwnd)
}

pub struct DragSession {
    target: HWND,
    zone: ResizeZone,
    start_cursor: Point,
    start_raw_rect: Rect,
    start_visible_rect: Rect,
    padding: FramePadding,
    min_width: i32,
    min_height: i32,
    last_requested_visible: Rect,
    last_apply: Instant,
    min_interval: Duration,
}

impl DragSession {
    pub fn begin(
        target: HWND,
        zone: ResizeZone,
        start_cursor: Point,
        min_interval_ms: u64,
    ) -> Option<Self> {
        let raw = get_raw_rect(target)?;
        let visible = get_visible_rect(target)?;
        if visible.is_empty() {
            return None;
        }

        let padding = FramePadding::from_rects(raw, visible);

        // Visually raise the target window without activating it so halo SetCapture stays intact.
        unsafe {
            let _ = SetWindowPos(
                target,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }

        Some(Self {
            target,
            zone,
            start_cursor,
            start_raw_rect: raw,
            start_visible_rect: visible,
            padding,
            min_width: 32.min(visible.width()).max(1),
            min_height: 32.min(visible.height()).max(1),
            last_requested_visible: visible,
            last_apply: Instant::now() - Duration::from_millis(min_interval_ms),
            min_interval: Duration::from_millis(min_interval_ms.max(1)),
        })
    }

    pub fn update(&mut self, cursor: Point, force: bool) {
        if !force && self.last_apply.elapsed() < self.min_interval {
            return;
        }

        // Learn target WM_GETMINMAXINFO limits only when the opposite anchor actually drifted,
        // avoiding false locks from asynchronous SWP_ASYNCWINDOWPOS frame lag.
        if let Some(actual_visible) = get_visible_rect(self.target) {
            let (new_min_w, new_min_h) = observe_min_size_clamp(
                self.start_visible_rect,
                self.last_requested_visible,
                actual_visible,
                self.zone,
                self.min_width,
                self.min_height,
            );
            self.min_width = new_min_w;
            self.min_height = new_min_h;
        }

        let dx = cursor.x - self.start_cursor.x;
        let dy = cursor.y - self.start_cursor.y;

        let next_visible = compute_resized_visible_rect(
            self.start_visible_rect,
            self.zone,
            dx,
            dy,
            self.min_width,
            self.min_height,
        );

        if next_visible == self.last_requested_visible && !force {
            return;
        }

        let raw = self.padding.to_raw_rect(next_visible);
        unsafe {
            let _ = SetWindowPos(
                self.target,
                None,
                raw.left,
                raw.top,
                raw.width(),
                raw.height(),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }

        self.last_requested_visible = next_visible;
        self.last_apply = Instant::now();
    }

    /// Re-pin the opposite anchor if a fast left/top flick caused the target's WM_GETMINMAXINFO
    /// to drift the anchor just after the user stopped moving the mouse.
    pub fn reconcile_anchor_if_drifted(&mut self, cursor: Point) {
        if !(self.zone.affects_left() || self.zone.affects_top()) {
            return;
        }
        let Some(actual_visible) = get_visible_rect(self.target) else {
            return;
        };
        let (new_min_w, new_min_h) = observe_min_size_clamp(
            self.start_visible_rect,
            self.last_requested_visible,
            actual_visible,
            self.zone,
            self.min_width,
            self.min_height,
        );
        if new_min_w > self.min_width || new_min_h > self.min_height {
            self.min_width = new_min_w;
            self.min_height = new_min_h;
            self.update(cursor, true);
        }
    }

    pub fn finish(mut self, cursor: Point) {
        self.update(cursor, true);
        unsafe {
            let _ = SetForegroundWindow(self.target);
        }
    }

    pub fn cancel(self) {
        let raw = self.start_raw_rect;
        unsafe {
            let _ = SetWindowPos(
                self.target,
                None,
                raw.left,
                raw.top,
                raw.width(),
                raw.height(),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

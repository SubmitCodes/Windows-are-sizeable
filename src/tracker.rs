use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Security::TOKEN_QUERY;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetAncestor, GetClassNameW, GetForegroundWindow, GetSystemMetrics,
    GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    PostMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, OBJID_WINDOW,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WS_CHILD, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_THICKFRAME,
};

use crate::config::Config;
use crate::geometry::{compute_halo_rect, is_fullscreen_rect, HaloMetrics, Rect};
use crate::halo::{HaloParams, HaloWindow};
use crate::resizer::{get_visible_rect, rect_from_win32};

pub const WM_APP_SYNC_WINDOWS: u32 = WM_APP + 10;

const MIN_ELIGIBLE_WIDTH: i32 = 80;
const MIN_ELIGIBLE_HEIGHT: i32 = 60;

static SYNC_PENDING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static HOOK_NOTIFY_HWND: Cell<isize> = const { Cell::new(0) };
}

const IGNORED_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "WindowsAreSizeableHalo",
    "WindowsAreSizeableTray",
    "EdgeUiInputTopWndClass",
    "NotifyIconOverflowWindow",
];

struct ProcessProbe {
    accessible: bool,
    exe_name: String,
}

struct EligibleWindow {
    hwnd: HWND,
    visible_rect: Rect,
    dpi: u32,
    topmost: bool,
}

pub struct WindowTracker {
    notify_hwnd: HWND,
    own_pid: u32,
    hooks: Vec<HWINEVENTHOOK>,
    halos: HashMap<isize, HaloWindow>,
    dragging_target: Option<isize>,
    pid_cache: HashMap<u32, ProcessProbe>,
}

impl WindowTracker {
    pub fn new(notify_hwnd: HWND) -> Self {
        let own_pid = unsafe { GetCurrentProcessId() };
        HOOK_NOTIFY_HWND.with(|cell| cell.set(notify_hwnd.0 as isize));

        let mut hooks = Vec::new();
        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ];

        for (min_ev, max_ev) in ranges {
            let hook = unsafe {
                SetWinEventHook(
                    min_ev,
                    max_ev,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if !hook.is_invalid() {
                hooks.push(hook);
            }
        }

        Self {
            notify_hwnd,
            own_pid,
            hooks,
            halos: HashMap::new(),
            dragging_target: None,
            pid_cache: HashMap::new(),
        }
    }

    pub fn active_halo_count(&self) -> usize {
        self.halos.len()
    }

    pub fn on_drag_started(&mut self, target_raw: isize) {
        self.dragging_target = Some(target_raw);
        for (&key, halo) in self.halos.iter_mut() {
            if key != target_raw {
                halo.hide();
            }
        }
    }

    pub fn on_drag_ended(&mut self, config: &Config) {
        self.dragging_target = None;
        self.sync_all(config);
    }

    pub fn clear_sync_flag() {
        SYNC_PENDING.store(false, Ordering::Release);
    }

    pub fn sync_all(&mut self, config: &Config) {
        Self::clear_sync_flag();

        if self.dragging_target.is_some() || self.halos.values().any(|h| h.is_dragging()) {
            return;
        }

        if config.paused {
            self.halos.clear();
            return;
        }

        let all_hwnds = enumerate_top_level_windows();
        let desktop_bounds = get_virtual_desktop_rect();
        let fg_hwnd = unsafe { GetForegroundWindow() };

        // Only suppress halos on a monitor if the *foreground* window is genuinely fullscreen
        // (ignoring click-through / tool overlays like Discord Overlay that cover the full screen).
        let mut fullscreen_monitors: HashSet<isize> = HashSet::new();
        if !fg_hwnd.0.is_null() && self.is_foreground_fullscreen(fg_hwnd) {
            let hmon = unsafe { MonitorFromWindow(fg_hwnd, MONITOR_DEFAULTTONEAREST) };
            if !hmon.is_invalid() {
                fullscreen_monitors.insert(hmon.0 as isize);
            }
        }

        let mut eligible: Vec<EligibleWindow> = Vec::new();
        let mut seen_pids: HashSet<u32> = HashSet::new();

        for &hwnd in &all_hwnds {
            if eligible.len() >= config.max_tracked_windows {
                break;
            }
            if let Some(win) = self.evaluate_window(hwnd, config, &fullscreen_monitors, &mut seen_pids) {
                eligible.push(win);
            }
        }

        // Prune stale PID cache entries to keep memory flat over long uptimes.
        if self.pid_cache.len() > 128 {
            self.pid_cache.retain(|pid, _| seen_pids.contains(pid));
        }

        let eligible_keys: HashSet<isize> = eligible.iter().map(|w| w.hwnd.0 as isize).collect();
        self.halos.retain(|key, _| eligible_keys.contains(key));

        let min_drag_ms = config.min_drag_interval_ms();

        // Update bottom-to-top in Z-order so upper halos settle above lower ones cleanly.
        for win in eligible.into_iter().rev() {
            let key = win.hwnd.0 as isize;
            let metrics = HaloMetrics::from_config(config, win.dpi);
            let halo_rect = compute_halo_rect(win.visible_rect, metrics.edge_px, Some(desktop_bounds));
            if halo_rect.is_empty() {
                self.halos.remove(&key);
                continue;
            }

            let params = HaloParams {
                visible_rect: win.visible_rect,
                halo_rect,
                metrics,
                debug_visible: config.debug_visible,
                min_drag_interval_ms: min_drag_ms,
                topmost: win.topmost,
            };

            if let Some(existing) = self.halos.get_mut(&key) {
                existing.update(params);
            } else if let Some(created) = HaloWindow::create(win.hwnd, self.notify_hwnd, params) {
                self.halos.insert(key, created);
            }
        }
    }

    fn is_foreground_fullscreen(&self, hwnd: HWND) -> bool {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || is_cloaked(hwnd) {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == self.own_pid {
                return false;
            }
            let class_name = get_class_name(hwnd);
            if IGNORED_CLASSES.iter().any(|&c| c == class_name) {
                return false;
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if (style & WS_CHILD.0) != 0 {
                return false;
            }
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0)) != 0 {
                return false;
            }
            // A normal maximized desktop window with WS_THICKFRAME (e.g. with auto-hide taskbar)
            // should not suppress halos on floating always-on-top windows.
            if IsZoomed(hwnd).as_bool() && (style & WS_THICKFRAME.0) != 0 {
                return false;
            }
            let Some(visible) = get_visible_rect(hwnd) else {
                return false;
            };
            let Some(mon_rect) = get_monitor_rect(hwnd) else {
                return false;
            };
            is_fullscreen_rect(visible, mon_rect)
        }
    }

    fn evaluate_window(
        &mut self,
        hwnd: HWND,
        config: &Config,
        fullscreen_monitors: &HashSet<isize>,
        seen_pids: &mut HashSet<u32>,
    ) -> Option<EligibleWindow> {
        unsafe {
            if !IsWindow(hwnd).as_bool()
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || IsZoomed(hwnd).as_bool()
            {
                return None;
            }

            if GetAncestor(hwnd, GA_ROOT) != hwnd {
                return None;
            }

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == self.own_pid {
                return None;
            }
            seen_pids.insert(pid);

            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if (style & WS_CHILD.0) != 0 || (style & WS_THICKFRAME.0) == 0 {
                return None;
            }

            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                return None;
            }

            if is_cloaked(hwnd) {
                return None;
            }

            let class_name = get_class_name(hwnd);
            if IGNORED_CLASSES.iter().any(|&c| c == class_name) {
                return None;
            }

            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_invalid() && fullscreen_monitors.contains(&(hmon.0 as isize)) {
                return None;
            }

            let visible_rect = get_visible_rect(hwnd)?;
            if visible_rect.width() < MIN_ELIGIBLE_WIDTH
                || visible_rect.height() < MIN_ELIGIBLE_HEIGHT
            {
                return None;
            }

            if let Some(mon_rect) = get_monitor_rect(hwnd) {
                if is_fullscreen_rect(visible_rect, mon_rect) {
                    return None;
                }
            }

            let probe = self.pid_cache.entry(pid).or_insert_with(|| probe_process(pid));
            if !probe.accessible || config.is_process_excluded(&probe.exe_name) {
                return None;
            }

            let dpi = match GetDpiForWindow(hwnd) {
                0 => 96,
                d => d,
            };

            Some(EligibleWindow {
                hwnd,
                visible_rect,
                dpi,
                topmost: (ex_style & WS_EX_TOPMOST.0) != 0,
            })
        }
    }
}

impl Drop for WindowTracker {
    fn drop(&mut self) {
        self.halos.clear();
        for hook in self.hooks.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
        HOOK_NOTIFY_HWND.with(|cell| cell.set(0));
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if hwnd.0.is_null() || id_object != OBJID_WINDOW.0 || id_child != 0 {
        return;
    }

    let notify_raw = HOOK_NOTIFY_HWND.with(|cell| cell.get());
    if notify_raw == 0 {
        return;
    }

    if !SYNC_PENDING.swap(true, Ordering::AcqRel) {
        let notify_hwnd = HWND(notify_raw as *mut core::ffi::c_void);
        let _ = PostMessageW(notify_hwnd, WM_APP_SYNC_WINDOWS, WPARAM(0), LPARAM(0));
    }
}

fn enumerate_top_level_windows() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::with_capacity(64);
    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut list as *mut Vec<HWND> as isize),
        );
    }
    list
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    list.push(hwnd);
    TRUE
}

unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut core::ffi::c_void,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
}

unsafe fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = GetClassNameW(hwnd, &mut buf) as usize;
    String::from_utf16_lossy(&buf[..len])
}

unsafe fn get_monitor_rect(hwnd: HWND) -> Option<Rect> {
    let hmon: HMONITOR = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    if hmon.is_invalid() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(hmon, &mut info).as_bool() {
        return None;
    }
    Some(rect_from_win32(info.rcMonitor))
}

fn get_virtual_desktop_rect() -> Rect {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        Rect::new(x, y, x + w, y + h)
    }
}

/// Probe whether the target process is accessible under UIPI (skips elevated / PPL processes
/// when running at standard user integrity) and extract its executable basename.
fn probe_process(pid: u32) -> ProcessProbe {
    unsafe {
        let Ok(proc_handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return ProcessProbe {
                accessible: false,
                exe_name: String::new(),
            };
        };

        // Opening the process token fails with ERROR_ACCESS_DENIED for elevated / higher-IL
        // targets when this app runs at Medium Integrity, preventing UIPI SetWindowPos failures.
        let mut token = HANDLE::default();
        let accessible = OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token).is_ok();
        if accessible && !token.is_invalid() {
            let _ = CloseHandle(token);
        }

        let mut exe_name = String::new();
        if accessible {
            let mut path_buf = [0u16; 260];
            let mut len = path_buf.len() as u32;
            if QueryFullProcessImageNameW(
                proc_handle,
                PROCESS_NAME_WIN32,
                PWSTR(path_buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                let full = String::from_utf16_lossy(&path_buf[..len as usize]);
                if let Some(name) = Path::new(&full).file_name().and_then(|n| n.to_str()) {
                    exe_name = name.to_ascii_lowercase();
                }
            }
        }

        let _ = CloseHandle(proc_handle);
        ProcessProbe {
            accessible,
            exe_name,
        }
    }
}

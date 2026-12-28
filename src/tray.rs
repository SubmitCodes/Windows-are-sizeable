use std::path::{Path, PathBuf};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, GetCursorPos, GetWindowLongPtrW, KillTimer,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, TrackPopupMenu, GWLP_USERDATA, HICON, ICONINFO, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, SW_SHOWNORMAL, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONUP, WM_NULL,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::config::{Config, HitboxPreset};
use crate::halo::{WM_APP_DRAG_ENDED, WM_APP_DRAG_STARTED};
use crate::tracker::{WindowTracker, WM_APP_SYNC_WINDOWS};

const TRAY_CLASS_NAME: PCWSTR = w!("WindowsAreSizeableTray");
const WM_APP_TRAY: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;
const RECONCILE_TIMER_ID: usize = 100;
const RECONCILE_INTERVAL_MS: u32 = 250;
const SMOKE_TIMER_ID: usize = 101;

const CMD_TOGGLE_PAUSE: usize = 1001;
const CMD_PRESET_COMPACT: usize = 1002;
const CMD_PRESET_MINT: usize = 1003;
const CMD_PRESET_GENEROUS: usize = 1004;
const CMD_TOGGLE_DEBUG: usize = 1005;
const CMD_OPEN_CONFIG: usize = 1006;
const CMD_RELOAD_CONFIG: usize = 1007;
const CMD_EXIT: usize = 1008;

struct AppControllerState {
    config: Config,
    config_path: PathBuf,
    tracker: WindowTracker,
    tray_icon: HICON,
    taskbar_created_msg: u32,
    smoke_test: bool,
}

pub struct TrayApp {
    hwnd: HWND,
    state: Box<AppControllerState>,
}

impl TrayApp {
    pub fn create(config: Config, config_path: PathBuf, smoke_test: bool) -> Option<Self> {
        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None).ok()?.into() };

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: TRAY_CLASS_NAME,
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                TRAY_CLASS_NAME,
                w!("Windows-are-sizeable"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                hinstance,
                None,
            )
            .ok()?
        };

        let tray_icon = create_tray_icon().unwrap_or_default();
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let tracker = WindowTracker::new(hwnd);

        let mut state = Box::new(AppControllerState {
            config,
            config_path,
            tracker,
            tray_icon,
            taskbar_created_msg,
            smoke_test,
        });

        let state_ptr = (&mut *state) as *mut AppControllerState as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
        }

        if !smoke_test {
            add_tray_icon(hwnd, state.tray_icon, &state.config);
        }

        // Initial discovery + periodic reconciliation timer.
        state.tracker.sync_all(&state.config);
        unsafe {
            let _ = SetTimer(hwnd, RECONCILE_TIMER_ID, RECONCILE_INTERVAL_MS, None);
            if smoke_test {
                let _ = SetTimer(hwnd, SMOKE_TIMER_ID, 1000, None);
            }
        }

        Some(Self { hwnd, state })
    }

    pub fn active_halo_count(&self) -> usize {
        self.state.tracker.active_halo_count()
    }
}

impl Drop for TrayApp {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, RECONCILE_TIMER_ID);
            let _ = KillTimer(self.hwnd, SMOKE_TIMER_ID);
            if !self.state.smoke_test {
                remove_tray_icon(self.hwnd);
            }
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            if !self.state.tray_icon.0.is_null() {
                let _ = DestroyIcon(self.state.tray_icon);
            }
        }
    }
}

fn tooltip_text(config: &Config) -> String {
    if config.paused {
        "Windows-are-sizeable (Paused)".to_string()
    } else if config.debug_visible {
        format!(
            "Windows-are-sizeable (Debug: {}px / {}px)",
            config.edge_width_dip, config.corner_reach_dip
        )
    } else {
        format!(
            "Windows-are-sizeable ({}px edge / {}px corner)",
            config.edge_width_dip, config.corner_reach_dip
        )
    }
}

fn fill_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (dst, ch) in buf.iter_mut().zip(text.encode_utf16().take(127)) {
        *dst = ch;
    }
}

fn add_tray_icon(hwnd: HWND, icon: HICON, config: &Config) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    fill_tip(&mut nid.szTip, &tooltip_text(config));
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn update_tray_tooltip(hwnd: HWND, icon: HICON, config: &Config) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_ICON | NIF_TIP,
        hIcon: icon,
        ..Default::default()
    };
    fill_tip(&mut nid.szTip, &tooltip_text(config));
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Programmatically create a crisp 16x16 tray icon showing a window with enlarged corner brackets.
fn create_tray_icon() -> Option<HICON> {
    const SIZE: i32 = 16;
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.0.is_null() {
            ReleaseDC(None, screen_dc);
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color_bmp: HBITMAP =
            match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) => b,
                Err(_) => {
                    let _ = DeleteDC(mem_dc);
                    ReleaseDC(None, screen_dc);
                    return None;
                }
            };

        if !bits.is_null() {
            let pixels =
                std::slice::from_raw_parts_mut(bits as *mut u32, (SIZE * SIZE) as usize);
            let corner_color: u32 = 0xFF38_BDF8; // crisp sky blue corners
            let frame_color: u32 = 0xFFE2_E8F0; // light slate inner window frame
            let fill_color: u32 = 0xCC1E_293B; // dark translucent window fill

            for y in 0..SIZE {
                for x in 0..SIZE {
                    let idx = (y * SIZE + x) as usize;
                    let on_outer_border = x == 0 || x == SIZE - 1 || y == 0 || y == SIZE - 1;
                    let near_corner =
                        !(5..SIZE - 5).contains(&x) && !(5..SIZE - 5).contains(&y);
                    let on_inner_frame =
                        (x == 3 || x == SIZE - 4) && (3..=SIZE - 4).contains(&y)
                            || (y == 3 || y == SIZE - 4) && (3..=SIZE - 4).contains(&x);
                    let inside_inner =
                        (4..=SIZE - 5).contains(&x) && (4..=SIZE - 5).contains(&y);
                    let inner_corner_dot =
                        (x == 1 || x == SIZE - 2) && (y == 1 || y == SIZE - 2);

                    if (on_outer_border && near_corner) || inner_corner_dot {
                        pixels[idx] = corner_color;
                    } else if on_inner_frame {
                        pixels[idx] = frame_color;
                    } else if inside_inner {
                        pixels[idx] = fill_color;
                    }
                }
            }
        }

        let mask_bmp = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&icon_info).ok();

        let _ = DeleteObject(mask_bmp);
        let _ = DeleteObject(color_bmp);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        icon
    }
}

unsafe fn show_context_menu(hwnd: HWND, config: &Config) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    let pause_label = if config.paused {
        w!("Resume Resize Halos")
    } else {
        w!("Pause Resize Halos")
    };
    let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_PAUSE, pause_label);
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

    let active_preset = config.active_preset();
    let check_flag = |p: HitboxPreset| {
        if active_preset == Some(p) {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING | MF_UNCHECKED
        }
    };

    let _ = AppendMenuW(
        menu,
        check_flag(HitboxPreset::Compact),
        CMD_PRESET_COMPACT,
        w!("Hitbox: Compact (6 px / 20 px)"),
    );
    let _ = AppendMenuW(
        menu,
        check_flag(HitboxPreset::MintDefault),
        CMD_PRESET_MINT,
        w!("Hitbox: Mint Default (10 px / 28 px)"),
    );
    let _ = AppendMenuW(
        menu,
        check_flag(HitboxPreset::Generous),
        CMD_PRESET_GENEROUS,
        w!("Hitbox: Generous (16 px / 36 px)"),
    );

    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let debug_flags = if config.debug_visible {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING | MF_UNCHECKED
    };
    let _ = AppendMenuW(menu, debug_flags, CMD_TOGGLE_DEBUG, w!("Show Hitboxes (Debug)"));
    let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_CONFIG, w!("Open Config File"));
    let _ = AppendMenuW(menu, MF_STRING, CMD_RELOAD_CONFIG, w!("Reload Config"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, w!("Exit"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
}

unsafe fn open_config_file(path: &Path) {
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let _ = ShellExecuteW(
        None,
        w!("open"),
        PCWSTR(wide.as_ptr()),
        None,
        None,
        SW_SHOWNORMAL,
    );
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppControllerState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 && !state.smoke_test {
        add_tray_icon(hwnd, state.tray_icon, &state.config);
        return LRESULT(0);
    }

    match msg {
        WM_APP_SYNC_WINDOWS => {
            state.tracker.sync_all(&state.config);
            LRESULT(0)
        }

        WM_APP_DRAG_STARTED => {
            state.tracker.on_drag_started(wparam.0 as isize);
            LRESULT(0)
        }

        WM_APP_DRAG_ENDED => {
            state.tracker.on_drag_ended(&state.config);
            LRESULT(0)
        }

        WM_TIMER => {
            if wparam.0 == RECONCILE_TIMER_ID {
                state.tracker.sync_all(&state.config);
            } else if wparam.0 == SMOKE_TIMER_ID {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }

        WM_APP_TRAY => {
            let event = (lparam.0 & 0xFFFF) as u32;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP || event == WM_CONTEXTMENU {
                show_context_menu(hwnd, &state.config);
            }
            LRESULT(0)
        }

        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            match cmd {
                CMD_TOGGLE_PAUSE => {
                    state.config.paused = !state.config.paused;
                    let _ = state.config.save(&state.config_path);
                    update_tray_tooltip(hwnd, state.tray_icon, &state.config);
                    state.tracker.sync_all(&state.config);
                }
                CMD_PRESET_COMPACT => {
                    state.config.apply_preset(HitboxPreset::Compact);
                    let _ = state.config.save(&state.config_path);
                    update_tray_tooltip(hwnd, state.tray_icon, &state.config);
                    state.tracker.sync_all(&state.config);
                }
                CMD_PRESET_MINT => {
                    state.config.apply_preset(HitboxPreset::MintDefault);
                    let _ = state.config.save(&state.config_path);
                    update_tray_tooltip(hwnd, state.tray_icon, &state.config);
                    state.tracker.sync_all(&state.config);
                }
                CMD_PRESET_GENEROUS => {
                    state.config.apply_preset(HitboxPreset::Generous);
                    let _ = state.config.save(&state.config_path);
                    update_tray_tooltip(hwnd, state.tray_icon, &state.config);
                    state.tracker.sync_all(&state.config);
                }
                CMD_TOGGLE_DEBUG => {
                    state.config.debug_visible = !state.config.debug_visible;
                    let _ = state.config.save(&state.config_path);
                    update_tray_tooltip(hwnd, state.tray_icon, &state.config);
                    state.tracker.sync_all(&state.config);
                }
                CMD_OPEN_CONFIG => {
                    let _ = state.config.save(&state.config_path);
                    open_config_file(&state.config_path);
                }
                CMD_RELOAD_CONFIG => {
                    state.config = Config::load_or_create(&state.config_path);
                    update_tray_tooltip(hwnd, state.tray_icon, &state.config);
                    state.tracker.sync_all(&state.config);
                }
                CMD_EXIT => {
                    PostQuitMessage(0);
                }
                _ => {}
            }
            LRESULT(0)
        }

        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod geometry;
mod halo;
mod resizer;
mod tracker;
mod tray;

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

use crate::config::Config;
use crate::tray::TrayApp;

struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    fn acquire() -> Option<Self> {
        unsafe {
            let handle = CreateMutexW(None, false, w!("Local\\WindowsAreSizeableSingleInstance"))
                .ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Self(handle))
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let smoke_test = args.iter().any(|a| a == "--smoke-test");
    let force_debug_halos = args.iter().any(|a| a == "--debug-halos");

    if smoke_test {
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    // Belt-and-suspenders Per-Monitor V2 DPI awareness (alongside app.manifest).
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let _instance_guard = if smoke_test {
        None
    } else {
        match SingleInstanceGuard::acquire() {
            Some(guard) => Some(guard),
            None => return,
        }
    };

    let config_path = Config::default_path();
    let mut config = Config::load_or_create(&config_path);
    if force_debug_halos {
        config.debug_visible = true;
    }

    let Some(app) = TrayApp::create(config, config_path.clone(), smoke_test) else {
        if smoke_test {
            eprintln!("SMOKE_TEST_FAIL: failed to initialize TrayApp");
            std::process::exit(1);
        }
        return;
    };

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if smoke_test {
        println!(
            "SMOKE_TEST_OK active_halos={} config={}",
            app.active_halo_count(),
            config_path.display()
        );
    }
}

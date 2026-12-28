# Proposal

## Why

On Windows 11, resizing windows by dragging their edges—and especially corners—is frustrating because DWM draws a 1 px visible border with 8 px rounded corners while custom-chrome apps (Chrome, Edge, VS Code, Electron, WinUI 3) expose ~1 px top resize margins and narrow corner zones right next to the Close button. Users need Linux Mint (Cinnamon/Muffin)–style generous, forgiving outer edge and corner resize hitboxes without editing the Windows registry, injecting DLLs into `dwm.exe`, or holding modifier keys.

## What Changes

- Scaffold a native Rust (`windows` crate) Windows 11 background utility (`windows-are-sizeable`) that requires zero registry edits, zero DLL injection, and zero global mouse hooks.
- Add a window-tracking subsystem using `SetWinEventHook` and `DWMWA_EXTENDED_FRAME_BOUNDS` to monitor eligible visible resizable top-level windows across monitors and mixed DPI scales.
- Add hollow `alpha = 1` layered outer-halo catcher windows (`WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) strictly outside each tracked window's visible bounds, delivering native resize cursors (`WM_SETCURSOR`) and generous edge + L-shaped corner hitboxes while keeping the interior 100% click-through (`alpha = 0`).
- Add a frame-paced `SetWindowPos(..., SWP_ASYNCWINDOWPOS)` resize controller with DWM invisible-frame padding preservation, minimum-size anchor pinning (preventing left/top drags from sliding windows across the screen), and `Esc` to cancel/restore.
- Add a lightweight system tray menu and persistent JSON config file supporting pause/resume, configurable edge/corner hitbox sizes, an optional visual debug-overlay toggle to inspect active hitboxes, automatic fullscreen suppression, and clean exit with zero leftover system state.

## Capabilities

### New Capabilities
- `resize-halos`: Enlarged, DPI-aware outer edge and corner resize hitboxes with native cursor feedback and smooth frame-paced window resizing across Win32, WinUI 3, Electron/Chromium, and UWP (`ApplicationFrameWindow`) windows.
- `tray-control`: System tray lifecycle controls (pause/resume, hitbox size presets/config reload, visual debug halo toggle, auto-pause over fullscreen apps, and clean exit).

### Modified Capabilities
<!-- None — greenfield repository -->

## Impact

- **Greenfield codebase:** No `graphify-out/graph.json` or existing source modules exist yet; no upstream callers or existing code are impacted.
- **New files:** `Cargo.toml`, `src/main.rs`, `src/config.rs`, `src/geometry.rs`, `src/tracker.rs`, `src/halo.rs`, `src/resizer.rs`, `src/tray.rs`, and `build.rs` / application manifest (`DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`).
- **System / OS boundary:** Pure user-mode Win32 (`user32`, `gdi32`, `dwmapi`, `shell32`) with no elevated privileges required (elevated windows are safely skipped in v1 to preserve zero-UAC operation).

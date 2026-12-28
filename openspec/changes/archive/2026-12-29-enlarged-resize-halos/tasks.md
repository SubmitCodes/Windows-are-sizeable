# Tasks

## 1. Project Setup & Configuration

- [x] 1.1 Create `Cargo.toml` with the Microsoft `windows` crate and `serde`/`serde_json`, plus `build.rs` and Per-Monitor V2 DPI application manifest, and verify `cargo check` resolves dependencies cleanly
- [x] 1.2 Implement `src/config.rs` (`Config`, defaults, load/save under `%APPDATA%\Windows-are-sizeable\config.json`, clamping, presets) with unit tests and verify `cargo test config` passes

## 2. Geometry, DPI Scaling & Resize Math

- [x] 2.1 Implement `src/geometry.rs` (`Rect`, `Point`, `ResizeZone`, `FramePadding`, `HaloMetrics`, DPI scaling, corner-first hit-test classification, frame-padding translation, and anchor-pinned min-size clamping) with comprehensive unit tests and verify `cargo test geometry` passes

## 3. Win32 Layered Halo, Resizer & Window Tracker

- [x] 3.1 Implement `src/resizer.rs` (active drag session state, frame-paced `SetWindowPos(..., SWP_ASYNCWINDOWPOS)`, anchor-pin readback against `WM_GETMINMAXINFO`, and `Esc` cancel/restore) and verify `cargo check` succeeds
- [x] 3.2 Implement `src/halo.rs` (hollow `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` window, `UpdateLayeredWindow` premultiplied BGRA bitmap for both invisible `alpha = 1` and tinted debug mode, `WM_NCHITTEST` / `WM_SETCURSOR` / pointer capture lifecycle) and verify `cargo check` succeeds
- [x] 3.3 Implement `src/tracker.rs` (`SetWinEventHook` + `EnumWindows` window eligibility filter, `DWMWA_EXTENDED_FRAME_BOUNDS` + `DWMWA_CLOAKED` + UWP `ApplicationFrameWindow` handling, UIPI/elevated check, fullscreen detection, monitor edge clamping, and Z-order sync) and verify `cargo check` succeeds

## 4. System Tray, Entrypoint & Documentation

- [x] 4.1 Implement `src/tray.rs` (Win32 `Shell_NotifyIconW` icon, popup menu with Pause/Resume, Hitbox Size presets, Show Hitboxes debug toggle, Open/Reload Config, Exit) and `src/main.rs` (single-instance named mutex, Per-Monitor V2 DPI init, message loop, graceful shutdown) and verify `cargo build --release` succeeds
- [x] 4.2 Update `README.md` with build/run instructions, tray controls, and config reference and verify documented build/test commands pass

## 5. Integration & Verification

- [x] 5.1 Run full `cargo test`, `cargo clippy --all-targets`, and a live Windows 11 smoke test (`windows-are-sizeable.exe --smoke-test` or timed live launch verifying window discovery, halo creation, zero errors, and clean teardown) and verify all checks pass

## Workflow follow-up

- Archive the `enlarged-resize-halos` change after verification and run `graphify update .` to populate `graphify-out/graph.json`.
- Commit and push all changes to `origin/master`.

# Design

## Context

See `proposal.md` for motivation and `specs/` for behavioral requirements. This is a greenfield Rust desktop utility targeting Windows 11 (23H2/24H2+). No existing modules or `graphify-out/graph.json` exist yet; the module graph below is structured as a strict acyclic DAG (`config` / `geometry` → `resizer` / `halo` → `tracker` → `tray` / `main`) to prevent circular dependencies.

## Goals / Non-Goals

**Goals:**
- Replicate Linux Mint (Cinnamon/Muffin)'s generous `draggable-border-width` feel on Windows 11 with oversized corners and a working top-edge grab margin.
- Pure user-mode Win32 via Rust `windows` crate: zero DLL injection, zero registry edits, zero `WH_MOUSE_LL` global mouse hook overhead, zero UAC requirement.
- Native hardware-rate `WM_SETCURSOR` feedback and smooth frame-paced `SetWindowPos` dragging across Win32, WinUI 3, Electron/Chromium, and UWP (`ApplicationFrameWindow`).
- Clean separation between pure, unit-testable geometry/hit-test/resize-math (`src/geometry.rs`, `src/config.rs`) and thin Win32 integration modules (`src/halo.rs`, `src/resizer.rs`, `src/tracker.rs`, `src/tray.rs`).

**Non-Goals:**
- Modifier-key drag-from-anywhere (`Alt + Right-Drag`) — already solved well by AltSnap; keeping `WH_MOUSE_LL` out of v1 avoids anti-cheat friction and scope bloat.
- Manipulating elevated/admin windows via `uiAccess="true"` signing or UAC elevation in v1 (gracefully skipped instead).
- Replacing Windows Snap Layouts or drawing decorative permanent window borders.

## Decisions

### 1. Hollow Alpha-1 Layered Outer-Halo Catcher (`WS_EX_LAYERED`) vs. `WH_MOUSE_LL` or DLL Injection
- **Decision:** Create a per-tracked-window `WS_POPUP` layered window (`WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`, **without** `WS_EX_TRANSPARENT`) updated via `UpdateLayeredWindow` with `AC_SRC_ALPHA`. Pixels inside `DWMWA_EXTENDED_FRAME_BOUNDS` have `alpha = 0` (completely click-through); pixels in the outer halo ring have `alpha = 1` (visually imperceptible, receives native mouse hit-testing, `WM_SETCURSOR`, and `WM_LBUTTONDOWN`).
- **Alternatives considered:**
  - *Registry (`PaddedBorderWidth` / `BorderWidth`)*: Ignored by Win11 DWM/WinUI 3/Electron and distorts caption buttons.
  - *Pure `WH_MOUSE_LL`*: Cannot set persistent cross-thread cursors without mutating global cursors via `SetSystemCursor` (stuck-cursor risk on crash), adds global input latency, and draws anti-cheat scrutiny.
  - *Windhawk / `dwm.exe` DLL injection*: Blocked by kernel anti-cheats (Vanguard/EAC) and fragile across Windows 11 cumulative updates.

### 2. Z-Order Placement & Overlap Strategy
- **Decision:** Place each halo immediately above its target window (`hwndInsertAfter = GetWindow(target, GW_HWNDPREV)`, or `HWND_TOP` / `HWND_TOPMOST` if none above in the same band), and keep `WS_EX_NOACTIVATE` so clicking a halo never steals focus unexpectedly until resize begins (optional foregrounding of target on drag start). Clip each halo to the target's monitor work area / screen edge when flush against a monitor boundary, and hide halos automatically when a fullscreen window is active on that monitor.
- **Rationale:** Placing immediately *above* the target (with a strict `alpha = 0` interior hole matching `DWMWA_EXTENDED_FRAME_BOUNDS`) ensures the halo cleanly supersedes Windows 11's inconsistent 7 px side/bottom and 0 px top invisible borders with uniform edge + corner geometry, while remaining strictly *below* any overlapping higher window.
- **Sync cadence:** Driven by `SetWinEventHook` (`EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_LOCATIONCHANGE`, `EVENT_OBJECT_SHOW`, `EVENT_OBJECT_HIDE`, `EVENT_OBJECT_DESTROY`, `EVENT_OBJECT_CLOAKED`, `EVENT_OBJECT_UNCLOAKED`, `EVENT_SYSTEM_MINIMIZESTART`/`END`, `EVENT_OBJECT_REORDER`) plus a lightweight periodic reconciliation timer (~250 ms, idle-free when paused) to heal any missed Z-order transitions (e.g., when clicking inside a target window raises it above its halo).

### 3. Resize Execution: Frame-Paced `SetWindowPos` vs. `WM_SYSCOMMAND (SC_SIZE)`
- **Decision:** On `WM_LBUTTONDOWN`, the halo calls `SetCapture` and drives target resizing with `SetWindowPos(target, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS)`, coalesced to ~120 Hz (min 8 ms interval) during active drags and flushed on `WM_LBUTTONUP`.
- **Frame padding preservation:** Snapshot `pad = GetWindowRect(target) - DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` at drag start so computed visual bounds translate 1:1 back to raw `SetWindowPos` coordinates.
- **Anchor-edge pinning:** When dragging left or top edges, compare the resulting actual `GetWindowRect` (after clamping by target's `WM_GETMINMAXINFO`) to detect when the target refused to shrink further; lock `min_width` / `min_height` for that drag session so the right/bottom anchor stays stationary instead of sliding.
- **Alternative considered:** `PostMessage(target, WM_SYSCOMMAND, SC_SIZE | dir, 0)` fails on UWP `ApplicationFrameWindow` and behaves erratically across external process boundaries on frameless Electron windows.

### 4. Module Layout (Acyclic DAG)
- `src/config.rs` — Serializable JSON config (`edge_width_dip`, `corner_reach_dip`, `debug_visible`, `paused`, `excluded_processes`, `max_tracked_windows`, `drag_fps_cap`), load/save under `%APPDATA%\Windows-are-sizeable\config.json`.
- `src/geometry.rs` — Pure, OS-independent geometry types (`Rect`, `Point`, `ResizeZone`, `FramePadding`, `HaloMetrics`), DPI scaling, corner-first hit-test classification, resize math, and anchor-pinned min-size clamping (100% unit-tested with `cargo test`).
- `src/resizer.rs` — Active drag state machine, `SetWindowPos` frame-paced dispatch, `Esc` cancel/restore, anchor-pin readback.
- `src/halo.rs` — Layered `HWND` creation, `UpdateLayeredWindow` premultiplied BGRA bitmap generation (both invisible `alpha = 1` and tinted debug visualization mode), `WM_NCHITTEST` / `WM_SETCURSOR` / `WM_LBUTTONDOWN` / `WM_MOUSEMOVE` / `WM_LBUTTONUP` / `WM_KEYDOWN` (`VK_ESCAPE`) handling.
- `src/tracker.rs` — `SetWinEventHook` + `EnumWindows` window eligibility filtering (Win32, WinUI 3, Electron, UWP `ApplicationFrameWindow`), fullscreen detection, UIPI/elevation check, Z-order synchronization.
- `src/tray.rs` — Pure Win32 `Shell_NotifyIconW` tray icon + `CreatePopupMenu` (zero extra tray crate bloat; single message-only controller window).
- `src/main.rs` — Single-instance named mutex, Per-Monitor V2 DPI awareness, message loop, graceful shutdown (`WM_QUIT` / `Ctrl+C` cleanup).

## Risks / Trade-offs

- **[Risk] Clicking inside a target window raises `target` above its `halo` in Z-order** → **Mitigation:** `EVENT_SYSTEM_FOREGROUND` + `EVENT_OBJECT_REORDER` + 250 ms reconciliation timer re-places the halo immediately above `target` (`GW_HWNDPREV`) without activating the halo (`SWP_NOACTIVATE`).
- **[Risk] Two windows snapped side-by-side have overlapping outer halo over neighbor's edge** → **Mitigation:** Default `edge_width_dip = 10` (matching Cinnamon's default 10 px) with `corner_reach_dip = 28`; clamp halos to monitor bounds; offer instant tray presets (Compact 6 px / Mint Default 10 px / Generous 16 px) and per-app exclusions.
- **[Risk] Rapid `SetWindowPos` overwhelms Chromium/WinUI 3 render thread** → **Mitigation:** Use `SWP_ASYNCWINDOWPOS` + 8 ms (~120 Hz) coalescing throttle + final synchronous/clean settle on mouse-up.
- **[Risk] High memory if tracking dozens of hidden/cloaked windows** → **Mitigation:** Filter out cloaked (`DWMWA_CLOAKED != 0`), minimized, maximized, invisible, and non-`WS_THICKFRAME` windows, cap tracked halos (default top 20 visible resizable windows by Z-order), and allocate 32-bit DIB sections only when a window's size actually changes.
- **[Risk] Premultiplied alpha artifacts on `alpha = 1` ring** → **Mitigation:** Use pure `(A=1, R=0, G=0, B=0)` premultiplied BGRA pixels (`0x01000000`) in normal mode—mathematically zero color contribution (strictly valid premultiplied alpha `0 <= 1`), completely invisible on every display.

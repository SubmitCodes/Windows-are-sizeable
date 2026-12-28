# Windows-are-sizeable

Linux Mint–style enlarged edge and corner resize hitboxes for Windows 11, implemented in pure user-mode Rust (`windows` crate) with zero DLL injection, zero registry edits, and zero global mouse hooks.

## Why

Windows 11 draws a crisp 1 px visible border with 8 px rounded corners, and custom-chrome apps (Chrome, Edge, VS Code, Electron, WinUI 3) often expose a ~1 px top resize margin and tight corner zones right next to the Close `X` button.

**Windows-are-sizeable** replicates Cinnamon/Muffin's `draggable-border-width` in pure user-mode Win32:

- **Hollow layered outer halo (`WS_EX_LAYERED`, `alpha = 1/255`):** Positioned strictly outside each resizable window's visible bounds (`DWMWA_EXTENDED_FRAME_BOUNDS`). The interior hole (`alpha = 0`) stays 100% click-through so scrollbars, tabs, and the Close button are never intercepted.
- **Oversized corners & top edge:** Gives all four edges—including the top edge—a generous configurable outer margin (default `10 px` DIP) with oversized L-shaped corner zones (default `28 px` DIP) that prioritize diagonal corner resizing.
- **Native cursors & smooth resizing:** Uses native `WM_SETCURSOR` arrows without mutating system cursors, frame-paced `SetWindowPos(..., SWP_ASYNCWINDOWPOS)` resizing with DWM invisible-frame preservation, anchor-edge pinning (left/top drags stop cleanly at minimum size without sliding), and `Esc` to cancel/restore.
- **Safe & reversible:** Runs at standard user privilege (elevated windows are skipped safely), auto-pauses over fullscreen apps/games, and restores 100% stock Windows behavior the instant you exit.

## Building & Running

Requires Rust (`cargo`) and Visual Studio C++ Build Tools on Windows 10/11.

```powershell
# Run unit tests
cargo test

# Build optimized release binary (no console window)
cargo build --release

# Launch in the system tray
.\target\release\windows-are-sizeable.exe
```

### CLI flags

- `--debug-halos` — Starts with translucent colored hitboxes visible (cyan edges, amber corners) so you can inspect and tune your zones.
- `--smoke-test` — Runs a 1-second live window-discovery and halo-creation self-check, prints active halo count, and exits cleanly.

## System Tray Controls

Click or right-click the tray icon to:

- **Pause / Resume Resize Halos**
- **Hitbox Presets:**
  - *Compact* (`6 px` edge / `20 px` corner)
  - *Mint Default* (`10 px` edge / `28 px` corner)
  - *Generous* (`16 px` edge / `36 px` corner)
- **Show Hitboxes (Debug):** Toggles translucent colored overlay zones on/off live.
- **Open Config File / Reload Config:** Edit custom widths or process exclusions at `%APPDATA%\Windows-are-sizeable\config.json`.
- **Exit:** Destroys all halos and hooks immediately.

## Configuration (`%APPDATA%\Windows-are-sizeable\config.json`)

```json
{
  "edge_width_dip": 10,
  "corner_reach_dip": 28,
  "debug_visible": false,
  "paused": false,
  "excluded_processes": [],
  "max_tracked_windows": 20,
  "drag_fps_cap": 120
}
```

- `edge_width_dip` (`4`–`32`): Outer edge hitbox width at 100% DPI (automatically scaled per monitor).
- `corner_reach_dip` (`12`–`64`): Length of each corner's L-shaped grab zone along both adjacent edges at 100% DPI.
- `excluded_processes`: Case-insensitive executable names (e.g. `["game.exe"]`) to skip.
- `max_tracked_windows` (`1`–`64`): Cap on simultaneously tracked visible resizable windows.
- `drag_fps_cap` (`30`–`240`): Maximum `SetWindowPos` update cadence during live dragging.

## Architecture & Specs

See [`openspec/`](openspec/) for the full OpenSpec proposal, specifications, and technical design.

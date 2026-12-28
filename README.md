# Windows-are-sizeable

Linux Mint–style enlarged edge and corner resize hitboxes for Windows 11, implemented in pure user-mode Rust with zero DLL injection, zero registry edits, and zero global mouse hooks.

## How it works

Windows 11 clips visible windows to a crisp 1 px border (with 8 px rounded corners) and custom-chrome apps (Chrome, Edge, VS Code, Electron, WinUI 3) often expose a ~1 px top resize edge and narrow corner zones right next to the Close button.

**Windows-are-sizeable** wraps resizable windows in a hollow, visually invisible (`alpha = 1/255`) layered Win32 outer-halo ring positioned strictly outside `DWMWA_EXTENDED_FRAME_BOUNDS`:

- **Interior hole (`alpha = 0`):** 100% click-through to your app (never steals clicks from scrollbars, tabs, or the Close button).
- **Outer halo (`alpha = 1`):** Captures hover and left-click drags outside all 4 edges—including the top edge—with oversized L-shaped corner zones and native Windows resize cursors (`WM_SETCURSOR`).
- **Frame-paced resizing:** Drives smooth `SetWindowPos(..., SWP_ASYNCWINDOWPOS)` updates with DWM frame-padding preservation, anchor-edge pinning (no sliding past min-size), and `Esc` to cancel/restore.
- **Instant rollback:** Close the tray app and Windows immediately returns to 100% stock behavior.

## Status

Work in progress — see [`openspec/`](openspec/) for the specification, design, and task plan.

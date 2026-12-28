# Graph Report - Windows-are-sizeable  (2026-12-29)

## Corpus Check
- 14 files · ~9,597 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 5 file(s) not represented in the graph (top: (none) 4, .manifest 1)

## Summary
- 450 nodes · 748 edges · 21 communities (15 shown, 6 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 16 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `3e1e46d5`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- tracker.rs
- halo.rs
- tray.rs
- Config
- geometry.rs
- resizer.rs
- halo_wnd_proc
- config.yaml
- Config
- Requirement: Mixed-DPI, Multi-Monitor, and Window Eligibility
- Requirement: System Tray Controls and Lifecycle
- WindowTracker
- Windows-are-sizeable
- HWND
- enum_windows_proc
- cursor_for_zone
- open_config_file
- AGENTS.md
- AtomicBool
- Once
- windows-are-sizeable

## God Nodes (most connected - your core abstractions)
1. `Config` - 24 edges
2. `Rect` - 22 edges
3. `ResizeZone` - 22 edges
4. `WindowTracker` - 16 edges
5. `HaloWindow` - 14 edges
6. `halo_wnd_proc()` - 14 edges
7. `DragSession` - 13 edges
8. `classify_point()` - 13 edges
9. `observe_min_size_clamp()` - 12 edges
10. `Point` - 11 edges

## Surprising Connections (you probably didn't know these)
- `get_monitor_rect()` --calls--> `rect_from_win32()`  [INFERRED]
  src/tracker.rs → src/resizer.rs
- `halo_wnd_proc()` --calls--> `classify_point()`  [INFERRED]
  src/halo.rs → src/geometry.rs
- `EligibleWindow` --references--> `Rect`  [EXTRACTED]
  src/tracker.rs → src/geometry.rs
- `WindowTracker` --references--> `HaloWindow`  [EXTRACTED]
  src/tracker.rs → src/halo.rs
- `AppControllerState` --references--> `WindowTracker`  [EXTRACTED]
  src/tray.rs → src/tracker.rs

## Import Cycles
- None detected.

## Communities (21 total, 6 thin omitted)

### Community 0 - "tracker.rs"
Cohesion: 0.03
Nodes (4): IGNORED_CLASSES, MIN_ELIGIBLE_HEIGHT, MIN_ELIGIBLE_WIDTH, WM_APP_SYNC_WINDOWS

### Community 1 - "halo.rs"
Cohesion: 0.03
Nodes (6): ESC_POLL_INTERVAL_MS, ESC_POLL_TIMER_ID, PIXEL_DEBUG_CORNER, PIXEL_DEBUG_EDGE, PIXEL_INVISIBLE_CATCHER, WM_APP_DRAG_ENDED

### Community 2 - "tray.rs"
Cohesion: 0.03
Nodes (14): WM_APP_DRAG_STARTED, CMD_EXIT, CMD_OPEN_CONFIG, CMD_PRESET_COMPACT, CMD_PRESET_GENEROUS, CMD_PRESET_MINT, CMD_RELOAD_CONFIG, CMD_TOGGLE_DEBUG (+6 more)

### Community 3 - "Config"
Cohesion: 0.07
Nodes (17): defaults_match_mint_preset(), HitboxPreset, Compact, Generous, MintDefault, invalid_json_falls_back_to_defaults(), load_or_create_persists_and_roundtrips(), MAX_CORNER_REACH_DIP (+9 more)

### Community 4 - "geometry.rs"
Cohesion: 0.10
Nodes (29): ANCHOR_DRIFT_TOLERANCE_PX, classify_point(), compute_halo_rect(), compute_resized_visible_rect(), corner_l_zones_take_priority_over_edges(), dpi_scaling_rounds_accurately(), frame_padding_roundtrip_preserves_invisible_dwm_border(), FramePadding (+21 more)

### Community 5 - "resizer.rs"
Cohesion: 0.14
Nodes (5): Point, DragSession, get_raw_rect(), get_visible_rect(), rect_from_win32()

### Community 6 - "halo_wnd_proc"
Cohesion: 0.16
Nodes (12): cancel_active_drag(), current_cursor_point(), get_x_lparam(), get_y_lparam(), halo_wnd_proc(), HaloParams, HaloState, HaloWindow (+4 more)

### Community 7 - "config.yaml"
Cohesion: 0.09
Nodes (22): refresh-graphify, guidance, guidance, context, lifecycle, actions, triggers, operations (+14 more)

### Community 8 - "Config"
Cohesion: 0.08
Nodes (13): Config, main(), SingleInstanceGuard, add_tray_icon(), AppControllerState, create_tray_icon(), fill_tip(), remove_tray_icon() (+5 more)

### Community 9 - "Requirement: Mixed-DPI, Multi-Monitor, and Window Eligibility"
Cohesion: 0.12
Nodes (16): Purpose, Requirement: Enlarged Outer Edge and Corner Hitboxes, Requirement: Mixed-DPI, Multi-Monitor, and Window Eligibility, Requirement: Smooth Anchor-Pinned Window Resizing, Requirements, resize-halos Specification, Scenario: Canceling an active resize with Escape, Scenario: Clicking inside the window client area (+8 more)

### Community 10 - "Requirement: System Tray Controls and Lifecycle"
Cohesion: 0.18
Nodes (10): Purpose, Requirement: Persistent Configuration and Visual Debug Mode, Requirement: System Tray Controls and Lifecycle, Requirements, Scenario: Clean exit and instant rollback, Scenario: Enabling visual debug halo mode, Scenario: Missing or newly created config file, Scenario: Pausing and resuming halos from the tray (+2 more)

### Community 11 - "WindowTracker"
Cohesion: 0.22
Nodes (4): get_virtual_desktop_rect(), probe_process(), ProcessProbe, WindowTracker

### Community 12 - "Windows-are-sizeable"
Cohesion: 0.25
Nodes (7): Architecture & Specs, Building & Running, CLI flags, Configuration (`%APPDATA%\Windows-are-sizeable\config.json`), System Tray Controls, Why, Windows-are-sizeable

### Community 13 - "HWND"
Cohesion: 0.44
Nodes (5): is_fullscreen_rect(), EligibleWindow, get_class_name(), get_monitor_rect(), is_cloaked()

### Community 14 - "enum_windows_proc"
Cohesion: 0.33
Nodes (3): enum_windows_proc(), enumerate_top_level_windows(), win_event_proc()

## Knowledge Gaps
- **12 isolated node(s):** `Compact`, `MintDefault`, `Generous`, `windows-are-sizeable`, `Bottom` (+7 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 241 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **6 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Config` connect `Config` to `tracker.rs`, `tray.rs`, `Config`, `geometry.rs`, `WindowTracker`, `HWND`?**
  _High betweenness centrality (0.122) - this node is a cross-community bridge._
- **What connects `Compact`, `MintDefault`, `Generous` to the rest of the system?**
  _12 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `tracker.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.031746031746031744 - nodes in this community are weakly interconnected._
- **Why does `Rect` connect `geometry.rs` to `tracker.rs`, `halo.rs`, `halo_wnd_proc`, `WindowTracker`, `HWND`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Should `halo.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.03333333333333333 - nodes in this community are weakly interconnected._
- **Why does `ResizeZone` connect `geometry.rs` to `halo.rs`, `resizer.rs`, `cursor_for_zone`?**
  _High betweenness centrality (0.049) - this node is a cross-community bridge._
- **Should `tray.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.03333333333333333 - nodes in this community are weakly interconnected._
# Spec Delta: resize-halos

## Purpose

Provides enlarged, DPI-aware outer edge and corner resize hitboxes around resizable top-level Windows 11 windows with native resize cursors and smooth, anchor-pinned dragging without blocking interior window interaction.

## ADDED Requirements

### Requirement: Enlarged Outer Edge and Corner Hitboxes
The system SHALL provide an invisible interactive outer resize halo around each eligible visible resizable top-level window, extending outside all four visible edges—including the top edge—with oversized L-shaped corner zones that take priority over straight edge zones.

#### Scenario: Hovering outside a window edge
- **WHEN** the user moves the pointer into the configured outer edge margin outside an eligible window's visible bounds
- **THEN** the pointer MUST display the matching native resize cursor (horizontal on left/right edges, vertical on top/bottom edges) without activating or modifying the target window.

#### Scenario: Hovering near a window corner
- **WHEN** the user moves the pointer within the configured corner reach along either edge adjacent to a window corner
- **THEN** the pointer MUST display the matching diagonal resize cursor (`NW-SE` or `NE-SW`) and prioritize corner resizing over straight edge resizing.

#### Scenario: Clicking inside the window client area
- **WHEN** the user moves or clicks anywhere inside the target window's visible bounds
- **THEN** the halo MUST remain completely click-through so interior controls, scrollbars, tabs, and window caption buttons behave identically to stock Windows.

### Requirement: Smooth Anchor-Pinned Window Resizing
The system SHALL resize the target window smoothly when the user left-clicks and drags an edge or corner halo, preserving the target's DWM invisible frame offset and keeping the opposite anchor edge stationary when minimum size limits are reached.

#### Scenario: Dragging a bottom-right corner halo
- **WHEN** the user left-clicks and drags the bottom-right corner halo outward or inward
- **THEN** the target window's visible bottom-right edge MUST track the pointer smoothly without jumping by the invisible DWM shadow margin.

#### Scenario: Dragging a left or top edge past minimum window size
- **WHEN** the user drags the left or top halo inward past the target window's minimum tracking size
- **THEN** the target window MUST stop shrinking at its minimum size and its opposite right or bottom edge MUST remain pinned in place rather than sliding across the screen.

#### Scenario: Canceling an active resize with Escape
- **WHEN** the user presses the Escape key while actively dragging a resize halo
- **THEN** the resize MUST abort and the target window MUST restore to its pre-drag position and size.

### Requirement: Mixed-DPI, Multi-Monitor, and Window Eligibility
The system SHALL scale hitbox widths and corner reaches using each window's Per-Monitor DPI, track eligible resizable windows across Win32, WinUI 3, Electron/Chromium, and UWP host frames, and skip non-resizable, minimized, maximized, cloaked, fullscreen, and inaccessible elevated windows.

#### Scenario: Mixed-DPI monitors
- **WHEN** an eligible window sits on or moves to a monitor with a different DPI scaling factor
- **THEN** its outer halo thickness and corner reach MUST scale proportionally to that monitor's DPI so the physical hitbox feel remains consistent.

#### Scenario: Maximized, minimized, cloaked, or fullscreen windows
- **WHEN** a window becomes maximized, minimized, cloaked on another virtual desktop, or borderless/exclusive fullscreen
- **THEN** the system MUST hide or remove its resize halo immediately and MUST NOT intercept pointer input over fullscreen apps or games.

#### Scenario: Overlapping windows Z-order
- **WHEN** Window A overlaps Window B
- **THEN** Window B's halo MUST stay below Window A in Z-order so it never intercepts clicks meant for Window A.

#### Scenario: Elevated target windows at standard user privilege
- **WHEN** a visible window belongs to an elevated process inaccessible under UIPI
- **THEN** the system MUST skip or gracefully ignore that window without crashing, hanging, or prompting for UAC.

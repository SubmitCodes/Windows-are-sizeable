# Spec Delta: tray-control

## Purpose

Provides lightweight system tray controls, persistent configuration, an optional hitbox visualization toggle, and instant clean-exit rollback for the resize-halo utility.

## ADDED Requirements

### Requirement: System Tray Controls and Lifecycle
The system SHALL run as a single-instance background utility with a Windows notification area (system tray) icon exposing pause/resume, hitbox size presets, debug halo visualization toggle, config file open/reload, and exit controls.

#### Scenario: Pausing and resuming halos from the tray
- **WHEN** the user selects Pause from the system tray menu
- **THEN** all active resize halos MUST hide immediately and stop intercepting mouse input until the user selects Resume.

#### Scenario: Clean exit and instant rollback
- **WHEN** the user selects Exit from the system tray menu or terminates the process
- **THEN** all resize halo windows and WinEvent hooks MUST be destroyed immediately, leaving zero registry changes, zero lingering overlays, and stock Windows cursor behavior.

#### Scenario: Single-instance enforcement
- **WHEN** the user launches a second copy of the application while an instance is already running
- **THEN** the second launch MUST exit cleanly without spawning duplicate overlays or duplicate tray icons.

### Requirement: Persistent Configuration and Visual Debug Mode
The system SHALL load hitbox geometry and exclusion preferences from a user-editable JSON configuration file with safe defaults, and SHALL support toggling a translucent visual overlay mode to inspect active edge and corner hitboxes.

#### Scenario: Missing or newly created config file
- **WHEN** the application starts and no configuration file exists
- **THEN** it MUST write a default configuration file with sensible edge width, corner reach, and exclusion defaults and operate normally.

#### Scenario: Enabling visual debug halo mode
- **WHEN** the user enables "Show Hitboxes (Debug)" from the system tray menu
- **THEN** the outer edge and corner resize zones MUST become visibly tinted (distinguishing edges from corners) while remaining interactive, and disabling the toggle MUST return them to visually invisible (`alpha = 1`) mode.

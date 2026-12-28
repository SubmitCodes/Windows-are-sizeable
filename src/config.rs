use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MIN_EDGE_WIDTH_DIP: i32 = 4;
pub const MAX_EDGE_WIDTH_DIP: i32 = 32;
pub const MIN_CORNER_REACH_DIP: i32 = 12;
pub const MAX_CORNER_REACH_DIP: i32 = 64;
pub const MIN_TRACKED_WINDOWS: usize = 1;
pub const MAX_TRACKED_WINDOWS: usize = 64;
pub const MIN_DRAG_FPS_CAP: u32 = 30;
pub const MAX_DRAG_FPS_CAP: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitboxPreset {
    Compact,
    MintDefault,
    Generous,
}

impl HitboxPreset {
    pub fn dimensions(self) -> (i32, i32) {
        match self {
            HitboxPreset::Compact => (6, 20),
            HitboxPreset::MintDefault => (10, 28),
            HitboxPreset::Generous => (16, 36),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Outer edge resize hitbox width in 96-DPI pixels (DIPs).
    pub edge_width_dip: i32,
    /// Corner L-zone reach along each adjacent edge in 96-DPI pixels (DIPs).
    pub corner_reach_dip: i32,
    /// When true, renders translucent colored halos to visualize edges & corners.
    pub debug_visible: bool,
    /// When true, all resize halos are temporarily hidden and inactive (runtime-only, resets on launch).
    #[serde(skip)]
    pub paused: bool,
    /// Process executable names (case-insensitive, e.g. "valorant.exe") to skip.
    pub excluded_processes: Vec<String>,
    /// Maximum number of top-level visible resizable windows tracked simultaneously.
    pub max_tracked_windows: usize,
    /// Maximum SetWindowPos update rate during an active resize drag.
    pub drag_fps_cap: u32,
}

impl Default for Config {
    fn default() -> Self {
        let (edge_width_dip, corner_reach_dip) = HitboxPreset::MintDefault.dimensions();
        Self {
            edge_width_dip,
            corner_reach_dip,
            debug_visible: false,
            paused: false,
            excluded_processes: Vec::new(),
            max_tracked_windows: 20,
            drag_fps_cap: 120,
        }
    }
}

impl Config {
    /// Clamp all numeric settings into safe, usable ranges.
    pub fn sanitized(mut self) -> Self {
        self.edge_width_dip = self
            .edge_width_dip
            .clamp(MIN_EDGE_WIDTH_DIP, MAX_EDGE_WIDTH_DIP);
        self.corner_reach_dip = self
            .corner_reach_dip
            .clamp(MIN_CORNER_REACH_DIP, MAX_CORNER_REACH_DIP)
            .max(self.edge_width_dip);
        self.max_tracked_windows = self
            .max_tracked_windows
            .clamp(MIN_TRACKED_WINDOWS, MAX_TRACKED_WINDOWS);
        self.drag_fps_cap = self
            .drag_fps_cap
            .clamp(MIN_DRAG_FPS_CAP, MAX_DRAG_FPS_CAP);
        self.excluded_processes = self
            .excluded_processes
            .into_iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        self
    }

    pub fn apply_preset(&mut self, preset: HitboxPreset) {
        let (edge, corner) = preset.dimensions();
        self.edge_width_dip = edge;
        self.corner_reach_dip = corner;
    }

    pub fn active_preset(&self) -> Option<HitboxPreset> {
        [
            HitboxPreset::Compact,
            HitboxPreset::MintDefault,
            HitboxPreset::Generous,
        ]
        .into_iter()
        .find(|&preset| (self.edge_width_dip, self.corner_reach_dip) == preset.dimensions())
    }

    pub fn is_process_excluded(&self, exe_name: &str) -> bool {
        let lower = exe_name.to_ascii_lowercase();
        self.excluded_processes.iter().any(|p| p == &lower)
    }

    pub fn min_drag_interval_ms(&self) -> u64 {
        (1000 / self.drag_fps_cap.max(1) as u64).max(1)
    }

    /// Default configuration file location: `%APPDATA%\Windows-are-sizeable\config.json`.
    pub fn default_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata)
                .join("Windows-are-sizeable")
                .join("config.json")
        } else {
            PathBuf::from("windows-are-sizeable.config.json")
        }
    }

    /// Load configuration from `path`, creating it with defaults if missing.
    /// Invalid JSON falls back to sanitized defaults without failing startup.
    pub fn load_or_create(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<Config>(&raw) {
                Ok(cfg) => cfg.sanitized(),
                Err(_) => Self::default(),
            },
            Err(_) => {
                let cfg = Self::default();
                let _ = cfg.save(path);
                cfg
            }
        }
    }

    /// Persist configuration as pretty-printed JSON.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("was_test_{label}_{nanos}"))
            .join("config.json")
    }

    #[test]
    fn defaults_match_mint_preset() {
        let cfg = Config::default();
        assert_eq!(cfg.edge_width_dip, 10);
        assert_eq!(cfg.corner_reach_dip, 28);
        assert_eq!(cfg.active_preset(), Some(HitboxPreset::MintDefault));
        assert!(!cfg.debug_visible);
        assert!(!cfg.paused);
    }

    #[test]
    fn sanitize_clamps_out_of_range_values() {
        let cfg = Config {
            edge_width_dip: 100,
            corner_reach_dip: 2,
            debug_visible: true,
            paused: false,
            excluded_processes: vec!["  Game.EXE ".into(), "".into()],
            max_tracked_windows: 999,
            drag_fps_cap: 5,
        }
        .sanitized();

        assert_eq!(cfg.edge_width_dip, MAX_EDGE_WIDTH_DIP);
        assert_eq!(cfg.corner_reach_dip, MAX_EDGE_WIDTH_DIP);
        assert_eq!(cfg.max_tracked_windows, MAX_TRACKED_WINDOWS);
        assert_eq!(cfg.drag_fps_cap, MIN_DRAG_FPS_CAP);
        assert_eq!(cfg.excluded_processes, vec!["game.exe"]);
        assert!(cfg.is_process_excluded("GAME.EXE"));
    }

    #[test]
    fn load_or_create_persists_and_roundtrips() {
        let path = unique_temp_path("roundtrip");
        assert!(!path.exists());

        let created = Config::load_or_create(&path);
        assert_eq!(created, Config::default());
        assert!(path.exists());

        let mut modified = created;
        modified.apply_preset(HitboxPreset::Generous);
        modified.debug_visible = true;
        modified.save(&path).unwrap();

        let reloaded = Config::load_or_create(&path);
        assert_eq!(reloaded.edge_width_dip, 16);
        assert_eq!(reloaded.corner_reach_dip, 36);
        assert!(reloaded.debug_visible);
        assert_eq!(reloaded.active_preset(), Some(HitboxPreset::Generous));

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn invalid_json_falls_back_to_defaults() {
        let path = unique_temp_path("invalid");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ not valid json").unwrap();

        let loaded = Config::load_or_create(&path);
        assert_eq!(loaded, Config::default());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}

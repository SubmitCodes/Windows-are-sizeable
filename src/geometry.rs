use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub const fn contains(self, pt: Point) -> bool {
        pt.x >= self.left && pt.x < self.right && pt.y >= self.top && pt.y < self.bottom
    }

    pub fn clamp_to(self, bounds: Rect) -> Rect {
        let left = self.left.clamp(bounds.left, bounds.right);
        let top = self.top.clamp(bounds.top, bounds.bottom);
        let right = self.right.clamp(left, bounds.right);
        let bottom = self.bottom.clamp(top, bounds.bottom);
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Difference between raw Win32 `GetWindowRect` and visible `DWMWA_EXTENDED_FRAME_BOUNDS`.
/// On Windows 11 this is typically ~7px on left/right/bottom and 0px on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FramePadding {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl FramePadding {
    pub const fn from_rects(raw: Rect, visible: Rect) -> Self {
        Self {
            left: visible.left - raw.left,
            top: visible.top - raw.top,
            right: raw.right - visible.right,
            bottom: raw.bottom - visible.bottom,
        }
    }

    /// Translate a desired visible rectangle back into raw `SetWindowPos` bounds.
    pub const fn to_raw_rect(self, visible: Rect) -> Rect {
        Rect {
            left: visible.left - self.left,
            top: visible.top - self.top,
            right: visible.right + self.right,
            bottom: visible.bottom + self.bottom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HaloMetrics {
    pub edge_px: i32,
    pub corner_px: i32,
}

impl HaloMetrics {
    pub fn from_config(cfg: &Config, dpi: u32) -> Self {
        let edge_px = scale_dip(cfg.edge_width_dip, dpi);
        let corner_px = scale_dip(cfg.corner_reach_dip, dpi).max(edge_px);
        Self { edge_px, corner_px }
    }
}

/// Convert 96-DPI pixels (DIPs) to physical pixels at `dpi`, rounded to nearest pixel.
pub fn scale_dip(dip: i32, dpi: u32) -> i32 {
    let dpi = dpi.max(96) as i32;
    ((dip * dpi) + 48) / 96
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeZone {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Left,
    Right,
    Top,
    Bottom,
}

impl ResizeZone {
    pub const fn is_corner(self) -> bool {
        matches!(
            self,
            ResizeZone::TopLeft
                | ResizeZone::TopRight
                | ResizeZone::BottomLeft
                | ResizeZone::BottomRight
        )
    }

    pub const fn affects_left(self) -> bool {
        matches!(
            self,
            ResizeZone::Left | ResizeZone::TopLeft | ResizeZone::BottomLeft
        )
    }

    pub const fn affects_right(self) -> bool {
        matches!(
            self,
            ResizeZone::Right | ResizeZone::TopRight | ResizeZone::BottomRight
        )
    }

    pub const fn affects_top(self) -> bool {
        matches!(
            self,
            ResizeZone::Top | ResizeZone::TopLeft | ResizeZone::TopRight
        )
    }

    pub const fn affects_bottom(self) -> bool {
        matches!(
            self,
            ResizeZone::Bottom | ResizeZone::BottomLeft | ResizeZone::BottomRight
        )
    }
}

/// Expand `visible` outward by `edge_px` on all four sides, optionally clamping to desktop bounds.
pub fn compute_halo_rect(visible: Rect, edge_px: i32, clamp_bounds: Option<Rect>) -> Rect {
    let expanded = Rect {
        left: visible.left - edge_px,
        top: visible.top - edge_px,
        right: visible.right + edge_px,
        bottom: visible.bottom + edge_px,
    };
    match clamp_bounds {
        Some(bounds) => expanded.clamp_to(bounds),
        None => expanded,
    }
}

/// Classify a screen-space point inside a window's outer halo.
///
/// Returns `None` if `pt` is outside `halo` or inside `visible` (the interior hole must stay
/// 100% click-through). Corner L-zones are checked before straight edges so corner grabbing
/// feels generous and predictable.
pub fn classify_point(
    pt: Point,
    visible: Rect,
    halo: Rect,
    corner_px: i32,
) -> Option<ResizeZone> {
    if !halo.contains(pt) || visible.contains(pt) {
        return None;
    }

    // Cap corner reach to 1/3 of each window dimension so small windows keep straight edges.
    let cx = corner_px.min((visible.width() / 3).max(1));
    let cy = corner_px.min((visible.height() / 3).max(1));

    let near_left = pt.x < visible.left + cx;
    let near_right = pt.x >= visible.right - cx;
    let near_top = pt.y < visible.top + cy;
    let near_bottom = pt.y >= visible.bottom - cy;

    if near_left && near_top {
        return Some(ResizeZone::TopLeft);
    }
    if near_right && near_top {
        return Some(ResizeZone::TopRight);
    }
    if near_left && near_bottom {
        return Some(ResizeZone::BottomLeft);
    }
    if near_right && near_bottom {
        return Some(ResizeZone::BottomRight);
    }

    if pt.x < visible.left {
        Some(ResizeZone::Left)
    } else if pt.x >= visible.right {
        Some(ResizeZone::Right)
    } else if pt.y < visible.top {
        Some(ResizeZone::Top)
    } else {
        Some(ResizeZone::Bottom)
    }
}

/// Compute the target visible rectangle during a drag while strictly pinning the opposite anchor
/// edges when shrinking to `min_width` / `min_height`.
pub fn compute_resized_visible_rect(
    start_visible: Rect,
    zone: ResizeZone,
    delta_x: i32,
    delta_y: i32,
    min_width: i32,
    min_height: i32,
) -> Rect {
    let min_w = min_width.max(1);
    let min_h = min_height.max(1);

    let mut next = start_visible;

    if zone.affects_left() {
        next.left = (start_visible.left + delta_x).min(start_visible.right - min_w);
    }
    if zone.affects_right() {
        next.right = (start_visible.right + delta_x).max(start_visible.left + min_w);
    }
    if zone.affects_top() {
        next.top = (start_visible.top + delta_y).min(start_visible.bottom - min_h);
    }
    if zone.affects_bottom() {
        next.bottom = (start_visible.bottom + delta_y).max(start_visible.top + min_h);
    }

    next
}

/// Observe whether the target window clamped our requested size via `WM_GETMINMAXINFO`.
/// Returns updated `(min_width, min_height)` so subsequent drag frames pin the anchor edge.
pub fn observe_min_size_clamp(
    requested_visible: Rect,
    actual_visible: Rect,
    zone: ResizeZone,
    current_min_w: i32,
    current_min_h: i32,
) -> (i32, i32) {
    let mut min_w = current_min_w;
    let mut min_h = current_min_h;

    if (zone.affects_left() || zone.affects_right())
        && actual_visible.width() > requested_visible.width()
    {
        min_w = min_w.max(actual_visible.width());
    }
    if (zone.affects_top() || zone.affects_bottom())
        && actual_visible.height() > requested_visible.height()
    {
        min_h = min_h.max(actual_visible.height());
    }

    (min_w, min_h)
}

/// True if `visible` covers the entire monitor bounds (exclusive or borderless fullscreen).
pub const fn is_fullscreen_rect(visible: Rect, monitor_rect: Rect) -> bool {
    !monitor_rect.is_empty()
        && visible.left <= monitor_rect.left
        && visible.top <= monitor_rect.top
        && visible.right >= monitor_rect.right
        && visible.bottom >= monitor_rect.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_scaling_rounds_accurately() {
        assert_eq!(scale_dip(10, 96), 10);
        assert_eq!(scale_dip(10, 120), 13); // 12.5 -> 13
        assert_eq!(scale_dip(10, 144), 15); // 150%
        assert_eq!(scale_dip(10, 192), 20); // 200%
        assert_eq!(scale_dip(28, 144), 42);
    }

    #[test]
    fn interior_is_always_click_through() {
        let visible = Rect::new(100, 100, 500, 400);
        let halo = compute_halo_rect(visible, 10, None);
        assert_eq!(halo, Rect::new(90, 90, 510, 410));

        // Interior corners & center must return None
        assert_eq!(classify_point(Point { x: 100, y: 100 }, visible, halo, 28), None);
        assert_eq!(classify_point(Point { x: 499, y: 100 }, visible, halo, 28), None);
        assert_eq!(classify_point(Point { x: 300, y: 250 }, visible, halo, 28), None);
        // Outside halo returns None
        assert_eq!(classify_point(Point { x: 89, y: 200 }, visible, halo, 28), None);
    }

    #[test]
    fn corner_l_zones_take_priority_over_edges() {
        let visible = Rect::new(100, 100, 600, 500);
        let halo = compute_halo_rect(visible, 12, None);

        // Outer top-left diagonal square
        assert_eq!(
            classify_point(Point { x: 92, y: 92 }, visible, halo, 28),
            Some(ResizeZone::TopLeft)
        );
        // Top strip within 28px of left edge -> still TopLeft!
        assert_eq!(
            classify_point(Point { x: 120, y: 95 }, visible, halo, 28),
            Some(ResizeZone::TopLeft)
        );
        // Left strip within 28px of top edge -> still TopLeft!
        assert_eq!(
            classify_point(Point { x: 95, y: 120 }, visible, halo, 28),
            Some(ResizeZone::TopLeft)
        );
        // Past 28px along top edge -> straight Top!
        assert_eq!(
            classify_point(Point { x: 130, y: 95 }, visible, halo, 28),
            Some(ResizeZone::Top)
        );
        // Top-right corner outer strip above Close button -> TopRight!
        assert_eq!(
            classify_point(Point { x: 585, y: 94 }, visible, halo, 28),
            Some(ResizeZone::TopRight)
        );
        // Bottom-left and bottom-right corners
        assert_eq!(
            classify_point(Point { x: 94, y: 485 }, visible, halo, 28),
            Some(ResizeZone::BottomLeft)
        );
        assert_eq!(
            classify_point(Point { x: 605, y: 505 }, visible, halo, 28),
            Some(ResizeZone::BottomRight)
        );
        // Straight edges
        assert_eq!(
            classify_point(Point { x: 94, y: 300 }, visible, halo, 28),
            Some(ResizeZone::Left)
        );
        assert_eq!(
            classify_point(Point { x: 605, y: 300 }, visible, halo, 28),
            Some(ResizeZone::Right)
        );
        assert_eq!(
            classify_point(Point { x: 350, y: 505 }, visible, halo, 28),
            Some(ResizeZone::Bottom)
        );
    }

    #[test]
    fn small_window_preserves_straight_edge_zones() {
        let visible = Rect::new(100, 100, 160, 160); // 60x60
        let halo = compute_halo_rect(visible, 10, None);
        // Corner reach capped to 60/3 = 20px, leaving center [120..140) as straight Top
        assert_eq!(
            classify_point(Point { x: 130, y: 95 }, visible, halo, 40),
            Some(ResizeZone::Top)
        );
        assert_eq!(
            classify_point(Point { x: 110, y: 95 }, visible, halo, 40),
            Some(ResizeZone::TopLeft)
        );
    }

    #[test]
    fn frame_padding_roundtrip_preserves_invisible_dwm_border() {
        let raw = Rect::new(93, 100, 907, 707);
        let visible = Rect::new(100, 100, 900, 700);
        let pad = FramePadding::from_rects(raw, visible);
        assert_eq!(pad, FramePadding { left: 7, top: 0, right: 7, bottom: 7 });
        assert_eq!(pad.to_raw_rect(visible), raw);

        let grown = Rect::new(100, 80, 950, 750);
        assert_eq!(pad.to_raw_rect(grown), Rect::new(93, 80, 957, 757));
    }

    #[test]
    fn left_and_top_drag_pins_opposite_anchor_at_min_size() {
        let start = Rect::new(200, 150, 600, 550); // 400x400
        // Drag TopLeft way down-right (+500, +500), past 250x200 minimum
        let resized = compute_resized_visible_rect(
            start,
            ResizeZone::TopLeft,
            500,
            500,
            250,
            200,
        );
        assert_eq!(resized.right, 600);
        assert_eq!(resized.bottom, 550);
        assert_eq!(resized.width(), 250);
        assert_eq!(resized.height(), 200);
        assert_eq!(resized.left, 350);
        assert_eq!(resized.top, 350);
    }

    #[test]
    fn observe_min_size_clamp_learns_app_minimum() {
        let requested = Rect::new(400, 200, 600, 500); // 200x300
        let actual = Rect::new(400, 200, 720, 500); // OS clamped width to 320
        let (min_w, min_h) = observe_min_size_clamp(
            requested,
            actual,
            ResizeZone::Left,
            80,
            60,
        );
        assert_eq!(min_w, 320);
        assert_eq!(min_h, 60);
    }

    #[test]
    fn fullscreen_detection_matches_monitor_bounds() {
        let mon = Rect::new(0, 0, 1920, 1080);
        assert!(is_fullscreen_rect(Rect::new(0, 0, 1920, 1080), mon));
        assert!(is_fullscreen_rect(Rect::new(-1, 0, 1921, 1080), mon));
        assert!(!is_fullscreen_rect(Rect::new(0, 0, 1920, 1040), mon)); // work area (taskbar visible)
    }

    #[test]
    fn halo_clamps_to_virtual_desktop_bounds() {
        let visible = Rect::new(0, 0, 800, 600);
        let desktop = Rect::new(0, 0, 1920, 1080);
        let halo = compute_halo_rect(visible, 12, Some(desktop));
        assert_eq!(halo, Rect::new(0, 0, 812, 612));
    }
}

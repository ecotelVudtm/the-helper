use crate::bot::PlacementZone;
use crate::geometry::{MonitorInfo, VirtualPoint};

pub const TOP_DOCK_ENTER_DIP: f32 = 34.0;
pub const TOP_DOCK_EXIT_DIP: f32 = 58.0;
pub const CORNER_ENTER_DIP: f32 = 42.0;
pub const CORNER_EXIT_DIP: f32 = 68.0;

/// Resolves the monitor containing `point`, or the nearest connected monitor, falling back to primary.
pub fn resolve_monitor(point: VirtualPoint, monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    if monitors.is_empty() {
        return None;
    }
    if let Some(exact) = monitors.iter().find(|m| m.bounds.contains(point)) {
        return Some(exact);
    }
    monitors
        .iter()
        .min_by_key(|m| m.bounds.distance_sq_to(point))
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first())
}

/// Clamps window top-left position inside the target monitor's `work_area` (supports flush docking & corners).
pub fn clamp_window_to_monitor(
    pos: VirtualPoint,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
) -> VirtualPoint {
    let min_x = monitor.work_area.left;
    let min_y = monitor.work_area.top;
    let max_x = (monitor.work_area.right - size_px.0).max(min_x);
    let max_y = (monitor.work_area.bottom - size_px.1).max(min_y);

    VirtualPoint::new(pos.x.clamp(min_x, max_x), pos.y.clamp(min_y, max_y))
}

/// Determines whether the bot is near the top edge or a bottom corner of `monitor` using hysteresis.
pub fn detect_placement_zone(
    pos: VirtualPoint,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
    current: PlacementZone,
) -> PlacementZone {
    let scale = monitor.scale_factor();
    let dist_top = (pos.y - monitor.work_area.top) as f32;
    let dist_bottom = (monitor.work_area.bottom - (pos.y + size_px.1)) as f32;
    let dist_left = (pos.x - monitor.work_area.left) as f32;
    let dist_right = (monitor.work_area.right - (pos.x + size_px.0)) as f32;

    let enter_top = TOP_DOCK_ENTER_DIP * scale;
    let exit_top = TOP_DOCK_EXIT_DIP * scale;
    let enter_corner = CORNER_ENTER_DIP * scale;
    let exit_corner = CORNER_EXIT_DIP * scale;

    match current {
        PlacementZone::TopDock if dist_top <= exit_top => PlacementZone::TopDock,
        PlacementZone::BottomLeftCorner
            if dist_bottom <= exit_corner && dist_left <= exit_corner =>
        {
            PlacementZone::BottomLeftCorner
        }
        PlacementZone::BottomRightCorner
            if dist_bottom <= exit_corner && dist_right <= exit_corner =>
        {
            PlacementZone::BottomRightCorner
        }
        _ => {
            if dist_top <= enter_top {
                PlacementZone::TopDock
            } else if dist_bottom <= enter_corner && dist_left <= enter_corner {
                PlacementZone::BottomLeftCorner
            } else if dist_bottom <= enter_corner && dist_right <= enter_corner {
                PlacementZone::BottomRightCorner
            } else {
                PlacementZone::Floating
            }
        }
    }
}

/// Snaps a top-docked Dynamic Island pill to the top of `monitor`, centered horizontally around `anchor_cx`.
pub fn snap_top_pill_position(
    anchor_cx: i32,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
) -> VirtualPoint {
    let desired = VirtualPoint::new(anchor_cx - size_px.0 / 2, monitor.work_area.top);
    clamp_window_to_monitor(desired, size_px, monitor)
}

/// Snaps a corner-tucked water bubble flush into the active bottom corner of `monitor`.
pub fn snap_corner_position(
    zone: PlacementZone,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
) -> VirtualPoint {
    let desired = match zone {
        PlacementZone::BottomRightCorner => {
            VirtualPoint::new(monitor.work_area.right - size_px.0, monitor.work_area.bottom - size_px.1)
        }
        _ => VirtualPoint::new(monitor.work_area.left, monitor.work_area.bottom - size_px.1),
    };
    clamp_window_to_monitor(desired, size_px, monitor)
}

/// Positions a window centered at `anchor_center`, top-anchored when `TopDock`, or corner-flush when tucked.
pub fn position_for_anchor(
    anchor_center: VirtualPoint,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
    zone: PlacementZone,
) -> VirtualPoint {
    match zone {
        PlacementZone::TopDock => {
            let desired = VirtualPoint::new(anchor_center.x - size_px.0 / 2, monitor.work_area.top);
            clamp_window_to_monitor(desired, size_px, monitor)
        }
        PlacementZone::BottomLeftCorner | PlacementZone::BottomRightCorner => {
            snap_corner_position(zone, size_px, monitor)
        }
        PlacementZone::Floating => {
            let desired =
                VirtualPoint::new(anchor_center.x - size_px.0 / 2, anchor_center.y - size_px.1 / 2);
            clamp_window_to_monitor(desired, size_px, monitor)
        }
    }
}

/// Comfortable initial floating position on the top-right area of the given monitor.
pub fn default_droplet_position(monitor: &MonitorInfo, droplet_px: i32) -> VirtualPoint {
    let margin = (28.0 * monitor.scale_factor()).round() as i32;
    let x = monitor.work_area.right - droplet_px - margin;
    let y = monitor.work_area.top + margin + 40;
    clamp_window_to_monitor(VirtualPoint::new(x, y), (droplet_px, droplet_px), monitor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::VirtualRect;

    fn sample_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo {
                id: 1,
                bounds: VirtualRect::new(0, 0, 1920, 1080),
                work_area: VirtualRect::new(0, 0, 1920, 1040),
                dpi: 96,
                refresh_hz: 144.0,
                is_primary: true,
            },
            MonitorInfo {
                id: 2,
                bounds: VirtualRect::new(-1920, 0, 0, 1080),
                work_area: VirtualRect::new(-1920, 0, 0, 1040),
                dpi: 120,
                refresh_hz: 60.0,
                is_primary: false,
            },
        ]
    }

    #[test]
    fn clamps_negative_left_monitor_coordinates() {
        let monitors = sample_monitors();
        let left_mon = &monitors[1];
        let clamped = clamp_window_to_monitor(VirtualPoint::new(-2500, -50), (100, 100), left_mon);
        assert!(clamped.x >= left_mon.work_area.left);
        assert!(clamped.y >= left_mon.work_area.top);
        assert!(clamped.x < 0);
    }

    #[test]
    fn falls_back_to_nearest_monitor_when_secondary_unplugged() {
        let primary_only = vec![sample_monitors()[0].clone()];
        let saved_on_left = VirtualPoint::new(-500, 120);
        let resolved = resolve_monitor(saved_on_left, &primary_only).expect("primary exists");
        assert_eq!(resolved.id, 1);
        let clamped = clamp_window_to_monitor(saved_on_left, (72, 72), resolved);
        assert!(clamped.x >= resolved.work_area.left);
    }

    #[test]
    fn top_dock_hysteresis_and_anchor_centering() {
        let mon = &sample_monitors()[0];
        let orb = (112, 112);
        let z1 =
            detect_placement_zone(VirtualPoint::new(800, 20), orb, mon, PlacementZone::Floating);
        assert_eq!(z1, PlacementZone::TopDock);

        // Staying at y=45 remains docked due to hysteresis (exit > 58)
        let z2 = detect_placement_zone(VirtualPoint::new(800, 45), orb, mon, z1);
        assert_eq!(z2, PlacementZone::TopDock);

        // Pulling below 58 exits back to Floating
        let z3 = detect_placement_zone(VirtualPoint::new(800, 70), orb, mon, z2);
        assert_eq!(z3, PlacementZone::Floating);

        let snapped = snap_top_pill_position(960, (244, 56), mon);
        assert_eq!(snapped.x, 960 - 122);
        assert_eq!(snapped.y, 0);
    }

    #[test]
    fn bottom_corners_detect_with_hysteresis_and_snap_flush() {
        let mon = &sample_monitors()[0];
        let orb = (112, 112);

        // Bottom-left enter (dist_left=15 <= 42, dist_bottom=20 <= 42)
        let bl = detect_placement_zone(
            VirtualPoint::new(15, mon.work_area.bottom - orb.1 - 20),
            orb,
            mon,
            PlacementZone::Floating,
        );
        assert_eq!(bl, PlacementZone::BottomLeftCorner);

        // Stays tucked at 55px due to exit threshold (68px)
        let bl_hold = detect_placement_zone(
            VirtualPoint::new(55, mon.work_area.bottom - orb.1 - 55),
            orb,
            mon,
            bl,
        );
        assert_eq!(bl_hold, PlacementZone::BottomLeftCorner);

        // Exits past 68px
        let bl_exit = detect_placement_zone(
            VirtualPoint::new(90, mon.work_area.bottom - orb.1 - 90),
            orb,
            mon,
            bl_hold,
        );
        assert_eq!(bl_exit, PlacementZone::Floating);

        // Bottom-right enter & flush snap
        let br = detect_placement_zone(
            VirtualPoint::new(
                mon.work_area.right - orb.0 - 18,
                mon.work_area.bottom - orb.1 - 25,
            ),
            orb,
            mon,
            PlacementZone::Floating,
        );
        assert_eq!(br, PlacementZone::BottomRightCorner);

        let corner_sz = (72, 72);
        assert_eq!(
            snap_corner_position(PlacementZone::BottomLeftCorner, corner_sz, mon),
            VirtualPoint::new(0, 1040 - 72)
        );
        assert_eq!(
            snap_corner_position(PlacementZone::BottomRightCorner, corner_sz, mon),
            VirtualPoint::new(1920 - 72, 1040 - 72)
        );
    }
}

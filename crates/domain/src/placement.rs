use crate::bot::PlacementZone;
use crate::geometry::{MonitorInfo, VirtualPoint};

pub const TOP_DOCK_ENTER_DIP: f32 = 34.0;
pub const TOP_DOCK_EXIT_DIP: f32 = 58.0;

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

/// Clamps window top-left position inside the target monitor's `work_area` (supports negative coordinates).
pub fn clamp_window_to_monitor(
    pos: VirtualPoint,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
) -> VirtualPoint {
    let margin = ((4.0 * monitor.scale_factor()).round() as i32).max(2);
    let min_x = monitor.work_area.left + margin;
    let min_y = monitor.work_area.top + margin;
    let max_x = (monitor.work_area.right - size_px.0 - margin).max(min_x);
    let max_y = (monitor.work_area.bottom - size_px.1 - margin).max(min_y);

    VirtualPoint::new(pos.x.clamp(min_x, max_x), pos.y.clamp(min_y, max_y))
}

/// Determines whether the bot is near the top edge of `monitor` using hysteresis.
pub fn detect_placement_zone(
    pos: VirtualPoint,
    monitor: &MonitorInfo,
    current: PlacementZone,
) -> PlacementZone {
    let scale = monitor.scale_factor();
    let dist_from_top = (pos.y - monitor.work_area.top) as f32;
    match current {
        PlacementZone::Floating => {
            if dist_from_top <= TOP_DOCK_ENTER_DIP * scale {
                PlacementZone::TopDock
            } else {
                PlacementZone::Floating
            }
        }
        PlacementZone::TopDock => {
            if dist_from_top > TOP_DOCK_EXIT_DIP * scale {
                PlacementZone::Floating
            } else {
                PlacementZone::TopDock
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
    let top_margin = ((4.0 * monitor.scale_factor()).round() as i32).max(2);
    let desired = VirtualPoint::new(anchor_cx - size_px.0 / 2, monitor.work_area.top + top_margin);
    clamp_window_to_monitor(desired, size_px, monitor)
}

/// Positions a window centered at `anchor_center`, or top-anchored at `anchor_center.x` when `TopDock`.
pub fn position_for_anchor(
    anchor_center: VirtualPoint,
    size_px: (i32, i32),
    monitor: &MonitorInfo,
    zone: PlacementZone,
) -> VirtualPoint {
    let desired = match zone {
        PlacementZone::TopDock => {
            let top_margin = ((4.0 * monitor.scale_factor()).round() as i32).max(2);
            VirtualPoint::new(anchor_center.x - size_px.0 / 2, monitor.work_area.top + top_margin)
        }
        PlacementZone::Floating => {
            VirtualPoint::new(anchor_center.x - size_px.0 / 2, anchor_center.y - size_px.1 / 2)
        }
    };
    clamp_window_to_monitor(desired, size_px, monitor)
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
        let z1 = detect_placement_zone(VirtualPoint::new(800, 20), mon, PlacementZone::Floating);
        assert_eq!(z1, PlacementZone::TopDock);

        // Staying at y=45 remains docked due to hysteresis (exit > 58)
        let z2 = detect_placement_zone(VirtualPoint::new(800, 45), mon, z1);
        assert_eq!(z2, PlacementZone::TopDock);

        // Pulling below 58 exits back to Floating
        let z3 = detect_placement_zone(VirtualPoint::new(800, 70), mon, z2);
        assert_eq!(z3, PlacementZone::Floating);

        let snapped = snap_top_pill_position(960, (244, 56), mon);
        assert_eq!(snapped.x, 960 - 122);
        assert_eq!(snapped.y, 4);
    }
}

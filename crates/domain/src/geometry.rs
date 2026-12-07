/// 2D logical point in DIPs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }
}

/// 2D logical size in DIPs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            width: self.width + (other.width - self.width) * t,
            height: self.height + (other.height - self.height) * t,
        }
    }

    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self {
            width: self.width.clamp(min.width, max.width),
            height: self.height.clamp(min.height, max.height),
        }
    }
}

/// 2D logical rectangle in DIPs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn from_size(size: Size) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: size.width,
            height: size.height,
        }
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn contains(self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }

    pub fn inset(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: (self.width - dx * 2.0).max(0.0),
            height: (self.height - dy * 2.0).max(0.0),
        }
    }

    pub fn center(self) -> Point {
        Point::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            width: self.width + (other.width - self.width) * t,
            height: self.height + (other.height - self.height) * t,
        }
    }
}

/// Physical pixel coordinate in the Windows virtual desktop (may be negative on left/top monitors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VirtualPoint {
    pub x: i32,
    pub y: i32,
}

impl VirtualPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Physical pixel rectangle in the Windows virtual desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VirtualRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl VirtualRect {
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

    pub const fn contains(self, p: VirtualPoint) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    pub fn distance_sq_to(self, p: VirtualPoint) -> i64 {
        let cx = p.x.clamp(self.left, self.right);
        let cy = p.y.clamp(self.top, self.bottom);
        let dx = (p.x - cx) as i64;
        let dy = (p.y - cy) as i64;
        dx * dx + dy * dy
    }
}

/// Connected display metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: u64,
    pub bounds: VirtualRect,
    pub work_area: VirtualRect,
    pub dpi: u32,
    pub refresh_hz: f32,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn scale_factor(&self) -> f32 {
        (self.dpi.max(96) as f32) / 96.0
    }

    pub fn logical_to_physical(&self, size: Size) -> (i32, i32) {
        let scale = self.scale_factor();
        (
            (size.width * scale).round().max(1.0) as i32,
            (size.height * scale).round().max(1.0) as i32,
        )
    }
}

impl Default for MonitorInfo {
    fn default() -> Self {
        Self {
            id: 1,
            bounds: VirtualRect::new(0, 0, 1920, 1080),
            work_area: VirtualRect::new(0, 0, 1920, 1040),
            dpi: 96,
            refresh_hz: 60.0,
            is_primary: true,
        }
    }
}

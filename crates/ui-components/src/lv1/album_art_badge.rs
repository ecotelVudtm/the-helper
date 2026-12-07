use helper_domain::geometry::{Rect, Size};
use helper_ui_core::base::Icon;
use helper_ui_core::canvas::IconId;
use helper_ui_core::component::{Component, Constraints, PaintCtx};
use helper_ui_core::tokens::Color;
use helper_ui_core::RenderCanvas;

/// Lv1 Atom: Rounded album/video thumbnail art badge with glowing liquid fallback icon.
#[derive(Debug, Clone, Copy)]
pub struct AlbumArtBadge {
    pub radius: f32,
    pub opacity: f32,
}

impl AlbumArtBadge {
    pub fn new(radius: f32, opacity: f32) -> Self {
        Self { radius, opacity }
    }
}

impl Component for AlbumArtBadge {
    type Action = ();

    fn measure(&self, constraints: Constraints, _canvas: &dyn RenderCanvas) -> Size {
        let side = constraints.max.width.min(constraints.max.height);
        Size::new(side, side)
    }

    fn paint(&self, bounds: Rect, canvas: &mut dyn RenderCanvas, ctx: &PaintCtx) {
        if self.opacity <= 0.04 || bounds.width <= 4.0 || bounds.height <= 4.0 {
            return;
        }
        let side = bounds.width.min(bounds.height);
        let square = Rect::new(
            bounds.x + (bounds.width - side) * 0.5,
            bounds.y + (bounds.height - side) * 0.5,
            side,
            side,
        );
        if !canvas.draw_thumbnail(square, self.radius.min(side * 0.5), self.opacity) {
            canvas.fill_rounded_rect(
                square,
                self.radius.min(side * 0.5),
                Color::from_rgb_u8(38, 128, 198, 0.45 * self.opacity),
            );
            let icon_size = (side * 0.52).max(10.0);
            Icon::new(
                IconId::MusicNote,
                Color::from_rgb_u8(215, 246, 255, 0.92 * self.opacity),
                icon_size,
            )
            .paint(square, canvas, ctx);
        }
    }
}

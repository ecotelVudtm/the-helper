use helper_domain::geometry::{Point, Rect, Size};

use crate::tokens::{Color, GlassMaterial, TextStyle};

/// Built-in crisp vector icon identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconId {
    Play,
    Pause,
    PrevTrack,
    NextTrack,
    ResizeGrip,
    VolumeHigh,
    VolumeMuted,
    MusicNote,
    File,
    Folder,
    Close,
    Trash,
    Check,
    OcrScan,
    Camera,
    CopyText,
    Image,
}

/// Media content rendered directly inside the undulating liquid water membrane.
#[derive(Debug, Clone, PartialEq)]
pub enum MembraneMedia {
    None,
    AmbientThumbnail,
}

/// Parameters controlling the organic sloshing water orb <-> top pill <-> expanded island silhouette.
#[derive(Debug, Clone, PartialEq)]
pub struct DropletParams {
    pub rect: Rect,
    /// `0.0` = compact orb/pill, `1.0` = expanded Dynamic Island.
    pub screen_morph: f32,
    /// `0.0` = round water orb, `1.0` = horizontal Dynamic Island liquid pill.
    pub pill_morph: f32,
    /// `0.0` = floating pill, `1.0` = flush ceiling meniscus adhesion.
    pub ceiling_stick: f32,
    /// `0.0` = normal floating orb, `1.0` = quarter-circle bottom-corner water bubble.
    pub corner_stick: f32,
    /// `-1.0` for bottom-left corner, `+1.0` for bottom-right corner, `0.0` otherwise.
    pub corner_side: f32,
    pub lean: Point,
    pub slosh_energy: f32,
    pub wave_phase: f32,
    pub material: GlassMaterial,
    pub media: MembraneMedia,
    pub media_alpha: f32,
}

/// Backend-agnostic 2D GPU canvas trait implemented by Direct2D in `infrastructure`
/// and `MockCanvas` in unit tests.
pub trait RenderCanvas {
    fn draw_droplet_glass(&mut self, params: &DropletParams);
    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color);
    fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, width: f32, color: Color);
    fn fill_circle(&mut self, center: Point, radius: f32, color: Color);
    fn fill_ellipse(&mut self, center: Point, rx: f32, ry: f32, color: Color);
    fn draw_text(&mut self, rect: Rect, text: &str, style: &TextStyle);
    fn measure_text(&self, text: &str, style: &TextStyle) -> Size;
    fn draw_icon(&mut self, rect: Rect, icon: IconId, color: Color);
    fn draw_thumbnail(&mut self, rect: Rect, radius: f32, opacity: f32) -> bool;
    fn push_clip_rect(&mut self, rect: Rect);
    fn pop_clip_rect(&mut self);
    fn push_clip_rounded(&mut self, rect: Rect, radius: f32);
    fn pop_clip(&mut self);
}

/// Recorded draw commands produced by [`MockCanvas`] for unit testing UI components.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    DropletGlass(Rect, f32, f32, MembraneMedia),
    FillRoundedRect(Rect, f32, Color),
    StrokeRoundedRect(Rect, f32, f32, Color),
    FillCircle(Point, f32, Color),
    FillEllipse(Point, f32, f32, Color),
    DrawText(Rect, String),
    DrawIcon(Rect, IconId, Color),
    DrawThumbnail(Rect, f32),
    PushClipRect(Rect),
    PopClipRect,
    PushClip(Rect, f32),
    PopClip,
}

/// Deterministic in-memory canvas for verifying component layout and painting without Win32.
#[derive(Debug, Default)]
pub struct MockCanvas {
    pub commands: Vec<DrawCommand>,
    pub has_thumbnail: bool,
}

impl MockCanvas {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RenderCanvas for MockCanvas {
    fn draw_droplet_glass(&mut self, params: &DropletParams) {
        self.commands.push(DrawCommand::DropletGlass(
            params.rect,
            params.screen_morph,
            params.pill_morph,
            params.media.clone(),
        ));
    }

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        self.commands
            .push(DrawCommand::FillRoundedRect(rect, radius, color));
    }

    fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.commands
            .push(DrawCommand::StrokeRoundedRect(rect, radius, width, color));
    }

    fn fill_circle(&mut self, center: Point, radius: f32, color: Color) {
        self.commands
            .push(DrawCommand::FillCircle(center, radius, color));
    }

    fn fill_ellipse(&mut self, center: Point, rx: f32, ry: f32, color: Color) {
        self.commands
            .push(DrawCommand::FillEllipse(center, rx, ry, color));
    }

    fn draw_text(&mut self, rect: Rect, text: &str, _style: &TextStyle) {
        self.commands
            .push(DrawCommand::DrawText(rect, text.to_string()));
    }

    fn measure_text(&self, text: &str, style: &TextStyle) -> Size {
        Size::new(
            text.chars().count() as f32 * style.size * 0.55,
            style.size * 1.3,
        )
    }

    fn draw_icon(&mut self, rect: Rect, icon: IconId, color: Color) {
        self.commands
            .push(DrawCommand::DrawIcon(rect, icon, color));
    }

    fn draw_thumbnail(&mut self, rect: Rect, radius: f32, _opacity: f32) -> bool {
        self.commands.push(DrawCommand::DrawThumbnail(rect, radius));
        self.has_thumbnail
    }

    fn push_clip_rect(&mut self, rect: Rect) {
        self.commands.push(DrawCommand::PushClipRect(rect));
    }

    fn pop_clip_rect(&mut self) {
        self.commands.push(DrawCommand::PopClipRect);
    }

    fn push_clip_rounded(&mut self, rect: Rect, radius: f32) {
        self.commands.push(DrawCommand::PushClip(rect, radius));
    }

    fn pop_clip(&mut self) {
        self.commands.push(DrawCommand::PopClip);
    }
}

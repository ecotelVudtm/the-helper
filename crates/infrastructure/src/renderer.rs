use std::mem::ManuallyDrop;

use helper_domain::geometry::{Point, Rect, Size};
use helper_ui_core::canvas::{DropletParams, IconId, MembraneMedia, RenderCanvas};
use helper_ui_core::tokens::{Color, TextAlign, TextStyle};

use crate::media::ThumbnailBitmap;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1BitmapBrush, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory1, ID2D1GeometrySink, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1RoundedRectangleGeometry, ID2D1SolidColorBrush,
    ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_BUFFER_PRECISION_8BPC_UNORM,
    D2D1_CAP_STYLE_ROUND, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED, D2D1_COLOR_SPACE_SRGB,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_ROUND,
    D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_UNIT_MODE_DIPS,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Foundation::Numerics::Matrix3x2;

pub struct GpuRenderer {
    pub d3d_device: ID3D11Device,
    pub d3d_ctx: ID3D11DeviceContext,
    d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
    swap_chain: IDXGISwapChain1,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    target_bitmap: Option<ID2D1Bitmap1>,
    width_px: u32,
    height_px: u32,
    dpi: f32,
}

impl GpuRenderer {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi: u32) -> windows::core::Result<Self> {
        unsafe {
            let (d3d_device, d3d_ctx) = create_d3d11_device()?;
            if let Ok(mt) = d3d_device.cast::<ID3D11Multithread>() {
                let _ = mt.SetMultithreadProtected(true);
            }
            let dxgi_device: IDXGIDevice = d3d_device.cast()?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device = d2d_factory.CreateDevice(&dxgi_device)?;
            let d2d_ctx = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let dxgi_adapter = dxgi_device.GetAdapter()?;
            let dxgi_factory: IDXGIFactory2 = dxgi_adapter.GetParent()?;

            let w = width_px.max(2);
            let h = height_px.max(2);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain = dxgi_factory.CreateSwapChainForComposition(&d3d_device, &desc, None)?;

            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let dcomp_target = dcomp_device.CreateTargetForHwnd(hwnd, true)?;
            let dcomp_visual = dcomp_device.CreateVisual()?;
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;

            let mut renderer = Self {
                d3d_device,
                d3d_ctx,
                d2d_factory,
                _d2d_device: d2d_device,
                d2d_ctx,
                dwrite,
                swap_chain,
                dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                target_bitmap: None,
                width_px: w,
                height_px: h,
                dpi: dpi.max(96) as f32,
            };
            renderer.bind_backbuffer()?;
            Ok(renderer)
        }
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: u32) -> windows::core::Result<()> {
        let w = width_px.max(2);
        let h = height_px.max(2);
        let new_dpi = dpi.max(96) as f32;
        if w == self.width_px && h == self.height_px && (new_dpi - self.dpi).abs() < 0.1 {
            return Ok(());
        }

        self.dpi = new_dpi;
        if w != self.width_px || h != self.height_px {
            unsafe {
                self.d2d_ctx.SetTarget(None);
                self.target_bitmap = None;
                self.swap_chain
                    .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, Default::default())?;
            }
            self.width_px = w;
            self.height_px = h;
            self.bind_backbuffer()?;
        } else {
            unsafe {
                self.d2d_ctx.SetDpi(self.dpi, self.dpi);
            }
        }
        Ok(())
    }

    pub fn begin_frame<'a>(&'a mut self, thumbnail: Option<&'a ThumbnailBitmap>) -> D2dCanvas<'a> {
        unsafe {
            self.d2d_ctx.SetDpi(self.dpi, self.dpi);
            self.d2d_ctx.SetUnitMode(D2D1_UNIT_MODE_DIPS);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
        D2dCanvas {
            d2d_factory: &self.d2d_factory,
            d2d_ctx: &self.d2d_ctx,
            dwrite: &self.dwrite,
            thumbnail,
        }
    }

    pub fn end_frame(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.d2d_ctx.EndDraw(None, None)?;
            let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            self.dcomp_device.Commit()?;
        }
        Ok(())
    }

    pub fn trim_gpu_memory(&self) {
        unsafe {
            if let Ok(dxgi3) = self.d3d_device.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
            }
        }
    }

    fn bind_backbuffer(&mut self) -> windows::core::Result<()> {
        unsafe {
            let surface: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bmp = self
                .d2d_ctx
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.d2d_ctx.SetTarget(&bmp);
            self.d2d_ctx.SetDpi(self.dpi, self.dpi);
            self.target_bitmap = Some(bmp);
        }
        Ok(())
    }
}

unsafe fn create_d3d11_device() -> windows::core::Result<(ID3D11Device, ID3D11DeviceContext)> {
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    let mut device = None;
    let mut ctx = None;
    let hr = D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        None,
        flags,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        Some(&mut ctx),
    );
    if hr.is_ok() {
        if let (Some(d), Some(c)) = (device, ctx) {
            return Ok((d, c));
        }
    }
    let mut warp_device = None;
    let mut warp_ctx = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_WARP,
        None,
        flags,
        None,
        D3D11_SDK_VERSION,
        Some(&mut warp_device),
        None,
        Some(&mut warp_ctx),
    )?;
    Ok((warp_device.unwrap(), warp_ctx.unwrap()))
}

pub struct D2dCanvas<'a> {
    d2d_factory: &'a ID2D1Factory1,
    d2d_ctx: &'a ID2D1DeviceContext,
    dwrite: &'a IDWriteFactory,
    thumbnail: Option<&'a ThumbnailBitmap>,
}

impl<'a> D2dCanvas<'a> {
    fn solid_brush(&self, color: Color) -> Option<ID2D1SolidColorBrush> {
        unsafe {
            self.d2d_ctx
                .CreateSolidColorBrush(&to_d2d_color(color), None)
                .ok()
        }
    }

    fn linear_brush(
        &self,
        start: Point,
        end: Point,
        c0: Color,
        c1: Color,
    ) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: to_d2d_color(c0),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: to_d2d_color(c1),
                },
            ];
            let coll = self
                .d2d_ctx
                .CreateGradientStopCollection(
                    &stops,
                    D2D1_COLOR_SPACE_SRGB,
                    D2D1_COLOR_SPACE_SRGB,
                    D2D1_BUFFER_PRECISION_8BPC_UNORM,
                    D2D1_EXTEND_MODE_CLAMP,
                    D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
                )
                .ok()?;
            self.d2d_ctx
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: D2D_POINT_2F {
                            x: start.x,
                            y: start.y,
                        },
                        endPoint: D2D_POINT_2F { x: end.x, y: end.y },
                    },
                    None,
                    &coll,
                )
                .ok()
        }
    }

    fn radial_brush(
        &self,
        center: Point,
        rx: f32,
        ry: f32,
        inner: Color,
        outer: Color,
    ) -> Option<ID2D1RadialGradientBrush> {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: to_d2d_color(inner),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: to_d2d_color(outer),
                },
            ];
            let coll = self
                .d2d_ctx
                .CreateGradientStopCollection(
                    &stops,
                    D2D1_COLOR_SPACE_SRGB,
                    D2D1_COLOR_SPACE_SRGB,
                    D2D1_BUFFER_PRECISION_8BPC_UNORM,
                    D2D1_EXTEND_MODE_CLAMP,
                    D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
                )
                .ok()?;
            self.d2d_ctx
                .CreateRadialGradientBrush(
                    &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: D2D_POINT_2F {
                            x: center.x,
                            y: center.y,
                        },
                        gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: -ry * 0.25 },
                        radiusX: rx.max(1.0),
                        radiusY: ry.max(1.0),
                    },
                    None,
                    &coll,
                )
                .ok()
        }
    }

    fn text_format(&self, style: &TextStyle) -> Option<IDWriteTextFormat> {
        unsafe {
            let family: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
            let locale: Vec<u16> = "en-US\0".encode_utf16().collect();
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(style.weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    style.size.max(8.0),
                    PCWSTR(locale.as_ptr()),
                )
                .ok()?;
            let align = match style.align {
                TextAlign::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = fmt.SetTextAlignment(align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trimming, Some(&ellipsis));
            }
            Some(fmt)
        }
    }

    fn build_droplet_geometry(&self, params: &DropletParams) -> Option<ID2D1PathGeometry> {
        let rect = params.rect;
        let screen_morph = params.screen_morph;
        let pill_morph = params.pill_morph;
        let ceiling_stick = params.ceiling_stick;
        let lean = params.lean;
        let slosh_energy = params.slosh_energy;
        let wave_phase = params.wave_phase;
        unsafe {
            let geom = self.d2d_factory.CreatePathGeometry().ok()?;
            let sink: ID2D1GeometrySink = geom.Open().ok()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);

            // Organic 40-segment Catmull-Rom liquid contour across ALL modes
            const N: usize = 40;
            let cx = rect.x + rect.width * 0.5;
            let cy = rect.y + rect.height * 0.5;

            let cs = params.corner_stick.clamp(0.0, 1.0)
                * (1.0 - pill_morph.clamp(0.0, 1.0))
                * (1.0 - screen_morph.clamp(0.0, 1.0));
            let cside = params.corner_side.clamp(-1.0, 1.0);

            let compact_orb_r = rect.width.min(rect.height) * 0.31;
            let r_corner = rect.width.min(rect.height) * 0.72;
            let orb_r = compact_orb_r * (1.0 - cs) + r_corner * cs;

            let pad = 8.5_f32;
            let stick =
                ceiling_stick.clamp(0.0, 1.0) * pill_morph.clamp(0.0, 1.0) * (1.0 - screen_morph.clamp(0.0, 1.0));
            let target_rx = (rect.width * 0.5 - pad - 14.0 * stick).max(orb_r);
            let target_ry = (rect.height * 0.5 - pad).max(orb_r);

            let size_blend = screen_morph.max(pill_morph).clamp(0.0, 1.0);
            let rx = orb_r * (1.0 - size_blend) + target_rx * size_blend;
            let ry = orb_r * (1.0 - size_blend) + target_ry * size_blend;

            let eff_cx = cx + cside * (rect.width * 0.5 - 2.0) * cs;
            let eff_cy = cy + (rect.height * 0.5 - 2.0) * cs;

            let super_exp =
                2.0 + 2.4 * pill_morph * (1.0 - screen_morph) + 4.2 * screen_morph;
            let belly_swell = (screen_morph * std::f32::consts::PI).sin().max(0.0) * 0.06;

            let base_amp = (0.026 * (1.0 - size_blend) + 0.007 * size_blend)
                + slosh_energy * (0.068 * (1.0 - size_blend) + 0.016 * size_blend);

            let lean_mag = (lean.x * lean.x + lean.y * lean.y).sqrt();
            let lean_dir = if lean_mag > 0.001 {
                Point::new(lean.x / lean_mag, lean.y / lean_mag)
            } else {
                Point::new(0.0, 0.0)
            };

            let flush_left = if cside < 0.0 {
                3.0 * (1.0 - cs) + 0.5 * cs
            } else {
                3.0
            };
            let flush_right = if cside > 0.0 {
                3.0 * (1.0 - cs) + 0.5 * cs
            } else {
                3.0
            };
            let min_x = rect.x + flush_left;
            let max_x = rect.right() - flush_right;
            let min_y = rect.y + 3.0 * (1.0 - stick) + 0.5 * stick;
            let max_y = rect.bottom() - (3.0 * (1.0 - cs) + 0.5 * cs);
            let top_knee = 5.0 * (1.0 - stick) + 1.5 * stick;

            let mut pts = [D2D_POINT_2F::default(); N];
            for (i, pt) in pts.iter_mut().enumerate() {
                let theta = (i as f32 / N as f32) * std::f32::consts::TAU;
                let ux = theta.cos();
                let uy = theta.sin();

                let denom = (ux.abs().powf(super_exp) + uy.abs().powf(super_exp))
                    .max(0.0001)
                    .powf(1.0 / super_exp);
                let mut sx = (ux / denom) * rx;
                let mut sy = (uy / denom) * ry;

                // Flared ceiling adhesion meniscus: top surface pulls flush up & widens horizontally
                let top_t = if uy < 0.0 { (-uy).clamp(0.0, 1.0) } else { 0.0 };
                if stick > 0.001 && top_t > 0.0 {
                    let flare = 1.0 + 0.145 * stick * top_t.powf(1.45);
                    sx *= flare;
                    sy -= 8.5 * stick * top_t.powf(0.65);
                }

                // Bottom-corner water-bubble meniscus flare clinging to bottom + side walls
                let wall_x_t = (ux * cside).clamp(0.0, 1.0);
                let wall_y_t = uy.clamp(0.0, 1.0);
                if cs > 0.001 {
                    if wall_x_t > 0.0 {
                        sy -= 6.0 * cs * wall_x_t.powf(1.3);
                    }
                    if wall_y_t > 0.0 {
                        sx += cside * 6.0 * cs * wall_y_t.powf(1.3);
                    }
                }

                let mut wave = 0.55 * (2.0 * theta + wave_phase).sin()
                    + 0.30 * (3.0 * theta - 1.35 * wave_phase).sin()
                    + 0.15 * (4.0 * theta + 0.8 * wave_phase).cos();
                wave *= 1.0 - 0.85 * stick * top_t;
                wave *= 1.0 - 0.85 * cs * wall_x_t.max(wall_y_t);

                let swell_factor = if uy > 0.0 {
                    1.0 + belly_swell * uy
                } else {
                    1.0 - belly_swell * 0.25 * (-uy)
                };

                let proj = ux * lean_dir.x + uy * lean_dir.y;
                let stretch =
                    1.0 + (proj * proj - 0.5) * lean_mag.min(0.8) * 0.18 * (1.0 - screen_morph * 0.7);
                let wave_scale = (1.0 + base_amp * wave) * stretch * swell_factor;

                let height_weight = (0.5 - uy * 0.48).clamp(0.05, 1.0);
                let lean_shift_x =
                    lean.x * compact_orb_r * 0.22 * height_weight * (1.0 - screen_morph * 0.78);
                let lean_shift_y = lean.y * compact_orb_r * 0.16 * (1.0 - screen_morph * 0.78);

                let raw_x = eff_cx + sx * wave_scale + lean_shift_x;
                let raw_y = eff_cy + sy * wave_scale + lean_shift_y;
                let x_knee = if (ux * cside) > 0.0 {
                    5.0 * (1.0 - cs) + 1.2 * cs
                } else {
                    5.0
                };
                let y_knee = if uy < 0.0 {
                    top_knee
                } else {
                    5.0 * (1.0 - cs) + 1.2 * cs
                };
                pt.x = soft_clamp(raw_x, min_x, max_x, x_knee);
                pt.y = soft_clamp(raw_y, min_y, max_y, y_knee);
            }

            add_closed_catmull_rom(&sink, &pts);
            sink.Close().ok()?;
            Some(geom.into())
        }
    }
}

unsafe fn add_closed_catmull_rom(sink: &ID2D1GeometrySink, pts: &[D2D_POINT_2F]) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
    for i in 0..n {
        let p0 = pts[(i + n - 1) % n];
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        let p3 = pts[(i + 2) % n];
        let cp1 = D2D_POINT_2F {
            x: p1.x + (p2.x - p0.x) / 6.0,
            y: p1.y + (p2.y - p0.y) / 6.0,
        };
        let cp2 = D2D_POINT_2F {
            x: p2.x - (p3.x - p1.x) / 6.0,
            y: p2.y - (p3.y - p1.y) / 6.0,
        };
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: cp1,
            point2: cp2,
            point3: p2,
        });
    }
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
}

impl<'a> D2dCanvas<'a> {
    fn fill_geometry_with_thumbnail(
        &self,
        geom: &ID2D1PathGeometry,
        rect: Rect,
        opacity: f32,
    ) -> bool {
        let Some(thumb) = self.thumbnail else {
            return false;
        };
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                ..Default::default()
            };
            let Ok(bitmap) = self.d2d_ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: thumb.width,
                    height: thumb.height,
                },
                Some(thumb.bgra.as_ptr() as *const _),
                thumb.width * 4,
                &props,
            ) else {
                return false;
            };
            self.fill_geometry_with_bitmap(geom, &bitmap, rect, 0.0, opacity)
        }
    }

    unsafe fn fill_geometry_with_bitmap(
        &self,
        geom: &ID2D1PathGeometry,
        bitmap: &ID2D1Bitmap1,
        rect: Rect,
        crop_top_dip: f32,
        opacity: f32,
    ) -> bool {
        let bmp_size = bitmap.GetSize();
        if bmp_size.width <= 1.0
            || bmp_size.height <= 1.0
            || rect.width <= 1.0
            || rect.height <= 1.0
        {
            return false;
        }
        let crop_top = crop_top_dip.min(bmp_size.height * 0.28).max(0.0);
        let usable_h = (bmp_size.height - crop_top).max(1.0);
        let scale = (rect.width / bmp_size.width).max(rect.height / usable_h);
        let scaled_w = bmp_size.width * scale;
        let scaled_h = usable_h * scale;
        let offset_x = rect.x + (rect.width - scaled_w) * 0.5;
        let offset_y = rect.y - crop_top * scale + (rect.height - scaled_h) * 0.5;

        let brush_props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
        };
        let xform = Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: offset_x,
            M32: offset_y,
        };
        let common = D2D1_BRUSH_PROPERTIES {
            opacity: opacity.clamp(0.0, 1.0),
            transform: xform,
        };
        if let Ok(brush) =
            self.d2d_ctx
                .CreateBitmapBrush(bitmap, Some(&brush_props), Some(&common))
        {
            let b: ID2D1BitmapBrush = brush.into();
            self.d2d_ctx.FillGeometry(geom, &b, None);
            return true;
        }
        false
    }
}

impl<'a> RenderCanvas for D2dCanvas<'a> {
    fn draw_droplet_glass(&mut self, params: &DropletParams) {
        let Some(geom) = self.build_droplet_geometry(params) else {
            return;
        };
        unsafe {
            let cx = params.rect.x + params.rect.width * 0.5;
            let cy = params.rect.y + params.rect.height * 0.5;
            let cs = params.corner_stick.clamp(0.0, 1.0)
                * (1.0 - params.pill_morph.clamp(0.0, 1.0))
                * (1.0 - params.screen_morph.clamp(0.0, 1.0));
            let min_dim = params.rect.width.min(params.rect.height);
            let r_orb = min_dim * 0.31 * (1.0 - cs) + min_dim * 0.72 * cs;
            let is_orb = params.screen_morph < 0.4 && params.pill_morph < 0.5;

            // 1. Soft ambient tinted halo safely inside the overlay surface
            if params.screen_morph < 0.6 && cs < 0.85 {
                let halo_alpha = 0.24 * (1.0 - params.screen_morph / 0.6) * (1.0 - cs / 0.85);
                let halo_rx = (r_orb * 1.32).min(params.rect.width * 0.45);
                let halo_ry = (r_orb * 1.32).min(params.rect.height * 0.45);
                let hx = cx + params.lean.x * 3.5;
                let hy = cy + 2.0 + params.lean.y * 2.0;
                if let Some(halo) = self.radial_brush(
                    Point::new(hx, hy),
                    halo_rx,
                    halo_ry,
                    params.material.caustic.with_alpha(halo_alpha),
                    params.material.body_bottom.with_alpha(0.0),
                ) {
                    self.d2d_ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: hx, y: hy },
                            radiusX: halo_rx,
                            radiusY: halo_ry,
                        },
                        &halo,
                    );
                }
            }

            // 2. Luminous clean liquid body fill (bubble-free round orb + corner bubble gradient)
            if is_orb {
                let cside = params.corner_side.clamp(-1.0, 1.0);
                let light_pt = Point::new(
                    cx + cside * 12.0 * cs - r_orb * 0.22 * (1.0 - cs) + params.lean.x * 4.0,
                    cy + 12.0 * cs - r_orb * 0.24 * (1.0 - cs) + params.lean.y * 3.5,
                );
                if let Some(water_grad) = self.radial_brush(
                    light_pt,
                    r_orb * 1.15,
                    r_orb * 1.15,
                    params.material.body_top,
                    params.material.body_bottom,
                ) {
                    self.d2d_ctx.FillGeometry(&geom, &water_grad, None);
                }
            } else if let Some(body) = self.linear_brush(
                Point::new(params.rect.x, params.rect.y),
                Point::new(params.rect.x, params.rect.bottom()),
                params.material.body_top.with_alpha(0.76),
                params.material.body_bottom.with_alpha(0.88),
            ) {
                self.d2d_ctx.FillGeometry(&geom, &body, None);
            }

            // 3. Ambient artwork glow clipped directly to the undulating water membrane
            if params.media_alpha > 0.02 {
                let inner_rect = params.rect.inset(4.0, 4.0);
                let drew_media = match params.media {
                    MembraneMedia::AmbientThumbnail => self.fill_geometry_with_thumbnail(
                        &geom,
                        inner_rect,
                        params.media_alpha * 0.28,
                    ),
                    MembraneMedia::None => false,
                };

                if drew_media {
                    // Harmonious tinted dark veil matching the track's color so foreground text stays crisp
                    let vr = (params.material.body_bottom.r * 0.26).clamp(0.02, 0.20);
                    let vg = (params.material.body_bottom.g * 0.26).clamp(0.03, 0.20);
                    let vb = (params.material.body_bottom.b * 0.26).clamp(0.05, 0.24);
                    if let Some(veil) = self.linear_brush(
                        Point::new(params.rect.x, params.rect.y),
                        Point::new(params.rect.x, params.rect.bottom()),
                        Color::rgba(vr, vg, vb, 0.54 * params.media_alpha),
                        Color::rgba(vr * 0.7, vg * 0.7, vb * 0.7, 0.66 * params.media_alpha),
                    ) {
                        self.d2d_ctx.FillGeometry(&geom, &veil, None);
                    }
                }
            }

            // 4. Crisp Fresnel glass rim highlight around the undulating liquid edge
            if let Some(rim) = self.linear_brush(
                Point::new(params.rect.x, params.rect.y),
                Point::new(params.rect.x, params.rect.bottom()),
                params.material.rim_top,
                params.material.rim_bottom,
            ) {
                self.d2d_ctx.DrawGeometry(&geom, &rim, 1.8, None);
            }
        }
    }

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        let Some(brush) = self.solid_brush(color) else {
            return;
        };
        unsafe {
            self.d2d_ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: to_d2d_rect(rect),
                    radiusX: radius,
                    radiusY: radius,
                },
                &brush,
            );
        }
    }

    fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        let Some(brush) = self.solid_brush(color) else {
            return;
        };
        unsafe {
            self.d2d_ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: to_d2d_rect(rect),
                    radiusX: radius,
                    radiusY: radius,
                },
                &brush,
                width,
                None,
            );
        }
    }

    fn fill_circle(&mut self, center: Point, radius: f32, color: Color) {
        self.fill_ellipse(center, radius, radius, color);
    }

    fn fill_ellipse(&mut self, center: Point, rx: f32, ry: f32, color: Color) {
        let Some(brush) = self.solid_brush(color) else {
            return;
        };
        unsafe {
            self.d2d_ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: center.x,
                        y: center.y,
                    },
                    radiusX: rx,
                    radiusY: ry,
                },
                &brush,
            );
        }
    }

    fn draw_text(&mut self, rect: Rect, text: &str, style: &TextStyle) {
        let Some(fmt) = self.text_format(style) else {
            return;
        };
        let Some(brush) = self.solid_brush(style.color) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.d2d_ctx.DrawText(
                &wide,
                &fmt,
                &to_d2d_rect(rect),
                &brush,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                Default::default(),
            );
        }
    }

    fn measure_text(&self, text: &str, style: &TextStyle) -> Size {
        let Some(fmt) = self.text_format(style) else {
            return Size::new(0.0, style.size * 1.2);
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            if let Ok(layout) = self.dwrite.CreateTextLayout(&wide, &fmt, 2000.0, 200.0) {
                let mut metrics = Default::default();
                if layout.GetMetrics(&mut metrics).is_ok() {
                    return Size::new(metrics.widthIncludingTrailingWhitespace, metrics.height);
                }
            }
        }
        Size::new(text.chars().count() as f32 * style.size * 0.55, style.size * 1.2)
    }

    fn draw_icon(&mut self, rect: Rect, icon: IconId, color: Color) {
        let Some(brush) = self.solid_brush(color) else {
            return;
        };
        unsafe {
            let stroke_style: Option<ID2D1StrokeStyle> = self
                .d2d_factory
                .CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES1 {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        ..Default::default()
                    },
                    None,
                )
                .ok()
                .map(Into::into);
            let ss_ref = stroke_style.as_ref();

            match icon {
                IconId::Play => {
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            let x0 = rect.x + rect.width * 0.28;
                            let x1 = rect.x + rect.width * 0.80;
                            let y0 = rect.y + rect.height * 0.20;
                            let y1 = rect.y + rect.height * 0.80;
                            let ym = rect.y + rect.height * 0.50;
                            sink.BeginFigure(D2D_POINT_2F { x: x0, y: y0 }, D2D1_FIGURE_BEGIN_FILLED);
                            sink.AddLine(D2D_POINT_2F { x: x1, y: ym });
                            sink.AddLine(D2D_POINT_2F { x: x0, y: y1 });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            self.d2d_ctx.FillGeometry(&geom, &brush, None);
                        }
                    }
                }
                IconId::Pause => {
                    let bw = rect.width * 0.20;
                    let bh = rect.height * 0.62;
                    let y = rect.y + rect.height * 0.19;
                    let lx = rect.x + rect.width * 0.24;
                    let rx = rect.x + rect.width * 0.56;
                    self.d2d_ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: lx,
                                top: y,
                                right: lx + bw,
                                bottom: y + bh,
                            },
                            radiusX: 1.5,
                            radiusY: 1.5,
                        },
                        &brush,
                    );
                    self.d2d_ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: rx,
                                top: y,
                                right: rx + bw,
                                bottom: y + bh,
                            },
                            radiusX: 1.5,
                            radiusY: 1.5,
                        },
                        &brush,
                    );
                }
                IconId::PrevTrack => {
                    let bar_x = rect.x + rect.width * 0.22;
                    let y0 = rect.y + rect.height * 0.24;
                    let y1 = rect.y + rect.height * 0.76;
                    let ym = rect.y + rect.height * 0.50;
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: bar_x, y: y0 },
                        D2D_POINT_2F { x: bar_x, y: y1 },
                        &brush,
                        1.8,
                        ss_ref,
                    );
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            let tip_x = rect.x + rect.width * 0.34;
                            let base_x = rect.x + rect.width * 0.78;
                            sink.BeginFigure(
                                D2D_POINT_2F { x: tip_x, y: ym },
                                D2D1_FIGURE_BEGIN_FILLED,
                            );
                            sink.AddLine(D2D_POINT_2F { x: base_x, y: y0 });
                            sink.AddLine(D2D_POINT_2F { x: base_x, y: y1 });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            self.d2d_ctx.FillGeometry(&geom, &brush, None);
                        }
                    }
                }
                IconId::NextTrack => {
                    let bar_x = rect.x + rect.width * 0.78;
                    let y0 = rect.y + rect.height * 0.24;
                    let y1 = rect.y + rect.height * 0.76;
                    let ym = rect.y + rect.height * 0.50;
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: bar_x, y: y0 },
                        D2D_POINT_2F { x: bar_x, y: y1 },
                        &brush,
                        1.8,
                        ss_ref,
                    );
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            let base_x = rect.x + rect.width * 0.22;
                            let tip_x = rect.x + rect.width * 0.66;
                            sink.BeginFigure(
                                D2D_POINT_2F { x: base_x, y: y0 },
                                D2D1_FIGURE_BEGIN_FILLED,
                            );
                            sink.AddLine(D2D_POINT_2F { x: tip_x, y: ym });
                            sink.AddLine(D2D_POINT_2F { x: base_x, y: y1 });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            self.d2d_ctx.FillGeometry(&geom, &brush, None);
                        }
                    }
                }
                IconId::ResizeGrip => {
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            let p0 = D2D_POINT_2F {
                                x: rect.x + 2.0,
                                y: rect.bottom() - 4.0,
                            };
                            let pc = D2D_POINT_2F {
                                x: rect.right() - 8.0,
                                y: rect.bottom() - 5.0,
                            };
                            let p1 = D2D_POINT_2F {
                                x: rect.right() - 4.0,
                                y: rect.y + 3.0,
                            };
                            sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
                            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                                point1: pc,
                                point2: p1,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            let _ = sink.Close();

                            if let Some(shadow) =
                                self.solid_brush(Color::from_rgb_u8(4, 16, 34, 0.42 * color.a))
                            {
                                self.d2d_ctx.DrawGeometry(&geom, &shadow, 4.4, ss_ref);
                            }
                            self.d2d_ctx.DrawGeometry(&geom, &brush, 2.0, ss_ref);
                        }
                    }
                }
                IconId::VolumeHigh | IconId::VolumeMuted => {
                    // Speaker cone
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            let x0 = rect.x + rect.width * 0.16;
                            let x1 = rect.x + rect.width * 0.34;
                            let x2 = rect.x + rect.width * 0.54;
                            let ym = rect.y + rect.height * 0.50;
                            let ys0 = rect.y + rect.height * 0.36;
                            let ys1 = rect.y + rect.height * 0.64;
                            let yt = rect.y + rect.height * 0.22;
                            let yb = rect.y + rect.height * 0.78;
                            sink.BeginFigure(D2D_POINT_2F { x: x0, y: ys0 }, D2D1_FIGURE_BEGIN_FILLED);
                            sink.AddLine(D2D_POINT_2F { x: x1, y: ys0 });
                            sink.AddLine(D2D_POINT_2F { x: x2, y: yt });
                            sink.AddLine(D2D_POINT_2F { x: x2, y: yb });
                            sink.AddLine(D2D_POINT_2F { x: x1, y: ys1 });
                            sink.AddLine(D2D_POINT_2F { x: x0, y: ys1 });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            self.d2d_ctx.FillGeometry(&geom, &brush, None);
                            let _ = ym;
                        }
                    }
                    if icon == IconId::VolumeHigh {
                        let cx1 = rect.x + rect.width * 0.66;
                        let cx2 = rect.x + rect.width * 0.78;
                        let ym = rect.y + rect.height * 0.50;
                        self.d2d_ctx.DrawLine(
                            D2D_POINT_2F { x: cx1, y: ym - rect.height * 0.14 },
                            D2D_POINT_2F { x: cx1 + 1.8, y: ym },
                            &brush,
                            1.5,
                            ss_ref,
                        );
                        self.d2d_ctx.DrawLine(
                            D2D_POINT_2F { x: cx1 + 1.8, y: ym },
                            D2D_POINT_2F { x: cx1, y: ym + rect.height * 0.14 },
                            &brush,
                            1.5,
                            ss_ref,
                        );
                        self.d2d_ctx.DrawLine(
                            D2D_POINT_2F { x: cx2, y: ym - rect.height * 0.24 },
                            D2D_POINT_2F { x: cx2 + 2.4, y: ym },
                            &brush,
                            1.5,
                            ss_ref,
                        );
                        self.d2d_ctx.DrawLine(
                            D2D_POINT_2F { x: cx2 + 2.4, y: ym },
                            D2D_POINT_2F { x: cx2, y: ym + rect.height * 0.24 },
                            &brush,
                            1.5,
                            ss_ref,
                        );
                    } else {
                        let xl = rect.x + rect.width * 0.64;
                        let xr = rect.x + rect.width * 0.86;
                        let yt = rect.y + rect.height * 0.36;
                        let yb = rect.y + rect.height * 0.64;
                        self.d2d_ctx.DrawLine(
                            D2D_POINT_2F { x: xl, y: yt },
                            D2D_POINT_2F { x: xr, y: yb },
                            &brush,
                            1.6,
                            ss_ref,
                        );
                        self.d2d_ctx.DrawLine(
                            D2D_POINT_2F { x: xr, y: yt },
                            D2D_POINT_2F { x: xl, y: yb },
                            &brush,
                            1.6,
                            ss_ref,
                        );
                    }
                }
                IconId::MusicNote => {
                    let nx = rect.x + rect.width * 0.38;
                    let ny = rect.y + rect.height * 0.68;
                    let stem_x = nx + rect.width * 0.10;
                    let top_y = rect.y + rect.height * 0.24;
                    self.d2d_ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: nx, y: ny },
                            radiusX: rect.width * 0.14,
                            radiusY: rect.height * 0.11,
                        },
                        &brush,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: stem_x, y: ny },
                        D2D_POINT_2F { x: stem_x, y: top_y },
                        &brush,
                        1.8,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: stem_x, y: top_y },
                        D2D_POINT_2F {
                            x: stem_x + rect.width * 0.24,
                            y: top_y + rect.height * 0.12,
                        },
                        &brush,
                        2.0,
                        ss_ref,
                    );
                }
                IconId::File => {
                    let x0 = rect.x + rect.width * 0.24;
                    let x1 = rect.x + rect.width * 0.76;
                    let y0 = rect.y + rect.height * 0.16;
                    let y1 = rect.y + rect.height * 0.84;
                    let fold = rect.width * 0.20;
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            sink.BeginFigure(
                                D2D_POINT_2F { x: x0, y: y0 },
                                D2D1_FIGURE_BEGIN_HOLLOW,
                            );
                            sink.AddLine(D2D_POINT_2F { x: x1 - fold, y: y0 });
                            sink.AddLine(D2D_POINT_2F { x: x1, y: y0 + fold });
                            sink.AddLine(D2D_POINT_2F { x: x1, y: y1 });
                            sink.AddLine(D2D_POINT_2F { x: x0, y: y1 });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            self.d2d_ctx.DrawGeometry(&geom, &brush, 1.6, ss_ref);
                        }
                    }
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: x1 - fold, y: y0 },
                        D2D_POINT_2F { x: x1 - fold, y: y0 + fold },
                        &brush,
                        1.4,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: x1 - fold, y: y0 + fold },
                        D2D_POINT_2F { x: x1, y: y0 + fold },
                        &brush,
                        1.4,
                        ss_ref,
                    );
                }
                IconId::Folder => {
                    let x0 = rect.x + rect.width * 0.14;
                    let x1 = rect.x + rect.width * 0.86;
                    let y0 = rect.y + rect.height * 0.22;
                    let y1 = rect.y + rect.height * 0.80;
                    let y_body = rect.y + rect.height * 0.34;
                    let x_tab = rect.x + rect.width * 0.44;
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            sink.BeginFigure(
                                D2D_POINT_2F { x: x0, y: y0 },
                                D2D1_FIGURE_BEGIN_HOLLOW,
                            );
                            sink.AddLine(D2D_POINT_2F { x: x_tab, y: y0 });
                            sink.AddLine(D2D_POINT_2F { x: x_tab + rect.width * 0.08, y: y_body });
                            sink.AddLine(D2D_POINT_2F { x: x1, y: y_body });
                            sink.AddLine(D2D_POINT_2F { x: x1, y: y1 });
                            sink.AddLine(D2D_POINT_2F { x: x0, y: y1 });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            let _ = sink.Close();
                            self.d2d_ctx.DrawGeometry(&geom, &brush, 1.6, ss_ref);
                        }
                    }
                }
                IconId::Close => {
                    let x0 = rect.x + rect.width * 0.28;
                    let x1 = rect.x + rect.width * 0.72;
                    let y0 = rect.y + rect.height * 0.28;
                    let y1 = rect.y + rect.height * 0.72;
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: x0, y: y0 },
                        D2D_POINT_2F { x: x1, y: y1 },
                        &brush,
                        1.7,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: x1, y: y0 },
                        D2D_POINT_2F { x: x0, y: y1 },
                        &brush,
                        1.7,
                        ss_ref,
                    );
                }
                IconId::Trash => {
                    let x0 = rect.x + rect.width * 0.26;
                    let x1 = rect.x + rect.width * 0.74;
                    let y_lid = rect.y + rect.height * 0.28;
                    let y_bot = rect.y + rect.height * 0.80;
                    // Lid + handle
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: rect.x + rect.width * 0.20, y: y_lid },
                        D2D_POINT_2F { x: rect.x + rect.width * 0.80, y: y_lid },
                        &brush,
                        1.6,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: rect.x + rect.width * 0.40, y: rect.y + rect.height * 0.18 },
                        D2D_POINT_2F { x: rect.x + rect.width * 0.60, y: rect.y + rect.height * 0.18 },
                        &brush,
                        1.6,
                        ss_ref,
                    );
                    // Bin outline
                    if let Ok(geom) = self.d2d_factory.CreatePathGeometry() {
                        if let Ok(sink) = geom.Open() {
                            sink.BeginFigure(
                                D2D_POINT_2F { x: x0, y: y_lid },
                                D2D1_FIGURE_BEGIN_HOLLOW,
                            );
                            sink.AddLine(D2D_POINT_2F { x: x0 + 1.5, y: y_bot });
                            sink.AddLine(D2D_POINT_2F { x: x1 - 1.5, y: y_bot });
                            sink.AddLine(D2D_POINT_2F { x: x1, y: y_lid });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            let _ = sink.Close();
                            self.d2d_ctx.DrawGeometry(&geom, &brush, 1.5, ss_ref);
                        }
                    }
                }
                IconId::Check => {
                    let p0 = D2D_POINT_2F {
                        x: rect.x + rect.width * 0.22,
                        y: rect.y + rect.height * 0.52,
                    };
                    let p1 = D2D_POINT_2F {
                        x: rect.x + rect.width * 0.43,
                        y: rect.y + rect.height * 0.74,
                    };
                    let p2 = D2D_POINT_2F {
                        x: rect.x + rect.width * 0.78,
                        y: rect.y + rect.height * 0.28,
                    };
                    self.d2d_ctx.DrawLine(p0, p1, &brush, 2.0, ss_ref);
                    self.d2d_ctx.DrawLine(p1, p2, &brush, 2.0, ss_ref);
                }
                IconId::OcrScan => {
                    let x0 = rect.x + rect.width * 0.18;
                    let x1 = rect.x + rect.width * 0.82;
                    let y0 = rect.y + rect.height * 0.18;
                    let y1 = rect.y + rect.height * 0.82;
                    let c = rect.width * 0.18;
                    // 4 scan corners
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x0, y: y0 }, D2D_POINT_2F { x: x0 + c, y: y0 }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x0, y: y0 }, D2D_POINT_2F { x: x0, y: y0 + c }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x1, y: y0 }, D2D_POINT_2F { x: x1 - c, y: y0 }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x1, y: y0 }, D2D_POINT_2F { x: x1, y: y0 + c }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x0, y: y1 }, D2D_POINT_2F { x: x0 + c, y: y1 }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x0, y: y1 }, D2D_POINT_2F { x: x0, y: y1 - c }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x1 - c, y: y1 }, &brush, 1.6, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x1, y: y1 - c }, &brush, 1.6, ss_ref);
                    // Stylized 'T' inside scan box
                    let xm = rect.x + rect.width * 0.50;
                    let yt = rect.y + rect.height * 0.36;
                    let yb = rect.y + rect.height * 0.68;
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: rect.x + rect.width * 0.34, y: yt },
                        D2D_POINT_2F { x: rect.x + rect.width * 0.66, y: yt },
                        &brush,
                        1.7,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: xm, y: yt }, D2D_POINT_2F { x: xm, y: yb }, &brush, 1.7, ss_ref);
                }
                IconId::Camera => {
                    let x0 = rect.x + rect.width * 0.14;
                    let x1 = rect.x + rect.width * 0.86;
                    let y0 = rect.y + rect.height * 0.30;
                    let y1 = rect.y + rect.height * 0.80;
                    self.d2d_ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: x0,
                                top: y0,
                                right: x1,
                                bottom: y1,
                            },
                            radiusX: 2.5,
                            radiusY: 2.5,
                        },
                        &brush,
                        1.6,
                        None,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: rect.x + rect.width * 0.36, y: rect.y + rect.height * 0.21 },
                        D2D_POINT_2F { x: rect.x + rect.width * 0.64, y: rect.y + rect.height * 0.21 },
                        &brush,
                        1.8,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: rect.x + rect.width * 0.50,
                                y: rect.y + rect.height * 0.55,
                            },
                            radiusX: rect.width * 0.15,
                            radiusY: rect.height * 0.15,
                        },
                        &brush,
                        1.5,
                        None,
                    );
                }
                IconId::CopyText => {
                    let x0 = rect.x + rect.width * 0.20;
                    let x1 = rect.x + rect.width * 0.80;
                    let y1 = rect.y + rect.height * 0.28;
                    let y2 = rect.y + rect.height * 0.50;
                    let y3 = rect.y + rect.height * 0.72;
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x0, y: y1 }, D2D_POINT_2F { x: x1, y: y1 }, &brush, 1.7, ss_ref);
                    self.d2d_ctx.DrawLine(D2D_POINT_2F { x: x0, y: y2 }, D2D_POINT_2F { x: x1, y: y2 }, &brush, 1.7, ss_ref);
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: x0, y: y3 },
                        D2D_POINT_2F { x: rect.x + rect.width * 0.58, y: y3 },
                        &brush,
                        1.7,
                        ss_ref,
                    );
                }
                IconId::Image => {
                    let x0 = rect.x + rect.width * 0.16;
                    let x1 = rect.x + rect.width * 0.84;
                    let y0 = rect.y + rect.height * 0.20;
                    let y1 = rect.y + rect.height * 0.80;
                    self.d2d_ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: x0,
                                top: y0,
                                right: x1,
                                bottom: y1,
                            },
                            radiusX: 2.2,
                            radiusY: 2.2,
                        },
                        &brush,
                        1.5,
                        None,
                    );
                    self.d2d_ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: rect.x + rect.width * 0.34,
                                y: rect.y + rect.height * 0.38,
                            },
                            radiusX: rect.width * 0.07,
                            radiusY: rect.height * 0.07,
                        },
                        &brush,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: x0 + 2.0, y: y1 - 2.0 },
                        D2D_POINT_2F { x: rect.x + rect.width * 0.46, y: rect.y + rect.height * 0.50 },
                        &brush,
                        1.4,
                        ss_ref,
                    );
                    self.d2d_ctx.DrawLine(
                        D2D_POINT_2F { x: rect.x + rect.width * 0.46, y: rect.y + rect.height * 0.50 },
                        D2D_POINT_2F { x: x1 - 2.0, y: y1 - 2.0 },
                        &brush,
                        1.4,
                        ss_ref,
                    );
                }
            }
        }
    }

    fn draw_thumbnail(&mut self, rect: Rect, radius: f32, opacity: f32) -> bool {
        let Some(thumb) = self.thumbnail else {
            return false;
        };
        if rect.width <= 1.0 || rect.height <= 1.0 || opacity <= 0.02 {
            return false;
        }
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                ..Default::default()
            };
            let Ok(bitmap) = self.d2d_ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: thumb.width,
                    height: thumb.height,
                },
                Some(thumb.bgra.as_ptr() as *const _),
                thumb.width * 4,
                &props,
            ) else {
                return false;
            };
            let bmp_size = bitmap.GetSize();
            if bmp_size.width <= 1.0 || bmp_size.height <= 1.0 {
                return false;
            }
            let scale = (rect.width / bmp_size.width).max(rect.height / bmp_size.height);
            let scaled_w = bmp_size.width * scale;
            let scaled_h = bmp_size.height * scale;
            let offset_x = rect.x + (rect.width - scaled_w) * 0.5;
            let offset_y = rect.y + (rect.height - scaled_h) * 0.5;

            let brush_props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            };
            let xform = Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: offset_x,
                M32: offset_y,
            };
            let common = D2D1_BRUSH_PROPERTIES {
                opacity: opacity.clamp(0.0, 1.0),
                transform: xform,
            };
            if let Ok(brush) =
                self.d2d_ctx
                    .CreateBitmapBrush(&bitmap, Some(&brush_props), Some(&common))
            {
                let b: ID2D1BitmapBrush = brush.into();
                self.d2d_ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: to_d2d_rect(rect),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    &b,
                );
                return true;
            }
        }
        false
    }

    fn push_clip_rect(&mut self, rect: Rect) {
        unsafe {
            self.d2d_ctx
                .PushAxisAlignedClip(&to_d2d_rect(rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    fn pop_clip_rect(&mut self) {
        unsafe {
            self.d2d_ctx.PopAxisAlignedClip();
        }
    }

    fn push_clip_rounded(&mut self, rect: Rect, radius: f32) {
        unsafe {
            if let Ok(geom) = self.d2d_factory.CreateRoundedRectangleGeometry(
                &D2D1_ROUNDED_RECT {
                    rect: to_d2d_rect(rect),
                    radiusX: radius,
                    radiusY: radius,
                },
            ) {
                let geom_base: windows::Win32::Graphics::Direct2D::ID2D1Geometry = geom.into();
                let params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: to_d2d_rect(rect),
                    geometricMask: ManuallyDrop::new(Some(geom_base)),
                    maskAntialiasMode: Default::default(),
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                self.d2d_ctx.PushLayer(&params, None);
                let _ = ManuallyDrop::into_inner(params.geometricMask);
            }
        }
    }

    fn pop_clip(&mut self) {
        unsafe {
            self.d2d_ctx.PopLayer();
        }
    }
}

fn soft_clamp(val: f32, min_v: f32, max_v: f32, knee: f32) -> f32 {
    if max_v <= min_v {
        return (min_v + max_v) * 0.5;
    }
    let k = knee.min((max_v - min_v) * 0.35).max(0.5);
    if val > max_v - k {
        let excess = val - (max_v - k);
        (max_v - k) + k * (1.0 - (-excess / k).exp())
    } else if val < min_v + k {
        let excess = (min_v + k) - val;
        (min_v + k) - k * (1.0 - (-excess / k).exp())
    } else {
        val
    }
}

fn to_d2d_color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn to_d2d_rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

const _: Option<ID2D1RoundedRectangleGeometry> = None;
const _: Option<D2D_SIZE_U> = None;

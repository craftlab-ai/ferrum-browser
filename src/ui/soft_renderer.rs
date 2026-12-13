use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use egui::epaint::{ClippedPrimitive, Color32, ImageData, Mesh, Primitive, TextureId, Vertex};
use softbuffer::{Context as SoftContext, Surface as SoftSurface};
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::window::Window;

use crate::ui::theme::{self, Palette, ThemeMode};

struct SoftTexture {
    width: usize,
    height: usize,
    pixels: Vec<Color32>,
}

impl SoftTexture {
    fn from_image(image: &ImageData) -> Self {
        match image {
            ImageData::Color(color_img) => Self {
                width: color_img.width(),
                height: color_img.height(),
                pixels: color_img.pixels().to_vec(),
            },
        }
    }

    fn patch(&mut self, pos: [usize; 2], image: &ImageData) {
        let ImageData::Color(src) = image;
        let sw = src.width();
        let sh = src.height();
        let px = pos[0];
        let py = pos[1];

        for row in 0..sh {
            let dy = py + row;
            if dy >= self.height {
                break;
            }
            let src_start = row * sw;
            let dst_start = dy * self.width + px;
            let copy_w = sw.min(self.width.saturating_sub(px));
            self.pixels[dst_start..dst_start + copy_w]
                .copy_from_slice(&src.pixels()[src_start..src_start + copy_w]);
        }
    }

    #[inline(always)]
    fn sample_bilinear(&self, u: f32, v: f32) -> Color32 {
        if self.width == 0 || self.height == 0 {
            return Color32::WHITE;
        }
        let max_x = (self.width - 1) as f32;
        let max_y = (self.height - 1) as f32;
        let fx = (u * self.width as f32 - 0.5).clamp(0.0, max_x);
        let fy = (v * self.height as f32 - 0.5).clamp(0.0, max_y);

        let x0 = fx as usize;
        let y0 = fy as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);

        let tx = ((fx - x0 as f32) * 256.0) as u32;
        let ty = ((fy - y0 as f32) * 256.0) as u32;
        let itx = 256 - tx;
        let ity = 256 - ty;

        let w00 = itx * ity;
        let w10 = tx * ity;
        let w01 = itx * ty;
        let w11 = tx * ty;

        let c00 = self.pixels[y0 * self.width + x0];
        let c10 = self.pixels[y0 * self.width + x1];
        let c01 = self.pixels[y1 * self.width + x0];
        let c11 = self.pixels[y1 * self.width + x1];

        let r = (c00.r() as u32 * w00
            + c10.r() as u32 * w10
            + c01.r() as u32 * w01
            + c11.r() as u32 * w11
            + 32768)
            >> 16;
        let g = (c00.g() as u32 * w00
            + c10.g() as u32 * w10
            + c01.g() as u32 * w01
            + c11.g() as u32 * w11
            + 32768)
            >> 16;
        let b = (c00.b() as u32 * w00
            + c10.b() as u32 * w10
            + c01.b() as u32 * w01
            + c11.b() as u32 * w11
            + 32768)
            >> 16;
        let a = (c00.a() as u32 * w00
            + c10.a() as u32 * w10
            + c01.a() as u32 * w01
            + c11.a() as u32 * w11
            + 32768)
            >> 16;

        Color32::from_rgba_premultiplied(r as u8, g as u8, b as u8, a as u8)
    }
}

/// Visible UI shell insets around an active WebView2 rectangle (all in physical pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleInsets {
    pub left: usize,
    pub right: usize,
    pub top: usize,
    pub bottom: usize,
}

/// Ultra-lightweight pure-Rust CPU 2D renderer for `egui 0.38` over `softbuffer 0.4`.
/// Eliminates GPU driver heaps (~250 MB RAM savings on Windows) while WebView2 keeps full GPU acceleration.
pub struct SoftRenderer {
    _context: SoftContext<Arc<Window>>,
    surface: SoftSurface<Arc<Window>, Arc<Window>>,
    width: usize,
    height: usize,
    theme_mode: ThemeMode,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    textures: HashMap<TextureId, SoftTexture>,
}

impl SoftRenderer {
    pub fn new(window: Arc<Window>, initial_mode: ThemeMode) -> Self {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let context = SoftContext::new(Arc::clone(&window))
            .expect("Falha ao inicializar contexto softbuffer nativo");
        let mut surface = SoftSurface::new(&context, Arc::clone(&window))
            .expect("Falha ao criar superfície softbuffer");
        let _ = surface.resize(
            NonZeroU32::new(width).expect("nonzero width"),
            NonZeroU32::new(height).expect("nonzero height"),
        );

        let egui_ctx = egui::Context::default();
        theme::install_fonts(&egui_ctx);
        theme::apply_ferrum_style(&egui_ctx, initial_mode);

        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(2048),
        );

        Self {
            _context: context,
            surface,
            width: width as usize,
            height: height as usize,
            theme_mode: initial_mode,
            egui_ctx,
            egui_state,
            textures: HashMap::new(),
        }
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
        theme::apply_ferrum_style(&self.egui_ctx, mode);
    }

    pub fn handle_window_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        let response = self.egui_state.on_window_event(window, event);
        if response.repaint {
            window.request_redraw();
        }
        response.consumed
    }

    pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width == 0 || new_size.height == 0 {
            return;
        }
        self.width = new_size.width as usize;
        self.height = new_size.height as usize;
        if let (Some(w), Some(h)) = (
            NonZeroU32::new(new_size.width),
            NonZeroU32::new(new_size.height),
        ) {
            let _ = self.surface.resize(w, h);
        }
    }

    /// Renders a single egui frame into the native Win32 DIB buffer.
    /// When `visible_insets` is `Some(...)` (a WebView2 tab is active), only the left sidebar
    /// and any docked top/bottom bars are cleared and rasterized.
    pub fn render<F>(
        &mut self,
        window: &Window,
        visible_insets: Option<VisibleInsets>,
        mut build_ui: F,
    ) -> Duration
    where
        F: FnMut(&mut egui::Ui),
    {
        let raw_input = self.egui_state.take_egui_input(window);
        let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
            build_ui(ui);
        });

        self.egui_state
            .handle_platform_output(window, full_output.platform_output);

        let repaint_delay = full_output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|vo| vo.repaint_delay)
            .unwrap_or(Duration::MAX);

        let mut textures_delta = full_output.textures_delta;
        for (id, deltas) in textures_delta.set.drain() {
            for delta in deltas {
                if let Some(pos) = delta.pos {
                    if let Some(tex) = self.textures.get_mut(&id) {
                        tex.patch(pos, &delta.image);
                    }
                } else {
                    self.textures.insert(id, SoftTexture::from_image(&delta.image));
                }
            }
        }

        let primitives = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        if self.width > 0
            && self.height > 0
            && let Ok(mut buffer) = self.surface.buffer_mut()
        {
            let expected = self.width * self.height;
            if buffer.len() >= expected {
                let fb = &mut buffer[..expected];
                let clear = pack_rgb(Palette::for_mode(self.theme_mode).bg_base);
                clear_insets(fb, self.width, self.height, visible_insets, clear);

                rasterize_primitives(
                    fb,
                    self.width,
                    self.height,
                    full_output.pixels_per_point,
                    visible_insets,
                    &primitives,
                    &self.textures,
                );
                let _ = buffer.present();
            }
        }

        for id in textures_delta.free.drain() {
            self.textures.remove(&id);
        }

        repaint_delay
    }
}

#[inline(always)]
fn pack_rgb(c: Color32) -> u32 {
    ((c.r() as u32) << 16) | ((c.g() as u32) << 8) | (c.b() as u32)
}

#[inline(always)]
fn blend_premul(dst_rgb: u32, sr: u8, sg: u8, sb: u8, sa: u8) -> u32 {
    if sa == 0 {
        return dst_rgb;
    }
    if sa == 255 {
        return ((sr as u32) << 16) | ((sg as u32) << 8) | (sb as u32);
    }
    let inv_a = (255 - sa) as u32;
    let dr = (dst_rgb >> 16) & 0xFF;
    let dg = (dst_rgb >> 8) & 0xFF;
    let db = dst_rgb & 0xFF;

    let or = (sr as u32 + ((dr * inv_a + 127) / 255)).min(255);
    let og = (sg as u32 + ((dg * inv_a + 127) / 255)).min(255);
    let ob = (sb as u32 + ((db * inv_a + 127) / 255)).min(255);
    (or << 16) | (og << 8) | ob
}

#[inline(always)]
fn mul_color32(a: Color32, b: Color32) -> (u8, u8, u8, u8) {
    let r = ((a.r() as u32 * b.r() as u32 + 127) / 255) as u8;
    let g = ((a.g() as u32 * b.g() as u32 + 127) / 255) as u8;
    let bl = ((a.b() as u32 * b.b() as u32 + 127) / 255) as u8;
    let al = ((a.a() as u32 * b.a() as u32 + 127) / 255) as u8;
    (r, g, bl, al)
}

fn clear_insets(
    fb: &mut [u32],
    w: usize,
    h: usize,
    visible_insets: Option<VisibleInsets>,
    clear_color: u32,
) {
    match visible_insets {
        None => fb.fill(clear_color),
        Some(insets) => {
            let left_w = insets.left.min(w);
            let right_w = insets.right.min(w.saturating_sub(left_w));
            let right_x = w.saturating_sub(right_w);
            let top_rows = insets.top.min(h);
            let bot_rows = insets.bottom.min(h.saturating_sub(top_rows));
            let mid_end = h.saturating_sub(bot_rows);

            if top_rows > 0 {
                fb[..top_rows * w].fill(clear_color);
            }
            if left_w > 0 || right_w > 0 {
                for y in top_rows..mid_end {
                    let row_start = y * w;
                    if left_w > 0 {
                        fb[row_start..row_start + left_w].fill(clear_color);
                    }
                    if right_w > 0 {
                        fb[row_start + right_x..row_start + w].fill(clear_color);
                    }
                }
            }
            if bot_rows > 0 {
                fb[mid_end * w..h * w].fill(clear_color);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct PixelClip {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl PixelClip {
    fn from_egui(clip: egui::Rect, ppp: f32, w: usize, h: usize) -> Option<Self> {
        let x0 = (clip.min.x * ppp).floor().max(0.0) as usize;
        let y0 = (clip.min.y * ppp).floor().max(0.0) as usize;
        let x1 = (clip.max.x * ppp).ceil().min(w as f32).max(0.0) as usize;
        let y1 = (clip.max.y * ppp).ceil().min(h as f32).max(0.0) as usize;
        if x0 < x1 && y0 < y1 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }

    fn intersect_rect(self, rx0: usize, ry0: usize, rx1: usize, ry1: usize) -> Option<Self> {
        let x0 = self.x0.max(rx0);
        let y0 = self.y0.max(ry0);
        let x1 = self.x1.min(rx1);
        let y1 = self.y1.min(ry1);
        if x0 < x1 && y0 < y1 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }
}

fn rasterize_primitives(
    fb: &mut [u32],
    w: usize,
    h: usize,
    ppp: f32,
    visible_insets: Option<VisibleInsets>,
    primitives: &[ClippedPrimitive],
    textures: &HashMap<TextureId, SoftTexture>,
) {
    for prim in primitives {
        let Some(base_clip) = PixelClip::from_egui(prim.clip_rect, ppp, w, h) else {
            continue;
        };

        let Primitive::Mesh(mesh) = &prim.primitive else {
            continue;
        };
        if mesh.indices.len() < 3 || mesh.vertices.is_empty() {
            continue;
        }
        let tex = textures.get(&mesh.texture_id);

        match visible_insets {
            None => rasterize_mesh(fb, w, ppp, base_clip, mesh, tex),
            Some(insets) => {
                let left_w = insets.left.min(w);
                let right_w = insets.right.min(w.saturating_sub(left_w));
                let right_x = w.saturating_sub(right_w);
                let top_h = insets.top.min(h);
                let bot_h = insets.bottom.min(h.saturating_sub(top_h));
                let bot_y = h.saturating_sub(bot_h);

                // Region 1: Full-height left sidebar [0..left_w, 0..h]
                if left_w > 0
                    && let Some(c) = base_clip.intersect_rect(0, 0, left_w, h)
                {
                    rasterize_mesh(fb, w, ppp, c, mesh, tex);
                }
                // Region 2: Full-height right Kit Dev dock [right_x..w, 0..h]
                if right_w > 0
                    && let Some(c) = base_clip.intersect_rect(right_x, 0, w, h)
                {
                    rasterize_mesh(fb, w, ppp, c, mesh, tex);
                }
                // Region 3: Docked top bar between sidebars [left_w..right_x, 0..top_h]
                if top_h > 0
                    && left_w < right_x
                    && let Some(c) = base_clip.intersect_rect(left_w, 0, right_x, top_h)
                {
                    rasterize_mesh(fb, w, ppp, c, mesh, tex);
                }
                // Region 4: Docked bottom bar between sidebars [left_w..right_x, bot_y..h]
                if bot_h > 0
                    && left_w < right_x
                    && let Some(c) = base_clip.intersect_rect(left_w, bot_y, right_x, h)
                {
                    rasterize_mesh(fb, w, ppp, c, mesh, tex);
                }
            }
        }
    }
}

fn rasterize_mesh(
    fb: &mut [u32],
    w: usize,
    ppp: f32,
    clip: PixelClip,
    mesh: &Mesh,
    tex: Option<&SoftTexture>,
) {
    let indices = &mesh.indices;
    let verts = &mesh.vertices;
    let mut i = 0;

    while i + 2 < indices.len() {
        // Fast-path: detect axis-aligned quad pairs (glyphs, rectangles, borders, grid lines)
        if i + 5 < indices.len()
            && let Some(quad) = detect_axis_aligned_quad(verts, &indices[i..i + 6], ppp)
        {
            draw_quad(fb, w, clip, quad, tex);
            i += 6;
            continue;
        }

        let v0 = verts[indices[i] as usize];
        let v1 = verts[indices[i + 1] as usize];
        let v2 = verts[indices[i + 2] as usize];
        draw_triangle(fb, w, ppp, clip, v0, v1, v2, tex);
        i += 3;
    }
}

struct QuadSpec {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    color: Color32,
    untextured: bool,
}

fn detect_axis_aligned_quad(verts: &[Vertex], idx: &[u32], ppp: f32) -> Option<QuadSpec> {
    // Collect unique vertex indices among the 6 indices (must be exactly 4 corners)
    let mut uniq = [0u32; 4];
    let mut count = 0usize;
    for &id in idx {
        if !uniq[..count].contains(&id) {
            if count == 4 {
                return None;
            }
            uniq[count] = id;
            count += 1;
        }
    }
    if count != 4 {
        return None;
    }

    let corners = [
        verts[uniq[0] as usize],
        verts[uniq[1] as usize],
        verts[uniq[2] as usize],
        verts[uniq[3] as usize],
    ];

    let color = corners[0].color;
    if corners[1..].iter().any(|c| c.color != color) {
        return None;
    }

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for c in &corners {
        let px = c.pos.x * ppp;
        let py = c.pos.y * ppp;
        min_x = min_x.min(px);
        max_x = max_x.max(px);
        min_y = min_y.min(py);
        max_y = max_y.max(py);
    }

    // Verify every corner sits exactly on one of the 4 bounding box corners
    let eps = 0.01;
    let mut tl_uv = None;
    let mut br_uv = None;
    let mut tr_uv = None;
    let mut bl_uv = None;

    for c in &corners {
        let px = c.pos.x * ppp;
        let py = c.pos.y * ppp;
        let left = (px - min_x).abs() < eps;
        let right = (px - max_x).abs() < eps;
        let top = (py - min_y).abs() < eps;
        let bottom = (py - max_y).abs() < eps;
        match (left, right, top, bottom) {
            (true, _, true, _) => tl_uv = Some(c.uv),
            (_, true, true, _) => tr_uv = Some(c.uv),
            (true, _, _, true) => bl_uv = Some(c.uv),
            (_, true, _, true) => br_uv = Some(c.uv),
            _ => return None,
        }
    }

    let (tl, tr, bl, br) = (tl_uv?, tr_uv?, bl_uv?, br_uv?);
    // Ensure non-rotated UVs
    if (tl.x - bl.x).abs() > 1e-5
        || (tr.x - br.x).abs() > 1e-5
        || (tl.y - tr.y).abs() > 1e-5
        || (bl.y - br.y).abs() > 1e-5
    {
        return None;
    }

    let untextured = tl.x == 0.0 && tl.y == 0.0 && br.x == 0.0 && br.y == 0.0;

    Some(QuadSpec {
        x0: min_x,
        y0: min_y,
        x1: max_x,
        y1: max_y,
        u0: tl.x,
        v0: tl.y,
        u1: br.x,
        v1: br.y,
        color,
        untextured,
    })
}

fn draw_quad(
    fb: &mut [u32],
    w: usize,
    clip: PixelClip,
    q: QuadSpec,
    tex: Option<&SoftTexture>,
) {
    let x0 = (q.x0 + 0.5).floor().max(clip.x0 as f32) as usize;
    let x1 = (q.x1 + 0.5).floor().min(clip.x1 as f32) as usize;
    let y0 = (q.y0 + 0.5).floor().max(clip.y0 as f32) as usize;
    let y1 = (q.y1 + 0.5).floor().min(clip.y1 as f32) as usize;

    if x0 >= x1 || y0 >= y1 {
        return;
    }

    if q.untextured || tex.is_none() {
        let c = q.color;
        if c.a() == 255 {
            let packed = pack_rgb(c);
            for y in y0..y1 {
                let row = y * w;
                fb[row + x0..row + x1].fill(packed);
            }
        } else if c.a() > 0 {
            for y in y0..y1 {
                let row = y * w;
                for px in &mut fb[row + x0..row + x1] {
                    *px = blend_premul(*px, c.r(), c.g(), c.b(), c.a());
                }
            }
        }
        return;
    }

    let tex = tex.expect("checked Some");
    let inv_dx = if (q.x1 - q.x0).abs() > 1e-6 {
        (q.u1 - q.u0) / (q.x1 - q.x0)
    } else {
        0.0
    };
    let inv_dy = if (q.y1 - q.y0).abs() > 1e-6 {
        (q.v1 - q.v0) / (q.y1 - q.y0)
    } else {
        0.0
    };

    for y in y0..y1 {
        let v = q.v0 + (y as f32 + 0.5 - q.y0) * inv_dy;
        let row = y * w;
        let mut u = q.u0 + (x0 as f32 + 0.5 - q.x0) * inv_dx;
        for x in x0..x1 {
            let sample = tex.sample_bilinear(u, v);
            let (sr, sg, sb, sa) = mul_color32(q.color, sample);
            if sa > 0 {
                fb[row + x] = blend_premul(fb[row + x], sr, sg, sb, sa);
            }
            u += inv_dx;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_triangle(
    fb: &mut [u32],
    w: usize,
    ppp: f32,
    clip: PixelClip,
    v0: Vertex,
    mut v1: Vertex,
    mut v2: Vertex,
    tex: Option<&SoftTexture>,
) {
    let x0 = v0.pos.x * ppp;
    let y0 = v0.pos.y * ppp;
    let mut x1 = v1.pos.x * ppp;
    let mut y1 = v1.pos.y * ppp;
    let mut x2 = v2.pos.x * ppp;
    let mut y2 = v2.pos.y * ppp;

    let mut area = edge_fn(x0, y0, x1, y1, x2, y2);
    if area.abs() < 1e-5 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y1, &mut y2);
        std::mem::swap(&mut v1, &mut v2);
        area = -area;
    }
    let inv_area = 1.0 / area;

    let min_x = x0.min(x1).min(x2).floor().max(clip.x0 as f32) as usize;
    let max_x = x0.max(x1).max(x2).ceil().min(clip.x1 as f32) as usize;
    let min_y = y0.min(y1).min(y2).floor().max(clip.y0 as f32) as usize;
    let max_y = y0.max(y1).max(y2).ceil().min(clip.y1 as f32) as usize;

    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let untextured = tex.is_none()
        || (v0.uv.x == 0.0
            && v0.uv.y == 0.0
            && v1.uv.x == 0.0
            && v1.uv.y == 0.0
            && v2.uv.x == 0.0
            && v2.uv.y == 0.0);
    let uniform_color = v0.color == v1.color && v1.color == v2.color;

    // Edge equation partial derivatives: ∂(edge_fn)/∂x = by - ay, ∂(edge_fn)/∂y = ax - bx
    let step_x0 = y2 - y1;
    let step_y0 = x1 - x2;
    let step_x1 = y0 - y2;
    let step_y1 = x2 - x0;
    let step_x2 = y1 - y0;
    let step_y2 = x0 - x1;

    let sx = min_x as f32 + 0.5;
    let sy = min_y as f32 + 0.5;

    let mut row_w0 = edge_fn(x1, y1, x2, y2, sx, sy);
    let mut row_w1 = edge_fn(x2, y2, x0, y0, sx, sy);
    let mut row_w2 = edge_fn(x0, y0, x1, y1, sx, sy);

    for y in min_y..max_y {
        let mut w0 = row_w0;
        let mut w1 = row_w1;
        let mut w2 = row_w2;
        let row = y * w;

        for x in min_x..max_x {
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                let b0 = w0 * inv_area;
                let b1 = w1 * inv_area;
                let b2 = w2 * inv_area;

                let vcol = if uniform_color {
                    v0.color
                } else {
                    Color32::from_rgba_premultiplied(
                        (v0.color.r() as f32 * b0 + v1.color.r() as f32 * b1 + v2.color.r() as f32 * b2).round() as u8,
                        (v0.color.g() as f32 * b0 + v1.color.g() as f32 * b1 + v2.color.g() as f32 * b2).round() as u8,
                        (v0.color.b() as f32 * b0 + v1.color.b() as f32 * b1 + v2.color.b() as f32 * b2).round() as u8,
                        (v0.color.a() as f32 * b0 + v1.color.a() as f32 * b1 + v2.color.a() as f32 * b2).round() as u8,
                    )
                };

                let (sr, sg, sb, sa) = if untextured {
                    (vcol.r(), vcol.g(), vcol.b(), vcol.a())
                } else {
                    let u = v0.uv.x * b0 + v1.uv.x * b1 + v2.uv.x * b2;
                    let v = v0.uv.y * b0 + v1.uv.y * b1 + v2.uv.y * b2;
                    let sample = tex.expect("checked Some").sample_bilinear(u, v);
                    mul_color32(vcol, sample)
                };

                if sa > 0 {
                    fb[row + x] = blend_premul(fb[row + x], sr, sg, sb, sa);
                }
            }
            w0 += step_x0;
            w1 += step_x1;
            w2 += step_x2;
        }
        row_w0 += step_y0;
        row_w1 += step_y1;
        row_w2 += step_y2;
    }
}

#[inline(always)]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn blends_premultiplied_alpha_accurately() {
        let bg = 0x0010_2030;
        assert_eq!(blend_premul(bg, 0, 0, 0, 0), bg);
        assert_eq!(blend_premul(bg, 200, 245, 66, 255), 0x00C8_F542);
        // 50% white premultiplied over black -> ~128 gray
        let mid = blend_premul(0x0000_0000, 128, 128, 128, 128);
        assert_eq!(mid, 0x0080_8080);
    }

    #[test]
    fn rasterizes_clipped_solid_quad() {
        let mut fb = vec![0u32; 16 * 16];
        let mut mesh = Mesh::default();
        let col = Color32::from_rgb(200, 245, 66);
        mesh.vertices = vec![
            Vertex { pos: pos2(2.0, 2.0), uv: pos2(0.0, 0.0), color: col },
            Vertex { pos: pos2(10.0, 2.0), uv: pos2(0.0, 0.0), color: col },
            Vertex { pos: pos2(10.0, 10.0), uv: pos2(0.0, 0.0), color: col },
            Vertex { pos: pos2(2.0, 10.0), uv: pos2(0.0, 0.0), color: col },
        ];
        mesh.indices = vec![0, 1, 2, 0, 2, 3];

        let clip = PixelClip { x0: 4, y0: 4, x1: 8, y1: 8 };
        rasterize_mesh(&mut fb, 16, 1.0, clip, &mesh, None);

        assert_eq!(fb[3 * 16 + 3], 0);
        assert_eq!(fb[5 * 16 + 5], pack_rgb(col));
        assert_eq!(fb[9 * 16 + 9], 0);
    }

    #[test]
    fn clear_insets_skips_webview_region() {
        let mut fb = vec![0x00FF_FFFF; 20 * 20];
        clear_insets(
            &mut fb,
            20,
            20,
            Some(VisibleInsets {
                left: 5,
                right: 4,
                top: 3,
                bottom: 2,
            }),
            0x000B_0C0E,
        );
        assert_eq!(fb[0], 0x000B_0C0E); // top bar
        assert_eq!(fb[10 * 20 + 2], 0x000B_0C0E); // left sidebar
        assert_eq!(fb[10 * 20 + 10], 0x00FF_FFFF); // untouched WebView2 rect
        assert_eq!(fb[10 * 20 + 17], 0x000B_0C0E); // right Kit Dev dock
        assert_eq!(fb[19 * 20 + 12], 0x000B_0C0E); // bottom bar
    }

    #[test]
    fn rasterizes_general_triangle() {
        let mut fb = vec![0u32; 16 * 16];
        let col = Color32::from_rgb(246, 247, 242);
        let clip = PixelClip { x0: 0, y0: 0, x1: 16, y1: 16 };
        draw_triangle(
            &mut fb,
            16,
            1.0,
            clip,
            Vertex { pos: pos2(2.0, 2.0), uv: pos2(0.0, 0.0), color: col },
            Vertex { pos: pos2(14.0, 2.0), uv: pos2(0.0, 0.0), color: col },
            Vertex { pos: pos2(2.0, 14.0), uv: pos2(0.0, 0.0), color: col },
            None,
        );
        // Inside triangle (4, 4) -> filled; outside (12, 12) -> untouched
        assert_eq!(fb[4 * 16 + 4], pack_rgb(col));
        assert_eq!(fb[12 * 16 + 12], 0);
    }
}

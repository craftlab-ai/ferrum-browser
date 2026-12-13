use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Painter, Pos2, Rect,
    Shape, Stroke, Style, Theme, Visuals, epaint::Shadow,
};

/// Deterministic logical dimensions for the Stealth Monochrome Vertical Rail layout.
pub const SIDEBAR_WIDTH_EXPANDED: f32 = 224.0;
pub const SIDEBAR_WIDTH_COLLAPSED: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_setting(value: &str) -> Self {
        match value {
            "light" => Self::Light,
            _ => Self::Dark,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasBackdrop {
    Solid,
    #[default]
    Grid,
    Dots,
}

impl CanvasBackdrop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Grid => "grid",
            Self::Dots => "dots",
        }
    }

    pub fn from_setting(value: &str) -> Self {
        match value {
            "solid" => Self::Solid,
            "dots" => Self::Dots,
            _ => Self::Grid,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_base: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_hover: Color32,
    pub bg_input: Color32,
    pub border_line: Color32,
    pub border_subtle: Color32,
    pub border_hover: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub dim: Color32,
    pub tag_ink: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub accent_border: Color32,
    pub grid_line: Color32,
    pub dot_color: Color32,
}

impl Palette {
    pub const DARK: Self = Self {
        bg_base: Color32::from_rgb(11, 12, 14),         // #0B0C0E carbon black
        bg_surface: Color32::from_rgb(18, 19, 22),      // #121316 gunmetal sidebar
        bg_elevated: Color32::from_rgb(26, 28, 32),     // #1A1C20 active slate
        bg_hover: Color32::from_rgb(22, 24, 28),        // #16181C subtle hover
        bg_input: Color32::from_rgb(14, 15, 18),        // #0E0F12 recessed input
        border_line: Color32::from_rgb(36, 39, 45),     // #24272D hairline
        border_subtle: Color32::from_rgb(28, 30, 35),   // #1C1E23 index line
        border_hover: Color32::from_rgb(56, 60, 70),    // #383C46 hover line
        ink: Color32::from_rgb(240, 241, 243),          // #F0F1F3 titanium white
        muted: Color32::from_rgb(138, 144, 155),        // #8A909B brushed steel
        dim: Color32::from_rgb(90, 96, 107),            // #5A606B quiet metadata
        tag_ink: Color32::from_rgb(206, 210, 218),      // #CED2DA
        accent: Color32::from_rgb(240, 241, 243),       // #F0F1F3 white accent
        accent_ink: Color32::from_rgb(11, 12, 14),      // #0B0C0E
        accent_border: Color32::from_rgb(92, 98, 110),  // #5C626E
        grid_line: Color32::from_rgba_premultiplied(9, 9, 9, 9),
        dot_color: Color32::from_rgba_premultiplied(17, 17, 17, 18),
    };

    pub const LIGHT: Self = Self {
        bg_base: Color32::from_rgb(250, 250, 250),      // #FAFAFA architectural white
        bg_surface: Color32::from_rgb(242, 243, 245),   // #F2F3F5 machined light rail
        bg_elevated: Color32::from_rgb(255, 255, 255),  // #FFFFFF crisp active tab
        bg_hover: Color32::from_rgb(233, 234, 238),     // #E9EAEE subtle hover
        bg_input: Color32::from_rgb(255, 255, 255),     // #FFFFFF input
        border_line: Color32::from_rgb(220, 222, 228),  // #DCDCE4 hairline
        border_subtle: Color32::from_rgb(232, 233, 237),// #E8E9ED index line
        border_hover: Color32::from_rgb(186, 190, 199), // #BABEC7 hover line
        ink: Color32::from_rgb(17, 18, 20),             // #111214 matte black ink
        muted: Color32::from_rgb(95, 100, 112),         // #5F6470 cool slate
        dim: Color32::from_rgb(140, 145, 157),          // #8C919D subtle index
        tag_ink: Color32::from_rgb(46, 49, 56),         // #2E3138
        accent: Color32::from_rgb(17, 18, 20),          // #111214 black accent
        accent_ink: Color32::from_rgb(255, 255, 255),   // #FFFFFF
        accent_border: Color32::from_rgb(122, 128, 142),// #7A808E
        grid_line: Color32::from_rgba_premultiplied(1, 1, 1, 13),
        dot_color: Color32::from_rgba_premultiplied(2, 2, 2, 26),
    };

    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::DARK,
            ThemeMode::Light => Self::LIGHT,
        }
    }
}

const CRAFTLAB_SANS: &[u8] = include_bytes!("../../assets/fonts/sans.ttf");
const CRAFTLAB_MONO: &[u8] = include_bytes!("../../assets/fonts/mono.ttf");

pub fn apply_ferrum_style(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    visuals.panel_fill = p.bg_base;
    visuals.window_fill = p.bg_surface;
    visuals.faint_bg_color = p.bg_surface;
    visuals.extreme_bg_color = p.bg_input;
    visuals.override_text_color = Some(p.ink);
    visuals.hyperlink_color = p.ink;
    visuals.selection.bg_fill = match mode {
        ThemeMode::Dark => Color32::from_rgba_unmultiplied(240, 241, 243, 45),
        ThemeMode::Light => Color32::from_rgba_unmultiplied(17, 18, 20, 32),
    };
    visuals.selection.stroke = Stroke::new(1.0, p.accent_border);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_line);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);

    visuals.widgets.inactive.bg_fill = p.bg_surface;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.muted);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = p.bg_elevated;
    visuals.widgets.hovered.weak_bg_fill = p.bg_elevated;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.ink);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = p.bg_elevated;
    visuals.widgets.active.weak_bg_fill = p.bg_elevated;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.ink);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = Margin::same(0);
    style.interaction.tooltip_delay = 0.4;

    let egui_theme = match mode {
        ThemeMode::Dark => Theme::Dark,
        ThemeMode::Light => Theme::Light,
    };
    ctx.set_theme(egui_theme);
    ctx.set_style_of(egui_theme, style.clone());
    ctx.set_global_style(style);
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "craftlab_sans".to_owned(),
        Arc::new(FontData::from_static(CRAFTLAB_SANS)),
    );
    fonts.font_data.insert(
        "craftlab_mono".to_owned(),
        Arc::new(FontData::from_static(CRAFTLAB_MONO)),
    );

    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "craftlab_sans".to_owned());
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        family.insert(0, "craftlab_mono".to_owned());
    }

    #[cfg(target_os = "windows")]
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert(
            "segoe_sym".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            let pos = usize::min(1, family.len());
            family.insert(pos, "segoe_sym".to_owned());
        }
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            let pos = usize::min(1, family.len());
            family.insert(pos, "segoe_sym".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

/// Draws the selected Stealth Monochrome canvas backdrop (`Solid`, `Grid` 36px, or `Dots` 32px).
pub fn draw_canvas_backdrop(
    painter: &Painter,
    rect: Rect,
    backdrop: CanvasBackdrop,
    palette: &Palette,
) {
    match backdrop {
        CanvasBackdrop::Solid => {}
        CanvasBackdrop::Grid => {
            let step = 36.0;
            let grid_stroke = Stroke::new(1.0, palette.grid_line);

            let mut x = (rect.left() / step).ceil() * step;
            while x < rect.right() {
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    grid_stroke,
                );
                x += step;
            }

            let mut y = (rect.top() / step).ceil() * step;
            while y < rect.bottom() {
                painter.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    grid_stroke,
                );
                y += step;
            }
        }
        CanvasBackdrop::Dots => {
            let step = 32.0;
            let mut y = (rect.top() / step).ceil() * step;
            while y < rect.bottom() {
                let mut x = (rect.left() / step).ceil() * step;
                while x < rect.right() {
                    painter.rect_filled(
                        Rect::from_center_size(Pos2::new(x, y), egui::vec2(1.5, 1.5)),
                        CornerRadius::ZERO,
                        palette.dot_color,
                    );
                    x += step;
                }
                y += step;
            }
        }
    }
}

/// Draws the monochrome geometric CL monogram adapting seamlessly to Dark or Light mode.
pub fn draw_craftlab_mark(painter: &Painter, rect: Rect, border: bool, palette: &Palette) {
    let rounding = (rect.width() * (108.0 / 512.0)).round().clamp(4.0, 12.0) as u8;
    painter.rect(
        rect,
        CornerRadius::same(rounding),
        palette.bg_base,
        if border {
            Stroke::new(1.0, palette.border_line)
        } else {
            Stroke::NONE
        },
        egui::StrokeKind::Inside,
    );

    let pt = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            rect.left() + (x / 512.0) * rect.width(),
            rect.top() + (y / 512.0) * rect.height(),
        )
    };
    let box_rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> Rect {
        Rect::from_min_max(pt(x0, y0), pt(x1, y1))
    };

    painter.rect_filled(
        box_rect(168.0, 116.0, 394.0, 168.0),
        CornerRadius::ZERO,
        palette.ink,
    );
    painter.rect_filled(
        box_rect(168.0, 344.0, 394.0, 396.0),
        CornerRadius::ZERO,
        palette.ink,
    );
    painter.add(Shape::convex_polygon(
        vec![
            pt(168.0, 116.0),
            pt(190.0, 168.0),
            pt(170.0, 188.0),
            pt(118.0, 166.0),
        ],
        palette.ink,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![
            pt(118.0, 166.0),
            pt(170.0, 188.0),
            pt(170.0, 324.0),
            pt(118.0, 346.0),
        ],
        palette.ink,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![
            pt(118.0, 346.0),
            pt(170.0, 324.0),
            pt(190.0, 344.0),
            pt(168.0, 396.0),
        ],
        palette.ink,
        Stroke::NONE,
    ));

    painter.rect_filled(
        box_rect(226.0, 208.0, 274.0, 324.0),
        CornerRadius::ZERO,
        palette.ink,
    );
    painter.rect_filled(
        box_rect(226.0, 276.0, 394.0, 324.0),
        CornerRadius::ZERO,
        palette.ink,
    );
    painter.rect_filled(
        box_rect(320.0, 208.0, 394.0, 258.0),
        CornerRadius::ZERO,
        palette.muted,
    );
}

#[cfg(test)]
mod tests {
    use super::{CanvasBackdrop, ThemeMode};

    #[test]
    fn theme_mode_roundtrip_and_toggle() {
        assert_eq!(ThemeMode::default(), ThemeMode::Dark);
        assert_eq!(ThemeMode::from_setting("light"), ThemeMode::Light);
        assert_eq!(ThemeMode::from_setting("dark"), ThemeMode::Dark);
        assert_eq!(ThemeMode::from_setting("unknown"), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
    }

    #[test]
    fn backdrop_roundtrip_defaults_to_grid() {
        assert_eq!(CanvasBackdrop::default(), CanvasBackdrop::Grid);
        assert_eq!(CanvasBackdrop::from_setting("solid"), CanvasBackdrop::Solid);
        assert_eq!(CanvasBackdrop::from_setting("grid"), CanvasBackdrop::Grid);
        assert_eq!(CanvasBackdrop::from_setting("dots"), CanvasBackdrop::Dots);
        assert_eq!(CanvasBackdrop::from_setting("other"), CanvasBackdrop::Grid);
    }
}

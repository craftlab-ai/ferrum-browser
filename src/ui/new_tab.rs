use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, Vec2,
};

use crate::browser::omnibox::{SearchEngine, display_host};
use crate::browser::win_chrome::local_clock_strings;
use crate::storage::db::{BookmarkEntry, SpeedDialEntry};
use crate::ui::chrome::UiAction;
use crate::ui::theme::{self, CanvasBackdrop, Palette};

#[derive(Default)]
pub struct AddShortcutDraft {
    pub open: bool,
    pub title: String,
    pub url: String,
}

pub struct NewTabView<'a> {
    pub speed_dial: &'a [SpeedDialEntry],
    pub bookmarks: &'a [BookmarkEntry],
    pub search_engine: SearchEngine,
    pub backdrop: CanvasBackdrop,
    pub palette: &'a Palette,
}

/// A3 Stealth Monochrome Native New Tab Page (Dark & Light):
/// - Optional architectural grid, dots, or solid backdrop (no ruler ornament)
/// - Crisp monospace local clock & PT-BR date
/// - Single hairline-bordered command bar defaulting to Google
/// - Clean two-column typographic `01–06` quick index
pub fn render_new_tab_page(
    ui: &mut egui::Ui,
    search_draft: &mut String,
    add_draft: &mut AddShortcutDraft,
    view: &NewTabView<'_>,
    actions: &mut Vec<UiAction>,
) {
    let p = view.palette;

    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.bg_base).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let full_rect = ui.max_rect();
            theme::draw_canvas_backdrop(ui.painter(), full_rect, view.backdrop, p);

            let (time_str, date_str) = local_clock_strings();

            let col_width = (full_rect.width() - 80.0).clamp(440.0, 560.0);
            let side_pad = ((full_rect.width() - col_width) * 0.5).max(24.0);
            let block_h = if add_draft.open { 420.0 } else { 360.0 };
            let top_pad = ((full_rect.height() - block_h) * 0.44).clamp(42.0, 180.0);

            let content_rect = Rect::from_min_max(
                Pos2::new(full_rect.left() + side_pad, full_rect.top() + top_pad),
                Pos2::new(
                    full_rect.left() + side_pad + col_width,
                    full_rect.bottom() - 20.0,
                ),
            );

            let mut col = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::Center)),
            );
            col.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

            // Large Swiss monospace clock + date
            col.label(
                RichText::new(time_str)
                    .font(FontId::monospace(56.0))
                    .color(p.ink),
            );
            col.label(
                RichText::new(date_str)
                    .font(FontId::monospace(12.0))
                    .color(p.muted),
            );

            col.add_space(26.0);

            // Centered hairline-bordered Search / URL bar
            let bar_w = (col_width - 28.0).clamp(360.0, 510.0);
            let hint_text = format!(
                "Pesquisar no {} ou digitar URL...",
                view.search_engine.label()
            );
            Frame::new()
                .fill(p.bg_input)
                .stroke(Stroke::new(1.0, p.border_line))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 9))
                .show(&mut col, |ui| {
                    ui.set_width(bar_w - 28.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let input_w = (ui.available_width() - 62.0).max(120.0);
                        let response = ui.add_sized(
                            Vec2::new(input_w, 26.0),
                            TextEdit::singleline(search_draft)
                                .frame(Frame::NONE)
                                .font(FontId::proportional(14.0))
                                .hint_text(hint_text),
                        );

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(view.search_engine.short_code())
                                        .font(FontId::monospace(10.0))
                                        .color(p.dim),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(26.0, 24.0)),
                            )
                            .clicked()
                        {
                            actions.push(UiAction::ToggleSearchEngine);
                        }

                        let go_clicked = ui
                            .add(
                                egui::Button::new(RichText::new("→").size(15.0).color(p.ink))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(26.0, 24.0)),
                            )
                            .clicked();

                        let enter_pressed = response.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));

                        if (enter_pressed || go_clicked) && !search_draft.trim().is_empty() {
                            actions.push(UiAction::NavigateInput(search_draft.clone()));
                            search_draft.clear();
                        }
                    });
                });

            col.add_space(28.0);

            // Clean two-column Swiss typographic index list (`01`..`06`)
            let col_gap = 34.0;
            let item_w = ((col_width - col_gap) * 0.5).max(180.0);
            let max_items = view.speed_dial.len().min(8);
            let split = max_items.div_ceil(2);
            let left_items = &view.speed_dial[..split];
            let right_items = &view.speed_dial[split..max_items];

            col.horizontal(|ui| {
                ui.set_width(col_width);
                ui.spacing_mut().item_spacing.x = col_gap;

                ui.vertical(|ui| {
                    ui.set_width(item_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, item) in left_items.iter().enumerate() {
                        render_index_row(ui, i + 1, item, item_w, p, actions);
                    }
                });

                ui.vertical(|ui| {
                    ui.set_width(item_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, item) in right_items.iter().enumerate() {
                        render_index_row(ui, split + i + 1, item, item_w, p, actions);
                    }
                });
            });

            // Discreet inline "+ adicionar atalho" editor
            col.add_space(10.0);
            if add_draft.open {
                Frame::new()
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_line))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(&mut col, |ui| {
                        ui.set_width(col_width - 20.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add_sized(
                                Vec2::new(130.0, 24.0),
                                TextEdit::singleline(&mut add_draft.title).hint_text("Título"),
                            );
                            let url_w = (ui.available_width() - 104.0).max(120.0);
                            ui.add_sized(
                                Vec2::new(url_w, 24.0),
                                TextEdit::singleline(&mut add_draft.url).hint_text("https://..."),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Salvar")
                                            .font(FontId::monospace(10.5))
                                            .strong()
                                            .color(p.accent_ink),
                                    )
                                    .fill(p.accent)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(62.0, 24.0)),
                                )
                                .clicked()
                                && !add_draft.url.trim().is_empty()
                            {
                                let raw = add_draft.url.trim();
                                let final_url = if raw.contains("://") {
                                    raw.to_string()
                                } else {
                                    format!("https://{raw}")
                                };
                                actions.push(UiAction::AddSpeedDial {
                                    title: add_draft.title.clone(),
                                    url: final_url,
                                    desc: String::new(),
                                });
                                add_draft.title.clear();
                                add_draft.url.clear();
                                add_draft.open = false;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").size(13.0).color(p.muted),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .min_size(Vec2::new(22.0, 24.0)),
                                )
                                .clicked()
                            {
                                add_draft.open = false;
                            }
                        });
                    });
            } else {
                col.horizontal(|ui| {
                    ui.set_width(col_width);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+ adicionar atalho")
                                    .font(FontId::monospace(10.5))
                                    .color(p.dim),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .min_size(Vec2::new(90.0, 20.0)),
                        )
                        .clicked()
                    {
                        add_draft.open = true;
                    }

                    if !view.bookmarks.is_empty() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for bm in view.bookmarks.iter().take(3) {
                                let label: String = bm.title.chars().take(14).collect();
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("★ {label}"))
                                                .font(FontId::monospace(10.0))
                                                .color(p.muted),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .min_size(Vec2::new(30.0, 20.0)),
                                    )
                                    .clicked()
                                {
                                    actions.push(UiAction::NavigateInput(bm.url.clone()));
                                }
                            }
                        });
                    }
                });
            }
        });
}

fn render_index_row(
    ui: &mut egui::Ui,
    ordinal: usize,
    item: &SpeedDialEntry,
    width: f32,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());

    let del_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 8.0, rect.center().y),
        Vec2::splat(16.0),
    );
    let del_id = ui.scope_id().with(("sd_del", item.id));
    let del_resp = ui.interact(del_rect, del_id, Sense::click());

    let hovered = response.hovered() || del_resp.hovered();
    let painter = ui.painter();

    let line_col = if hovered {
        p.border_hover
    } else {
        p.border_subtle
    };
    painter.line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, line_col),
    );

    painter.text(
        Pos2::new(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{ordinal:02}"),
        FontId::monospace(11.0),
        if hovered { p.muted } else { p.dim },
    );

    painter.text(
        Pos2::new(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &item.title,
        FontId::proportional(13.5),
        p.ink,
    );

    if hovered {
        painter.text(
            del_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            FontId::proportional(13.0),
            if del_resp.hovered() { p.ink } else { p.dim },
        );
    } else {
        let host = display_host(&item.url);
        painter.text(
            Pos2::new(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            host,
            FontId::monospace(11.0),
            p.dim,
        );
    }

    if del_resp.clicked() {
        actions.push(UiAction::DeleteSpeedDial(item.id));
    } else if response.clicked() {
        actions.push(UiAction::NavigateInput(item.url.clone()));
    }
}

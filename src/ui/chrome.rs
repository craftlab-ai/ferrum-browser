use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, Vec2,
    text::{CCursor, CCursorRange},
};

use crate::browser::omnibox::{NEW_TAB_URL, SETTINGS_URL};
use crate::browser::shield::{ShieldFeature, extract_host_slice};
use crate::browser::tab::{TabKind, TabMetadata};
use crate::dev::agent::{AgentExecMode, AiProvider};
use crate::events::{DownloadStatus, TabId};
use crate::storage::db::OmniboxSuggestion;
use crate::ui::theme::{self, CanvasBackdrop, Palette, ThemeMode};

pub const FIND_BAR_HEIGHT: f32 = 36.0;
pub const DOWNLOAD_BAR_HEIGHT: f32 = 38.0;
pub const BUG_BAR_HEIGHT: f32 = 36.0;

#[derive(Debug, Clone)]
pub struct BugReportNotice {
    pub file_name: String,
    pub path: String,
    pub error_count: usize,
    pub saved_ok: bool,
}

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: u64,
    pub file_name: String,
    pub path: String,
    pub received_bytes: u64,
    pub total_bytes: u64,
    pub status: DownloadStatus,
}

#[derive(Default)]
pub struct FindBarState {
    pub open: bool,
    pub query: String,
    pub request_focus: bool,
}

#[derive(Debug, Clone)]
pub enum UiAction {
    NewTab,
    NewPrivateTab,
    OpenSettings,
    OpenDefaultApps,
    ToggleSidebar,
    SelectTab(TabId),
    CloseTab(TabId),
    TogglePinTab(TabId),
    ToggleMuteTab(TabId),
    SuspendTab(TabId),
    SuspendAllInactive,
    Back,
    Forward,
    Reload,
    Stop,
    GoHome,
    NavigateInput(String),
    ToggleBookmark,
    ResetZoom,
    FindNext(String),
    FindPrev(String),
    CloseFind,
    CancelDownload(u64),
    RevealDownload(String),
    DismissDownloads,
    AddSpeedDial {
        title: String,
        url: String,
        desc: String,
    },
    DeleteSpeedDial(i64),
    ToggleSearchEngine,
    SetThemeMode(ThemeMode),
    ToggleThemeMode,
    SetBackdrop(CanvasBackdrop),
    ToggleRestoreSession,
    SetAutoSuspendMins(u64),
    ClearHistory,
    AddCustomShieldRule(String),
    RemoveCustomShieldRule(String),
    ToggleSiteAllowlist(String),
    ToggleShield,
    ToggleShieldFeature(ShieldFeature),
    ToggleDevTools,
    ToggleDevMode,
    ToggleDevPanel,
    OpenAgenticStudio,
    SetDevFullscreen(bool),
    SetAiProvider(AiProvider),
    SetAiModel(String),
    SetAgentExecMode(AgentExecMode),
    OpenAntigravityLogin,
    ToggleDevAutoPageCtx,
    SaveDevSettings,
    CaptureBugReport,
    DismissBugReport,
}

pub struct ChromeState<'a> {
    pub tabs: &'a [TabMetadata],
    pub active_tab_id: TabId,
    pub sidebar_collapsed: bool,
    pub theme_mode: ThemeMode,
    pub dev_mode_enabled: bool,
    pub dev_panel_open: bool,
    pub address_draft: &'a mut String,
    pub omnibox_has_focus: &'a mut bool,
    pub request_focus_omnibox: &'a mut bool,
    pub is_bookmarked: bool,
    pub site_allowlisted: bool,
    pub suggestions: &'a [OmniboxSuggestion],
    pub selected_suggestion: &'a mut Option<usize>,
    pub shield_enabled: bool,
    pub total_blocked: u64,
    pub suspendable_count: usize,
    pub console_error_count: usize,
}

/// Renders the A3 Stealth Monochrome vertical left sidebar (`224px` expanded / `48px` collapsed).
/// Returns its exact logical width so `ContentBounds` and `VisibleInsets` align pixel-perfectly.
pub fn render_left_sidebar(
    ui: &mut egui::Ui,
    state: &mut ChromeState<'_>,
    actions: &mut Vec<UiAction>,
) -> f32 {
    let p = Palette::for_mode(state.theme_mode);
    let width = if state.sidebar_collapsed {
        theme::SIDEBAR_WIDTH_COLLAPSED
    } else {
        theme::SIDEBAR_WIDTH_EXPANDED
    };

    let active_tab = state
        .tabs
        .iter()
        .find(|t| t.id == state.active_tab_id)
        .cloned();

    egui::Panel::left("ferrum_stealth_sidebar")
        .exact_size(width)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.bg_surface).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let full = ui.max_rect();
            ui.painter().line_segment(
                [
                    Pos2::new(full.right() - 0.5, full.top()),
                    Pos2::new(full.right() - 0.5, full.bottom()),
                ],
                Stroke::new(1.0, p.border_line),
            );

            if state.sidebar_collapsed {
                render_collapsed_rail(ui, state, active_tab.as_ref(), &p, actions);
            } else {
                render_expanded_sidebar(ui, state, active_tab.as_ref(), &p, actions);
            }
        });

    width
}

fn render_expanded_sidebar(
    ui: &mut egui::Ui,
    state: &mut ChromeState<'_>,
    active_tab: Option<&TabMetadata>,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let full = ui.max_rect();
    let footer_h = 42.0;
    let body_rect = Rect::from_min_max(
        Pos2::new(full.left() + 12.0, full.top() + 12.0),
        Pos2::new(full.right() - 12.0, full.bottom() - footer_h - 4.0),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(full.left(), full.bottom() - footer_h),
        Pos2::new(full.right() - 1.0, full.bottom()),
    );

    let is_loading = active_tab.is_some_and(|t| t.is_loading);
    let is_web = active_tab.is_some_and(|t| t.kind == TabKind::Web);
    let can_back = active_tab.is_some_and(|t| t.can_go_back);
    let can_forward = active_tab.is_some_and(|t| t.can_go_forward);
    let active_url = active_tab.map(|t| t.url.as_str()).unwrap_or(NEW_TAB_URL);

    let mut col = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    col.spacing_mut().item_spacing = Vec2::new(6.0, 10.0);
    let inner_w = body_rect.width();

    // Row 1: Monochrome CL mark (left) + minimal navigation arrows (right)
    col.horizontal(|ui| {
        ui.set_width(inner_w);
        let (mark_rect, mark_resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
        theme::draw_craftlab_mark(ui.painter(), mark_rect, false, p);
        if mark_resp.clicked() {
            actions.push(UiAction::GoHome);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if is_loading {
                if nav_icon_button(ui, "✕", true, p) {
                    actions.push(UiAction::Stop);
                }
            } else if nav_icon_button(ui, "↻", is_web, p) {
                actions.push(UiAction::Reload);
            }
            if nav_icon_button(ui, "→", can_forward, p) {
                actions.push(UiAction::Forward);
            }
            if nav_icon_button(ui, "←", can_back, p) {
                actions.push(UiAction::Back);
            }
        });
    });

    // Row 2: Recessed Omnibox inside sidebar
    let omnibox_id = col.make_persistent_id("ferrum_omnibox_input");
    let has_focus_now = col.ctx().memory(|m| m.has_focus(omnibox_id));
    let box_stroke = if has_focus_now {
        Stroke::new(1.0, p.accent_border)
    } else {
        Stroke::new(1.0, p.border_line)
    };

    let zoom_factor = active_tab.map(|t| t.zoom_factor).unwrap_or(1.0);
    let show_zoom = is_web && (zoom_factor - 1.0).abs() > 0.01;

    let url_frame_resp = Frame::new()
        .fill(p.bg_input)
        .stroke(box_stroke)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 6))
        .show(&mut col, |ui| {
            ui.set_width(inner_w - 18.0);
            ui.set_height(20.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let right_icons_w = match (is_web, show_zoom) {
                    (true, true) => 56.0,
                    (true, false) => 20.0,
                    _ => 0.0,
                };
                let text_w = (ui.available_width() - right_icons_w).max(60.0);
                let hint = if active_tab.is_some_and(|t| t.is_private) {
                    "private://newtab"
                } else {
                    "ferrum://newtab"
                };

                let output = TextEdit::singleline(state.address_draft)
                    .id(omnibox_id)
                    .frame(Frame::NONE)
                    .font(FontId::monospace(11.5))
                    .desired_width(text_w)
                    .hint_text(hint)
                    .show(ui);

                let response = output.response;

                if *state.request_focus_omnibox {
                    *state.request_focus_omnibox = false;
                    response.request_focus();
                    let char_len = state.address_draft.chars().count();
                    let mut edit_state = output.state;
                    edit_state.cursor.set_char_range(Some(CCursorRange::two(
                        CCursor::new(0),
                        CCursor::new(char_len),
                    )));
                    edit_state.store(ui.ctx(), omnibox_id);
                }

                if response.gained_focus() {
                    let char_len = state.address_draft.chars().count();
                    if let Some(mut edit_state) = TextEdit::load_state(ui.ctx(), omnibox_id) {
                        edit_state.cursor.set_char_range(Some(CCursorRange::two(
                            CCursor::new(0),
                            CCursor::new(char_len),
                        )));
                        edit_state.store(ui.ctx(), omnibox_id);
                    }
                }

                *state.omnibox_has_focus = response.has_focus();

                if response.has_focus() && !state.suggestions.is_empty() {
                    let count = state.suggestions.len();
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        *state.selected_suggestion = Some(match *state.selected_suggestion {
                            Some(idx) => (idx + 1) % count,
                            None => 0,
                        });
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        *state.selected_suggestion = Some(match *state.selected_suggestion {
                            Some(0) | None => count - 1,
                            Some(idx) => idx - 1,
                        });
                    }
                }

                if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    *state.address_draft = if active_url == NEW_TAB_URL {
                        String::new()
                    } else {
                        active_url.to_string()
                    };
                    *state.selected_suggestion = None;
                    response.surrender_focus();
                    *state.omnibox_has_focus = false;
                }

                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let target = state
                        .selected_suggestion
                        .and_then(|idx| state.suggestions.get(idx))
                        .map(|s| s.url.clone())
                        .unwrap_or_else(|| state.address_draft.clone());
                    *state.selected_suggestion = None;
                    actions.push(UiAction::NavigateInput(target));
                }

                if is_web {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let (star, star_col) = if state.is_bookmarked {
                            ("★", p.ink)
                        } else {
                            ("☆", p.dim)
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(star).size(12.0).color(star_col))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(16.0, 18.0)),
                            )
                            .clicked()
                        {
                            actions.push(UiAction::ToggleBookmark);
                        }
                        if show_zoom {
                            let pct = format!("{}%", (zoom_factor * 100.0).round() as i32);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(pct)
                                            .font(FontId::monospace(9.5))
                                            .color(p.ink),
                                    )
                                    .fill(p.bg_elevated)
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new(34.0, 16.0)),
                                )
                                .clicked()
                            {
                                actions.push(UiAction::ResetZoom);
                            }
                        }
                    });
                }
            });
        });

    // Subtle monochrome loading bar along bottom of URL box
    if is_loading {
        let r = url_frame_resp.response.rect;
        let t = col.ctx().input(|i| i.time) as f32;
        let seg_w = r.width() * 0.34;
        let travel = r.width() + seg_w;
        let x0 = r.left() + ((t * 210.0) % travel) - seg_w;
        let bar = Rect::from_min_max(
            Pos2::new(x0.max(r.left() + 4.0), r.bottom() - 1.5),
            Pos2::new((x0 + seg_w).min(r.right() - 4.0), r.bottom()),
        );
        col.painter().rect_filled(bar, CornerRadius::same(1), p.ink);
        col.ctx()
            .request_repaint_after(std::time::Duration::from_millis(20));
    }

    // Inline Autocomplete directly inside sidebar (never overlaps or resizes WebView2)
    if *state.omnibox_has_focus && !state.suggestions.is_empty() {
        Frame::new()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0, p.border_line))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(4, 4))
            .show(&mut col, |ui| {
                ui.set_width(inner_w - 8.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (idx, item) in state.suggestions.iter().enumerate() {
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::new(inner_w - 10.0, 26.0), Sense::click());
                    let selected = *state.selected_suggestion == Some(idx) || resp.hovered();
                    if selected {
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(5), p.bg_elevated);
                    }
                    let prefix = if item.is_bookmark { "★ " } else { "· " };
                    let label = format!("{prefix}{}", item.title);
                    let galley = ui.painter().layout_no_wrap(
                        label,
                        FontId::proportional(11.5),
                        if selected { p.ink } else { p.muted },
                    );
                    let text_rect = r.shrink2(Vec2::new(6.0, 3.0));
                    ui.painter().with_clip_rect(text_rect).galley(
                        Pos2::new(
                            text_rect.left(),
                            text_rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        p.ink,
                    );
                    if resp.clicked() {
                        *state.selected_suggestion = None;
                        actions.push(UiAction::NavigateInput(item.url.clone()));
                    }
                }
            });
    }

    // Hairline divider
    let (div_rect, _) = col.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
    col.painter().line_segment(
        [
            Pos2::new(full.left(), div_rect.center().y),
            Pos2::new(full.right() - 1.0, div_rect.center().y),
        ],
        Stroke::new(1.0, p.border_line),
    );

    // Row 3: Scrollable numbered vertical tabs (`01 Nova Aba`, `02 CraftLab AI`, ...)
    let bottom_actions_h = if state.suspendable_count >= 2 {
        66.0
    } else {
        38.0
    };
    let scroll_h = (col.available_height() - bottom_actions_h).max(60.0);
    egui::ScrollArea::vertical()
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(&mut col, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (idx, tab) in state.tabs.iter().enumerate() {
                let is_active = tab.id == state.active_tab_id;
                render_vertical_tab_row(
                    ui,
                    idx + 1,
                    tab,
                    is_active,
                    (inner_w, full.left()),
                    p,
                    actions,
                );
            }

            ui.add_space(4.0);
            let (add_rect, add_resp) =
                ui.allocate_exact_size(Vec2::new(inner_w, 30.0), Sense::click());
            if add_resp.hovered() {
                ui.painter()
                    .rect_filled(add_rect, CornerRadius::same(7), p.bg_hover);
            }
            let add_col = if add_resp.hovered() { p.ink } else { p.muted };
            ui.painter().text(
                Pos2::new(add_rect.left() + 10.0, add_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "+   Nova Aba",
                FontId::proportional(12.2),
                add_col,
            );
            if add_resp.clicked() {
                actions.push(UiAction::NewTab);
            }
        });

    if state.suspendable_count >= 2 {
        let (hib_rect, hib_resp) =
            col.allocate_exact_size(Vec2::new(inner_w, 22.0), Sense::click());
        if hib_resp.hovered() {
            col.painter()
                .rect_filled(hib_rect, CornerRadius::same(6), p.bg_hover);
        }
        col.painter().text(
            Pos2::new(hib_rect.left() + 8.0, hib_rect.center().y),
            egui::Align2::LEFT_CENTER,
            format!("HIBERNAR INATIVAS ({})", state.suspendable_count),
            FontId::monospace(9.5),
            if hib_resp.hovered() { p.ink } else { p.dim },
        );
        if hib_resp.clicked() {
            actions.push(UiAction::SuspendAllInactive);
        }
    }

    // Always-visible Capture Bug action button
    let (bug_rect, bug_resp) = col.allocate_exact_size(Vec2::new(inner_w, 26.0), Sense::click());
    col.painter().rect(
        bug_rect,
        CornerRadius::same(7),
        if bug_resp.hovered() {
            p.bg_hover
        } else {
            p.bg_elevated
        },
        Stroke::new(
            1.0,
            if bug_resp.hovered() || state.console_error_count > 0 {
                p.accent_border
            } else {
                p.border_line
            },
        ),
        egui::StrokeKind::Inside,
    );
    let bug_label = if state.console_error_count > 0 {
        format!("● CAPTURAR BUG ({})", state.console_error_count)
    } else {
        "⌖ CAPTURAR BUG".to_string()
    };
    col.painter().text(
        Pos2::new(bug_rect.left() + 10.0, bug_rect.center().y),
        egui::Align2::LEFT_CENTER,
        bug_label,
        FontId::monospace(9.8),
        if bug_resp.hovered() || state.console_error_count > 0 {
            p.ink
        } else {
            p.muted
        },
    );
    let bug_resp = bug_resp.on_hover_text(
        "Capturar relatório de bug (salva em disco e copia diagnóstico da aba + console)",
    );
    if bug_resp.clicked() {
        actions.push(UiAction::CaptureBugReport);
    }

    // Row 4: Whisper-quiet Monochrome Footer (Shield · Settings · Theme · DevTools · Collapse)
    ui.painter().line_segment(
        [
            Pos2::new(footer_rect.left(), footer_rect.top() + 0.5),
            Pos2::new(footer_rect.right(), footer_rect.top() + 0.5),
        ],
        Stroke::new(1.0, p.border_line),
    );

    let mut foot = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(footer_rect.shrink2(Vec2::new(10.0, 6.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    foot.spacing_mut().item_spacing.x = 6.0;

    let shield_effective = state.shield_enabled && !state.site_allowlisted;
    let shield_label = if !state.shield_enabled {
        "○".to_string()
    } else if state.site_allowlisted {
        "◌".to_string()
    } else if state.total_blocked > 0 {
        format!("◈ {}", state.total_blocked)
    } else {
        "◈".to_string()
    };
    let shield_btn = foot.add(
        egui::Button::new(
            RichText::new(shield_label)
                .font(FontId::monospace(12.0))
                .color(if shield_effective { p.ink } else { p.dim }),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(26.0, 26.0)),
    );
    if shield_effective {
        let dot_pos = Pos2::new(shield_btn.rect.right() - 4.0, shield_btn.rect.top() + 5.0);
        foot.painter().circle_filled(dot_pos, 2.2, p.ink);
    }
    if shield_btn.secondary_clicked() {
        if let Some(host) = extract_host_slice(active_url) {
            actions.push(UiAction::ToggleSiteAllowlist(host.to_string()));
        }
    } else if shield_btn.clicked() {
        actions.push(UiAction::ToggleShield);
    }

    // Settings icon
    let cfg_active = active_url == SETTINGS_URL;
    if foot
        .add(
            egui::Button::new(
                RichText::new("⚙")
                    .size(14.5)
                    .color(if cfg_active { p.ink } else { p.muted }),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(26.0, 26.0)),
        )
        .clicked()
    {
        actions.push(UiAction::OpenSettings);
    }

    // Quick Dark/Light Monochrome theme toggle (`◐`)
    if foot
        .add(
            egui::Button::new(RichText::new("◐").size(13.5).color(p.muted))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(26.0, 26.0)),
        )
        .clicked()
    {
        actions.push(UiAction::ToggleThemeMode);
    }

    // Quick Kit Dev workspace toggle when Kit Dev mode is enabled in Settings
    if state.dev_mode_enabled {
        if foot
            .add(
                egui::Button::new(
                    RichText::new("DEV")
                        .font(FontId::monospace(9.5))
                        .strong()
                        .color(if state.dev_panel_open {
                            p.accent_ink
                        } else {
                            p.ink
                        }),
                )
                .fill(if state.dev_panel_open {
                    p.accent
                } else {
                    p.bg_elevated
                })
                .stroke(Stroke::new(1.0, p.border_line))
                .corner_radius(CornerRadius::same(5))
                .min_size(Vec2::new(34.0, 22.0)),
            )
            .clicked()
        {
            actions.push(UiAction::ToggleDevPanel);
        }
    } else if is_web
        && foot
            .add(
                egui::Button::new(
                    RichText::new("</>")
                        .font(FontId::monospace(10.0))
                        .color(p.dim),
                )
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(26.0, 26.0)),
            )
            .clicked()
    {
        actions.push(UiAction::ToggleDevTools);
    }

    // Collapse Sidebar rail button (far right)
    foot.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if ui
            .add(
                egui::Button::new(
                    RichText::new("|←")
                        .font(FontId::monospace(11.5))
                        .color(p.muted),
                )
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(28.0, 26.0)),
            )
            .clicked()
        {
            actions.push(UiAction::ToggleSidebar);
        }
    });
}

fn render_vertical_tab_row(
    ui: &mut egui::Ui,
    ordinal: usize,
    tab: &TabMetadata,
    is_active: bool,
    layout_dims: (f32, f32),
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let (width, sidebar_left_edge) = layout_dims;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());

    let close_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 13.0, rect.center().y),
        Vec2::splat(18.0),
    );
    let close_id = ui.scope_id().with(("vtab_close", tab.id.0));
    let close_resp = ui.interact(close_rect, close_id, Sense::click());

    let show_audio = tab.is_playing_audio || tab.is_muted;
    let audio_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 32.0, rect.center().y),
        Vec2::splat(18.0),
    );
    let audio_id = ui.scope_id().with(("vtab_audio", tab.id.0));
    let audio_resp = if show_audio {
        Some(ui.interact(audio_rect, audio_id, Sense::click()))
    } else {
        None
    };

    let hovered = response.hovered() || close_resp.hovered();
    let painter = ui.painter();

    if is_active {
        painter.rect_filled(rect, CornerRadius::same(7), p.bg_elevated);
        let bar = Rect::from_min_max(
            Pos2::new(sidebar_left_edge, rect.top() + 3.0),
            Pos2::new(sidebar_left_edge + 2.5, rect.bottom() - 3.0),
        );
        painter.rect_filled(bar, CornerRadius::same(1), p.accent);
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::same(7), p.bg_hover);
    }

    let idx_pos = Pos2::new(rect.left() + 9.0, rect.center().y);
    if tab.is_loading {
        let time = ui.ctx().input(|i| i.time);
        let pulse = ((time * 6.0).sin() * 0.5 + 0.5) as f32;
        let alpha = (80.0 + pulse * 175.0) as u8;
        painter.circle_filled(
            Pos2::new(idx_pos.x + 6.0, idx_pos.y),
            3.0,
            Color32::from_rgba_unmultiplied(p.ink.r(), p.ink.g(), p.ink.b(), alpha),
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    } else {
        let idx_text = if tab.pinned {
            "•".to_string()
        } else {
            format!("{ordinal:02}")
        };
        painter.text(
            idx_pos,
            egui::Align2::LEFT_CENTER,
            idx_text,
            FontId::monospace(10.5),
            if is_active { p.muted } else { p.dim },
        );
    }

    let right_inset = if show_audio { 44.0 } else { 24.0 };
    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 30.0, rect.top() + 3.0),
        Pos2::new(rect.right() - right_inset, rect.bottom() - 3.0),
    );
    let label_color = if is_active {
        p.ink
    } else if tab.is_suspended {
        p.dim
    } else {
        p.muted
    };

    let display_title = if tab.is_private {
        format!("PRIV · {}", tab.title)
    } else if tab.is_suspended && !is_active {
        format!("{} · zzz", tab.title)
    } else {
        tab.title.clone()
    };

    let galley = painter.layout_no_wrap(display_title, FontId::proportional(12.2), label_color);
    painter.with_clip_rect(text_rect).galley(
        Pos2::new(
            text_rect.left(),
            text_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        label_color,
    );

    if let Some(a_resp) = &audio_resp {
        let (glyph, col) = if tab.is_muted {
            ("×♪", p.dim)
        } else {
            ("♪", p.ink)
        };
        painter.text(
            audio_rect.center(),
            egui::Align2::CENTER_CENTER,
            glyph,
            FontId::monospace(10.5),
            col,
        );
        if a_resp.clicked() {
            actions.push(UiAction::ToggleMuteTab(tab.id));
            return;
        }
    }

    if !tab.pinned && hovered {
        painter.text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            FontId::proportional(13.0),
            if close_resp.hovered() { p.ink } else { p.dim },
        );
    }

    if response.double_clicked() {
        actions.push(UiAction::TogglePinTab(tab.id));
    } else if !tab.pinned && (close_resp.clicked() || response.middle_clicked()) {
        actions.push(UiAction::CloseTab(tab.id));
    } else if response.secondary_clicked()
        && !is_active
        && !tab.pinned
        && tab.kind == TabKind::Web
        && !tab.is_suspended
    {
        actions.push(UiAction::SuspendTab(tab.id));
    } else if response.clicked() && !is_active {
        actions.push(UiAction::SelectTab(tab.id));
    }
}

fn render_collapsed_rail(
    ui: &mut egui::Ui,
    state: &ChromeState<'_>,
    active_tab: Option<&TabMetadata>,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let full = ui.max_rect();
    let footer_h = if state.dev_mode_enabled { 142.0 } else { 112.0 };
    let body_rect = Rect::from_min_max(
        Pos2::new(full.left() + 6.0, full.top() + 12.0),
        Pos2::new(full.right() - 7.0, full.bottom() - footer_h),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new(full.left() + 6.0, full.bottom() - footer_h),
        Pos2::new(full.right() - 7.0, full.bottom() - 8.0),
    );

    let mut col = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    col.spacing_mut().item_spacing.y = 8.0;

    let (mark_rect, mark_resp) = col.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    theme::draw_craftlab_mark(col.painter(), mark_rect, false, p);
    if mark_resp.clicked() {
        actions.push(UiAction::GoHome);
    }

    col.add_space(4.0);

    for (idx, tab) in state.tabs.iter().enumerate() {
        let is_active = tab.id == state.active_tab_id;
        let (r, resp) = col.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::click());
        if is_active {
            col.painter()
                .rect_filled(r, CornerRadius::same(6), p.bg_elevated);
            let bar = Rect::from_min_max(
                Pos2::new(full.left(), r.top() + 3.0),
                Pos2::new(full.left() + 2.5, r.bottom() - 3.0),
            );
            col.painter()
                .rect_filled(bar, CornerRadius::same(1), p.accent);
        } else if resp.hovered() {
            col.painter()
                .rect_filled(r, CornerRadius::same(6), p.bg_hover);
        }
        col.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:02}", idx + 1),
            FontId::monospace(10.5),
            if is_active { p.ink } else { p.muted },
        );
        if resp.clicked() && !is_active {
            actions.push(UiAction::SelectTab(tab.id));
        } else if !tab.pinned && resp.middle_clicked() {
            actions.push(UiAction::CloseTab(tab.id));
        }
    }

    if col
        .add(
            egui::Button::new(RichText::new("+").size(14.0).color(p.muted))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(30.0, 26.0)),
        )
        .clicked()
    {
        actions.push(UiAction::NewTab);
    }

    let mut foot = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(footer_rect)
            .layout(Layout::bottom_up(Align::Center)),
    );
    foot.spacing_mut().item_spacing.y = 6.0;

    if foot
        .add(
            egui::Button::new(
                RichText::new("→|")
                    .font(FontId::monospace(11.0))
                    .color(p.muted),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(30.0, 26.0)),
        )
        .clicked()
    {
        actions.push(UiAction::ToggleSidebar);
    }

    let cfg_active = active_tab.is_some_and(|t| t.url == SETTINGS_URL);
    if foot
        .add(
            egui::Button::new(
                RichText::new("⚙")
                    .size(14.0)
                    .color(if cfg_active { p.ink } else { p.muted }),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(30.0, 26.0)),
        )
        .clicked()
    {
        actions.push(UiAction::OpenSettings);
    }

    if foot
        .add(
            egui::Button::new(RichText::new("◐").size(13.5).color(p.muted))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(30.0, 26.0)),
        )
        .clicked()
    {
        actions.push(UiAction::ToggleThemeMode);
    }

    let bug_rail_btn = foot
        .add(
            egui::Button::new(
                RichText::new("BUG")
                    .font(FontId::monospace(9.0))
                    .strong()
                    .color(if state.console_error_count > 0 {
                        p.ink
                    } else {
                        p.muted
                    }),
            )
            .fill(p.bg_elevated)
            .stroke(Stroke::new(
                1.0,
                if state.console_error_count > 0 {
                    p.accent_border
                } else {
                    p.border_line
                },
            ))
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(32.0, 22.0)),
        )
        .on_hover_text("Capturar relatório de bug (salva em disco e copia diagnóstico)");
    if bug_rail_btn.clicked() {
        actions.push(UiAction::CaptureBugReport);
    }

    if state.dev_mode_enabled
        && foot
            .add(
                egui::Button::new(
                    RichText::new("</>")
                        .font(FontId::monospace(10.0))
                        .strong()
                        .color(if state.dev_panel_open {
                            p.accent_ink
                        } else {
                            p.ink
                        }),
                )
                .fill(if state.dev_panel_open {
                    p.accent
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(5))
                .min_size(Vec2::new(30.0, 24.0)),
            )
            .clicked()
    {
        actions.push(UiAction::ToggleDevPanel);
    }
}

/// Renders the monochrome inline Ctrl+F bar docked cleanly at the top of the right viewport.
pub fn render_find_bar(
    ui: &mut egui::Ui,
    find: &mut FindBarState,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) -> f32 {
    if !find.open {
        return 0.0;
    }

    egui::Panel::top("ferrum_find_bar")
        .exact_size(FIND_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.bg_surface).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let rect = ui
                .allocate_exact_size(
                    Vec2::new(ui.available_width(), FIND_BAR_HEIGHT),
                    Sense::hover(),
                )
                .0;
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), rect.bottom() - 0.5),
                    Pos2::new(rect.right(), rect.bottom() - 0.5),
                ],
                Stroke::new(1.0, p.border_line),
            );

            let inner = rect.shrink2(Vec2::new(12.0, 5.0));
            let mut bar_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            bar_ui.spacing_mut().item_spacing.x = 8.0;

            bar_ui.label(
                RichText::new("BUSCAR")
                    .font(FontId::monospace(10.0))
                    .color(p.muted),
            );

            let find_id = bar_ui.make_persistent_id("ferrum_find_input");
            let prev_query = find.query.clone();

            Frame::new()
                .fill(p.bg_input)
                .stroke(Stroke::new(1.0, p.border_line))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(8, 3))
                .show(&mut bar_ui, |ui| {
                    let resp = ui.add(
                        TextEdit::singleline(&mut find.query)
                            .id(find_id)
                            .frame(Frame::NONE)
                            .desired_width(240.0)
                            .hint_text("Localizar na página..."),
                    );
                    if find.request_focus {
                        find.request_focus = false;
                        resp.request_focus();
                    }
                    if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        actions.push(UiAction::CloseFind);
                    }
                    if (resp.has_focus() || resp.lost_focus())
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        if ui.input(|i| i.modifiers.shift) {
                            actions.push(UiAction::FindPrev(find.query.clone()));
                        } else {
                            actions.push(UiAction::FindNext(find.query.clone()));
                        }
                        resp.request_focus();
                    }
                });

            if find.query != prev_query {
                actions.push(UiAction::FindNext(find.query.clone()));
            }

            for (glyph, prev) in [("↑", true), ("↓", false)] {
                if bar_ui
                    .add(
                        egui::Button::new(RichText::new(glyph).size(12.0).color(p.ink))
                            .fill(p.bg_base)
                            .stroke(Stroke::new(1.0, p.border_line))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(26.0, 24.0)),
                    )
                    .clicked()
                {
                    if prev {
                        actions.push(UiAction::FindPrev(find.query.clone()));
                    } else {
                        actions.push(UiAction::FindNext(find.query.clone()));
                    }
                }
            }

            bar_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(14.0).color(p.muted))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .min_size(Vec2::new(24.0, 24.0)),
                    )
                    .clicked()
                {
                    actions.push(UiAction::CloseFind);
                }
            });
        });

    FIND_BAR_HEIGHT
}

/// Renders the monochrome bottom downloads bar docked cleanly under the right viewport.
pub fn render_download_bar(
    ui: &mut egui::Ui,
    downloads: &[DownloadItem],
    p: &Palette,
    actions: &mut Vec<UiAction>,
) -> f32 {
    if downloads.is_empty() {
        return 0.0;
    }

    egui::Panel::bottom("ferrum_download_bar")
        .exact_size(DOWNLOAD_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.bg_surface).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let rect = ui
                .allocate_exact_size(
                    Vec2::new(ui.available_width(), DOWNLOAD_BAR_HEIGHT),
                    Sense::hover(),
                )
                .0;
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), rect.top() + 0.5),
                    Pos2::new(rect.right(), rect.top() + 0.5),
                ],
                Stroke::new(1.0, p.border_line),
            );

            let inner = rect.shrink2(Vec2::new(10.0, 6.0));
            let mut bar = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            bar.spacing_mut().item_spacing.x = 8.0;

            bar.label(
                RichText::new("DOWNLOADS")
                    .font(FontId::monospace(10.0))
                    .color(p.muted),
            );

            for item in downloads.iter().rev().take(3) {
                let status_str = match item.status {
                    DownloadStatus::InProgress => {
                        if let Some(pct) = item
                            .received_bytes
                            .saturating_mul(100)
                            .checked_div(item.total_bytes)
                        {
                            format!("{}%", pct.min(100))
                        } else {
                            format!("{:.1} MB", item.received_bytes as f64 / 1_048_576.0)
                        }
                    }
                    DownloadStatus::Completed => "OK".to_string(),
                    DownloadStatus::Interrupted => "CANCEL".to_string(),
                };

                Frame::new()
                    .fill(p.bg_base)
                    .stroke(Stroke::new(1.0, p.border_line))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(&mut bar, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let short_name: String = item.file_name.chars().take(22).collect();
                        ui.label(RichText::new(short_name).size(11.5).color(p.ink));
                        ui.label(
                            RichText::new(status_str)
                                .font(FontId::monospace(10.0))
                                .color(if item.status == DownloadStatus::Completed {
                                    p.ink
                                } else {
                                    p.muted
                                }),
                        );
                        if item.status == DownloadStatus::InProgress {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("×").size(12.0).color(p.muted))
                                        .fill(Color32::TRANSPARENT)
                                        .min_size(Vec2::new(18.0, 18.0)),
                                )
                                .clicked()
                            {
                                actions.push(UiAction::CancelDownload(item.id));
                            }
                        } else if !item.path.is_empty()
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("PASTA")
                                            .font(FontId::monospace(9.5))
                                            .color(p.ink),
                                    )
                                    .fill(p.bg_elevated)
                                    .stroke(Stroke::new(1.0, p.border_line))
                                    .corner_radius(CornerRadius::same(5))
                                    .min_size(Vec2::new(40.0, 18.0)),
                                )
                                .clicked()
                        {
                            actions.push(UiAction::RevealDownload(item.path.clone()));
                        }
                    });
            }

            bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(14.0).color(p.muted))
                            .fill(Color32::TRANSPARENT)
                            .min_size(Vec2::new(22.0, 22.0)),
                    )
                    .clicked()
                {
                    actions.push(UiAction::DismissDownloads);
                }
            });
        });

    DOWNLOAD_BAR_HEIGHT
}

pub fn render_bug_report_bar(
    ui: &mut egui::Ui,
    notice: Option<&BugReportNotice>,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) -> f32 {
    let Some(notice) = notice else {
        return 0.0;
    };

    egui::Panel::bottom("ferrum_bug_report_bar")
        .exact_size(BUG_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.bg_surface).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let rect = ui
                .allocate_exact_size(
                    Vec2::new(ui.available_width(), BUG_BAR_HEIGHT),
                    Sense::hover(),
                )
                .0;
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), rect.top() + 0.5),
                    Pos2::new(rect.right(), rect.top() + 0.5),
                ],
                Stroke::new(1.0, p.border_line),
            );

            let inner = rect.shrink2(Vec2::new(10.0, 6.0));
            let mut bar = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            bar.spacing_mut().item_spacing.x = 8.0;

            bar.label(
                RichText::new("BUG CAPTURADO")
                    .font(FontId::monospace(10.0))
                    .strong()
                    .color(p.ink),
            );

            let status_msg = if notice.saved_ok {
                format!(
                    "{} · {} erro(s) JS · copiado para área de transferência",
                    notice.file_name, notice.error_count
                )
            } else {
                format!(
                    "{} erro(s) JS · copiado para área de transferência",
                    notice.error_count
                )
            };
            bar.label(RichText::new(status_msg).size(11.5).color(p.muted));

            if notice.saved_ok
                && !notice.path.is_empty()
                && bar
                    .add(
                        egui::Button::new(
                            RichText::new("ABRIR PASTA")
                                .font(FontId::monospace(9.5))
                                .color(p.ink),
                        )
                        .fill(p.bg_elevated)
                        .stroke(Stroke::new(1.0, p.border_line))
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(72.0, 20.0)),
                    )
                    .clicked()
            {
                actions.push(UiAction::RevealDownload(notice.path.clone()));
            }

            bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(14.0).color(p.muted))
                            .fill(Color32::TRANSPARENT)
                            .min_size(Vec2::new(22.0, 22.0)),
                    )
                    .clicked()
                {
                    actions.push(UiAction::DismissBugReport);
                }
            });
        });

    BUG_BAR_HEIGHT
}

fn nav_icon_button(ui: &mut egui::Ui, label: &str, enabled: bool, p: &Palette) -> bool {
    let color = if enabled { p.muted } else { p.dim };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(13.5).color(color))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(24.0, 24.0)),
    )
    .clicked()
}

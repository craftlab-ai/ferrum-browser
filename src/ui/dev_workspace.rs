use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, Vec2,
};

use crate::dev::agent::{
    AgentAction, AiConfig, AiProvider, ChatMessage, ChatRole, pretty_model_label,
};
use crate::dev::workspace::{WorkspaceEntry, default_workspace_dir};
use crate::storage::db::{SavedConversation, format_relative_age};
use crate::ui::theme::{self, CanvasBackdrop, Palette};

pub const DEV_DOCK_WIDTH: f32 = 430.0;
const STUDIO_LEFT_WIDTH: f32 = 232.0;
const STUDIO_RIGHT_MENU_WIDTH: f32 = 248.0;
const STUDIO_RIGHT_DRAWER_WIDTH: f32 = 380.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DevSubTab {
    #[default]
    Agent,
    Files,
    Terminal,
    Console,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightToolDrawer {
    #[default]
    Menu,
    Review,
    Files,
    Terminal,
    Console,
}

#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub level: String,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct TerminalEntry {
    pub command: String,
    pub output: String,
    pub exit_code: i32,
}

#[derive(Debug, Clone)]
pub enum DevAction {
    TogglePanel,
    ToggleFullscreen,
    ToggleWindowFullscreen,
    ToggleThemeMode,
    OpenSettings,
    NewConversation,
    SelectConversation(i64),
    DeleteConversation(i64),
    CycleModel,
    CycleExecMode,
    ScanFiles,
    OpenFile(String),
    SaveFile,
    SendChat(String),
    ClearChat,
    CapturePageSnapshot,
    RunTerminal(String),
    ClearTerminal,
    ClearConsole,
    ApplyAgentFile { path: String, content: String },
    OpenUrl(String),
    DiagnoseWithAgent(String),
}

pub struct DevWorkspaceState {
    pub enabled: bool,
    pub panel_open: bool,
    pub fullscreen: bool,
    pub window_fullscreen: bool,
    pub left_rail_visible: bool,
    pub right_rail_visible: bool,
    pub right_drawer: RightToolDrawer,
    pub show_context_chips: bool,
    pub active_subtab: DevSubTab,
    pub ai_config: AiConfig,
    pub agy_detected: bool,
    pub workspace_dir: String,
    pub right_url_draft: String,
    pub conversations: Vec<SavedConversation>,
    pub active_conversation_id: Option<i64>,
    pub active_conversation_title: String,
    pub active_agy_conversation_id: Option<String>,
    pub file_filter: String,
    pub files: Vec<WorkspaceEntry>,
    pub open_file_path: Option<String>,
    pub editor_buffer: String,
    pub editor_dirty: bool,
    pub editor_status: String,
    pub messages: Vec<ChatMessage>,
    pub chat_draft: String,
    pub agent_busy: bool,
    pub next_request_id: u64,
    pub pending_request_id: Option<u64>,
    pub include_page_ctx: bool,
    pub include_file_ctx: bool,
    pub include_term_ctx: bool,
    pub page_snapshot: String,
    pub terminal_draft: String,
    pub terminal_busy: bool,
    pub terminal_log: Vec<TerminalEntry>,
    pub console_log: Vec<ConsoleEntry>,
}

impl Default for DevWorkspaceState {
    fn default() -> Self {
        Self {
            enabled: false,
            panel_open: false,
            fullscreen: true,
            window_fullscreen: false,
            left_rail_visible: true,
            right_rail_visible: true,
            right_drawer: RightToolDrawer::Menu,
            show_context_chips: false,
            active_subtab: DevSubTab::Agent,
            ai_config: AiConfig::default(),
            agy_detected: false,
            workspace_dir: default_workspace_dir(),
            right_url_draft: String::new(),
            conversations: Vec::new(),
            active_conversation_id: None,
            active_conversation_title: "Nova Conversa".to_string(),
            active_agy_conversation_id: None,
            file_filter: String::new(),
            files: Vec::new(),
            open_file_path: None,
            editor_buffer: String::new(),
            editor_dirty: false,
            editor_status: String::new(),
            messages: Vec::new(),
            chat_draft: String::new(),
            agent_busy: false,
            next_request_id: 1,
            pending_request_id: None,
            include_page_ctx: true,
            include_file_ctx: true,
            include_term_ctx: true,
            page_snapshot: String::new(),
            terminal_draft: String::new(),
            terminal_busy: false,
            terminal_log: Vec::new(),
            console_log: Vec::new(),
        }
    }
}

impl DevWorkspaceState {
    pub fn is_right_dock_visible(&self) -> bool {
        self.enabled && self.panel_open && !self.fullscreen
    }

    pub fn is_fullscreen_visible(&self) -> bool {
        self.enabled && self.panel_open && self.fullscreen
    }

    pub fn build_context_block(&self, active_url: &str, active_title: &str) -> String {
        let mut ctx = String::new();
        if !self.workspace_dir.trim().is_empty() {
            ctx.push_str(&format!("Workspace local: {}\n", self.workspace_dir.trim()));
        }
        if self.include_page_ctx {
            if !self.page_snapshot.is_empty() {
                ctx.push_str(&format!("\n--- PÁGINA WEB ATUAL ---\n{}\n", self.page_snapshot));
            } else if !active_url.is_empty() && !active_url.starts_with("ferrum://") {
                ctx.push_str(&format!(
                    "\n--- ABA ATUAL ---\nURL: {active_url}\nTítulo: {active_title}\n"
                ));
            }
            if !self.console_log.is_empty() {
                ctx.push_str("\n--- CONSOLE WEB (ÚLTIMOS EVENTOS) ---\n");
                for entry in self.console_log.iter().rev().take(6).rev() {
                    ctx.push_str(&format!("[{}] {}\n", entry.level, entry.text));
                }
            }
        }
        if self.include_file_ctx
            && let Some(path) = &self.open_file_path
        {
            let snippet: String = self.editor_buffer.chars().take(6000).collect();
            ctx.push_str(&format!("\n--- ARQUIVO ABERTO: {path} ---\n{snippet}\n"));
        }
        if self.include_term_ctx
            && let Some(last) = self.terminal_log.last()
        {
            let snippet: String = last.output.chars().take(3000).collect();
            ctx.push_str(&format!(
                "\n--- ÚLTIMO COMANDO NO TERMINAL (exit {}) ---\n$ {}\n{}\n",
                last.exit_code, last.command, snippet
            ));
        }
        ctx
    }
}

/// Renders the Fullscreen Antigravity-inspired Agentic Studio:
/// - Left sidebar (`232px`): `+ Nova Conversa`, quick workspace/browser nav, saved Conversations history
/// - Center stage (focus): Editorial agentic chat stream + floating bottom composer pill
/// - Right utility rail (`248px` menu / `380px` drawer): Search/URL bar + Review, Open File, Terminal, Browser, Console
pub fn render_agentic_studio(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    backdrop: CanvasBackdrop,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    // 1. Left Conversations Sidebar (exact Antigravity rhythm, toggleable)
    if state.left_rail_visible {
        egui::Panel::left("ferrum_agentic_left")
            .exact_size(STUDIO_LEFT_WIDTH)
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
                render_studio_left_sidebar(ui, state, p, actions);
            });
    }

    // 2. Right Utility Rail (Search/URL + Review / Open File / Terminal / Browser / Console)
    if state.right_rail_visible {
        let right_w = if state.right_drawer == RightToolDrawer::Menu {
            STUDIO_RIGHT_MENU_WIDTH
        } else {
            STUDIO_RIGHT_DRAWER_WIDTH
        };
        egui::Panel::right("ferrum_agentic_right")
            .exact_size(right_w)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.bg_base).inner_margin(Margin::same(0)))
            .show(ui, |ui| {
                let full = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(full.left() + 0.5, full.top()),
                        Pos2::new(full.left() + 0.5, full.bottom()),
                    ],
                    Stroke::new(1.0, p.border_line),
                );
                render_studio_right_rail(ui, state, p, actions);
            });
    }

    // 3. Center Agentic Conversation Stage
    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.bg_base).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let full = ui.max_rect();
            theme::draw_canvas_backdrop(ui.painter(), full, backdrop, p);
            render_studio_center_canvas(ui, state, p, actions);
        });
}

fn render_studio_left_sidebar(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    let full = ui.max_rect();
    let footer_h = 42.0;
    let body = Rect::from_min_max(
        Pos2::new(full.left() + 12.0, full.top() + 12.0),
        Pos2::new(full.right() - 12.0, full.bottom() - footer_h - 4.0),
    );
    let footer = Rect::from_min_max(
        Pos2::new(full.left(), full.bottom() - footer_h),
        Pos2::new(full.right() - 1.0, full.bottom()),
    );

    let mut col = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(Layout::top_down(Align::Min)),
    );
    col.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
    let w = body.width();

    // Brand row
    col.horizontal(|ui| {
        ui.set_width(w);
        let (mark_r, mark_resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        theme::draw_craftlab_mark(ui.painter(), mark_r, false, p);
        if mark_resp.clicked() {
            actions.push(DevAction::ToggleFullscreen);
        }
        ui.label(
            RichText::new("Ferrum Studio")
                .size(12.5)
                .strong()
                .color(p.ink),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if mini_icon_btn(ui, "🌐", p, false) {
                actions.push(DevAction::ToggleFullscreen);
            }
        });
    });

    // Primary "+ Nova Conversa" button (signature Antigravity pill)
    let (new_r, new_resp) = col.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    col.painter().rect(
        new_r,
        CornerRadius::same(8),
        if new_resp.hovered() {
            p.bg_hover
        } else {
            p.bg_elevated
        },
        Stroke::new(1.0, p.border_line),
        egui::StrokeKind::Inside,
    );
    col.painter().text(
        Pos2::new(new_r.left() + 12.0, new_r.center().y),
        egui::Align2::LEFT_CENTER,
        "+   Nova Conversa",
        FontId::proportional(12.5),
        p.ink,
    );
    if new_resp.clicked() {
        actions.push(DevAction::NewConversation);
    }

    // Compact quick links (matching Antigravity's Automations / Plugins / Projects rhythm)
    col.spacing_mut().item_spacing.y = 3.0;
    if sidebar_nav_item(&mut col, w, "◫", "Abrir Navegador (Split)", p, false) {
        actions.push(DevAction::ToggleFullscreen);
    }
    if sidebar_nav_item(
        &mut col,
        w,
        "▤",
        "Arquivos do Projeto",
        p,
        state.right_rail_visible && state.right_drawer == RightToolDrawer::Files,
    ) {
        state.right_rail_visible = true;
        state.right_drawer = RightToolDrawer::Files;
        if state.files.is_empty() {
            actions.push(DevAction::ScanFiles);
        }
    }
    if sidebar_nav_item(
        &mut col,
        w,
        ">_",
        "Terminal do Projeto",
        p,
        state.right_rail_visible && state.right_drawer == RightToolDrawer::Terminal,
    ) {
        state.right_rail_visible = true;
        state.right_drawer = RightToolDrawer::Terminal;
    }

    col.add_space(6.0);
    draw_h_divider(&mut col, w, p);
    col.add_space(4.0);

    // Conversations header
    col.horizontal(|ui| {
        ui.set_width(w);
        ui.label(
            RichText::new("Conversas")
                .font(FontId::proportional(11.5))
                .color(p.dim),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if mini_icon_btn(ui, "+", p, false) {
                actions.push(DevAction::NewConversation);
            }
        });
    });

    // Scrollable saved conversations list with relative timestamps (`2m`, `1h`, `5d`)
    let scroll_h = col.available_height().max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("ferrum_studio_convs_scroll")
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(&mut col, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 2.0;

            if state.conversations.is_empty() {
                ui.label(
                    RichText::new("Suas conversas agênticas aparecerão aqui.")
                        .size(11.0)
                        .color(p.dim),
                );
            }

            for conv in &state.conversations {
                let is_active = state.active_conversation_id == Some(conv.id);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
                let del_rect = Rect::from_center_size(
                    Pos2::new(r.right() - 11.0, r.center().y),
                    Vec2::splat(16.0),
                );
                let del_resp =
                    ui.interact(del_rect, ui.scope_id().with(("conv_del", conv.id)), Sense::click());
                let hovered = resp.hovered() || del_resp.hovered();

                if is_active {
                    ui.painter()
                        .rect_filled(r, CornerRadius::same(7), p.bg_elevated);
                } else if hovered {
                    ui.painter()
                        .rect_filled(r, CornerRadius::same(7), p.bg_hover);
                }

                let text_rect = Rect::from_min_max(
                    Pos2::new(r.left() + 8.0, r.top() + 2.0),
                    Pos2::new(r.right() - 32.0, r.bottom() - 2.0),
                );
                let title_col = if is_active { p.ink } else { p.muted };
                let galley =
                    ui.painter()
                        .layout_no_wrap(conv.title.clone(), FontId::proportional(12.0), title_col);
                ui.painter().with_clip_rect(text_rect).galley(
                    Pos2::new(
                        text_rect.left(),
                        text_rect.center().y - galley.size().y * 0.5,
                    ),
                    galley,
                    title_col,
                );

                if hovered {
                    ui.painter().text(
                        del_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "×",
                        FontId::proportional(13.0),
                        if del_resp.hovered() { p.ink } else { p.dim },
                    );
                } else {
                    let age = format_relative_age(conv.updated_at);
                    ui.painter().text(
                        Pos2::new(r.right() - 6.0, r.center().y),
                        egui::Align2::RIGHT_CENTER,
                        age,
                        FontId::monospace(10.0),
                        p.dim,
                    );
                }

                if del_resp.clicked() {
                    actions.push(DevAction::DeleteConversation(conv.id));
                } else if resp.clicked() && !is_active {
                    actions.push(DevAction::SelectConversation(conv.id));
                }
            }
        });

    // Bottom footer (`⚙ Configurações` + `◐` theme toggle + provider dot)
    ui.painter().line_segment(
        [
            Pos2::new(footer.left(), footer.top() + 0.5),
            Pos2::new(footer.right(), footer.top() + 0.5),
        ],
        Stroke::new(1.0, p.border_line),
    );
    let mut foot = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(footer.shrink2(Vec2::new(12.0, 6.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    foot.spacing_mut().item_spacing.x = 8.0;
    if foot
        .add(
            egui::Button::new(
                RichText::new("⚙  Configurações")
                    .size(12.0)
                    .color(p.muted),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(110.0, 26.0)),
        )
        .clicked()
    {
        actions.push(DevAction::OpenSettings);
    }
    foot.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if mini_icon_btn(ui, "◐", p, false) {
            actions.push(DevAction::ToggleThemeMode);
        }
    });
}

fn render_studio_center_canvas(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    let full = ui.max_rect();
    let header_h = 42.0;

    // Top bar (Conversation Title + Open Browser + Right Rail toggle)
    let hdr_rect = Rect::from_min_max(full.min, Pos2::new(full.right(), full.top() + header_h));
    ui.painter().line_segment(
        [
            Pos2::new(hdr_rect.left(), hdr_rect.bottom() - 0.5),
            Pos2::new(hdr_rect.right(), hdr_rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, p.border_subtle),
    );
    let mut hdr = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(hdr_rect.shrink2(Vec2::new(20.0, 6.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    hdr.spacing_mut().item_spacing.x = 8.0;
    if mini_text_btn(
        &mut hdr,
        if state.left_rail_visible { "◧" } else { "☰" },
        p,
        false,
    ) {
        state.left_rail_visible = !state.left_rail_visible;
    }
    hdr.label(
        RichText::new(&state.active_conversation_title)
            .size(13.5)
            .strong()
            .color(p.ink),
    );
    if state.ai_config.provider == AiProvider::Antigravity && state.agy_detected {
        hdr.label(
            RichText::new("· ● Assinatura Antigravity")
                .font(FontId::monospace(10.0))
                .color(p.muted),
        );
    }
    hdr.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let fs_label = if state.window_fullscreen {
            "SAIR F11"
        } else {
            "⛶ TELA CHEIA"
        };
        if mini_text_btn(ui, fs_label, p, state.window_fullscreen) {
            actions.push(DevAction::ToggleWindowFullscreen);
        }
        if mini_text_btn(
            ui,
            if state.right_rail_visible { "◨" } else { "◧" },
            p,
            state.right_rail_visible,
        ) {
            state.right_rail_visible = !state.right_rail_visible;
        }
        if mini_text_btn(ui, "Open Browser", p, false) {
            actions.push(DevAction::ToggleFullscreen);
        }
    });

    // Centered column matching Antigravity's generous editorial negative space
    let composer_h = if state.show_context_chips { 128.0 } else { 98.0 };
    let col_w = (full.width() - 56.0).clamp(380.0, 760.0);
    let side_pad = ((full.width() - col_w) * 0.5).max(18.0);

    let stream_rect = Rect::from_min_max(
        Pos2::new(full.left() + side_pad, full.top() + header_h + 12.0),
        Pos2::new(
            full.left() + side_pad + col_w,
            full.bottom() - composer_h - 18.0,
        ),
    );
    let composer_rect = Rect::from_min_max(
        Pos2::new(full.left() + side_pad, full.bottom() - composer_h - 14.0),
        Pos2::new(full.left() + side_pad + col_w, full.bottom() - 14.0),
    );

    // Editorial Conversation Stream
    let mut stream_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(stream_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    egui::ScrollArea::vertical()
        .id_salt("ferrum_studio_chat_scroll")
        .max_height(stream_rect.height().max(80.0))
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(&mut stream_ui, |ui| {
            ui.set_width(col_w - 8.0);
            ui.spacing_mut().item_spacing.y = 16.0;

            if state.messages.is_empty() {
                render_agentic_empty_state(ui, state, col_w - 8.0, p, actions);
            } else {
                for msg in &state.messages {
                    render_editorial_message(ui, msg, col_w - 16.0, p, actions);
                }
            }

            if state.agent_busy {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "✦ {} processando no workspace...",
                        state.ai_config.provider.label()
                    ))
                    .font(FontId::monospace(11.0))
                    .color(p.muted),
                );
            }
        });

    // Floating Bottom Antigravity Composer Pill
    let mut comp_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(composer_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    render_antigravity_composer(&mut comp_ui, state, col_w, p, actions);
}

fn render_agentic_empty_state(
    ui: &mut egui::Ui,
    state: &DevWorkspaceState,
    width: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 8.0;
        let (mark_r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
        theme::draw_craftlab_mark(ui.painter(), mark_r, true, p);
        ui.add_space(4.0);
        ui.label(
            RichText::new("Workspace Agêntico")
                .size(22.0)
                .strong()
                .color(p.ink),
        );
        let subtitle = if state.ai_config.provider == AiProvider::Antigravity {
            if state.agy_detected {
                format!(
                    "Conectado à sua assinatura Antigravity · {}",
                    pretty_model_label(&state.ai_config.model)
                )
            } else {
                "Configure sua assinatura Antigravity (ou Gemini/Ollama) em Configurações"
                    .to_string()
            }
        } else {
            format!(
                "{} · {}",
                state.ai_config.provider.label(),
                state.ai_config.model
            )
        };
        ui.label(
            RichText::new(subtitle)
                .font(FontId::monospace(11.0))
                .color(p.muted),
        );

        ui.add_space(18.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for (label, prompt) in [
                (
                    "Analisar arquitetura do projeto",
                    "Analise a estrutura de arquivos deste workspace e resuma a arquitetura e próximos passos recomendados.",
                ),
                (
                    "Revisar código & bugs",
                    "Revise os arquivos principais do projeto atual procurando bugs, gargalos ou melhorias práticas.",
                ),
                (
                    "Inspecionar página aberta",
                    "Analise o contexto e possíveis erros da página web aberta no navegador.",
                ),
            ] {
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).size(12.0).color(p.ink))
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border_line))
                            .corner_radius(CornerRadius::same(9))
                            .min_size(Vec2::new(160.0, 32.0)),
                    )
                    .clicked()
                {
                    actions.push(DevAction::SendChat(prompt.to_string()));
                }
            }
        });
    });
}

fn render_editorial_message(
    ui: &mut egui::Ui,
    msg: &ChatMessage,
    width: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    match msg.role {
        ChatRole::User => {
            Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_line))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width((width - 28.0).max(160.0));
                    ui.label(
                        RichText::new(&msg.text)
                            .font(FontId::proportional(13.5))
                            .color(p.ink),
                    );
                });
        }
        ChatRole::System => {
            Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width((width - 24.0).max(160.0));
                    ui.label(
                        RichText::new(&msg.text)
                            .font(FontId::monospace(11.0))
                            .color(p.muted),
                    );
                });
        }
        ChatRole::Assistant => {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(
                    RichText::new(&msg.text)
                        .font(FontId::proportional(13.5))
                        .color(p.ink),
                );

                if !msg.actions.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for act in &msg.actions {
                            match act {
                                AgentAction::RunCommand(cmd) => {
                                    let short: String = cmd.chars().take(38).collect();
                                    if action_card_btn(ui, &format!("▶ Executar: {short}"), p) {
                                        actions.push(DevAction::RunTerminal(cmd.clone()));
                                    }
                                }
                                AgentAction::WriteFile { path, content } => {
                                    if action_card_btn(ui, &format!("✎ Aplicar: {path}"), p) {
                                        actions.push(DevAction::ApplyAgentFile {
                                            path: path.clone(),
                                            content: content.clone(),
                                        });
                                    }
                                }
                                AgentAction::OpenUrl(url) => {
                                    if action_card_btn(ui, &format!("→ Preview: {url}"), p) {
                                        actions.push(DevAction::OpenUrl(url.clone()));
                                    }
                                }
                            }
                        }
                    });
                }

                if !msg.meta.is_empty() {
                    ui.label(
                        RichText::new(&msg.meta)
                            .font(FontId::monospace(10.0))
                            .color(p.dim),
                    );
                }

                draw_h_divider(ui, width, p);
            });
        }
    }
}

fn render_antigravity_composer(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    width: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    if state.show_context_chips {
        ui.horizontal(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.x = 6.0;
            if mini_text_btn(ui, "+ Página", p, state.include_page_ctx) {
                state.include_page_ctx = !state.include_page_ctx;
                if state.include_page_ctx {
                    actions.push(DevAction::CapturePageSnapshot);
                }
            }
            if mini_text_btn(ui, "+ Arquivo", p, state.include_file_ctx) {
                state.include_file_ctx = !state.include_file_ctx;
            }
            if mini_text_btn(ui, "+ Terminal", p, state.include_term_ctx) {
                state.include_term_ctx = !state.include_term_ctx;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if mini_text_btn(ui, "Limpar chat", p, false) {
                    actions.push(DevAction::ClearChat);
                }
            });
        });
        ui.add_space(4.0);
    }

    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_hover))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(200.0));
            ui.spacing_mut().item_spacing.y = 8.0;

            let resp = ui.add(
                TextEdit::multiline(&mut state.chat_draft)
                    .frame(Frame::NONE)
                    .desired_rows(2)
                    .desired_width((width - 30.0).max(180.0))
                    .font(FontId::proportional(13.5))
                    .hint_text("Pergunte qualquer coisa, @ para mencionar arquivos, / para ações"),
            );

            let enter_send = resp.has_focus()
                && ui.input(|i| {
                    i.key_pressed(egui::Key::Enter) && (i.modifiers.ctrl || !i.modifiers.shift)
                });

            ui.horizontal(|ui| {
                ui.set_width((width - 30.0).max(180.0));
                ui.spacing_mut().item_spacing.x = 8.0;

                // "+" context drawer toggle
                if mini_icon_btn(ui, "+", p, state.show_context_chips) {
                    state.show_context_chips = !state.show_context_chips;
                }

                // Model selector chip (`✦ Gemini 4 Hydrogen (Medium) ⌄`)
                let model_chip = format!("✦ {} ⌄", pretty_model_label(&state.ai_config.model));
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(model_chip)
                                .font(FontId::proportional(11.5))
                                .color(p.muted),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(90.0, 24.0)),
                    )
                    .clicked()
                {
                    actions.push(DevAction::CycleModel);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Circular high-contrast Send button (`↑`)
                    let can_send = !state.agent_busy && !state.chat_draft.trim().is_empty();
                    let send_clicked = ui
                        .add_enabled(
                            can_send,
                            egui::Button::new(
                                RichText::new(if state.agent_busy { "…" } else { "↑" })
                                    .size(14.0)
                                    .strong()
                                    .color(p.accent_ink),
                            )
                            .fill(p.accent)
                            .corner_radius(CornerRadius::same(14))
                            .min_size(Vec2::splat(28.0)),
                        )
                        .clicked();

                    // Execution mode pill (`⚡ Turbo ⌄` / `Plan` / `Edits`)
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("⚡ {} ⌄", state.ai_config.exec_mode.label()))
                                    .font(FontId::proportional(11.5))
                                    .color(p.muted),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .min_size(Vec2::new(58.0, 24.0)),
                        )
                        .clicked()
                    {
                        actions.push(DevAction::CycleExecMode);
                    }

                    if (send_clicked || enter_send) && can_send {
                        let prompt = std::mem::take(&mut state.chat_draft);
                        actions.push(DevAction::SendChat(prompt.trim().to_string()));
                    }
                });
            });
        });
}

fn render_studio_right_rail(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    let full = ui.max_rect();
    let inner = full.shrink2(Vec2::new(14.0, 12.0));
    let mut col = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    let w = inner.width();
    col.spacing_mut().item_spacing = Vec2::new(6.0, 10.0);

    // Top rounded "Search or enter a URL" pill (exact match to Antigravity right rail)
    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(12, 7))
        .show(&mut col, |ui| {
            ui.set_width((w - 24.0).max(120.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new("⌕").size(13.0).color(p.dim));
                let resp = ui.add(
                    TextEdit::singleline(&mut state.right_url_draft)
                        .frame(Frame::NONE)
                        .font(FontId::proportional(12.0))
                        .desired_width((w - 52.0).max(80.0))
                        .hint_text("Pesquisar ou digitar URL"),
                );
                if resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !state.right_url_draft.trim().is_empty()
                {
                    let target = std::mem::take(&mut state.right_url_draft);
                    actions.push(DevAction::OpenUrl(target));
                }
            });
        });

    if state.right_drawer == RightToolDrawer::Menu {
        col.add_space(6.0);
        col.spacing_mut().item_spacing.y = 4.0;

        if right_tool_item(&mut col, w, "⊞", "Review", p) {
            state.right_drawer = RightToolDrawer::Review;
            actions.push(DevAction::RunTerminal("git status --short".to_string()));
        }
        if right_tool_item(&mut col, w, "▤", "Open File", p) {
            state.right_drawer = RightToolDrawer::Files;
            if state.files.is_empty() {
                actions.push(DevAction::ScanFiles);
            }
        }
        if right_tool_item(&mut col, w, ">_", "Terminal", p) {
            state.right_drawer = RightToolDrawer::Terminal;
        }
        if right_tool_item(&mut col, w, "🌐", "Browser", p) {
            actions.push(DevAction::ToggleFullscreen);
        }
        let console_label = if state.console_log.is_empty() {
            "Console Web".to_string()
        } else {
            format!("Console Web ({})", state.console_log.len())
        };
        if right_tool_item(&mut col, w, "⚡", &console_label, p) {
            state.right_drawer = RightToolDrawer::Console;
        }
        if right_tool_item(&mut col, w, "⚙", "Assinatura & API", p) {
            actions.push(DevAction::OpenSettings);
        }
    } else {
        // Active tool drawer header
        let drawer_title = match state.right_drawer {
            RightToolDrawer::Review => "REVIEW",
            RightToolDrawer::Files => "OPEN FILE",
            RightToolDrawer::Terminal => "TERMINAL",
            RightToolDrawer::Console => "CONSOLE WEB",
            RightToolDrawer::Menu => "",
        };
        col.horizontal(|ui| {
            ui.set_width(w);
            if mini_text_btn(ui, "← Menu", p, false) {
                state.right_drawer = RightToolDrawer::Menu;
            }
            ui.label(
                RichText::new(drawer_title)
                    .font(FontId::monospace(10.5))
                    .strong()
                    .color(p.ink),
            );
        });
        draw_h_divider(&mut col, w, p);
        let body_h = col.available_height().max(120.0);
        match state.right_drawer {
            RightToolDrawer::Review => render_review_drawer(&mut col, state, w, body_h, p, actions),
            RightToolDrawer::Files => {
                render_files_and_editor_compact(&mut col, state, w, body_h, p, actions)
            }
            RightToolDrawer::Terminal => {
                render_terminal_pane(&mut col, state, w, body_h, p, actions)
            }
            RightToolDrawer::Console => render_console_pane(&mut col, state, w, body_h, p, actions),
            RightToolDrawer::Menu => {}
        }
    }
}

fn render_review_drawer(
    ui: &mut egui::Ui,
    state: &DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    ui.horizontal(|ui| {
        ui.set_width(width);
        if mini_text_btn(ui, "git status", p, false) {
            actions.push(DevAction::RunTerminal("git status --short".to_string()));
        }
        if mini_text_btn(ui, "REVISAR COM IA", p, true) {
            actions.push(DevAction::DiagnoseWithAgent(
                "Faça uma revisão técnica das alterações atuais do workspace (git status/diff) e aponte riscos ou melhorias."
                    .to_string(),
            ));
        }
    });
    let log_h = (height - 40.0).max(80.0);
    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ferrum_dev_review_scroll")
                .max_height(log_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((width - 24.0).max(120.0));
                    if let Some(last) = state.terminal_log.last() {
                        ui.label(
                            RichText::new(format!("$ {}", last.command))
                                .font(FontId::monospace(10.5))
                                .strong()
                                .color(p.ink),
                        );
                        ui.label(
                            RichText::new(&last.output)
                                .font(FontId::monospace(10.5))
                                .color(p.muted),
                        );
                    } else {
                        ui.label(
                            RichText::new("Clique em `git status` ou `REVISAR COM IA` para inspecionar o repositório.")
                                .size(11.5)
                                .color(p.dim),
                        );
                    }
                });
        });
}

/// Renders the Hybrid Right-Side Kit Dev Dock (`430px`) alongside the live WebView2 preview.
/// Returns its exact logical width so `ContentBounds` and `VisibleInsets` stay pixel-locked.
pub fn render_dev_right_dock(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) -> f32 {
    if !state.is_right_dock_visible() {
        return 0.0;
    }

    egui::Panel::right("ferrum_dev_dock")
        .exact_size(DEV_DOCK_WIDTH)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.bg_base).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let full = ui.max_rect();
            ui.painter().line_segment(
                [
                    Pos2::new(full.left() + 0.5, full.top()),
                    Pos2::new(full.left() + 0.5, full.bottom()),
                ],
                Stroke::new(1.0, p.border_line),
            );

            let inner = Rect::from_min_max(
                Pos2::new(full.left() + 12.0, full.top() + 10.0),
                Pos2::new(full.right() - 12.0, full.bottom() - 10.0),
            );
            let mut col = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::top_down(Align::Min)),
            );
            col.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
            let w = inner.width();

            // Header bar
            col.horizontal(|ui| {
                ui.set_width(w);
                ui.label(
                    RichText::new("STUDIO")
                        .font(FontId::monospace(11.0))
                        .strong()
                        .color(p.ink),
                );
                ui.label(
                    RichText::new(format!("· {}", state.ai_config.provider.label()))
                        .font(FontId::monospace(10.0))
                        .color(p.muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if mini_icon_btn(ui, "×", p, false) {
                        actions.push(DevAction::TogglePanel);
                    }
                    if mini_icon_btn(ui, "⚙", p, false) {
                        actions.push(DevAction::OpenSettings);
                    }
                    if mini_text_btn(ui, "⤢ TELA CHEIA", p, true) {
                        actions.push(DevAction::ToggleFullscreen);
                    }
                });
            });

            // 4 Sub-tabs
            col.horizontal(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.x = 4.0;
                let err_count = state.console_log.len();
                let console_lbl = if err_count > 0 {
                    format!("04 LOG({err_count})")
                } else {
                    "04 LOG".to_string()
                };
                for (tab, label) in [
                    (DevSubTab::Agent, "01 AGENTE".to_string()),
                    (DevSubTab::Files, "02 ARQ".to_string()),
                    (DevSubTab::Terminal, "03 TERM".to_string()),
                    (DevSubTab::Console, console_lbl),
                ] {
                    if mini_text_btn(ui, &label, p, state.active_subtab == tab) {
                        state.active_subtab = tab;
                    }
                }
            });

            draw_h_divider(&mut col, w, p);

            let body_h = col.available_height().max(120.0);
            match state.active_subtab {
                DevSubTab::Agent => render_hybrid_agent_pane(&mut col, state, w, body_h, p, actions),
                DevSubTab::Files => {
                    render_files_and_editor_compact(&mut col, state, w, body_h, p, actions)
                }
                DevSubTab::Terminal => render_terminal_pane(&mut col, state, w, body_h, p, actions),
                DevSubTab::Console => render_console_pane(&mut col, state, w, body_h, p, actions),
            }
        });

    DEV_DOCK_WIDTH
}

fn render_hybrid_agent_pane(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    let composer_h = if state.show_context_chips { 126.0 } else { 98.0 };
    let scroll_h = (height - composer_h - 10.0).max(90.0);

    egui::ScrollArea::vertical()
        .id_salt("ferrum_hybrid_agent_scroll")
        .max_height(scroll_h)
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width((width - 8.0).max(160.0));
            ui.spacing_mut().item_spacing.y = 12.0;

            if state.messages.is_empty() {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("Agente conectado ao Preview.")
                        .size(14.0)
                        .strong()
                        .color(p.ink),
                );
                ui.label(
                    RichText::new("Pergunte sobre a página aberta, peça código ou clique em MODO AGÊNTICO para expandir o studio completo.")
                        .size(12.0)
                        .color(p.muted),
                );
            } else {
                for msg in &state.messages {
                    render_editorial_message(ui, msg, (width - 14.0).max(160.0), p, actions);
                }
            }

            if state.agent_busy {
                ui.label(
                    RichText::new(format!("✦ {} pensando...", state.ai_config.provider.label()))
                        .font(FontId::monospace(10.5))
                        .color(p.muted),
                );
            }
        });

    render_antigravity_composer(ui, state, width, p, actions);
}

fn render_files_and_editor_compact(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    let top_h = (height * 0.42).max(110.0);
    let bot_h = (height - top_h - 14.0).max(120.0);
    render_file_tree(ui, state, width, top_h, p, actions);
    draw_h_divider(ui, width, p);
    render_code_editor(ui, state, width, bot_h, p, actions);
}

fn render_file_tree(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    ui.spacing_mut().item_spacing.y = 5.0;
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.label(
            RichText::new("ARQUIVOS")
                .font(FontId::monospace(10.0))
                .color(p.muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if mini_text_btn(ui, "ATUALIZAR", p, false) {
                actions.push(DevAction::ScanFiles);
            }
        });
    });

    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(&mut state.file_filter)
                    .frame(Frame::NONE)
                    .font(FontId::monospace(11.0))
                    .desired_width((width - 16.0).max(100.0))
                    .hint_text("Filtrar arquivos..."),
            );
        });

    let filter = state.file_filter.trim().to_ascii_lowercase();
    let list_h = (height - 56.0).max(50.0);
    egui::ScrollArea::vertical()
        .id_salt("ferrum_dev_files_scroll")
        .max_height(list_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width((width - 8.0).max(100.0));
            ui.spacing_mut().item_spacing.y = 2.0;

            if state.files.is_empty() {
                ui.label(
                    RichText::new("Clique em ATUALIZAR ou defina a pasta do projeto em Configurações.")
                        .size(11.0)
                        .color(p.dim),
                );
                return;
            }

            for entry in &state.files {
                if !filter.is_empty() && !entry.rel_path.to_ascii_lowercase().contains(&filter) {
                    continue;
                }
                let is_open = state
                    .open_file_path
                    .as_deref()
                    .is_some_and(|op| op == entry.rel_path);
                let indent = (entry.depth as f32 * 10.0).min(40.0);
                let name = entry
                    .rel_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&entry.rel_path);
                let label = if entry.is_dir {
                    format!("▸ {name}/")
                } else {
                    format!("· {name}")
                };

                let (r, resp) =
                    ui.allocate_exact_size(Vec2::new((width - 10.0).max(100.0), 22.0), Sense::click());
                if is_open {
                    ui.painter()
                        .rect_filled(r, CornerRadius::same(5), p.bg_elevated);
                } else if resp.hovered() && !entry.is_dir {
                    ui.painter()
                        .rect_filled(r, CornerRadius::same(5), p.bg_hover);
                }
                let col = if is_open {
                    p.ink
                } else if entry.is_dir {
                    p.dim
                } else {
                    p.muted
                };
                ui.painter().text(
                    Pos2::new(r.left() + 6.0 + indent, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    FontId::monospace(11.0),
                    col,
                );
                if resp.clicked() && !entry.is_dir {
                    actions.push(DevAction::OpenFile(entry.rel_path.clone()));
                }
            }
        });
}

fn render_code_editor(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.horizontal(|ui| {
        ui.set_width(width);
        let title = match &state.open_file_path {
            Some(path) if state.editor_dirty => format!("{path} ●"),
            Some(path) => path.clone(),
            None => "Nenhum arquivo aberto".to_string(),
        };
        ui.label(
            RichText::new(title)
                .font(FontId::monospace(10.5))
                .color(p.ink),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if state.open_file_path.is_some() {
                if mini_text_btn(ui, "SALVAR", p, state.editor_dirty) {
                    actions.push(DevAction::SaveFile);
                }
                if mini_text_btn(ui, "REVISAR IA", p, false) {
                    let path = state.open_file_path.clone().unwrap_or_default();
                    actions.push(DevAction::DiagnoseWithAgent(format!(
                        "Revise o arquivo `{path}` aberto no editor, aponte bugs ou melhorias diretas e proponha o ajuste se necessário."
                    )));
                }
            }
        });
    });

    if !state.editor_status.is_empty() {
        ui.label(
            RichText::new(&state.editor_status)
                .font(FontId::monospace(9.5))
                .color(p.muted),
        );
    }

    let ed_h = (height - 44.0).max(70.0);
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ferrum_dev_editor_scroll")
                .max_height(ed_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let resp = ui.add(
                        TextEdit::multiline(&mut state.editor_buffer)
                            .frame(Frame::NONE)
                            .code_editor()
                            .font(FontId::monospace(11.5))
                            .desired_width((width - 28.0).max(120.0))
                            .hint_text("Selecione um arquivo na lista para visualizar ou editar..."),
                    );
                    if resp.changed() {
                        state.editor_dirty = true;
                    }
                });
        });
}

fn render_terminal_pane(
    ui: &mut egui::Ui,
    state: &mut DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    ui.spacing_mut().item_spacing.y = 6.0;

    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.x = 4.0;
        for preset in ["git status", "cargo check", "dir"] {
            if mini_text_btn(ui, preset, p, false) && !state.terminal_busy {
                actions.push(DevAction::RunTerminal(preset.to_string()));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if mini_text_btn(ui, "LIMPAR", p, false) {
                actions.push(DevAction::ClearTerminal);
            }
            if let Some(last) = state.terminal_log.last()
                && last.exit_code != 0
                && mini_text_btn(ui, "CORRIGIR IA", p, true)
            {
                actions.push(DevAction::DiagnoseWithAgent(format!(
                    "O comando `{}` falhou com código {}. Analise o log do terminal e sugira a correção exata.",
                    last.command, last.exit_code
                )));
            }
        });
    });

    let log_h = (height - 82.0).max(52.0);
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ferrum_dev_term_scroll")
                .max_height(log_h)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((width - 26.0).max(100.0));
                    if state.terminal_log.is_empty() {
                        ui.label(
                            RichText::new(format!("PS {}> pronto.", state.workspace_dir))
                                .font(FontId::monospace(10.5))
                                .color(p.dim),
                        );
                    }
                    for entry in &state.terminal_log {
                        ui.label(
                            RichText::new(format!(
                                "$ {}  [exit {}]",
                                entry.command, entry.exit_code
                            ))
                            .font(FontId::monospace(10.5))
                            .strong()
                            .color(p.ink),
                        );
                        ui.label(
                            RichText::new(&entry.output)
                                .font(FontId::monospace(10.5))
                                .color(p.muted),
                        );
                        ui.add_space(4.0);
                    }
                    if state.terminal_busy {
                        ui.label(
                            RichText::new("● Executando...")
                                .font(FontId::monospace(10.5))
                                .color(p.ink),
                        );
                    }
                });
        });

    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width((width - 18.0).max(100.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new("$").font(FontId::monospace(11.0)).color(p.dim));
                let resp = ui.add(
                    TextEdit::singleline(&mut state.terminal_draft)
                        .frame(Frame::NONE)
                        .font(FontId::monospace(11.5))
                        .desired_width((width - 88.0).max(80.0))
                        .hint_text("Comando PowerShell no workspace..."),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let run_btn = ui
                    .add_enabled(
                        !state.terminal_busy && !state.terminal_draft.trim().is_empty(),
                        egui::Button::new(
                            RichText::new("▶")
                                .font(FontId::monospace(11.0))
                                .color(p.accent_ink),
                        )
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(26.0, 20.0)),
                    )
                    .clicked();
                if (enter || run_btn)
                    && !state.terminal_busy
                    && !state.terminal_draft.trim().is_empty()
                {
                    let cmd = std::mem::take(&mut state.terminal_draft);
                    actions.push(DevAction::RunTerminal(cmd));
                }
            });
        });
}

fn render_console_pane(
    ui: &mut egui::Ui,
    state: &DevWorkspaceState,
    width: f32,
    height: f32,
    p: &Palette,
    actions: &mut Vec<DevAction>,
) {
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.horizontal(|ui| {
        ui.set_width(width);
        if mini_text_btn(ui, "CAPTURAR DOM", p, false) {
            actions.push(DevAction::CapturePageSnapshot);
        }
        if !state.console_log.is_empty() && mini_text_btn(ui, "CORRIGIR COM IA", p, true) {
            actions.push(DevAction::DiagnoseWithAgent(
                "Analise os erros capturados no Console Web da página aberta e explique a causa raiz e correção."
                    .to_string(),
            ));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if mini_text_btn(ui, "LIMPAR", p, false) {
                actions.push(DevAction::ClearConsole);
            }
        });
    });

    let log_h = (height - 36.0).max(60.0);
    Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ferrum_dev_console_scroll")
                .max_height(log_h)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((width - 26.0).max(100.0));
                    if state.console_log.is_empty() {
                        ui.label(
                            RichText::new("Nenhum erro ou aviso JS capturado na aba atual.")
                                .font(FontId::monospace(10.5))
                                .color(p.dim),
                        );
                    }
                    for item in &state.console_log {
                        ui.label(
                            RichText::new(format!("[{}] {}", item.level, item.text))
                                .font(FontId::monospace(10.5))
                                .color(if item.level == "WARN" { p.muted } else { p.ink }),
                        );
                    }
                });
        });
}

fn sidebar_nav_item(
    ui: &mut egui::Ui,
    width: f32,
    icon: &str,
    label: &str,
    p: &Palette,
    active: bool,
) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if active {
        ui.painter()
            .rect_filled(r, CornerRadius::same(7), p.bg_elevated);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(r, CornerRadius::same(7), p.bg_hover);
    }
    let col = if active || resp.hovered() {
        p.ink
    } else {
        p.muted
    };
    ui.painter().text(
        Pos2::new(r.left() + 8.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        icon,
        FontId::monospace(11.5),
        col,
    );
    ui.painter().text(
        Pos2::new(r.left() + 30.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.2),
        col,
    );
    resp.clicked()
}

fn right_tool_item(ui: &mut egui::Ui, width: f32, icon: &str, label: &str, p: &Palette) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(r, CornerRadius::same(8), p.bg_surface);
    }
    let col = if resp.hovered() { p.ink } else { p.muted };
    ui.painter().text(
        Pos2::new(r.left() + 8.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        icon,
        FontId::monospace(12.0),
        col,
    );
    ui.painter().text(
        Pos2::new(r.left() + 34.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        col,
    );
    resp.clicked()
}

fn draw_h_divider(ui: &mut egui::Ui, width: f32, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(r.left(), r.center().y),
            Pos2::new(r.right(), r.center().y),
        ],
        Stroke::new(1.0, p.border_subtle),
    );
}

fn mini_text_btn(ui: &mut egui::Ui, label: &str, p: &Palette, active: bool) -> bool {
    let (bg, fg, border) = if active {
        (p.accent, p.accent_ink, p.accent)
    } else {
        (p.bg_surface, p.tag_ink, p.border_line)
    };
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(FontId::monospace(9.5))
                .strong()
                .color(fg),
        )
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(34.0, 22.0)),
    )
    .clicked()
}

fn mini_icon_btn(ui: &mut egui::Ui, glyph: &str, p: &Palette, active: bool) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(glyph)
                .size(13.5)
                .color(if active { p.ink } else { p.muted }),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(22.0, 22.0)),
    )
    .clicked()
}

fn action_card_btn(ui: &mut egui::Ui, label: &str, p: &Palette) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(FontId::monospace(10.0))
                .strong()
                .color(p.ink),
        )
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.accent_border))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(130.0, 26.0)),
    )
    .clicked()
}

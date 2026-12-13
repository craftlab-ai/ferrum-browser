use egui::{
    Align, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke,
    TextEdit, Vec2,
};

use crate::browser::omnibox::SearchEngine;
use crate::browser::shield::{ShieldFeature, ShieldSettings};
use crate::dev::agent::{ANTIGRAVITY_MODEL_PRESETS, AgentExecMode, AiConfig, AiProvider};
use crate::ui::chrome::UiAction;
use crate::ui::theme::{self, CanvasBackdrop, Palette, ThemeMode};

pub struct DevSettingsDraft<'a> {
    pub enabled: bool,
    pub fullscreen: bool,
    pub agy_detected: bool,
    pub ai_config: &'a mut AiConfig,
    pub workspace_dir: &'a mut String,
}

pub struct SettingsViewData<'a> {
    pub theme_mode: ThemeMode,
    pub palette: Palette,
    pub search_engine: SearchEngine,
    pub backdrop: CanvasBackdrop,
    pub restore_session: bool,
    pub auto_suspend_mins: u64,
    pub shield: ShieldSettings,
    pub total_blocked: u64,
    pub shield_rules_count: usize,
    pub allowlist: &'a [String],
    pub custom_rules: &'a [String],
    pub history_count: usize,
    pub total_tabs: usize,
    pub active_webviews: usize,
    pub suspended_tabs: usize,
}

/// Native A3 Stealth Monochrome `ferrum://settings` page (Dark & Light, 0 MB Chromium).
pub fn render_settings_page(
    ui: &mut egui::Ui,
    custom_rule_draft: &mut String,
    dev_draft: &mut DevSettingsDraft<'_>,
    data: &SettingsViewData<'_>,
    actions: &mut Vec<UiAction>,
) {
    let p = &data.palette;

    egui::CentralPanel::default()
        .frame(Frame::new().fill(p.bg_base).inner_margin(Margin::same(0)))
        .show(ui, |ui| {
            let full_rect = ui.max_rect();
            theme::draw_canvas_backdrop(ui.painter(), full_rect, data.backdrop, p);

            let col_width = (full_rect.width() - 64.0).clamp(460.0, 760.0);
            let side_pad = ((full_rect.width() - col_width) * 0.5).max(24.0);

            let content_rect = Rect::from_min_max(
                Pos2::new(full_rect.left() + side_pad, full_rect.top() + 30.0),
                Pos2::new(
                    full_rect.left() + side_pad + col_width,
                    full_rect.bottom() - 16.0,
                ),
            );

            let mut container = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::Min)),
            );

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut container, |ui| {
                    ui.set_width(col_width);
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 12.0);

                    // Header
                    ui.horizontal(|ui| {
                        ui.set_width(col_width);
                        let (mark_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        theme::draw_craftlab_mark(ui.painter(), mark_rect, true, p);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new("FERRUM://SETTINGS")
                                    .font(FontId::monospace(10.5))
                                    .color(p.muted),
                            );
                            ui.label(
                                RichText::new("Configurações")
                                    .size(22.0)
                                    .strong()
                                    .color(p.ink),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("← Nova Aba")
                                            .font(FontId::monospace(11.0))
                                            .color(p.ink),
                                    )
                                    .fill(p.bg_surface)
                                    .stroke(Stroke::new(1.0, p.border_line))
                                    .corner_radius(CornerRadius::same(7))
                                    .min_size(Vec2::new(94.0, 28.0)),
                                )
                                .clicked()
                            {
                                actions.push(UiAction::GoHome);
                            }
                        });
                    });

                    // 01 / GERAL & TEMA
                    section_header(ui, col_width, "01 / GERAL & TEMA", p);
                    settings_card(ui, col_width, p, |ui| {
                        setting_row(
                            ui,
                            "Cor do navegador",
                            "Escolha entre modo Preto (Stealth Dark) ou Claro Branco",
                            p,
                            |ui| {
                                for (mode, label) in [
                                    (ThemeMode::Light, "CLARO"),
                                    (ThemeMode::Dark, "PRETO"),
                                ] {
                                    if pill_button(ui, label, data.theme_mode == mode, p) {
                                        actions.push(UiAction::SetThemeMode(mode));
                                    }
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Textura de fundo (Tema)",
                            "Escolha entre fundo liso, grade arquitetônica 36px ou pontos",
                            p,
                            |ui| {
                                for (mode, label) in [
                                    (CanvasBackdrop::Dots, "PONTOS"),
                                    (CanvasBackdrop::Grid, "GRADE"),
                                    (CanvasBackdrop::Solid, "LISO"),
                                ] {
                                    if pill_button(ui, label, data.backdrop == mode, p) {
                                        actions.push(UiAction::SetBackdrop(mode));
                                    }
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Motor de busca padrão",
                            "Usado na Omnibox lateral e na Nova Aba (padrão: Google)",
                            p,
                            |ui| {
                                for (engine, label) in [
                                    (SearchEngine::DuckDuckGo, "DuckDuckGo"),
                                    (SearchEngine::Google, "Google"),
                                ] {
                                    let active = data.search_engine == engine;
                                    if pill_button(ui, label, active, p) && !active {
                                        actions.push(UiAction::ToggleSearchEngine);
                                    }
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Navegador padrão do Windows",
                            "Abre os Aplicativos Padrão do Windows para definir o Ferrum",
                            p,
                            |ui| {
                                if pill_button(ui, "ABRIR AJUSTES", false, p) {
                                    actions.push(UiAction::OpenDefaultApps);
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Restaurar sessão em modo lazy",
                            "Reabre suas abas sem carregar Chromium até o primeiro clique (0 MB)",
                            p,
                            |ui| {
                                let lbl = if data.restore_session {
                                    "ATIVADO"
                                } else {
                                    "DESATIVADO"
                                };
                                if pill_button(ui, lbl, data.restore_session, p) {
                                    actions.push(UiAction::ToggleRestoreSession);
                                }
                            },
                        );
                    });

                    // 02 / PERFORMANCE & MEMÓRIA
                    section_header(ui, col_width, "02 / PERFORMANCE & MEMÓRIA", p);
                    settings_card(ui, col_width, p, |ui| {
                        setting_row(
                            ui,
                            "Auto-suspensão de abas inativas",
                            "Congela timers JS e libera RAM via ICoreWebView2_3::TrySuspend",
                            p,
                            |ui| {
                                for (mins, label) in
                                    [(15, "15m"), (5, "5m"), (2, "2m"), (0, "OFF")]
                                {
                                    let active = data.auto_suspend_mins == mins;
                                    if pill_button(ui, label, active, p) {
                                        actions.push(UiAction::SetAutoSuspendMins(mins));
                                    }
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Estado atual das abas",
                            &format!(
                                "{} abas · {} WebViews ativos · {} suspensas",
                                data.total_tabs, data.active_webviews, data.suspended_tabs
                            ),
                            p,
                            |ui| {
                                if pill_button(ui, "HIBERNAR", false, p) {
                                    actions.push(UiAction::SuspendAllInactive);
                                }
                            },
                        );
                    });

                    // 03 / BLOQUEADOR & PRIVACIDADE
                    section_header(ui, col_width, "03 / BLOQUEADOR & PRIVACIDADE", p);
                    settings_card(ui, col_width, p, |ui| {
                        setting_row(
                            ui,
                            "Turbo Shield (Interruptor geral)",
                            &format!(
                                "{} regras nativas · {} bloqueios nesta sessão",
                                data.shield_rules_count, data.total_blocked
                            ),
                            p,
                            |ui| {
                                let lbl = if data.shield.enabled { "ATIVO" } else { "PAUSADO" };
                                if pill_button(ui, lbl, data.shield.enabled, p) {
                                    actions.push(UiAction::ToggleShield);
                                }
                            },
                        );
                        row_divider(ui, p);
                        let layers = [
                            (
                                ShieldFeature::BlockAds,
                                data.shield.block_ads,
                                "Bloqueador de anúncios (Rede)",
                                "Bloqueia redes de propagandas, banners, vídeos e widgets (Google Ads, Taboola, Outbrain, UOL/Globo)",
                            ),
                            (
                                ShieldFeature::BlockTrackers,
                                data.shield.block_trackers,
                                "Anti-rastreadores & telemetria",
                                "Bloqueia pixels (Facebook, TikTok, LinkedIn), Analytics, Hotjar/Clarity e corretores de dados",
                            ),
                            (
                                ShieldFeature::CosmeticFilter,
                                data.shield.cosmetic_filter,
                                "Filtro cosmético (Limpar espaços vazios)",
                                "Oculta caixas vazias de publicidade e espaços patrocinados restantes na página",
                            ),
                            (
                                ShieldFeature::BlockCookieBanners,
                                data.shield.block_cookie_banners,
                                "Ocultar popups de cookies & LGPD",
                                "Esconde avisos invasivos de consentimento (OneTrust, Cookiebot, Didomi) e libera a rolagem",
                            ),
                            (
                                ShieldFeature::StripTrackingParams,
                                data.shield.strip_tracking_params,
                                "Limpar links de rastreamento (URLs)",
                                "Remove parâmetros ocultos (utm_*, fbclid, gclid, igshid, ttclid) ao navegar",
                            ),
                            (
                                ShieldFeature::StrictPrivacy,
                                data.shield.strict_privacy,
                                "Anti-Fingerprinting + GPC / Tracking Estrito",
                                "Ativa Prevenção Estrita do Chromium, envia Sec-GPC/DNT e protege Canvas e Bateria",
                            ),
                        ];
                        for (feature, enabled, title, desc) in layers {
                            let effective = data.shield.enabled && enabled;
                            setting_row(ui, title, desc, p, |ui| {
                                let lbl = if effective { "ATIVO" } else { "OFF" };
                                if pill_button(ui, lbl, effective, p) {
                                    actions.push(UiAction::ToggleShieldFeature(feature));
                                }
                            });
                            row_divider(ui, p);
                        }
                        setting_row(
                            ui,
                            "Navegação privada (InPrivate)",
                            "Aba isolada sem gravar histórico, cookies ou sessão no SQLite",
                            p,
                            |ui| {
                                if pill_button(ui, "+ PRIVADA", true, p) {
                                    actions.push(UiAction::NewPrivateTab);
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Histórico local (SQLite)",
                            &format!("{} endereços indexados para autocomplete", data.history_count),
                            p,
                            |ui| {
                                if pill_button(ui, "LIMPAR", false, p) {
                                    actions.push(UiAction::ClearHistory);
                                }
                            },
                        );
                        row_divider(ui, p);

                        ui.label(
                            RichText::new("Regras extras de bloqueio")
                                .size(13.0)
                                .strong()
                                .color(p.ink),
                        );
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                Vec2::new(240.0, 26.0),
                                TextEdit::singleline(custom_rule_draft)
                                    .hint_text("dominio-rastreador.com"),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Bloquear")
                                            .font(FontId::monospace(11.0))
                                            .strong()
                                            .color(p.accent_ink),
                                    )
                                    .fill(p.accent)
                                    .corner_radius(CornerRadius::same(7))
                                    .min_size(Vec2::new(76.0, 26.0)),
                                )
                                .clicked()
                                && !custom_rule_draft.trim().is_empty()
                            {
                                actions.push(UiAction::AddCustomShieldRule(
                                    custom_rule_draft.trim().to_string(),
                                ));
                                custom_rule_draft.clear();
                            }
                        });
                        if !data.custom_rules.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for rule in data.custom_rules {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("{rule}  ×"))
                                                    .font(FontId::monospace(10.5))
                                                    .color(p.tag_ink),
                                            )
                                            .fill(p.bg_base)
                                            .stroke(Stroke::new(1.0, p.border_line))
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        actions.push(UiAction::RemoveCustomShieldRule(rule.clone()));
                                    }
                                }
                            });
                        }

                        if !data.allowlist.is_empty() {
                            row_divider(ui, p);
                            ui.label(
                                RichText::new("Exceções do Shield (sites liberados)")
                                    .size(13.0)
                                    .strong()
                                    .color(p.ink),
                            );
                            ui.horizontal_wrapped(|ui| {
                                for host in data.allowlist {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("{host}  ×"))
                                                    .font(FontId::monospace(10.5))
                                                    .color(p.ink),
                                            )
                                            .fill(p.bg_elevated)
                                            .stroke(Stroke::new(1.0, p.accent_border))
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        actions.push(UiAction::ToggleSiteAllowlist(host.clone()));
                                    }
                                }
                            });
                        }
                    });

                    // 04 / KIT DEV & ANTIGRAVITY STUDIO
                    section_header(ui, col_width, "04 / KIT DEV & ANTIGRAVITY STUDIO", p);
                    settings_card(ui, col_width, p, |ui| {
                        setting_row(
                            ui,
                            "Modo Kit Dev (Workspace Agêntico)",
                            "Ativa o estúdio de programação estilo Antigravity no navegador (Ctrl+Shift+D)",
                            p,
                            |ui| {
                                let lbl = if dev_draft.enabled { "ATIVO" } else { "OFF" };
                                if pill_button(ui, lbl, dev_draft.enabled, p) {
                                    actions.push(UiAction::ToggleDevMode);
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Visual padrão ao abrir",
                            "Agêntico abre o chat centralizado estilo Antigravity; Híbrido divide com o preview web",
                            p,
                            |ui| {
                                if pill_button(ui, "HÍBRIDO", !dev_draft.fullscreen, p) {
                                    actions.push(UiAction::SetDevFullscreen(false));
                                }
                                if pill_button(ui, "AGÊNTICO", dev_draft.fullscreen, p) {
                                    actions.push(UiAction::SetDevFullscreen(true));
                                }
                            },
                        );
                        row_divider(ui, p);
                        setting_row(
                            ui,
                            "Motor de IA / Assinatura",
                            "Use sua assinatura Antigravity (sem API key!) ou conecte Gemini API, Ollama ou OpenAI",
                            p,
                            |ui| {
                                for (prov, label) in [
                                    (AiProvider::OpenAiCompat, "OpenAI"),
                                    (AiProvider::Ollama, "Ollama"),
                                    (AiProvider::Gemini, "Gemini"),
                                    (AiProvider::Antigravity, "Antigravity"),
                                ] {
                                    if pill_button(
                                        ui,
                                        label,
                                        dev_draft.ai_config.provider == prov,
                                        p,
                                    ) {
                                        actions.push(UiAction::SetAiProvider(prov));
                                    }
                                }
                            },
                        );
                        row_divider(ui, p);

                        if dev_draft.ai_config.provider == AiProvider::Antigravity {
                            let status_desc = if dev_draft.agy_detected {
                                "● Antigravity CLI (agy) conectado — usa sua assinatura logada sem precisar de API key"
                            } else {
                                "○ Antigravity CLI (agy) não detectado — clique para abrir o login oficial ou instale o CLI"
                            };
                            setting_row(
                                ui,
                                "Integração com Assinatura Antigravity",
                                status_desc,
                                p,
                                |ui| {
                                    let btn_lbl = if dev_draft.agy_detected {
                                        "RECONECTAR"
                                    } else {
                                        "CONECTAR AGY"
                                    };
                                    if pill_button(ui, btn_lbl, !dev_draft.agy_detected, p) {
                                        actions.push(UiAction::OpenAntigravityLogin);
                                    }
                                },
                            );
                            row_divider(ui, p);
                            setting_row(
                                ui,
                                "Modo de execução do Agente",
                                "Turbo executa direto; Plan planeja primeiro; Edits pede aprovação de edições",
                                p,
                                |ui| {
                                    for (m, lbl) in [
                                        (AgentExecMode::AcceptEdits, "EDITS"),
                                        (AgentExecMode::Plan, "PLAN"),
                                        (AgentExecMode::Auto, "TURBO"),
                                    ] {
                                        if pill_button(
                                            ui,
                                            lbl,
                                            dev_draft.ai_config.exec_mode == m,
                                            p,
                                        ) {
                                            actions.push(UiAction::SetAgentExecMode(m));
                                        }
                                    }
                                },
                            );
                            row_divider(ui, p);
                            ui.label(
                                RichText::new("Modelos rápidos da sua assinatura Antigravity")
                                    .font(FontId::monospace(10.5))
                                    .color(p.muted),
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for &(id, label) in ANTIGRAVITY_MODEL_PRESETS {
                                    let active = dev_draft
                                        .ai_config
                                        .model
                                        .eq_ignore_ascii_case(id);
                                    if pill_button(ui, label, active, p) {
                                        actions.push(UiAction::SetAiModel(id.to_string()));
                                    }
                                }
                            });
                            row_divider(ui, p);
                        }

                        setting_row(
                            ui,
                            "Auto-contexto da página & Console Web",
                            "Permite que o Agente leia DOM, seleção e erros JavaScript da aba aberta",
                            p,
                            |ui| {
                                let on = dev_draft.ai_config.auto_page_context;
                                if pill_button(ui, if on { "ATIVO" } else { "OFF" }, on, p) {
                                    actions.push(UiAction::ToggleDevAutoPageCtx);
                                }
                            },
                        );
                        row_divider(ui, p);

                        let field_w = (col_width - 48.0).max(260.0);
                        ui.label(
                            RichText::new("Modelo de IA")
                                .font(FontId::monospace(10.5))
                                .color(p.muted),
                        );
                        ui.add_sized(
                            Vec2::new(field_w, 26.0),
                            TextEdit::singleline(&mut dev_draft.ai_config.model)
                                .font(FontId::monospace(11.5))
                                .hint_text(dev_draft.ai_config.provider.default_model()),
                        );

                        if dev_draft.ai_config.provider.uses_http_endpoint() {
                            ui.label(
                                RichText::new("Endpoint / URL da API")
                                    .font(FontId::monospace(10.5))
                                    .color(p.muted),
                            );
                            ui.add_sized(
                                Vec2::new(field_w, 26.0),
                                TextEdit::singleline(&mut dev_draft.ai_config.base_url)
                                    .font(FontId::monospace(11.5))
                                    .hint_text(dev_draft.ai_config.provider.default_base_url()),
                            );
                        }

                        if dev_draft.ai_config.provider.requires_api_key() {
                            ui.label(
                                RichText::new("Chave de API (salva apenas localmente no SQLite)")
                                    .font(FontId::monospace(10.5))
                                    .color(p.muted),
                            );
                            ui.add_sized(
                                Vec2::new(field_w, 26.0),
                                TextEdit::singleline(&mut dev_draft.ai_config.api_key)
                                    .password(true)
                                    .font(FontId::monospace(11.5))
                                    .hint_text("Cole sua API key aqui..."),
                            );
                        }

                        ui.label(
                            RichText::new("Pasta do Projeto (Workspace Local)")
                                .font(FontId::monospace(10.5))
                                .color(p.muted),
                        );
                        ui.add_sized(
                            Vec2::new(field_w, 26.0),
                            TextEdit::singleline(dev_draft.workspace_dir)
                                .font(FontId::monospace(11.5))
                                .hint_text("C:\\caminho\\do\\seu\\projeto"),
                        );

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if pill_button(ui, "SALVAR KIT DEV", true, p) {
                                actions.push(UiAction::SaveDevSettings);
                            }
                            if pill_button(ui, "ABRIR STUDIO (TELA CHEIA)", false, p) {
                                actions.push(UiAction::OpenAgenticStudio);
                            }
                        });
                    });
                });
        });
}

fn section_header(ui: &mut egui::Ui, width: f32, title: &str, p: &Palette) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, p.border_line),
    );
    ui.label(
        RichText::new(title)
            .font(FontId::monospace(11.0))
            .color(p.muted),
    );
}

fn settings_card(
    ui: &mut egui::Ui,
    width: f32,
    p: &Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_line))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(width - 32.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            add_contents(ui);
        });
}

fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    p: &Palette,
    right_control: impl FnOnce(&mut egui::Ui),
) {
    let text_w = (ui.available_width() - 210.0).max(200.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width(text_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(13.5).strong().color(p.ink));
            ui.label(RichText::new(desc).size(11.5).color(p.muted));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            right_control(ui);
        });
    });
}

fn row_divider(ui: &mut egui::Ui, p: &Palette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, p.border_subtle),
    );
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool, p: &Palette) -> bool {
    let (bg, fg, border) = if active {
        (p.accent, p.accent_ink, p.accent)
    } else {
        (p.bg_base, p.tag_ink, p.border_line)
    };
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(FontId::monospace(10.5))
                .strong()
                .color(fg),
        )
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(44.0, 26.0)),
    )
    .clicked()
}

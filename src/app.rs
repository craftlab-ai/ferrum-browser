use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::browser::manager::TabManager;
use crate::browser::omnibox::{OmniboxTarget, SearchEngine, resolve_input};
use crate::browser::shield::{ShieldFeature, extract_host_slice, normalize_host};
use crate::browser::tab::TabKind;
use crate::browser::webview_win::{
    ContentBounds, cancel_download, focus_parent_window, reveal_download_in_folder,
};
use crate::browser::win_chrome::{
    apply_windows_chrome, build_craftlab_window_icon, open_windows_default_apps,
};
use crate::dev::agent::{
    AgentExecMode, AgentRequestParams, AiProvider, ChatMessage, ChatRole, cycle_antigravity_model,
    find_agy_binary, open_antigravity_login_terminal, spawn_agent_request,
};
use crate::dev::terminal::spawn_terminal_command;
use crate::dev::workspace::{read_workspace_file, scan_workspace_files, write_workspace_file};
use crate::events::{BrowserEvent, BrowserShortcut, DownloadStatus};
use crate::storage::db::{BookmarkEntry, OmniboxSuggestion, SpeedDialEntry, Storage};
use crate::ui::chrome::{
    BUG_BAR_HEIGHT, BugReportNotice, ChromeState, DOWNLOAD_BAR_HEIGHT, DownloadItem,
    FIND_BAR_HEIGHT, FindBarState, UiAction, render_bug_report_bar, render_download_bar,
    render_find_bar, render_left_sidebar,
};
use crate::ui::dev_workspace::{
    ConsoleEntry, DEV_DOCK_WIDTH, DevAction, DevSubTab, DevWorkspaceState, RightToolDrawer,
    TerminalEntry, render_agentic_studio, render_dev_right_dock,
};
use crate::ui::new_tab::{AddShortcutDraft, NewTabView, render_new_tab_page};
use crate::ui::settings::{DevSettingsDraft, SettingsViewData, render_settings_page};
use crate::ui::soft_renderer::{SoftRenderer, VisibleInsets};
use crate::ui::theme;

const PERIODIC_TICK_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct CliStartupOptions {
    pub startup_urls: Vec<String>,
    pub theme_override: Option<theme::ThemeMode>,
    pub dev_mode_override: Option<bool>,
    pub dev_fullscreen_override: Option<bool>,
    pub workspace_override: Option<String>,
    pub provider_override: Option<AiProvider>,
}

pub struct FerrumApp {
    proxy: EventLoopProxy<BrowserEvent>,
    startup_urls: Vec<String>,
    window: Option<Arc<Window>>,
    renderer: Option<SoftRenderer>,
    tabs: Option<TabManager>,
    storage: Option<Storage>,
    speed_dial: Vec<SpeedDialEntry>,
    bookmarks: Vec<BookmarkEntry>,
    allowlist_cache: Vec<String>,
    custom_rules_cache: Vec<String>,
    history_count_cache: usize,
    restore_session: bool,
    theme_mode: theme::ThemeMode,
    backdrop: theme::CanvasBackdrop,
    sidebar_collapsed: bool,
    dev: DevWorkspaceState,
    custom_rule_draft: String,
    suggestions: Vec<OmniboxSuggestion>,
    selected_suggestion: Option<usize>,
    last_suggestion_query: String,
    add_shortcut_draft: AddShortcutDraft,
    find_bar: FindBarState,
    downloads: Vec<DownloadItem>,
    bug_report_notice: Option<BugReportNotice>,
    pending_clipboard_text: Option<String>,
    address_draft: String,
    new_tab_search_draft: String,
    omnibox_has_focus: bool,
    request_focus_omnibox: bool,
    last_left_width: f32,
    last_right_width: f32,
    last_top_height: f32,
    last_bottom_height: f32,
    modifiers: ModifiersState,
    cursor_x: f64,
    cursor_y: f64,
    last_periodic_tick: Instant,
    next_repaint_at: Option<Instant>,
}

impl FerrumApp {
    pub fn new(proxy: EventLoopProxy<BrowserEvent>, cli: CliStartupOptions) -> Self {
        let storage = Storage::open_default().ok();
        let speed_dial = storage
            .as_ref()
            .map(Storage::list_speed_dial)
            .unwrap_or_default();
        let bookmarks = storage
            .as_ref()
            .map(|s| s.list_bookmarks(8))
            .unwrap_or_default();
        let allowlist_cache = storage
            .as_ref()
            .map(Storage::list_allowlist)
            .unwrap_or_default();
        let custom_rules_cache = storage
            .as_ref()
            .map(Storage::list_custom_shield_rules)
            .unwrap_or_default();
        let history_count_cache = storage
            .as_ref()
            .map(Storage::history_count)
            .unwrap_or(0);
        let restore_session = storage
            .as_ref()
            .and_then(|s| s.get_setting("restore_session").ok().flatten())
            .is_none_or(|v| v != "0");
        let theme_mode = cli.theme_override.unwrap_or_else(|| {
            storage
                .as_ref()
                .and_then(|s| s.get_setting("theme_mode").ok().flatten())
                .map(|v| theme::ThemeMode::from_setting(&v))
                .unwrap_or_default()
        });
        let backdrop = storage
            .as_ref()
            .and_then(|s| s.get_setting("canvas_backdrop").ok().flatten())
            .map(|v| theme::CanvasBackdrop::from_setting(&v))
            .unwrap_or_default();

        let mut dev = DevWorkspaceState {
            agy_detected: find_agy_binary().is_some(),
            ..DevWorkspaceState::default()
        };
        if let Some(store) = &storage {
            if let Ok(Some(v)) = store.get_setting("dev_mode") {
                dev.enabled = v == "1";
                dev.panel_open = dev.enabled;
            }
            if let Ok(Some(v)) = store.get_setting("dev_fullscreen") {
                dev.fullscreen = v != "0";
            }
            if let Ok(Some(v)) = store.get_setting("dev_provider") {
                dev.ai_config.provider = AiProvider::from_setting(&v);
                dev.ai_config.model = dev.ai_config.provider.default_model().to_string();
                dev.ai_config.base_url = dev.ai_config.provider.default_base_url().to_string();
            }
            if let Ok(Some(v)) = store.get_setting("dev_exec_mode") {
                dev.ai_config.exec_mode = AgentExecMode::from_setting(&v);
            }
            if let Ok(Some(v)) = store.get_setting("dev_model")
                && !v.trim().is_empty()
            {
                dev.ai_config.model = v;
            }
            if let Ok(Some(v)) = store.get_setting("dev_base_url")
                && !v.trim().is_empty()
            {
                dev.ai_config.base_url = v;
            }
            if let Ok(Some(v)) = store.get_setting("dev_api_key") {
                dev.ai_config.api_key = v;
            }
            if let Ok(Some(v)) = store.get_setting("dev_auto_page_ctx") {
                dev.ai_config.auto_page_context = v != "0";
                dev.include_page_ctx = dev.ai_config.auto_page_context;
            }
            if let Ok(Some(v)) = store.get_setting("dev_workspace_dir")
                && !v.trim().is_empty()
            {
                dev.workspace_dir = v;
            }
            dev.conversations = store.list_dev_conversations(30);
            if let Some(latest) = dev.conversations.first().cloned() {
                dev.active_conversation_id = Some(latest.id);
                dev.active_conversation_title = latest.title;
                dev.active_agy_conversation_id = if latest.agy_conversation_id.is_empty() {
                    None
                } else {
                    Some(latest.agy_conversation_id)
                };
                dev.messages = store
                    .list_dev_messages(latest.id)
                    .into_iter()
                    .map(|m| match ChatRole::from_str(&m.role) {
                        ChatRole::User => ChatMessage::user(m.text),
                        ChatRole::Assistant => ChatMessage::assistant(m.text, m.meta),
                        ChatRole::System => ChatMessage::system(m.text),
                    })
                    .collect();
            }
        }
        if let Some(enabled) = cli.dev_mode_override {
            dev.enabled = enabled;
            dev.panel_open = enabled;
        }
        if let Some(fs) = cli.dev_fullscreen_override {
            dev.fullscreen = fs;
        }
        if let Some(ws) = cli.workspace_override {
            dev.workspace_dir = ws;
        }
        if let Some(prov) = cli.provider_override {
            dev.ai_config.provider = prov;
            dev.ai_config.model = prov.default_model().to_string();
            dev.ai_config.base_url = prov.default_base_url().to_string();
        }
        if cli
            .startup_urls
            .iter()
            .any(|u| u.eq_ignore_ascii_case("ferrum://settings"))
        {
            dev.panel_open = false;
        }
        if dev.enabled {
            dev.files = scan_workspace_files(&dev.workspace_dir);
            for entry in dev.files.iter().filter(|e| !e.is_dir) {
                let lower = entry.rel_path.to_ascii_lowercase();
                if matches!(
                    lower.rsplit('.').next(),
                    Some("rs" | "toml" | "md" | "ts" | "tsx" | "js" | "jsx" | "py" | "json" | "html" | "css" | "txt")
                ) && let Ok(content) = read_workspace_file(&dev.workspace_dir, &entry.rel_path)
                {
                    dev.open_file_path = Some(entry.rel_path.clone());
                    dev.editor_buffer = content;
                    break;
                }
            }
        }

        let initial_right_w = if dev.is_right_dock_visible() {
            DEV_DOCK_WIDTH
        } else {
            0.0
        };

        Self {
            proxy,
            startup_urls: cli.startup_urls,
            window: None,
            renderer: None,
            tabs: None,
            storage,
            speed_dial,
            bookmarks,
            allowlist_cache,
            custom_rules_cache,
            history_count_cache,
            restore_session,
            theme_mode,
            backdrop,
            sidebar_collapsed: false,
            dev,
            custom_rule_draft: String::new(),
            suggestions: Vec::new(),
            selected_suggestion: None,
            last_suggestion_query: String::new(),
            add_shortcut_draft: AddShortcutDraft::default(),
            find_bar: FindBarState::default(),
            downloads: Vec::new(),
            bug_report_notice: None,
            pending_clipboard_text: None,
            address_draft: String::new(),
            new_tab_search_draft: String::new(),
            omnibox_has_focus: false,
            request_focus_omnibox: false,
            last_left_width: theme::SIDEBAR_WIDTH_EXPANDED,
            last_right_width: initial_right_w,
            last_top_height: 0.0,
            last_bottom_height: 0.0,
            modifiers: ModifiersState::empty(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            last_periodic_tick: Instant::now(),
            next_repaint_at: None,
        }
    }

    fn refresh_bookmarks(&mut self) {
        if let Some(store) = &self.storage {
            self.bookmarks = store.list_bookmarks(8);
        }
    }

    fn refresh_speed_dial(&mut self) {
        if let Some(store) = &self.storage {
            self.speed_dial = store.list_speed_dial();
        }
    }

    fn persist_session(&mut self) {
        if let (Some(store), Some(tabs)) = (&mut self.storage, &self.tabs) {
            let exported = tabs.export_session();
            store.save_session(&exported);
        }
    }

    fn refresh_suggestions(&mut self) {
        if !self.omnibox_has_focus || self.sidebar_collapsed {
            if !self.suggestions.is_empty() {
                self.suggestions.clear();
                self.selected_suggestion = None;
                self.last_suggestion_query.clear();
            }
            return;
        }
        let query = self.address_draft.trim();
        if query == self.last_suggestion_query {
            return;
        }
        self.last_suggestion_query = query.to_string();
        self.selected_suggestion = None;
        if query.is_empty() {
            self.suggestions.clear();
        } else if let Some(store) = &self.storage {
            self.suggestions = store.autocomplete(query, 5);
        }
    }

    fn sync_content_bounds(
        &mut self,
        left_width: f32,
        right_width: f32,
        top_height: f32,
        bottom_height: f32,
    ) {
        if (left_width - self.last_left_width).abs() < 0.5
            && (right_width - self.last_right_width).abs() < 0.5
            && (top_height - self.last_top_height).abs() < 0.5
            && (bottom_height - self.last_bottom_height).abs() < 0.5
        {
            return;
        }
        self.last_left_width = left_width;
        self.last_right_width = right_width;
        self.last_top_height = top_height;
        self.last_bottom_height = bottom_height;
        if let (Some(window), Some(tabs)) = (&self.window, &mut self.tabs) {
            let bounds = ContentBounds::from_insets(
                window.inner_size(),
                window.scale_factor(),
                left_width,
                right_width,
                top_height,
                bottom_height,
            );
            tabs.update_bounds(bounds);
        }
    }

    fn sync_dev_webview_visibility(&mut self) {
        let hide_web = self.dev.is_fullscreen_visible();
        if let Some(tabs) = &self.tabs {
            tabs.set_active_webview_visible(!hide_web);
        }
        let right_w = if self.dev.is_right_dock_visible() {
            DEV_DOCK_WIDTH
        } else {
            0.0
        };
        self.sync_content_bounds(
            self.last_left_width,
            right_w,
            self.last_top_height,
            self.last_bottom_height,
        );
    }

    fn persist_dev_settings(&self) {
        if let Some(store) = &self.storage {
            let _ = store.set_setting("dev_mode", if self.dev.enabled { "1" } else { "0" });
            let _ = store.set_setting(
                "dev_fullscreen",
                if self.dev.fullscreen { "1" } else { "0" },
            );
            let _ = store.set_setting("dev_provider", self.dev.ai_config.provider.as_str());
            let _ = store.set_setting(
                "dev_exec_mode",
                self.dev.ai_config.exec_mode.as_cli_flag(),
            );
            let _ = store.set_setting("dev_model", self.dev.ai_config.model.trim());
            let _ = store.set_setting("dev_base_url", self.dev.ai_config.base_url.trim());
            let _ = store.set_setting("dev_api_key", self.dev.ai_config.api_key.trim());
            let _ = store.set_setting(
                "dev_auto_page_ctx",
                if self.dev.ai_config.auto_page_context {
                    "1"
                } else {
                    "0"
                },
            );
            let _ = store.set_setting("dev_workspace_dir", self.dev.workspace_dir.trim());
        }
    }

    fn refresh_dev_conversations(&mut self) {
        if let Some(store) = &self.storage {
            self.dev.conversations = store.list_dev_conversations(30);
        }
    }

    fn dispatch_agent_prompt(&mut self, prompt: String) {
        let trimmed = prompt.trim();
        if trimmed.is_empty() || self.dev.agent_busy {
            return;
        }
        let clean_prompt = trimmed.to_string();

        if self.dev.active_conversation_id.is_none()
            && let Some(store) = &self.storage
        {
            let title: String = clean_prompt
                .lines()
                .next()
                .unwrap_or("Nova Conversa")
                .chars()
                .take(42)
                .collect();
            if let Some(cid) = store.create_dev_conversation(&title) {
                self.dev.active_conversation_id = Some(cid);
                self.dev.active_conversation_title = title;
                self.dev.active_agy_conversation_id = None;
            }
        }
        if let (Some(store), Some(cid)) = (&self.storage, self.dev.active_conversation_id) {
            store.append_dev_message(cid, "user", &clean_prompt, "");
            self.dev.conversations = store.list_dev_conversations(30);
        }

        self.dev.messages.push(ChatMessage::user(clean_prompt.clone()));
        let req_id = self.dev.next_request_id;
        self.dev.next_request_id += 1;
        self.dev.pending_request_id = Some(req_id);
        self.dev.agent_busy = true;

        let (active_url, active_title) = self
            .tabs
            .as_ref()
            .and_then(|t| t.active_meta())
            .map(|m| (m.url.clone(), m.title.clone()))
            .unwrap_or_default();
        let ctx = self.dev.build_context_block(&active_url, &active_title);

        spawn_agent_request(
            AgentRequestParams {
                request_id: req_id,
                config: self.dev.ai_config.clone(),
                workspace_dir: self.dev.workspace_dir.clone(),
                agy_conversation_id: self.dev.active_agy_conversation_id.clone(),
                history: self.dev.messages.clone(),
                latest_user_prompt: clean_prompt,
                context_block: ctx,
            },
            self.proxy.clone(),
        );
    }

    fn sync_address_and_title(&mut self, force_address: bool) {
        let Some(tabs) = &self.tabs else {
            return;
        };
        if force_address || !self.omnibox_has_focus {
            self.address_draft = tabs.active_display_url();
        }
        if let Some(window) = &self.window {
            let title = tabs
                .active_meta()
                .map(|m| format!("{} — Ferrum", m.title))
                .unwrap_or_else(|| "Ferrum".to_string());
            window.set_title(&title);
        }
    }

    fn toggle_active_bookmark(&mut self) {
        let Some((url, title)) = self
            .tabs
            .as_ref()
            .and_then(|t| t.active_meta())
            .map(|m| (m.url.clone(), m.title.clone()))
        else {
            return;
        };
        if let Some(store) = &self.storage {
            let _ = store.toggle_bookmark(&url, &title);
            self.refresh_bookmarks();
        }
    }

    fn execute_shortcut(&mut self, shortcut: BrowserShortcut) {
        let Some(window) = self.window.clone() else {
            return;
        };
        match shortcut {
            BrowserShortcut::NewTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.open_native_tab();
                }
                focus_parent_window(&window);
                self.sync_address_and_title(true);
                self.persist_session();
            }
            BrowserShortcut::NewPrivateTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.open_private_tab();
                }
                focus_parent_window(&window);
                self.sync_address_and_title(true);
            }
            BrowserShortcut::CloseTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.close_active_tab(&window);
                }
                self.sync_address_and_title(true);
                self.persist_session();
            }
            BrowserShortcut::ReopenClosedTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.reopen_closed_tab(&window);
                }
                self.sync_address_and_title(true);
                self.persist_session();
            }
            BrowserShortcut::TogglePinTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.toggle_pin_active_tab();
                }
                self.persist_session();
            }
            BrowserShortcut::ToggleBookmark => {
                self.toggle_active_bookmark();
            }
            BrowserShortcut::ToggleSidebar => {
                self.sidebar_collapsed = !self.sidebar_collapsed;
                let left_w = if self.sidebar_collapsed {
                    theme::SIDEBAR_WIDTH_COLLAPSED
                } else {
                    theme::SIDEBAR_WIDTH_EXPANDED
                };
                self.sync_content_bounds(
                    left_w,
                    self.last_right_width,
                    self.last_top_height,
                    self.last_bottom_height,
                );
            }
            BrowserShortcut::FocusAddressBar => {
                if self.sidebar_collapsed {
                    self.sidebar_collapsed = false;
                    self.sync_content_bounds(
                        theme::SIDEBAR_WIDTH_EXPANDED,
                        self.last_right_width,
                        self.last_top_height,
                        self.last_bottom_height,
                    );
                }
                focus_parent_window(&window);
                self.request_focus_omnibox = true;
            }
            BrowserShortcut::FindInPage => {
                focus_parent_window(&window);
                self.find_bar.open = true;
                self.find_bar.request_focus = true;
            }
            BrowserShortcut::ZoomIn => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.adjust_zoom(0.10);
                }
            }
            BrowserShortcut::ZoomOut => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.adjust_zoom(-0.10);
                }
            }
            BrowserShortcut::ZoomReset => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.reset_zoom();
                }
            }
            BrowserShortcut::Reload => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.reload();
                }
            }
            BrowserShortcut::Stop => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.stop();
                }
            }
            BrowserShortcut::Back => {
                if let Some(tabs) = &self.tabs {
                    tabs.go_back();
                }
            }
            BrowserShortcut::Forward => {
                if let Some(tabs) = &self.tabs {
                    tabs.go_forward();
                }
            }
            BrowserShortcut::NextTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.cycle_tab(1, &window);
                }
                self.sync_address_and_title(true);
                self.persist_session();
            }
            BrowserShortcut::PrevTab => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.cycle_tab(-1, &window);
                }
                self.sync_address_and_title(true);
                self.persist_session();
            }
            BrowserShortcut::SelectTab(idx) => {
                if let Some(tabs) = &mut self.tabs {
                    tabs.select_tab_by_index(idx, &window);
                }
                self.sync_address_and_title(true);
                self.persist_session();
            }
            BrowserShortcut::ToggleDevTools => {
                if let Some(tabs) = &self.tabs {
                    tabs.open_devtools();
                }
            }
            BrowserShortcut::ToggleDevWorkspace => {
                if !self.dev.enabled {
                    self.dev.enabled = true;
                    self.dev.panel_open = true;
                    self.persist_dev_settings();
                } else {
                    self.dev.panel_open = !self.dev.panel_open;
                }
                if self.dev.panel_open && self.dev.files.is_empty() {
                    self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                }
                if self.dev.panel_open
                    && self.dev.ai_config.auto_page_context
                    && let Some(tabs) = &self.tabs
                {
                    let _ = tabs.request_active_page_snapshot();
                }
                self.sync_dev_webview_visibility();
                focus_parent_window(&window);
            }
            BrowserShortcut::ToggleWindowFullscreen => {
                let next = !self.dev.window_fullscreen;
                self.dev.window_fullscreen = next;
                window.set_fullscreen(if next {
                    Some(Fullscreen::Borderless(None))
                } else {
                    None
                });
            }
            BrowserShortcut::ToggleShield => {
                if let Some(tabs) = &self.tabs {
                    let enabled = tabs.shield().toggle();
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting("shield_enabled", if enabled { "1" } else { "0" });
                    }
                    tabs.sync_shield_policies();
                }
            }
        }
        window.request_redraw();
    }

    fn handle_ui_actions(&mut self, actions: Vec<UiAction>) {
        if actions.is_empty() {
            return;
        }
        let Some(window) = self.window.clone() else {
            return;
        };

        for action in actions {
            match action {
                UiAction::NewTab => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.open_native_tab();
                    }
                    focus_parent_window(&window);
                    self.sync_address_and_title(true);
                    self.persist_session();
                }
                UiAction::NewPrivateTab => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.open_private_tab();
                    }
                    focus_parent_window(&window);
                    self.sync_address_and_title(true);
                }
                UiAction::OpenSettings => {
                    if self.dev.fullscreen {
                        self.dev.panel_open = false;
                        self.sync_dev_webview_visibility();
                    }
                    if let Some(tabs) = &mut self.tabs {
                        tabs.open_settings_tab();
                    }
                    focus_parent_window(&window);
                    self.sync_address_and_title(true);
                }
                UiAction::OpenDefaultApps => {
                    open_windows_default_apps();
                }
                UiAction::ToggleSidebar => {
                    self.sidebar_collapsed = !self.sidebar_collapsed;
                    let left_w = if self.sidebar_collapsed {
                        theme::SIDEBAR_WIDTH_COLLAPSED
                    } else {
                        theme::SIDEBAR_WIDTH_EXPANDED
                    };
                    self.sync_content_bounds(
                        left_w,
                        self.last_right_width,
                        self.last_top_height,
                        self.last_bottom_height,
                    );
                }
                UiAction::SelectTab(id) => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.select_tab(id, &window);
                    }
                    self.sync_address_and_title(true);
                    self.persist_session();
                }
                UiAction::CloseTab(id) => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.close_tab(id, &window);
                    }
                    self.sync_address_and_title(true);
                    self.persist_session();
                }
                UiAction::TogglePinTab(id) => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.toggle_pin_tab(id);
                    }
                    self.persist_session();
                }
                UiAction::ToggleMuteTab(id) => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.toggle_mute_tab(id);
                    }
                }
                UiAction::SuspendTab(id) => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.suspend_tab(id);
                    }
                }
                UiAction::SuspendAllInactive => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.suspend_all_inactive();
                    }
                }
                UiAction::Back => {
                    if let Some(tabs) = &self.tabs {
                        tabs.go_back();
                    }
                }
                UiAction::Forward => {
                    if let Some(tabs) = &self.tabs {
                        tabs.go_forward();
                    }
                }
                UiAction::Reload => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.reload();
                    }
                }
                UiAction::Stop => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.stop();
                    }
                }
                UiAction::GoHome => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.go_home_active();
                    }
                    focus_parent_window(&window);
                    self.sync_address_and_title(true);
                    self.persist_session();
                }
                UiAction::NavigateInput(input) => {
                    if self.dev.is_fullscreen_visible() {
                        self.dev.fullscreen = false;
                        self.sync_dev_webview_visibility();
                    }
                    self.omnibox_has_focus = false;
                    self.suggestions.clear();
                    self.selected_suggestion = None;
                    if let Some(tabs) = &mut self.tabs {
                        tabs.navigate_active(&window, &input);
                    }
                    self.sync_address_and_title(true);
                    self.persist_session();
                }
                UiAction::ToggleBookmark => {
                    self.toggle_active_bookmark();
                }
                UiAction::ResetZoom => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.reset_zoom();
                    }
                }
                UiAction::FindNext(q) => {
                    if let Some(tabs) = &self.tabs {
                        tabs.find_in_active(&q, false);
                    }
                }
                UiAction::FindPrev(q) => {
                    if let Some(tabs) = &self.tabs {
                        tabs.find_in_active(&q, true);
                    }
                }
                UiAction::CloseFind => {
                    self.find_bar.open = false;
                    self.find_bar.query.clear();
                    if let Some(tabs) = &self.tabs {
                        tabs.clear_find_active();
                    }
                }
                UiAction::CancelDownload(id) => {
                    cancel_download(id);
                }
                UiAction::RevealDownload(path) => {
                    reveal_download_in_folder(&path);
                }
                UiAction::DismissDownloads => {
                    self.downloads
                        .retain(|d| d.status == DownloadStatus::InProgress);
                }
                UiAction::AddSpeedDial { title, url, desc } => {
                    if let Some(store) = &self.storage {
                        store.add_speed_dial(&title, &url, &desc);
                        self.refresh_speed_dial();
                    }
                }
                UiAction::DeleteSpeedDial(id) => {
                    if let Some(store) = &self.storage {
                        store.delete_speed_dial(id);
                        self.refresh_speed_dial();
                    }
                }
                UiAction::ToggleSearchEngine => {
                    if let Some(tabs) = &mut self.tabs {
                        let engine = tabs.toggle_search_engine();
                        if let Some(store) = &self.storage {
                            let val = match engine {
                                SearchEngine::Google => "google",
                                SearchEngine::DuckDuckGo => "ddg",
                            };
                            let _ = store.set_setting("search_engine", val);
                        }
                    }
                }
                UiAction::SetThemeMode(mode) => {
                    self.theme_mode = mode;
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting("theme_mode", mode.as_str());
                    }
                    if let Some(renderer) = &mut self.renderer {
                        renderer.set_theme_mode(mode);
                    }
                    apply_windows_chrome(&window, mode);
                }
                UiAction::ToggleThemeMode => {
                    let mode = self.theme_mode.toggle();
                    self.theme_mode = mode;
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting("theme_mode", mode.as_str());
                    }
                    if let Some(renderer) = &mut self.renderer {
                        renderer.set_theme_mode(mode);
                    }
                    apply_windows_chrome(&window, mode);
                }
                UiAction::SetBackdrop(mode) => {
                    self.backdrop = mode;
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting("canvas_backdrop", mode.as_str());
                    }
                }
                UiAction::ToggleRestoreSession => {
                    self.restore_session = !self.restore_session;
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting(
                            "restore_session",
                            if self.restore_session { "1" } else { "0" },
                        );
                    }
                }
                UiAction::SetAutoSuspendMins(mins) => {
                    if let Some(tabs) = &mut self.tabs {
                        tabs.set_auto_suspend_mins(mins);
                    }
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting("auto_suspend_mins", &mins.to_string());
                    }
                }
                UiAction::ClearHistory => {
                    if let Some(store) = &self.storage {
                        let _ = store.clear_history();
                        self.history_count_cache = 0;
                        self.suggestions.clear();
                    }
                }
                UiAction::AddCustomShieldRule(domain) => {
                    if let Some(tabs) = &self.tabs {
                        tabs.shield().add_custom_rule(&domain);
                    }
                    if let Some(store) = &self.storage {
                        store.add_custom_shield_rule(&domain);
                        self.custom_rules_cache = store.list_custom_shield_rules();
                    }
                }
                UiAction::RemoveCustomShieldRule(domain) => {
                    if let Some(tabs) = &self.tabs {
                        tabs.shield().remove_custom_rule(&domain);
                    }
                    if let Some(store) = &self.storage {
                        store.remove_custom_shield_rule(&domain);
                        self.custom_rules_cache = store.list_custom_shield_rules();
                    }
                }
                UiAction::ToggleSiteAllowlist(host) => {
                    let norm = normalize_host(&host);
                    if let Some(store) = &self.storage {
                        let allowed = store.toggle_allowlist(&norm);
                        if let Some(tabs) = &self.tabs {
                            tabs.shield().set_host_allowed(&norm, allowed);
                            tabs.sync_shield_policies();
                        }
                        self.allowlist_cache = store.list_allowlist();
                    }
                }
                UiAction::ToggleShield => {
                    if let Some(tabs) = &self.tabs {
                        let enabled = tabs.shield().toggle();
                        if let Some(store) = &self.storage {
                            let _ =
                                store.set_setting("shield_enabled", if enabled { "1" } else { "0" });
                        }
                        tabs.sync_shield_policies();
                    }
                }
                UiAction::ToggleShieldFeature(feature) => {
                    if let Some(tabs) = &self.tabs {
                        let new_val = if !tabs.shield().is_enabled() {
                            tabs.shield().set_enabled(true);
                            if let Some(store) = &self.storage {
                                let _ = store.set_setting("shield_enabled", "1");
                            }
                            tabs.shield().set_feature(feature, true);
                            true
                        } else {
                            tabs.shield().toggle_feature(feature)
                        };
                        if let Some(store) = &self.storage {
                            let _ = store.set_setting(
                                feature.setting_key(),
                                if new_val { "1" } else { "0" },
                            );
                        }
                        tabs.sync_shield_policies();
                    }
                }
                UiAction::ToggleDevTools => {
                    if let Some(tabs) = &self.tabs {
                        tabs.open_devtools();
                    }
                }
                UiAction::ToggleDevMode => {
                    self.dev.enabled = !self.dev.enabled;
                    self.dev.panel_open = self.dev.enabled && !self.dev.fullscreen;
                    if self.dev.enabled && self.dev.files.is_empty() {
                        self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                    }
                    self.persist_dev_settings();
                    self.sync_dev_webview_visibility();
                }
                UiAction::ToggleDevPanel => {
                    if !self.dev.enabled {
                        self.dev.enabled = true;
                        self.dev.panel_open = true;
                        self.persist_dev_settings();
                    } else {
                        self.dev.panel_open = !self.dev.panel_open;
                    }
                    if self.dev.panel_open {
                        if self.dev.files.is_empty() {
                            self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                        }
                        if self.dev.ai_config.auto_page_context
                            && let Some(tabs) = &self.tabs
                        {
                            let _ = tabs.request_active_page_snapshot();
                        }
                        focus_parent_window(&window);
                    }
                    self.sync_dev_webview_visibility();
                }
                UiAction::OpenAgenticStudio => {
                    self.dev.enabled = true;
                    self.dev.fullscreen = true;
                    self.dev.panel_open = true;
                    if self.dev.files.is_empty() {
                        self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                    }
                    self.persist_dev_settings();
                    self.sync_dev_webview_visibility();
                    focus_parent_window(&window);
                }
                UiAction::SetDevFullscreen(fs) => {
                    self.dev.fullscreen = fs;
                    self.persist_dev_settings();
                    self.sync_dev_webview_visibility();
                }
                UiAction::SetAiProvider(provider) => {
                    self.dev.ai_config.provider = provider;
                    self.dev.ai_config.model = provider.default_model().to_string();
                    self.dev.ai_config.base_url = provider.default_base_url().to_string();
                    self.dev.agy_detected = find_agy_binary().is_some();
                    self.persist_dev_settings();
                }
                UiAction::SetAiModel(model) => {
                    self.dev.ai_config.model = model;
                    self.persist_dev_settings();
                }
                UiAction::SetAgentExecMode(mode) => {
                    self.dev.ai_config.exec_mode = mode;
                    self.persist_dev_settings();
                }
                UiAction::OpenAntigravityLogin => {
                    open_antigravity_login_terminal();
                    self.dev.agy_detected = find_agy_binary().is_some();
                }
                UiAction::ToggleDevAutoPageCtx => {
                    self.dev.ai_config.auto_page_context = !self.dev.ai_config.auto_page_context;
                    self.dev.include_page_ctx = self.dev.ai_config.auto_page_context;
                    self.persist_dev_settings();
                }
                UiAction::SaveDevSettings => {
                    self.persist_dev_settings();
                    self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                }
                UiAction::CaptureBugReport => {
                    self.capture_bug_report();
                }
                UiAction::DismissBugReport => {
                    self.bug_report_notice = None;
                }
            }
        }
        window.request_redraw();
    }

    fn handle_dev_actions(&mut self, actions: Vec<DevAction>) {
        if actions.is_empty() {
            return;
        }
        let Some(window) = self.window.clone() else {
            return;
        };

        for action in actions {
            match action {
                DevAction::TogglePanel => {
                    self.dev.panel_open = !self.dev.panel_open;
                    self.sync_dev_webview_visibility();
                }
                DevAction::ToggleFullscreen => {
                    self.dev.fullscreen = !self.dev.fullscreen;
                    self.persist_dev_settings();
                    self.sync_dev_webview_visibility();
                }
                DevAction::ToggleWindowFullscreen => {
                    let next = !self.dev.window_fullscreen;
                    self.dev.window_fullscreen = next;
                    window.set_fullscreen(if next {
                        Some(Fullscreen::Borderless(None))
                    } else {
                        None
                    });
                }
                DevAction::ToggleThemeMode => {
                    let mode = self.theme_mode.toggle();
                    self.theme_mode = mode;
                    if let Some(store) = &self.storage {
                        let _ = store.set_setting("theme_mode", mode.as_str());
                    }
                    if let Some(renderer) = &mut self.renderer {
                        renderer.set_theme_mode(mode);
                    }
                    apply_windows_chrome(&window, mode);
                }
                DevAction::NewConversation => {
                    self.dev.active_conversation_id = None;
                    self.dev.active_conversation_title = "Nova Conversa".to_string();
                    self.dev.active_agy_conversation_id = None;
                    self.dev.messages.clear();
                    self.dev.agent_busy = false;
                    self.dev.pending_request_id = None;
                }
                DevAction::SelectConversation(cid) => {
                    if let Some(conv) = self.dev.conversations.iter().find(|c| c.id == cid).cloned()
                    {
                        self.dev.active_conversation_id = Some(conv.id);
                        self.dev.active_conversation_title = conv.title;
                        self.dev.active_agy_conversation_id =
                            if conv.agy_conversation_id.is_empty() {
                                None
                            } else {
                                Some(conv.agy_conversation_id)
                            };
                        if let Some(store) = &self.storage {
                            self.dev.messages = store
                                .list_dev_messages(conv.id)
                                .into_iter()
                                .map(|m| match ChatRole::from_str(&m.role) {
                                    ChatRole::User => ChatMessage::user(m.text),
                                    ChatRole::Assistant => ChatMessage::assistant(m.text, m.meta),
                                    ChatRole::System => ChatMessage::system(m.text),
                                })
                                .collect();
                        }
                    }
                }
                DevAction::DeleteConversation(cid) => {
                    if let Some(store) = &self.storage {
                        store.delete_dev_conversation(cid);
                    }
                    if self.dev.active_conversation_id == Some(cid) {
                        self.dev.active_conversation_id = None;
                        self.dev.active_conversation_title = "Nova Conversa".to_string();
                        self.dev.active_agy_conversation_id = None;
                        self.dev.messages.clear();
                    }
                    self.refresh_dev_conversations();
                }
                DevAction::CycleModel => {
                    if self.dev.ai_config.provider == AiProvider::Antigravity {
                        self.dev.ai_config.model =
                            cycle_antigravity_model(&self.dev.ai_config.model);
                        self.persist_dev_settings();
                    }
                }
                DevAction::CycleExecMode => {
                    self.dev.ai_config.exec_mode = self.dev.ai_config.exec_mode.cycle();
                    self.persist_dev_settings();
                }
                DevAction::OpenSettings => {
                    if self.dev.fullscreen {
                        self.dev.panel_open = false;
                        self.sync_dev_webview_visibility();
                    }
                    if let Some(tabs) = &mut self.tabs {
                        tabs.open_settings_tab();
                    }
                    focus_parent_window(&window);
                    self.sync_address_and_title(true);
                }
                DevAction::ScanFiles => {
                    self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                    self.dev.editor_status =
                        format!("{} itens encontrados.", self.dev.files.len());
                }
                DevAction::OpenFile(rel_path) => {
                    match read_workspace_file(&self.dev.workspace_dir, &rel_path) {
                        Ok(content) => {
                            self.dev.open_file_path = Some(rel_path);
                            self.dev.editor_buffer = content;
                            self.dev.editor_dirty = false;
                            self.dev.editor_status.clear();
                        }
                        Err(err) => {
                            self.dev.editor_status = err;
                        }
                    }
                }
                DevAction::SaveFile => {
                    if let Some(rel_path) = self.dev.open_file_path.clone() {
                        match write_workspace_file(
                            &self.dev.workspace_dir,
                            &rel_path,
                            &self.dev.editor_buffer,
                        ) {
                            Ok(saved) => {
                                self.dev.editor_dirty = false;
                                self.dev.editor_status = format!("Salvo: {saved}");
                            }
                            Err(err) => {
                                self.dev.editor_status = err;
                            }
                        }
                    }
                }
                DevAction::SendChat(prompt) => {
                    self.dispatch_agent_prompt(prompt);
                }
                DevAction::ClearChat => {
                    self.dev.messages.clear();
                    self.dev.agent_busy = false;
                    self.dev.pending_request_id = None;
                }
                DevAction::CapturePageSnapshot => {
                    if let Some(tabs) = &self.tabs
                        && !tabs.request_active_page_snapshot()
                    {
                        self.dev.messages.push(ChatMessage::system(
                            "Abra um site ou localhost na aba para capturar DOM/texto da página."
                                .to_string(),
                        ));
                    }
                }
                DevAction::RunTerminal(cmd) => {
                    if !cmd.trim().is_empty() && !self.dev.terminal_busy {
                        self.dev.terminal_busy = true;
                        if !self.dev.fullscreen {
                            self.dev.active_subtab = DevSubTab::Terminal;
                        } else if self.dev.right_drawer != RightToolDrawer::Review {
                            self.dev.right_rail_visible = true;
                            self.dev.right_drawer = RightToolDrawer::Terminal;
                        }
                        spawn_terminal_command(
                            self.dev.workspace_dir.clone(),
                            cmd,
                            self.proxy.clone(),
                        );
                    }
                }
                DevAction::ClearTerminal => {
                    self.dev.terminal_log.clear();
                }
                DevAction::ClearConsole => {
                    self.dev.console_log.clear();
                }
                DevAction::ApplyAgentFile { path, content } => {
                    match write_workspace_file(&self.dev.workspace_dir, &path, &content) {
                        Ok(saved) => {
                            self.dev.open_file_path = Some(saved.clone());
                            self.dev.editor_buffer = content;
                            self.dev.editor_dirty = false;
                            self.dev.editor_status = format!("Aplicado pelo agente: {saved}");
                            self.dev.files = scan_workspace_files(&self.dev.workspace_dir);
                            self.dev.messages.push(ChatMessage::system(format!(
                                "Arquivo salvo no workspace: {saved}"
                            )));
                        }
                        Err(err) => {
                            self.dev.messages.push(ChatMessage::system(err));
                        }
                    }
                }
                DevAction::OpenUrl(url) => {
                    if self.dev.fullscreen {
                        self.dev.fullscreen = false;
                        self.sync_dev_webview_visibility();
                    }
                    if let Some(tabs) = &mut self.tabs {
                        tabs.navigate_active(&window, &url);
                    }
                    self.sync_address_and_title(true);
                    self.persist_session();
                }
                DevAction::DiagnoseWithAgent(prompt) => {
                    self.dev.active_subtab = DevSubTab::Agent;
                    self.dispatch_agent_prompt(prompt);
                }
            }
        }
        window.request_redraw();
    }

    fn map_winit_shortcut(&self, key: &Key) -> Option<BrowserShortcut> {
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();

        match key {
            Key::Named(NamedKey::Escape) if !self.omnibox_has_focus => Some(BrowserShortcut::Stop),
            Key::Named(NamedKey::F5) => Some(BrowserShortcut::Reload),
            Key::Named(NamedKey::F11) => Some(BrowserShortcut::ToggleWindowFullscreen),
            Key::Named(NamedKey::F12) => Some(BrowserShortcut::ToggleDevTools),
            Key::Named(NamedKey::ArrowLeft) if alt && !ctrl => Some(BrowserShortcut::Back),
            Key::Named(NamedKey::ArrowRight) if alt && !ctrl => Some(BrowserShortcut::Forward),
            Key::Named(NamedKey::Tab) if ctrl && shift => Some(BrowserShortcut::PrevTab),
            Key::Named(NamedKey::Tab) if ctrl && !shift => Some(BrowserShortcut::NextTab),
            Key::Character(c) if ctrl && !alt => match (shift, c.to_ascii_lowercase().as_str()) {
                (false, "t") => Some(BrowserShortcut::NewTab),
                (true, "n") => Some(BrowserShortcut::NewPrivateTab),
                (true, "t") => Some(BrowserShortcut::ReopenClosedTab),
                (true, "p") => Some(BrowserShortcut::TogglePinTab),
                (false, "b") => Some(BrowserShortcut::ToggleSidebar),
                (false, "d") => Some(BrowserShortcut::ToggleBookmark),
                (true, "d") => Some(BrowserShortcut::ToggleDevWorkspace),
                (false, "w") => Some(BrowserShortcut::CloseTab),
                (false, "l") => Some(BrowserShortcut::FocusAddressBar),
                (false, "f") => Some(BrowserShortcut::FindInPage),
                (false, "+" | "=") => Some(BrowserShortcut::ZoomIn),
                (false, "-") => Some(BrowserShortcut::ZoomOut),
                (false, "0") => Some(BrowserShortcut::ZoomReset),
                (false, "r") => Some(BrowserShortcut::Reload),
                (true, "s") => Some(BrowserShortcut::ToggleShield),
                (false, d) if d.len() == 1 => {
                    let b = d.as_bytes()[0];
                    if (b'1'..=b'9').contains(&b) {
                        Some(BrowserShortcut::SelectTab((b - b'1') as usize))
                    } else {
                        None
                    }
                }
                _ => None,
            },
            _ => None,
        }
    }
}

impl ApplicationHandler<BrowserEvent> for FerrumApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let mut attrs = Window::default_attributes()
            .with_title("Nova Aba — Ferrum")
            .with_inner_size(LogicalSize::new(1220.0, 760.0))
            .with_min_inner_size(LogicalSize::new(680.0, 480.0))
            .with_visible(false);
        if let Some(icon) = build_craftlab_window_icon() {
            attrs = attrs.with_window_icon(Some(icon));
        }

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Falha ao criar janela principal do Ferrum"),
        );

        apply_windows_chrome(&window, self.theme_mode);

        let bounds = ContentBounds::from_insets(
            window.inner_size(),
            window.scale_factor(),
            theme::SIDEBAR_WIDTH_EXPANDED,
            self.last_right_width,
            0.0,
            0.0,
        );

        let renderer = SoftRenderer::new(Arc::clone(&window), self.theme_mode);
        let mut tabs = TabManager::new(bounds, self.proxy.clone());

        if let Some(store) = &self.storage {
            if let Ok(Some(eng)) = store.get_setting("search_engine")
                && eng == "ddg"
            {
                tabs.set_search_engine(SearchEngine::DuckDuckGo);
            }
            if let Ok(Some(mins_s)) = store.get_setting("auto_suspend_mins")
                && let Ok(mins) = mins_s.parse::<u64>()
            {
                tabs.set_auto_suspend_mins(mins);
            }
            if let Ok(Some(v)) = store.get_setting("shield_enabled") {
                tabs.shield().set_enabled(v != "0");
            }
            for feature in [
                ShieldFeature::BlockAds,
                ShieldFeature::BlockTrackers,
                ShieldFeature::CosmeticFilter,
                ShieldFeature::BlockCookieBanners,
                ShieldFeature::StripTrackingParams,
                ShieldFeature::StrictPrivacy,
            ] {
                if let Ok(Some(v)) = store.get_setting(feature.setting_key()) {
                    tabs.shield().set_feature(feature, v != "0");
                }
            }
            tabs.shield().load_allowlist(self.allowlist_cache.clone());
            tabs.shield()
                .load_custom_rules(self.custom_rules_cache.clone());
        }

        let initial_urls = std::mem::take(&mut self.startup_urls);
        if !initial_urls.is_empty() {
            let engine = tabs.search_engine();
            for (idx, raw) in initial_urls.into_iter().enumerate() {
                if idx == 0 {
                    tabs.navigate_active(&window, &raw);
                } else if let OmniboxTarget::Url(url) = resolve_input(&raw, engine) {
                    tabs.open_url_tab(&window, url, true);
                }
            }
        } else if self.restore_session
            && let Some(store) = &self.storage
        {
            let saved = store.load_session();
            if !saved.is_empty() {
                tabs.restore_session(&saved, &window);
            }
        }

        self.window = Some(Arc::clone(&window));
        self.renderer = Some(renderer);
        self.tabs = Some(tabs);
        if self.dev.is_fullscreen_visible() {
            self.sync_dev_webview_visibility();
        }
        self.sync_address_and_title(true);

        window.set_visible(true);
        window.request_redraw();
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: BrowserEvent) {
        match event {
            BrowserEvent::NewWindowRequested { url, background } => {
                if let (Some(window), Some(tabs)) = (self.window.clone(), self.tabs.as_mut()) {
                    tabs.open_url_tab(&window, url, background);
                    self.sync_address_and_title(!background);
                    self.persist_session();
                }
            }
            BrowserEvent::Accelerator(shortcut) => {
                self.execute_shortcut(shortcut);
                return;
            }
            BrowserEvent::DownloadStarted {
                id,
                file_name,
                path,
                total_bytes,
            } => {
                self.downloads.push(DownloadItem {
                    id,
                    file_name,
                    path,
                    received_bytes: 0,
                    total_bytes,
                    status: DownloadStatus::InProgress,
                });
            }
            BrowserEvent::DownloadProgress {
                id,
                received_bytes,
                total_bytes,
            } => {
                if let Some(dl) = self.downloads.iter_mut().find(|d| d.id == id) {
                    dl.received_bytes = received_bytes;
                    if total_bytes > 0 {
                        dl.total_bytes = total_bytes;
                    }
                }
            }
            BrowserEvent::DownloadStateChanged { id, status } => {
                if let Some(dl) = self.downloads.iter_mut().find(|d| d.id == id) {
                    dl.status = status;
                }
            }
            BrowserEvent::AgentReply { request_id, result } => {
                if self.dev.pending_request_id == Some(request_id) {
                    self.dev.agent_busy = false;
                    self.dev.pending_request_id = None;
                    match result {
                        Ok(payload) => {
                            if let Some(agy_id) = payload.agy_conversation_id {
                                self.dev.active_agy_conversation_id = Some(agy_id.clone());
                                if let (Some(store), Some(cid)) =
                                    (&self.storage, self.dev.active_conversation_id)
                                {
                                    store.update_dev_conversation(cid, None, Some(&agy_id));
                                }
                            }
                            if let (Some(store), Some(cid)) =
                                (&self.storage, self.dev.active_conversation_id)
                            {
                                store.append_dev_message(
                                    cid,
                                    "assistant",
                                    &payload.text,
                                    &payload.meta,
                                );
                                self.dev.conversations = store.list_dev_conversations(30);
                            }
                            self.dev
                                .messages
                                .push(ChatMessage::assistant(payload.text, payload.meta));
                        }
                        Err(err) => self.dev.messages.push(ChatMessage::system(err)),
                    }
                }
            }
            BrowserEvent::TerminalFinished {
                command,
                output,
                exit_code,
            } => {
                self.dev.terminal_busy = false;
                self.dev.terminal_log.push(TerminalEntry {
                    command,
                    output,
                    exit_code,
                });
                if self.dev.terminal_log.len() > 25 {
                    self.dev.terminal_log.remove(0);
                }
            }
            BrowserEvent::WebConsoleMessage {
                tab_id,
                level,
                text,
            } => {
                if self.tabs.as_ref().is_some_and(|t| t.active_tab_id() == tab_id) {
                    self.dev.console_log.push(ConsoleEntry { level, text });
                    if self.dev.console_log.len() > 60 {
                        self.dev.console_log.remove(0);
                    }
                }
            }
            BrowserEvent::WebPageSnapshot { tab_id, summary } => {
                if self.tabs.as_ref().is_some_and(|t| t.active_tab_id() == tab_id) {
                    self.dev.page_snapshot = summary;
                    self.dev.messages.push(ChatMessage::system(
                        "Contexto da página web capturado e anexado ao Agente.".to_string(),
                    ));
                }
            }
            other => {
                let url_changed = self
                    .tabs
                    .as_mut()
                    .is_some_and(|tabs| tabs.handle_browser_event(&other));

                if let (Some(store), Some(tabs)) = (&self.storage, &self.tabs) {
                    match &other {
                        BrowserEvent::NavigationCompleted {
                            tab_id,
                            success: true,
                        } => {
                            if let Some(meta) =
                                tabs.tabs_snapshot().into_iter().find(|t| t.id == *tab_id)
                                && !meta.is_private
                            {
                                store.record_visit(&meta.url, &meta.title);
                                self.history_count_cache = store.history_count();
                            }
                        }
                        BrowserEvent::TitleChanged { tab_id, title } => {
                            if let Some(meta) =
                                tabs.tabs_snapshot().into_iter().find(|t| t.id == *tab_id)
                                && !meta.is_private
                            {
                                store.update_history_title(&meta.url, title);
                            }
                        }
                        _ => {}
                    }
                }

                self.sync_address_and_title(url_changed);
                if url_changed {
                    self.persist_session();
                }
            }
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.clone() else {
            return;
        };

        match &event {
            WindowEvent::CloseRequested => {
                self.persist_session();
                event_loop.exit();
                return;
            }
            WindowEvent::ModifiersChanged(new_mods) => {
                self.modifiers = new_mods.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_x = position.x;
                self.cursor_y = position.y;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let scale = window.scale_factor();
                let left_px = self.last_left_width as f64 * scale;
                let right_px = self.last_right_width as f64 * scale;
                let top_px = self.last_top_height as f64 * scale;
                let bot_px = self.last_bottom_height as f64 * scale;
                let win_w = window.inner_size().width as f64;
                let win_h = window.inner_size().height as f64;
                if self.cursor_x <= left_px
                    || (right_px > 0.0 && self.cursor_x >= win_w - right_px)
                    || self.cursor_y <= top_px
                    || (bot_px > 0.0 && self.cursor_y >= win_h - bot_px)
                    || self.dev.is_fullscreen_visible()
                {
                    focus_parent_window(&window);
                }
            }
            WindowEvent::KeyboardInput { event: key_ev, .. }
                if key_ev.state == ElementState::Pressed && !key_ev.repeat =>
            {
                if let Some(shortcut) = self.map_winit_shortcut(&key_ev.logical_key) {
                    self.execute_shortcut(shortcut);
                    return;
                }
            }
            WindowEvent::Resized(new_size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(*new_size);
                }
                if let Some(tabs) = &mut self.tabs {
                    let bounds = ContentBounds::from_insets(
                        *new_size,
                        window.scale_factor(),
                        self.last_left_width,
                        self.last_right_width,
                        self.last_top_height,
                        self.last_bottom_height,
                    );
                    tabs.update_bounds(bounds);
                }
                window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(tabs) = &mut self.tabs {
                    let bounds = ContentBounds::from_insets(
                        window.inner_size(),
                        window.scale_factor(),
                        self.last_left_width,
                        self.last_right_width,
                        self.last_top_height,
                        self.last_bottom_height,
                    );
                    tabs.update_bounds(bounds);
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                self.refresh_suggestions();

                let mut ui_actions = Vec::new();
                let mut dev_actions = Vec::new();
                let mut repaint_delay = Duration::MAX;
                let mut computed_left_w = if self.sidebar_collapsed {
                    theme::SIDEBAR_WIDTH_COLLAPSED
                } else {
                    theme::SIDEBAR_WIDTH_EXPANDED
                };
                let mut computed_right_w = if self.dev.is_right_dock_visible() {
                    DEV_DOCK_WIDTH
                } else {
                    0.0
                };
                let mut computed_top_h = 0.0f32;
                let mut computed_bottom_h = 0.0f32;

                let active_url = self
                    .tabs
                    .as_ref()
                    .and_then(|t| t.active_meta())
                    .map(|m| m.url.clone())
                    .unwrap_or_default();
                let is_bookmarked = self
                    .storage
                    .as_ref()
                    .is_some_and(|s| s.is_bookmarked(&active_url));

                if let (Some(renderer), Some(tabs)) = (&mut self.renderer, &self.tabs) {
                    let tabs_snapshot = tabs.tabs_snapshot();
                    let active_id = tabs.active_tab_id();
                    let active_kind = tabs.active_kind();
                    let is_native_page = tabs.active_is_native_page();
                    let search_engine = tabs.search_engine();
                    let auto_suspend_mins = tabs.auto_suspend_mins();
                    let shield_settings = tabs.shield().settings();
                    let shield_enabled = shield_settings.enabled;
                    let total_blocked = tabs.shield().total_blocked();
                    let shield_rules = tabs.shield().rule_count();
                    let site_allowlisted = extract_host_slice(&active_url)
                        .is_some_and(|h| tabs.shield().is_host_allowed(h));
                    let active_webviews = tabs.active_webviews_count();
                    let suspended_count = tabs.suspended_count();
                    let suspendable_count = tabs.suspendable_background_count();

                    let find_h = if self.find_bar.open { FIND_BAR_HEIGHT } else { 0.0 };
                    let dl_h = if self.downloads.is_empty() {
                        0.0
                    } else {
                        DOWNLOAD_BAR_HEIGHT
                    };
                    let bug_h = if self.bug_report_notice.is_some() {
                        BUG_BAR_HEIGHT
                    } else {
                        0.0
                    };
                    let bottom_expected_h = dl_h + bug_h;
                    let dev_fullscreen_active = self.dev.is_fullscreen_visible();
                    let visible_insets = if is_native_page || dev_fullscreen_active {
                        None
                    } else {
                        let scale = window.scale_factor();
                        Some(VisibleInsets {
                            left: (computed_left_w as f64 * scale).ceil() as usize,
                            right: (computed_right_w as f64 * scale).ceil() as usize,
                            top: (find_h as f64 * scale).ceil() as usize,
                            bottom: (bottom_expected_h as f64 * scale).ceil() as usize,
                        })
                    };

                    let palette = theme::Palette::for_mode(self.theme_mode);
                    let settings_data = SettingsViewData {
                        theme_mode: self.theme_mode,
                        palette,
                        search_engine,
                        backdrop: self.backdrop,
                        restore_session: self.restore_session,
                        auto_suspend_mins,
                        shield: shield_settings,
                        total_blocked,
                        shield_rules_count: shield_rules,
                        allowlist: &self.allowlist_cache,
                        custom_rules: &self.custom_rules_cache,
                        history_count: self.history_count_cache,
                        total_tabs: tabs_snapshot.len(),
                        active_webviews,
                        suspended_tabs: suspended_count,
                    };

                    let sidebar_collapsed = self.sidebar_collapsed;
                    let theme_mode = self.theme_mode;
                    let backdrop = self.backdrop;
                    let dev = &mut self.dev;
                    let address_draft = &mut self.address_draft;
                    let new_tab_draft = &mut self.new_tab_search_draft;
                    let custom_rule_draft = &mut self.custom_rule_draft;
                    let omnibox_has_focus = &mut self.omnibox_has_focus;
                    let request_focus_omnibox = &mut self.request_focus_omnibox;
                    let suggestions = &self.suggestions;
                    let selected_suggestion = &mut self.selected_suggestion;
                    let find_bar = &mut self.find_bar;
                    let downloads = &self.downloads;
                    let bug_report_notice = self.bug_report_notice.as_ref();
                    let pending_clip = self.pending_clipboard_text.take();
                    let console_error_count = dev.console_log.len();
                    let speed_dial = &self.speed_dial;
                    let bookmarks = &self.bookmarks;
                    let add_draft = &mut self.add_shortcut_draft;

                    repaint_delay = renderer.render(&window, visible_insets, |ui| {
                        if let Some(clip) = pending_clip.as_deref() {
                            ui.ctx().copy_text(clip.to_string());
                        }
                        if dev.is_fullscreen_visible() {
                            render_agentic_studio(ui, dev, backdrop, &palette, &mut dev_actions);
                        } else {
                            let mut chrome_state = ChromeState {
                                tabs: &tabs_snapshot,
                                active_tab_id: active_id,
                                sidebar_collapsed,
                                theme_mode,
                                dev_mode_enabled: dev.enabled,
                                dev_panel_open: dev.panel_open,
                                address_draft,
                                omnibox_has_focus,
                                request_focus_omnibox,
                                is_bookmarked,
                                site_allowlisted,
                                suggestions,
                                selected_suggestion,
                                shield_enabled,
                                total_blocked,
                                suspendable_count,
                                console_error_count,
                            };
                            // Panel::left + Panel::right first -> Top/Bottom/CentralPanel fill strictly the center viewport!
                            computed_left_w =
                                render_left_sidebar(ui, &mut chrome_state, &mut ui_actions);
                            computed_right_w =
                                render_dev_right_dock(ui, dev, &palette, &mut dev_actions);
                            computed_top_h =
                                render_find_bar(ui, find_bar, &palette, &mut ui_actions);
                            computed_bottom_h =
                                render_download_bar(ui, downloads, &palette, &mut ui_actions)
                                    + render_bug_report_bar(
                                        ui,
                                        bug_report_notice,
                                        &palette,
                                        &mut ui_actions,
                                    );

                            match active_kind {
                                TabKind::NativeNewTab => {
                                    let new_tab_view = NewTabView {
                                        speed_dial,
                                        bookmarks,
                                        search_engine,
                                        backdrop,
                                        palette: &palette,
                                    };
                                    render_new_tab_page(
                                        ui,
                                        new_tab_draft,
                                        add_draft,
                                        &new_tab_view,
                                        &mut ui_actions,
                                    );
                                }
                                TabKind::NativeSettings => {
                                    let mut dev_draft = DevSettingsDraft {
                                        enabled: dev.enabled,
                                        fullscreen: dev.fullscreen,
                                        agy_detected: dev.agy_detected,
                                        ai_config: &mut dev.ai_config,
                                        workspace_dir: &mut dev.workspace_dir,
                                    };
                                    render_settings_page(
                                        ui,
                                        custom_rule_draft,
                                        &mut dev_draft,
                                        &settings_data,
                                        &mut ui_actions,
                                    );
                                }
                                TabKind::Web | TabKind::LazyWeb => {}
                            }
                        }
                    });
                }

                self.sync_content_bounds(
                    computed_left_w,
                    computed_right_w,
                    computed_top_h,
                    computed_bottom_h,
                );

                self.next_repaint_at = if repaint_delay == Duration::ZERO {
                    window.request_redraw();
                    None
                } else if repaint_delay < Duration::from_secs(60) {
                    Some(Instant::now() + repaint_delay)
                } else {
                    None
                };

                self.handle_ui_actions(ui_actions);
                self.handle_dev_actions(dev_actions);
                return;
            }
            _ => {}
        }

        if let Some(renderer) = &mut self.renderer {
            let _ = renderer.handle_window_event(&window, &event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.last_periodic_tick.elapsed() >= PERIODIC_TICK_INTERVAL {
            self.last_periodic_tick = Instant::now();
            if let Some(tabs) = &mut self.tabs {
                tabs.suspend_idle_tabs();
                if tabs.active_kind() == TabKind::NativeNewTab
                    && let Some(window) = &self.window
                {
                    window.request_redraw();
                }
            }
        }

        if let Some(deadline) = self.next_repaint_at {
            if Instant::now() >= deadline {
                self.next_repaint_at = None;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                return;
            }
        }

        let next_tick = self.last_periodic_tick + PERIODIC_TICK_INTERVAL;
        event_loop.set_control_flow(ControlFlow::WaitUntil(next_tick));
    }
}

struct BugReportInput<'a> {
    timestamp_unix: u64,
    active_title: &'a str,
    active_url: &'a str,
    active_kind: &'a str,
    is_private: bool,
    is_loading: bool,
    zoom_factor: f64,
    total_tabs: usize,
    suspendable_tabs: usize,
    shield_enabled: bool,
    site_allowlisted: bool,
    total_blocked: u64,
    shield_features: Vec<(&'static str, bool)>,
    theme_mode: &'a str,
    dev_mode_enabled: bool,
    console_log: &'a [ConsoleEntry],
    page_snapshot: &'a str,
}

fn format_bug_report(input: &BugReportInput<'_>) -> String {
    let mut out = String::with_capacity(2048);
    out.push_str("# Ferrum Browser — Bug Report\n\n");
    out.push_str("## Ambiente\n");
    out.push_str(&format!("- **Versão:** v{}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!(
        "- **Sistema:** {} ({})\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push_str(&format!("- **Timestamp (Unix):** {}\n", input.timestamp_unix));
    out.push_str(&format!("- **Tema:** {}\n", input.theme_mode));
    out.push_str(&format!(
        "- **Kit Dev Mode:** {}\n\n",
        if input.dev_mode_enabled { "ativo" } else { "inativo" }
    ));

    out.push_str("## Aba Ativa\n");
    out.push_str(&format!("- **Título:** {}\n", input.active_title));
    out.push_str(&format!("- **URL:** {}\n", input.active_url));
    out.push_str(&format!("- **Tipo:** {}\n", input.active_kind));
    out.push_str(&format!(
        "- **Modo Privado:** {}\n",
        if input.is_private { "sim" } else { "não" }
    ));
    out.push_str(&format!(
        "- **Carregando:** {}\n",
        if input.is_loading { "sim" } else { "não" }
    ));
    out.push_str(&format!("- **Zoom:** {:.0}%\n", input.zoom_factor * 100.0));
    out.push_str(&format!(
        "- **Abas abertas:** {} (hibernáveis: {})\n\n",
        input.total_tabs, input.suspendable_tabs
    ));

    out.push_str("## Turbo Shield Pro\n");
    out.push_str(&format!(
        "- **Status:** {}\n",
        if input.shield_enabled { "ativo" } else { "desativado" }
    ));
    out.push_str(&format!(
        "- **Site na allowlist:** {}\n",
        if input.site_allowlisted { "sim" } else { "não" }
    ));
    out.push_str(&format!("- **Total bloqueado:** {}\n", input.total_blocked));
    for (name, on) in &input.shield_features {
        out.push_str(&format!(
            "- **{}:** {}\n",
            name,
            if *on { "on" } else { "off" }
        ));
    }
    out.push('\n');

    out.push_str(&format!(
        "## Console Web JS ({} registro(s))\n",
        input.console_log.len()
    ));
    if input.console_log.is_empty() {
        out.push_str("_Nenhum erro ou aviso capturado na aba atual._\n\n");
    } else {
        out.push_str("```text\n");
        let start = input.console_log.len().saturating_sub(30);
        for entry in &input.console_log[start..] {
            out.push_str(&format!("[{}] {}\n", entry.level, entry.text));
        }
        out.push_str("```\n\n");
    }

    if !input.page_snapshot.trim().is_empty() {
        out.push_str("## Último Snapshot DOM\n```text\n");
        let snippet: String = input.page_snapshot.chars().take(1500).collect();
        out.push_str(&snippet);
        if !snippet.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("```\n\n");
    }

    out.push_str("## Descrição do Bug\n");
    out.push_str("- **O que aconteceu:** \n");
    out.push_str("- **Comportamento esperado:** \n");
    out.push_str("- **Passos para reproduzir:** \n");
    out
}

impl FerrumApp {
    fn capture_bug_report(&mut self) {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let (
            active_title,
            active_url,
            active_kind,
            is_private,
            is_loading,
            zoom_factor,
            total_tabs,
            suspendable_tabs,
            shield_enabled,
            site_allowlisted,
            total_blocked,
            shield_features,
        ) = if let Some(tabs) = &self.tabs {
            let active = tabs.active_meta();
            let title = active
                .map(|t| t.title.clone())
                .unwrap_or_else(|| "Sem aba ativa".to_string());
            let url = active
                .map(|t| t.url.clone())
                .unwrap_or_default();
            let kind = active
                .map(|t| format!("{:?}", t.kind))
                .unwrap_or_else(|| "Unknown".to_string());
            let priv_mode = active.is_some_and(|t| t.is_private);
            let loading = active.is_some_and(|t| t.is_loading);
            let zoom = active.map(|t| t.zoom_factor).unwrap_or(1.0);
            let shield = tabs.shield();
            let allowlisted = extract_host_slice(&url)
                .map(|h| shield.is_host_allowed(h))
                .unwrap_or(false);
            let features = vec![
                ("BlockAds", shield.is_feature_enabled(ShieldFeature::BlockAds)),
                (
                    "BlockTrackers",
                    shield.is_feature_enabled(ShieldFeature::BlockTrackers),
                ),
                (
                    "CosmeticFilter",
                    shield.is_feature_enabled(ShieldFeature::CosmeticFilter),
                ),
                (
                    "BlockCookieBanners",
                    shield.is_feature_enabled(ShieldFeature::BlockCookieBanners),
                ),
                (
                    "StripTrackingParams",
                    shield.is_feature_enabled(ShieldFeature::StripTrackingParams),
                ),
                (
                    "StrictPrivacy",
                    shield.is_feature_enabled(ShieldFeature::StrictPrivacy),
                ),
            ];
            (
                title,
                url,
                kind,
                priv_mode,
                loading,
                zoom,
                tabs.tabs_snapshot().len(),
                tabs.suspendable_background_count(),
                shield.is_enabled(),
                allowlisted,
                shield.total_blocked(),
                features,
            )
        } else {
            (
                "Sem aba ativa".to_string(),
                String::new(),
                "None".to_string(),
                false,
                false,
                1.0,
                0,
                0,
                false,
                false,
                0,
                Vec::new(),
            )
        };

        let theme_label = format!("{:?}", self.theme_mode);
        let report_md = format_bug_report(&BugReportInput {
            timestamp_unix: ts,
            active_title: &active_title,
            active_url: &active_url,
            active_kind: &active_kind,
            is_private,
            is_loading,
            zoom_factor,
            total_tabs,
            suspendable_tabs,
            shield_enabled,
            site_allowlisted,
            total_blocked,
            shield_features,
            theme_mode: &theme_label,
            dev_mode_enabled: self.dev.enabled,
            console_log: &self.dev.console_log,
            page_snapshot: &self.dev.page_snapshot,
        });

        let file_name = format!("ferrum-bug-{ts}.md");
        let base_dir = dirs::download_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(std::env::temp_dir)
            .join("ferrum-bug-reports");

        let (saved_ok, saved_path) = match std::fs::create_dir_all(&base_dir) {
            Ok(()) => {
                let full_path = base_dir.join(&file_name);
                match std::fs::write(&full_path, &report_md) {
                    Ok(()) => (true, full_path.to_string_lossy().into_owned()),
                    Err(_) => (false, String::new()),
                }
            }
            Err(_) => (false, String::new()),
        };

        self.pending_clipboard_text = Some(report_md);
        self.bug_report_notice = Some(BugReportNotice {
            file_name,
            path: saved_path,
            error_count: self.dev.console_log.len(),
            saved_ok,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{BugReportInput, format_bug_report};
    use crate::ui::dev_workspace::ConsoleEntry;

    #[test]
    fn formats_structured_bug_report_with_console_and_shield_state() {
        let logs = vec![ConsoleEntry {
            level: "ERROR".to_string(),
            text: "TypeError: cannot read property 'x'".to_string(),
        }];
        let md = format_bug_report(&BugReportInput {
            timestamp_unix: 1_700_000_000,
            active_title: "Login",
            active_url: "https://accounts.google.com/signin",
            active_kind: "Web",
            is_private: false,
            is_loading: false,
            zoom_factor: 1.0,
            total_tabs: 3,
            suspendable_tabs: 1,
            shield_enabled: true,
            site_allowlisted: false,
            total_blocked: 42,
            shield_features: vec![("StrictPrivacy", true), ("BlockAds", true)],
            theme_mode: "Dark",
            dev_mode_enabled: false,
            console_log: &logs,
            page_snapshot: "URL: https://accounts.google.com/signin",
        });

        assert!(md.contains("# Ferrum Browser — Bug Report"));
        assert!(md.contains("https://accounts.google.com/signin"));
        assert!(md.contains("[ERROR] TypeError: cannot read property 'x'"));
        assert!(md.contains("**StrictPrivacy:** on"));
        assert!(md.contains("## Último Snapshot DOM"));
    }
}

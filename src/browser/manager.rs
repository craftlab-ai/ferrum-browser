use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::browser::omnibox::{
    NEW_TAB_URL, OmniboxTarget, SETTINGS_URL, SearchEngine, display_host, resolve_input,
};
use crate::browser::shield::TurboShield;
use crate::browser::tab::{TabKind, TabMetadata};
use crate::browser::webview_win::{
    ContentBounds, SharedWebContext, WebTabConfig, WebTabHandle, clamp_zoom,
};
use crate::events::{BrowserEvent, TabId};
use crate::storage::db::SavedSessionTab;

const DEFAULT_AUTO_SUSPEND_MINS: u64 = 5;
const MAX_CLOSED_TABS: usize = 20;

#[derive(Debug, Clone)]
pub struct ClosedTab {
    pub url: String,
    pub pinned: bool,
}

struct TabEntry {
    meta: TabMetadata,
    handle: Option<WebTabHandle>,
}

pub struct TabManager {
    tabs: Vec<TabEntry>,
    closed_tabs: VecDeque<ClosedTab>,
    active_tab_id: TabId,
    next_id: u64,
    web_context: SharedWebContext,
    shield: Arc<TurboShield>,
    search_engine: SearchEngine,
    auto_suspend_mins: u64,
    proxy: EventLoopProxy<BrowserEvent>,
    current_bounds: ContentBounds,
}

impl TabManager {
    pub fn new(
        initial_bounds: ContentBounds,
        proxy: EventLoopProxy<BrowserEvent>,
    ) -> Self {
        let first_id = TabId(1);
        let first_tab = TabEntry {
            meta: TabMetadata::new_native(first_id),
            handle: None,
        };

        Self {
            tabs: vec![first_tab],
            closed_tabs: VecDeque::new(),
            active_tab_id: first_id,
            next_id: 2,
            web_context: SharedWebContext::new(),
            shield: Arc::new(TurboShield::new(true)),
            search_engine: SearchEngine::Google,
            auto_suspend_mins: DEFAULT_AUTO_SUSPEND_MINS,
            proxy,
            current_bounds: initial_bounds,
        }
    }

    pub fn active_tab_id(&self) -> TabId {
        self.active_tab_id
    }

    pub fn search_engine(&self) -> SearchEngine {
        self.search_engine
    }

    pub fn set_search_engine(&mut self, engine: SearchEngine) {
        self.search_engine = engine;
    }

    pub fn toggle_search_engine(&mut self) -> SearchEngine {
        self.search_engine = self.search_engine.toggle();
        self.search_engine
    }

    pub fn auto_suspend_mins(&self) -> u64 {
        self.auto_suspend_mins
    }

    pub fn set_auto_suspend_mins(&mut self, mins: u64) {
        self.auto_suspend_mins = mins;
    }

    pub fn shield(&self) -> &Arc<TurboShield> {
        &self.shield
    }

    pub fn sync_shield_policies(&self) {
        for tab in &self.tabs {
            if let Some(handle) = &tab.handle {
                handle.sync_shield_policies(&self.shield);
            }
        }
    }

    /// Shows or hides the active WebView2 (used when expanding Kit Dev into fullscreen IDE mode).
    pub fn set_active_webview_visible(&self, visible: bool) {
        if let Some(handle) = self.active_handle() {
            handle.set_visible(visible);
        }
    }

    pub fn request_active_page_snapshot(&self) -> bool {
        if let Some(handle) = self.active_handle() {
            handle.request_page_snapshot();
            true
        } else {
            false
        }
    }

    pub fn tabs_snapshot(&self) -> Vec<TabMetadata> {
        self.tabs.iter().map(|t| t.meta.clone()).collect()
    }

    pub fn active_meta(&self) -> Option<&TabMetadata> {
        self.tabs
            .iter()
            .find(|t| t.meta.id == self.active_tab_id)
            .map(|t| &t.meta)
    }

    pub fn active_kind(&self) -> TabKind {
        self.active_meta()
            .map(|m| m.kind)
            .unwrap_or(TabKind::NativeNewTab)
    }

    pub fn active_is_native_page(&self) -> bool {
        matches!(
            self.active_kind(),
            TabKind::NativeNewTab | TabKind::NativeSettings
        )
    }

    pub fn active_webviews_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.handle.is_some()).count()
    }

    pub fn suspended_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.meta.is_suspended).count()
    }

    pub fn suspendable_background_count(&self) -> usize {
        self.tabs
            .iter()
            .filter(|t| {
                t.meta.id != self.active_tab_id
                    && !t.meta.pinned
                    && !t.meta.is_suspended
                    && t.handle.is_some()
            })
            .count()
    }

    fn alloc_tab_id(&mut self) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        id
    }

    fn hide_active_webview(&mut self) {
        if let Some(current) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id) {
            current.meta.last_active = Instant::now();
            if let Some(handle) = &current.handle {
                handle.set_visible(false);
                handle.set_low_memory(true);
            }
        }
    }

    /// Opens a zero-cost Native Rust New Tab immediately (<1ms, 0 MB Chromium).
    pub fn open_native_tab(&mut self) -> TabId {
        self.hide_active_webview();
        let id = self.alloc_tab_id();
        self.tabs.push(TabEntry {
            meta: TabMetadata::new_native(id),
            handle: None,
        });
        self.active_tab_id = id;
        id
    }

    /// Opens an isolated InPrivate tab (never persists cookies, history, or session).
    pub fn open_private_tab(&mut self) -> TabId {
        self.hide_active_webview();
        let id = self.alloc_tab_id();
        self.tabs.push(TabEntry {
            meta: TabMetadata::new_native_with_privacy(id, true),
            handle: None,
        });
        self.active_tab_id = id;
        id
    }

    /// Focuses an existing `ferrum://settings` tab or creates one (0 MB Chromium).
    pub fn open_settings_tab(&mut self) -> TabId {
        if let Some(existing) = self.tabs.iter().find(|t| t.meta.kind == TabKind::NativeSettings) {
            let id = existing.meta.id;
            self.hide_active_webview();
            self.active_tab_id = id;
            return id;
        }
        self.hide_active_webview();
        let id = self.alloc_tab_id();
        self.tabs.push(TabEntry {
            meta: TabMetadata::new_settings(id),
            handle: None,
        });
        self.active_tab_id = id;
        id
    }

    /// Opens a URL in a new tab (used for target="_blank" and links).
    pub fn open_url_tab(&mut self, window: &Window, raw_url: String, background: bool) -> TabId {
        let url = match self.shield.clean_tracking_url(&raw_url) {
            Some(clean) => {
                self.shield.record_block();
                clean
            }
            None => raw_url,
        };
        let inherit_private = self.active_meta().is_some_and(|m| m.is_private);
        if !background {
            self.hide_active_webview();
        }
        let id = self.alloc_tab_id();
        let mut meta = TabMetadata::new_web(id, url.clone());
        meta.is_private = inherit_private;
        let visible = !background;
        let handle = WebTabHandle::create(
            window,
            &mut self.web_context,
            WebTabConfig {
                tab_id: id,
                url: &url,
                bounds: self.current_bounds,
                visible,
                incognito: inherit_private,
                shield: Arc::clone(&self.shield),
                proxy: self.proxy.clone(),
            },
        )
        .ok();

        if let Some(h) = &handle {
            if visible {
                h.focus();
            } else {
                h.set_low_memory(true);
            }
        }

        self.tabs.push(TabEntry { meta, handle });
        if !background {
            self.active_tab_id = id;
        }
        id
    }

    /// Navigates the active tab using smart Omnibox input resolution.
    pub fn navigate_active(&mut self, window: &Window, raw_input: &str) {
        match resolve_input(raw_input, self.search_engine) {
            OmniboxTarget::NativeNewTab => {
                self.go_home_active();
            }
            OmniboxTarget::NativeSettings => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id) {
                    tab.handle = None;
                    tab.meta = TabMetadata::new_settings(tab.meta.id);
                }
            }
            OmniboxTarget::Url(raw_url) => {
                let url = match self.shield.clean_tracking_url(&raw_url) {
                    Some(clean) => {
                        self.shield.record_block();
                        clean
                    }
                    None => raw_url,
                };
                let active_id = self.active_tab_id;
                let bounds = self.current_bounds;
                let shield = Arc::clone(&self.shield);
                let proxy = self.proxy.clone();

                let Some(idx) = self.tabs.iter().position(|t| t.meta.id == active_id) else {
                    return;
                };

                let tab = &mut self.tabs[idx];
                let is_private = tab.meta.is_private;
                tab.meta.mark_navigation_started(url.clone());

                if let Some(handle) = &tab.handle {
                    if tab.meta.is_suspended {
                        handle.resume();
                        tab.meta.is_suspended = false;
                    }
                    handle.set_bounds(bounds);
                    handle.set_visible(true);
                    handle.navigate(&url);
                    handle.focus();
                } else {
                    match WebTabHandle::create(
                        window,
                        &mut self.web_context,
                        WebTabConfig {
                            tab_id: active_id,
                            url: &url,
                            bounds,
                            visible: true,
                            incognito: is_private,
                            shield,
                            proxy,
                        },
                    ) {
                        Ok(handle) => {
                            handle.focus();
                            self.tabs[idx].handle = Some(handle);
                        }
                        Err(err) => {
                            eprintln!("Falha ao criar WebView2 para {url}: {err}");
                            self.tabs[idx].meta.is_loading = false;
                        }
                    }
                }
            }
        }
    }

    /// Switches the active tab back to the instant Native New Tab and drops its WebView2 to reclaim RAM.
    pub fn go_home_active(&mut self) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id) {
            let is_private = tab.meta.is_private;
            tab.handle = None;
            tab.meta = TabMetadata::new_native_with_privacy(tab.meta.id, is_private);
        }
    }

    pub fn select_tab(&mut self, target_id: TabId, window: &Window) {
        if target_id == self.active_tab_id {
            return;
        }
        if !self.tabs.iter().any(|t| t.meta.id == target_id) {
            return;
        }

        self.hide_active_webview();
        self.active_tab_id = target_id;
        self.activate_current_tab(window);
    }

    fn activate_current_tab(&mut self, window: &Window) {
        let Some(pos) = self.tabs.iter().position(|t| t.meta.id == self.active_tab_id) else {
            return;
        };
        let bounds = self.current_bounds;
        let shield = Arc::clone(&self.shield);
        let proxy = self.proxy.clone();

        let tab = &mut self.tabs[pos];
        tab.meta.last_active = Instant::now();

        if tab.handle.is_none() && tab.meta.kind == TabKind::LazyWeb {
            let url = tab.meta.url.clone();
            let id = tab.meta.id;
            let incognito = tab.meta.is_private;
            tab.meta.mark_navigation_started(url.clone());
            if let Ok(handle) = WebTabHandle::create(
                window,
                &mut self.web_context,
                WebTabConfig {
                    tab_id: id,
                    url: &url,
                    bounds,
                    visible: true,
                    incognito,
                    shield,
                    proxy,
                },
            ) {
                handle.focus();
                tab.handle = Some(handle);
            } else {
                tab.meta.is_loading = false;
            }
            return;
        }

        if let Some(handle) = &tab.handle {
            if tab.meta.is_suspended {
                handle.resume();
                tab.meta.is_suspended = false;
            } else {
                handle.set_low_memory(false);
            }
            handle.set_bounds(bounds);
            handle.set_visible(true);
            handle.focus();
        }
    }

    pub fn select_tab_by_index(&mut self, index: usize, window: &Window) {
        if let Some(tab) = self.tabs.get(index) {
            let id = tab.meta.id;
            self.select_tab(id, window);
        }
    }

    pub fn cycle_tab(&mut self, delta: isize, window: &Window) {
        if self.tabs.len() <= 1 {
            return;
        }
        let current_idx = self
            .tabs
            .iter()
            .position(|t| t.meta.id == self.active_tab_id)
            .unwrap_or(0);
        let next_idx = next_cyclic_index(current_idx, self.tabs.len(), delta);
        let next_id = self.tabs[next_idx].meta.id;
        self.select_tab(next_id, window);
    }

    pub fn close_tab(&mut self, target_id: TabId, window: &Window) {
        let Some(pos) = self.tabs.iter().position(|t| t.meta.id == target_id) else {
            return;
        };

        // Pinned tabs are protected from accidental closing until unpinned.
        if self.tabs[pos].meta.pinned {
            return;
        }

        let was_active = target_id == self.active_tab_id;
        let removed = self.tabs.remove(pos);

        if !removed.meta.is_private
            && matches!(removed.meta.kind, TabKind::Web | TabKind::LazyWeb)
            && !removed.meta.url.is_empty()
        {
            if self.closed_tabs.len() >= MAX_CLOSED_TABS {
                self.closed_tabs.pop_front();
            }
            self.closed_tabs.push_back(ClosedTab {
                url: removed.meta.url,
                pinned: false,
            });
        }

        if self.tabs.is_empty() {
            let id = self.alloc_tab_id();
            self.tabs.push(TabEntry {
                meta: TabMetadata::new_native(id),
                handle: None,
            });
            self.active_tab_id = id;
            return;
        }

        if was_active {
            let next_pos = pos.min(self.tabs.len() - 1);
            self.active_tab_id = self.tabs[next_pos].meta.id;
            self.activate_current_tab(window);
        }
    }

    pub fn close_active_tab(&mut self, window: &Window) {
        self.close_tab(self.active_tab_id, window);
    }

    /// Restores saved session tabs lazily (0 MB Chromium for background tabs until clicked).
    pub fn restore_session(&mut self, saved: &[SavedSessionTab], window: &Window) {
        if saved.is_empty() {
            return;
        }
        self.tabs.clear();
        let mut active_id = None;
        for entry in saved {
            let id = self.alloc_tab_id();
            let meta = if entry.url.is_empty() || entry.url == NEW_TAB_URL {
                let mut m = TabMetadata::new_native(id);
                m.pinned = entry.pinned;
                m
            } else {
                TabMetadata::new_lazy(id, entry.url.clone(), entry.title.clone(), entry.pinned)
            };
            if entry.is_active {
                active_id = Some(id);
            }
            self.tabs.push(TabEntry { meta, handle: None });
        }
        self.active_tab_id = active_id.unwrap_or_else(|| self.tabs[0].meta.id);
        self.activate_current_tab(window);
    }

    pub fn export_session(&self) -> Vec<SavedSessionTab> {
        self.tabs
            .iter()
            .filter(|t| !t.meta.is_private && t.meta.kind != TabKind::NativeSettings)
            .map(|t| SavedSessionTab {
                url: t.meta.url.clone(),
                title: t.meta.title.clone(),
                pinned: t.meta.pinned,
                is_active: t.meta.id == self.active_tab_id,
            })
            .collect()
    }

    /// Reopens the most recently closed web tab (Ctrl+Shift+T).
    pub fn reopen_closed_tab(&mut self, window: &Window) {
        if let Some(closed) = self.closed_tabs.pop_back() {
            let id = self.open_url_tab(window, closed.url, false);
            if closed.pinned {
                self.toggle_pin_tab(id);
            }
        }
    }

    /// Toggles pinned state for a tab and keeps all pinned tabs grouped on the left.
    pub fn toggle_pin_tab(&mut self, target_id: TabId) {
        let Some(pos) = self.tabs.iter().position(|t| t.meta.id == target_id) else {
            return;
        };
        let mut entry = self.tabs.remove(pos);
        entry.meta.pinned = !entry.meta.pinned;
        let insert_idx = self.tabs.iter().take_while(|t| t.meta.pinned).count();
        self.tabs.insert(insert_idx, entry);
    }

    pub fn toggle_pin_active_tab(&mut self) {
        self.toggle_pin_tab(self.active_tab_id);
    }

    /// Immediately suspends all unpinned inactive background WebView2 tabs.
    pub fn suspend_all_inactive(&mut self) {
        let active_id = self.active_tab_id;
        let proxy = self.proxy.clone();
        for tab in &mut self.tabs {
            if tab.meta.id != active_id
                && !tab.meta.pinned
                && !tab.meta.is_suspended
                && let Some(handle) = &tab.handle
            {
                handle.try_suspend(tab.meta.id, proxy.clone());
            }
        }
    }

    pub fn update_bounds(&mut self, bounds: ContentBounds) {
        self.current_bounds = bounds;
        if let Some(active) = self.tabs.iter().find(|t| t.meta.id == self.active_tab_id)
            && let Some(handle) = &active.handle
        {
            handle.set_bounds(bounds);
        }
    }

    pub fn go_back(&self) {
        if let Some(handle) = self.active_handle() {
            handle.go_back();
        }
    }

    pub fn go_forward(&self) {
        if let Some(handle) = self.active_handle() {
            handle.go_forward();
        }
    }

    pub fn reload(&mut self) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id)
            && let Some(handle) = &tab.handle
        {
            tab.meta.is_loading = true;
            tab.meta.nav_started_at = Some(Instant::now());
            handle.reload();
        }
    }

    pub fn stop(&mut self) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id)
            && let Some(handle) = &tab.handle
        {
            handle.stop();
            tab.meta.is_loading = false;
        }
    }

    pub fn open_devtools(&self) {
        if let Some(handle) = self.active_handle() {
            handle.open_devtools();
        }
    }

    pub fn adjust_zoom(&mut self, delta: f64) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id)
            && let Some(handle) = &tab.handle
        {
            let next = clamp_zoom(tab.meta.zoom_factor + delta);
            tab.meta.zoom_factor = next;
            handle.set_zoom(next);
        }
    }

    pub fn reset_zoom(&mut self) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == self.active_tab_id)
            && let Some(handle) = &tab.handle
        {
            tab.meta.zoom_factor = 1.0;
            handle.set_zoom(1.0);
        }
    }

    pub fn toggle_mute_tab(&mut self, target_id: TabId) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == target_id)
            && let Some(handle) = &tab.handle
        {
            let next_muted = !tab.meta.is_muted;
            tab.meta.is_muted = next_muted;
            handle.set_muted(next_muted);
        }
    }

    pub fn find_in_active(&self, query: &str, backwards: bool) {
        if let Some(handle) = self.active_handle() {
            handle.find_in_page(query, backwards);
        }
    }

    pub fn clear_find_active(&self) {
        if let Some(handle) = self.active_handle() {
            handle.clear_find();
        }
    }

    pub fn suspend_tab(&mut self, target_id: TabId) {
        if target_id == self.active_tab_id {
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == target_id)
            && !tab.meta.is_suspended
            && let Some(handle) = &tab.handle
        {
            handle.try_suspend(target_id, self.proxy.clone());
        }
    }

    pub fn suspend_idle_tabs(&mut self) {
        if self.auto_suspend_mins == 0 {
            return;
        }
        let threshold = Duration::from_secs(self.auto_suspend_mins * 60);
        let active_id = self.active_tab_id;
        let proxy = self.proxy.clone();
        for tab in &mut self.tabs {
            if tab.meta.id != active_id
                && !tab.meta.pinned
                && !tab.meta.is_suspended
                && tab.meta.last_active.elapsed() >= threshold
                && let Some(handle) = &tab.handle
            {
                handle.try_suspend(tab.meta.id, proxy.clone());
            }
        }
    }

    /// Processes native WebView2 events and returns `true` if the active tab's URL changed.
    pub fn handle_browser_event(&mut self, event: &BrowserEvent) -> bool {
        match event {
            BrowserEvent::NavigationStarting { tab_id, url } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.mark_navigation_started(url.clone());
                    return *tab_id == self.active_tab_id;
                }
            }
            BrowserEvent::NavigationCompleted { tab_id, success } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.mark_navigation_completed(*success);
                }
            }
            BrowserEvent::SourceChanged { tab_id, url } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.url = url.clone();
                    if tab.meta.title.is_empty() || tab.meta.title == "Nova Aba" {
                        tab.meta.title = display_host(url);
                    }
                    return *tab_id == self.active_tab_id;
                }
            }
            BrowserEvent::TitleChanged { tab_id, title } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.title = if title.trim().is_empty() {
                        display_host(&tab.meta.url)
                    } else {
                        title.clone()
                    };
                }
            }
            BrowserEvent::HistoryChanged {
                tab_id,
                can_go_back,
                can_go_forward,
            } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.can_go_back = *can_go_back;
                    tab.meta.can_go_forward = *can_go_forward;
                }
            }
            BrowserEvent::ShieldBlocked { tab_id } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.blocked_count += 1;
                }
            }
            BrowserEvent::TabSuspendChanged { tab_id, suspended } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id)
                    && *tab_id != self.active_tab_id
                {
                    tab.meta.is_suspended = *suspended;
                }
            }
            BrowserEvent::AudioStateChanged {
                tab_id,
                playing,
                muted,
            } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.is_playing_audio = *playing;
                    tab.meta.is_muted = *muted;
                }
            }
            BrowserEvent::ZoomChanged { tab_id, factor } => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.meta.id == *tab_id) {
                    tab.meta.zoom_factor = *factor;
                }
            }
            BrowserEvent::DownloadStarted { .. }
            | BrowserEvent::DownloadProgress { .. }
            | BrowserEvent::DownloadStateChanged { .. }
            | BrowserEvent::NewWindowRequested { .. }
            | BrowserEvent::Accelerator(_)
            | BrowserEvent::AgentReply { .. }
            | BrowserEvent::TerminalFinished { .. }
            | BrowserEvent::WebConsoleMessage { .. }
            | BrowserEvent::WebPageSnapshot { .. } => {}
        }
        false
    }

    pub fn active_display_url(&self) -> String {
        self.active_meta()
            .map(|m| {
                if m.url == NEW_TAB_URL {
                    String::new()
                } else if m.kind == TabKind::NativeSettings {
                    SETTINGS_URL.to_string()
                } else {
                    m.url.clone()
                }
            })
            .unwrap_or_default()
    }

    fn active_handle(&self) -> Option<&WebTabHandle> {
        self.tabs
            .iter()
            .find(|t| t.meta.id == self.active_tab_id)
            .and_then(|t| t.handle.as_ref())
    }
}

pub fn next_cyclic_index(current: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    ((current as isize + delta).rem_euclid(len as isize)) as usize
}

#[cfg(test)]
mod tests {
    use super::next_cyclic_index;

    #[test]
    fn cycles_tabs_forward_and_backward() {
        assert_eq!(next_cyclic_index(0, 3, 1), 1);
        assert_eq!(next_cyclic_index(2, 3, 1), 0);
        assert_eq!(next_cyclic_index(0, 3, -1), 2);
        assert_eq!(next_cyclic_index(1, 3, -1), 0);
        assert_eq!(next_cyclic_index(0, 1, 1), 0);
    }
}

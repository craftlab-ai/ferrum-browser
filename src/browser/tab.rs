use std::time::Instant;

use crate::browser::omnibox::{NEW_TAB_URL, SETTINGS_URL, display_host};
use crate::events::TabId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    /// Instant native Rust New Tab Page rendered by softbuffer (0 MB Chromium).
    NativeNewTab,
    /// Native Rust settings page (`ferrum://settings`, 0 MB Chromium).
    NativeSettings,
    /// Restored session tab waiting to instantiate WebView2 on first activation (0 MB Chromium).
    LazyWeb,
    /// Backed by a Chromium WebView2 child instance.
    Web,
}

#[derive(Debug, Clone)]
pub struct TabMetadata {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub kind: TabKind,
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub last_load_ms: Option<u64>,
    pub blocked_count: u64,
    pub is_suspended: bool,
    pub pinned: bool,
    pub is_private: bool,
    pub is_playing_audio: bool,
    pub is_muted: bool,
    pub zoom_factor: f64,
    pub last_active: Instant,
    pub nav_started_at: Option<Instant>,
}

impl TabMetadata {
    pub fn new_native(id: TabId) -> Self {
        Self::new_native_with_privacy(id, false)
    }

    pub fn new_native_with_privacy(id: TabId, is_private: bool) -> Self {
        Self {
            id,
            title: if is_private {
                "Aba Privada".to_string()
            } else {
                "Nova Aba".to_string()
            },
            url: NEW_TAB_URL.to_string(),
            kind: TabKind::NativeNewTab,
            is_loading: false,
            can_go_back: false,
            can_go_forward: false,
            last_load_ms: None,
            blocked_count: 0,
            is_suspended: false,
            pinned: false,
            is_private,
            is_playing_audio: false,
            is_muted: false,
            zoom_factor: 1.0,
            last_active: Instant::now(),
            nav_started_at: None,
        }
    }

    pub fn new_settings(id: TabId) -> Self {
        Self {
            id,
            title: "Configurações".to_string(),
            url: SETTINGS_URL.to_string(),
            kind: TabKind::NativeSettings,
            is_loading: false,
            can_go_back: false,
            can_go_forward: false,
            last_load_ms: None,
            blocked_count: 0,
            is_suspended: false,
            pinned: false,
            is_private: false,
            is_playing_audio: false,
            is_muted: false,
            zoom_factor: 1.0,
            last_active: Instant::now(),
            nav_started_at: None,
        }
    }

    pub fn new_web(id: TabId, url: String) -> Self {
        let initial_title = display_host(&url);
        Self {
            id,
            title: initial_title,
            url,
            kind: TabKind::Web,
            is_loading: true,
            can_go_back: false,
            can_go_forward: false,
            last_load_ms: None,
            blocked_count: 0,
            is_suspended: false,
            pinned: false,
            is_private: false,
            is_playing_audio: false,
            is_muted: false,
            zoom_factor: 1.0,
            last_active: Instant::now(),
            nav_started_at: Some(Instant::now()),
        }
    }

    pub fn new_lazy(id: TabId, url: String, title: String, pinned: bool) -> Self {
        let clean_title = if title.trim().is_empty() {
            display_host(&url)
        } else {
            title
        };
        Self {
            id,
            title: clean_title,
            url,
            kind: TabKind::LazyWeb,
            is_loading: false,
            can_go_back: false,
            can_go_forward: false,
            last_load_ms: None,
            blocked_count: 0,
            is_suspended: true,
            pinned,
            is_private: false,
            is_playing_audio: false,
            is_muted: false,
            zoom_factor: 1.0,
            last_active: Instant::now(),
            nav_started_at: None,
        }
    }

    pub fn mark_navigation_started(&mut self, url: String) {
        self.kind = TabKind::Web;
        self.url = url;
        self.is_loading = true;
        self.is_suspended = false;
        self.nav_started_at = Some(Instant::now());
        if self.title == "Nova Aba" || self.title.is_empty() {
            self.title = display_host(&self.url);
        }
    }

    pub fn mark_navigation_completed(&mut self, success: bool) {
        self.is_loading = false;
        if let Some(started) = self.nav_started_at.take() {
            if success {
                self.last_load_ms = Some(started.elapsed().as_millis() as u64);
            } else {
                self.last_load_ms = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_load_time_only_on_success() {
        let mut tab = TabMetadata::new_web(TabId(1), "https://example.com".into());
        assert!(tab.is_loading);
        tab.mark_navigation_completed(false);
        assert!(!tab.is_loading);
        assert_eq!(tab.last_load_ms, None);

        tab.mark_navigation_started("https://rust-lang.org".into());
        tab.mark_navigation_completed(true);
        assert!(!tab.is_loading);
        assert!(tab.last_load_ms.is_some());
    }
}

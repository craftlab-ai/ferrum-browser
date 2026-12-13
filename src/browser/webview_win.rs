use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::EventLoopProxy;
use winit::window::Window;
use wry::{Rect, WebContext, WebView, WebViewBuilder};

use crate::browser::shield::{ShieldFeature, TurboShield};
use crate::events::{BrowserEvent, BrowserShortcut, DownloadStatus, TabId};

#[cfg(target_os = "windows")]
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    BytesReceivedChangedEventHandler, DocumentTitleChangedEventHandler,
    DownloadStartingEventHandler, HistoryChangedEventHandler,
    IsDocumentPlayingAudioChangedEventHandler, IsMutedChangedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, SourceChangedEventHandler, StateChangedEventHandler,
    TrySuspendCompletedHandler, WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
    ZoomFactorChangedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, ICoreWebView2_3, ICoreWebView2_4,
        ICoreWebView2_8, ICoreWebView2_13, ICoreWebView2DownloadOperation, ICoreWebView2Profile3,
    },
    take_pwstr,
};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;
#[cfg(target_os = "windows")]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VK_ADD, VK_CONTROL, VK_F5, VK_F11, VK_F12, VK_LEFT, VK_MENU,
    VK_NUMPAD0, VK_OEM_MINUS, VK_OEM_PLUS, VK_RIGHT, VK_SHIFT, VK_SUBTRACT, VK_TAB,
};
#[cfg(target_os = "windows")]
use windows_core::{BOOL, HSTRING, Interface, PWSTR, w};
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, WebViewBuilderExtWindows, WebViewExtWindows};

#[cfg(target_os = "windows")]
static NEXT_DOWNLOAD_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "windows")]
thread_local! {
    static ACTIVE_DOWNLOADS: RefCell<HashMap<u64, ICoreWebView2DownloadOperation>> =
        RefCell::new(HashMap::new());
}

#[cfg(target_os = "windows")]
pub fn cancel_download(id: u64) {
    ACTIVE_DOWNLOADS.with(|map| {
        if let Some(op) = map.borrow().get(&id) {
            unsafe {
                let _ = op.Cancel();
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn cancel_download(_id: u64) {}

pub fn reveal_download_in_folder(path: &str) {
    #[cfg(target_os = "windows")]
    {
        if !path.is_empty() {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{path}"))
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = path;
}

/// Tuned Chromium arguments for lower background overhead and GPU rasterization.
#[cfg(target_os = "windows")]
const CHROMIUM_PERF_ARGS: &str = concat!(
    "--enable-gpu-rasterization ",
    "--enable-zero-copy ",
    "--disable-background-networking ",
    "--disable-sync ",
    "--no-first-run ",
    "--disable-default-apps ",
    "--metrics-recording-only"
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl ContentBounds {
    pub fn from_insets(
        size: PhysicalSize<u32>,
        scale_factor: f64,
        left_logical_w: f32,
        right_logical_w: f32,
        top_logical_h: f32,
        bottom_logical_h: f32,
    ) -> Self {
        let left_px = (left_logical_w as f64 * scale_factor).round().max(0.0) as u32;
        let right_px = (right_logical_w as f64 * scale_factor).round().max(0.0) as u32;
        let top_px = (top_logical_h as f64 * scale_factor).round().max(0.0) as u32;
        let bottom_px = (bottom_logical_h as f64 * scale_factor).round().max(0.0) as u32;
        let width = size.width.saturating_sub(left_px.saturating_add(right_px)).max(1);
        let height = size.height.saturating_sub(top_px.saturating_add(bottom_px)).max(1);
        Self {
            x: left_px as i32,
            y: top_px as i32,
            width,
            height,
        }
    }

    pub fn to_wry_rect(self) -> Rect {
        Rect {
            position: PhysicalPosition::new(self.x, self.y).into(),
            size: PhysicalSize::new(self.width, self.height).into(),
        }
    }
}

/// Moves Win32 keyboard focus back to the parent winit HWND (e.g., when activating the
/// egui address bar with Ctrl+L or clicking inside the top chrome bar).
#[cfg(target_os = "windows")]
pub fn focus_parent_window(window: &Window) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        let hwnd = HWND(win32.hwnd.get() as *mut std::ffi::c_void);
        unsafe {
            let _ = SetFocus(Some(hwnd));
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn focus_parent_window(_window: &Window) {}

/// Shared Chromium WebView2 environment (single profile, shared HTTP/3 cache and browser process).
pub struct SharedWebContext {
    pub context: WebContext,
}

impl SharedWebContext {
    pub fn new() -> Self {
        let data_dir = dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("FerrumBrowser")
            .join("Profile");
        let _ = std::fs::create_dir_all(&data_dir);
        Self {
            context: WebContext::new(Some(data_dir)),
        }
    }
}

pub struct WebTabConfig<'a> {
    pub tab_id: TabId,
    pub url: &'a str,
    pub bounds: ContentBounds,
    pub visible: bool,
    pub incognito: bool,
    pub shield: Arc<TurboShield>,
    pub proxy: EventLoopProxy<BrowserEvent>,
}

pub struct WebTabHandle {
    webview: WebView,
    #[cfg(target_os = "windows")]
    shield_script_id: Arc<Mutex<Option<String>>>,
}

impl WebTabHandle {
    pub fn create(
        window: &Window,
        shared_ctx: &mut SharedWebContext,
        config: WebTabConfig<'_>,
    ) -> Result<Self, wry::Error> {
        let builder = WebViewBuilder::new_with_web_context(&mut shared_ctx.context)
            .with_url(config.url)
            .with_bounds(config.bounds.to_wry_rect())
            .with_visible(config.visible)
            .with_incognito(config.incognito)
            .with_devtools(true)
            .with_background_color((11, 12, 14, 255));

        #[cfg(target_os = "windows")]
        let builder = builder
            .with_additional_browser_args(CHROMIUM_PERF_ARGS)
            .with_browser_accelerator_keys(true);

        let webview = builder.build_as_child(window)?;

        #[cfg(target_os = "windows")]
        attach_windows_hooks(
            &webview,
            config.tab_id,
            Arc::clone(&config.shield),
            config.proxy,
        );

        #[cfg(not(target_os = "windows"))]
        let _ = (config.tab_id, config.proxy);

        let handle = Self {
            webview,
            #[cfg(target_os = "windows")]
            shield_script_id: Arc::new(Mutex::new(None)),
        };
        handle.sync_shield_policies(&config.shield);

        Ok(handle)
    }

    /// Applies native WebView2 Tracking Prevention level and updates the injected
    /// cosmetic/cookie/anti-fingerprinting document script live.
    #[cfg(target_os = "windows")]
    pub fn sync_shield_policies(&self, shield: &TurboShield) {
        let wv2 = self.webview.webview();

        if let Ok(wv2_13) = wv2.cast::<ICoreWebView2_13>()
            && let Ok(profile) = unsafe { wv2_13.Profile() }
            && let Ok(profile3) = profile.cast::<ICoreWebView2Profile3>()
        {
            let level = if !shield.is_enabled() {
                COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE
            } else {
                COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED
            };
            unsafe {
                let _ = profile3.SetPreferredTrackingPreventionLevel(level);
            }
        }

        if let Ok(mut guard) = self.shield_script_id.lock()
            && let Some(prev_id) = guard.take()
        {
            let h_id = HSTRING::from(prev_id);
            unsafe {
                let _ = wv2.RemoveScriptToExecuteOnDocumentCreated(&h_id);
            }
        }

        let js = shield.build_document_script();
        if !js.is_empty() {
            let slot = Arc::clone(&self.shield_script_id);
            let handler =
                AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                    move |res, id_str| {
                        if res.is_ok()
                            && let Ok(mut guard) = slot.lock()
                        {
                            *guard = Some(id_str);
                        }
                        Ok(())
                    },
                ));
            let h_js = HSTRING::from(js);
            unsafe {
                let _ = wv2.AddScriptToExecuteOnDocumentCreated(&h_js, &handler);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn sync_shield_policies(&self, _shield: &TurboShield) {}

    pub fn navigate(&self, url: &str) {
        let _ = self.webview.load_url(url);
    }

    pub fn reload(&self) {
        let _ = self.webview.reload();
    }

    pub fn set_visible(&self, visible: bool) {
        let _ = self.webview.set_visible(visible);
    }

    pub fn set_bounds(&self, bounds: ContentBounds) {
        let _ = self.webview.set_bounds(bounds.to_wry_rect());
    }

    pub fn focus(&self) {
        let _ = self.webview.focus();
    }

    #[cfg(target_os = "windows")]
    pub fn open_devtools(&self) {
        unsafe {
            let _ = self.webview.webview().OpenDevToolsWindow();
        }
    }

    pub fn set_zoom(&self, factor: f64) {
        let clamped = clamp_zoom(factor);
        let _ = self.webview.zoom(clamped);
    }

    #[cfg(target_os = "windows")]
    pub fn set_muted(&self, muted: bool) {
        if let Ok(wv2_8) = self.webview.webview().cast::<ICoreWebView2_8>() {
            unsafe {
                let _ = wv2_8.SetIsMuted(muted);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn set_muted(&self, _muted: bool) {}

    pub fn find_in_page(&self, query: &str, backwards: bool) {
        if query.is_empty() {
            self.clear_find();
            return;
        }
        let escaped = escape_js_string(query);
        let script = format!("window.find(\"{escaped}\", false, {backwards}, true, false, false, false);");
        let _ = self.webview.evaluate_script(&script);
    }

    pub fn clear_find(&self) {
        let _ = self
            .webview
            .evaluate_script("if (window.getSelection) { window.getSelection().removeAllRanges(); }");
    }

    /// Captures live URL, title, headings, selection, and visible text from the active page
    /// and posts it asynchronously back via WebView2 `WebMessageReceived` for the AI Agent.
    pub fn request_page_snapshot(&self) {
        const SNAPSHOT_JS: &str = concat!(
            "(function(){try{if(!window.chrome||!window.chrome.webview)return;",
            "const sel=(window.getSelection?String(window.getSelection()):'').trim().slice(0,800);",
            "const hs=Array.from(document.querySelectorAll('h1,h2,h3')).slice(0,12).map(e=>(e.innerText||'').trim()).filter(Boolean);",
            "const txt=(document.body?document.body.innerText:'').replace(/\\s+/g,' ').trim().slice(0,2200);",
            "window.chrome.webview.postMessage(JSON.stringify({type:'page_snapshot',url:location.href,title:document.title||'',selection:sel,headings:hs,text:txt}));",
            "}catch(_){}})();"
        );
        let _ = self.webview.evaluate_script(SNAPSHOT_JS);
    }

    #[cfg(not(target_os = "windows"))]
    pub fn open_devtools(&self) {
        #[cfg(debug_assertions)]
        self.webview.open_devtools();
    }

    #[cfg(target_os = "windows")]
    pub fn go_back(&self) {
        unsafe {
            let _ = self.webview.webview().GoBack();
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn go_back(&self) {
        let _ = self.webview.evaluate_script("window.history.back()");
    }

    #[cfg(target_os = "windows")]
    pub fn go_forward(&self) {
        unsafe {
            let _ = self.webview.webview().GoForward();
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn go_forward(&self) {
        let _ = self.webview.evaluate_script("window.history.forward()");
    }

    #[cfg(target_os = "windows")]
    pub fn stop(&self) {
        unsafe {
            let _ = self.webview.webview().Stop();
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn stop(&self) {
        let _ = self.webview.evaluate_script("window.stop()");
    }

    #[cfg(target_os = "windows")]
    pub fn set_low_memory(&self, low: bool) {
        let level = if low {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        };
        let _ = self.webview.set_memory_usage_level(level);
    }

    #[cfg(not(target_os = "windows"))]
    pub fn set_low_memory(&self, _low: bool) {}

    /// Suspends the Chromium renderer for an inactive tab to reclaim RAM and stop background timers.
    #[cfg(target_os = "windows")]
    pub fn try_suspend(&self, tab_id: TabId, proxy: EventLoopProxy<BrowserEvent>) {
        self.set_visible(false);
        self.set_low_memory(true);

        if let Ok(wv2_3) = self.webview.webview().cast::<ICoreWebView2_3>() {
            let handler = TrySuspendCompletedHandler::create(Box::new(move |res, is_successful| {
                if res.is_ok() && is_successful {
                    let _ = proxy.send_event(BrowserEvent::TabSuspendChanged {
                        tab_id,
                        suspended: true,
                    });
                }
                Ok(())
            }));
            unsafe {
                let _ = wv2_3.TrySuspend(&handler);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn try_suspend(&self, _tab_id: TabId, _proxy: EventLoopProxy<BrowserEvent>) {}

    /// Wakes a suspended Chromium renderer immediately when returning to the tab.
    #[cfg(target_os = "windows")]
    pub fn resume(&self) {
        if let Ok(wv2_3) = self.webview.webview().cast::<ICoreWebView2_3>() {
            unsafe {
                let _ = wv2_3.Resume();
            }
        }
        self.set_low_memory(false);
    }

    #[cfg(not(target_os = "windows"))]
    pub fn resume(&self) {}
}

#[cfg(target_os = "windows")]
fn attach_windows_hooks(
    webview: &WebView,
    tab_id: TabId,
    shield: Arc<TurboShield>,
    proxy: EventLoopProxy<BrowserEvent>,
) {
    let wv2 = webview.webview();
    let controller = webview.controller();
    let env = webview.environment();

    // Configure lightweight settings
    unsafe {
        if let Ok(settings) = wv2.Settings() {
            let _ = settings.SetIsStatusBarEnabled(false);
            let _ = settings.SetAreDevToolsEnabled(true);
            let _ = settings.SetAreDefaultContextMenusEnabled(true);
        }
    }

    // 1. NavigationStarting (with automatic tracking query parameter stripping)
    {
        let proxy = proxy.clone();
        let shield_nav = shield.clone();
        let handler = NavigationStartingEventHandler::create(Box::new(move |sender, args| {
            if let Some(args) = args {
                let mut uri = PWSTR::null();
                unsafe {
                    if args.Uri(&mut uri).is_ok() {
                        let url = take_pwstr(uri);
                        if let Some(clean_url) = shield_nav.clean_tracking_url(&url) {
                            let _ = args.SetCancel(true);
                            shield_nav.record_block();
                            let _ = proxy.send_event(BrowserEvent::ShieldBlocked { tab_id });
                            if let Some(wv) = sender {
                                let h_clean = HSTRING::from(clean_url);
                                let _ = wv.Navigate(&h_clean);
                            }
                            return Ok(());
                        }
                        let _ = proxy.send_event(BrowserEvent::NavigationStarting { tab_id, url });
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_NavigationStarting(&handler, &mut token);
        }
    }

    // 2. NavigationCompleted
    {
        let proxy = proxy.clone();
        let handler = NavigationCompletedEventHandler::create(Box::new(move |_sender, args| {
            let mut is_success = BOOL(1);
            if let Some(args) = args {
                unsafe {
                    let _ = args.IsSuccess(&mut is_success);
                }
            }
            let _ = proxy.send_event(BrowserEvent::NavigationCompleted {
                tab_id,
                success: is_success.as_bool(),
            });
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_NavigationCompleted(&handler, &mut token);
        }
    }

    // 3. SourceChanged (covers SPA pushState / hash navigation)
    {
        let proxy = proxy.clone();
        let handler = SourceChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(sender) = sender {
                let mut uri = PWSTR::null();
                unsafe {
                    if sender.Source(&mut uri).is_ok() {
                        let url = take_pwstr(uri);
                        let _ = proxy.send_event(BrowserEvent::SourceChanged { tab_id, url });
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_SourceChanged(&handler, &mut token);
        }
    }

    // 4. DocumentTitleChanged
    {
        let proxy = proxy.clone();
        let handler = DocumentTitleChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(sender) = sender {
                let mut title = PWSTR::null();
                unsafe {
                    if sender.DocumentTitle(&mut title).is_ok() {
                        let title_str = take_pwstr(title);
                        let _ = proxy.send_event(BrowserEvent::TitleChanged {
                            tab_id,
                            title: title_str,
                        });
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_DocumentTitleChanged(&handler, &mut token);
        }
    }

    // 5. HistoryChanged (CanGoBack / CanGoForward sync)
    {
        let proxy = proxy.clone();
        let handler = HistoryChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(sender) = sender {
                let mut back = BOOL(0);
                let mut forward = BOOL(0);
                unsafe {
                    let _ = sender.CanGoBack(&mut back);
                    let _ = sender.CanGoForward(&mut forward);
                }
                let _ = proxy.send_event(BrowserEvent::HistoryChanged {
                    tab_id,
                    can_go_back: back.as_bool(),
                    can_go_forward: forward.as_bool(),
                });
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_HistoryChanged(&handler, &mut token);
        }
    }

    // 6. NewWindowRequested (redirect target="_blank" to a Ferrum tab)
    {
        let proxy = proxy.clone();
        let handler = NewWindowRequestedEventHandler::create(Box::new(move |_sender, args| {
            if let Some(args) = args {
                let mut uri = PWSTR::null();
                unsafe {
                    if args.Uri(&mut uri).is_ok() {
                        let url = take_pwstr(uri);
                        let mut has_popup_features = false;
                        if let Ok(features) = args.WindowFeatures() {
                            let mut has_size = BOOL(0);
                            let mut has_pos = BOOL(0);
                            let _ = features.HasSize(&mut has_size);
                            let _ = features.HasPosition(&mut has_pos);
                            has_popup_features = has_size.as_bool() || has_pos.as_bool();
                        }
                        if !should_preserve_native_popup(&url, has_popup_features) {
                            let _ = args.SetHandled(true);
                            let _ = proxy.send_event(BrowserEvent::NewWindowRequested {
                                url,
                                background: false,
                            });
                        }
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_NewWindowRequested(&handler, &mut token);
        }
    }

    // 7. Turbo Shield Pro — Context-filtered ad/tracker blocker + GPC/DNT privacy headers
    {
        let proxy = proxy.clone();
        let shield = shield.clone();
        let env_clone = env.clone();
        unsafe {
            for ctx in [
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER,
            ] {
                let _ = wv2.AddWebResourceRequestedFilter(w!("*"), ctx);
            }
        }
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
            if !shield.is_enabled() {
                return Ok(());
            }
            let Some(args) = args else {
                return Ok(());
            };
            unsafe {
                let mut res_ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
                let _ = args.ResourceContext(&mut res_ctx);

                let page_url = if let Some(wv) = sender {
                    let mut p_uri = PWSTR::null();
                    if wv.Source(&mut p_uri).is_ok() {
                        take_pwstr(p_uri)
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };

                if let Ok(request) = args.Request() {
                    if shield.is_feature_enabled(ShieldFeature::StrictPrivacy)
                        && let Ok(headers) = request.Headers()
                    {
                        let _ = headers.SetHeader(w!("Sec-GPC"), w!("1"));
                        let _ = headers.SetHeader(w!("DNT"), w!("1"));
                    }

                    // Never block main top-level document navigations; block ad/tracker sub-resources & iframes.
                    if res_ctx != COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                        let mut uri = PWSTR::null();
                        if request.Uri(&mut uri).is_ok() {
                            let url = take_pwstr(uri);
                            if shield.should_block_request(&page_url, &url) {
                                shield.record_block();
                                if let Ok(resp) = env_clone.CreateWebResourceResponse(
                                    None,
                                    204,
                                    w!("No Content"),
                                    w!(""),
                                ) {
                                    let _ = args.SetResponse(&resp);
                                }
                                let _ = proxy.send_event(BrowserEvent::ShieldBlocked { tab_id });
                            }
                        }
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_WebResourceRequested(&handler, &mut token);
        }
    }

    // 8. AcceleratorKeyPressed — keep browser shortcuts snappy even while page has focus
    {
        let proxy_acc = proxy.clone();
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else {
                return Ok(());
            };
            unsafe {
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                if args.KeyEventKind(&mut kind).is_err() {
                    return Ok(());
                }
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }

                let mut vk = 0u32;
                if args.VirtualKey(&mut vk).is_err() {
                    return Ok(());
                }

                let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                let alt = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;

                if let Some(shortcut) = map_win_shortcut(vk, ctrl, shift, alt) {
                    let _ = args.SetHandled(true);
                    let _ = proxy_acc.send_event(BrowserEvent::Accelerator(shortcut));
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = controller.add_AcceleratorKeyPressed(&handler, &mut token);
        }
    }

    // 9. ZoomFactorChanged sync (covers Ctrl+Scroll zoom inside Chromium)
    {
        let proxy_zoom = proxy.clone();
        let handler = ZoomFactorChangedEventHandler::create(Box::new(move |sender, _args| {
            if let Some(sender) = sender {
                let mut factor = 1.0f64;
                unsafe {
                    if sender.ZoomFactor(&mut factor).is_ok() {
                        let _ = proxy_zoom.send_event(BrowserEvent::ZoomChanged { tab_id, factor });
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = controller.add_ZoomFactorChanged(&handler, &mut token);
        }
    }

    // 10. Audio / Mute state hooks (ICoreWebView2_8)
    if let Ok(wv2_8) = wv2.cast::<ICoreWebView2_8>() {
        let proxy_a = proxy.clone();
        let wv2_8_a = wv2_8.clone();
        let audio_handler =
            IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |_sender, _args| {
                let mut playing = BOOL(0);
                let mut muted = BOOL(0);
                unsafe {
                    let _ = wv2_8_a.IsDocumentPlayingAudio(&mut playing);
                    let _ = wv2_8_a.IsMuted(&mut muted);
                }
                let _ = proxy_a.send_event(BrowserEvent::AudioStateChanged {
                    tab_id,
                    playing: playing.as_bool(),
                    muted: muted.as_bool(),
                });
                Ok(())
            }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2_8.add_IsDocumentPlayingAudioChanged(&audio_handler, &mut token);
        }

        let proxy_m = proxy.clone();
        let wv2_8_m = wv2_8.clone();
        let muted_handler = IsMutedChangedEventHandler::create(Box::new(move |_sender, _args| {
            let mut playing = BOOL(0);
            let mut muted = BOOL(0);
            unsafe {
                let _ = wv2_8_m.IsDocumentPlayingAudio(&mut playing);
                let _ = wv2_8_m.IsMuted(&mut muted);
            }
            let _ = proxy_m.send_event(BrowserEvent::AudioStateChanged {
                tab_id,
                playing: playing.as_bool(),
                muted: muted.as_bool(),
            });
            Ok(())
        }));
        let mut token2 = 0i64;
        unsafe {
            let _ = wv2_8.add_IsMutedChanged(&muted_handler, &mut token2);
        }
    }

    // 11. Native Download interception (ICoreWebView2_4) — suppresses Edge popup
    if let Ok(wv2_4) = wv2.cast::<ICoreWebView2_4>() {
        let proxy_dl = proxy.clone();
        let dl_handler = DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else {
                return Ok(());
            };
            unsafe {
                let _ = args.SetHandled(true);
                let Ok(op) = args.DownloadOperation() else {
                    return Ok(());
                };
                let dl_id = NEXT_DOWNLOAD_ID.fetch_add(1, Ordering::Relaxed);
                let mut path_pwstr = PWSTR::null();
                let path = if args.ResultFilePath(&mut path_pwstr).is_ok() {
                    take_pwstr(path_pwstr)
                } else {
                    String::new()
                };
                let file_name = Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("download")
                    .to_string();

                let mut total_i64 = 0i64;
                let _ = op.TotalBytesToReceive(&mut total_i64);
                let total_bytes = total_i64.max(0) as u64;

                ACTIVE_DOWNLOADS.with(|map| {
                    map.borrow_mut().insert(dl_id, op.clone());
                });

                let _ = proxy_dl.send_event(BrowserEvent::DownloadStarted {
                    id: dl_id,
                    file_name,
                    path,
                    total_bytes,
                });

                // Progress updates
                let proxy_p = proxy_dl.clone();
                let prog_handler = BytesReceivedChangedEventHandler::create(Box::new(
                    move |sender, _args| {
                        if let Some(op) = sender {
                            let mut rec = 0i64;
                            let mut tot = 0i64;
                            let _ = op.BytesReceived(&mut rec);
                            let _ = op.TotalBytesToReceive(&mut tot);
                            let _ = proxy_p.send_event(BrowserEvent::DownloadProgress {
                                id: dl_id,
                                received_bytes: rec.max(0) as u64,
                                total_bytes: tot.max(0) as u64,
                            });
                        }
                        Ok(())
                    },
                ));
                let mut t1 = 0i64;
                let _ = op.add_BytesReceivedChanged(&prog_handler, &mut t1);

                // Completion / cancellation updates
                let proxy_s = proxy_dl.clone();
                let state_handler = StateChangedEventHandler::create(Box::new(
                    move |sender, _args| {
                        if let Some(op) = sender {
                            let mut st = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                            if op.State(&mut st).is_ok() {
                                let status = if st == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                                    DownloadStatus::Completed
                                } else if st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                                    DownloadStatus::Interrupted
                                } else {
                                    DownloadStatus::InProgress
                                };
                                if status != DownloadStatus::InProgress {
                                    ACTIVE_DOWNLOADS.with(|map| {
                                        map.borrow_mut().remove(&dl_id);
                                    });
                                }
                                let _ = proxy_s.send_event(BrowserEvent::DownloadStateChanged {
                                    id: dl_id,
                                    status,
                                });
                            }
                        }
                        Ok(())
                    },
                ));
                let mut t2 = 0i64;
                let _ = op.add_StateChanged(&state_handler, &mut t2);
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2_4.add_DownloadStarting(&dl_handler, &mut token);
        }
    }

    // 12. Kit Dev Bridge — lightweight WebMessage listener + console error capture
    {
        const DEV_CONSOLE_HOOK_JS: &str = concat!(
            "(function(){try{if(window.__ferrumDevHook||!window.chrome||!window.chrome.webview)return;",
            "window.__ferrumDevHook=1;",
            "const send=(lvl,msg)=>{try{window.chrome.webview.postMessage(JSON.stringify({type:'console',level:lvl,text:String(msg).slice(0,800)}));}catch(_){}};",
            "const origErr=console.error;console.error=function(){send('ERROR',Array.from(arguments).map(a=>typeof a==='object'?JSON.stringify(a):String(a)).join(' '));return origErr.apply(this,arguments);};",
            "const origWarn=console.warn;console.warn=function(){send('WARN',Array.from(arguments).map(a=>typeof a==='object'?JSON.stringify(a):String(a)).join(' '));return origWarn.apply(this,arguments);};",
            "window.addEventListener('error',e=>send('UNCAUGHT',e.message+(e.filename?' @ '+e.filename+':'+e.lineno:'')));",
            "window.addEventListener('unhandledrejection',e=>send('PROMISE',e.reason));",
            "}catch(_){}})();"
        );
        let h_js = HSTRING::from(DEV_CONSOLE_HOOK_JS);
        let noop = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |_res, _id| Ok(()),
        ));
        unsafe {
            let _ = wv2.AddScriptToExecuteOnDocumentCreated(&h_js, &noop);
        }

        let proxy_msg = proxy;
        let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
            let Some(args) = args else {
                return Ok(());
            };
            let mut raw = PWSTR::null();
            let payload = unsafe {
                if args.TryGetWebMessageAsString(&mut raw).is_ok() {
                    take_pwstr(raw)
                } else {
                    String::new()
                }
            };
            if payload.is_empty() {
                return Ok(());
            }
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&payload) {
                match val.get("type").and_then(|v| v.as_str()) {
                    Some("console") => {
                        let level = val
                            .get("level")
                            .and_then(|v| v.as_str())
                            .unwrap_or("LOG")
                            .to_string();
                        let text = val
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if !text.is_empty() {
                            let _ = proxy_msg.send_event(BrowserEvent::WebConsoleMessage {
                                tab_id,
                                level,
                                text,
                            });
                        }
                    }
                    Some("page_snapshot") => {
                        let url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
                        let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("");
                        let sel = val.get("selection").and_then(|v| v.as_str()).unwrap_or("");
                        let txt = val.get("text").and_then(|v| v.as_str()).unwrap_or("");
                        let headings: Vec<&str> = val
                            .get("headings")
                            .and_then(|v| v.as_array())
                            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
                            .unwrap_or_default();
                        let mut summary = format!("URL: {url}\nTítulo: {title}");
                        if !headings.is_empty() {
                            summary.push_str(&format!("\nTítulos: {}", headings.join(" | ")));
                        }
                        if !sel.is_empty() {
                            summary.push_str(&format!("\nSeleção do usuário: {sel}"));
                        }
                        if !txt.is_empty() {
                            summary.push_str(&format!("\nConteúdo visível:\n{txt}"));
                        }
                        let _ = proxy_msg.send_event(BrowserEvent::WebPageSnapshot {
                            tab_id,
                            summary,
                        });
                    }
                    _ => {}
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = wv2.add_WebMessageReceived(&msg_handler, &mut token);
        }
    }
}

pub fn should_preserve_native_popup(url: &str, has_popup_features: bool) -> bool {
    if has_popup_features {
        return true;
    }
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("about:blank")
        || trimmed.to_ascii_lowercase().starts_with("javascript:")
    {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(host) = crate::browser::shield::extract_host_slice(&lower)
        && crate::browser::shield::is_auth_host(host)
    {
        return true;
    }
    lower.contains("/oauth/")
        || lower.contains("/oauth2/")
        || lower.contains("/i/oauth2")
        || lower.contains("/gsi/")
        || lower.contains("/login/oauth/")
        || lower.contains("/sso/")
        || lower.contains("/authorize?")
}

pub fn clamp_zoom(factor: f64) -> f64 {
    (factor * 100.0).round().clamp(50.0, 300.0) / 100.0
}

fn escape_js_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn map_win_shortcut(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<BrowserShortcut> {
    match (ctrl, shift, alt, vk) {
        (true, false, false, 0x54) => Some(BrowserShortcut::NewTab),          // Ctrl+T
        (true, true, false, 0x4E) => Some(BrowserShortcut::NewPrivateTab),    // Ctrl+Shift+N
        (true, true, false, 0x54) => Some(BrowserShortcut::ReopenClosedTab),  // Ctrl+Shift+T
        (true, true, false, 0x50) => Some(BrowserShortcut::TogglePinTab),     // Ctrl+Shift+P
        (true, false, false, 0x44) => Some(BrowserShortcut::ToggleBookmark),   // Ctrl+D
        (true, true, false, 0x44) => Some(BrowserShortcut::ToggleDevWorkspace), // Ctrl+Shift+D
        (true, false, false, 0x57) => Some(BrowserShortcut::CloseTab),        // Ctrl+W
        (true, false, false, 0x4C) => Some(BrowserShortcut::FocusAddressBar), // Ctrl+L
        (true, false, false, 0x42) => Some(BrowserShortcut::ToggleSidebar),   // Ctrl+B
        (true, false, false, 0x46) => Some(BrowserShortcut::FindInPage),      // Ctrl+F
        (true, false, false, k) if k == VK_OEM_PLUS.0 as u32 || k == VK_ADD.0 as u32 => {
            Some(BrowserShortcut::ZoomIn)
        }
        (true, false, false, k) if k == VK_OEM_MINUS.0 as u32 || k == VK_SUBTRACT.0 as u32 => {
            Some(BrowserShortcut::ZoomOut)
        }
        (true, false, false, k) if k == 0x30 || k == VK_NUMPAD0.0 as u32 => {
            Some(BrowserShortcut::ZoomReset)
        }
        (true, false, false, 0x52) => Some(BrowserShortcut::Reload),          // Ctrl+R
        (false, false, false, k) if k == VK_F5.0 as u32 => Some(BrowserShortcut::Reload),
        (false, false, false, k) if k == VK_F11.0 as u32 => {
            Some(BrowserShortcut::ToggleWindowFullscreen)
        }
        (false, false, false, k) if k == VK_F12.0 as u32 => Some(BrowserShortcut::ToggleDevTools),
        (false, false, true, k) if k == VK_LEFT.0 as u32 => Some(BrowserShortcut::Back),
        (false, false, true, k) if k == VK_RIGHT.0 as u32 => Some(BrowserShortcut::Forward),
        (true, false, false, k) if k == VK_TAB.0 as u32 => Some(BrowserShortcut::NextTab),
        (true, true, false, k) if k == VK_TAB.0 as u32 => Some(BrowserShortcut::PrevTab),
        (true, true, false, 0x53) => Some(BrowserShortcut::ToggleShield),     // Ctrl+Shift+S
        (true, false, false, k @ 0x31..=0x39) => {
            Some(BrowserShortcut::SelectTab((k - 0x31) as usize))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::ContentBounds;
    use winit::dpi::PhysicalSize;

    #[test]
    fn computes_dpi_exact_content_bounds() {
        let b1 = ContentBounds::from_insets(PhysicalSize::new(1280, 820), 1.0, 224.0, 0.0, 0.0, 0.0);
        assert_eq!(b1.x, 224);
        assert_eq!(b1.y, 0);
        assert_eq!(b1.width, 1056);
        assert_eq!(b1.height, 820);

        let b2 = ContentBounds::from_insets(
            PhysicalSize::new(1920, 1080),
            1.5,
            224.0,
            400.0,
            36.0,
            38.0,
        );
        assert_eq!(b2.x, 336);
        assert_eq!(b2.y, 54);
        assert_eq!(b2.width, 984);
        assert_eq!(b2.height, 969);
    }

    #[test]
    fn clamps_zoom_factor_safely() {
        assert_eq!(super::clamp_zoom(0.1), 0.5);
        assert_eq!(super::clamp_zoom(1.251), 1.25);
        assert_eq!(super::clamp_zoom(5.0), 3.0);
    }

    #[test]
    fn preserves_oauth_and_sized_native_popups_only() {
        assert!(super::should_preserve_native_popup("https://example.com/a", true));
        assert!(super::should_preserve_native_popup("", false));
        assert!(super::should_preserve_native_popup("about:blank", false));
        assert!(super::should_preserve_native_popup("javascript:void(0)", false));
        assert!(super::should_preserve_native_popup(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=1",
            false
        ));
        assert!(super::should_preserve_native_popup(
            "https://github.com/login/oauth/authorize?client_id=1",
            false
        ));
        assert!(super::should_preserve_native_popup(
            "https://x.com/i/oauth2/authorize?state=1",
            false
        ));

        // Regular target="_blank" links should open as Ferrum tabs
        assert!(!super::should_preserve_native_popup(
            "https://example.com/article",
            false
        ));
        assert!(!super::should_preserve_native_popup(
            "https://github.com/craftlab-ai/ferrum-browser",
            false
        ));
    }
}

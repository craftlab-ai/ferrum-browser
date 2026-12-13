use std::collections::HashSet;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use url::Url;

/// Global & Brazilian advertising network domains blocked when `block_ads` is active.
const AD_DOMAINS: &[&str] = &[
    // Google & YouTube ad delivery
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "adservice.google.com.br",
    "pagead2.googlesyndication.com",
    "tpc.googlesyndication.com",
    "ads.youtube.com",
    "imasdk.googleapis.com",
    "fundingchoicesmessages.google.com",
    "adtrafficquality.google",
    "ep1.adtrafficquality.google",
    "ep2.adtrafficquality.google",
    "2mdn.net",
    // Programmatic, display & native ad networks
    "adnxs.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "amazon-adsystem.com",
    "popads.net",
    "propellerads.com",
    "revcontent.com",
    "mgid.com",
    "zedo.com",
    "moatads.com",
    "serving-sys.com",
    "media.net",
    "adsrvr.org",
    "smartadserver.com",
    "bidswitch.net",
    "sharethrough.com",
    "yieldmo.com",
    "teads.tv",
    "adform.net",
    "indexww.com",
    "spotxchange.com",
    "33across.com",
    "triplelift.com",
    "lijit.com",
    "sovrn.com",
    "gumgum.com",
    "kargo.com",
    "undertone.com",
    "adroll.com",
    "zemanta.com",
    "flashtalking.com",
    "innovid.com",
    "sizmek.com",
    "adtech.de",
    "adtechus.com",
    "advertising.com",
    "yieldlab.net",
    "exoclick.com",
    "juicyads.com",
    "trafficjunky.net",
    "popcash.net",
    "adsterra.com",
    "clickadu.com",
    "hilltopads.net",
    "adskeeper.com",
    "dianomi.com",
    "nativo.com",
    "shareaholic.com",
    "adcolony.com",
    "unityads.unity3d.com",
    "vungle.com",
    "applovin.com",
    "inmobi.com",
    "chartboost.com",
    // Brazilian publisher ad servers
    "bn.uol.com.br",
    "tm.jsuol.com.br",
    "me.jsuol.com.br",
    "ad.globo.com",
    "ads.globo.com",
];

/// Analytics, social tracking pixels, session recorders & data brokers blocked when `block_trackers` is active.
const TRACKER_DOMAINS: &[&str] = &[
    // Google & Microsoft analytics
    "google-analytics.com",
    "googletagmanager.com",
    "analytics.google.com",
    "stats.g.doubleclick.net",
    "bat.bing.com",
    "clarity.ms",
    // Social pixels & retargeting
    "connect.facebook.net",
    "pixel.facebook.com",
    "an.facebook.com",
    "tr.facebook.com",
    "ads.twitter.com",
    "analytics.twitter.com",
    "ads-twitter.com",
    "analytics.tiktok.com",
    "ads.tiktok.com",
    "business-api.tiktok.com",
    "snap.licdn.com",
    "px.ads.linkedin.com",
    "ads.pinterest.com",
    "ct.pinterest.com",
    "tr.snapchat.com",
    "sc-static.net",
    // Session replay & heatmaps
    "hotjar.com",
    "hotjar.io",
    "fullstory.com",
    "crazyegg.com",
    "mouseflow.com",
    "luckyorange.com",
    "inspectlet.com",
    "logrocket.com",
    "smartlook.com",
    // Product analytics, A/B testing & telemetry
    "segment.io",
    "api.segment.io",
    "cdn.segment.com",
    "mixpanel.com",
    "amplitude.com",
    "heapanalytics.com",
    "kissmetrics.com",
    "pendo.io",
    "optimizely.com",
    "visualwebsiteoptimizer.com",
    "vwo.com",
    "scorecardresearch.com",
    "quantserve.com",
    "quantcount.com",
    "chartbeat.com",
    "chartbeat.net",
    "newrelic.com",
    "nr-data.net",
    "js-agent.newrelic.com",
    "browser-intake-datadoghq.com",
    "datadoghq-browser-agent.com",
    "sentry.io",
    "bugsnag.com",
    // Data brokers & DMPs
    "omtrdc.net",
    "demdex.net",
    "everesttech.net",
    "krxd.net",
    "bluekai.com",
    "lotame.com",
    "crwdcntrl.net",
    "liveramp.com",
    "rlcdn.com",
    "tapad.com",
    "mathtag.com",
    "exelator.com",
    "eyeota.net",
    "adsymptotic.com",
    // Attribution & push/marketing trackers (incl. BR DMPs)
    "branch.io",
    "app.link",
    "appsflyer.com",
    "adjust.com",
    "kochava.com",
    "singular.net",
    "onesignal.com",
    "pushwoosh.com",
    "braze.com",
    "clevertap.com",
    "navegg.com",
    "tailtarget.com",
    "tail.digital",
    "chaordicsystems.com",
    "linximpulse.net",
    "d335luupugsy2.cloudfront.net",
];

/// High-confidence ad URL path fragments (evaluated on lowercased URLs).
const AD_URL_PATTERNS: &[&str] = &[
    "/pagead/",
    "/gampad/ads",
    "/gpt/pubads",
    "/adserver/",
    "/ads/js/",
    "/prebid.js",
    "/prebid.min.js",
    "/ad_status.js",
    "/advertisements/",
    "/adsense/",
];

/// High-confidence tracker script/beacon path fragments.
const TRACKER_URL_PATTERNS: &[&str] = &[
    "/fbevents.js",
    "/gtag/js",
    "/gtm.js",
    "/analytics.js",
    "/g/collect?",
    "/j/collect?",
    "/collect?v=",
    "/pixel.gif",
    "/beacon.js",
];

/// Known query parameters used purely to track clicks and cross-site identity.
const TRACKING_QUERY_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "utm_source_platform",
    "utm_creative_format",
    "utm_marketing_tactic",
    "fbclid",
    "fb_action_ids",
    "fb_action_types",
    "fb_source",
    "gclid",
    "gbraid",
    "wbraid",
    "dclid",
    "msclkid",
    "igshid",
    "ttclid",
    "twclid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "oly_anon_id",
    "oly_enc_id",
    "rb_clickid",
    "s_cid",
    "wickedid",
    "ref_src",
    "ref_url",
    "spm",
    "ga_source",
    "ga_medium",
    "ga_term",
    "ga_content",
    "ga_campaign",
];

/// Snapshot of all individually configurable protection layers in Turbo Shield.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldSettings {
    pub enabled: bool,
    pub block_ads: bool,
    pub block_trackers: bool,
    pub cosmetic_filter: bool,
    pub block_cookie_banners: bool,
    pub strip_tracking_params: bool,
    pub strict_privacy: bool,
}

impl Default for ShieldSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            block_ads: true,
            block_trackers: true,
            cosmetic_filter: true,
            block_cookie_banners: true,
            strip_tracking_params: true,
            strict_privacy: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldFeature {
    BlockAds,
    BlockTrackers,
    CosmeticFilter,
    BlockCookieBanners,
    StripTrackingParams,
    StrictPrivacy,
}

impl ShieldFeature {
    pub fn setting_key(self) -> &'static str {
        match self {
            Self::BlockAds => "shield_block_ads",
            Self::BlockTrackers => "shield_block_trackers",
            Self::CosmeticFilter => "shield_cosmetic_filter",
            Self::BlockCookieBanners => "shield_cookie_banners",
            Self::StripTrackingParams => "shield_strip_params",
            Self::StrictPrivacy => "shield_strict_privacy",
        }
    }
}

/// Multi-layer native privacy & ad-blocking engine shared across all Chromium WebView2 tabs.
pub struct TurboShield {
    enabled: AtomicBool,
    block_ads: AtomicBool,
    block_trackers: AtomicBool,
    cosmetic_filter: AtomicBool,
    block_cookie_banners: AtomicBool,
    strip_tracking_params: AtomicBool,
    strict_privacy: AtomicBool,
    total_blocked: AtomicU64,
    ad_domains: HashSet<&'static str>,
    tracker_domains: HashSet<&'static str>,
    allowlist: RwLock<HashSet<String>>,
    custom_rules: RwLock<HashSet<String>>,
}

impl Default for TurboShield {
    fn default() -> Self {
        Self::new(true)
    }
}

impl TurboShield {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            block_ads: AtomicBool::new(true),
            block_trackers: AtomicBool::new(true),
            cosmetic_filter: AtomicBool::new(true),
            block_cookie_banners: AtomicBool::new(true),
            strip_tracking_params: AtomicBool::new(true),
            strict_privacy: AtomicBool::new(true),
            total_blocked: AtomicU64::new(0),
            ad_domains: AD_DOMAINS.iter().copied().collect(),
            tracker_domains: TRACKER_DOMAINS.iter().copied().collect(),
            allowlist: RwLock::new(HashSet::new()),
            custom_rules: RwLock::new(HashSet::new()),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, val: bool) {
        self.enabled.store(val, Ordering::Relaxed);
    }

    pub fn toggle(&self) -> bool {
        !self.enabled.fetch_xor(true, Ordering::Relaxed)
    }

    pub fn settings(&self) -> ShieldSettings {
        ShieldSettings {
            enabled: self.enabled.load(Ordering::Relaxed),
            block_ads: self.block_ads.load(Ordering::Relaxed),
            block_trackers: self.block_trackers.load(Ordering::Relaxed),
            cosmetic_filter: self.cosmetic_filter.load(Ordering::Relaxed),
            block_cookie_banners: self.block_cookie_banners.load(Ordering::Relaxed),
            strip_tracking_params: self.strip_tracking_params.load(Ordering::Relaxed),
            strict_privacy: self.strict_privacy.load(Ordering::Relaxed),
        }
    }

    pub fn set_feature(&self, feature: ShieldFeature, value: bool) {
        self.feature_atomic(feature).store(value, Ordering::Relaxed);
    }

    pub fn toggle_feature(&self, feature: ShieldFeature) -> bool {
        !self.feature_atomic(feature).fetch_xor(true, Ordering::Relaxed)
    }

    pub fn is_feature_enabled(&self, feature: ShieldFeature) -> bool {
        self.is_enabled() && self.feature_atomic(feature).load(Ordering::Relaxed)
    }

    fn feature_atomic(&self, feature: ShieldFeature) -> &AtomicBool {
        match feature {
            ShieldFeature::BlockAds => &self.block_ads,
            ShieldFeature::BlockTrackers => &self.block_trackers,
            ShieldFeature::CosmeticFilter => &self.cosmetic_filter,
            ShieldFeature::BlockCookieBanners => &self.block_cookie_banners,
            ShieldFeature::StripTrackingParams => &self.strip_tracking_params,
            ShieldFeature::StrictPrivacy => &self.strict_privacy,
        }
    }

    pub fn total_blocked(&self) -> u64 {
        self.total_blocked.load(Ordering::Relaxed)
    }

    pub fn rule_count(&self) -> usize {
        let custom = self.custom_rules.read().map(|r| r.len()).unwrap_or(0);
        self.ad_domains.len()
            + self.tracker_domains.len()
            + AD_URL_PATTERNS.len()
            + TRACKER_URL_PATTERNS.len()
            + TRACKING_QUERY_PARAMS.len()
            + custom
    }

    pub fn record_block(&self) -> u64 {
        self.total_blocked.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn load_allowlist(&self, hosts: Vec<String>) {
        if let Ok(mut guard) = self.allowlist.write() {
            guard.clear();
            for h in hosts {
                let norm = normalize_host(&h);
                if !norm.is_empty() {
                    guard.insert(norm);
                }
            }
        }
    }

    pub fn set_host_allowed(&self, host: &str, allowed: bool) {
        let norm = normalize_host(host);
        if norm.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.allowlist.write() {
            if allowed {
                guard.insert(norm);
            } else {
                guard.remove(&norm);
            }
        }
    }

    pub fn is_host_allowed(&self, host: &str) -> bool {
        let norm = normalize_host(host);
        if norm.is_empty() {
            return false;
        }
        self.allowlist
            .read()
            .map(|g| g.contains(&norm))
            .unwrap_or(false)
    }

    pub fn load_custom_rules(&self, rules: Vec<String>) {
        if let Ok(mut guard) = self.custom_rules.write() {
            guard.clear();
            for r in rules {
                let norm = normalize_host(&r);
                if !norm.is_empty() && norm.contains('.') {
                    guard.insert(norm);
                }
            }
        }
    }

    pub fn add_custom_rule(&self, domain: &str) {
        let norm = normalize_host(domain);
        if !norm.is_empty()
            && norm.contains('.')
            && let Ok(mut guard) = self.custom_rules.write()
        {
            guard.insert(norm);
        }
    }

    pub fn remove_custom_rule(&self, domain: &str) {
        let norm = normalize_host(domain);
        if let Ok(mut guard) = self.custom_rules.write() {
            guard.remove(&norm);
        }
    }

    /// Evaluates a sub-resource request taking into account global state,
    /// per-site allowlist, ad/tracker domain layers, URL path patterns, and custom rules.
    pub fn should_block_request(&self, page_url: &str, request_url: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }
        if let Some(page_host) = extract_host_slice(page_url)
            && self.is_host_allowed(page_host)
        {
            return false;
        }
        self.should_block_url(request_url)
    }

    /// Checks whether a network request URL matches an enabled ad/tracker domain,
    /// custom user rule, or high-confidence ad/tracker URL pattern.
    pub fn should_block_url(&self, raw_url: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }

        let ads_on = self.block_ads.load(Ordering::Relaxed);
        let trackers_on = self.block_trackers.load(Ordering::Relaxed);

        let Some(host) = extract_host_slice(raw_url) else {
            return false;
        };

        if host.is_empty() || host.len() > 255 {
            return false;
        }

        let mut buf = [0u8; 255];
        let bytes = host.as_bytes();
        for (dst, &src) in buf.iter_mut().zip(bytes.iter()) {
            *dst = src.to_ascii_lowercase();
        }
        let Ok(lower_host) = std::str::from_utf8(&buf[..bytes.len()]) else {
            return false;
        };

        let custom_guard = self.custom_rules.read().ok();
        let has_custom = custom_guard.as_ref().is_some_and(|g| !g.is_empty());

        let mut candidate = lower_host.trim_end_matches('.');
        loop {
            if ads_on && self.ad_domains.contains(candidate) {
                return true;
            }
            if trackers_on && self.tracker_domains.contains(candidate) {
                return true;
            }
            if has_custom
                && let Some(ref g) = custom_guard
                && g.contains(candidate)
            {
                return true;
            }
            match candidate.find('.') {
                Some(dot_idx) => {
                    candidate = &candidate[dot_idx + 1..];
                    if !candidate.contains('.') {
                        break;
                    }
                }
                None => break,
            }
        }

        // Evaluate high-confidence path patterns (only on path+query, never domain text)
        if (ads_on || trackers_on)
            && let Some(after_scheme) = raw_url.split_once("://").map(|(_, r)| r)
            && let Some(slash_idx) = after_scheme.find('/')
        {
            let path_and_query = after_scheme[slash_idx..].to_ascii_lowercase();
            if ads_on
                && AD_URL_PATTERNS
                    .iter()
                    .any(|pat| path_and_query.contains(pat))
            {
                return true;
            }
            if trackers_on
                && TRACKER_URL_PATTERNS
                    .iter()
                    .any(|pat| path_and_query.contains(pat))
            {
                return true;
            }
        }

        false
    }

    /// Strips known tracking query parameters (`utm_*`, `fbclid`, `gclid`, etc.) from a URL.
    /// Returns `Some(cleaned_url)` only if one or more tracking parameters were removed.
    pub fn clean_tracking_url(&self, raw_url: &str) -> Option<String> {
        if !self.is_feature_enabled(ShieldFeature::StripTrackingParams) {
            return None;
        }
        if !raw_url.contains('?') {
            return None;
        }
        let mut parsed = Url::parse(raw_url).ok()?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }
        if let Some(host) = parsed.host_str()
            && (self.is_host_allowed(host) || is_auth_navigation_url(host, parsed.path()))
        {
            return None;
        }

        let mut removed = false;
        let kept: Vec<(String, String)> = parsed
            .query_pairs()
            .filter_map(|(k, v)| {
                let lower = k.to_ascii_lowercase();
                if lower.starts_with("utm_") || TRACKING_QUERY_PARAMS.contains(&lower.as_str()) {
                    removed = true;
                    None
                } else {
                    Some((k.into_owned(), v.into_owned()))
                }
            })
            .collect();

        if !removed {
            return None;
        }

        if kept.is_empty() {
            parsed.set_query(None);
        } else {
            let mut serializer = parsed.query_pairs_mut();
            serializer.clear();
            for (k, v) in kept {
                serializer.append_pair(&k, &v);
            }
        }

        Some(parsed.into())
    }

    /// Generates the lightweight document-creation script enforcing Cosmetic Filtering,
    /// Cookie/LGPD banner removal, Global Privacy Control, and Anti-Fingerprinting.
    pub fn build_document_script(&self) -> String {
        let s = self.settings();
        if !s.enabled
            || (!s.cosmetic_filter && !s.block_cookie_banners && !s.strict_privacy)
        {
            return String::new();
        }

        let allowlist_json = self
            .allowlist
            .read()
            .map(|guard| {
                let items: Vec<String> = guard
                    .iter()
                    .map(|h| format!("\"{}\"", h.replace(['\\', '"'], "")))
                    .collect();
                format!("[{}]", items.join(","))
            })
            .unwrap_or_else(|_| "[]".to_string());

        let mut script = format!(
            "(function(){{try{{const _h=(location.hostname||'').toLowerCase().replace(/^www\\./,'');const _al={allowlist_json};if(_al.indexOf(_h)!==-1)return;"
        );

        // 1. Global Privacy Control + Anti-Fingerprinting
        if s.strict_privacy {
            script.push_str(concat!(
                "try{Object.defineProperty(navigator,'globalPrivacyControl',{get:()=>true,configurable:true});",
                "Object.defineProperty(navigator,'doNotTrack',{get:()=>'1',configurable:true});",
                "if('browsingTopics' in document){Object.defineProperty(document,'browsingTopics',{value:()=>Promise.resolve([]),configurable:true});}}catch(_){}",
                "const _authFpHosts=['accounts.google.com','x.com','twitter.com','appleid.apple.com','login.microsoftonline.com','login.live.com','arkoselabs.com','challenges.cloudflare.com','hcaptcha.com','recaptcha.net'];",
                "const _skipFp=_authFpHosts.some(d=>_h===d||_h.endsWith('.'+d));",
                "if(!_skipFp){",
                "try{if('getBattery' in navigator){Object.defineProperty(navigator,'getBattery',{value:()=>Promise.reject(new Error('blocked')),configurable:true});}",
                "Object.defineProperty(navigator,'hardwareConcurrency',{get:()=>4,configurable:true});",
                "if('deviceMemory' in navigator){Object.defineProperty(navigator,'deviceMemory',{get:()=>4,configurable:true});}}catch(_){}",
                "try{const _seed=(Math.random()*7+1)|0;",
                "const _origGetImageData=CanvasRenderingContext2D.prototype.getImageData;",
                "CanvasRenderingContext2D.prototype.getImageData=function(x,y,w,h){const d=_origGetImageData.call(this,x,y,w,h);if(d&&d.data&&d.data.length>4){d.data[0]=(d.data[0]^(_seed&1));}return d;};",
                "const _origToDataURL=HTMLCanvasElement.prototype.toDataURL;",
                "HTMLCanvasElement.prototype.toDataURL=function(){try{const c=this.getContext('2d');if(c&&this.width>0&&this.height>0&&this.width<=512){const px=c.getImageData(0,0,1,1);px.data[0]=px.data[0]^(_seed&1);c.putImageData(px,0,0);}}catch(_){}return _origToDataURL.apply(this,arguments);};}catch(_){}",
                "}",
            ));
        }

        // 2. Cosmetic Ad Container Hiding + Cookie/LGPD Banner Removal
        if s.cosmetic_filter || s.block_cookie_banners {
            let mut selectors = Vec::new();
            if s.cosmetic_filter {
                selectors.extend([
                    "ins.adsbygoogle",
                    ".adsbygoogle",
                    "[id^='google_ads_iframe']",
                    "[id^='div-gpt-ad']",
                    "iframe[src*='doubleclick.net']",
                    "iframe[src*='googlesyndication.com']",
                    "iframe[src*='taboola.com']",
                    "iframe[src*='outbrain.com']",
                    ".taboola",
                    "[id^='taboola-']",
                    ".OUTBRAIN",
                    ".outbrain",
                    "[data-ad-slot]",
                    "[data-testid='ad-slot']",
                    ".ad-banner",
                    ".ad-container",
                    ".ad-wrapper",
                    ".sponsored-content",
                    ".mgid",
                    ".teads-inread",
                    ".publicidade-banner",
                    "[aria-label='Publicidade']",
                    "[aria-label='Advertisement']",
                ]);
            }
            if s.block_cookie_banners {
                selectors.extend([
                    "#onetrust-consent-sdk",
                    "#CybotCookiebotDialog",
                    "#CybotCookiebotDialogBodyUnderlay",
                    ".fc-consent-root",
                    ".qc-cmp2-container",
                    "#didomi-host",
                    ".osano-cm-window",
                    "[id*='cookie-banner']",
                    "[id*='cookie-consent']",
                    "[class*='cookie-banner']",
                    "[class*='cookie-consent']",
                    "[class*='lgpd-banner']",
                    "[id*='lgpd-banner']",
                ]);
            }
            let css = format!("{}{{display:none !important;visibility:hidden !important;}}", selectors.join(","));
            let unlock_scroll = if s.block_cookie_banners {
                "if(document.body&&getComputedStyle(document.body).overflow==='hidden'&&document.querySelector('#onetrust-consent-sdk,.fc-consent-root,.qc-cmp2-container,#CybotCookiebotDialog')){document.body.style.setProperty('overflow','auto','important');document.documentElement.style.setProperty('overflow','auto','important');}"
            } else {
                ""
            };
            script.push_str(&format!(
                "const _inject=()=>{{if(document.getElementById('__ferrum_shield_css'))return;const st=document.createElement('style');st.id='__ferrum_shield_css';st.textContent=\"{css}\";(document.head||document.documentElement).appendChild(st);{unlock_scroll}}};if(document.readyState==='loading'){{document.addEventListener('DOMContentLoaded',_inject,{{once:true}});}}else{{_inject();}}"
            ));
        }

        script.push_str("}catch(_){}})();");
        script
    }
}

pub fn normalize_host(host: &str) -> String {
    let trimmed = host.trim().trim_end_matches('.').to_ascii_lowercase();
    trimmed.strip_prefix("www.").unwrap_or(&trimmed).to_string()
}

pub fn extract_host_slice(raw_url: &str) -> Option<&str> {
    let rest = raw_url.split_once("://").map(|(_, r)| r)?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let host_port = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    if host_port.starts_with('[') {
        return None;
    }
    let host = host_port.split_once(':').map(|(h, _)| h).unwrap_or(host_port);
    Some(host)
}

pub const AUTH_HOSTS: &[&str] = &[
    "accounts.google.com",
    "appleid.apple.com",
    "login.microsoftonline.com",
    "login.live.com",
];

pub fn is_auth_host(host: &str) -> bool {
    let lower_host = host.trim_end_matches('.').to_ascii_lowercase();
    AUTH_HOSTS
        .iter()
        .any(|h| lower_host == *h || lower_host.ends_with(&format!(".{h}")))
}

fn path_has_auth_segment(lower_path: &str) -> bool {
    if lower_path.contains("/i/flow/login") {
        return true;
    }
    lower_path.split('/').any(|seg| {
        matches!(
            seg,
            "oauth" | "oauth2" | "gsi" | "login" | "signin" | "sign-in" | "sso" | "authorize"
        )
    })
}

pub fn is_auth_navigation_url(host: &str, path: &str) -> bool {
    if is_auth_host(host) {
        return true;
    }
    let lower_path = path.to_ascii_lowercase();
    path_has_auth_segment(&lower_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_exact_and_subdomains() {
        let shield = TurboShield::new(true);
        assert!(shield.should_block_url("https://doubleclick.net/pixel.gif"));
        assert!(shield.should_block_url("https://ad.g.doubleclick.net/pcs/view?x=1"));
        assert!(shield.should_block_url("https://WWW.GOOGLE-ANALYTICS.COM/g/collect"));
        assert!(shield.should_block_url("https://static.hotjar.com/c/hotjar-123.js"));
        assert!(shield.should_block_url("https://bn.uol.com.br/banner.js"));
    }

    #[test]
    fn respects_separate_ads_and_trackers_switches() {
        let shield = TurboShield::new(true);
        shield.set_feature(ShieldFeature::BlockAds, false);
        assert!(!shield.should_block_url("https://doubleclick.net/ad.js"));
        assert!(shield.should_block_url("https://static.hotjar.com/c/hotjar-123.js"));

        shield.set_feature(ShieldFeature::BlockAds, true);
        shield.set_feature(ShieldFeature::BlockTrackers, false);
        assert!(shield.should_block_url("https://doubleclick.net/ad.js"));
        assert!(!shield.should_block_url("https://static.hotjar.com/c/hotjar-123.js"));
    }

    #[test]
    fn blocks_url_path_patterns() {
        let shield = TurboShield::new(true);
        assert!(shield.should_block_url("https://cdn.example.com/pagead/show_ads.js"));
        assert!(shield.should_block_url("https://metrics.example.com/fbevents.js"));
    }

    #[test]
    fn allows_legitimate_and_lookalike_suffixes() {
        let shield = TurboShield::new(true);
        assert!(!shield.should_block_url("https://github.com/rust-lang/rust"));
        assert!(!shield.should_block_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(!shield.should_block_url("https://notdoubleclick.net/app.js"));
        assert!(!shield.should_block_url("https://google.com/search?q=doubleclick.net"));
    }

    #[test]
    fn cleans_tracking_params_preserving_functional_query() {
        let shield = TurboShield::new(true);
        let cleaned = shield
            .clean_tracking_url(
                "https://www.youtube.com/watch?v=abc123&utm_source=twitter&fbclid=XYZ999&t=42s",
            )
            .expect("tracking params should be stripped");
        assert_eq!(cleaned, "https://www.youtube.com/watch?v=abc123&t=42s");

        let clean_only = shield
            .clean_tracking_url("https://craftlab-ai.github.io/?utm_campaign=launch&gclid=123")
            .expect("all tracking params should be removed cleanly");
        assert_eq!(clean_only, "https://craftlab-ai.github.io/");

        assert!(
            shield
                .clean_tracking_url("https://www.google.com/search?q=rust+browser")
                .is_none()
        );

        shield.set_feature(ShieldFeature::StripTrackingParams, false);
        assert!(
            shield
                .clean_tracking_url("https://example.com/?fbclid=abc")
                .is_none()
        );
    }

    #[test]
    fn generates_cosmetic_cookie_and_privacy_script() {
        let shield = TurboShield::new(true);
        let js = shield.build_document_script();
        assert!(js.contains("globalPrivacyControl"));
        assert!(js.contains(".adsbygoogle"));
        assert!(js.contains("#onetrust-consent-sdk"));

        shield.set_feature(ShieldFeature::CosmeticFilter, false);
        shield.set_feature(ShieldFeature::BlockCookieBanners, false);
        shield.set_feature(ShieldFeature::StrictPrivacy, false);
        assert!(shield.build_document_script().is_empty());
    }

    #[test]
    fn respects_toggle_allowlist_and_custom_rules() {
        let shield = TurboShield::new(true);
        assert!(shield.should_block_request(
            "https://news.example.com/article",
            "https://clarity.ms/tag/abc"
        ));

        shield.set_host_allowed("news.example.com", true);
        assert!(!shield.should_block_request(
            "https://news.example.com/article",
            "https://clarity.ms/tag/abc"
        ));
        assert!(shield.should_block_request(
            "https://other.org/",
            "https://clarity.ms/tag/abc"
        ));

        assert!(!shield.should_block_url("https://tracker.mycorp.io/ping"));
        shield.add_custom_rule("mycorp.io");
        assert!(shield.should_block_url("https://tracker.mycorp.io/ping"));
        shield.remove_custom_rule("mycorp.io");
        assert!(!shield.should_block_url("https://tracker.mycorp.io/ping"));
    }

    #[test]
    fn preserves_auth_and_oauth_navigation_urls() {
        let shield = TurboShield::new(true);

        assert!(is_auth_host("accounts.google.com"));
        assert!(is_auth_host("sub.login.microsoftonline.com."));
        assert!(!is_auth_host("example.com"));

        // OAuth / login flows must keep all query parameters intact
        assert!(
            shield
                .clean_tracking_url(
                    "https://accounts.google.com/o/oauth2/v2/auth?client_id=1&utm_source=app"
                )
                .is_none()
        );
        assert!(
            shield
                .clean_tracking_url("https://x.com/i/flow/login?utm_medium=web&redirect=1")
                .is_none()
        );
        assert!(
            shield
                .clean_tracking_url("https://github.com/login/oauth/authorize?client_id=abc&fbclid=1")
                .is_none()
        );

        // Regular content mentioning oauth/login in a slug should still be cleaned
        let cleaned = shield
            .clean_tracking_url("https://blog.example.com/posts/oauth-guide?utm_source=newsletter")
            .expect("content slug should still strip tracking params");
        assert_eq!(cleaned, "https://blog.example.com/posts/oauth-guide");
    }

    #[test]
    fn skips_aggressive_fingerprinting_on_auth_and_captcha_hosts() {
        let shield = TurboShield::new(true);
        let js = shield.build_document_script();
        assert!(js.contains("_authFpHosts"));
        assert!(js.contains("accounts.google.com"));
        assert!(js.contains("challenges.cloudflare.com"));
        assert!(js.contains("if(!_skipFp){"));
    }
}

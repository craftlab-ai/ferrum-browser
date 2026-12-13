#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    InProgress,
    Completed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserShortcut {
    NewTab,
    NewPrivateTab,
    CloseTab,
    ReopenClosedTab,
    TogglePinTab,
    ToggleBookmark,
    ToggleSidebar,
    FocusAddressBar,
    FindInPage,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Reload,
    Stop,
    Back,
    Forward,
    NextTab,
    PrevTab,
    SelectTab(usize),
    ToggleDevTools,
    ToggleDevWorkspace,
    ToggleWindowFullscreen,
    ToggleShield,
}

#[derive(Debug, Clone)]
pub enum BrowserEvent {
    NavigationStarting {
        tab_id: TabId,
        url: String,
    },
    NavigationCompleted {
        tab_id: TabId,
        success: bool,
    },
    SourceChanged {
        tab_id: TabId,
        url: String,
    },
    TitleChanged {
        tab_id: TabId,
        title: String,
    },
    HistoryChanged {
        tab_id: TabId,
        can_go_back: bool,
        can_go_forward: bool,
    },
    NewWindowRequested {
        url: String,
        background: bool,
    },
    ShieldBlocked {
        tab_id: TabId,
    },
    TabSuspendChanged {
        tab_id: TabId,
        suspended: bool,
    },
    AudioStateChanged {
        tab_id: TabId,
        playing: bool,
        muted: bool,
    },
    ZoomChanged {
        tab_id: TabId,
        factor: f64,
    },
    DownloadStarted {
        id: u64,
        file_name: String,
        path: String,
        total_bytes: u64,
    },
    DownloadProgress {
        id: u64,
        received_bytes: u64,
        total_bytes: u64,
    },
    DownloadStateChanged {
        id: u64,
        status: DownloadStatus,
    },
    Accelerator(BrowserShortcut),
    AgentReply {
        request_id: u64,
        result: Result<AgentReplyPayload, String>,
    },
    TerminalFinished {
        command: String,
        output: String,
        exit_code: i32,
    },
    WebConsoleMessage {
        tab_id: TabId,
        level: String,
        text: String,
    },
    WebPageSnapshot {
        tab_id: TabId,
        summary: String,
    },
}

#[derive(Debug, Clone)]
pub struct AgentReplyPayload {
    pub text: String,
    pub agy_conversation_id: Option<String>,
    pub meta: String,
}

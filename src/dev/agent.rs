use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use url::Url;
use winit::event_loop::EventLoopProxy;

use crate::events::{AgentReplyPayload, BrowserEvent};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(target_os = "windows")]
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
#[cfg(target_os = "windows")]
use windows_core::{HSTRING, PCWSTR, w};

pub const ANTIGRAVITY_MODEL_PRESETS: &[(&str, &str)] = &[
    ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
    ("gemini-4-neon-high", "Gemini 4 Neon (High)"),
    ("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)"),
    ("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiProvider {
    #[default]
    Antigravity,
    Gemini,
    Ollama,
    OpenAiCompat,
}

impl AiProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Antigravity => "antigravity",
            Self::Gemini => "gemini",
            Self::Ollama => "ollama",
            Self::OpenAiCompat => "openai",
        }
    }

    pub fn from_setting(val: &str) -> Self {
        match val {
            "gemini" => Self::Gemini,
            "ollama" => Self::Ollama,
            "openai" => Self::OpenAiCompat,
            _ => Self::Antigravity,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity",
            Self::Gemini => "Gemini API",
            Self::Ollama => "Ollama Local",
            Self::OpenAiCompat => "OpenAI / OpenRouter",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Antigravity => "gemini-4-hydrogen-medium",
            Self::Gemini => "gemini-2.5-flash",
            Self::Ollama => "qwen2.5-coder:7b",
            Self::OpenAiCompat => "gpt-4o-mini",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Antigravity => "cli://agy",
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::Ollama => "http://127.0.0.1:11434",
            Self::OpenAiCompat => "https://api.openai.com/v1",
        }
    }

    pub fn requires_api_key(self) -> bool {
        matches!(self, Self::Gemini | Self::OpenAiCompat)
    }

    pub fn uses_http_endpoint(self) -> bool {
        !matches!(self, Self::Antigravity)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentExecMode {
    #[default]
    Auto,
    Plan,
    AcceptEdits,
}

impl AgentExecMode {
    pub fn as_cli_flag(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Plan => "plan",
            Self::AcceptEdits => "accept-edits",
        }
    }

    pub fn from_setting(val: &str) -> Self {
        match val {
            "plan" => Self::Plan,
            "accept-edits" => Self::AcceptEdits,
            _ => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Turbo",
            Self::Plan => "Plan",
            Self::AcceptEdits => "Edits",
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Auto => Self::Plan,
            Self::Plan => Self::AcceptEdits,
            Self::AcceptEdits => Self::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiConfig {
    pub provider: AiProvider,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    pub exec_mode: AgentExecMode,
    pub auto_page_context: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        let provider = AiProvider::default();
        Self {
            provider,
            model: provider.default_model().to_string(),
            api_key: String::new(),
            base_url: provider.default_base_url().to_string(),
            exec_mode: AgentExecMode::Auto,
            auto_page_context: true,
        }
    }
}

pub fn pretty_model_label(model: &str) -> String {
    for &(id, label) in ANTIGRAVITY_MODEL_PRESETS {
        if id.eq_ignore_ascii_case(model.trim()) {
            return label.to_string();
        }
    }
    if model.trim().is_empty() {
        "Gemini 4 Hydrogen (Medium)".to_string()
    } else {
        model.trim().to_string()
    }
}

pub fn cycle_antigravity_model(current: &str) -> String {
    let idx = ANTIGRAVITY_MODEL_PRESETS
        .iter()
        .position(|(id, _)| id.eq_ignore_ascii_case(current.trim()))
        .map(|i| (i + 1) % ANTIGRAVITY_MODEL_PRESETS.len())
        .unwrap_or(0);
    ANTIGRAVITY_MODEL_PRESETS[idx].0.to_string()
}

/// Locates the official Google Antigravity CLI (`agy`) binary if installed on the system.
pub fn find_agy_binary() -> Option<PathBuf> {
    if let Some(local_app) = dirs::data_local_dir() {
        let direct = local_app.join("agy").join("bin").join("agy.exe");
        if direct.is_file() {
            return Some(direct);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        let exe_name = if cfg!(target_os = "windows") {
            "agy.exe"
        } else {
            "agy"
        };
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Opens an interactive terminal running `agy` so the user can sign in with their Antigravity account.
pub fn open_antigravity_login_terminal() {
    #[cfg(target_os = "windows")]
    {
        let bin = find_agy_binary()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "agy".to_string());
        let _ = Command::new("cmd")
            .args(["/C", "start", "powershell", "-NoExit", "-Command", &bin])
            .spawn();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
    System,
}

impl ChatRole {
    pub fn from_str(val: &str) -> Self {
        match val {
            "user" => Self::User,
            "assistant" => Self::Assistant,
            _ => Self::System,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentAction {
    RunCommand(String),
    WriteFile { path: String, content: String },
    OpenUrl(String),
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
    pub meta: String,
    pub actions: Vec<AgentAction>,
}

impl ChatMessage {
    pub fn user(text: String) -> Self {
        Self {
            role: ChatRole::User,
            text,
            meta: String::new(),
            actions: Vec::new(),
        }
    }

    pub fn assistant(text: String, meta: String) -> Self {
        let actions = parse_agent_actions(&text);
        Self {
            role: ChatRole::Assistant,
            text,
            meta,
            actions,
        }
    }

    pub fn system(text: String) -> Self {
        Self {
            role: ChatRole::System,
            text,
            meta: String::new(),
            actions: Vec::new(),
        }
    }
}

const SYSTEM_PROMPT: &str = concat!(
    "Você é o Agente de Engenharia do Ferrum Kit Dev, um workspace agêntico integrado ao navegador Ferrum. ",
    "Responda sempre em português claro, direto e técnico.\n",
    "Quando sugerir ações executáveis pelo usuário em 1 clique, use blocos cercados:\n",
    "- Comando no terminal do projeto:\n```run\ncomando\n```\n",
    "- Criar ou atualizar arquivo no workspace:\n```file:caminho/arquivo.ext\nconteúdo\n```\n",
    "- Abrir URL/localhost no navegador:\n```open\nhttp://localhost:3000\n```\n"
);

/// Parses structured executable action blocks (`run`, `file:<path>`, `open`) from an AI reply.
pub fn parse_agent_actions(markdown: &str) -> Vec<AgentAction> {
    let mut actions = Vec::new();
    let mut lines = markdown.lines();

    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let Some(fence_tag) = trimmed.strip_prefix("```") else {
            continue;
        };
        let tag = fence_tag.trim();
        if tag.is_empty() {
            continue;
        }

        let mut body = Vec::new();
        for inner in lines.by_ref() {
            if inner.trim() == "```" {
                break;
            }
            body.push(inner);
        }
        let content = body.join("\n");

        if tag.eq_ignore_ascii_case("run")
            || tag.eq_ignore_ascii_case("cmd")
            || tag.eq_ignore_ascii_case("powershell")
            || tag.eq_ignore_ascii_case("bash")
        {
            let cmd = content.trim();
            if !cmd.is_empty() {
                actions.push(AgentAction::RunCommand(cmd.to_string()));
            }
        } else if let Some(raw_path) = tag.strip_prefix("file:") {
            let path = raw_path.trim();
            if !path.is_empty() {
                actions.push(AgentAction::WriteFile {
                    path: path.to_string(),
                    content,
                });
            }
        } else if tag.eq_ignore_ascii_case("open")
            && let Some(first_url) = content.lines().map(str::trim).find(|l| !l.is_empty())
        {
            actions.push(AgentAction::OpenUrl(first_url.to_string()));
        }
    }

    actions
}

pub struct AgentRequestParams {
    pub request_id: u64,
    pub config: AiConfig,
    pub workspace_dir: String,
    pub agy_conversation_id: Option<String>,
    pub history: Vec<ChatMessage>,
    pub latest_user_prompt: String,
    pub context_block: String,
}

/// Spawns a background request to Antigravity CLI or HTTP provider and posts `BrowserEvent::AgentReply`.
pub fn spawn_agent_request(params: AgentRequestParams, proxy: EventLoopProxy<BrowserEvent>) {
    std::thread::spawn(move || {
        let result = match params.config.provider {
            AiProvider::Antigravity => execute_antigravity_cli(
                &params.config,
                &params.workspace_dir,
                params.agy_conversation_id.as_deref(),
                &params.latest_user_prompt,
                &params.context_block,
            ),
            _ => execute_http_agent_call(&params.config, &params.history, &params.context_block),
        };
        let _ = proxy.send_event(BrowserEvent::AgentReply {
            request_id: params.request_id,
            result,
        });
    });
}

fn execute_antigravity_cli(
    config: &AiConfig,
    workspace_dir: &str,
    agy_conversation_id: Option<&str>,
    user_prompt: &str,
    context_block: &str,
) -> Result<AgentReplyPayload, String> {
    let Some(bin) = find_agy_binary() else {
        return Err(
            "Antigravity CLI (agy) não encontrado. Instale o Antigravity CLI ou escolha Gemini API / Ollama em ferrum://settings."
                .to_string(),
        );
    };

    let full_prompt = if context_block.trim().is_empty() {
        user_prompt.to_string()
    } else {
        format!(
            "[Contexto do Ferrum Browser]\n{}\n\n[Pedido do usuário]\n{}",
            context_block.trim(),
            user_prompt.trim()
        )
    };

    let mut cmd = Command::new(&bin);
    cmd.arg("--print")
        .arg(&full_prompt)
        .arg("--output-format")
        .arg("json")
        .arg("--disable-slash-commands")
        .arg("--mode")
        .arg(config.exec_mode.as_cli_flag());

    let model = config.model.trim();
    if !model.is_empty() {
        cmd.arg("--model").arg(model);
    }

    if let Some(conv_id) = agy_conversation_id
        && !conv_id.trim().is_empty()
    {
        cmd.arg("--conversation").arg(conv_id.trim());
    }

    let ws = workspace_dir.trim();
    if !ws.is_empty() && Path::new(ws).is_dir() {
        cmd.current_dir(ws);
        cmd.arg("--add-dir").arg(ws);
    }

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Falha ao iniciar Antigravity CLI (`agy`): {e}"))?;

    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();

    if !out.status.success() {
        let msg = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else if !stdout.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            format!("agy encerrou com código {:?}", out.status.code())
        };
        return Err(format!(
            "Antigravity CLI retornou erro (verifique se está logado em `agy`): {msg}"
        ));
    }

    extract_antigravity_json(&stdout, model)
}

pub fn extract_antigravity_json(raw_stdout: &str, model: &str) -> Result<AgentReplyPayload, String> {
    let trimmed = raw_stdout.trim();
    let json_slice = trimmed
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .unwrap_or(trimmed);

    let val: Value = serde_json::from_str(json_slice).map_err(|_| {
        if !trimmed.is_empty() {
            return format!("Saída não-JSON do Antigravity: {}", trimmed.chars().take(240).collect::<String>());
        }
        "Antigravity CLI retornou resposta vazia.".to_string()
    })?;

    let conv_id = val
        .get("conversation_id")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let response = val
        .get("response")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    if response.is_empty() {
        let err_field = val
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Antigravity não retornou texto na resposta.");
        return Err(err_field.to_string());
    }

    let dur = val
        .get("duration_seconds")
        .and_then(Value::as_f64)
        .map(|s| format!("{s:.1}s · "))
        .unwrap_or_default();
    let meta = format!("{dur}Antigravity · {}", pretty_model_label(model));

    Ok(AgentReplyPayload {
        text: response,
        agy_conversation_id: conv_id,
        meta,
    })
}

fn execute_http_agent_call(
    config: &AiConfig,
    history: &[ChatMessage],
    context_block: &str,
) -> Result<AgentReplyPayload, String> {
    if config.provider.requires_api_key() && config.api_key.trim().is_empty() {
        return Err(format!(
            "Chave de API não configurada para {}. Abra ferrum://settings → 04 / KIT DEV (ou use Antigravity Assinatura sem API key).",
            config.provider.label()
        ));
    }

    let model = if config.model.trim().is_empty() {
        config.provider.default_model()
    } else {
        config.model.trim()
    };
    let base = if config.base_url.trim().is_empty() {
        config.provider.default_base_url()
    } else {
        config.base_url.trim().trim_end_matches('/')
    };

    let full_system = if context_block.trim().is_empty() {
        SYSTEM_PROMPT.to_string()
    } else {
        format!("{SYSTEM_PROMPT}\n\n[CONTEXTO ATUAL DO WORKSPACE]\n{context_block}")
    };

    let (endpoint, headers, payload) = match config.provider {
        AiProvider::Antigravity => unreachable!(),
        AiProvider::Gemini => {
            let url = format!("{base}/v1beta/models/{model}:generateContent");
            let mut contents = Vec::new();
            for msg in history.iter().filter(|m| m.role != ChatRole::System) {
                let role = match msg.role {
                    ChatRole::User => "user",
                    ChatRole::Assistant => "model",
                    ChatRole::System => continue,
                };
                contents.push(json!({
                    "role": role,
                    "parts": [{ "text": msg.text }]
                }));
            }
            let body = json!({
                "system_instruction": { "parts": [{ "text": full_system }] },
                "contents": contents
            });
            let hdrs = vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("x-goog-api-key".to_string(), config.api_key.trim().to_string()),
            ];
            (url, hdrs, body)
        }
        AiProvider::Ollama => {
            let url = format!("{base}/api/chat");
            let mut messages = vec![json!({ "role": "system", "content": full_system })];
            for msg in history.iter().filter(|m| m.role != ChatRole::System) {
                let role = match msg.role {
                    ChatRole::User => "user",
                    ChatRole::Assistant => "assistant",
                    ChatRole::System => continue,
                };
                messages.push(json!({ "role": role, "content": msg.text }));
            }
            let body = json!({
                "model": model,
                "messages": messages,
                "stream": false
            });
            let hdrs = vec![("Content-Type".to_string(), "application/json".to_string())];
            (url, hdrs, body)
        }
        AiProvider::OpenAiCompat => {
            let url = if base.ends_with("/chat/completions") {
                base.to_string()
            } else {
                format!("{base}/chat/completions")
            };
            let mut messages = vec![json!({ "role": "system", "content": full_system })];
            for msg in history.iter().filter(|m| m.role != ChatRole::System) {
                let role = match msg.role {
                    ChatRole::User => "user",
                    ChatRole::Assistant => "assistant",
                    ChatRole::System => continue,
                };
                messages.push(json!({ "role": role, "content": msg.text }));
            }
            let body = json!({
                "model": model,
                "messages": messages
            });
            let hdrs = vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                (
                    "Authorization".to_string(),
                    format!("Bearer {}", config.api_key.trim()),
                ),
            ];
            (url, hdrs, body)
        }
    };

    let body_bytes =
        serde_json::to_vec(&payload).map_err(|e| format!("Falha ao serializar JSON: {e}"))?;
    let (status, resp_body) = http_post_json(&endpoint, &headers, &body_bytes)?;

    if !(200..300).contains(&status) {
        let preview: String = resp_body.chars().take(360).collect();
        return Err(format!("Erro HTTP {status}: {preview}"));
    }

    let text = extract_reply_text(config.provider, &resp_body)?;
    Ok(AgentReplyPayload {
        text,
        agy_conversation_id: None,
        meta: format!("{} · {model}", config.provider.label()),
    })
}

pub fn extract_reply_text(provider: AiProvider, raw_json: &str) -> Result<String, String> {
    let val: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Resposta JSON inválida: {e}"))?;

    let text = match provider {
        AiProvider::Antigravity => val
            .get("response")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        AiProvider::Gemini => val
            .pointer("/candidates/0/content/parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n")
            }),
        AiProvider::Ollama => val
            .pointer("/message/content")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        AiProvider::OpenAiCompat => val
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(ToString::to_string),
    };

    match text {
        Some(t) if !t.trim().is_empty() => Ok(t),
        _ => Err("Modelo retornou resposta vazia.".to_string()),
    }
}

#[cfg(target_os = "windows")]
struct WinHttpHandle(*mut core::ffi::c_void);

#[cfg(target_os = "windows")]
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn http_post_json(
    endpoint: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<(u32, String), String> {
    let parsed = Url::parse(endpoint).map_err(|e| format!("URL de API inválida: {e}"))?;
    let is_https = parsed.scheme().eq_ignore_ascii_case("https");
    let host = parsed
        .host_str()
        .ok_or_else(|| "URL da API sem host.".to_string())?;
    let port = parsed
        .port_or_known_default()
        .ok_or_else(|| "Porta inválida na URL da API.".to_string())?;
    let mut path_and_query = parsed.path().to_string();
    if path_and_query.is_empty() {
        path_and_query.push('/');
    }
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    unsafe {
        let session = WinHttpHandle(WinHttpOpen(
            w!("FerrumKitDev/0.5"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err("Falha ao abrir sessão WinHTTP.".to_string());
        }

        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 90_000);

        let h_host = HSTRING::from(host);
        let connect = WinHttpHandle(WinHttpConnect(session.0, &h_host, port, 0));
        if connect.0.is_null() {
            return Err(format!(
                "Não foi possível conectar a {host}:{port}. Verifique a rede ou servidor local."
            ));
        }

        let h_path = HSTRING::from(path_and_query);
        let flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpHandle(WinHttpOpenRequest(
            connect.0,
            w!("POST"),
            &h_path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0.is_null() {
            return Err("Falha ao criar requisição HTTP.".to_string());
        }

        if !headers.is_empty() {
            let mut joined = String::new();
            for (k, v) in headers {
                joined.push_str(k);
                joined.push_str(": ");
                joined.push_str(v);
                joined.push_str("\r\n");
            }
            let wide: Vec<u16> = joined.encode_utf16().collect();
            let _ = WinHttpAddRequestHeaders(
                request.0,
                &wide,
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            );
        }

        let body_len = u32::try_from(body.len()).map_err(|_| "Payload muito grande.".to_string())?;
        WinHttpSendRequest(
            request.0,
            None,
            Some(body.as_ptr().cast()),
            body_len,
            body_len,
            0,
        )
        .map_err(|e| format!("Falha ao enviar requisição à IA: {e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("Sem resposta do servidor de IA: {e}"))?;

        let mut status_code: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        let mut index = 0u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status_code).cast()),
            &mut status_size,
            &mut index,
        );

        let mut response_bytes = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(request.0, &mut avail).is_err() || avail == 0 {
                break;
            }
            let mut chunk = vec![0u8; avail as usize];
            let mut read = 0u32;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                avail,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            response_bytes.extend_from_slice(&chunk[..read as usize]);
        }

        let text = String::from_utf8_lossy(&response_bytes).into_owned();
        Ok((status_code, text))
    }
}

#[cfg(not(target_os = "windows"))]
fn http_post_json(
    _endpoint: &str,
    _headers: &[(String, String)],
    _body: &[u8],
) -> Result<(u32, String), String> {
    Err("WinHTTP disponível apenas no Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agent_run_file_and_open_actions() {
        let reply = concat!(
            "Vou criar o arquivo e rodar o servidor.\n",
            "```file:src/demo.js\n",
            "console.log('ok');\n",
            "```\n",
            "```run\n",
            "npm run dev\n",
            "```\n",
            "```open\n",
            "http://localhost:5173\n",
            "```\n"
        );
        let actions = parse_agent_actions(reply);
        assert_eq!(actions.len(), 3);
        assert_eq!(
            actions[0],
            AgentAction::WriteFile {
                path: "src/demo.js".to_string(),
                content: "console.log('ok');".to_string()
            }
        );
        assert_eq!(actions[1], AgentAction::RunCommand("npm run dev".to_string()));
        assert_eq!(
            actions[2],
            AgentAction::OpenUrl("http://localhost:5173".to_string())
        );
    }

    #[test]
    fn parses_antigravity_cli_json_and_http_providers() {
        let agy_raw = r#"{"conversation_id":"abc-123","status":"SUCCESS","response":"Pronto!\n","duration_seconds":4.2}"#;
        let parsed = extract_antigravity_json(agy_raw, "gemini-4-hydrogen-medium").unwrap();
        assert_eq!(parsed.text, "Pronto!");
        assert_eq!(parsed.agy_conversation_id.as_deref(), Some("abc-123"));
        assert!(parsed.meta.contains("Antigravity"));

        let gemini = r#"{"candidates":[{"content":{"parts":[{"text":"Olá Gemini"}]}}]}"#;
        assert_eq!(
            extract_reply_text(AiProvider::Gemini, gemini).unwrap(),
            "Olá Gemini"
        );

        let ollama = r#"{"message":{"role":"assistant","content":"Olá Ollama"}}"#;
        assert_eq!(
            extract_reply_text(AiProvider::Ollama, ollama).unwrap(),
            "Olá Ollama"
        );

        let openai = r#"{"choices":[{"message":{"content":"Olá OpenAI"}}]}"#;
        assert_eq!(
            extract_reply_text(AiProvider::OpenAiCompat, openai).unwrap(),
            "Olá OpenAI"
        );
    }

    #[test]
    fn provider_defaults_to_antigravity_without_api_key() {
        assert_eq!(AiProvider::default(), AiProvider::Antigravity);
        assert!(!AiProvider::Antigravity.requires_api_key());
        assert!(!AiProvider::Ollama.requires_api_key());
        assert!(AiProvider::Gemini.requires_api_key());
    }
}

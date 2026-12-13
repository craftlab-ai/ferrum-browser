use std::path::Path;
use std::process::Command;

use winit::event_loop::EventLoopProxy;

use crate::events::BrowserEvent;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Runs a shell command asynchronously in the project workspace without blocking the UI thread
/// or flashing a console window, streaming the finished output back via `BrowserEvent`.
pub fn spawn_terminal_command(
    workspace_dir: String,
    command: String,
    proxy: EventLoopProxy<BrowserEvent>,
) {
    std::thread::spawn(move || {
        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &command]);
            #[cfg(target_os = "windows")]
            c.creation_flags(CREATE_NO_WINDOW);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", &command]);
            c
        };

        if !workspace_dir.trim().is_empty() && Path::new(workspace_dir.trim()).is_dir() {
            cmd.current_dir(workspace_dir.trim());
        }

        let (output, exit_code) = match cmd.output() {
            Ok(out) => {
                let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
                let stderr = String::from_utf8_lossy(&out.stderr);
                if !stderr.trim().is_empty() {
                    if !combined.is_empty() && !combined.ends_with('\n') {
                        combined.push('\n');
                    }
                    combined.push_str(&stderr);
                }
                if combined.trim().is_empty() {
                    combined = "(sem saída)".to_string();
                }
                const MAX_OUT: usize = 24_000;
                if combined.len() > MAX_OUT {
                    let mut cut = MAX_OUT;
                    while !combined.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    combined.truncate(cut);
                    combined.push_str("\n... [saída truncada]");
                }
                (combined, out.status.code().unwrap_or(-1))
            }
            Err(err) => (format!("Falha ao executar comando: {err}"), -1),
        };

        let _ = proxy.send_event(BrowserEvent::TerminalFinished {
            command,
            output,
            exit_code,
        });
    });
}

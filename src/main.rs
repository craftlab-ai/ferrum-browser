#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod browser;
mod dev;
mod events;
mod storage;
mod ui;

use winit::event_loop::EventLoop;

use crate::app::{CliStartupOptions, FerrumApp};
use crate::events::BrowserEvent;
use crate::ui::theme::ThemeMode;

fn parse_cli_args() -> CliStartupOptions {
    let mut opts = CliStartupOptions::default();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if arg == "--theme" {
            if let Some(val) = args.next() {
                opts.theme_override = Some(ThemeMode::from_setting(&val.to_ascii_lowercase()));
            }
        } else if let Some(val) = arg.strip_prefix("--theme=") {
            opts.theme_override = Some(ThemeMode::from_setting(&val.to_ascii_lowercase()));
        } else if arg == "--dev" {
            opts.dev_mode_override = Some(true);
            opts.dev_fullscreen_override = Some(false);
        } else if arg == "--dev-full" {
            opts.dev_mode_override = Some(true);
            opts.dev_fullscreen_override = Some(true);
        } else if arg == "--workspace" {
            if let Some(dir) = args.next() {
                opts.workspace_override = Some(dir);
            }
        } else if arg == "--provider" {
            if let Some(prov) = args.next() {
                opts.provider_override = Some(crate::dev::agent::AiProvider::from_setting(
                    &prov.to_ascii_lowercase(),
                ));
            }
        } else {
            opts.startup_urls.push(arg);
        }
    }

    opts
}

fn main() {
    let event_loop = EventLoop::<BrowserEvent>::with_user_event()
        .build()
        .expect("Falha ao inicializar EventLoop nativo");

    let cli = parse_cli_args();
    let proxy = event_loop.create_proxy();
    let mut app = FerrumApp::new(proxy, cli);

    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("Erro no loop principal do Ferrum Browser: {err}");
    }
}

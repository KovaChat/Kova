#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_family = "wasm"))]
mod autostart;
mod avatar;
mod block_lists;
mod call;
mod chat;
mod controller;
mod emoji;
mod errors;
mod files;
mod gifs;
#[cfg(target_os = "linux")]
mod gpu;
mod icons;
mod input;
#[cfg(not(target_family = "wasm"))]
mod instance;
#[cfg(not(target_family = "wasm"))]
mod log_output;
mod login;
mod logo;
mod media_previews;
mod motion;
mod multimedia;
mod notifications;
mod people;
mod placement;
mod profile;
mod reports;
mod root;
mod server_features;
mod settings;
mod shortcuts;
mod skeleton;
mod snapshot;
mod switcher;
mod theme;
mod toast;
mod transfers;
mod tray;
mod ui;
mod updates;
#[cfg(target_family = "wasm")]
mod web;
mod zoom;

#[cfg(not(target_family = "wasm"))]
use std::process::ExitCode;
use std::rc::Rc;

use gpui::{App, WindowAppearance, actions};
#[cfg(not(target_family = "wasm"))]
use gpui::{KeyBinding, QuitMode};
use kova_core::{Client, Event};
use tokio::sync::mpsc::UnboundedReceiver;

use controller::Controller;
#[cfg(not(target_family = "wasm"))]
use instance::Instance;

const APP_ID: &str = "kova";
const TITLE: &str = "Kova";
#[cfg(not(target_family = "wasm"))]
const BACKGROUND_FLAG: &str = "--background";

actions!(app, [Quit]);

#[cfg(target_family = "wasm")]
fn main() {
    web::main();
}

#[cfg(not(target_family = "wasm"))]
fn main() -> ExitCode {
    log_output::start();
    kova_core::watch_for_crashes();
    let updated = updates::run_hooks();
    let background = std::env::args()
        .skip(1)
        .any(|argument| argument == BACKGROUND_FLAG);
    #[cfg(target_os = "linux")]
    if let Some(error) = gpu::restart_with_choice(&settings::Settings::load()) {
        eprintln!("failed to restart with the chosen gpu, using the default gpu: {error}");
    }
    let (launch, launches) = tokio::sync::mpsc::unbounded_channel();
    let claimed = kova_core::data_directory()
        .map_err(|error| error.to_string())
        .and_then(|directory| {
            instance::claim(&directory, !background, launch.clone())
                .map_err(|error| error.to_string())
        });
    let _guard = match claimed {
        Ok(Instance::First(guard)) => guard,
        Ok(Instance::Running) => return ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("failed to start: {error}");
            return ExitCode::FAILURE;
        }
    };
    if !updated && updates::install_waiting(settings::Settings::load().update_channel, background) {
        return ExitCode::SUCCESS;
    }
    reports::allow(settings::Settings::load().problem_reports == Some(true));
    let (client, events) = match Client::start() {
        Ok(started) => started,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let application = gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(skeleton::Shapes);
    application.on_reopen(move |_| {
        let _ = launch.send(());
    });
    application.run(move |cx: &mut App| open(client, events, launches, !background, cx));
    ExitCode::SUCCESS
}

fn open(
    client: Client,
    events: UnboundedReceiver<Event>,
    launches: UnboundedReceiver<()>,
    show: bool,
    cx: &mut App,
) {
    let client = Rc::new(client);
    cx.set_app_identity(APP_ID, TITLE);
    cx.set_window_appearance(Some(WindowAppearance::Dark));
    if let Err(error) = theme::load_fonts(cx) {
        eprintln!("failed to load the bundled fonts: {error}");
    }
    let settings = settings::Settings::load();
    reports::send_waiting(&client, settings.problem_reports == Some(true));
    client.set_privacy(settings.read_receipts, settings.typing_notices);
    client.set_shows_notifications(settings.notifications);
    kova_core::set_rings(settings.call_sounds);
    kova_core::set_shows_room_changes(settings.show_room_changes);
    client.set_hides_address(settings.hide_address_in_calls, settings.hide_address);
    client.set_call_devices(settings.device_choice());
    settings::install(settings, cx);
    motion::start(cx);
    call::volumes::start(client.clone(), cx);
    cx.set_global(emoji::EmojiStore::new(client.clone()));
    let profiles = profile::ProfileStore::new(client.clone(), cx);
    cx.set_global(profiles);
    settings::bind_keys(cx);
    input::bind_keys(cx);
    login::bind_keys(cx);
    chat::bind_keys(cx);
    call::bind_keys(cx);
    gifs::bind_keys(cx);
    emoji::bind_keys(cx);
    profile::bind_keys(cx);
    switcher::bind_keys(cx);
    // The browser closes its tabs itself.
    #[cfg(not(target_family = "wasm"))]
    cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    updates::start(client.clone(), cx);
    let controller = Controller::start(client, events, launches, cx);
    if show {
        controller.update(cx, Controller::show);
    }
}

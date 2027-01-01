//! Starts Kova in a page. Everything after that is the same app as on the desktop.

use std::borrow::Cow;

use gpui::{App, AsyncApp, ExternalPaths, FileDropEvent, PlatformInput, Window, point};
use kova_platform::{
    fs,
    page::{self, Drag},
    task,
};
use log::LevelFilter;
use tokio::sync::mpsc;

use crate::{reports, settings::Settings, theme, toast};

const INSTANCE: &str = "kova";
const ALREADY_OPEN: &str = "Kova is already open in another tab. Close this one.";

pub fn main() {
    gpui_platform::web_init();
    log::set_max_level(LevelFilter::Warn);
    kova_core::watch_for_crashes();
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        page::panicked();
        report(info);
    }));
    task::spawn(async {
        if !page::claim(INSTANCE).await {
            return page::explain(ALREADY_OPEN);
        }
        let (failed, failures) = mpsc::unbounded_channel();
        let loaded = fs::load(move |error| {
            let _ = failed.send(error);
        });
        if let Err(error) = loaded.await {
            return page::explain(&format!(
                "Kova can't store its data in this browser: {error}. Private windows often forbid it."
            ));
        }
        let settings = Settings::load();
        reports::allow(settings.problem_reports == Some(true));
        if settings.integrated_gpu {
            page::prefer_low_power();
        }
        let family = settings.font_family;
        let fonts = if family == theme::TEXT_FONT {
            Vec::new()
        } else {
            page::installed_font(family).await.unwrap_or_default()
        };
        let (client, events) = match kova_core::Client::start() {
            Ok(started) => started,
            Err(error) => return page::explain(&error.to_string()),
        };
        let (_, launches) = mpsc::unbounded_channel();
        gpui_platform::single_threaded_web()
            .with_assets(crate::skeleton::Shapes)
            .run(move |cx| {
                watch_storage(failures, cx);
                add_fonts(fonts, cx);
                crate::open(client, events, launches, true, cx);
            });
    });
}

/// Says whether the app can draw text with them.
fn add_fonts(fonts: Vec<Vec<u8>>, cx: &App) -> bool {
    !fonts.is_empty()
        && cx
            .text_system()
            .add_fonts(fonts.into_iter().map(Cow::Owned).collect())
            .is_ok()
}

/// Gets a font of the system from the browser before the app uses it.
pub async fn use_font(family: String, cx: &mut AsyncApp) -> Result<(), String> {
    if family == theme::TEXT_FONT {
        return Ok(());
    }
    let fonts = page::installed_font(family.clone()).await?;
    if cx.update(|cx| add_fonts(fonts, cx)) {
        Ok(())
    } else {
        Err(format!("{family} isn't installed on this computer."))
    }
}

fn watch_storage(mut failures: mpsc::UnboundedReceiver<String>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Some(error) = failures.recv().await {
            cx.update(|cx| {
                toast::report(
                    format!("The browser didn't store a change: {error}. Free some space."),
                    cx,
                );
            });
        }
    })
    .detach();
}

/// Passes on the files that somebody drags into the page.
pub fn watch_drags(window: &Window, cx: &App) {
    let (window, app) = (window.window_handle(), cx.to_async());
    page::watch_drags(move |drag| {
        let at = |x, y| point(gpui::px(x), gpui::px(y));
        let events = match drag {
            Drag::Over { x, y } => vec![
                FileDropEvent::Entered {
                    position: at(x, y),
                    paths: ExternalPaths::default(),
                },
                FileDropEvent::Pending { position: at(x, y) },
            ],
            Drag::Left => vec![FileDropEvent::Exited],
            Drag::Dropped { x, y, paths } => vec![
                FileDropEvent::Exited,
                FileDropEvent::Entered {
                    position: at(x, y),
                    paths: ExternalPaths(paths.into_iter().collect()),
                },
                FileDropEvent::Submit { position: at(x, y) },
            ],
        };
        app.spawn(async move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                for event in events {
                    window.dispatch_event(PlatformInput::FileDrop(event), cx);
                }
            });
        })
        .detach();
    });
}

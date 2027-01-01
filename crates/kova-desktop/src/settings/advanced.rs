use gpui::{AnyElement, ClipboardItem, Context};
#[cfg(target_family = "wasm")]
use gpui::{Empty, prelude::*};
#[cfg(target_family = "wasm")]
use kova_platform::page;

#[cfg(not(target_family = "wasm"))]
use crate::autostart;

#[cfg(not(target_family = "wasm"))]
use super::controls::switch;
use super::{
    Settings,
    controls::{button, group, row},
    pages::toggle,
    view::SettingsView,
};

const INTEGRATED_GPU: &str = if cfg!(target_family = "wasm") {
    "On laptops with two GPUs, render on the integrated one so the other stays asleep. Takes effect after a reload, in browsers that allow the choice."
} else {
    "On laptops with two GPUs, render on the integrated one so the other stays asleep. Takes effect after a restart."
};

impl SettingsView {
    pub(super) fn render_advanced(
        &self,
        settings: &Settings,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut groups = vec![
            self.render_updates(cx),
            group("Startup", vec![self.render_startup(cx)]),
            group(
                "Graphics",
                vec![toggle(
                    "integrated-gpu",
                    "Use the integrated GPU only",
                    INTEGRATED_GPU,
                    settings.integrated_gpu,
                    |s| &mut s.integrated_gpu,
                    cx,
                )],
            ),
        ];
        // The files of a page are out of reach for other programs.
        if !cfg!(target_family = "wasm") {
            groups.push(group("Files", vec![render_settings_file(cx)]));
        }
        groups
    }

    #[cfg(not(target_family = "wasm"))]
    fn render_startup(&self, cx: &mut Context<Self>) -> AnyElement {
        row(
            "Open Kova when you log in",
            "Kova starts in the background. Open its window from the tray icon.",
            switch("autostart", self.autostart, Self::toggle_autostart, cx),
        )
    }

    #[cfg(not(target_family = "wasm"))]
    fn toggle_autostart(&mut self, cx: &mut Context<Self>) {
        self.status = autostart::set(!self.autostart)
            .err()
            .map(|error| format!("Couldn't change the startup setting: {error}").into());
        self.autostart = autostart::is_enabled();
        cx.notify();
    }

    // Only the person can let the browser open an app at login.
    #[cfg(target_family = "wasm")]
    fn render_startup(&self, cx: &mut Context<Self>) -> AnyElement {
        let can_install = page::can_install();
        let description = if page::is_installed() {
            "Kova is installed. The app settings of your browser can open it when you log in."
        } else if can_install {
            "Kova gets its own window and icon. Your browser can then open it when you log in."
        } else {
            "If your browser can install apps, its menu has the option. Kova then gets its own window and icon."
        };
        let control = if can_install {
            button(
                "install-app",
                "Install",
                false,
                Box::new(|_, _, _, cx| {
                    cx.spawn(async move |this, cx| {
                        let asked = page::install().await;
                        let _ = this.update(cx, |this, cx| {
                            this.status = asked.err().map(Into::into);
                            cx.notify();
                        });
                    })
                    .detach();
                }),
                cx,
            )
        } else {
            Empty.into_any_element()
        };
        row("Install Kova as an app", description, control)
    }
}

fn render_settings_file(cx: &mut Context<SettingsView>) -> AnyElement {
    row(
        "Settings file",
        format!(
            "{}. Plain text, safe to edit while the app is closed.",
            super::path()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "No config folder found".into())
        ),
        button(
            "copy-path",
            "Copy path",
            false,
            Box::new(|this, _, _, cx| {
                if let Some(path) = super::path() {
                    cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
                    this.status = Some("Copied the settings file path.".into());
                    cx.notify();
                }
            }),
            cx,
        ),
    )
}

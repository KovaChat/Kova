use crate::zoom::px;
use gpui::{AnyElement, App, SharedString, div, prelude::*, rgb};

use crate::{
    icons, theme,
    ui::{ButtonKind, button, tooltip},
};

use super::{State, Updates, can_restart, restart};
use crate::settings::Settings;

const RELEASES: &str = "https://github.com/KovaChat/Kova/releases/tag";
const PADDING: f32 = 8.0;

impl Updates {
    fn offer(&self) -> Option<SharedString> {
        match &self.state {
            State::Ready(version) => Some(version.clone()),
            _ if self.installer.is_some() => None,
            _ => Some(self.newer.as_ref()?.version.clone().into()),
        }
    }
}

pub fn open_download(cx: &mut App) {
    if let Some(newer) = super::newer(cx) {
        cx.open_url(&format!("{RELEASES}/{}", newer.tag));
    }
}

fn dismiss(version: &SharedString, cx: &mut App) {
    let mut settings = cx.global::<Settings>().clone();
    settings.dismissed_version = Some(version.to_string());
    if let Err(error) = settings.save() {
        crate::toast::report(format!("Couldn't save settings: {error}"), cx);
    }
    cx.set_global(settings);
}

pub fn render(cx: &App) -> Option<AnyElement> {
    let updates = cx.global::<Updates>();
    let version = updates.offer()?;
    if cx.global::<Settings>().dismissed_version.as_deref() == Some(version.as_ref()) {
        return None;
    }
    let downloaded = matches!(updates.state, State::Ready(_));
    let action = match (downloaded, can_restart(cx)) {
        (true, false) => None,
        (true, true) => Some(
            button("restart-for-update", "Restart", ButtonKind::Plain)
                .on_click(|_, _, cx| restart(cx)),
        ),
        (false, _) => Some(
            button("download-update", "Download", ButtonKind::Plain)
                .on_click(|_, _, cx| open_download(cx)),
        ),
    };
    Some(
        div()
            .id("update-notice")
            .flex()
            .items_center()
            .gap(px(PADDING))
            .px(px(PADDING * 1.5))
            .py(px(PADDING))
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::TEXT_SECONDARY))
            .child(div().flex_none().child(icons::PACKAGE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(format!("Kova {version}")),
            )
            .children(action)
            .child(
                div()
                    .id("dismiss-update")
                    .flex_none()
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                    .tooltip(tooltip("Dismiss"))
                    .on_click(move |_, _, cx| dismiss(&version, cx))
                    .child(icons::CLOSE),
            )
            .into_any_element(),
    )
}

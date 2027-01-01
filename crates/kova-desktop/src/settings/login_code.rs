use kova_platform::clock::Instant;
use std::time::Duration;

use crate::zoom::px;
use gpui::{AnyElement, ClipboardItem, Context, SharedString, Task, div, prelude::*, rgb};
use kova_core::LoginCode;

use crate::{server_features, theme};

use super::{
    controls::{button, row},
    prompt::Ask,
    view::SettingsView,
};

const GAP: f32 = 8.0;
const SECOND: Duration = Duration::from_secs(1);

pub(super) struct ShownCode {
    code: SharedString,
    until: Instant,
    _countdown: Task<()>,
}

fn time_left(left: Duration) -> String {
    let seconds = left.as_secs();
    format!("Works once, for {}:{:02} more.", seconds / 60, seconds % 60)
}

impl SettingsView {
    pub fn show_login_code(&mut self, code: &LoginCode, cx: &mut Context<Self>) {
        let lasts = Duration::from_millis(code.expires_in_ms);
        let Some(until) = Instant::now().checked_add(lasts) else {
            return;
        };
        self.login_code = Some(ShownCode {
            code: code.code.clone().into(),
            until,
            _countdown: cx.spawn(async move |this, cx| {
                while Instant::now() < until {
                    cx.background_executor().timer(SECOND).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
                let _ = this.update(cx, |this, cx| {
                    this.login_code = None;
                    cx.notify();
                });
            }),
        });
        cx.notify();
    }

    pub(super) fn render_login_code(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(shown) = &self.login_code else {
            return server_features::get(cx).login_codes.then(|| {
                row(
                    "Log in with a one-time code",
                    "For another app that asks for a login code or token.",
                    button(
                        "make-login-code",
                        "Show a code",
                        false,
                        Box::new(|this, _, window, cx| this.ask(Ask::LoginCode, window, cx)),
                        cx,
                    ),
                )
            });
        };
        let code = shown.code.clone();
        let left = shown.until.saturating_duration_since(Instant::now());
        let controls = div()
            .flex()
            .flex_none()
            .gap(px(GAP))
            .child(button(
                "copy-login-code",
                "Copy",
                false,
                Box::new(move |_, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()))
                }),
                cx,
            ))
            .child(button(
                "hide-login-code",
                "Hide",
                false,
                Box::new(|this, _, _, cx| {
                    this.login_code = None;
                    cx.notify();
                }),
                cx,
            ));
        Some(
            div()
                .flex()
                .flex_col()
                .child(row(
                    "Your login code",
                    time_left(left),
                    controls.into_any_element(),
                ))
                .child(
                    div()
                        .p(px(GAP))
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::FIELD))
                        .font_family(theme::CODE_FONT)
                        .whitespace_normal()
                        .child(shown.code.clone()),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_left_counts_in_minutes_and_seconds() {
        assert_eq!(
            time_left(Duration::from_secs(125)),
            "Works once, for 2:05 more."
        );
    }
}

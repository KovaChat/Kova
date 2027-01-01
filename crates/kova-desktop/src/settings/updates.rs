use crate::zoom::px;
use gpui::{AnyElement, Context, Empty, div, prelude::*};
use kova_core::UpdateChannel;

use crate::{
    ui::choice,
    updates::{self, State},
};

use super::{
    Settings,
    controls::{button, group, row},
    pages::toggle,
    view::{SettingsView, VERSION},
};

const GAP: f32 = 8.0;
const NOTHING_NEWER: &str = if cfg!(target_family = "wasm") {
    "The server has nothing newer."
} else {
    "There is nothing newer in this channel."
};
const CHANNELS: [(UpdateChannel, &str); 3] = [
    (UpdateChannel::Stable, "Stable"),
    (UpdateChannel::ReleaseCandidate, "Release candidate"),
    (UpdateChannel::Dev, "Development"),
];

impl SettingsView {
    pub(super) fn render_updates(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = cx.global::<Settings>();
        let (notices, channel) = (settings.version_notices, settings.update_channel);
        let mut rows = Vec::new();
        if !updates::installs_itself(cx) {
            rows.push(toggle(
                "version-notices",
                "Tell me about new versions",
                "Kova asks GitHub once a day, which sees your IP address.",
                notices,
                |settings| &mut settings.version_notices,
                cx,
            ));
        }
        // Whoever runs the server of a page chooses its channel.
        if !cfg!(target_family = "wasm") {
            rows.push(self.render_channels(channel, cx));
        }
        rows.push(render_state(cx));
        group("Updates", rows)
    }

    fn render_channels(&self, chosen: UpdateChannel, cx: &mut Context<Self>) -> AnyElement {
        let description = match chosen {
            UpdateChannel::Stable => "Finished versions only.",
            UpdateChannel::ReleaseCandidate => {
                "Versions that are almost finished, to try them early. Finished versions too."
            }
            UpdateChannel::Dev => "Every change as soon as it is made. Things can break.",
        };
        let choices = CHANNELS.map(|(channel, label)| {
            choice(label, label, channel == chosen).on_click(cx.listener(move |this, _, _, cx| {
                this.update(|settings| settings.update_channel = channel, cx);
                updates::channel_changed(cx);
            }))
        });
        row(
            "Channel",
            description,
            div()
                .flex()
                .gap(px(GAP))
                .children(choices)
                .into_any_element(),
        )
    }
}

fn render_state(cx: &mut Context<SettingsView>) -> AnyElement {
    let can_restart = updates::can_restart(cx);
    let state = updates::state(cx);
    let newer = updates::newer(cx).filter(|_| !updates::installs_itself(cx));
    let description = match (&state, &newer) {
        (State::Checking, _) => "Looking for updates.".to_owned(),
        (State::Failed(reason), _) => reason.to_string(),
        (_, Some(newer)) => format!("Kova {} is out.", newer.version),
        (State::Idle, None) => "Kova looks for updates once a day.".to_owned(),
        (State::Newest, None) => NOTHING_NEWER.to_owned(),
        (State::Ready(version), None) if can_restart => {
            format!("Kova {version} is ready. It installs the next time Kova starts.")
        }
        (State::Ready(version), None) => {
            format!("Kova {version} is ready. Leave the call to install it now.")
        }
    };
    let control = match (state, newer) {
        (State::Checking, _) => Empty.into_any_element(),
        (_, Some(_)) => button(
            "download-version",
            "Download",
            true,
            Box::new(|_, _, _, cx| updates::open_download(cx)),
            cx,
        ),
        (State::Ready(_), None) if can_restart => button(
            "restart-to-update",
            "Restart to update",
            true,
            Box::new(|_, _, _, cx| updates::restart(cx)),
            cx,
        ),
        (State::Ready(_), None) => Empty.into_any_element(),
        (State::Idle | State::Newest | State::Failed(_), None) => button(
            "check-for-updates",
            "Check for updates",
            false,
            Box::new(|_, _, _, cx| updates::check(cx)),
            cx,
        ),
    };
    row(VERSION, description, control)
}

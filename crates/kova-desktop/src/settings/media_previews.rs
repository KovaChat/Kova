use gpui::{AnyElement, Context, div, prelude::*};
use kova_core::MediaPreviewCommand;

use crate::{
    media_previews::{self, CHOICES},
    ui::radio_row,
};

use super::{
    controls::{block, group, row, switch},
    view::SettingsView,
};

pub(super) fn render(cx: &mut Context<SettingsView>) -> AnyElement {
    let current = media_previews::media(cx);
    let choices = CHOICES.map(|(previews, label)| {
        radio_row(
            ("media-previews", previews as usize),
            label,
            previews == current,
        )
        .on_click(cx.listener(move |this, _, _, _| {
            this.client
                .media_previews(MediaPreviewCommand::SetMedia(previews));
        }))
        .into_any_element()
    });
    let invites = media_previews::invite_pictures(cx);
    let invites = switch(
        "invite-pictures",
        invites,
        move |this, _| {
            this.client
                .media_previews(MediaPreviewCommand::SetInvitePictures(!invites));
        },
        cx,
    );
    group(
        "Pictures and videos",
        vec![
            row(
                "Show pictures and videos",
                "Hidden ones are only loaded when you choose to see them.",
                div().into_any_element(),
            ),
            block(choices.into()),
            row(
                "Show pictures of invites",
                "The picture of the room or of the person who invites you.",
                invites,
            ),
        ],
    )
}

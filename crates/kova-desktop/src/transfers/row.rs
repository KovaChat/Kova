use crate::zoom::px;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, div, prelude::*,
    relative, rgb,
};
use kova_core::{Transfer, TransferCommand, TransferStage};

use crate::{
    avatar::Avatar,
    chat::{ChatView, GROUP, Start, side_time, size_label},
    files::{self, Place},
    icons,
    settings::Settings,
    theme,
};

const PADDING_X: f32 = 20.0;
const AVATAR_SIZE: f32 = 36.0;
const AVATAR_TOP: f32 = 2.0;
const AVATAR_GAP: f32 = 12.0;
const HEADER_GAP: f32 = 7.0;
const TIME_SIZE: f32 = 11.0;
const BLOCK_WIDTH: f32 = 400.0;
const BLOCK_PADDING: f32 = 10.0;
const BLOCK_TOP: f32 = 4.0;
const GAP: f32 = 10.0;
const ICON_SIZE: f32 = 22.0;
const BAR_HEIGHT: f32 = 3.0;

pub struct Person {
    pub name: SharedString,
    pub avatar: Avatar,
    pub color: u32,
}

pub fn render(
    transfer: &Transfer,
    sender: &Person,
    other: &SharedString,
    time: SharedString,
    start: Start,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let id = SharedString::from(format!("transfer:{}", transfer.id));
    let ended = !matches!(
        transfer.stage,
        TransferStage::Offered | TransferStage::Connecting | TransferStage::Running { .. }
    );
    let menu_id = transfer.id.clone();
    let first = start != Start::Same;
    let settings = cx.global::<Settings>();
    let compact = settings.compact;
    let gutter = match (settings.show_avatars, first) {
        (false, _) => div().into_any_element(),
        (true, true) => sender.avatar_in(cx),
        (true, false) => side_time(time.clone()),
    };
    div()
        .id(id)
        .group(GROUP)
        .flex()
        .w_full()
        .gap(px(AVATAR_GAP))
        .px(px(PADDING_X))
        .pt(px(start.gap(compact)))
        .when(ended, |this| {
            this.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_transfer_menu(menu_id.clone(), event.position, window, cx)
                }),
            )
        })
        .child(gutter)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .when(first, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(HEADER_GAP))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(sender.color))
                                    .child(sender.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(TIME_SIZE))
                                    .text_color(rgb(theme::MUTED))
                                    .child(time),
                            ),
                    )
                })
                .child(block(transfer, other, cx)),
        )
        .into_any_element()
}

impl Person {
    fn avatar_in(&self, cx: &Context<ChatView>) -> AnyElement {
        let avatars = cx.global::<crate::profile::ProfileStore>().avatars();
        div()
            .flex_none()
            .mt(px(AVATAR_TOP))
            .child(avatars.render(&self.avatar, AVATAR_SIZE))
            .into_any_element()
    }
}

const OTHER_DEVICE: &str = "your other device";

fn block(transfer: &Transfer, other: &SharedString, cx: &mut Context<ChatView>) -> AnyElement {
    let inside = if super::is_own(&transfer.user_id, cx) {
        OTHER_DEVICE
    } else {
        other
    };
    let (state, color) = state(transfer, other, inside);
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .w(px(BLOCK_WIDTH))
        .max_w_full()
        .mt(px(BLOCK_TOP))
        .p(px(BLOCK_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(icons::FILE.size(ICON_SIZE)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_color(rgb(theme::TEXT))
                                .child(SharedString::from(transfer.name.clone())),
                        )
                        .child(
                            div()
                                .whitespace_normal()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(color))
                                .child(state),
                        ),
                )
                .children(actions(transfer, cx)),
        )
        .children(match transfer.stage {
            TransferStage::Running { done } => Some(bar(done, transfer.size)),
            _ => None,
        })
        .into_any_element()
}

fn state(transfer: &Transfer, other: &str, inside: &str) -> (SharedString, u32) {
    let size = size_label(Some(transfer.size));
    let quiet = |text: String| (SharedString::from(text), theme::MUTED);
    match (&transfer.stage, transfer.incoming) {
        (TransferStage::Offered, true) => quiet(format!("{size}, sent directly")),
        (TransferStage::Offered, false) => quiet(format!("{size}, waiting for {inside}")),
        (TransferStage::Connecting, _) => quiet("Connecting".into()),
        (TransferStage::Running { done }, _) => {
            quiet(format!("{} of {size}", size_label(Some(*done))))
        }
        (TransferStage::Finished { .. }, true) => quiet(format!("{size}, saved")),
        (TransferStage::Finished { .. }, false) => quiet(format!("{size}, received")),
        (TransferStage::Declined, true) => quiet("You declined this file".into()),
        (TransferStage::Declined, false) => quiet(format!("{other} declined this file")),
        (TransferStage::Cancelled, _) => quiet("Cancelled".into()),
        (TransferStage::Expired, _) => {
            quiet(format!("No answer from {inside}. Upload the file instead."))
        }
        (TransferStage::Failed(reason), _) => (reason.to_string().into(), theme::ERROR),
    }
}

fn bar(done: u64, size: u64) -> impl IntoElement {
    let share = done as f32 / size.max(1) as f32;
    div()
        .w_full()
        .h(px(BAR_HEIGHT))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::SELECTED))
        .child(
            div()
                .h_full()
                .w(relative(share.min(1.0)))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::TEXT_SECONDARY)),
        )
}

fn actions(transfer: &Transfer, cx: &mut Context<ChatView>) -> Vec<AnyElement> {
    let end = |label: &'static str| {
        let id = transfer.id.clone();
        action(label, theme::TEXT_SECONDARY)
            .on_click(cx.listener(move |this, _, _, _| {
                this.transfer(TransferCommand::End(id.clone()));
            }))
            .into_any_element()
    };
    match &transfer.stage {
        TransferStage::Offered if transfer.incoming => {
            let (id, name) = (transfer.id.clone(), transfer.name.clone());
            vec![
                end("Decline"),
                action("Save", theme::TEXT_BRIGHT)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let id = id.clone();
                        files::save_as(
                            Place::Downloads,
                            &name,
                            cx,
                            move |this: &mut ChatView, path| {
                                this.transfer(TransferCommand::Accept { id, path });
                            },
                        );
                    }))
                    .into_any_element(),
            ]
        }
        TransferStage::Offered | TransferStage::Connecting | TransferStage::Running { .. } => {
            vec![end("Cancel")]
        }
        // A page can't open the folder that the browser saves into.
        TransferStage::Finished { path } if transfer.incoming && !cfg!(target_family = "wasm") => {
            let path = path.clone();
            vec![
                action("Show in folder", theme::TEXT_SECONDARY)
                    .on_click(move |_, _, cx| cx.reveal_path(&path))
                    .into_any_element(),
            ]
        }
        _ => Vec::new(),
    }
}

fn action(label: &'static str, color: u32) -> gpui::Stateful<gpui::Div> {
    div()
        .id(label)
        .flex_none()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(color))
        .underline()
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .child(label)
}

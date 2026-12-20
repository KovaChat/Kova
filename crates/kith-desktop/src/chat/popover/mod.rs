mod account;
mod audio;
mod profile;
mod space;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, MouseMoveEvent, SharedString, Stateful, Window, div,
    prelude::*,
};

use crate::{
    icons, motion,
    settings::{self, Settings},
    theme,
    ui::menu_row,
};

use super::ChatView;

use audio::AudioPopover;
pub use audio::AudioSide;
use profile::ProfilePopover;
use space::SpacePopover;

const ARROW_SIZE: f32 = 14.0;
const SMALL_ROW_HEIGHT: f32 = 30.0;

pub enum Popover {
    Profile(ProfilePopover),
    Space(SpacePopover),
    Audio(AudioPopover),
}

impl ChatView {
    pub fn close_popover(&mut self, cx: &mut Context<Self>) -> bool {
        self.end_volume_drag(cx);
        let Some(popover) = self.popover.take() else {
            return false;
        };
        match popover {
            Popover::Profile(profile) => profile.save_status(self, cx),
            Popover::Space(_) | Popover::Audio(_) => {}
        }
        self.refocus_composer = true;
        cx.notify();
        true
    }

    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        if let Err(error) = settings::change(change, cx) {
            crate::toast::report(format!("Couldn't save your settings. {error}"), cx);
        }
    }

    fn set_flyout(&mut self, open: bool, cx: &mut Context<Self>) {
        let flyout = match &mut self.popover {
            Some(Popover::Profile(profile)) => &mut profile.flyout,
            Some(Popover::Space(space)) => &mut space.flyout,
            Some(Popover::Audio(_)) | None => return,
        };
        if *flyout != open {
            *flyout = open;
            cx.notify();
        }
    }

    pub fn render_popover(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panels = match self.popover.as_ref()? {
            Popover::Profile(profile) => self.render_profile_popover(profile, window, cx),
            Popover::Space(space) => self.render_space_popover(space, cx),
            Popover::Audio(audio) => self.render_audio_popover(audio, cx),
        };
        let close = cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
            cx.stop_propagation();
            this.close_popover(cx);
        });
        let close_right = cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
            cx.stop_propagation();
            this.close_popover(cx);
        });
        let layer = drags_volume(div().id("popover-layer"), cx)
            .occlude()
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, close)
            .on_mouse_down(MouseButton::Right, close_right)
            .children(panels);
        Some(motion::appear(layer, "popover-appears", cx))
    }
}

fn drags_volume(element: Stateful<gpui::Div>, cx: &mut Context<ChatView>) -> Stateful<gpui::Div> {
    element
        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            this.continue_volume_drag(event.position.x, cx)
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| this.end_volume_drag(cx)),
        )
}

fn swallow_clicks(panel: Stateful<gpui::Div>) -> Stateful<gpui::Div> {
    panel
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
}

fn flyout_row(
    id: &'static str,
    label: &'static str,
    note: SharedString,
    open: bool,
    cx: &mut Context<ChatView>,
) -> Stateful<gpui::Div> {
    plain_row(id, label, note, open)
        .child(icons::CHEVRON_RIGHT.size(ARROW_SIZE))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            if *hovered {
                this.set_flyout(true, cx);
            }
        }))
        .on_click(cx.listener(|this, _, _, cx| this.set_flyout(true, cx)))
}

fn closes_flyout(row: Stateful<gpui::Div>, cx: &mut Context<ChatView>) -> Stateful<gpui::Div> {
    row.on_hover(cx.listener(|this, hovered: &bool, _, cx| {
        if *hovered {
            this.set_flyout(false, cx);
        }
    }))
}

fn plain_row(
    id: &'static str,
    label: impl Into<SharedString>,
    note: SharedString,
    open: bool,
) -> Stateful<gpui::Div> {
    menu_row(id, open, theme::TEXT_SECONDARY)
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .child(note_text(note))
}

fn note_text(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex_none()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(gpui::rgb(theme::MUTED))
        .child(text.into())
}

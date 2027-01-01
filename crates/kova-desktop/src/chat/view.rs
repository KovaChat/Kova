use crate::zoom::px;
use gpui::{
    App, Context, ExternalPaths, FocusHandle, Focusable, MouseButton, MouseMoveEvent, Window, div,
    list, prelude::*, rgb,
};

use crate::{gifs::ToggleGifs, theme};

use super::{
    CONTEXT, CancelCompose, ChatView, CopySelection, EditLast, FocusSearch, JumpToDate,
    MarkSpaceRead, NextRoom, NextSpace, OpenJoin, PreviousRoom, PreviousSpace, RecordVoice,
    ToggleMembers, ToggleSwitcher,
    dock::{NextField, PreviousField},
    invites::Page,
    player, timeline,
};

const TIMELINE_BOTTOM: f32 = 6.0;

impl Focusable for ChatView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.idle_focus.clone()
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::suppress_tooltips(
            self.menu.is_some()
                || self.confirm.is_some()
                || self.encryption_dialog.is_some()
                || self.server.covers_window()
                || self.reason.is_some()
                || self.date.is_some()
                || self.personal_question.is_some(),
        );
        let stage = self
            .open_room
            .as_ref()
            .and_then(|room| self.call.read(cx).stage(&room.id, cx));
        if std::mem::take(&mut self.refocus_composer) && !self.is_typing_in_dock(window, cx) {
            let hidden = stage
                .as_ref()
                .is_some_and(|stage| stage.fullscreen || stage.chat.value() == 0.0);
            let focus = if hidden {
                self.idle_focus.clone()
            } else {
                self.composer.focus_handle(cx)
            };
            window.focus(&focus, cx);
        }
        if self.send_after_probe && !self.is_probing() {
            self.send_after_probe = false;
            let composer = self.composer.clone();
            cx.defer_in(window, move |this, window, cx| {
                this.send(&composer, window, cx)
            });
        }
        if let Some(question) = &self.personal_question
            && !question.focus.is_focused(window)
        {
            window.focus(&question.focus, cx);
        }
        if window.focused(cx).is_none() {
            window.focus(&self.idle_focus, cx);
        }
        if (self.open_room.is_none() || self.covers_composer() || !self.may_write())
            && self.composer.focus_handle(cx).is_focused(window)
        {
            window.focus(&self.idle_focus, cx);
        }
        self.stop_unseen_embed(window, cx);
        self.fit_side(window);
        self.advance_side(window);
        self.advance_viewer(window);
        self.advance_slides(window, cx);
        self.advance_bars(window, cx);
        self.advance_marks(window);
        self.advance_sorting(window, cx);
        self.selection_follows_rows();
        self.avatars.set_scale_factor(window.scale_factor());
        let timeline = list(
            self.list_state.clone(),
            cx.processor(|this, index: usize, window, cx| {
                timeline::render_grown(&this.growing, index, window, cx, |cx| {
                    timeline::render_row(this, index, cx)
                })
            }),
        )
        .flex_1()
        .pb(px(TIMELINE_BOTTOM - self.marks.below_present()));
        let timeline = timeline::overlay(self, timeline, cx);
        let covered = stage.as_ref().is_some_and(|stage| stage.fullscreen)
            || self
                .player
                .as_ref()
                .is_some_and(player::Player::is_fullscreen);
        self.screen.cover(covered, window);
        let staged = stage.as_ref().filter(|stage| !stage.fullscreen);
        let composer_in_stage = staged.is_some();
        if staged.is_some_and(|stage| stage.chat.is_moving()) {
            window.request_animation_frame();
        }
        let replaced = self
            .open_room
            .as_ref()
            .is_some_and(|room| room.replaced_by.is_some());
        let mut composer = ((self.open_room.is_some() && !replaced) || composer_in_stage)
            .then(|| self.render_pane_composer(false, cx));
        let page = (!covered).then(|| self.render_page(cx)).flatten();
        let side = (!covered && !self.page_hides_side())
            .then(|| self.render_side_column(cx))
            .flatten();
        let mut rooms = (!covered).then(|| self.render_rooms_column(cx)).flatten();
        let main = (!covered && page.is_none()).then(|| {
div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .children(self.render_verification_banner(cx))
                .children(self.render_encryption_banner(cx))
                .child(self.panes.header())
                .children(self.render_replaced(cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                            if this.shown_page() == Some(Page::Devices) {
                                this.send_to_devices(paths.paths(), cx);
                            } else {
                                this.drop_files_in(false, paths, cx)
                            }
                        }))
                        .child(match (staged, self.pending_open.is_some()) {
                            (Some(stage), _) => crate::call::render_stage(
                                stage,
                                (stage.chat.value() > 0.0).then(|| {
                                    (
                                        timeline.into_any_element(),
                                        composer.take().unwrap_or_else(|| {
                                            div().into_any_element()
                                        }),
                                    )
                                }),
                            ),
                            (None, true) => div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child("Joining. This can take a few minutes in large rooms and spaces.")
                                .into_any_element(),
                            (None, false) => self.render_main(timeline.into_any_element(), cx),
                        }),
                )
                .when(!composer_in_stage, |this| this.children(composer.take()))
                    });
        div()
            .key_context(CONTEXT)
            .track_focus(&self.idle_focus)
            .on_action(cx.listener(|this, _: &NextRoom, window, cx| this.step_room(1, window, cx)))
            .on_action(cx.listener(|this, _: &CancelCompose, window, cx| {
                if this.close_popover(cx)
                    || this.close_add_menu(cx)
                    || this.call.update(cx, |call, cx| call.close_dialog(cx))
                    || this.search_escape(window, cx)
                    || this.close_dialogs(cx)
                    || this.close_fullscreen(cx)
                    || this.gifs.update(cx, |gifs, cx| gifs.dismiss(window, cx))
                {
                } else if this.is_viewing() {
                    this.close_viewer(cx);
                } else if this.clear_selection(cx)
                    || this.fold_last_edits(cx)
                    || this.side_escape(cx)
                {
                } else {
                    this.cancel_compose(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EditLast, window, cx| {
                this.edit_last(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopySelection, _, cx| this.copy_selection(cx)))
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .on_mouse_move(
                cx.listener(|this, event: &MouseMoveEvent, _, cx| this.drag_selection(event, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_selection(cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleGifs, window, cx| {
                if this.open_room.is_some() && !this.has_page() && this.may_write() {
                    let composer = this.composer.clone();
                    this.gifs
                        .update(cx, |gifs, cx| gifs.toggle(composer, window, cx))
                }
            }))
            .on_action(
                cx.listener(|this, _: &JumpToDate, window, cx| this.jump_to_date_here(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleMembers, _, cx| this.toggle_members(cx)))
            .on_action(cx.listener(|this, _: &MarkSpaceRead, _, _| this.mark_space_read()))
            .on_action(
                cx.listener(|this, _: &RecordVoice, window, cx| this.start_recording(window, cx)),
            )
            .on_action(cx.listener(|this, _: &OpenJoin, window, cx| this.open_join(window, cx)))
            .on_action(
                cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ToggleSwitcher, window, cx| {
                    this.toggle_switcher(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &PreviousRoom, window, cx| this.step_room(-1, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NextSpace, window, cx| this.step_space(1, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &PreviousSpace, window, cx| this.step_space(-1, window, cx)),
            )
            .relative()
            .flex()
            .size_full()
            .children(rooms.take_if(|_| !self.is_compact()))
            .children(main)
            .children(page)
            .children(side)
            .children(rooms)
            .children(timeline::autoscroll_mark(self))
            .children(self.render_viewer(cx))
            .children(self.render_player_overlay(cx))
            .children(self.render_slides(cx))
            .child(self.emoji_picker.clone())
            .children(self.render_encryption_dialog(cx))
            .children(self.render_verification(cx))
            .children(self.render_server(cx))
            .children(self.render_confirm(cx))
            .children(self.render_reason(cx))
            .children(self.render_date(cx))
            .children(self.render_personal_question(cx))
            .children(self.render_details(cx))
            .children(self.render_popover(window, cx))
            .children(self.render_menu(cx))
            .children(crate::profile::render_overlay(&self.avatars, cx))
            .child(self.switcher.clone())
            .children(
                stage
                    .filter(|stage| stage.fullscreen)
                    .map(crate::call::render_fullscreen),
            )
    }
}

impl ChatView {
    fn covers_composer(&self) -> bool {
        self.server.covers_window()
            || self.has_page()
            || self.confirm.is_some()
            || self.popover.is_some()
            || self.encryption_dialog.is_some()
            || self.verification.is_some()
    }
}

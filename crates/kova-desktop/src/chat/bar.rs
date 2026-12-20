use crate::zoom::unzoom;
use std::{ops::Range, time::Duration};

use gpui::{App, Context, ListState, Window};

use crate::motion::{BAR_MOVES, Glide, MESSAGE_SENT};

use super::{ChatView, compose::Compose, composer_bar, dock::LABEL_HEIGHT, timeline};

pub const MESSAGE_WAIT: Duration = Duration::from_millis(100);

impl Compose {
    fn bar_height(&self) -> f32 {
        match self {
            Self::New => 0.0,
            Self::Reply { .. } | Self::Edit { .. } => LABEL_HEIGHT,
        }
    }
}

fn advance(bar: &mut Glide, compose: &Compose, list: &ListState, cx: &App) -> bool {
    if list.is_following_tail() {
        bar.aim(compose.bar_height(), BAR_MOVES, cx);
    } else {
        *bar = Glide::resting(compose.bar_height());
    }
    bar.is_moving()
}

impl ChatView {
    pub fn advance_bars(&mut self, window: &Window, cx: &App) {
        let mut moving = self.growing.advance();
        match &mut self.thread {
            Some(thread) => {
                let (bar, compose) = thread.slot.bar();
                let (active, other) = if thread.active {
                    (&thread.list_state, &self.list_state)
                } else {
                    (&self.list_state, &thread.list_state)
                };
                moving |= advance(&mut self.bar, &self.compose, active, cx);
                moving |= advance(bar, compose, other, cx);
                moving |= thread.growing.advance();
            }
            None => moving |= advance(&mut self.bar, &self.compose, &self.list_state, cx),
        }
        if moving {
            window.request_animation_frame();
        }
    }

    pub fn settle_bar(&mut self) {
        self.bar = Glide::resting(self.compose.bar_height());
    }

    pub fn release_bar(&mut self, wait: Duration, cx: &App) {
        let list = match &self.thread {
            Some(thread) if thread.active => &thread.list_state,
            _ => &self.list_state,
        };
        if list.is_following_tail() {
            let extra = unzoom(self.composer.read(cx).height()) - composer_bar::HEIGHT;
            let height = self.bar.value() + extra.max(0.0);
            self.bar = Glide::new(height, 0.0, BAR_MOVES, cx).after(wait);
        }
    }

    pub fn make_room(&mut self, in_thread: bool, added: Range<usize>, cx: &Context<Self>) {
        let composing = self.composing_in_thread() == in_thread;
        let (rows, list, growing, other) = match &mut self.thread {
            Some(thread) if in_thread => (
                &thread.rows,
                &thread.list_state,
                &mut thread.growing,
                Some(thread.slot.bar().0),
            ),
            thread => (
                &self.rows,
                &self.list_state,
                &mut self.growing,
                thread.as_mut().map(|thread| thread.slot.bar().0),
            ),
        };
        if !list.is_following_tail() || !timeline::sent_now(rows, added.clone()) {
            return;
        }
        growing.start(added, list.viewport_bounds().size.width, cx);
        let bar = if composing {
            Some(&mut self.bar)
        } else {
            other
        };
        if let Some(bar) = bar.filter(|bar| bar.target() == 0.0 && bar.is_moving()) {
            *bar = Glide::new(bar.value(), 0.0, MESSAGE_SENT, cx);
        }
    }
}

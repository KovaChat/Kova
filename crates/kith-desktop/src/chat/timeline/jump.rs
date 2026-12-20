use std::{ops::Range, sync::Arc};

use crate::zoom::px;
use gpui::{
    AvailableSpace, Context, FollowMode, IntoElement, ListOffset, Pixels, Task, Window, canvas,
    prelude::*, size,
};
use kith_core::MessageId;

use crate::{
    chat::ChatView,
    motion::{ARRIVAL_DISTANCE, CHAT_ARRIVES, Glide, MARK_FADES, MARK_STAYS},
};

use super::{Marks, Row, growing::follow, render_row, sent_at};

pub enum Jump {
    Unread,
    Present,
    Event { id: Arc<str>, from_ms: Option<u64> },
}

pub struct Highlight {
    id: Arc<str>,
    strength: Glide,
    _fading: Option<Task<()>>,
}

pub struct Arrival {
    distance: Glide,
    top: Option<usize>,
}

impl Marks {
    pub fn highlighted(&self, id: &MessageId) -> f32 {
        self.highlight
            .as_ref()
            .filter(|highlight| id.event_id() == Some(&highlight.id))
            .map_or(0.0, |highlight| highlight.strength.value())
    }

    pub fn splice(&mut self, replaced: &Range<usize>, count: usize) {
        if let Some(arrival) = &mut self.arrival
            && let Some(top) = arrival.top
        {
            match follow(top, replaced, count) {
                Some(top) => arrival.top = Some(top),
                None => self.arrival = None,
            }
        }
    }

    pub fn below_present(&self) -> f32 {
        self.arrival
            .as_ref()
            .filter(|arrival| arrival.top.is_none())
            .map_or(0.0, |arrival| arrival.distance.value())
    }
}

impl ChatView {
    pub fn jump_to_event(&mut self, event_id: Arc<str>, cx: &mut Context<Self>) {
        self.marks.highlight = Some(Highlight {
            id: event_id.clone(),
            strength: Glide::resting(1.0),
            _fading: None,
        });
        self.marks.jump = Some(Jump::Event {
            id: event_id.clone(),
            from_ms: self.shown_from(),
        });
        self.finish_jump(cx);
        if self.marks.jump.is_some() {
            self.open_around(event_id);
        }
        cx.notify();
    }

    pub(super) fn jump_to_unread(&mut self, cx: &mut Context<Self>) {
        self.marks.jump = Some(Jump::Unread);
        self.finish_jump(cx);
        self.continue_jump();
        cx.notify();
    }

    pub(super) fn jump_to_present(&mut self, cx: &mut Context<Self>) {
        self.marks.jump = Some(Jump::Present);
        self.marks.scrolled_up = false;
        self.open_present();
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.finish_jump(cx);
        self.send_reading();
        cx.notify();
    }

    pub fn continue_jump(&mut self) {
        if !matches!(self.marks.jump, Some(Jump::Unread)) {
            return;
        }
        if self.reached_start {
            self.marks.jump = None;
        } else {
            self.load_older();
        }
    }

    pub(super) fn finish_jump(&mut self, cx: &mut Context<Self>) {
        let position = |id: &Arc<str>| {
            self.rows.iter().position(
                |row| matches!(row, Row::Message(message) if message.id.event_id() == Some(id)),
            )
        };
        let (target, back) = match &self.marks.jump {
            None => return,
            Some(Jump::Present) if self.rows.is_empty() => return,
            Some(Jump::Present) => {
                self.marks.jump = None;
                self.arrive(None, ARRIVAL_DISTANCE, cx);
                return;
            }
            Some(Jump::Unread) => (self.marks.unread_index(self.reached_start), Some(true)),
            Some(Jump::Event { id, from_ms }) => {
                let target = position(id);
                let sent = target.and_then(|index| sent_at(&self.rows[index]));
                (target, sent.zip(*from_ms).map(|(sent, from)| sent < from))
            }
        };
        let Some(index) = target else {
            return;
        };
        let index = super::album_head(&self.rows, index);
        self.marks.jump = None;
        self.marks.scrolled_up = true;
        let place = ListOffset {
            item_ix: index.saturating_sub(1),
            offset_in_item: px(0.0),
        };
        let moves = self.list_state.logical_scroll_top() != place;
        self.list_state.scroll_to(place);
        if let Some(back) = back.filter(|_| moves) {
            let distance = if back {
                -ARRIVAL_DISTANCE
            } else {
                ARRIVAL_DISTANCE
            };
            self.arrive(Some(place.item_ix), distance, cx);
        }
        self.fade_highlight(cx);
    }

    fn arrive(&mut self, top: Option<usize>, distance: f32, cx: &Context<Self>) {
        self.marks.arrival = Some(Arrival {
            distance: Glide::new(distance, 0.0, CHAT_ARRIVES, cx),
            top,
        });
    }

    fn shown_from(&self) -> Option<u64> {
        let top = self.list_state.logical_scroll_top().item_ix;
        let (above, shown) = self.rows.split_at(top.min(self.rows.len()));
        shown
            .iter()
            .find_map(sent_at)
            .or_else(|| above.iter().rev().find_map(sent_at))
    }

    fn fade_highlight(&mut self, cx: &mut Context<Self>) {
        let Some(highlight) = &mut self.marks.highlight else {
            return;
        };
        highlight._fading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MARK_STAYS).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(highlight) = &mut this.marks.highlight {
                    highlight.strength = Glide::new(1.0, 0.0, MARK_FADES, cx);
                    cx.notify();
                }
            });
        }));
    }

    pub fn advance_marks(&mut self, window: &Window) {
        let marks = &mut self.marks;
        let arriving = marks
            .arrival
            .as_ref()
            .is_some_and(|arrival| arrival.distance.is_moving());
        let fading = marks
            .highlight
            .as_ref()
            .is_some_and(|highlight| highlight.strength.is_moving());
        if arriving || fading {
            window.request_animation_frame();
        }
    }

    fn place_arrival(&mut self, width: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        let Some(arrival) = &self.marks.arrival else {
            return;
        };
        let distance = px(arrival.distance.value());
        let top = arrival.top;
        if !arrival.distance.is_moving() {
            self.marks.arrival = None;
        }
        let Some(top) = top else {
            return;
        };
        let mut place = ListOffset {
            item_ix: top,
            offset_in_item: -distance,
        };
        let space = size(AvailableSpace::Definite(width), AvailableSpace::MinContent);
        while place.offset_in_item < px(0.0) && place.item_ix > 0 {
            place.item_ix -= 1;
            let mut row = render_row(self, place.item_ix, cx);
            place.offset_in_item += row.layout_as_root(space, window, cx).height;
        }
        place.offset_in_item = place.offset_in_item.max(px(0.0));
        self.list_state.scroll_to(place);
    }

    pub(super) fn arrival_probe(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        self.marks.arrival.as_ref()?;
        let entity = cx.entity().downgrade();
        Some(
            canvas(
                move |bounds, window, cx| {
                    let _ = entity.update(cx, |view, cx| {
                        view.place_arrival(bounds.size.width, window, cx)
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
    }
}

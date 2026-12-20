use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Entity, Focusable, Subscription, Window, div, prelude::*};
use jiff::{civil::Date, tz::TimeZone};
use kova_core::{Error, RoomCommand};

use crate::{
    errors,
    input::{Submitted, TextInput},
    server_features,
    ui::{ButtonKind, button},
};

use super::{
    ChatView,
    dialog::{self, Status, with_status},
    search::day_start,
};

const GAP: f32 = 8.0;
const FORMAT: &str = "%Y-%m-%d";

pub struct DateDialog {
    room_id: Arc<str>,
    date: Entity<TextInput>,
    status: Status,
    _subscription: Subscription,
}

fn day(text: &str, zone: &TimeZone) -> Option<(u64, u64)> {
    let date: Date = text.trim().parse().ok()?;
    Some((
        day_start(date, zone)?,
        day_start(date.tomorrow().ok()?, zone)?,
    ))
}

impl ChatView {
    pub fn jump_to_date_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(room_id) = self.open_room.as_ref().map(|room| room.id.clone())
            && server_features::get(cx).jump_to_date
        {
            self.ask_date(room_id, window, cx);
        }
    }

    pub fn ask_date(&mut self, room_id: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        let today = jiff::Timestamp::now()
            .to_zoned_datetime(self.zone.clone())
            .strftime(FORMAT)
            .to_string();
        let date = cx.new(|cx| TextInput::new(today, false, cx));
        let focus = date.focus_handle(cx);
        window.focus(&focus, cx);
        let subscription = cx.subscribe(&date, |this, _, _: &Submitted, cx| this.accept_date(cx));
        self.date = Some(DateDialog {
            room_id,
            date,
            status: Status::Idle,
            _subscription: subscription,
        });
        self.refocus_composer = false;
        cx.notify();
    }

    fn accept_date(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.date else {
            return;
        };
        if matches!(dialog.status, Status::Working(_)) {
            return;
        }
        dialog.status = match day(dialog.date.read(cx).text(), &self.zone) {
            Some((from_ms, until_ms)) => {
                self.client.room(RoomCommand::FindDate {
                    room_id: dialog.room_id.clone(),
                    from_ms,
                    until_ms,
                });
                Status::Working("Looking for the first message of that day".into())
            }
            None => Status::Failed("Write the date like 2026-03-31.".into()),
        };
        cx.notify();
    }

    pub fn date_found(
        &mut self,
        room_id: Arc<str>,
        found: Result<Option<Arc<str>>, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dialog) = self.date.as_mut().filter(|dialog| {
            dialog.room_id == room_id && matches!(dialog.status, Status::Working(_))
        }) else {
            return;
        };
        match found {
            Ok(Some(event_id)) => {
                self.date = None;
                self.refocus_composer = true;
                self.open_result(room_id, event_id, window, cx);
            }
            Ok(None) => dialog.status = Status::Failed("Nothing was sent on that day.".into()),
            Err(error) => dialog.status = Status::Failed(errors::sentence(&error)),
        }
        cx.notify();
    }

    pub fn render_date(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.date.as_ref()?;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .child(with_status(
                dialog.date.clone().into_any_element(),
                &dialog.status,
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .child(button("date-cancel", "Cancel", ButtonKind::Quiet).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.close_dialogs(cx);
                        }),
                    ))
                    .child(
                        button("date-accept", "Jump", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| this.accept_date(cx))),
                    ),
            )
            .into_any_element();
        Some(dialog::render(
            "Jump to a date",
            body,
            "Opens the first message of that day. Write the year, month and day.".into(),
            cx,
        ))
    }
}

#[cfg(test)]
mod tests {
    use jiff::tz::Offset;

    use super::*;

    #[test]
    fn a_day_lasts_from_midnight_to_midnight_where_you_are() {
        let hour = 3_600_000;
        let zone = TimeZone::fixed(Offset::constant(2));
        assert_eq!(day(" 1970-01-02 ", &zone), Some((22 * hour, 46 * hour)));
        for text in ["", "yesterday", "2026-02-30", "1969-01-01"] {
            assert_eq!(day(text, &zone), None, "{text}");
        }
    }
}

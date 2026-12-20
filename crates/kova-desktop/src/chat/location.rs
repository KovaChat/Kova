use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, Focusable, SharedString, Subscription, Window, div, prelude::*,
};
use kova_core::{MapPlace, MessageCommand, ThreadCommand};

use crate::input::{Submitted, TextInput};

use super::{ChatView, dock::Dock, server::form};

const GAP: f32 = 8.0;
const FIELD_WIDTH: f32 = 180.0;
const PRIVACY: &str = "Kova never reads where you are. Copy a link from any map.";
const INVALID: &str =
    "That is not a place. Paste a map link, or coordinates like 52.5163, 13.3777.";
const MAX_LATITUDE: f64 = 90.0;
const MAX_LONGITUDE: f64 = 180.0;

pub struct Location {
    place: Entity<TextInput>,
    name: Entity<TextInput>,
    error: Option<SharedString>,
    _subscriptions: [Subscription; 2],
}

impl ChatView {
    pub fn open_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let place = cx.new(|cx| TextInput::new("Map link or coordinates", false, cx));
        let name = cx.new(|cx| TextInput::new("Name, if you want to give one", false, cx));
        let focus = place.focus_handle(cx);
        window.focus(&focus, cx);
        let subscriptions = [&place, &name].map(|input| {
            cx.subscribe_in(input, window, |this, _, _: &Submitted, window, cx| {
                this.share_location(window, cx)
            })
        });
        self.refocus_composer = false;
        self.dock = Some(Dock::Location(Location {
            place,
            name,
            error: None,
            _subscriptions: subscriptions,
        }));
        cx.notify();
    }

    fn share_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dock::Location(location)) = &mut self.dock else {
            return;
        };
        let source = location.place.read(cx).text().trim().to_owned();
        let Some(place) = parse_place(&source) else {
            location.error = Some(INVALID.into());
            let focus = location.place.focus_handle(cx);
            window.focus(&focus, cx);
            cx.notify();
            return;
        };
        let name = location.name.read(cx).text().trim().to_owned();
        let text = if name.is_empty() {
            format!("{}, {}", place.latitude, place.longitude)
        } else {
            name
        };
        if self.composing_in_thread() {
            self.client
                .thread(ThreadCommand::ShareLocation { place, text });
        } else {
            self.client
                .message(MessageCommand::ShareLocation { place, text });
        }
        self.close_dock(cx);
    }
}

impl Location {
    pub fn inputs(&self) -> [&Entity<TextInput>; 2] {
        [&self.place, &self.name]
    }

    pub fn render(&self, cx: &mut Context<ChatView>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(GAP))
                    .children(
                        self.inputs().map(|input| {
                            div().flex_1().min_w(px(FIELD_WIDTH)).child(input.clone())
                        }),
                    )
                    .child(form::button(
                        "location-share",
                        "Share",
                        true,
                        true,
                        Box::new(|this, window, cx| this.share_location(window, cx)),
                        cx,
                    )),
            )
            .child(form::error(self.error.as_ref()).unwrap_or_else(|| form::help(PRIVACY)))
            .into_any_element()
    }
}

fn parse_place(source: &str) -> Option<MapPlace> {
    let after = |mark: &str| source.split_once(mark).map(|(_, rest)| rest);
    let pair = if let (Some(latitude), Some(longitude)) = (after("mlat="), after("mlon=")) {
        Some((number(latitude)?, number(longitude)?))
    } else if let Some(map) = after("#map=") {
        let mut parts = map.split('/').skip(1);
        Some((number(parts.next()?)?, number(parts.next()?)?))
    } else {
        let text = after("geo:").or_else(|| after("/@")).unwrap_or(source);
        let (latitude, longitude) = text.split_once(',')?;
        Some((number(latitude)?, number(longitude)?))
    };
    pair.filter(|(latitude, longitude)| {
        latitude.abs() <= MAX_LATITUDE && longitude.abs() <= MAX_LONGITUDE
    })
    .map(|(latitude, longitude)| MapPlace {
        latitude,
        longitude,
    })
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let end = text
        .find(|letter: char| !letter.is_ascii_digit() && !matches!(letter, '.' | '-' | '+'))
        .unwrap_or(text.len());
    text[..end].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_come_from_coordinates_and_map_links() {
        let place = Some(MapPlace {
            latitude: 52.5,
            longitude: -13.25,
        });
        for source in [
            "52.5, -13.25",
            "geo:52.5,-13.25;u=35",
            "https://www.openstreetmap.org/?mlat=52.5&mlon=-13.25#map=16/1/1",
            "https://www.openstreetmap.org/#map=17/52.5/-13.25",
            "https://www.google.com/maps/@52.5,-13.25,15z",
        ] {
            assert_eq!(parse_place(source), place, "{source}");
        }
        for source in ["Berlin", "95, 10", "https://example.org/a,b"] {
            assert_eq!(parse_place(source), None, "{source}");
        }
    }
}

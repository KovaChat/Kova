use std::ops::Range;

use gpui::{App, KeyBinding, actions};

pub const CONTEXT: &str = "EmojiComplete";

actions!(
    emoji_complete,
    [
        CompleteNext,
        CompletePrevious,
        CompleteAccept,
        CompleteDismiss
    ]
);

pub fn bind_keys(cx: &mut App) {
    let context = format!("{CONTEXT} > TextInput");
    let context = Some(context.as_str());
    cx.bind_keys([
        KeyBinding::new("down", CompleteNext, context),
        KeyBinding::new("up", CompletePrevious, context),
        KeyBinding::new("tab", CompleteAccept, context),
        KeyBinding::new("enter", CompleteAccept, context),
        KeyBinding::new("escape", CompleteDismiss, context),
    ]);
}

pub struct Completion<T> {
    pub range: Range<usize>,
    pub items: Vec<T>,
    pub selected: usize,
}

impl<T> Completion<T> {
    pub fn step(&mut self, forward: bool) {
        let count = self.items.len();
        if count > 0 {
            self.selected = if forward {
                (self.selected + 1) % count
            } else {
                (self.selected + count - 1) % count
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use kova_core::Emoji;

    use super::*;

    #[test]
    fn selection_wraps_both_ways() {
        let mut completion = Completion {
            range: 0..0,
            items: vec![Emoji::from_key("a", None), Emoji::from_key("b", None)],
            selected: 0,
        };
        completion.step(false);
        assert_eq!(completion.selected, 1);
        completion.step(true);
        assert_eq!(&*completion.items[completion.selected].key, "a");
    }
}

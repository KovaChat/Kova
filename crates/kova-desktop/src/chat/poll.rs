use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Entity, Focusable, ScrollHandle, SharedString, Subscription, Window,
    div, prelude::*,
};
use kova_core::{MAX_POLL_ANSWERS, MIN_POLL_ANSWERS, MessageId, PollCommand, ThreadCommand};

use crate::{
    icons,
    input::{Submitted, TextInput},
    ui::switch,
};

use super::{ChatView, dock::Dock, server::form};

const GAP: f32 = 8.0;
const OPTION_GAP: f32 = 20.0;
const ANSWERS_HEIGHT: f32 = 208.0;
const QUESTION_PLACEHOLDER: &str = "What do you want to ask?";
const ANSWER_PLACEHOLDER: &str = "An answer";
const MORE_PLACEHOLDER: &str = "Another answer, if you want one";
const EDIT_WARNING: &str = "Votes that are already in can get lost when you change the answers.";

pub struct Poll {
    question: Entity<TextInput>,
    answers: Vec<Entity<TextInput>>,
    scroll: ScrollHandle,
    several: bool,
    hidden: bool,
    editing: Option<MessageId>,
    _subscriptions: Vec<Subscription>,
}

impl ChatView {
    pub fn open_poll(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) {
        if question.is_empty()
            && let Some(poll) = self.poll().filter(|poll| poll.editing.is_none())
        {
            let focus = poll.question.focus_handle(cx);
            window.focus(&focus, cx);
            return;
        }
        let poll = Poll::new(question, &[], None, window, cx);
        self.show_poll(poll, window, cx);
    }

    pub fn edit_poll(
        &mut self,
        id: MessageId,
        question: &str,
        answers: &[SharedString],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let poll = Poll::new(question, answers, Some(id), window, cx);
        self.show_poll(poll, window, cx);
    }

    fn show_poll(&mut self, poll: Poll, window: &mut Window, cx: &mut Context<Self>) {
        let focus = poll.first_empty(cx).unwrap_or(&poll.question);
        let focus = focus.focus_handle(cx);
        window.focus(&focus, cx);
        self.refocus_composer = false;
        self.dock = Some(Dock::Poll(poll));
        cx.notify();
    }

    fn poll(&mut self) -> Option<&mut Poll> {
        match &mut self.dock {
            Some(Dock::Poll(poll)) => Some(poll),
            _ => None,
        }
    }

    fn poll_typed(
        &mut self,
        input: &Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(poll) = self.poll()
            && poll.answers.last() == Some(input)
            && !input.read(cx).text().trim().is_empty()
            && poll.answers.len() < MAX_POLL_ANSWERS
        {
            poll.push_answer("", window, cx);
            poll.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    fn submit_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dock::Poll(poll)) = &self.dock else {
            return;
        };
        let Some((question, answers)) = poll.content(cx) else {
            if let Some(empty) = poll.first_empty(cx) {
                let focus = empty.focus_handle(cx);
                window.focus(&focus, cx);
            }
            return;
        };
        if let Some(id) = poll.editing.clone() {
            self.client.poll(PollCommand::Edit {
                id,
                question,
                answers,
            });
        } else {
            let command = PollCommand::Create {
                question,
                max_choices: if poll.several {
                    u32::try_from(answers.len()).unwrap_or(1)
                } else {
                    1
                },
                answers,
                hidden_until_end: poll.hidden,
            };
            if self.composing_in_thread() {
                self.client.thread(ThreadCommand::Poll(command));
            } else {
                self.client.poll(command);
            }
        }
        self.close_dock(cx);
    }
}

impl Poll {
    fn new(
        question: &str,
        answers: &[SharedString],
        editing: Option<MessageId>,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(QUESTION_PLACEHOLDER, false, cx));
        input.update(cx, |input, cx| input.set_text(question, window, cx));
        let mut poll = Self {
            question: input.clone(),
            answers: Vec::new(),
            scroll: ScrollHandle::new(),
            several: false,
            hidden: false,
            editing,
            _subscriptions: Vec::new(),
        };
        poll.watch(&input, window, cx);
        for answer in answers {
            poll.push_answer(answer, window, cx);
        }
        while poll.answers.len() < MIN_POLL_ANSWERS {
            poll.push_answer("", window, cx);
        }
        if !answers.is_empty() && poll.answers.len() < MAX_POLL_ANSWERS {
            poll.push_answer("", window, cx);
        }
        poll
    }

    pub fn title(&self) -> &'static str {
        if self.editing.is_some() {
            "Editing poll"
        } else {
            "New poll"
        }
    }

    pub fn inputs(&self) -> impl Iterator<Item = &Entity<TextInput>> {
        std::iter::once(&self.question).chain(&self.answers)
    }

    fn watch(
        &mut self,
        input: &Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) {
        self._subscriptions.extend([
            cx.observe_in(input, window, |this, input, window, cx| {
                this.poll_typed(&input, window, cx)
            }),
            cx.subscribe_in(input, window, |this, _, _: &Submitted, window, cx| {
                this.submit_poll(window, cx)
            }),
        ]);
    }

    fn push_answer(&mut self, text: &str, window: &mut Window, cx: &mut Context<ChatView>) {
        let placeholder = if self.answers.len() < MIN_POLL_ANSWERS {
            ANSWER_PLACEHOLDER
        } else {
            MORE_PLACEHOLDER
        };
        let input = cx.new(|cx| TextInput::new(placeholder, false, cx));
        if !text.is_empty() {
            input.update(cx, |input, cx| input.set_text(text, window, cx));
        }
        self.watch(&input, window, cx);
        self.answers.push(input);
    }

    fn first_empty(&self, cx: &App) -> Option<&Entity<TextInput>> {
        self.inputs()
            .take(1 + MIN_POLL_ANSWERS)
            .find(|input| input.read(cx).text().trim().is_empty())
    }

    fn content(&self, cx: &App) -> Option<(String, Vec<String>)> {
        content(
            self.question.read(cx).text(),
            self.answers.iter().map(|input| input.read(cx).text()),
        )
    }

    pub fn render(&self, cx: &mut Context<ChatView>) -> AnyElement {
        let create = self.editing.is_none();
        let removable = self.answers.len() > MIN_POLL_ANSWERS;
        let last = self.answers.len() - 1;
        let answers = div()
            .id("poll-answers")
            .flex()
            .flex_col()
            .gap(px(GAP))
            .max_h(px(ANSWERS_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(self.answers.iter().enumerate().map(|(index, input)| {
                let spare = index == last && input.read(cx).text().is_empty();
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(GAP))
                    .child(div().flex_1().min_w_0().child(input.clone()))
                    .when(removable && !spare, |this| {
                        this.child(form::icon_button(
                            ("remove-answer", index),
                            icons::CLOSE,
                            "Remove this answer",
                            true,
                            Box::new(move |this, _, _| {
                                if let Some(poll) = this.poll() {
                                    poll.answers.remove(index);
                                }
                            }),
                            cx,
                        ))
                    })
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(self.question.clone())
            .child(answers)
            .when(!create, |this| this.child(form::help(EDIT_WARNING)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(OPTION_GAP))
                    .gap_y(px(GAP))
                    .when(create, |this| {
                        this.child(option(
                            "poll-several",
                            "Several answers",
                            self.several,
                            |poll| &mut poll.several,
                            cx,
                        ))
                        .child(option(
                            "poll-hidden",
                            "Hide results until it ends",
                            self.hidden,
                            |poll| &mut poll.hidden,
                            cx,
                        ))
                    })
                    .child(div().flex_1())
                    .child(form::button(
                        "poll-create",
                        if create { "Create poll" } else { "Save" },
                        true,
                        self.content(cx).is_some(),
                        Box::new(|this, window, cx| this.submit_poll(window, cx)),
                        cx,
                    )),
            )
            .into_any_element()
    }
}

fn option(
    id: &'static str,
    label: &'static str,
    on: bool,
    field: fn(&mut Poll) -> &mut bool,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .child(switch(id, on).on_click(cx.listener(move |this, _, _, cx| {
            if let Some(poll) = this.poll() {
                *field(poll) = !on;
                cx.notify();
            }
        })))
        .child(form::label(label))
        .into_any_element()
}

fn content<'a>(
    question: &str,
    answers: impl Iterator<Item = &'a str>,
) -> Option<(String, Vec<String>)> {
    let question = question.trim().to_owned();
    let answers: Vec<String> = answers
        .map(|answer| answer.trim().to_owned())
        .filter(|answer| !answer.is_empty())
        .collect();
    (!question.is_empty() && answers.len() >= MIN_POLL_ANSWERS).then_some((question, answers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poll_needs_a_question_and_two_answers_and_skips_empty_ones() {
        let poll = |question, answers: &[&'static str]| content(question, answers.iter().copied());
        assert_eq!(
            poll(" Lunch? ", &["Pizza", " ", "Soup ", ""]),
            Some(("Lunch?".into(), vec!["Pizza".into(), "Soup".into()]))
        );
        assert_eq!(poll("", &["Pizza", "Soup"]), None);
        assert_eq!(poll("Lunch?", &["Pizza", " "]), None);
    }
}

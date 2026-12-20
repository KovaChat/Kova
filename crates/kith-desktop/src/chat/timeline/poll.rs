use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, relative, rgb};
use kith_core::{MessageId, Poll, PollCommand};

use crate::{icons, theme, ui::radio};

use super::super::ChatView;

const WIDTH: f32 = 420.0;
const TOP: f32 = 4.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 8.0;
const ICON_DROP: f32 = 2.0;
const ANSWER_HEIGHT: f32 = 36.0;
const CHECKBOX_SIZE: f32 = 18.0;

pub struct PollRow {
    question: SharedString,
    answers: Vec<AnswerRow>,
    footer: SharedString,
    votes: SharedString,
    ended: bool,
    results: bool,
    max_choices: usize,
}

struct AnswerRow {
    id: Arc<str>,
    text: SharedString,
    count: SharedString,
    share: f32,
    mine: bool,
    leading: bool,
}

impl PollRow {
    pub fn answers(&self) -> Vec<SharedString> {
        self.answers
            .iter()
            .map(|answer| answer.text.clone())
            .collect()
    }

    pub fn is_open(&self) -> bool {
        !self.ended
    }

    pub fn question(&self) -> SharedString {
        self.question.clone()
    }

    pub fn new(poll: Poll) -> Self {
        let voted = poll.answers.iter().any(|answer| answer.mine);
        let most = poll
            .answers
            .iter()
            .map(|answer| answer.votes)
            .max()
            .unwrap_or(0);
        let total: usize = poll.answers.iter().map(|answer| answer.votes).sum();
        let votes = match poll.voters {
            1 => "1 vote".to_string(),
            count => format!("{count} votes"),
        };
        let footer = match (poll.ended, voted, poll.disclosed) {
            (true, _, _) => format!("{votes}. The poll has ended."),
            (false, true, _) => format!("{votes}. Click your answer again to take it back."),
            (false, false, _) if poll.max_choices > 1 => {
                format!("{votes}. Choose up to {} answers.", poll.max_choices)
            }
            (false, false, true) => format!("{votes}. Vote to see the results."),
            (false, false, false) => format!("{votes}. Results show when the poll ends."),
        };
        Self {
            question: poll.question.to_string().into(),
            max_choices: poll.max_choices as usize,
            results: poll.ended || (voted && poll.disclosed),
            answers: poll
                .answers
                .into_iter()
                .map(|answer| AnswerRow {
                    count: answer.votes.to_string().into(),
                    share: if total == 0 {
                        0.0
                    } else {
                        answer.votes as f32 / total as f32
                    },
                    leading: poll.ended && most > 0 && answer.votes == most,
                    mine: answer.mine,
                    text: answer.text.to_string().into(),
                    id: answer.id,
                })
                .collect(),
            footer: footer.into(),
            votes: format!("{votes}.").into(),
            ended: poll.ended,
        }
    }
}

impl PollRow {
    fn chosen_after(&self, clicked: usize) -> Option<Vec<Arc<str>>> {
        let chosen: Vec<Arc<str>> = self
            .answers
            .iter()
            .enumerate()
            .filter(|(index, answer)| {
                if *index == clicked {
                    !answer.mine
                } else {
                    self.max_choices > 1 && answer.mine
                }
            })
            .map(|(_, answer)| answer.id.clone())
            .collect();
        (chosen.len() <= self.max_choices.max(1)).then_some(chosen)
    }
}

pub fn render(
    view: &ChatView,
    poll: &PollRow,
    id: &MessageId,
    own: bool,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let may_vote = view.may_here(|rights| rights.vote);
    let may_end = own && !poll.ended && view.may_here(|rights| rights.end_polls);
    let footer = if may_vote || poll.ended {
        &poll.footer
    } else {
        &poll.votes
    };
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .mt(px(TOP))
        .w(px(WIDTH))
        .max_w_full()
        .p(px(PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::SURFACE))
        .child(
            div()
                .flex()
                .gap(px(GAP))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(
                    div()
                        .flex_none()
                        .pt(px(ICON_DROP))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(icons::POLL),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .child(poll.question.clone()),
                ),
        )
        .children(
            poll.answers
                .iter()
                .enumerate()
                .map(|(index, answer)| render_answer(poll, answer, index, id, may_vote, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .child(footer.clone()),
                )
                .when(may_end, |this| {
                    let id = id.clone();
                    this.child(
                        div()
                            .id("end-poll")
                            .flex_none()
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .cursor_pointer()
                            .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                            .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.ask_end_poll(id.clone(), cx)
                                }),
                            )
                            .child("End poll"),
                    )
                }),
        )
        .into_any_element()
}

fn render_answer(
    poll: &PollRow,
    answer: &AnswerRow,
    index: usize,
    id: &MessageId,
    may_vote: bool,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let bar = if answer.mine || answer.leading {
        theme::SELECTED
    } else {
        theme::LINE
    };
    let vote = poll.chosen_after(index).filter(|_| !poll.ended && may_vote);
    let id = id.clone();
    div()
        .id(("poll-answer", index))
        .relative()
        .flex()
        .items_center()
        .gap(px(GAP))
        .min_h(px(ANSWER_HEIGHT))
        .px(px(PADDING))
        .py(px(GAP))
        .rounded(px(theme::RADIUS))
        .overflow_hidden()
        .bg(rgb(theme::FIELD))
        .when_some(vote, |this, answers| {
            this.cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SELECTED)))
                .on_click(cx.listener(move |this, _, _, _| {
                    this.client.poll(PollCommand::Vote {
                        id: id.clone(),
                        answers: answers.clone(),
                    })
                }))
        })
        .when(poll.results, |this| {
            this.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(relative(answer.share))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(bar)),
            )
        })
        .child(div().relative().flex_none().child(marker(poll, answer)))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .text_color(rgb(if answer.mine {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT
                }))
                .child(answer.text.clone()),
        )
        .when(poll.results, |this| {
            this.child(
                div()
                    .relative()
                    .flex_none()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child(answer.count.clone()),
            )
        })
        .into_any_element()
}

fn marker(poll: &PollRow, answer: &AnswerRow) -> AnyElement {
    if poll.max_choices <= 1 {
        return radio(answer.mine).into_any_element();
    }
    let (icon, color) = if answer.mine {
        (icons::CHECKBOX_CHECKED, theme::ACCENT)
    } else {
        (icons::CHECKBOX, theme::DIM)
    };
    div()
        .text_color(rgb(color))
        .child(icon.size(CHECKBOX_SIZE))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use kith_core::PollAnswer;

    use super::*;

    fn answer(id: &str, votes: usize, mine: bool) -> PollAnswer {
        PollAnswer {
            id: id.into(),
            text: id.into(),
            votes,
            mine,
        }
    }

    #[test]
    fn results_show_after_voting_or_ending_and_split_by_share() {
        let poll = |ended, mine| Poll {
            question: "Lunch?".into(),
            answers: vec![answer("a", 3, mine), answer("b", 1, false)],
            voters: 4,
            ended,
            disclosed: true,
            max_choices: 1,
        };
        assert!(!PollRow::new(poll(false, false)).results);
        let voted = PollRow::new(poll(false, true));
        assert!(voted.results);
        assert_eq!(voted.answers[0].share, 0.75);
        assert!(!voted.answers[0].leading);
        let ended = PollRow::new(poll(true, false));
        assert!(ended.results && ended.answers[0].leading && !ended.answers[1].leading);
    }

    #[test]
    fn clicks_replace_single_answers_and_toggle_several() {
        let poll = |max_choices, mine: [bool; 3]| {
            let answers = ["a", "b", "c"]
                .iter()
                .zip(mine)
                .map(|(id, mine)| answer(id, 1, mine))
                .collect();
            PollRow::new(Poll {
                question: "Lunch?".into(),
                answers,
                voters: 1,
                ended: false,
                disclosed: true,
                max_choices,
            })
        };
        let after = |poll: PollRow, index| {
            poll.chosen_after(index).map(|chosen| {
                chosen
                    .iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join("")
            })
        };
        assert_eq!(after(poll(1, [true, false, false]), 1).unwrap(), "b");
        assert_eq!(after(poll(1, [true, false, false]), 0).unwrap(), "");
        assert_eq!(after(poll(2, [true, false, false]), 1).unwrap(), "ab");
        assert_eq!(after(poll(2, [true, true, false]), 2), None);
        assert_eq!(after(poll(2, [true, true, false]), 0).unwrap(), "b");
    }
}

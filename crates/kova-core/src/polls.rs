use std::{fmt, sync::Arc};

use matrix_sdk::room::edit::EditedContent;
use matrix_sdk::ruma::{
    UInt, UserId,
    events::{
        AnyMessageLikeEventContent,
        poll::{
            start::PollKind,
            unstable_end::UnstablePollEndEventContent,
            unstable_response::UnstablePollResponseEventContent,
            unstable_start::{
                NewUnstablePollStartEventContent, UnstablePollAnswer, UnstablePollAnswers,
                UnstablePollStartContentBlock, UnstablePollStartEventContent,
            },
        },
    },
};
use matrix_sdk_ui::timeline::{
    MsgLikeKind, PollState, Timeline, TimelineEventItemId, TimelineItemContent,
};
use rustc_hash::FxHashSet;

use crate::MessageId;
use crate::one_line::name_or;

pub const MIN_POLL_ANSWERS: usize = 2;
pub const MAX_POLL_ANSWERS: usize = 20;
const ENDED_TEXT: &str = "The poll has ended.";

const UNTITLED: &str = "Poll without a question";
const BLANK_ANSWER: &str = "Blank answer";

#[derive(Clone, Debug)]
pub struct Poll {
    pub question: Arc<str>,
    pub answers: Vec<PollAnswer>,
    pub voters: usize,
    pub ended: bool,
    pub disclosed: bool,
    pub max_choices: u32,
}

#[derive(Clone, Debug)]
pub struct PollAnswer {
    pub id: Arc<str>,
    pub text: Arc<str>,
    pub votes: usize,
    pub mine: bool,
}

#[derive(Debug)]
pub enum PollCommand {
    Create {
        question: String,
        answers: Vec<String>,
        max_choices: u32,
        hidden_until_end: bool,
    },
    Vote {
        id: MessageId,
        answers: Vec<Arc<str>>,
    },
    Edit {
        id: MessageId,
        question: String,
        answers: Vec<String>,
    },
    End(MessageId),
}

impl PollCommand {
    pub(crate) fn message(&self) -> Option<&MessageId> {
        match self {
            Self::Create { .. } => None,
            Self::Vote { id, .. } | Self::Edit { id, .. } | Self::End(id) => Some(id),
        }
    }
}

#[derive(Debug)]
pub(crate) enum PollError {
    NotSent,
    Answers,
    Matrix(matrix_sdk_ui::timeline::Error),
}

impl fmt::Display for PollError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSent => formatter.write_str("the poll is not sent yet"),
            Self::Answers => write!(
                formatter,
                "a poll needs {MIN_POLL_ANSWERS} to {MAX_POLL_ANSWERS} answers"
            ),
            Self::Matrix(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for PollError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Matrix(error) => Some(error),
            _ => None,
        }
    }
}

pub(crate) fn convert(state: &PollState, own_user: &UserId) -> Poll {
    let results = state.results();
    let voters: FxHashSet<_> = results.votes.values().flatten().collect();
    Poll {
        question: name_or(&results.question, UNTITLED),
        answers: results
            .answers
            .iter()
            .map(|answer| {
                let votes = results.votes.get(&answer.id);
                PollAnswer {
                    id: answer.id.as_str().into(),
                    text: name_or(&answer.text, BLANK_ANSWER),
                    votes: votes.map_or(0, Vec::len),
                    mine: votes.is_some_and(|votes| votes.iter().any(|user| user == own_user)),
                }
            })
            .collect(),
        voters: voters.len(),
        ended: results.end_time.is_some(),
        disclosed: results.kind == PollKind::Disclosed,
        max_choices: u32::try_from(results.max_selections).unwrap_or(u32::MAX),
    }
}

pub(crate) async fn send(timeline: &Timeline, command: PollCommand) -> Result<(), PollError> {
    let content: AnyMessageLikeEventContent = match command {
        PollCommand::Create {
            question,
            answers,
            max_choices,
            hidden_until_end,
        } => {
            let mut content = start(question, answers)?;
            content.poll_start.max_selections =
                UInt::from(max_choices.clamp(1, MAX_POLL_ANSWERS as u32));
            if hidden_until_end {
                content.poll_start.kind = PollKind::Undisclosed;
            }
            UnstablePollStartEventContent::from(content).into()
        }
        PollCommand::Vote { id, answers } => UnstablePollResponseEventContent::new(
            answers
                .into_iter()
                .map(|answer| answer.to_string())
                .collect(),
            event_id(&id)?,
        )
        .into(),
        PollCommand::Edit {
            id,
            question,
            answers,
        } => {
            let item = crate::timeline::find(timeline, &id).await;
            if let Some(TimelineItemContent::MsgLike(content)) =
                item.as_ref().map(|item| item.content())
                && let MsgLikeKind::Poll(poll) = &content.kind
                && offers(poll, &question, &answers)
            {
                return Ok(());
            }
            let fallback_text = fallback_text(&question, &answers);
            let new_content = start(question, answers)?.poll_start;
            let edited = EditedContent::PollStart {
                fallback_text,
                new_content,
            };
            return timeline
                .edit(&id.0, edited)
                .await
                .map_err(PollError::Matrix);
        }
        PollCommand::End(id) => UnstablePollEndEventContent::new(ENDED_TEXT, event_id(&id)?).into(),
    };
    timeline
        .send(content)
        .await
        .map(drop)
        .map_err(PollError::Matrix)
}

fn offers(poll: &PollState, question: &str, answers: &[String]) -> bool {
    let poll = poll.results();
    *name_or(&poll.question, UNTITLED) == *question
        && poll
            .answers
            .iter()
            .map(|answer| name_or(&answer.text, BLANK_ANSWER))
            .eq(answers.iter().map(|answer| Arc::from(answer.as_str())))
}

fn event_id(id: &MessageId) -> Result<matrix_sdk::ruma::OwnedEventId, PollError> {
    match &id.0 {
        TimelineEventItemId::EventId(event_id) => Ok(event_id.clone()),
        TimelineEventItemId::TransactionId(_) => Err(PollError::NotSent),
    }
}

fn start(
    question: String,
    answers: Vec<String>,
) -> Result<NewUnstablePollStartEventContent, PollError> {
    if !(MIN_POLL_ANSWERS..=MAX_POLL_ANSWERS).contains(&answers.len()) {
        return Err(PollError::Answers);
    }
    let fallback = fallback_text(&question, &answers);
    let answers: Vec<UnstablePollAnswer> = answers
        .into_iter()
        .enumerate()
        .map(|(index, text)| UnstablePollAnswer::new((index + 1).to_string(), text))
        .collect();
    let answers = UnstablePollAnswers::try_from(answers).map_err(|_| PollError::Answers)?;
    let mut block = UnstablePollStartContentBlock::new(question, answers);
    block.kind = PollKind::Disclosed;
    Ok(NewUnstablePollStartEventContent::plain_text(
        fallback, block,
    ))
}

fn fallback_text(question: &str, answers: &[String]) -> String {
    let mut text = question.to_string();
    for (index, answer) in answers.iter().enumerate() {
        text.push_str(&format!("\n{}. {answer}", index + 1));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polls_need_two_to_twenty_answers_and_list_them_in_the_fallback() {
        assert!(start("Lunch?".into(), vec!["Pizza".into()]).is_err());
        assert!(start("Lunch?".into(), vec!["x".into(); MAX_POLL_ANSWERS + 1]).is_err());
        assert!(start("Lunch?".into(), vec!["Pizza".into(), "Sushi".into()]).is_ok());
        assert_eq!(
            fallback_text("Lunch?", &["Pizza".into(), "Sushi".into()]),
            "Lunch?\n1. Pizza\n2. Sushi"
        );
    }
}

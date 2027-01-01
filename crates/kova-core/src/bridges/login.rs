use std::sync::Arc;

use kova_platform::time::{Instant, sleep_until};
use matrix_sdk::ruma::OwnedEventId;
use qrcode::{Color, QrCode};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::{Error, QrImage};

use super::{
    BridgeStep,
    chat::{ACTION, ANSWER_TIME, Chat, Said, no_answer},
    directory::Service,
    replies::{self, Question, Reply},
};

const CANCEL: &str = "cancel";
const NEEDS_BROWSER: &str = "This login needs a web page that Kova can't open. Try another way.";
const STILL_BUSY: &str = "Another login is still running. Wait a minute and try again.";
const UNREADABLE_CODE: &str = "The bridge sent a QR code that Kova can't show.";

pub(super) enum Ended {
    Connected,
    Cancelled,
    Refused(Arc<str>),
}

pub(super) async fn run(
    chat: &mut Chat,
    service: &Service,
    method: &str,
    answers: &mut UnboundedReceiver<String>,
    show: impl Fn(BridgeStep),
) -> Result<Ended, Error> {
    let command = format!("login {method}");
    let mut sent = Vec::new();
    chat.ask(&command).await?;
    let ended = follow(chat, service, &command, answers, &mut sent, show).await;
    if !matches!(ended, Ok(Ended::Connected)) {
        let _ = chat.say(CANCEL).await;
        chat.settle().await;
    }
    chat.forget(&sent).await;
    ended
}

async fn follow(
    chat: &mut Chat,
    service: &Service,
    command: &str,
    answers: &mut UnboundedReceiver<String>,
    sent: &mut Vec<OwnedEventId>,
    show: impl Fn(BridgeStep),
) -> Result<Ended, Error> {
    let mut deadline = Some(Instant::now() + ANSWER_TIME);
    let mut note: Arc<str> = "".into();
    let mut asked: Option<Question> = None;
    let mut restarted = false;
    loop {
        let said = tokio::select! {
            said = chat.next() => said,
            answer = answers.recv() => {
                let Some(answer) = answer else {
                    return Ok(Ended::Cancelled);
                };
                sent.push(chat.say(answer.trim()).await?);
                note = "".into();
                deadline = Some(Instant::now() + ANSWER_TIME);
                show(BridgeStep::Working);
                continue;
            }
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                return Err(no_answer());
            }
        };
        let step = match said {
            Said::Deleted if deadline.is_none() && asked.is_none() => {
                deadline = Some(Instant::now() + ANSWER_TIME);
                show(BridgeStep::Working);
                continue;
            }
            Said::Deleted => continue,
            Said::Message(message) => match replies::read(&message) {
                Reply::Connected => return Ok(Ended::Connected),
                Reply::NeedsBrowser => return Ok(Ended::Refused(NEEDS_BROWSER.into())),
                Reply::Failed(reason) => return Ok(Ended::Refused(reason)),
                Reply::Busy if restarted => return Ok(Ended::Refused(STILL_BUSY.into())),
                Reply::Busy => {
                    restarted = true;
                    chat.ask(CANCEL).await?;
                    chat.answer().await?;
                    chat.ask(command).await?;
                    continue;
                }
                Reply::Note(text) => {
                    note = text;
                    continue;
                }
                Reply::Scan(code) => {
                    asked = None;
                    BridgeStep::Scan {
                        image: draw(&code)?,
                        hint: service.scan_hint.into(),
                    }
                }
                Reply::Code(code) => {
                    asked = None;
                    BridgeStep::ShowCode {
                        code,
                        hint: std::mem::take(&mut note),
                    }
                }
                Reply::Question(question) => {
                    let step = ask(&question, &std::mem::take(&mut note));
                    asked = Some(question);
                    step
                }
                Reply::WrongAnswer(problem) => match &asked {
                    Some(question) => ask(question, &problem),
                    None => return Ok(Ended::Refused(problem)),
                },
            },
        };
        deadline = None;
        show(step);
    }
}

fn ask(question: &Question, note: &str) -> BridgeStep {
    let hint = format!("{note}\n{}", question.hint);
    BridgeStep::Ask {
        title: question.title.clone(),
        hint: hint.trim().into(),
        choices: question.choices.clone(),
        secret: question.secret,
    }
}

fn draw(code: &str) -> Result<QrImage, Error> {
    let code = QrCode::new(code).map_err(|_| Error::Refused {
        action: ACTION,
        reason: UNREADABLE_CODE,
    })?;
    Ok(QrImage {
        width: code.width(),
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color == Color::Dark)
            .collect(),
    })
}

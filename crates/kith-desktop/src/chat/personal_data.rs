use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{AnyElement, Context, Entity, FocusHandle, KeyDownEvent, Window, div, prelude::*};
use kith_core::{PersonalData, PersonalDataChoice, TransferCommand, UploadSource, personal_data};

use crate::{
    files,
    input::TextInput,
    settings::{self, Settings},
    ui::{ButtonKind, button},
};

use super::{ChatView, attachments::PersonalFiles, dialog};

const GAP: f32 = 8.0;
const NOT_REMOVABLE: &str = "Kith can't remove it.";

enum Held {
    Message {
        composer: Entity<TextInput>,
        room_id: Arc<str>,
        thread: Option<Arc<str>>,
    },
    Directly {
        user_id: Arc<str>,
        paths: Vec<PathBuf>,
    },
}

pub struct PersonalQuestion {
    files: PersonalFiles,
    held: Held,
    marked: Option<usize>,
    pub focus: FocusHandle,
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Remove,
    AlwaysRemove,
    Keep,
}

impl Answer {
    fn label(self, data: &PersonalData) -> &'static str {
        match (self, data.location) {
            (Self::Remove, true) => "Remove location data",
            (Self::Remove, false) => "Remove personal data",
            (Self::AlwaysRemove, true) => "Always remove location data",
            (Self::AlwaysRemove, false) => "Always remove personal data",
            (Self::Keep, true) => "Keep location data",
            (Self::Keep, false) => "Keep personal data",
        }
    }
}

impl PersonalQuestion {
    fn answers(&self) -> &'static [Answer] {
        if self.files.data.removable {
            &[Answer::Remove, Answer::AlwaysRemove, Answer::Keep]
        } else {
            &[Answer::Keep]
        }
    }

    fn title(&self) -> &'static str {
        match (self.files.count > 1, self.files.data.location) {
            (false, true) => "This file contains location data",
            (true, true) => "These files contain location data",
            (false, false) => "This file contains personal data",
            (true, false) => "These files contain personal data",
        }
    }

    fn hint(&self) -> String {
        let directly = matches!(self.held, Held::Directly { .. });
        let several = self.files.count > 1;
        let text = match (self.files.data.location, directly, several) {
            (true, false, false) => "Everybody in the room can find out where it was taken.",
            (true, false, true) => "Everybody in the room can find out where they were taken.",
            (true, true, false) => "Whoever gets it can find out where it was taken.",
            (true, true, true) => "Whoever gets them can find out where they were taken.",
            (false, _, false) => "It holds a name or a serial number that can lead back to you.",
            (false, _, true) => "They hold a name or a serial number that can lead back to you.",
        };
        if self.files.data.removable {
            text.to_owned()
        } else {
            format!("{text} {NOT_REMOVABLE}")
        }
    }
}

fn choice(
    files: Option<PersonalFiles>,
    cx: &Context<ChatView>,
) -> Result<Option<PersonalDataChoice>, PersonalFiles> {
    match files {
        None => Ok(None),
        Some(files)
            if files.data.removable && cx.global::<Settings>().always_remove_location_data =>
        {
            Ok(Some(PersonalDataChoice::Remove))
        }
        Some(files) => Err(files),
    }
}

impl ChatView {
    pub fn personal_choice(
        &mut self,
        composer: &Entity<TextInput>,
        cx: &mut Context<Self>,
    ) -> Option<Option<PersonalDataChoice>> {
        let files = match choice(self.pending_personal_data(), cx) {
            Ok(choice) => return Some(choice),
            Err(files) => files,
        };
        let room_id = self.open_room.as_ref()?.id.clone();
        let held = Held::Message {
            composer: composer.clone(),
            room_id,
            thread: self.active_thread(),
        };
        self.ask_personal_data(files, held, cx);
        None
    }

    pub fn pick_to_send(&mut self, user_id: Arc<str>, cx: &mut Context<Self>) {
        files::pick_one("Send", cx, move |this, path, cx| {
            this.send_directly(user_id, vec![path], cx);
        });
    }

    pub fn send_directly(
        &mut self,
        user_id: Arc<str>,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let sources: Vec<_> = paths.iter().cloned().map(UploadSource::Path).collect();
        let check = cx
            .background_spawn(async move { PersonalFiles::sum(sources.iter().map(personal_data)) });
        cx.spawn(async move |this, cx| {
            let files = check.await;
            let _ = this.update(cx, |this, cx| match choice(files, cx) {
                Ok(choice) => this.offer_files(&user_id, paths, choice),
                Err(files) => {
                    this.ask_personal_data(files, Held::Directly { user_id, paths }, cx);
                }
            });
        })
        .detach();
    }

    fn offer_files(
        &self,
        user_id: &Arc<str>,
        paths: Vec<PathBuf>,
        choice: Option<PersonalDataChoice>,
    ) {
        for path in paths {
            self.transfer(TransferCommand::Send {
                user_id: user_id.clone(),
                path,
                personal_data: choice,
            });
        }
    }

    fn ask_personal_data(&mut self, files: PersonalFiles, held: Held, cx: &mut Context<Self>) {
        self.personal_question = Some(PersonalQuestion {
            marked: files.data.removable.then_some(0),
            files,
            held,
            focus: cx.focus_handle(),
        });
        cx.notify();
    }

    fn answer_personal_data(
        &mut self,
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(question) = self.personal_question.take() else {
            return;
        };
        self.refocus_composer = true;
        cx.notify();
        if answer == Answer::AlwaysRemove
            && let Err(error) =
                settings::change(|settings| settings.always_remove_location_data = true, cx)
        {
            self.composer_error = Some(error.into());
        }
        let choice = match answer {
            Answer::Remove | Answer::AlwaysRemove => PersonalDataChoice::Remove,
            Answer::Keep => PersonalDataChoice::Keep,
        };
        match question.held {
            Held::Directly { user_id, paths } => self.offer_files(&user_id, paths, Some(choice)),
            Held::Message {
                composer,
                room_id,
                thread,
            } => {
                let same_place = self.active_thread() == thread
                    && self
                        .open_room
                        .as_ref()
                        .is_some_and(|room| room.id == room_id);
                if same_place && self.may_write() {
                    self.send_files(&composer, Some(choice), window, cx);
                }
            }
        }
    }

    fn personal_data_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(question) = &mut self.personal_question else {
            return;
        };
        let answers = question.answers();
        let back = match event.keystroke.key.as_str() {
            "enter" => {
                if let Some(answer) = question.marked.and_then(|marked| answers.get(marked)) {
                    self.answer_personal_data(*answer, window, cx);
                }
                cx.stop_propagation();
                return;
            }
            "tab" => event.keystroke.modifiers.shift,
            "up" => true,
            "down" => false,
            _ => return,
        };
        question.marked = Some(match question.marked {
            None => 0,
            Some(marked) if back => (marked + answers.len() - 1) % answers.len(),
            Some(marked) => (marked + 1) % answers.len(),
        });
        cx.stop_propagation();
        cx.notify();
    }

    pub fn render_personal_question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let question = self.personal_question.as_ref()?;
        let body = div()
            .track_focus(&question.focus)
            .on_key_down(cx.listener(Self::personal_data_key))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(
                question
                    .answers()
                    .iter()
                    .enumerate()
                    .map(|(index, answer)| {
                        let kind = if question.marked == Some(index) {
                            ButtonKind::Primary
                        } else {
                            ButtonKind::Plain
                        };
                        button(
                            ("personal-data", index),
                            answer.label(&question.files.data),
                            kind,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.answer_personal_data(*answer, window, cx);
                            },
                        ))
                    }),
            )
            .into_any_element();
        Some(dialog::render(
            question.title(),
            body,
            question.hint().into(),
            cx,
        ))
    }
}

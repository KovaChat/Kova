use std::mem::swap;

use gpui::{AnyElement, Context, Entity, ExternalPaths, div, prelude::*};
use kova_core::{Draft, Mention};

use crate::{emoji::Completion, input::TextInput, motion::Glide};

use super::super::{
    ChatView, attachments::Pending, compose::Compose, dock::Dock, mention::Suggestion,
};

pub struct Slot {
    composer: Entity<TextInput>,
    compose: Compose,
    pending: Vec<Pending>,
    dock: Option<Dock>,
    completion: Option<Completion<Suggestion>>,
    mentions: Vec<Mention>,
    saved_draft: Draft,
    bar: Glide,
}

impl Slot {
    pub fn pending(&mut self) -> std::slice::IterMut<'_, Pending> {
        self.pending.iter_mut()
    }

    pub fn new(composer: Entity<TextInput>) -> Self {
        Self {
            composer,
            compose: Compose::New,
            pending: Vec::new(),
            dock: None,
            completion: None,
            mentions: Vec::new(),
            saved_draft: Draft::default(),
            bar: Glide::resting(0.0),
        }
    }

    pub fn bar(&mut self) -> (&mut Glide, &Compose) {
        (&mut self.bar, &self.compose)
    }
}

impl ChatView {
    pub fn activate_thread(&mut self, active: bool, cx: &mut Context<Self>) {
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| thread.active != active)
        {
            self.store_draft(cx);
            self.add_menu = false;
            self.toggle_active_composer();
            let composer = self.composer.clone();
            self.gifs.update(cx, |gifs, _| gifs.follow(composer));
            cx.notify();
        }
    }

    pub fn has_inactive_composer(&self, thread_id: Option<&str>) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| thread_id.is_none_or(|id| *thread.root_id == *id))
    }

    pub fn toggle_active_composer(&mut self) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        thread.active = !thread.active;
        let slot = &mut thread.slot;
        swap(&mut self.composer, &mut slot.composer);
        swap(&mut self.compose, &mut slot.compose);
        swap(&mut self.pending, &mut slot.pending);
        swap(&mut self.dock, &mut slot.dock);
        swap(&mut self.completion, &mut slot.completion);
        swap(&mut self.saved_draft, &mut slot.saved_draft);
        swap(&mut self.bar, &mut slot.bar);
        let stashed = std::mem::take(&mut slot.mentions);
        let drafted = self.take_mentions();
        if let Some(thread) = &mut self.thread {
            thread.slot.mentions = drafted;
        }
        for mention in stashed {
            self.draft_mention(mention);
        }
    }

    pub fn render_pane_composer(&mut self, thread: bool, cx: &mut Context<Self>) -> AnyElement {
        let inactive = self.thread.is_some() && self.composing_in_thread() != thread;
        if inactive {
            self.toggle_active_composer();
        }
        let composer = self.render_composer(!inactive, cx);
        if inactive {
            self.toggle_active_composer();
        }
        div()
            .id(if thread {
                "thread-composer"
            } else {
                "room-composer"
            })
            .capture_any_mouse_down(cx.listener(move |this, _, _, cx| {
                if this.composing_in_thread() != thread {
                    this.activate_thread(thread, cx);
                    this.refocus_composer = true;
                }
            }))
            .child(composer)
            .into_any_element()
    }

    pub fn drop_files_in(&mut self, thread: bool, paths: &ExternalPaths, cx: &mut Context<Self>) {
        self.activate_thread(thread, cx);
        self.drop_files(paths, cx);
    }
}

use std::sync::Arc;

use gpui::{App, Context, SystemNotification};
use rustc_hash::FxHashMap;

use super::Post;
use crate::controller::Controller;

type Threads = FxHashMap<Arc<str>, Option<Arc<str>>>;

pub struct Notifier {
    threads: Threads,
}

impl Notifier {
    pub fn new(cx: &mut Context<Controller>) -> Self {
        let controller = cx.weak_entity();
        cx.on_system_notification_response(move |response, cx| {
            let controller = controller.clone();
            let room_id: Arc<str> = response.tag.as_ref().into();
            cx.spawn(async move |cx| {
                let _ = controller.update(cx, |controller, cx| {
                    controller.notification_clicked(room_id, cx)
                });
            })
            .detach();
        });
        Self {
            threads: Threads::default(),
        }
    }

    pub fn take_thread(&mut self, room_id: &str) -> Option<Arc<str>> {
        self.threads.remove(room_id).flatten()
    }

    pub fn withdraw(&mut self, room_id: Arc<str>, cx: &App) {
        self.threads.remove(&room_id);
        cx.dismiss_system_notification(&room_id).detach();
    }

    pub fn post(&mut self, post: Post, cx: &App) {
        drop(post.avatar);
        self.threads.insert(post.room_id.clone(), post.thread_id);
        cx.show_system_notification(SystemNotification {
            tag: post.room_id.into(),
            title: post.title.into(),
            body: post.body.into(),
            actions: Vec::new(),
        });
    }
}

use std::{rc::Rc, sync::Arc};

use gpui::{App, Context};
use kova_platform::page;

use super::Post;
use crate::controller::Controller;

pub struct Notifier {
    clicked: Clicked,
}

type Clicked = Rc<dyn Fn(Arc<str>, Option<Arc<str>>)>;

impl Notifier {
    pub fn new(cx: &mut Context<Controller>) -> Self {
        let (controller, app) = (cx.weak_entity(), cx.to_async());
        let clicked = move |room_id, thread_id| {
            let controller = controller.clone();
            app.spawn(async move |cx| {
                let _ = controller.update(cx, |controller, cx| {
                    controller.open_room(room_id, thread_id, cx)
                });
            })
            .detach();
        };
        Self {
            clicked: Rc::new(clicked),
        }
    }

    pub fn withdraw(&mut self, room_id: Arc<str>, _: &App) {
        page::withdraw(&room_id);
    }

    pub fn post(&mut self, post: Post, _: &App) {
        let (clicked, room_id) = (self.clicked.clone(), post.room_id.clone());
        let icon = post.avatar.as_ref().map(|(_, picture)| &**picture);
        page::notify(&post.room_id, &post.title, &post.body, icon, move || {
            clicked(room_id, post.thread_id)
        });
    }
}

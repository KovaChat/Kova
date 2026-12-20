use std::sync::Arc;

use gpui::{Context, Window};
use kova_core::MediaRef;

use crate::avatar::Avatar;

use super::ChatView;

impl ChatView {
    pub fn profile_loaded(
        &mut self,
        name: Option<Arc<str>>,
        avatar: Option<MediaRef>,
        cx: &mut Context<Self>,
    ) {
        let name = name.unwrap_or_else(|| self.user_id.as_ref().into());
        self.profile = Avatar::new(&self.user_id, avatar);
        self.display_name = name.into();
        cx.notify();
    }

    pub fn avatar_loaded(
        &mut self,
        key: Arc<str>,
        size: u32,
        bytes: Option<Arc<[u8]>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.quote_avatar_loaded(&key, size, bytes.clone(), cx);
        for image in self.avatars.loaded(key, size, bytes.as_deref()) {
            cx.drop_image(image, Some(window));
        }
        cx.notify();
    }
}

use gpui::Context;
use kova_platform::page;

use crate::controller::Controller;

/// A page has no tray, so its tab shows that something waits.
pub struct Tray;

impl Tray {
    pub fn new(_: &mut Context<Controller>) -> Self {
        Self
    }

    pub fn set_attention(&self, attention: bool) {
        page::set_attention(attention);
    }
}

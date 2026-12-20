use std::sync::Arc;

use crate::zoom::px;
use gpui::{Context, ObjectFit, RenderImage, Window, div, prelude::*};
use image::{Frame, RgbaImage};

use crate::ui::picture;

pub struct Picture {
    image: Option<Arc<RenderImage>>,
    radius: f32,
}

impl Picture {
    pub fn new(radius: f32, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            if let Some(image) = this.image.take() {
                cx.drop_image(image, None);
            }
        })
        .detach();
        Self {
            image: None,
            radius,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.image.is_none()
    }

    pub fn show(&mut self, width: u32, height: u32, bgra: Vec<u8>, cx: &mut Context<Self>) {
        let Some(buffer) = RgbaImage::from_raw(width, height, bgra) else {
            return;
        };
        let image = Arc::new(RenderImage::new([Frame::new(buffer)]));
        if let Some(old) = self.image.replace(image) {
            cx.drop_image(old, None);
        }
        cx.notify();
    }
}

impl Render for Picture {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().absolute().inset_0().flex().children(
            self.image
                .clone()
                .map(|image| picture(image, ObjectFit::Contain).rounded(px(self.radius))),
        )
    }
}

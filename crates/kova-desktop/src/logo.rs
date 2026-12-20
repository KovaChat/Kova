use std::sync::{Arc, LazyLock};

use crate::zoom::px;
use gpui::{Image, ImageFormat, Img, img, prelude::*};

const WORDMARK_ASPECT: f32 = 235.0 / 96.0;

static MARK: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg(include_bytes!("../../../assets/kova-mark.svg")));
static WORDMARK: LazyLock<Arc<Image>> =
    LazyLock::new(|| svg(include_bytes!("../../../assets/kova-wordmark.svg")));

fn svg(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
}

pub fn mark(size: f32) -> Img {
    img(MARK.clone()).flex_none().size(px(size))
}

pub fn wordmark(height: f32) -> Img {
    img(WORDMARK.clone())
        .flex_none()
        .h(px(height))
        .w(px(height * WORDMARK_ASPECT))
}

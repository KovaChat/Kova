use gpui::{App, ImageSource, Img, ObjectFit, Window, img, prelude::*};

pub fn picture(image: impl Into<ImageSource>, fit: ObjectFit) -> Img {
    img(image)
        .absolute()
        .inset_0()
        .size_full()
        .max_w_full()
        .max_h_full()
        .object_fit(fit)
}

pub fn skip_missed_frames(window: &Window, cx: &mut App) {
    cx.set_reduce_motion(true);
    window.on_next_frame(|window, _| {
        window.on_next_frame(|_, cx| cx.set_reduce_motion(false));
    });
}

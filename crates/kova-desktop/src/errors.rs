use gpui::SharedString;
use kova_core::Error;

pub fn sentence(error: &Error) -> SharedString {
    error.sentence().into()
}

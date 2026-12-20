use kova_core::phone;

#[uniffi::export]
pub fn camera_frame(nv12: Vec<u8>, width: u32, height: u32, degrees: u32) {
    phone::camera_frame(width, height, degrees, |frame| copy(&nv12, frame));
}

#[uniffi::export]
pub fn screen_frame(rgba: Vec<u8>, width: u32, height: u32) {
    phone::screen_frame(width, height, |frame| copy(&rgba, frame));
}

#[uniffi::export]
pub fn picture(feed_id: String) -> Option<Vec<u8>> {
    phone::with_picture(&feed_id, |picture| picture.pixels.clone())
}

fn copy(from: &[u8], to: &mut [u8]) {
    let length = from.len().min(to.len());
    to[..length].copy_from_slice(&from[..length]);
}

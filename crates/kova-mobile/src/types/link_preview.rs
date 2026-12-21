use super::*;

record! {
    out LinkPreview {
        title: Option<String>,
        author: Option<String>,
        description: Option<String>,
        site: Option<String>,
        image: Option<MediaRef>,
        width: Option<u32>,
        height: Option<u32>,
        video: Option<Video>,
        audio: Option<Audio>,
        action: Option<String>,
    }
}

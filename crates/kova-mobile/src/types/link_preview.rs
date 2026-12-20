use super::*;

record! {
    out LinkPreview {
        title: Option<String>,
        description: Option<String>,
        site: Option<String>,
        image: Option<MediaRef>,
        width: Option<u32>,
        height: Option<u32>,
    }
}

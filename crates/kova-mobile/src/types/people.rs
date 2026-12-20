use super::*;

record! {
    out Person {
        user_id: String,
        name: String,
        avatar: Option<MediaRef>,
    }
}

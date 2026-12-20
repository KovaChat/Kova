use std::collections::HashMap;

use super::MessageId;

record! {
    both PreviewLink {
        url: String,
        pictures: bool,
    }
}

choice! {
    both MediaPreviews {
        Everywhere,
        PrivateRooms,
        Never,
    }
}

choice! {
    both RoomMediaPreviews {
        LikeOthers,
        Show,
        Hide,
    }
}

choice! {
    out MediaVisibility {
        None,
        Shown,
        Hidden,
    }
}

record! {
    out MediaPreviewSettings {
        media: MediaPreviews,
        invite_pictures: bool,
        rooms: HashMap<String, RoomMediaPreviews>,
    }
}

choice! {
    in MediaPreviewCommand {
        SetMedia(value: MediaPreviews),
        SetInvitePictures(value: bool),
        SetRoom { room_id: String, previews: RoomMediaPreviews },
        Show { id: MessageId, show: bool },
    }
}

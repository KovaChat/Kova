choice! {
    both Mention {
        User { user_id: String, name: String },
        Room,
        RoomLink { room_id: String, name: String },
    }
}

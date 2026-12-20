use crate::cross::{FromCore, IntoCore};

use super::*;

macro_rules! pair {
    ($name:ident { $first:ident: $first_type:ty, $second:ident: $second_type:ty }) => {
        #[derive(uniffi::Record)]
        pub struct $name {
            pub $first: $first_type,
            pub $second: $second_type,
        }

        impl<A, B> FromCore<(A, B)> for $name
        where
            $first_type: FromCore<A>,
            $second_type: FromCore<B>,
        {
            fn from_core((first, second): (A, B)) -> Self {
                Self {
                    $first: FromCore::from_core(first),
                    $second: FromCore::from_core(second),
                }
            }
        }

        impl<A, B> IntoCore<(A, B)> for $name
        where
            $first_type: IntoCore<A>,
            $second_type: IntoCore<B>,
        {
            fn into_core(self) -> (A, B) {
                (self.$first.into_core(), self.$second.into_core())
            }
        }
    };
}

pair!(NamePair {
    id: String,
    name: String
});
pair!(RoomCount {
    room_id: String,
    count: u32
});
pair!(EventLevel {
    event: String,
    level: i64
});
pair!(KeyedBytes { key: String, bytes: Vec<u8> });
pair!(FieldValue {
    key: String,
    value: String
});
pair!(EmojiUpload {
    shortcode: String,
    path: String
});
pair!(NamedImage {
    shortcode: String,
    image: ExistingImage
});
pair!(PermissionLevel {
    permission: Permission,
    level: i64
});
pair!(LevelCount {
    level: i64,
    count: u32
});
pair!(FailureCount {
    failure: ImportFailure,
    count: u32
});
pair!(UserPresence {
    user_id: String,
    presence: PresenceInfo
});
pair!(RoomOutcome { room_id: String, problem: Option<Problem> });

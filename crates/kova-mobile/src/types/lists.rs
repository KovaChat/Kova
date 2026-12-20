use kova_core::ListChange;

use crate::cross::FromCore;

use super::*;

macro_rules! changes {
    ($name:ident, $item:ty) => {
        #[derive(uniffi::Enum)]
        pub enum $name {
            Append { values: Vec<$item> },
            Clear,
            PushFront { value: $item },
            PushBack { value: $item },
            PopFront,
            PopBack,
            Insert { index: u32, value: $item },
            Set { index: u32, value: $item },
            Remove { index: u32 },
            Truncate { length: u32 },
            Reset { values: Vec<$item> },
        }

        impl<T> FromCore<ListChange<T>> for $name
        where
            $item: FromCore<T>,
        {
            fn from_core(change: ListChange<T>) -> Self {
                match change {
                    ListChange::Append(values) => Self::Append {
                        values: FromCore::from_core(values),
                    },
                    ListChange::Clear => Self::Clear,
                    ListChange::PushFront(value) => Self::PushFront {
                        value: FromCore::from_core(value),
                    },
                    ListChange::PushBack(value) => Self::PushBack {
                        value: FromCore::from_core(value),
                    },
                    ListChange::PopFront => Self::PopFront,
                    ListChange::PopBack => Self::PopBack,
                    ListChange::Insert { index, value } => Self::Insert {
                        index: FromCore::from_core(index),
                        value: FromCore::from_core(value),
                    },
                    ListChange::Set { index, value } => Self::Set {
                        index: FromCore::from_core(index),
                        value: FromCore::from_core(value),
                    },
                    ListChange::Remove { index } => Self::Remove {
                        index: FromCore::from_core(index),
                    },
                    ListChange::Truncate { length } => Self::Truncate {
                        length: FromCore::from_core(length),
                    },
                    ListChange::Reset(values) => Self::Reset {
                        values: FromCore::from_core(values),
                    },
                }
            }
        }
    };
}

changes!(RoomChange, RoomSummary);
changes!(TimelineChange, TimelineItem);

choice! {
    in ListKind {
        Rooms,
        Messages,
        Thread,
        Pins,
    }
}

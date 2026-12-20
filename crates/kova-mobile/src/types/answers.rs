use crate::cross::FromCore;

use super::*;

macro_rules! answer {
    ($name:ident, $value:ty) => {
        #[derive(uniffi::Enum)]
        pub enum $name {
            Loaded { value: $value },
            Failed { problem: Problem },
        }

        impl<T, E> FromCore<Result<T, E>> for $name
        where
            $value: FromCore<T>,
            Problem: FromCore<E>,
        {
            fn from_core(answer: Result<T, E>) -> Self {
                match answer {
                    Ok(value) => Self::Loaded {
                        value: FromCore::from_core(value),
                    },
                    Err(error) => Self::Failed {
                        problem: FromCore::from_core(error),
                    },
                }
            }
        }
    };
}

answer!(InboxAnswer, InboxPage);
answer!(SearchAnswer, SearchPage);
answer!(PreviewAnswer, RoomPreview);
answer!(PeekAnswer, PeekPage);
answer!(DateAnswer, Option<String>);
answer!(DirectoryAnswer, DirectoryPage);
answer!(NetworksAnswer, Vec<Network>);
answer!(FoundAnswer, Vec<String>);
answer!(PeopleAnswer, Vec<Person>);
answer!(RoomsAnswer, Vec<PublicRoom>);
answer!(KlipyAnswer, KlipyPage);
answer!(ImportAnswer, ImportReport);

#[derive(uniffi::Enum)]
pub enum DoneAnswer {
    Done,
    Failed { problem: Problem },
}

impl<E> FromCore<Result<(), E>> for DoneAnswer
where
    Problem: FromCore<E>,
{
    fn from_core(answer: Result<(), E>) -> Self {
        match answer {
            Ok(()) => Self::Done,
            Err(error) => Self::Failed {
                problem: FromCore::from_core(error),
            },
        }
    }
}

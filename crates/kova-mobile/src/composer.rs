use crate::{
    cross::{FromCore, IntoCore},
    types::*,
};

choice! {
    out CommandAction {
        Emote(value: String),
        Text(value: String),
        RandomGif(value: String),
        Poll(value: String),
        Topic(value: String),
        Nick(value: String),
        Invite(value: String),
        Direct(value: String),
        Join(value: String),
        Leave,
        Kick(value: String),
        Ban(value: String),
        Unban(value: String),
    }
}

#[derive(uniffi::Enum)]
pub enum Composed {
    Message { text: String },
    Command { action: CommandAction },
    Invalid { hint: String },
}

#[uniffi::export]
fn parse_command(body: String) -> Composed {
    match kova_core::parse_command(&body) {
        kova_core::Composed::Message(text) => Composed::Message { text: text.into() },
        kova_core::Composed::Command(action) => Composed::Command {
            action: FromCore::from_core(action),
        },
        kova_core::Composed::Invalid(hint) => Composed::Invalid { hint },
    }
}

#[derive(uniffi::Record)]
pub struct SlashCommand {
    pub name: String,
    pub usage: String,
    pub description: String,
    pub insert_text: String,
}

#[derive(uniffi::Record)]
pub struct ComposerQuery {
    pub units: u32,
    pub text: String,
}

#[derive(uniffi::Record)]
pub struct MentionQuery {
    pub units: u32,
    pub text: String,
    pub rooms: bool,
}

fn units(text: &str) -> u32 {
    u32::from_core(text.encode_utf16().count())
}

#[uniffi::export]
fn command_query(before: String) -> Option<ComposerQuery> {
    let (range, query) = kova_core::command_query(&before, before.len())?;
    Some(ComposerQuery {
        units: units(&before[range]),
        text: query.into(),
    })
}

#[uniffi::export]
fn matching_commands(query: String) -> Vec<SlashCommand> {
    kova_core::matching_commands(&query)
        .take(kova_core::SUGGESTION_LIMIT)
        .map(|command| SlashCommand {
            name: command.name.into(),
            usage: command.usage.into(),
            description: command.description.into(),
            insert_text: command.insert_text(),
        })
        .collect()
}

#[uniffi::export]
fn mention_query(before: String) -> Option<MentionQuery> {
    let (range, sigil, query) = kova_core::mention_query(&before, before.len())?;
    Some(MentionQuery {
        units: units(&before[range]),
        text: query.to_lowercase(),
        rooms: sigil == '#',
    })
}

#[uniffi::export]
fn shortcode_query(before: String) -> Option<ComposerQuery> {
    let (range, query) = kova_core::shortcode_query(&before, before.len())?;
    Some(ComposerQuery {
        units: units(&before[range]),
        text: query.into(),
    })
}

#[uniffi::export]
fn finished_shortcode(before: String, tone: u8) -> Option<ComposerQuery> {
    let (range, emoji) = kova_core::finished_shortcode(&before, before.len(), tone)?;
    Some(ComposerQuery {
        units: units(&before[range.start..]),
        text: format!("{emoji}{}", &before[range.end..]),
    })
}

#[uniffi::export]
fn mention_text(mention: Mention) -> String {
    let mention: kova_core::Mention = mention.into_core();
    mention.text()
}

record! {
    out Suggestion {
        mention: Mention,
        label: String,
        detail: String,
        id: Option<String>,
        avatar: Option<MediaRef>,
    }
}

#[derive(uniffi::Object)]
pub struct PeopleIndex {
    members: Vec<kova_core::Member>,
    nicknames: kova_core::NicknameMap,
    own_user: String,
    can_mention_room: bool,
}

#[uniffi::export]
impl PeopleIndex {
    #[uniffi::constructor]
    pub fn new(
        members: Vec<Member>,
        nicknames: std::collections::HashMap<String, String>,
        own_user: String,
        can_mention_room: bool,
    ) -> Self {
        Self {
            members: members.into_core(),
            nicknames: nicknames.into_core(),
            own_user,
            can_mention_room,
        }
    }

    pub fn search(&self, query: String) -> Vec<Suggestion> {
        FromCore::from_core(kova_core::suggest_people(
            &query,
            &self.members,
            &self.own_user,
            &self.nicknames,
            self.can_mention_room,
        ))
    }
}

#[derive(uniffi::Object)]
pub struct RoomIndex {
    rooms: Vec<kova_core::RoomSummary>,
    spaces: Vec<kova_core::SpaceSummary>,
}

#[uniffi::export]
impl RoomIndex {
    #[uniffi::constructor]
    pub fn new(rooms: Vec<RoomSummary>, spaces: Vec<SpaceSummary>) -> Self {
        Self {
            rooms: rooms.into_core(),
            spaces: spaces.into_core(),
        }
    }

    pub fn search(&self, query: String, current: Option<String>) -> Vec<Suggestion> {
        FromCore::from_core(kova_core::suggest_rooms(
            &query,
            &self.rooms,
            &self.spaces,
            current.as_deref(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_count_in_the_units_of_kotlin_and_swift() {
        let query = mention_query("\u{1f44d} @\u{1f600}a".into()).unwrap();
        assert_eq!((query.units, query.text.as_str()), (4, "\u{1f600}a"));
        let done = finished_shortcode("\u{1f44d} :sob: ".into(), 0).unwrap();
        assert_eq!((done.units, done.text.as_str()), (6, "\u{1f62d} "));
    }
}

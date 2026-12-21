use crate::{
    cross::{FromCore, IntoCore},
    types::*,
};

#[uniffi::export]
fn build_commit() -> String {
    kova_core::COMMIT.to_owned()
}

#[uniffi::export]
fn has_bridges(user_id: String) -> bool {
    kova_core::has_bridges(&user_id)
}

#[uniffi::export]
fn one_line(text: String) -> String {
    kova_core::one_line(&text)
}

#[uniffi::export]
fn parse_link(link: String) -> Option<LinkTarget> {
    FromCore::from_core(kova_core::parse_link(&link))
}

#[uniffi::export]
fn first_link(text: String) -> Option<String> {
    kova_core::first_link(&text).map(|link| link.to_string())
}

#[uniffi::export]
fn personal_data(source: UploadSource) -> Option<PersonalData> {
    FromCore::from_core(kova_core::personal_data(&source.into_core()))
}

#[uniffi::export]
fn decode_blurhash(hash: String, width: u32, height: u32) -> Option<Vec<u8>> {
    kova_core::decode_blurhash(&hash, width, height)
}

#[uniffi::export]
fn expand_shortcodes(text: String, tone: u8) -> Option<String> {
    kova_core::expand_shortcodes(&text, tone)
}

#[uniffi::export]
fn unicode_shortcode(code: String, tone: u8) -> Option<String> {
    kova_core::unicode_shortcode(&code, tone).map(str::to_owned)
}

#[uniffi::export]
fn tone_sample(tone: u8) -> Emoji {
    FromCore::from_core(kova_core::tone_sample(tone))
}

#[uniffi::export]
fn category_emoji(category: EmojiCategory, tone: u8) -> Vec<Emoji> {
    let category: kova_core::EmojiCategory = category.into_core();
    FromCore::from_core(category.emoji(tone))
}

#[derive(uniffi::Object)]
pub struct EmojiIndex {
    packs: Vec<kova_core::EmojiPack>,
    favorites: Vec<kova_core::Emoji>,
    tone: u8,
}

#[uniffi::export]
impl EmojiIndex {
    #[uniffi::constructor]
    pub fn new(packs: Vec<EmojiPack>, favorites: Vec<Emoji>, tone: u8) -> Self {
        Self {
            packs: packs.into_core(),
            favorites: favorites.into_core(),
            tone,
        }
    }

    pub fn search(&self, query: String, limit: u32) -> Vec<Emoji> {
        FromCore::from_core(kova_core::search_emoji(
            &query,
            &self.packs,
            &self.favorites,
            self.tone,
            limit as usize,
        ))
    }
}

#[uniffi::export]
fn can_set_level(roles: Roles, target_level: i64, own_target: bool, new_level: i64) -> bool {
    let roles: kova_core::Roles = roles.into_core();
    roles.can_set_level(target_level, own_target, new_level)
}

#[uniffi::export]
fn can_set_permission(roles: Roles, current: i64, new_level: i64) -> bool {
    let roles: kova_core::Roles = roles.into_core();
    roles.can_set_permission(current, new_level)
}

#[uniffi::export]
fn can_kick(roles: Roles, target_level: i64) -> bool {
    let roles: kova_core::Roles = roles.into_core();
    roles.can_kick(target_level)
}

#[uniffi::export]
fn can_ban(roles: Roles, target_level: i64) -> bool {
    let roles: kova_core::Roles = roles.into_core();
    roles.can_ban(target_level)
}

#[uniffi::export]
fn shortcode_problem(code: String, taken: bool) -> Option<ShortcodeProblem> {
    FromCore::from_core(kova_core::shortcode_problem(&code, taken))
}

#[uniffi::export]
fn shortcode_from_file_name(name: String) -> String {
    kova_core::shortcode_from_file_name(&name)
}

#[derive(uniffi::Record)]
pub struct Verb {
    pub one: String,
    pub many: String,
}

#[uniffi::export]
fn excluded_sentence(names: Vec<String>) -> Option<String> {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    kova_core::excluded_sentence(&names)
}

#[uniffi::export]
fn notice_sentence(notice: Notice) -> String {
    let notice: kova_core::Notice = notice.into_core();
    notice.sentence()
}

#[uniffi::export]
fn notice_verb(change: StateChange) -> Option<Verb> {
    let change: kova_core::StateChange = change.into_core();
    change.verb().map(|verb| Verb {
        one: verb.one.into(),
        many: verb.many.into(),
    })
}

#[uniffi::export]
fn decode_qr_code(gray: Vec<u8>, width: u32, height: u32) -> Option<Vec<u8>> {
    kova_core::decode_qr_code(&gray, width, height)
}

#[derive(uniffi::Object)]
pub struct BlockLists(kova_core::Policies);

#[uniffi::export]
impl BlockLists {
    #[uniffi::constructor]
    pub fn new(policies: Policies) -> Self {
        Self(policies.into_core())
    }

    pub fn blocked_user(&self, user_id: String) -> Option<String> {
        let rule = self.0.blocked_user(&user_id)?;
        Some(self.0.describe(rule))
    }

    pub fn blocked_room(&self, room_id: String) -> Option<String> {
        let rule = self.0.blocked_room(&room_id)?;
        Some(self.0.describe(rule))
    }
}

#[uniffi::export]
fn phone_number(text: String) -> Option<String> {
    kova_core::phone_number(&text)
}

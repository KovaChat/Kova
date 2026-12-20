use std::sync::Arc;

use matrix_sdk::ruma::OwnedMxcUri;
use serde_json::{Value, json};

use crate::{MediaRef, avatar, one_line::line};

pub const DISPLAY_NAME: &str = "displayname";
pub const AVATAR_URL: &str = "avatar_url";
pub const TIME_ZONE: &str = "m.tz";
pub const PRONOUNS_STABLE: &str = "m.pronouns";
pub const PRONOUNS_UNSTABLE: &str = "com.girlkisserwx.pronouns";
pub const BANNER_STABLE: &str = "m.banner_url";
pub const BANNER_UNSTABLE: &str = "chat.commet.profile_banner";
const PRONOUNS_SUMMARY: &str = "summary";
const LONGEST_PRONOUNS: usize = 40;

pub fn text(value: Option<&Value>) -> Option<Arc<str>> {
    line(value?.as_str()?)
}

pub fn pronouns(stable: Option<&Value>, unstable: Option<&Value>) -> Option<Arc<str>> {
    [stable, unstable].into_iter().flatten().find_map(|value| {
        let summary = line(value.get(PRONOUNS_SUMMARY)?.as_str()?)?;
        line(&shortened(&summary))
    })
}

pub fn banner(stable: Option<&Value>, unstable: Option<&Value>) -> Option<MediaRef> {
    [stable, unstable].into_iter().flatten().find_map(|value| {
        let uri = OwnedMxcUri::from(value.as_str()?);
        uri.is_valid().then(|| avatar::media_ref(Some(&uri)))?
    })
}

pub fn pronouns_value(summary: &str) -> Value {
    json!({ PRONOUNS_SUMMARY: shortened(summary) })
}

fn shortened(summary: &str) -> String {
    summary.chars().take(LONGEST_PRONOUNS).collect()
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn pronouns_prefer_a_usable_stable_summary() {
        let stable = json!({"summary": " they/them "});
        let unstable = pronouns_value("it/its");
        assert_eq!(
            pronouns(Some(&stable), Some(&unstable)).as_deref(),
            Some("they/them")
        );
        for unusable in [json!({"summary": " "}), json!([{"summary": "she/her"}])] {
            assert_eq!(
                pronouns(Some(&unusable), Some(&unstable)).as_deref(),
                Some("it/its")
            );
            assert_eq!(pronouns(Some(&unusable), None), None);
        }
        assert_eq!(pronouns(None, None), None);
    }

    #[test]
    fn long_pronouns_are_cut_when_set_and_when_shown() {
        let long = "\u{e9}".repeat(LONGEST_PRONOUNS + 1);
        let cut = "\u{e9}".repeat(LONGEST_PRONOUNS);
        assert_eq!(pronouns_value(&long), json!({"summary": cut}));
        let received = json!({"summary": long});
        assert_eq!(
            pronouns(None, Some(&received)).as_deref(),
            Some(cut.as_str())
        );
    }

    #[test]
    fn banners_prefer_a_stable_picture_on_a_homeserver() {
        let (stable, unstable) = (json!("mxc://a.org/new"), json!("mxc://a.org/old"));
        let key = |stable: &Value, unstable: &Value| {
            banner(Some(stable), Some(unstable)).map(|media| media.key.to_string())
        };
        assert_eq!(key(&stable, &unstable).as_deref(), Some("mxc://a.org/new"));
        for unusable in [json!("https://a.org/new.png"), json!(""), json!(null)] {
            assert_eq!(
                key(&unusable, &unstable).as_deref(),
                Some("mxc://a.org/old")
            );
            assert_eq!(key(&unusable, &unusable), None);
        }
    }

    #[test]
    fn blank_text_fields_count_as_missing() {
        assert_eq!(text(Some(&json!("  "))), None);
        assert_eq!(text(Some(&json!(3))), None);
        assert_eq!(
            text(Some(&json!(" Europe/Rome "))).as_deref(),
            Some("Europe/Rome")
        );
    }
}

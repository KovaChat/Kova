use serde_json::Value;

use super::MediaPreviews;

pub(super) const STABLE: &str = "m.media_preview_config";
pub(super) const UNSTABLE: &str = "io.element.msc4278.media_preview_config";
pub(super) const TYPES: [&str; 2] = [STABLE, UNSTABLE];
pub(super) const MEDIA: &str = "media_previews";
const INVITES: &str = "invite_avatars";
const ON: &str = "on";
const PRIVATE: &str = "private";
const OFF: &str = "off";
const PRIVATE_RULES: [&str; 4] = ["invite", "knock", "restricted", "knock_restricted"];

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Config {
    pub media: Option<MediaPreviews>,
    pub invites: Option<bool>,
}

impl Config {
    pub fn parse(content: &Value) -> Self {
        Self {
            media: content.get(MEDIA).map(|value| match value.as_str() {
                Some(ON) => MediaPreviews::Everywhere,
                Some(PRIVATE) => MediaPreviews::PrivateRooms,
                _ => MediaPreviews::Never,
            }),
            invites: content.get(INVITES).map(|value| value.as_str() == Some(ON)),
        }
    }

    pub fn write_to(&self, content: &mut Value) {
        if let Some(media) = self.media {
            content[MEDIA] = match media {
                MediaPreviews::Everywhere => ON,
                MediaPreviews::PrivateRooms => PRIVATE,
                MediaPreviews::Never => OFF,
            }
            .into();
        }
        if let Some(invites) = self.invites {
            content[INVITES] = if invites { ON } else { OFF }.into();
        }
    }
}

pub(super) fn shows(global: &Config, room: &Config, join_rule: Option<&str>) -> bool {
    match room.media.or(global.media).unwrap_or_default() {
        MediaPreviews::Everywhere => true,
        MediaPreviews::PrivateRooms => join_rule.is_some_and(|rule| PRIVATE_RULES.contains(&rule)),
        MediaPreviews::Never => false,
    }
}

// Other apps only write the unstable type so far. When it changes while a stable one
// exists, it is the newer choice, and the stable one has to follow.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Scope {
    stable: Option<Config>,
    unstable: Option<Config>,
}

impl Scope {
    pub fn now(&self) -> Config {
        let config = self.stable.as_ref().or(self.unstable.as_ref());
        config.cloned().unwrap_or_default()
    }

    pub fn set(&mut self, kind: &str, config: Option<Config>) {
        if kind == STABLE {
            self.stable = config;
        } else {
            self.unstable = config;
        }
    }

    pub fn fill(&mut self, loaded: Self) {
        self.stable = self.stable.take().or(loaded.stable);
        self.unstable = self.unstable.take().or(loaded.unstable);
    }

    pub fn changed(&mut self, kind: &str, config: Config) -> Option<Config> {
        let newer = kind == UNSTABLE
            && self.unstable.as_ref().is_some_and(|known| *known != config)
            && self.stable.as_ref().is_some_and(|known| *known != config);
        self.set(kind, Some(config.clone()));
        if newer {
            self.stable = Some(config.clone());
        }
        newer.then_some(config)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_room_wins_and_only_known_join_rules_are_private() {
        let config = |content: Value| Config::parse(&content);
        let nothing = Config::default();
        let private = config(json!({ "media_previews": "private" }));
        let off = config(json!({ "media_previews": "off" }));
        let on = config(json!({ "media_previews": "on" }));
        assert!(shows(&nothing, &nothing, None));
        for rule in PRIVATE_RULES {
            assert!(shows(&private, &nothing, Some(rule)), "{rule}");
        }
        for rule in [Some("public"), Some("org.example.new"), None] {
            assert!(!shows(&private, &nothing, rule), "{rule:?}");
            assert!(shows(&private, &on, rule));
        }
        assert!(!shows(&on, &off, Some("invite")));
        assert!(!shows(&off, &nothing, Some("invite")));
    }

    #[test]
    fn values_kova_does_not_know_mean_off() {
        for value in [json!("friends"), json!(1), Value::Null] {
            let config = Config::parse(&json!({
                "media_previews": value,
                "invite_avatars": value,
            }));
            assert_eq!(config.media, Some(MediaPreviews::Never));
            assert_eq!(config.invites, Some(false));
        }
        let mut content = json!({ "later": 1 });
        let private = Config {
            media: Some(MediaPreviews::PrivateRooms),
            invites: None,
        };
        private.write_to(&mut content);
        assert_eq!(content, json!({ "later": 1, "media_previews": "private" }));
    }

    #[test]
    fn a_choice_in_another_app_replaces_an_older_stable_one() {
        let on = Config::parse(&json!({ "media_previews": "on" }));
        let off = Config::parse(&json!({ "media_previews": "off" }));
        let mut scope = Scope::default();
        assert_eq!(scope.changed(UNSTABLE, on.clone()), None);
        assert_eq!(scope.changed(STABLE, on.clone()), None);
        assert_eq!(scope.changed(UNSTABLE, on), None);
        assert_eq!(scope.changed(UNSTABLE, off.clone()), Some(off.clone()));
        assert_eq!(scope.now(), off);
    }
}

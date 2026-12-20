use kova_core::{CustomRole, Permission};

const MIN_CUSTOM_LEVEL: i64 = 1;
const MAX_CUSTOM_LEVEL: i64 = 99;

pub fn validate_role(
    name: &str,
    level: &str,
    existing: &[CustomRole],
) -> Result<CustomRole, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the role a name.");
    }
    let level: i64 = level
        .trim()
        .parse()
        .map_err(|_| "The level must be a whole number.")?;
    if !(MIN_CUSTOM_LEVEL..=MAX_CUSTOM_LEVEL).contains(&level) {
        return Err("The level must be between 1 and 99.");
    }
    if level == kova_core::Role::Moderator.level() {
        return Err("Level 50 is already the Moderator role.");
    }
    if existing.iter().any(|role| role.level == level) {
        return Err("Another role already has this level.");
    }
    if existing
        .iter()
        .any(|role| role.name.eq_ignore_ascii_case(name))
    {
        return Err("Another role already has this name.");
    }
    Ok(CustomRole {
        name: name.to_string(),
        level,
    })
}

pub fn permission_text(permission: Permission, space: bool) -> (&'static str, &'static str) {
    match permission {
        Permission::SendMessages if space => {
            ("Send messages", "Write in every room of this space.")
        }
        Permission::SendMessages => ("Send messages", "Write messages and send files."),
        Permission::MentionEveryone => ("Mention everyone", "Notify the whole room with @room."),
        Permission::PinMessages if space => ("Pin messages", "Pin and unpin in any room."),
        Permission::PinMessages => ("Pin messages", "Pin and unpin messages."),
        Permission::RedactOthers => ("Delete messages", "Remove messages from other people."),
        Permission::Invite if space => ("Invite people", "Send invites to the space."),
        Permission::Invite => ("Invite people", "Send invites to this room."),
        Permission::Kick if space => ("Remove people", "Kick people out of the space."),
        Permission::Kick => ("Remove people", "Kick people out of this room."),
        Permission::Ban => ("Ban people", "Ban and unban people."),
        Permission::ChangeSettings if space => {
            ("Change space settings", "Edit the name, topic and access.")
        }
        Permission::ChangeSettings => (
            "Change room settings",
            "Edit the name, topic, access and encryption.",
        ),
        Permission::ManageChannels => ("Manage rooms", "Create, move and remove rooms."),
        Permission::ManageRoles => ("Manage roles", "Change roles and these permissions."),
        Permission::JoinCalls => ("Join calls", "Join voice and video calls."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_roles_need_a_free_name_and_level() {
        let existing = [CustomRole {
            name: "Helper".into(),
            level: 25,
        }];
        assert_eq!(
            validate_role(" Trusted ", "75", &existing),
            Ok(CustomRole {
                name: "Trusted".into(),
                level: 75
            })
        );
        assert!(validate_role("", "10", &existing).is_err());
        assert!(validate_role("Guide", "abc", &existing).is_err());
        assert!(validate_role("Guide", "100", &existing).is_err());
        assert!(validate_role("Guide", "0", &existing).is_err());
        assert!(validate_role("Guide", "50", &existing).is_err());
        assert!(validate_role("Guide", "25", &existing).is_err());
        assert!(validate_role("helper", "30", &existing).is_err());
    }
}

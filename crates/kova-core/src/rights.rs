use matrix_sdk::{
    Room, RoomState,
    ruma::{
        UserId,
        events::{MessageLikeEventType, StateEventType, room::power_levels::RoomPowerLevels},
    },
};

use crate::{calls, emoji, server, soundboard};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomRights {
    pub send_messages: bool,
    pub send_stickers: bool,
    pub send_polls: bool,
    pub vote: bool,
    pub end_polls: bool,
    pub react: bool,
    pub redact_own: bool,
    pub redact_others: bool,
    pub pin: bool,
    pub mention_room: bool,
    pub call: bool,
    pub invite: bool,
    pub kick: bool,
    pub ban: bool,
    pub unban: bool,
    pub set_name: bool,
    pub set_topic: bool,
    pub set_avatar: bool,
    pub set_encryption: bool,
    pub set_access: bool,
    pub set_guests: bool,
    pub set_history: bool,
    pub set_addresses: bool,
    pub set_server_access: bool,
    pub set_policy_server: bool,
    pub set_power_levels: bool,
    pub set_custom_roles: bool,
    pub upgrade: bool,
    pub manage_rooms: bool,
    pub edit_emoji: bool,
    pub edit_sounds: bool,
}

pub(crate) async fn of(room: &Room, sticky_calls: bool) -> Option<RoomRights> {
    if room.state() != RoomState::Joined {
        return None;
    }
    let levels = room.power_levels().await.ok()?;
    Some(read(
        &levels,
        room.own_user_id(),
        room.encryption_state().is_encrypted(),
        Calls {
            sticky: sticky_calls,
            direct: calls::is_direct_call(room),
        },
    ))
}

#[derive(Clone, Copy, Default)]
struct Calls {
    sticky: bool,
    direct: bool,
}

fn read(levels: &RoomPowerLevels, own: &UserId, encrypted: bool, calls: Calls) -> RoomRights {
    let state = |kind: StateEventType| levels.user_can_send_state(own, kind);
    let plain = |kind: MessageLikeEventType| levels.user_can_send_message(own, kind);
    let message = |kind| {
        plain(if encrypted {
            MessageLikeEventType::RoomEncrypted
        } else {
            kind
        })
    };
    RoomRights {
        send_messages: message(MessageLikeEventType::RoomMessage),
        send_stickers: message(MessageLikeEventType::Sticker),
        send_polls: message(MessageLikeEventType::UnstablePollStart),
        vote: message(MessageLikeEventType::UnstablePollResponse),
        end_polls: message(MessageLikeEventType::UnstablePollEnd),
        react: plain(MessageLikeEventType::Reaction),
        redact_own: levels.user_can_redact_own_event(own),
        redact_others: levels.user_can_redact_event_of_other(own),
        pin: state(StateEventType::RoomPinnedEvents),
        mention_room: levels.user_can_trigger_room_notification(own),
        call: state(StateEventType::CallMember)
            || calls.sticky && plain(calls::STICKY_MEMBER_EVENT_TYPE.into())
            || calls.direct && message(MessageLikeEventType::CallInvite),
        invite: levels.user_can_invite(own),
        kick: levels.user_can_kick(own),
        ban: levels.user_can_ban(own),
        unban: levels.user_can_unban(own),
        set_name: state(StateEventType::RoomName),
        set_topic: state(StateEventType::RoomTopic),
        set_avatar: state(StateEventType::RoomAvatar),
        set_encryption: state(StateEventType::RoomEncryption),
        set_access: state(StateEventType::RoomJoinRules),
        set_guests: state(StateEventType::RoomGuestAccess),
        set_history: state(StateEventType::RoomHistoryVisibility),
        set_addresses: state(StateEventType::RoomCanonicalAlias),
        set_server_access: state(StateEventType::RoomServerAcl),
        set_policy_server: state(StateEventType::RoomPolicy),
        set_power_levels: state(StateEventType::RoomPowerLevels),
        set_custom_roles: state(server::ROLES_EVENT.into()),
        upgrade: state(StateEventType::RoomTombstone),
        manage_rooms: state(StateEventType::SpaceChild),
        edit_emoji: state(emoji::PACK_EVENT.into()),
        edit_sounds: state(soundboard::PACK_EVENT.into()),
    }
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{
        Int, events::room::power_levels::RoomPowerLevelsSource,
        room_version_rules::AuthorizationRules, user_id,
    };

    use super::*;

    #[test]
    fn rights_follow_the_level_of_each_event() {
        let own = user_id!("@me:x.org");
        let mut levels =
            RoomPowerLevels::new(RoomPowerLevelsSource::None, &AuthorizationRules::V1, []);
        let member = read(&levels, own, false, Calls::default());
        assert!(member.send_messages && member.react && member.redact_own);
        assert!(!member.set_name && !member.kick && !member.redact_others && !member.call);
        assert!(
            read(
                &levels,
                own,
                false,
                Calls {
                    sticky: true,
                    direct: false
                }
            )
            .call
        );

        levels
            .events
            .insert("m.room.encrypted".into(), Int::from(50));
        levels.events.insert("m.room.topic".into(), Int::from(0));
        let member = read(&levels, own, true, Calls::default());
        assert!(!member.send_messages && member.react);
        assert!(member.set_topic && !member.set_name);

        levels.users.insert(own.to_owned(), Int::from(50));
        let moderator = read(&levels, own, true, Calls::default());
        assert!(moderator.send_messages && moderator.set_name && moderator.kick);
    }
}

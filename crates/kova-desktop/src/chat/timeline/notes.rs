use gpui::SharedString;
use kova_core::{Deletion, Forwarded, MapPlace, MessageWarning, NicknameMap, UndecryptableReason};

const MAP_ZOOM: u8 = 16;

fn shown_name(user_id: &str, nicknames: &NicknameMap) -> String {
    match nicknames.get(user_id) {
        Some(nickname) => nickname.to_string(),
        None => crate::people::local_part(user_id).to_string(),
    }
}

pub fn reason(deletion: &Deletion) -> Option<SharedString> {
    let reason = deletion.reason.as_deref()?.trim();
    (!reason.is_empty()).then(|| format!("Reason: {reason}").into())
}

pub fn forwarded(forwarded: &Forwarded, nicknames: &NicknameMap) -> SharedString {
    let name = match (&forwarded.sender_name, nicknames.get(&*forwarded.sender_id)) {
        (_, Some(nickname)) => nickname.to_string(),
        (Some(name), None) => name.to_string(),
        (None, None) => shown_name(&forwarded.sender_id, nicknames),
    };
    format!("Forwarded from {name}").into()
}

pub fn undecryptable(reason: UndecryptableReason) -> &'static str {
    match reason {
        UndecryptableReason::WaitingForKey => "Waiting for the key to this message.",
        UndecryptableReason::SentBeforeYouJoined => {
            "This message was sent before you joined, so you can't read it."
        }
        UndecryptableReason::BackupIsOff => {
            "The key to this message is not on this device, and key backup is off."
        }
        UndecryptableReason::IdentityChanged => {
            "You can't read this message because the sender's identity changed."
        }
        UndecryptableReason::UnverifiedDevice => {
            "You can't read this message because the sender's device is not verified."
        }
        UndecryptableReason::UnknownDevice => {
            "You can't read this message because it comes from an unknown device."
        }
        UndecryptableReason::OwnDeviceUnverified => {
            "The sender only writes to verified devices. Verify this one in Settings, Encryption."
        }
    }
}

pub fn warning(warning: MessageWarning) -> &'static str {
    match warning {
        MessageWarning::NotEncrypted => "This message is not encrypted",
        MessageWarning::UnverifiedPerson => "Sent by a person you have not verified",
        MessageWarning::IdentityChanged => "The sender's identity changed since you verified them",
        MessageWarning::UnverifiedDevice => "Sent from a device its owner has not verified",
        MessageWarning::UnknownDevice => "Sent from an unknown or deleted device",
        MessageWarning::UncertainOrigin => "It is not certain who sent this message",
        MessageWarning::WrongSender => "The sender does not match the device it came from",
    }
}

pub fn map_link(place: MapPlace) -> SharedString {
    let MapPlace {
        latitude,
        longitude,
    } = place;
    format!(
        "https://www.openstreetmap.org/?mlat={latitude}&mlon={longitude}#map={MAP_ZOOM}/{latitude}/{longitude}"
    )
    .into()
}

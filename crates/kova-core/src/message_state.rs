use std::sync::Arc;

use matrix_sdk::ruma::events::room::message::MessageType;
use matrix_sdk_base::crypto::types::events::UtdCause;
use matrix_sdk_ui::timeline::{
    EncryptedMessage, EventSendState, EventTimelineItem, TimelineEventShieldState,
    TimelineEventShieldStateCode,
};
use serde::Deserialize;
use serde_json::Value;

use crate::one_line::line;
use crate::{Error, SendState};

const SEND_ACTION: &str = "send the message";
const GEO_SCHEME: &str = "geo:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageWarning {
    NotEncrypted,
    UnverifiedPerson,
    IdentityChanged,
    UnverifiedDevice,
    UnknownDevice,
    UncertainOrigin,
    WrongSender,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndecryptableReason {
    WaitingForKey,
    SentBeforeYouJoined,
    BackupIsOff,
    IdentityChanged,
    UnverifiedDevice,
    UnknownDevice,
    OwnDeviceUnverified,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deletion {
    pub by: Option<Arc<str>>,
    pub reason: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
}

pub(crate) fn warning(event: &EventTimelineItem) -> Option<MessageWarning> {
    let code = match event.get_shield(false) {
        TimelineEventShieldState::Red { code } | TimelineEventShieldState::Grey { code } => code,
        TimelineEventShieldState::None => return None,
    };
    Some(match code {
        TimelineEventShieldStateCode::AuthenticityNotGuaranteed => MessageWarning::UncertainOrigin,
        TimelineEventShieldStateCode::UnknownDevice => MessageWarning::UnknownDevice,
        TimelineEventShieldStateCode::UnsignedDevice => MessageWarning::UnverifiedDevice,
        TimelineEventShieldStateCode::UnverifiedIdentity => MessageWarning::UnverifiedPerson,
        TimelineEventShieldStateCode::VerificationViolation => MessageWarning::IdentityChanged,
        TimelineEventShieldStateCode::MismatchedSender => MessageWarning::WrongSender,
        TimelineEventShieldStateCode::SentInClear => MessageWarning::NotEncrypted,
    })
}

pub(crate) fn undecryptable(message: &EncryptedMessage) -> UndecryptableReason {
    let EncryptedMessage::MegolmV1AesSha2 { cause, .. } = message else {
        return UndecryptableReason::WaitingForKey;
    };
    match cause {
        UtdCause::SentBeforeWeJoined => UndecryptableReason::SentBeforeYouJoined,
        UtdCause::VerificationViolation => UndecryptableReason::IdentityChanged,
        UtdCause::UnsignedDevice => UndecryptableReason::UnverifiedDevice,
        UtdCause::UnknownDevice => UndecryptableReason::UnknownDevice,
        UtdCause::WithheldForUnverifiedOrInsecureDevice => UndecryptableReason::OwnDeviceUnverified,
        UtdCause::HistoricalMessageAndBackupIsDisabled => UndecryptableReason::BackupIsOff,
        _ => UndecryptableReason::WaitingForKey,
    }
}

pub(crate) fn send_state(event: &EventTimelineItem) -> (SendState, Option<Arc<str>>) {
    match event.send_state() {
        Some(EventSendState::NotSentYet { .. }) => (SendState::Sending, None),
        Some(EventSendState::SendingFailed {
            error,
            is_recoverable,
        }) => {
            let state = if *is_recoverable {
                SendState::Sending
            } else {
                SendState::Failed
            };
            let error = Error::matrix(SEND_ACTION)(&**error);
            (state, Some(error.sentence().into()))
        }
        _ => (SendState::Sent, None),
    }
}

pub(crate) fn upload_progress(event: &EventTimelineItem) -> Option<u8> {
    let Some(EventSendState::NotSentYet {
        progress: Some(progress),
    }) = event.send_state()
    else {
        return None;
    };
    let total = progress.progress.total.max(1);
    u8::try_from(progress.progress.current.min(total) * 100 / total).ok()
}

pub(crate) fn deletion(event: &EventTimelineItem) -> Deletion {
    #[derive(Deserialize)]
    struct Unsigned {
        redacted_because: Option<Value>,
    }
    let by = event
        .latest_json()
        .and_then(|json| json.get_field::<Unsigned>("unsigned").ok().flatten())
        .and_then(|unsigned| {
            unsigned
                .redacted_because?
                .get("sender")?
                .as_str()
                .map(Arc::from)
        });
    Deletion {
        by,
        reason: event.redaction_reason().and_then(line),
    }
}

pub(crate) fn place(message_type: &MessageType) -> Option<Place> {
    let MessageType::Location(content) = message_type else {
        return None;
    };
    parse_geo(&content.geo_uri)
}

pub(crate) fn parse_geo(uri: &str) -> Option<Place> {
    let coordinates = uri.strip_prefix(GEO_SCHEME)?.split(';').next()?;
    let mut parts = coordinates
        .split(',')
        .map(|part| part.trim().parse::<f64>());
    let place = Place {
        latitude: parts.next()?.ok()?,
        longitude: parts.next()?.ok()?,
    };
    (place.latitude.abs() <= 90.0 && place.longitude.abs() <= 180.0).then_some(place)
}

impl Place {
    pub(crate) fn geo_uri(self) -> String {
        format!("{GEO_SCHEME}{},{}", self.latitude, self.longitude)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geo_links_read_with_and_without_extras() {
        let place = Place {
            latitude: 51.5,
            longitude: -0.12,
        };
        assert_eq!(parse_geo("geo:51.5,-0.12;u=35"), Some(place));
        assert_eq!(parse_geo("geo:51.5,-0.12,20"), Some(place));
        assert_eq!(parse_geo(&place.geo_uri()), Some(place));
        assert_eq!(parse_geo("geo:151.5,0"), None);
        assert_eq!(parse_geo("https://x.org"), None);
    }
}

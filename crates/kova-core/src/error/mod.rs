mod sentence;
mod too_large;
mod trust;

use std::{error::Error as StdError, fmt, io, panic::Location};

use matrix_sdk::{
    HttpError, encryption::recovery::RecoveryError, reqwest, ruma::api::error::ErrorKind,
};
use matrix_sdk_ui::{encryption_sync_service, room_list_service, spaces, sync_service, timeline};

use crate::{
    auth::CANCELLED,
    reports::{report, variants},
};

pub(crate) const JOIN_ACTION: &str = "join the room";
pub(crate) const LOGIN_ACTION: &str = "log in";
const SERVER_FAULT: u16 = 500;
const BAD_GATEWAY: u16 = 502;
const GATEWAY_TIMEOUT: u16 = 504;
const LOAD_PREFIX: &str = "load ";
const UNREACHABLE: &str = "Couldn't reach the homeserver. Check your connection and try again.";
const UNREACHABLE_REMOTE: &str = "Couldn't reach that homeserver.";
const RATE_LIMITED: &str = "The homeserver is busy right now. Wait a moment and try again.";
const MISSING_ROOM: &str = "That room or space does not exist.";
const MISSING: &str = "The homeserver couldn't find it. It may have been deleted.";
const NEEDS_INVITE: &str = "You need an invite to join that.";
const WRONG_PASSWORD: &str = "The username or password is wrong.";
const NOT_ALLOWED: &str = "You don't have permission to do that.";
const SESSION_ENDED: &str = "Your session has ended. Log in again.";
const TOO_LARGE: &str = "That is too large for the homeserver.";
const LOCKED: &str = "This account has been locked by the homeserver.";
const SUSPENDED: &str = "This account is suspended, so it can't do that right now.";
const DEACTIVATED: &str = "This account has been deactivated.";
const INVITES_BLOCKED: &str = "That person does not accept invites.";
const ADDRESS_TAKEN: &str = "That address is already used by another room.";
const USERNAME_TAKEN: &str = "That username is taken. Pick another one.";
const USERNAME_INVALID: &str =
    "That username is not allowed. Use lowercase letters, numbers, and . _ = - /";
const WEAK_PASSWORD: &str = "That password is too weak. Make it longer.";
const CONTACT_TAKEN: &str = "Another account already uses that email or phone number.";
const CONTACT_MISSING: &str = "No account uses that email or phone number.";
const CONTACT_REFUSED: &str = "The homeserver does not accept that email or phone number.";
const CONTACT_UNCONFIRMED: &str = "That is not confirmed yet. Open the link in the message first.";
const OLD_VERSION: &str = "The homeserver does not support that room version.";
const UNSUPPORTED: &str = "The homeserver does not support that.";
const SERVER_FULL: &str = "The homeserver has reached a limit set by its admin.";

#[derive(Debug)]
pub enum Error {
    NoDataDirectory,
    Runtime(io::Error),
    Storage(io::Error),
    SessionFile(serde_json::Error),
    Random(getrandom::Error),
    Matrix {
        action: &'static str,
        message: String,
    },
    Refused {
        action: &'static str,
        reason: &'static str,
    },
    TooLarge {
        limit: u64,
    },
}

impl Error {
    #[track_caller]
    pub(crate) fn matrix(action: &'static str) -> impl FnOnce(&(dyn StdError + 'static)) -> Self {
        let place = Location::caller();
        move |error| match (too_large::limit(error), reason(action, error)) {
            (Some(limit), _) => Self::TooLarge { limit },
            (None, Some(reason)) => Self::Refused { action, reason },
            (None, None) => {
                let message = error.to_string();
                report(action, described(error), &message, place);
                Self::Matrix { action, message }
            }
        }
    }

    #[track_caller]
    pub(crate) fn text(action: &'static str, message: impl fmt::Display) -> Self {
        let message = message.to_string();
        report(action, String::new(), &message, Location::caller());
        Self::Matrix { action, message }
    }

    pub fn reason(&self) -> Option<&'static str> {
        match self {
            Self::Refused { reason, .. } => Some(reason),
            _ => None,
        }
    }

    pub fn waits_for_connection(&self) -> bool {
        self.is_unreachable()
            && matches!(self, Self::Refused { action, .. } if action.starts_with(LOAD_PREFIX))
    }

    pub(crate) fn is_unreachable(&self) -> bool {
        self.reason() == Some(UNREACHABLE)
    }

    pub fn is_cancelled(&self) -> bool {
        self.reason() == Some(CANCELLED)
    }
}

enum Cause<'a> {
    Offline,
    Api(u16, &'a ErrorKind),
}

fn http_cause(error: &HttpError) -> Option<Cause<'_>> {
    match error {
        HttpError::Reqwest(_) => return Some(Cause::Offline),
        HttpError::Cached(error) => return http_cause(error),
        _ => {}
    }
    let api = error.as_client_api_error()?;
    Some(Cause::Api(api.status_code.as_u16(), api.error_kind()?))
}

fn sdk_cause(error: &matrix_sdk::Error) -> Option<Cause<'_>> {
    match error {
        matrix_sdk::Error::Http(error) => http_cause(error),
        _ => None,
    }
}

fn cause<'a>(error: &'a (dyn StdError + 'static)) -> Option<Cause<'a>> {
    let mut next = Some(error);
    while let Some(error) = next {
        let found = if let Some(error) = error.downcast_ref::<HttpError>() {
            http_cause(error)
        } else if let Some(error) = error.downcast_ref::<matrix_sdk::Error>() {
            sdk_cause(error)
        } else if let Some(timeline::Error::Sdk(error)) = error.downcast_ref() {
            sdk_cause(error)
        } else if let Some(RecoveryError::Sdk(error)) = error.downcast_ref() {
            sdk_cause(error)
        } else if let Some(spaces::Error::UpdateRelationship(error)) = error.downcast_ref() {
            sdk_cause(error)
        } else if let Some(sync_service::Error::RoomList(room_list_service::Error::SlidingSync(
            error,
        ))) = error.downcast_ref()
        {
            sdk_cause(error)
        } else if let Some(sync_service::Error::EncryptionSync(
            encryption_sync_service::Error::SlidingSync(error)
            | encryption_sync_service::Error::ClientError(error),
        )) = error.downcast_ref()
        {
            sdk_cause(error)
        } else if error.downcast_ref::<reqwest::Error>().is_some() {
            Some(Cause::Offline)
        } else {
            None
        };
        if found.is_some() {
            return found;
        }
        next = error.source();
    }
    None
}

fn described(error: &(dyn StdError + 'static)) -> String {
    match cause(error) {
        Some(Cause::Api(status, _)) => format!("{} {status}", variants(error)),
        _ => variants(error),
    }
}

pub(crate) fn is_locked(error: &(dyn StdError + 'static)) -> bool {
    matches!(cause(error), Some(Cause::Api(_, ErrorKind::UserLocked)))
}

pub(crate) fn is_server_fault(error: &(dyn StdError + 'static)) -> bool {
    matches!(cause(error), Some(Cause::Api(status, _)) if status >= SERVER_FAULT)
}

pub(crate) fn is_undecided(error: &HttpError) -> bool {
    match error {
        HttpError::Reqwest(_) => true,
        HttpError::Cached(error) => is_undecided(error),
        _ => error
            .as_client_api_error()
            .is_some_and(|error| !is_verdict(error.status_code.as_u16(), error.error_kind())),
    }
}

fn is_verdict(status: u16, kind: Option<&ErrorKind>) -> bool {
    match kind {
        Some(kind) => !matches!(kind, ErrorKind::LimitExceeded(_)),
        None => status < SERVER_FAULT,
    }
}

pub(crate) fn is_unreachable(error: &(dyn StdError + 'static)) -> bool {
    !matches!(cause(error), Some(Cause::Api(..)))
}

fn reason(action: &str, error: &(dyn StdError + 'static)) -> Option<&'static str> {
    if let Some(reason) = trust::reason(error) {
        return Some(reason);
    }
    match cause(error)? {
        Cause::Offline => Some(UNREACHABLE),
        Cause::Api(status, kind) => api_reason(action, status, kind),
    }
}

fn api_reason(action: &str, status: u16, kind: &ErrorKind) -> Option<&'static str> {
    let joining = action == JOIN_ACTION;
    Some(match kind {
        ErrorKind::LimitExceeded(_) => RATE_LIMITED,
        ErrorKind::Unrecognized => UNSUPPORTED,
        ErrorKind::NotFound if joining => MISSING_ROOM,
        ErrorKind::NotFound => MISSING,
        ErrorKind::Forbidden if joining => NEEDS_INVITE,
        ErrorKind::Forbidden if action == LOGIN_ACTION => WRONG_PASSWORD,
        ErrorKind::Forbidden => NOT_ALLOWED,
        ErrorKind::UnknownToken(_) => SESSION_ENDED,
        ErrorKind::TooLarge => TOO_LARGE,
        ErrorKind::UserLocked => LOCKED,
        ErrorKind::UserSuspended => SUSPENDED,
        ErrorKind::UserDeactivated => DEACTIVATED,
        ErrorKind::InviteBlocked => INVITES_BLOCKED,
        ErrorKind::RoomInUse => ADDRESS_TAKEN,
        ErrorKind::UserInUse => USERNAME_TAKEN,
        ErrorKind::InvalidUsername => USERNAME_INVALID,
        ErrorKind::WeakPassword => WEAK_PASSWORD,
        ErrorKind::ThreepidInUse => CONTACT_TAKEN,
        ErrorKind::ThreepidNotFound => CONTACT_MISSING,
        ErrorKind::ThreepidDenied | ErrorKind::ThreepidMediumNotSupported => CONTACT_REFUSED,
        ErrorKind::ThreepidAuthFailed => CONTACT_UNCONFIRMED,
        ErrorKind::UnsupportedRoomVersion | ErrorKind::IncompatibleRoomVersion(_) => OLD_VERSION,
        ErrorKind::ResourceLimitExceeded(_) | ErrorKind::UserLimitExceeded(_) => SERVER_FULL,
        ErrorKind::Unknown if joining => UNREACHABLE_REMOTE,
        _ if status == BAD_GATEWAY || status == GATEWAY_TIMEOUT => UNREACHABLE_REMOTE,
        _ => return None,
    })
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDataDirectory => write!(formatter, "no data directory on this platform"),
            Self::Runtime(error) => write!(formatter, "failed to start the async runtime: {error}"),
            Self::Storage(error) => write!(formatter, "failed to access local storage: {error}"),
            Self::SessionFile(error) => {
                write!(formatter, "failed to read the session file: {error}")
            }
            Self::Random(error) => {
                write!(formatter, "failed to generate a store passphrase: {error}")
            }
            Self::Matrix { action, message } => write!(formatter, "failed to {action}: {message}"),
            Self::Refused { action, reason } => write!(formatter, "Couldn't {action}. {reason}"),
            Self::TooLarge { limit } => write!(
                formatter,
                "This file is too large for your homeserver. It takes files up to {}.",
                too_large::size(*limit)
            ),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_code_reads_differently_per_action() {
        let shown = |action, kind| api_reason(action, 403, &kind);
        assert_eq!(shown(JOIN_ACTION, ErrorKind::Forbidden), Some(NEEDS_INVITE));
        assert_eq!(
            shown(LOGIN_ACTION, ErrorKind::Forbidden),
            Some(WRONG_PASSWORD)
        );
        assert_eq!(
            shown("ban the member", ErrorKind::Forbidden),
            Some(NOT_ALLOWED)
        );
        assert_eq!(shown("ban the member", ErrorKind::Unknown), None);
        assert_eq!(
            api_reason("load the members", BAD_GATEWAY, &ErrorKind::Unknown),
            Some(UNREACHABLE_REMOTE)
        );
    }

    #[test]
    fn a_gateway_that_gave_up_is_not_the_answer_of_the_homeserver() {
        assert!(!is_verdict(GATEWAY_TIMEOUT, None));
        assert!(is_verdict(404, None));
        assert!(is_verdict(403, Some(&ErrorKind::Forbidden)));
        assert!(is_verdict(BAD_GATEWAY, Some(&ErrorKind::Unknown)));
    }

    #[test]
    fn errors_without_a_server_answer_keep_their_text() {
        let error = Error::matrix("read the file")(&io::Error::other("disk on fire"));
        assert_eq!(error.to_string(), "failed to read the file: disk on fire");
        assert_eq!(error.reason(), None);
    }
}

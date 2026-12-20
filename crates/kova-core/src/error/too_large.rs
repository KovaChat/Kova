use std::error::Error as StdError;

use matrix_sdk::{Error, media::MediaError};
use matrix_sdk_base::store::QueueWedgeError;
use matrix_sdk_ui::timeline;

const KILOBYTE: u64 = 1024;
const MEGABYTE: u64 = KILOBYTE * KILOBYTE;
const SAVED_PREFIX: &str = "The provided media is too large to upload. Maximum upload length is ";

pub(super) fn limit(error: &(dyn StdError + 'static)) -> Option<u64> {
    let error = match error.downcast_ref() {
        Some(timeline::Error::Sdk(error)) => error,
        _ => error.downcast_ref::<Error>()?,
    };
    match error {
        Error::Media(MediaError::MediaTooLargeToUpload { max, .. }) => Some(u64::from(*max)),
        Error::SendQueueWedgeError(saved) => match &**saved {
            QueueWedgeError::GenericApiError { msg } => saved_limit(msg),
            _ => None,
        },
        _ => None,
    }
}

// After a restart the SDK only has the text of the error.
fn saved_limit(message: &str) -> Option<u64> {
    let (limit, _) = message.strip_prefix(SAVED_PREFIX)?.split_once(' ')?;
    limit.parse().ok()
}

pub(super) fn size(bytes: u64) -> String {
    if bytes >= MEGABYTE {
        format!("{} MB", bytes / MEGABYTE)
    } else {
        format!("{} KB", bytes / KILOBYTE)
    }
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::uint;

    use super::*;

    #[test]
    fn the_limit_is_still_known_after_a_restart() {
        let error = Error::Media(MediaError::MediaTooLargeToUpload {
            max: uint!(52_428_800),
            current: uint!(62_914_560),
        });
        let saved = Error::SendQueueWedgeError(Box::new(QueueWedgeError::from(&error)));
        for error in [error, saved] {
            assert_eq!(limit(&error).map(size).as_deref(), Some("50 MB"));
        }
    }
}

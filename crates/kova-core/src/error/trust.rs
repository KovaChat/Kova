use std::error::Error as StdError;

use matrix_sdk::Error;
use matrix_sdk_base::store::QueueWedgeError;
use matrix_sdk_ui::timeline;

const VERIFY_YOURSELF: &str = "Verify this device first, in Settings, Encryption.";
const VERIFY_AGAIN: &str =
    "Someone you verified has a new identity. Open their profile and verify them again.";

pub(super) fn reason(error: &(dyn StdError + 'static)) -> Option<&'static str> {
    let error = match error.downcast_ref() {
        Some(timeline::Error::Sdk(error)) => error,
        _ => error.downcast_ref::<Error>()?,
    };
    if !matches!(error, Error::OlmError(_) | Error::SendQueueWedgeError(_)) {
        return None;
    }
    match QueueWedgeError::from(error) {
        QueueWedgeError::CrossVerificationRequired => Some(VERIFY_YOURSELF),
        QueueWedgeError::IdentityViolations { .. } => Some(VERIFY_AGAIN),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_refused_for_trust_says_what_to_verify() {
        let shown = |saved| reason(&Error::SendQueueWedgeError(Box::new(saved)));
        assert_eq!(
            shown(QueueWedgeError::CrossVerificationRequired),
            Some(VERIFY_YOURSELF)
        );
        let users = Vec::new();
        assert_eq!(
            shown(QueueWedgeError::IdentityViolations { users }),
            Some(VERIFY_AGAIN)
        );
        let msg = "too large".into();
        assert_eq!(shown(QueueWedgeError::GenericApiError { msg }), None);
    }
}

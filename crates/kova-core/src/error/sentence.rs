use super::Error;
use crate::one_line;

const MAX_DETAIL: usize = 90;
const TECHNICAL: [char; 7] = [':', '`', '{', '_', '[', '(', '"'];
const TRY_AGAIN: &str = "Try again in a moment.";

impl Error {
    pub fn sentence(&self) -> String {
        match self {
            Error::Matrix { action, message } => {
                format!("Couldn't {action}. {}", detail(message))
            }
            Error::Refused { .. } | Error::TooLarge { .. } => self.to_string(),
            Error::NoDataDirectory => "Couldn't find a folder to store your data in.".into(),
            Error::Storage(_) => {
                "Couldn't read or write local files. Check your disk space.".into()
            }
            Error::SessionFile(_) => "Couldn't read your saved session. Log in again.".into(),
            Error::Runtime(_) | Error::Random(_) => {
                "Couldn't start properly. Restart Kova and try again.".into()
            }
        }
    }
}

fn detail(message: &str) -> String {
    let message = one_line(message);
    if message.is_empty() || message.len() > MAX_DETAIL || message.contains(TECHNICAL) {
        return TRY_AGAIN.to_owned();
    }
    let mut chars = message.chars();
    let mut text: String = chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .collect();
    if !text.ends_with(['.', '?', '!']) {
        text.push('.');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(message: &str) -> String {
        Error::Matrix {
            action: "change the role",
            message: message.into(),
        }
        .sentence()
    }

    #[test]
    fn plain_details_stay_and_technical_ones_do_not() {
        assert_eq!(
            shown("no space is picked"),
            "Couldn't change the role. No space is picked."
        );
        assert_eq!(
            shown("power levels error: a creator is in the `users` map"),
            "Couldn't change the role. Try again in a moment."
        );
    }
}

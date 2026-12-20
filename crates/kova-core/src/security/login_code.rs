use std::{fmt, sync::Arc};

use matrix_sdk::{Client, ruma::api::client::session::get_login_token};

use crate::{Error, auth::Authorizer};

const ACTION: &str = "make a login code";

#[derive(Clone)]
pub struct LoginCode {
    pub code: Arc<str>,
    pub expires_in_ms: u64,
}

// The code opens the account, so it must not reach a log.
impl fmt::Debug for LoginCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoginCode")
    }
}

pub(super) async fn make(client: &Client, auth: &Authorizer) -> Result<LoginCode, Error> {
    let response = auth
        .run(client, ACTION, None, |data| {
            let mut request = get_login_token::v1::Request::new();
            request.auth = data;
            let request = client.send(request);
            async move { request.await }
        })
        .await?;
    Ok(LoginCode {
        code: response.login_token.into(),
        expires_in_ms: u64::try_from(response.expires_in.as_millis()).unwrap_or(u64::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_code_is_never_printed() {
        let code = LoginCode {
            code: "secret".into(),
            expires_in_ms: 1,
        };
        assert!(!format!("{code:?}").contains("secret"));
    }
}

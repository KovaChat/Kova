use std::sync::Mutex;

use kova_platform::time::timeout;
use matrix_sdk::reqwest::Url;
use tokio::sync::oneshot::{self, Sender};

use super::{LOGIN_TIMEOUT, TOO_LONG, belongs_to};
use crate::Error;

static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);

struct Waiting {
    state: String,
    found: Sender<Url>,
}

pub(super) struct Return;

impl Return {
    pub fn registered() -> String {
        "com.github.alessiodam.kova:/login".into()
    }

    pub async fn prepare() -> Result<Self, Error> {
        Ok(Self)
    }

    pub fn redirect(&self) -> Url {
        Url::parse(&Self::registered()).expect("redirect is a url")
    }

    pub fn wait(self, state: &str) -> impl Future<Output = Result<Url, Error>> + use<> {
        let (found, receiver) = oneshot::channel();
        *WAITING.lock().expect("login lock is not poisoned") = Some(Waiting {
            state: state.to_owned(),
            found,
        });
        async {
            timeout(LOGIN_TIMEOUT, receiver)
                .await
                .ok()
                .and_then(Result::ok)
                .ok_or(TOO_LONG)
        }
    }
}

pub(crate) fn returned(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let expected = Return.redirect();
    if (url.scheme(), url.path()) != (expected.scheme(), expected.path()) {
        return false;
    }
    WAITING
        .lock()
        .expect("login lock is not poisoned")
        .take_if(|waiting| belongs_to(&url, &waiting.state))
        .is_some_and(|waiting| waiting.found.send(url).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_link_of_the_login_ends_the_wait() {
        let login = Return.wait("b");
        assert!(!returned("https://example.org/login?code=a&state=b"));
        assert!(!returned(
            "com.github.alessiodam.kova:/login?code=x&state=forged"
        ));
        assert!(returned("com.github.alessiodam.kova:/login?code=a&state=b"));
        assert!(!returned(
            "com.github.alessiodam.kova:/login?code=c&state=b"
        ));
        assert_eq!(login.await.unwrap().query(), Some("code=a&state=b"));
    }
}

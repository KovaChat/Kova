use kova_platform::{page, time::timeout};
use matrix_sdk::reqwest::Url;

use super::{LOGIN_TIMEOUT, TOO_LONG, belongs_to};
use crate::Error;

pub(super) struct Return;

impl Return {
    pub async fn prepare() -> Result<Self, Error> {
        Ok(Self)
    }

    pub fn registered() -> String {
        page::login_address()
    }

    pub fn redirect(&self) -> Url {
        Url::parse(&Self::registered()).expect("the address of the page is a url")
    }

    pub fn wait(self, state: &str) -> impl Future<Output = Result<Url, Error>> + use<> {
        let state = state.to_owned();
        async move {
            let returned = async {
                loop {
                    let url = Url::parse(&page::next_login().await);
                    if let Some(url) = url.ok().filter(|url| belongs_to(url, &state)) {
                        return url;
                    }
                }
            };
            timeout(LOGIN_TIMEOUT, returned).await.map_err(|_| TOO_LONG)
        }
    }
}

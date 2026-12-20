use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

use matrix_sdk::{
    Client,
    ruma::{
        ClientSecret, OwnedClientSecret, OwnedSessionId, SessionId, UInt,
        api::client::{
            account::{
                request_3pid_management_token_via_email, request_password_change_token_via_email,
                request_registration_token_via_email,
            },
            uiaa::{AuthData, AuthType, MatrixUserIdentifier, UiaaInfo, UserIdentifier},
        },
    },
};
use rustc_hash::FxHashMap;
use serde_json::{Map, Value, json};
use tokio::sync::{mpsc::UnboundedSender, oneshot};

use crate::{Error, Event};

pub(crate) const CANCELLED: &str = "You canceled it.";
pub(crate) const WRONG_CODE: &str = "That code is wrong or too old.";
const FALLBACK_COST: usize = 100;
const EMAIL_COST: usize = 10;

#[derive(Clone, Debug)]
pub struct AuthPrompt {
    pub id: u64,
    pub action: &'static str,
    pub stage: AuthStage,
    pub problem: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthStage {
    Password,
    RegistrationToken,
    Terms(Vec<Policy>),
    Email,
    EmailSent(Arc<str>),
    PhoneCode(Arc<str>),
    Browser(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    pub name: Arc<str>,
    pub url: Arc<str>,
}

#[derive(Debug)]
pub enum AuthAnswer {
    Text(String),
    Continue,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EmailPurpose {
    Register,
    ResetPassword,
    AddContact,
}

pub(crate) struct ContactProof {
    pub secret: OwnedClientSecret,
    pub session: String,
}

#[derive(Clone)]
pub(crate) struct Authorizer {
    events: UnboundedSender<Event>,
    waiting: Arc<Mutex<FxHashMap<u64, oneshot::Sender<AuthAnswer>>>>,
    next: Arc<AtomicU64>,
}

impl Authorizer {
    pub fn new(events: UnboundedSender<Event>) -> Self {
        Self {
            events,
            waiting: Arc::default(),
            next: Arc::default(),
        }
    }

    pub fn answer(&self, id: u64, answer: AuthAnswer) {
        let waiting = self
            .waiting
            .lock()
            .expect("auth prompt lock is not poisoned")
            .remove(&id);
        if let Some(waiting) = waiting {
            let _ = waiting.send(answer);
        }
    }

    pub async fn run<T, E, F>(
        &self,
        client: &Client,
        action: &'static str,
        mut password: Option<String>,
        mut request: impl FnMut(Option<AuthData>) -> F,
    ) -> Result<T, Error>
    where
        E: Into<matrix_sdk::Error>,
        F: Future<Output = Result<T, E>>,
    {
        let mut auth = None;
        loop {
            let error = match request(auth.take()).await {
                Ok(response) => return Ok(response),
                Err(error) => error.into(),
            };
            let Some(info) = error.as_uiaa_response() else {
                return Err(Error::matrix(action)(&error));
            };
            auth = Some(self.stage(client, action, info, &mut password).await?);
        }
    }

    pub async fn stage(
        &self,
        client: &Client,
        action: &'static str,
        info: &UiaaInfo,
        password: &mut Option<String>,
    ) -> Result<AuthData, Error> {
        let stage = next_stage(info)
            .ok_or_else(|| Error::text(action, "the homeserver offers no way to confirm this"))?;
        let problem: Option<Arc<str>> = info
            .auth_error
            .as_ref()
            .map(|error| Arc::from(error.message.as_str()));
        let ask = |stage| self.ask(action, stage, problem.clone());
        let mut data = Map::new();
        match &stage {
            AuthType::Dummy => {}
            AuthType::Password => {
                let password = match password.take() {
                    Some(password) => password,
                    None => ask(AuthStage::Password).await?,
                };
                let user = client
                    .user_id()
                    .ok_or_else(|| Error::text(action, "the account is not logged in"))?;
                let user = UserIdentifier::Matrix(MatrixUserIdentifier::new(user.to_string()));
                data.insert("identifier".into(), json!(user));
                data.insert("password".into(), password.into());
            }
            AuthType::RegistrationToken => {
                let token = ask(AuthStage::RegistrationToken).await?;
                data.insert("token".into(), token.trim().into());
            }
            AuthType::Terms => {
                let terms = info.params::<Value>(&AuthType::Terms).ok().flatten();
                ask(AuthStage::Terms(policies(terms.as_ref()))).await?;
            }
            AuthType::EmailIdentity => {
                let proof = self
                    .prove_email(
                        client,
                        action,
                        EmailPurpose::Register,
                        None,
                        problem.clone(),
                    )
                    .await?;
                data.insert("threepid_creds".into(), proof.credentials());
            }
            stage => {
                let session = info.session.clone().unwrap_or_default();
                let url = info
                    .params::<Value>(stage)
                    .ok()
                    .flatten()
                    .as_ref()
                    .and_then(|params| params.get("url"))
                    .and_then(Value::as_str)
                    .map_or_else(
                        || {
                            format!(
                                "{}_matrix/client/v3/auth/{stage}/fallback/web?session={session}",
                                client.homeserver()
                            )
                        },
                        ToOwned::to_owned,
                    );
                ask(AuthStage::Browser(url.into())).await?;
                return Ok(AuthData::fallback_acknowledgement(session));
            }
        }
        AuthData::new(stage.as_str(), info.session.clone(), data)
            .map_err(|error| Error::matrix(action)(&error))
    }

    pub async fn approve_in_browser(&self, action: &'static str, url: &str) -> Result<(), Error> {
        self.ask(action, AuthStage::Browser(url.into()), None)
            .await
            .map(drop)
    }

    pub async fn prove_email(
        &self,
        client: &Client,
        action: &'static str,
        purpose: EmailPurpose,
        address: Option<String>,
        problem: Option<Arc<str>>,
    ) -> Result<ContactProof, Error> {
        let address = match address {
            Some(address) => address,
            None => self.ask(action, AuthStage::Email, problem).await?,
        };
        let address = address.trim().to_owned();
        let secret = ClientSecret::new();
        let attempt = UInt::from(1u32);
        let (secret_copy, email) = (secret.clone(), address.clone());
        let sent = match purpose {
            EmailPurpose::Register => client
                .send(request_registration_token_via_email::v3::Request::new(
                    secret_copy,
                    email,
                    attempt,
                ))
                .await
                .map(|response| response.sid),
            EmailPurpose::ResetPassword => client
                .send(request_password_change_token_via_email::v3::Request::new(
                    secret_copy,
                    email,
                    attempt,
                ))
                .await
                .map(|response| response.sid),
            EmailPurpose::AddContact => client
                .send(request_3pid_management_token_via_email::v3::Request::new(
                    secret_copy,
                    email,
                    attempt,
                ))
                .await
                .map(|response| response.sid),
        };
        let session = sent
            .map_err(|error| Error::matrix(action)(&error))?
            .to_string();
        self.ask(action, AuthStage::EmailSent(address.into()), None)
            .await?;
        Ok(ContactProof { secret, session })
    }

    pub async fn confirm_email(
        &self,
        action: &'static str,
        address: Arc<str>,
    ) -> Result<(), Error> {
        self.ask(action, AuthStage::EmailSent(address), None)
            .await
            .map(drop)
    }

    pub async fn ask_code(&self, action: &'static str, number: Arc<str>) -> Result<String, Error> {
        self.ask(action, AuthStage::PhoneCode(number), None).await
    }

    pub async fn prove_phone(
        &self,
        client: &Client,
        action: &'static str,
        country: &str,
        number: &str,
    ) -> Result<ContactProof, Error> {
        let secret = ClientSecret::new();
        let sent = client
            .account()
            .request_3pid_msisdn_token(&secret, country, number, UInt::from(1u32))
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
        let code = self.ask_code(action, number.into()).await?;
        let proof = ContactProof {
            secret,
            session: sent.sid.to_string(),
        };
        if let Some(url) = sent.submit_url {
            let body = json!({
                "sid": proof.session,
                "client_secret": proof.secret,
                "token": code.trim(),
            });
            let answer = client
                .http_client()
                .raw()
                .post(url)
                .header("Content-Type", "application/json")
                .body(body.to_string())
                .send()
                .await
                .map_err(|error| Error::matrix(action)(&error))?;
            let text = answer.text().await.unwrap_or_default();
            let accepted = serde_json::from_str::<Value>(&text)
                .is_ok_and(|answer| answer.get("success") == Some(&Value::Bool(true)));
            if !accepted {
                return Err(Error::Refused {
                    action,
                    reason: WRONG_CODE,
                });
            }
        }
        Ok(proof)
    }

    async fn ask(
        &self,
        action: &'static str,
        stage: AuthStage,
        problem: Option<Arc<str>>,
    ) -> Result<String, Error> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (answer, answered) = oneshot::channel();
        self.waiting
            .lock()
            .expect("auth prompt lock is not poisoned")
            .insert(id, answer);
        let _ = self.events.send(Event::Auth(AuthPrompt {
            id,
            action,
            stage,
            problem,
        }));
        match answered.await {
            Ok(AuthAnswer::Text(text)) => Ok(text),
            Ok(AuthAnswer::Continue) => Ok(String::new()),
            Ok(AuthAnswer::Cancel) | Err(_) => Err(Error::Refused {
                action,
                reason: CANCELLED,
            }),
        }
    }
}

impl ContactProof {
    pub fn session(&self) -> Result<OwnedSessionId, Error> {
        SessionId::parse(&self.session).map_err(|error| Error::matrix("confirm the email")(&error))
    }

    pub fn credentials(&self) -> Value {
        json!({ "sid": self.session, "client_secret": self.secret })
    }
}

fn next_stage(info: &UiaaInfo) -> Option<AuthType> {
    info.flows
        .iter()
        .filter(|flow| {
            info.completed
                .iter()
                .all(|completed| flow.stages.contains(completed))
        })
        .filter_map(|flow| {
            let mut left = flow
                .stages
                .iter()
                .filter(|stage| !info.completed.contains(stage));
            let next = left.clone().next()?;
            Some((left.by_ref().map(cost).sum::<usize>(), next))
        })
        .min_by_key(|(cost, _)| *cost)
        .map(|(_, stage)| stage.clone())
}

fn cost(stage: &AuthType) -> usize {
    match stage {
        AuthType::Dummy
        | AuthType::Password
        | AuthType::RegistrationToken
        | AuthType::Terms
        | AuthType::OAuth => 1,
        AuthType::EmailIdentity => EMAIL_COST,
        _ => FALLBACK_COST,
    }
}

pub(crate) fn policies(params: Option<&Value>) -> Vec<Policy> {
    let Some(policies) = params
        .and_then(|params| params.get("policies"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    policies
        .iter()
        .filter_map(|(id, policy)| {
            let languages = policy.as_object()?;
            let translated = languages
                .get("en")
                .or_else(|| languages.values().find(|value| value.is_object()))?;
            Some(Policy {
                name: translated
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .into(),
                url: translated.get("url")?.as_str()?.into(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::api::client::uiaa::AuthFlow;

    use super::*;

    fn info(flows: &[&[AuthType]], completed: &[AuthType]) -> UiaaInfo {
        let mut info = UiaaInfo::new(
            flows
                .iter()
                .map(|stages| AuthFlow::new(stages.to_vec()))
                .collect(),
        );
        info.completed = completed.to_vec();
        info
    }

    #[test]
    fn the_easiest_flow_that_fits_the_finished_stages_wins() {
        let captcha: &[AuthType] = &[AuthType::ReCaptcha, AuthType::Dummy];
        let terms: &[AuthType] = &[AuthType::Terms, AuthType::RegistrationToken];
        assert_eq!(
            next_stage(&info(&[captcha, terms], &[])),
            Some(AuthType::Terms)
        );
        assert_eq!(
            next_stage(&info(&[captcha, terms], &[AuthType::Terms])),
            Some(AuthType::RegistrationToken)
        );
        assert_eq!(
            next_stage(&info(&[captcha, terms], &[AuthType::ReCaptcha])),
            Some(AuthType::Dummy)
        );
        assert_eq!(next_stage(&info(&[], &[])), None);
    }

    #[test]
    fn terms_prefer_english_and_skip_broken_entries() {
        let params = json!({ "policies": {
            "privacy": {
                "version": "1",
                "fr": { "name": "Vie privée", "url": "https://x.org/fr" },
                "en": { "name": "Privacy", "url": "https://x.org/en" }
            },
            "broken": { "version": "1" }
        }});
        assert_eq!(
            policies(Some(&params)),
            [Policy {
                name: "Privacy".into(),
                url: "https://x.org/en".into()
            }]
        );
    }
}

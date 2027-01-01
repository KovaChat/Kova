use std::{sync::Arc, time::Duration};

use matrix_sdk::{
    AuthApi, Client, reqwest,
    ruma::{
        api::client::{
            account::{change_password, deactivate},
            discovery::get_authorization_server_metadata::v1::{
                AccountManagementActionData, AuthorizationServerMetadata,
            },
        },
        events::invite_permission_config::{
            InvitePermissionAction, InvitePermissionConfigEventContent,
        },
        thirdparty::Medium,
    },
};
use serde::Deserialize;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Error, Event,
    auth::{Authorizer, ContactProof, EmailPurpose},
    engine::Signal,
    one_line, working,
};

const PASSWORD_ACTION: &str = "change your password";
const EMAIL_ACTION: &str = "add the email address";
const PHONE_ACTION: &str = "add the phone number";
const REMOVE_ACTION: &str = "remove the contact";
const DEACTIVATE_ACTION: &str = "deactivate the account";
const INVITES_ACTION: &str = "change who can invite you";
const SUPPORT_ACTION: &str = "load the homeserver contacts";
const MANAGE_ACTION: &str = "open the account page";
const VERSION_PATH: &str = "/_matrix/federation/v1/version";
const LONGEST_VERSION_REQUEST: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactKind {
    Email,
    Phone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contact {
    pub kind: ContactKind,
    pub address: Arc<str>,
    pub added_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct AccountDetails {
    pub contacts: Vec<Contact>,
    pub can_change_password: bool,
    pub can_change_contacts: bool,
    pub can_deactivate: bool,
    pub managed_in_browser: bool,
    pub invites_blocked: bool,
    pub server_software: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerContact {
    pub role: Arc<str>,
    pub matrix_id: Option<Arc<str>>,
    pub email: Option<Arc<str>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerSupport {
    pub contacts: Vec<ServerContact>,
    pub page: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountPage {
    Profile,
    Sessions,
    ResetEncryption,
    Deactivate,
}

#[derive(Debug)]
pub enum AccountCommand {
    Load,
    ChangePassword {
        current: Option<String>,
        new: String,
        log_out_devices: bool,
    },
    AddEmail(String),
    AddPhone {
        country: String,
        number: String,
    },
    RemoveContact(Contact),
    SetInvitesBlocked(bool),
    Deactivate {
        password: Option<String>,
        erase: bool,
    },
    OpenPage(AccountPage),
    LoadSupport,
}

#[derive(Debug)]
pub enum AccountEvent {
    Details(AccountDetails),
    PasswordChanged,
    Support(ServerSupport),
    Failed(Error),
}

pub(crate) fn spawn(
    client: Client,
    account_id: String,
    auth: Authorizer,
    command: AccountCommand,
    events: UnboundedSender<Event>,
    signals: UnboundedSender<Signal>,
) {
    let working = working::start(&command, &events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let result = match command {
            AccountCommand::Load => Ok(Some(AccountEvent::Details(load(&client).await))),
            AccountCommand::ChangePassword {
                current,
                new,
                log_out_devices,
            } => change(&client, &auth, current, new, log_out_devices)
                .await
                .map(|()| Some(AccountEvent::PasswordChanged)),
            AccountCommand::AddEmail(address) => {
                reload(&client, add_email(&client, &auth, address).await).await
            }
            AccountCommand::AddPhone { country, number } => {
                reload(&client, add_phone(&client, &auth, &country, &number).await).await
            }
            AccountCommand::RemoveContact(contact) => {
                let medium = match contact.kind {
                    ContactKind::Email => Medium::Email,
                    ContactKind::Phone => Medium::Msisdn,
                };
                let removed = client
                    .account()
                    .delete_3pid(&contact.address, medium, None)
                    .await
                    .map(drop)
                    .map_err(|error| Error::matrix(REMOVE_ACTION)(&error));
                reload(&client, removed).await
            }
            AccountCommand::SetInvitesBlocked(blocked) => {
                let mut config = InvitePermissionConfigEventContent::new();
                config.default_action = blocked.then_some(InvitePermissionAction::Block);
                let set = client
                    .account()
                    .set_invite_permission_config(config)
                    .await
                    .map(drop)
                    .map_err(|error| Error::matrix(INVITES_ACTION)(&error));
                reload(&client, set).await
            }
            AccountCommand::Deactivate { password, erase } => {
                deactivate(&client, &auth, password, erase).await.map(|()| {
                    let _ = signals.send(Signal::SessionEnded {
                        account_id,
                        soft: false,
                    });
                    None
                })
            }
            AccountCommand::OpenPage(page) => open_page(&client, page).await.map(|url| {
                let _ = events.send(Event::OpenLink(url));
                None
            }),
            AccountCommand::LoadSupport => support(&client)
                .await
                .map(|support| Some(AccountEvent::Support(support))),
        };
        match result {
            Ok(Some(event)) => drop(events.send(Event::Account(event))),
            Ok(None) => {}
            Err(error) => drop(events.send(Event::Account(AccountEvent::Failed(error)))),
        }
    });
}

async fn reload(client: &Client, result: Result<(), Error>) -> Result<Option<AccountEvent>, Error> {
    result?;
    Ok(Some(AccountEvent::Details(load(client).await)))
}

async fn load(client: &Client) -> AccountDetails {
    let account = client.account();
    let managed = is_oauth(client);
    let capabilities = client.homeserver_capabilities();
    AccountDetails {
        contacts: account
            .get_3pids()
            .await
            .map(|response| response.threepids)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|contact| {
                Some(Contact {
                    kind: match contact.medium {
                        Medium::Email => ContactKind::Email,
                        Medium::Msisdn => ContactKind::Phone,
                        _ => return None,
                    },
                    address: contact.address.into(),
                    added_ms: contact.added_at.get().into(),
                })
            })
            .collect(),
        can_change_password: !managed && capabilities.can_change_password().await.unwrap_or(true),
        can_change_contacts: !managed
            && capabilities
                .can_change_thirdparty_ids()
                .await
                .unwrap_or(true),
        can_deactivate: !managed,
        managed_in_browser: managed,
        invites_blocked: account
            .fetch_invite_permission_config()
            .await
            .ok()
            .flatten()
            .is_some_and(|config| config.default_action == Some(InvitePermissionAction::Block)),
        server_software: kova_platform::time::timeout(
            LONGEST_VERSION_REQUEST,
            server_software(client),
        )
        .await
        .ok()
        .flatten(),
    }
}

async fn server_software(client: &Client) -> Option<Arc<str>> {
    let url = client.homeserver().join(VERSION_PATH).ok()?;
    let body = reqwest::get(url).await.ok()?.text().await.ok()?;
    parse_software(&body)
}

fn parse_software(body: &str) -> Option<Arc<str>> {
    let answer: VersionAnswer = serde_json::from_str(body).ok()?;
    let VersionedServer { name, version } = answer.server;
    Some(one_line(&format!("{name} {version}")).trim().into())
}

async fn change(
    client: &Client,
    auth: &Authorizer,
    current: Option<String>,
    new: String,
    log_out_devices: bool,
) -> Result<(), Error> {
    auth.run(client, PASSWORD_ACTION, current, |data| {
        let mut request = change_password::v3::Request::new(new.clone());
        request.logout_devices = log_out_devices;
        request.auth = data;
        async move { client.send(request).await }
    })
    .await
    .map(drop)
}

async fn add_email(client: &Client, auth: &Authorizer, address: String) -> Result<(), Error> {
    let proof = auth
        .prove_email(
            client,
            EMAIL_ACTION,
            EmailPurpose::AddContact,
            Some(address),
            None,
        )
        .await?;
    add_contact(client, auth, EMAIL_ACTION, &proof).await
}

async fn add_phone(
    client: &Client,
    auth: &Authorizer,
    country: &str,
    number: &str,
) -> Result<(), Error> {
    let country = country.trim().to_uppercase();
    let proof = auth
        .prove_phone(client, PHONE_ACTION, &country, number.trim())
        .await?;
    add_contact(client, auth, PHONE_ACTION, &proof).await
}

async fn add_contact(
    client: &Client,
    auth: &Authorizer,
    action: &'static str,
    proof: &ContactProof,
) -> Result<(), Error> {
    let account = client.account();
    let session = proof.session()?;
    auth.run(client, action, None, |data| {
        account.add_3pid(&proof.secret, &session, data)
    })
    .await
    .map(drop)
}

async fn deactivate(
    client: &Client,
    auth: &Authorizer,
    password: Option<String>,
    erase: bool,
) -> Result<(), Error> {
    auth.run(client, DEACTIVATE_ACTION, password, |data| {
        let mut request = deactivate::v3::Request::new();
        request.auth = data;
        request.erase = erase;
        async move { client.send(request).await }
    })
    .await
    .map(drop)
}

async fn open_page(client: &Client, page: AccountPage) -> Result<Arc<str>, Error> {
    management_url(
        client,
        match page {
            AccountPage::Profile => AccountManagementActionData::Profile,
            AccountPage::Sessions => AccountManagementActionData::DevicesList,
            AccountPage::ResetEncryption => AccountManagementActionData::CrossSigningReset,
            AccountPage::Deactivate => AccountManagementActionData::AccountDeactivate,
        },
    )
    .await
    .ok_or(Error::Refused {
        action: MANAGE_ACTION,
        reason: "This homeserver has no account page.",
    })
}

pub(crate) fn is_oauth(client: &Client) -> bool {
    matches!(client.auth_api(), Some(AuthApi::OAuth(_)))
}

pub(crate) async fn management_url(
    client: &Client,
    action: AccountManagementActionData<'_>,
) -> Option<Arc<str>> {
    let metadata: AuthorizationServerMetadata =
        client.oauth().cached_server_metadata().await.ok()?;
    metadata
        .account_management_url_with_action(action)
        .map(|url| Arc::from(url.as_str()))
}

#[derive(Deserialize)]
struct SupportFile {
    #[serde(default)]
    contacts: Vec<SupportContact>,
    support_page: Option<String>,
}

#[derive(Deserialize)]
struct SupportContact {
    #[serde(default)]
    role: String,
    matrix_id: Option<String>,
    email_address: Option<String>,
}

#[derive(Deserialize)]
struct VersionAnswer {
    server: VersionedServer,
}

#[derive(Deserialize)]
struct VersionedServer {
    name: String,
    #[serde(default)]
    version: String,
}

async fn support(client: &Client) -> Result<ServerSupport, Error> {
    let server = client
        .user_id()
        .expect("session is logged in")
        .server_name()
        .to_owned();
    let url = format!("https://{server}/.well-known/matrix/support");
    let response = reqwest::get(url)
        .await
        .map_err(|error| Error::matrix(SUPPORT_ACTION)(&error))?;
    if !response.status().is_success() {
        return Err(Error::Refused {
            action: SUPPORT_ACTION,
            reason: "This homeserver does not publish any.",
        });
    }
    let body = response
        .text()
        .await
        .map_err(|error| Error::matrix(SUPPORT_ACTION)(&error))?;
    parse_support(&body).map_err(|error| Error::matrix(SUPPORT_ACTION)(&error))
}

fn parse_support(body: &str) -> Result<ServerSupport, serde_json::Error> {
    let file: SupportFile = serde_json::from_str(body)?;
    Ok(ServerSupport {
        contacts: file
            .contacts
            .into_iter()
            .filter(|contact| contact.matrix_id.is_some() || contact.email_address.is_some())
            .map(|contact| ServerContact {
                role: contact.role.trim_start_matches("m.role.").into(),
                matrix_id: contact.matrix_id.map(Arc::from),
                email: contact.email_address.map(Arc::from),
            })
            .collect(),
        page: file.support_page.map(Arc::from),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_homeserver_names_its_software() {
        let answer = r#"{"server":{"name":"Synapse","version":"1.167.0"}}"#;
        assert_eq!(parse_software(answer).as_deref(), Some("Synapse 1.167.0"));
        let answer = r#"{"server":{"name":"Tuwunel"}}"#;
        assert_eq!(parse_software(answer).as_deref(), Some("Tuwunel"));
        assert_eq!(parse_software("<html>"), None);
    }

    #[test]
    fn support_contacts_without_an_address_are_dropped() {
        let support = parse_support(
            r#"{"contacts":[{"role":"m.role.admin","matrix_id":"@a:x.org"},{"role":"m.role.security"}],
                "support_page":"https://x.org/help"}"#,
        )
        .unwrap();
        assert_eq!(support.contacts.len(), 1);
        assert_eq!(&*support.contacts[0].role, "admin");
        assert_eq!(support.page.as_deref(), Some("https://x.org/help"));
        assert_eq!(parse_support("{}").unwrap(), ServerSupport::default());
    }
}

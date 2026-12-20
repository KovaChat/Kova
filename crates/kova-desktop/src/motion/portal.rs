use futures_util::StreamExt;
use zbus::{Connection, MatchRule, MessageStream, OwnedVariant, message::Type};

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const CHANGED: &str = "SettingChanged";
const SHARED: (&str, &str) = ("org.freedesktop.appearance", "reduced-motion");
const GNOME: (&str, &str) = ("org.gnome.desktop.interface", "enable-animations");

pub async fn follow(mut reduced: impl FnMut(bool)) -> zbus::Result<()> {
    let connection = Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(DESKTOP)
        .interface(SETTINGS)
        .member(CHANGED)
        .build()?;
    let mut changes = MessageStream::for_match_rule(rule, &connection, None).await?;
    reduced(wants_less(&connection).await?);
    while let Some(change) = changes.next().await {
        let body = change?.body();
        let Ok((namespace, key, _)) = body.deserialize::<(&str, &str, OwnedVariant)>() else {
            continue;
        };
        if [SHARED, GNOME].contains(&(namespace, key)) {
            reduced(wants_less(&connection).await?);
        }
    }
    Ok(())
}

async fn wants_less(connection: &Connection) -> zbus::Result<bool> {
    let shared = read(connection, SHARED).await;
    if let Ok(value) = shared.as_ref().map(u32::try_from) {
        return Ok(value? == 1);
    }
    let value = read(connection, GNOME).await?;
    Ok(!bool::try_from(value)?)
}

async fn read(connection: &Connection, setting: (&str, &str)) -> zbus::Result<OwnedVariant> {
    connection
        .call_method(Some(DESKTOP), PATH, Some(SETTINGS), "ReadOne", &setting)
        .await?
        .body()
        .deserialize()
}

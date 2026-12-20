use futures_util::StreamExt;
use zbus::{Connection, MatchRule, MessageStream, message::Type};

use super::{IDLE_AFTER, Levels, set, set_all};

const SERVICE: &str = "org.gnome.Mutter.IdleMonitor";
const PATH: &str = "/org/gnome/Mutter/IdleMonitor/Core";
const WATCH_FIRED: &str = "WatchFired";

pub async fn run(levels: &Levels) -> zbus::Result<()> {
    let connection = Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(SERVICE)
        .path(PATH)
        .interface(SERVICE)
        .member(WATCH_FIRED)
        .build()?;
    let mut fired = MessageStream::for_match_rule(rule, &connection, None).await?;
    let mut watches = [0; IDLE_AFTER.len()];
    for (watch, after) in watches.iter_mut().zip(IDLE_AFTER) {
        *watch = connection
            .call_method(
                Some(SERVICE),
                PATH,
                Some(SERVICE),
                "AddIdleWatch",
                &(after.as_millis() as u64),
            )
            .await?
            .body()
            .deserialize::<u32>()?;
    }
    set_all(levels, false);
    while let Some(message) = fired.next().await {
        let fired = message?.body().deserialize::<u32>()?;
        let Some(level) = watches.iter().position(|watch| *watch == fired) else {
            set_all(levels, false);
            continue;
        };
        set(&levels[level], true);
        if level == 0 {
            connection
                .call_method(
                    Some(SERVICE),
                    PATH,
                    Some(SERVICE),
                    "AddUserActiveWatch",
                    &(),
                )
                .await?;
        }
    }
    Ok(())
}

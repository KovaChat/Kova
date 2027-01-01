use futures_util::StreamExt;
use gpui::{AppContext, AsyncApp, Context, Task, WeakEntity};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use zbus::{
    Connection, MatchRule, MessageStream, ObjectPath, interface, message::Type,
    object_server::SignalEmitter,
};

use super::{
    icon::{ICON_SIZE, icon},
    menu::{self, Menu},
};
use crate::controller::Controller;

const PATH: &str = "/StatusNotifierItem";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const REGISTER: &str = "RegisterStatusNotifierItem";
const DBUS: &str = "org.freedesktop.DBus";
const NAME_OWNER_CHANGED: &str = "NameOwnerChanged";
const TITLE: &str = "Kova";

type Pixmap = Vec<(i32, i32, Vec<u8>)>;

pub enum Message {
    Open,
    Exit,
    Attention(bool),
    WatcherChanged,
}

struct Item {
    attention: bool,
    messages: UnboundedSender<Message>,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "Communications"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        "kova"
    }

    #[zbus(property)]
    fn title(&self) -> &str {
        TITLE
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        status(self.attention)
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Pixmap {
        pixmap(self.attention)
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> &str {
        ""
    }

    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Pixmap {
        pixmap(true)
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str_unchecked(menu::PATH)
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Pixmap, String, String) {
        let text = if self.attention {
            "Unread messages"
        } else {
            "No unread messages"
        };
        (String::new(), Vec::new(), TITLE.into(), text.into())
    }

    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.messages.send(Message::Open);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.messages.send(Message::Open);
    }

    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(signal)]
    async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

fn pixmap(attention: bool) -> Pixmap {
    vec![(ICON_SIZE, ICON_SIZE, icon(attention))]
}

fn status(attention: bool) -> &'static str {
    if attention {
        "NeedsAttention"
    } else {
        "Active"
    }
}

pub struct Tray {
    attention: Option<bool>,
    messages: UnboundedSender<Message>,
    _task: Task<()>,
}

impl Tray {
    pub fn new(cx: &mut Context<Controller>) -> Self {
        let (messages, receiver) = mpsc::unbounded_channel();
        let sender = messages.clone();
        let task =
            cx.spawn(async move |controller, cx| run(sender, receiver, controller, cx).await);
        Self {
            attention: None,
            messages,
            _task: task,
        }
    }

    pub fn set_attention(&mut self, attention: bool) {
        if self.attention != Some(attention) {
            self.attention = Some(attention);
            let _ = self.messages.send(Message::Attention(attention));
        }
    }
}

async fn run(
    sender: UnboundedSender<Message>,
    mut messages: UnboundedReceiver<Message>,
    controller: WeakEntity<Controller>,
    cx: &mut AsyncApp,
) {
    let item = Item {
        attention: false,
        messages: sender.clone(),
    };
    let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    let Ok(connection) = connect(&name, item, Menu::new(sender.clone())).await else {
        return;
    };
    register(&connection, &name).await;
    if let Ok(mut owners) = watcher_owner_changes(&connection).await {
        cx.background_spawn(async move {
            while owners.next().await.is_some() {
                if sender.send(Message::WatcherChanged).is_err() {
                    return;
                }
            }
        })
        .detach();
    }
    while let Some(message) = messages.recv().await {
        match message {
            Message::Attention(attention) => set_attention(&connection, attention).await,
            Message::WatcherChanged => register(&connection, &name).await,
            Message::Open => {
                if controller.update(cx, Controller::show).is_err() {
                    return;
                }
            }
            Message::Exit => cx.update(|cx| cx.quit()),
        }
    }
}

async fn connect(name: &str, item: Item, menu: Menu) -> zbus::Result<Connection> {
    zbus::connection::Builder::session()
        .name(name.to_owned())
        .serve_at(PATH, item)
        .serve_at(menu::PATH, menu)
        .build()
        .await
}

async fn register(connection: &Connection, name: &str) {
    let _ = connection
        .call_method(
            Some(WATCHER),
            WATCHER_PATH,
            Some(WATCHER),
            REGISTER,
            &(name,),
        )
        .await;
}

async fn watcher_owner_changes(connection: &Connection) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(DBUS)
        .member(NAME_OWNER_CHANGED)
        .arg(0, WATCHER)
        .build()?;
    MessageStream::for_match_rule(rule, connection, None).await
}

async fn set_attention(connection: &Connection, attention: bool) {
    let Ok(interface) = connection.object_server().interface::<_, Item>(PATH).await else {
        return;
    };
    interface.get_mut().await.attention = attention;
    let emitter = interface.signal_emitter();
    let _ = Item::new_status(emitter, status(attention)).await;
    let _ = Item::new_icon(emitter).await;
    let _ = Item::new_tool_tip(emitter).await;
}

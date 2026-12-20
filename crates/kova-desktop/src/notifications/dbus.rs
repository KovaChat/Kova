use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use gpui::{App, AsyncApp, Context, Task, WeakEntity};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use zbus::{Connection, MatchRule, MessageStream, Structure, Variant, message::Type};

use super::Post;
use crate::controller::Controller;

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const NOTIFY: &str = "Notify";
const CLOSE: &str = "CloseNotification";
const CAPABILITIES: &str = "GetCapabilities";
const MARKUP: &str = "body-markup";
const ACTION_INVOKED: &str = "ActionInvoked";
const NOTIFICATION_CLOSED: &str = "NotificationClosed";
const APP_NAME: &str = "Kova";
const DESKTOP_ENTRY: &str = "kova";
const CATEGORY: &str = "im.received";
const DEFAULT_ACTION: &str = "default";
const OPEN_LABEL: &str = "Open";
const SERVER_TIMEOUT: i32 = -1;
const GROUP_WINDOW: Duration = Duration::from_secs(120);
const IMAGE_SIZE: u32 = 96;
const BITS_PER_SAMPLE: i32 = 8;
const CHANNELS: i32 = 4;

struct Shown {
    id: u32,
    thread_id: Option<Arc<str>>,
    count: u32,
    at: Instant,
}

type Shared = Rc<RefCell<FxHashMap<Arc<str>, Shown>>>;

enum Order {
    Post(Post),
    Withdraw(Arc<str>),
}

struct Picture {
    width: i32,
    height: i32,
    rgba: Vec<u8>,
}

pub struct Notifier {
    orders: UnboundedSender<Order>,
    _task: Task<()>,
}

impl Notifier {
    pub fn new(cx: &mut Context<Controller>) -> Self {
        let (orders, receiver) = mpsc::unbounded_channel();
        let task = cx.spawn(async move |controller, cx| run(receiver, controller, cx).await);
        Self {
            orders,
            _task: task,
        }
    }

    pub fn post(&mut self, post: Post, _: &App) {
        let _ = self.orders.send(Order::Post(post));
    }

    pub fn withdraw(&mut self, room_id: Arc<str>, _: &App) {
        let _ = self.orders.send(Order::Withdraw(room_id));
    }
}

async fn run(
    mut orders: UnboundedReceiver<Order>,
    controller: WeakEntity<Controller>,
    cx: &mut AsyncApp,
) {
    let shown = Shared::default();
    let mut pictures: FxHashMap<Arc<str>, Option<Rc<Picture>>> = FxHashMap::default();
    let mut connection: Option<Connection> = None;
    let mut _listener: Option<Task<()>> = None;
    while let Some(order) = orders.recv().await {
        let post = match order {
            Order::Post(post) => post,
            Order::Withdraw(room_id) => {
                let entry = shown.borrow_mut().remove(&room_id);
                if let (Some(entry), Some(bus)) = (entry, &connection) {
                    let _ = bus
                        .call_method(Some(SERVICE), PATH, Some(SERVICE), CLOSE, &(entry.id))
                        .await;
                }
                continue;
            }
        };
        let bus = match &connection {
            Some(bus) => bus.clone(),
            None => {
                let Ok(bus) = Connection::session().await else {
                    continue;
                };
                let (listening, controller) = (bus.clone(), controller.clone());
                let state = shown.clone();
                _listener =
                    Some(cx.spawn(async move |cx| listen(listening, state, controller, cx).await));
                connection = Some(bus.clone());
                bus
            }
        };
        let picture = match post.avatar {
            Some((key, bytes)) => match pictures.get(&key) {
                Some(picture) => picture.clone(),
                None => {
                    let decoded = cx
                        .background_executor()
                        .spawn(async move { decode(&bytes) })
                        .await
                        .map(Rc::new);
                    pictures.insert(key, decoded.clone());
                    decoded
                }
            },
            None => None,
        };
        let now = Instant::now();
        let (replaces, count) = match shown.borrow().get(&post.room_id) {
            Some(previous) if now.duration_since(previous.at) < GROUP_WINDOW => {
                (previous.id, previous.count + 1)
            }
            Some(previous) => (previous.id, 1),
            None => (0, 1),
        };
        let body = if reads_markup(&bus).await {
            grouped_body(count, &escaped(&post.body))
        } else {
            grouped_body(count, &post.body)
        };
        let mut hints: HashMap<&str, Variant> = HashMap::from([
            ("desktop-entry", Variant::Str(DESKTOP_ENTRY.into())),
            ("category", Variant::Str(CATEGORY.into())),
            ("suppress-sound", Variant::Bool(true)),
        ]);
        if let Some(picture) = &picture {
            hints.insert(
                "image-data",
                Variant::from(Structure::from((
                    picture.width,
                    picture.height,
                    picture.width * CHANNELS,
                    true,
                    BITS_PER_SAMPLE,
                    CHANNELS,
                    picture.rgba.as_slice(),
                ))),
            );
        }
        let reply = bus
            .call_method(
                Some(SERVICE),
                PATH,
                Some(SERVICE),
                NOTIFY,
                &(
                    APP_NAME,
                    replaces,
                    "",
                    post.title.as_str(),
                    body.as_str(),
                    [DEFAULT_ACTION, OPEN_LABEL].as_slice(),
                    hints,
                    SERVER_TIMEOUT,
                ),
            )
            .await;
        if let Ok(id) = reply.and_then(|message| message.body().deserialize::<u32>()) {
            shown.borrow_mut().insert(
                post.room_id,
                Shown {
                    id,
                    thread_id: post.thread_id,
                    count,
                    at: now,
                },
            );
        }
    }
}

async fn listen(
    connection: Connection,
    shown: Shared,
    controller: WeakEntity<Controller>,
    cx: &mut AsyncApp,
) {
    let Ok(rule) = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(SERVICE)
        .path(PATH)
        .build()
    else {
        return;
    };
    let Ok(mut stream) = MessageStream::for_match_rule(rule, &connection, None).await else {
        return;
    };
    while let Some(Ok(message)) = stream.next().await {
        let header = message.header();
        let body = message.body();
        let (id, invoked) = match header.member().map(|member| member.as_str()) {
            Some(ACTION_INVOKED) => match body.deserialize::<(u32, &str)>() {
                Ok((id, _)) => (id, true),
                Err(_) => continue,
            },
            Some(NOTIFICATION_CLOSED) => match body.deserialize::<(u32, u32)>() {
                Ok((id, _)) => (id, false),
                Err(_) => continue,
            },
            _ => continue,
        };
        let target = {
            let mut shown = shown.borrow_mut();
            let room_id = shown
                .iter()
                .find(|(_, entry)| entry.id == id)
                .map(|(room_id, _)| room_id.clone());
            room_id.and_then(|room_id| {
                let entry = shown.remove(&room_id)?;
                Some((room_id, entry.thread_id))
            })
        };
        if invoked && let Some((room_id, thread_id)) = target {
            let _ = controller.update(cx, |controller, cx| {
                controller.open_room(room_id, thread_id, cx)
            });
        }
    }
}

async fn reads_markup(bus: &Connection) -> bool {
    bus.call_method(Some(SERVICE), PATH, Some(SERVICE), CAPABILITIES, &())
        .await
        .and_then(|reply| reply.body().deserialize::<Vec<String>>())
        .is_ok_and(|capabilities| capabilities.iter().any(|name| name == MARKUP))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn grouped_body(count: u32, latest: &str) -> String {
    if count > 1 {
        format!("{count} new messages\n{latest}")
    } else {
        latest.to_owned()
    }
}

fn decode(bytes: &[u8]) -> Option<Picture> {
    let mut image = image::load_from_memory(bytes).ok()?;
    if image.width() > IMAGE_SIZE || image.height() > IMAGE_SIZE {
        image = image.thumbnail(IMAGE_SIZE, IMAGE_SIZE);
    }
    let image = image.into_rgba8();
    Some(Picture {
        width: i32::try_from(image.width()).ok()?,
        height: i32::try_from(image.height()).ok()?,
        rgba: image.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_notifications_count_the_messages_above_the_latest() {
        assert_eq!(grouped_body(1, "hi"), "hi");
        assert_eq!(grouped_body(3, "hi"), "3 new messages\nhi");
    }

    #[test]
    fn message_text_cannot_become_markup() {
        assert_eq!(escaped("<b>a</b> & b"), "&lt;b&gt;a&lt;/b&gt; &amp; b");
    }

    #[test]
    fn avatars_decode_to_rgba_within_the_image_size() {
        let mut png = Vec::new();
        image::RgbaImage::new(200, 100)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let picture = decode(&png).unwrap();
        assert_eq!((picture.width, picture.height), (96, 48));
        assert_eq!(picture.rgba.len(), 96 * 48 * 4);
    }
}

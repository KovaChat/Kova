use std::sync::Arc;

use matrix_sdk::ruma::events::room::message::{
    ImageMessageEventContent, MessageType, RoomMessageEventContent,
};

use crate::one_line;

use super::{BridgeChoice, BridgeLogin, BridgeState};

const QUESTION: &str = "Please enter your ";
const OPTIONS: &str = "Options: ";
const SKIP: &str = "Enter `skip`";
const CONNECTED: &str = "Successfully logged in";
const ALREADY_CONNECTED: &str = "You're already logged in";
const BUSY: &str = "You already have an ongoing";
const WRONG: &str = "Invalid value: ";
const LOGGED_IN_AS: &str = "You're logged in as ";
const UNKNOWN_COMMAND: &str = "Unknown command";
const QR_FILE: &str = "qr.png";
const NEEDS_BROWSER: [&str; 3] = [
    "Login URL:",
    "This login flow requires",
    "Input is not valid JSON",
];
const PASSKEY: &str = "navigator.credentials";
const FAILURES: [&str; 5] = [
    "Login failed",
    "Failed to ",
    "Error ",
    "Invalid login flow",
    "You have reached the maximum",
];
const FAILURE_PREFIXES: [&str; 3] = [
    "Login failed: ",
    "Failed to submit input: ",
    "Failed to start login: ",
];
const SECRETS: [&str; 2] = ["password", "token"];
const HEALTHY: [&str; 6] = [
    "",
    "STARTING",
    "RUNNING",
    "CONNECTING",
    "BACKFILLING",
    "CONNECTED",
];
const RECONNECTING: &str = "TRANSIENT_DISCONNECT";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reply {
    Scan(String),
    Code(Arc<str>),
    Question(Question),
    WrongAnswer(Arc<str>),
    Connected,
    Busy,
    NeedsBrowser,
    Failed(Arc<str>),
    Note(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Question {
    pub title: Arc<str>,
    pub hint: Arc<str>,
    pub choices: Vec<BridgeChoice>,
    pub secret: bool,
}

pub(super) fn read(content: &RoomMessageEventContent) -> Reply {
    match &content.msgtype {
        MessageType::Image(image) if is_qr_code(image) => Reply::Scan(image.body.clone()),
        MessageType::Notice(notice) => {
            let html = notice.formatted.as_ref().map(|html| html.body.as_str());
            read_text(&notice.body, html)
        }
        MessageType::Text(text) => {
            let html = text.formatted.as_ref().map(|html| html.body.as_str());
            read_text(&text.body, html)
        }
        other => Reply::Note(one_line(other.body()).into()),
    }
}

fn is_qr_code(image: &ImageMessageEventContent) -> bool {
    image.filename.as_deref() == Some(QR_FILE)
}

fn read_text(body: &str, html: Option<&str>) -> Reply {
    if let Some(code) = html.and_then(lone_code) {
        return Reply::Code(one_line(&unescape(code)).into());
    }
    let text = html.map_or_else(|| body.to_owned(), plain);
    let text = text.trim();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| text.starts_with(prefix));
    if let Some(question) = text.strip_prefix(QUESTION) {
        Reply::Question(read_question(question))
    } else if let Some(reason) = text.strip_prefix(WRONG) {
        Reply::WrongAnswer(one_line(reason).into())
    } else if starts(&[CONNECTED, ALREADY_CONNECTED]) {
        Reply::Connected
    } else if text.starts_with(BUSY) {
        Reply::Busy
    } else if starts(&NEEDS_BROWSER) || text.contains(PASSKEY) {
        Reply::NeedsBrowser
    } else if starts(&FAILURES) {
        let reason = FAILURE_PREFIXES
            .iter()
            .find_map(|prefix| text.strip_prefix(prefix))
            .unwrap_or(text);
        Reply::Failed(one_line(reason).into())
    } else {
        Reply::Note(one_line(text).into())
    }
}

fn read_question(text: &str) -> Question {
    let mut lines = text.lines().map(str::trim);
    let title = one_line(lines.next().unwrap_or_default());
    let mut hint = String::new();
    let mut choices = Vec::new();
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with(SKIP)) {
        match line.strip_prefix(OPTIONS) {
            Some(options) => choices = read_choices(options),
            None => {
                hint.push_str(line);
                hint.push(' ');
            }
        }
    }
    let lowercase = title.to_lowercase();
    Question {
        secret: SECRETS.iter().any(|secret| lowercase.contains(secret)),
        title: title.into(),
        hint: one_line(&hint).into(),
        choices,
    }
}

fn read_choices(options: &str) -> Vec<BridgeChoice> {
    let parts: Vec<&str> = options.split('`').collect();
    parts
        .get(1..)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let label = pair[1]
                .trim()
                .trim_end_matches(',')
                .strip_prefix('(')
                .and_then(|label| label.strip_suffix(')'))
                .unwrap_or(pair[0]);
            BridgeChoice {
                value: pair[0].into(),
                label: one_line(label).into(),
            }
        })
        .collect()
}

pub(super) fn knows_no_such_command(content: &RoomMessageEventContent) -> bool {
    content.body().starts_with(UNKNOWN_COMMAND)
}

pub(super) fn read_logins(content: &RoomMessageEventContent) -> BridgeState {
    let text = match &content.msgtype {
        MessageType::Notice(notice) => notice
            .formatted
            .as_ref()
            .map_or_else(|| notice.body.clone(), |html| plain(&html.body)),
        _ => return BridgeState::NoAnswer,
    };
    let text = text.trim();
    if let Some(name) = text.strip_prefix(LOGGED_IN_AS) {
        let name = name.split(" (").next().unwrap_or_default();
        return BridgeState::Connected(vec![BridgeLogin {
            id: "".into(),
            name: one_line(name).into(),
            works: true,
        }]);
    }
    let logins: Vec<BridgeLogin> = text.lines().filter_map(read_login).collect();
    if !logins.is_empty() {
        return BridgeState::Connected(logins);
    }
    if text.contains("not logged in") {
        return BridgeState::Disconnected;
    }
    if text.contains("logged in") || text.contains("token stored") {
        return BridgeState::Connected(vec![BridgeLogin {
            id: "".into(),
            name: "".into(),
            works: false,
        }]);
    }
    BridgeState::NoAnswer
}

fn read_login(line: &str) -> Option<BridgeLogin> {
    let mut parts = line.split('`');
    let id = parts.nth(1)?.trim();
    let name = parts.next()?;
    let state = parts.next()?.trim();
    let name = name
        .trim()
        .trim_end_matches('-')
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    Some(BridgeLogin {
        id: id.into(),
        name: one_line(name).into(),
        works: HEALTHY.contains(&state) || state == RECONNECTING,
    })
}

fn lone_code(html: &str) -> Option<&str> {
    html.trim()
        .strip_prefix("<code>")?
        .strip_suffix("</code>")
        .filter(|code| !code.contains('<'))
}

fn plain(html: &str) -> String {
    let html = html
        .replace("<code>", "`")
        .replace("</code>", "`")
        .replace("</p>", "\n");
    let mut text = String::with_capacity(html.len());
    for (index, part) in html.split('<').enumerate() {
        if index == 0 {
            text.push_str(part);
            continue;
        }
        let (tag, rest) = part.split_once('>').unwrap_or((part, ""));
        if tag.starts_with("br") {
            text.push('\n');
        }
        text.push_str(rest);
    }
    unescape(&text)
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#34;", "\"")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{
        events::room::{MediaSource, message::RoomMessageEventContent as Content},
        mxc_uri,
    };

    use super::*;

    fn text(html: &str) -> Reply {
        read(&Content::notice_html("", html))
    }

    fn qr_code(data: &str) -> Content {
        let source = MediaSource::Plain(mxc_uri!("mxc://x.org/a").to_owned());
        let mut image = ImageMessageEventContent::new(data.to_owned(), source);
        image.filename = Some(QR_FILE.to_owned());
        Content::new(MessageType::Image(image))
    }

    #[test]
    fn a_question_gives_its_hint_choices_and_secrecy() {
        let Reply::Question(phone) =
            text("Please enter your Phone number<br>\nInclude the country code with +")
        else {
            unreachable!("a question");
        };
        assert_eq!(&*phone.title, "Phone number");
        assert_eq!(&*phone.hint, "Include the country code with +");
        assert!(!phone.secret && phone.choices.is_empty());

        let Reply::Question(space) = text(
            "Please enter your Workspace\nOptions: <code>T1</code> (Tom &amp; Co, Ltd), <code>T2</code>\nEnter <code>skip</code> to skip this field",
        ) else {
            unreachable!("a question");
        };
        let choices: Vec<_> = space
            .choices
            .iter()
            .map(|choice| (&*choice.value, &*choice.label))
            .collect();
        assert_eq!(choices, [("T1", "Tom & Co, Ltd"), ("T2", "T2")]);
        assert_eq!(&*space.hint, "");
        assert!(
            matches!(read(&Content::notice_plain("Please enter your Password")), Reply::Question(question) if question.secret)
        );
    }

    #[test]
    fn only_the_qr_file_is_a_code_to_scan() {
        assert_eq!(read(&qr_code("one")), Reply::Scan("one".into()));
        let mut other = qr_code("one");
        if let MessageType::Image(image) = &mut other.msgtype {
            image.filename = None;
        }
        assert_eq!(read(&other), Reply::Note("one".into()));
    }

    #[test]
    fn answers_of_both_bridge_generations_are_told_apart() {
        assert_eq!(
            text("<code>ABCD-EFGH</code>"),
            Reply::Code("ABCD-EFGH".into())
        );
        for connected in [
            "Successfully logged in as @bob",
            "Successfully logged into Work as bob",
        ] {
            assert_eq!(text(connected), Reply::Connected);
        }
        assert_eq!(
            text("Login failed: FI.MAU: too slow"),
            Reply::Failed("FI.MAU: too slow".into())
        );
        assert_eq!(
            text("Invalid value: no digits"),
            Reply::WrongAnswer("no digits".into())
        );
        assert_eq!(text("Login URL: &lt;https://x&gt;"), Reply::NeedsBrowser);
        assert_eq!(text("Incorrect code"), Reply::Note("Incorrect code".into()));
        for broken in ["", "<", "<code>", "Please enter your ", "`"] {
            text(broken);
        }
    }

    #[test]
    fn logins_are_read_from_lists_and_pings() {
        let list = Content::notice_html(
            "",
            "<ul>\n<li><code>123</code> (Bob (work)) - <code>CONNECTED</code></li>\n<li><code>9</code> (+32 1) - <code>BAD_CREDENTIALS</code></li>\n</ul>",
        );
        let BridgeState::Connected(logins) = read_logins(&list) else {
            unreachable!("two logins");
        };
        let logins: Vec<_> = logins
            .iter()
            .map(|login| (&*login.id, &*login.name, login.works))
            .collect();
        assert_eq!(logins, [("123", "Bob (work)", true), ("9", "+32 1", false)]);
        let state = |html| read_logins(&Content::notice_html("", html));
        assert_eq!(state("You're not logged in"), BridgeState::Disconnected);
        assert!(
            matches!(state("You're logged in as @bob (<code>5</code>)"), BridgeState::Connected(logins) if &*logins[0].name == "@bob" && logins[0].works)
        );
        assert!(
            matches!(state("You're logged in, but the Discord connection seems to be dead"), BridgeState::Connected(logins) if !logins[0].works)
        );
        assert_eq!(state("Hello"), BridgeState::NoAnswer);
    }
}

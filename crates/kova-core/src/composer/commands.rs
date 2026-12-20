use std::{ops::Range, sync::Arc};

const SLASH: char = '/';
const SHRUG: &str = r"¯\\\_(ツ)\_/¯";
const TABLEFLIP: &str = "(╯°□°)╯︵ ┻━┻";
const UNFLIP: &str = "┬─┬ノ( º _ ºノ)";
const LENNY: &str = "( ͡° ͜ʖ ͡°)";

pub struct SlashCommand {
    pub name: &'static str,
    pub usage: &'static str,
    pub description: &'static str,
}

const fn command(
    name: &'static str,
    usage: &'static str,
    description: &'static str,
) -> SlashCommand {
    SlashCommand {
        name,
        usage,
        description,
    }
}

static COMMANDS: [SlashCommand; 16] = [
    command(
        "me",
        "<action>",
        "Describe what you are doing, like * alice waves",
    ),
    command("shrug", "[message]", "Add ¯\\_(ツ)_/¯ to your message"),
    command(
        "tableflip",
        "[message]",
        "Add (╯°□°)╯︵ ┻━┻ to your message",
    ),
    command("unflip", "[message]", "Add ┬─┬ノ( º _ ºノ) to your message"),
    command("lenny", "[message]", "Add ( ͡° ͜ʖ ͡°) to your message"),
    command("rgif", "[tag]", "Send a random GIF from your favorites"),
    command(
        "poll",
        "[question]",
        "Ask the room a question with answers to pick",
    ),
    command("topic", "<text>", "Change the topic of this room"),
    command("nick", "<name>", "Change your display name"),
    command("invite", "<user ID>", "Invite someone to this room"),
    command("dm", "<user ID>", "Start a direct message with someone"),
    command("join", "<address>", "Join a room by its address"),
    command("leave", "", "Leave this room"),
    command("kick", "<user ID>", "Remove someone from this room"),
    command("ban", "<user ID>", "Ban someone from this room"),
    command("unban", "<user ID>", "Let a banned person join again"),
];

#[derive(Debug, PartialEq)]
pub enum CommandAction {
    Emote(String),
    Text(String),
    RandomGif(String),
    Poll(String),
    Topic(String),
    Nick(String),
    Invite(Arc<str>),
    Direct(Arc<str>),
    Join(String),
    Leave,
    Kick(Arc<str>),
    Ban(Arc<str>),
    Unban(Arc<str>),
}

#[derive(Debug, PartialEq)]
pub enum Composed<'a> {
    Message(&'a str),
    Command(CommandAction),
    Invalid(String),
}

pub fn parse_command(body: &str) -> Composed<'_> {
    let Some(rest) = body.strip_prefix(SLASH) else {
        return Composed::Message(body);
    };
    if rest.starts_with(SLASH) {
        return Composed::Message(rest);
    }
    let (name, args) = rest
        .split_once(char::is_whitespace)
        .map_or((rest, ""), |(name, args)| (name, args.trim()));
    if name.is_empty() {
        return Composed::Message(body);
    }
    let Some(command) = COMMANDS.iter().find(|command| command.name == name) else {
        return Composed::Invalid(format!(
            "There's no /{name} command. Start with // to send it as a message."
        ));
    };
    if command.usage.starts_with('<') && args.is_empty() {
        return Composed::Invalid(format!(
            "Use it like this: /{} {}",
            command.name, command.usage
        ));
    }
    let with = |face: &str| match args {
        "" => face.to_string(),
        args => format!("{args} {face}"),
    };
    let user = |action: fn(Arc<str>) -> CommandAction| match user_id(args) {
        Some(user_id) => Composed::Command(action(user_id)),
        None => Composed::Invalid("Use a full user ID, like @alice:matrix.org.".into()),
    };
    match command.name {
        "me" => Composed::Command(CommandAction::Emote(args.into())),
        "shrug" => Composed::Command(CommandAction::Text(with(SHRUG))),
        "tableflip" => Composed::Command(CommandAction::Text(with(TABLEFLIP))),
        "unflip" => Composed::Command(CommandAction::Text(with(UNFLIP))),
        "lenny" => Composed::Command(CommandAction::Text(with(LENNY))),
        "rgif" => Composed::Command(CommandAction::RandomGif(args.into())),
        "poll" => Composed::Command(CommandAction::Poll(args.into())),
        "topic" => Composed::Command(CommandAction::Topic(args.into())),
        "nick" => Composed::Command(CommandAction::Nick(args.into())),
        "invite" => user(CommandAction::Invite),
        "dm" => user(CommandAction::Direct),
        "join" => Composed::Command(CommandAction::Join(args.into())),
        "leave" => Composed::Command(CommandAction::Leave),
        "kick" => user(CommandAction::Kick),
        "ban" => user(CommandAction::Ban),
        _ => user(CommandAction::Unban),
    }
}

fn user_id(text: &str) -> Option<Arc<str>> {
    let valid = text.starts_with('@') && text.contains(':') && !text.contains(char::is_whitespace);
    valid.then(|| text.into())
}

pub fn command_query(text: &str, cursor: usize) -> Option<(Range<usize>, &str)> {
    let query = text.get(..cursor)?.strip_prefix(SLASH)?;
    let open = !query.starts_with(SLASH) && !query.contains(char::is_whitespace);
    open.then_some((0..cursor, query))
}

pub fn matching_commands(query: &str) -> impl Iterator<Item = &'static SlashCommand> {
    COMMANDS
        .iter()
        .filter(move |command| command.name.starts_with(query))
}

impl SlashCommand {
    pub fn insert_text(&self) -> String {
        if self.usage.is_empty() {
            format!("/{}", self.name)
        } else {
            format!("/{} ", self.name)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_text_parses_into_commands_messages_or_hints() {
        assert_eq!(parse_command("hello"), Composed::Message("hello"));
        assert_eq!(parse_command("//shrug"), Composed::Message("/shrug"));
        assert_eq!(parse_command("/ hi"), Composed::Message("/ hi"));
        assert_eq!(
            parse_command("/me  waves "),
            Composed::Command(CommandAction::Emote("waves".into()))
        );
        assert_eq!(
            parse_command("/shrug ok"),
            Composed::Command(CommandAction::Text(format!("ok {SHRUG}")))
        );
        assert_eq!(
            parse_command("/leave"),
            Composed::Command(CommandAction::Leave)
        );
        assert_eq!(
            parse_command("/kick @bob:localhost"),
            Composed::Command(CommandAction::Kick("@bob:localhost".into()))
        );
        assert!(matches!(parse_command("/kick bob"), Composed::Invalid(_)));
        assert!(matches!(parse_command("/me"), Composed::Invalid(_)));
        assert!(matches!(parse_command("/home/alice"), Composed::Invalid(_)));
    }

    #[test]
    fn completion_opens_only_while_typing_the_command_name() {
        assert_eq!(command_query("/sh", 3), Some((0..3, "sh")));
        assert_eq!(command_query("/", 1), Some((0..1, "")));
        assert_eq!(command_query("/me waves", 9), None);
        assert_eq!(command_query("//", 2), None);
        assert_eq!(command_query("hi /me", 6), None);
        let names: Vec<&str> = matching_commands("u").map(|command| command.name).collect();
        assert_eq!(names, vec!["unflip", "unban"]);
    }
}

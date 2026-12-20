mod commands;
mod shortcodes;
mod suggestions;

pub use commands::{
    CommandAction, Composed, SlashCommand, command_query, matching_commands, parse_command,
};
pub use shortcodes::{finished_shortcode, shortcode_query};
pub use suggestions::{Suggestion, mention_query, suggest_people, suggest_rooms};

pub const SUGGESTION_LIMIT: usize = 8;

use std::cell::{Cell, RefCell};

use html5ever::{
    LocalName,
    tokenizer::{BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer},
};
use rustc_hash::FxHashMap;

const MAX_BYTES: usize = 128 * 1024;
const MAX_TAGS: usize = 8000;
const MAX_NESTING_WORK: usize = 200_000;
const VOID_TAGS: [&str; 5] = ["br", "hr", "img", "input", "wbr"];
const FOREIGN_TAGS: [&str; 13] = [
    "iframe",
    "math",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
    "script",
    "style",
    "svg",
    "template",
    "textarea",
    "title",
    "xmp",
];

#[derive(Default)]
struct Counter {
    open: RefCell<FxHashMap<LocalName, usize>>,
    nesting: Cell<usize>,
    tags: Cell<usize>,
    work: Cell<usize>,
    foreign: Cell<bool>,
}

/// Parsing and dropping deeply nested HTML recurses, and unclosed tags are copied into every block
/// that follows, so a small body can overflow the stack or fill the memory.
pub(super) fn is_safe_to_parse(html: &str) -> bool {
    if html.len() > MAX_BYTES {
        return false;
    }
    let input = BufferQueue::default();
    input.push_back(html.into());
    let tokenizer = Tokenizer::new(Counter::default(), Default::default());
    let _ = tokenizer.feed(&input);
    let counter = &tokenizer.sink;
    !counter.foreign.get()
        && counter.tags.get() <= MAX_TAGS
        && counter.work.get() <= MAX_NESTING_WORK
}

impl TokenSink for Counter {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let Token::TagToken(tag) = token else {
            return TokenSinkResult::Continue;
        };
        if VOID_TAGS.contains(&&*tag.name) {
            self.tags.set(self.tags.get() + 1);
            return TokenSinkResult::Continue;
        }
        if FOREIGN_TAGS.contains(&&*tag.name) {
            self.foreign.set(true);
        }
        let mut open = self.open.borrow_mut();
        let count = open.entry(tag.name).or_default();
        match tag.kind {
            TagKind::StartTag => {
                *count += 1;
                self.tags.set(self.tags.get() + 1);
                self.nesting.set(self.nesting.get() + 1);
                self.work
                    .set(self.work.get().saturating_add(self.nesting.get()));
            }
            TagKind::EndTag if *count > 0 => {
                *count -= 1;
                self.nesting.set(self.nesting.get() - 1);
            }
            TagKind::EndTag => {}
        }
        TokenSinkResult::Continue
    }
}

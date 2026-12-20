use std::sync::Arc;

use crate::{Block, BlockKind, MediaRef, RichText, Span, SpanStyle, one_line::without_towers};

use super::{fold::fold, highlight::highlight};

pub(super) const LINE_BREAK: &str = "\n";
pub(super) const CELL_BREAK: &str = "\t";
pub(super) const MAX_LEVEL: u8 = 8;
const MAX_BLOCKS: usize = 500;
const TASK_MARKS: [(&str, bool); 3] = [("[ ] ", false), ("[x] ", true), ("[X] ", true)];

#[derive(Default)]
pub(super) struct Builder {
    pub(super) rich: RichText,
    pub(super) spans: Vec<OpenSpan>,
    pub(super) lists: Vec<Option<u32>>,
    pub(super) item: Option<Option<u32>>,
    pub(super) quotes: u8,
    pub(super) code: bool,
    pub(super) small: bool,
    pub(super) after_small: bool,
    pub(super) heading: u8,
    pub(super) row: Option<BlockKind>,
    pub(super) cells: usize,
    pub(super) language: Option<Arc<str>>,
    pub(super) depth: usize,
}

pub(super) struct OpenSpan {
    pub(super) text: String,
    pub(super) style: SpanStyle,
    pub(super) link: Option<Arc<str>>,
    pub(super) emoticon: Option<MediaRef>,
}

impl Builder {
    pub(super) fn ends_in_space(&self) -> bool {
        self.spans
            .last()
            .is_none_or(|span| span.text.ends_with(char::is_whitespace))
    }

    pub(super) fn at_line_start(&self) -> bool {
        self.spans
            .last()
            .is_none_or(|span| span.text.ends_with(LINE_BREAK) || span.text.ends_with(CELL_BREAK))
    }

    pub(super) fn push_text(&mut self, text: &str, style: SpanStyle, link: Option<&Arc<str>>) {
        if text.is_empty() {
            return;
        }
        self.after_small = false;
        if let Some(last) = self.spans.last_mut()
            && last.style == style
            && last.link.as_ref() == link
            && last.emoticon.is_none()
        {
            last.text.push_str(text);
            return;
        }
        self.spans.push(OpenSpan {
            text: text.to_owned(),
            style,
            link: link.cloned(),
            emoticon: None,
        });
    }

    pub(super) fn trim_breaks(&mut self) {
        if let Some(last) = self.spans.last_mut()
            && last.emoticon.is_none()
        {
            last.text
                .truncate(last.text.trim_end_matches(LINE_BREAK).len());
        }
    }

    pub(super) fn finish_block(&mut self) {
        if self.row.is_none() {
            self.take_block();
        } else if !self.at_line_start() {
            self.push_text(LINE_BREAK, SpanStyle::default(), None);
        }
    }

    pub(super) fn take_block(&mut self) {
        if self.spans.is_empty() {
            return;
        }
        self.trim_breaks();
        let mut block = Block {
            indent: u8::try_from(self.lists.len().saturating_sub(1))
                .map_or(MAX_LEVEL, |indent| indent.min(MAX_LEVEL)),
            quotes: self.quotes,
            spans: self.spans.drain(..).map(OpenSpan::close).collect(),
            ..Block::default()
        };
        block.kind = if self.code {
            let code: String = block.spans.iter().map(|span| &*span.text).collect();
            block.language = self.language.take();
            block.tokens = block
                .language
                .as_ref()
                .map(|language| highlight(&code, language))
                .unwrap_or_default();
            block.fold = fold(&code);
            BlockKind::Code
        } else if self.heading > 0 {
            block.level = self.heading;
            BlockKind::Heading
        } else if let Some(row) = self.row {
            row
        } else if self.small {
            BlockKind::Small
        } else if let Some(number) = self.item.take() {
            block.number = number;
            block.done = block.spans.first_mut().and_then(take_task_mark);
            BlockKind::ListItem
        } else if self.quotes > 0 {
            BlockKind::Quote
        } else {
            BlockKind::Paragraph
        };
        if let Some(number) = self.item.take() {
            self.push_block(Block {
                kind: BlockKind::ListItem,
                number,
                indent: block.indent,
                quotes: block.quotes,
                ..Block::default()
            });
        }
        self.push_block(block);
    }

    pub(super) fn push_block(&mut self, block: Block) {
        let blocks = &mut self.rich.blocks;
        if blocks.len() < MAX_BLOCKS {
            blocks.push(block);
            return;
        }
        if blocks.len() == MAX_BLOCKS {
            blocks.push(Block::default());
        }
        if let Some(rest) = blocks.last_mut() {
            rest.spans.extend(block.spans);
            rest.spans.push(OpenSpan::plain(LINE_BREAK).close());
        }
    }
}

impl OpenSpan {
    fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            style: SpanStyle::default(),
            link: None,
            emoticon: None,
        }
    }

    fn close(self) -> Span {
        Span {
            text: without_towers(&self.text).into(),
            style: self.style,
            link: self.link,
            emoticon: self.emoticon,
        }
    }
}

fn take_task_mark(span: &mut Span) -> Option<bool> {
    let (text, done) = TASK_MARKS
        .iter()
        .find_map(|(mark, done)| Some((span.text.strip_prefix(mark)?.into(), *done)))?;
    span.text = text;
    Some(done)
}

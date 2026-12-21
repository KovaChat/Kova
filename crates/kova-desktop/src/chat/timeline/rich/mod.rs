mod code;
mod passage;
mod render;

use std::sync::Arc;

use gpui::SharedString;
use kova_core::{Block, BlockKind, Fold, MediaRef, NicknameMap, RichText, Span, Token, is_jumbo};

use passage::{Passage, Piece, Secrets, mentioned_user};

pub use render::{Reader, render};

const BULLET: &str = "\u{2022}";
const DONE: &str = "- [x]";
const NOT_DONE: &str = "- [ ]";
const CELL_BREAK: char = '\t';
const LIST_INDENT: &str = "  ";

pub struct RenderedText {
    parts: Vec<Part>,
    jumbo: bool,
    mentions: Option<Arc<RichText>>,
}

enum Part {
    Block(RenderedBlock),
    Table(Table),
}

struct RenderedBlock {
    kind: BlockKind,
    level: u8,
    indent: u8,
    quotes: u8,
    marker: Option<SharedString>,
    done: Option<bool>,
    language: Option<SharedString>,
    folded: Option<Box<Folded>>,
    passage: Passage,
}

struct Folded {
    passage: Passage,
    end: usize,
    label: SharedString,
}

struct Table {
    columns: usize,
    rows: Vec<TableRow>,
}

struct TableRow {
    header: bool,
    cells: Vec<Passage>,
}

pub fn prepare(rich: &Arc<RichText>, nicknames: &NicknameMap) -> RenderedText {
    let mut secrets = Secrets::default();
    let mut parts = Vec::with_capacity(rich.blocks.len());
    for block in &rich.blocks {
        if matches!(block.kind, BlockKind::TableHeader | BlockKind::TableRow) {
            let row = table_row(block, nicknames, &mut secrets);
            match parts.last_mut() {
                Some(Part::Table(table)) => table.push(row),
                _ => parts.push(Part::Table(Table {
                    columns: row.cells.len(),
                    rows: vec![row],
                })),
            }
        } else {
            parts.push(Part::Block(rendered_block(block, nicknames, &mut secrets)));
        }
    }
    let has_mentions = rich
        .blocks
        .iter()
        .flat_map(|block| &block.spans)
        .any(|span| mentioned_user(span).is_some());
    RenderedText {
        parts,
        jumbo: is_jumbo(rich),
        mentions: has_mentions.then(|| rich.clone()),
    }
}

pub fn plain(rich: &RichText) -> SharedString {
    rich.blocks
        .iter()
        .map(|block| {
            block
                .spans
                .iter()
                .map(|span| &*span.text)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
        .into()
}

fn rendered_block(block: &Block, nicknames: &NicknameMap, secrets: &mut Secrets) -> RenderedBlock {
    let item = block.kind == BlockKind::ListItem;
    let folded = block
        .fold
        .as_ref()
        .map(|fold| Box::new(folded(block, fold, nicknames, secrets.clone())));
    RenderedBlock {
        kind: block.kind,
        level: block.level,
        indent: block.indent,
        quotes: block.quotes,
        marker: item.then(|| match (block.done, block.number) {
            (Some(true), _) => DONE.into(),
            (Some(false), _) => NOT_DONE.into(),
            (None, Some(number)) => format!("{number}.").into(),
            (None, None) => BULLET.into(),
        }),
        done: block.done,
        language: block.language.clone().map(SharedString::from),
        folded,
        passage: if block.kind == BlockKind::Code {
            Passage::code(&block.spans, &block.tokens, nicknames, secrets)
        } else {
            Passage::new(&block.spans, false, nicknames, secrets)
        },
    }
}

fn folded(block: &Block, fold: &Fold, nicknames: &NicknameMap, mut secrets: Secrets) -> Folded {
    let mut left = fold.end;
    let spans: Vec<Span> = block
        .spans
        .iter()
        .map_while(|span| {
            let length = left.min(span.text.len());
            left -= length;
            (length > 0).then(|| Span {
                text: span.text[..length].into(),
                ..span.clone()
            })
        })
        .collect();
    let tokens: Vec<Token> = block
        .tokens
        .iter()
        .take_while(|token| token.range.start < fold.end)
        .map(|token| Token {
            range: token.range.start..token.range.end.min(fold.end),
            kind: token.kind,
        })
        .collect();
    Folded {
        passage: Passage::code(&spans, &tokens, nicknames, &mut secrets),
        end: fold.end,
        label: fold.label().into(),
    }
}

fn table_row(block: &Block, nicknames: &NicknameMap, secrets: &mut Secrets) -> TableRow {
    let mut cells: Vec<Vec<Span>> = vec![Vec::new()];
    for span in &block.spans {
        for (index, text) in span.text.split(CELL_BREAK).enumerate() {
            if index > 0 {
                cells.push(Vec::new());
            }
            if let Some(cell) = cells.last_mut()
                && !text.is_empty()
            {
                cell.push(Span {
                    text: text.into(),
                    ..span.clone()
                });
            }
        }
    }
    TableRow {
        header: block.kind == BlockKind::TableHeader,
        cells: cells
            .iter()
            .map(|spans| Passage::new(spans, false, nicknames, secrets))
            .collect(),
    }
}

impl Table {
    fn push(&mut self, row: TableRow) {
        self.columns = self.columns.max(row.cells.len());
        self.rows.push(row);
    }
}

impl RenderedText {
    fn passages(&self) -> Vec<&Passage> {
        self.parts
            .iter()
            .flat_map(|part| match part {
                Part::Block(block) => vec![&block.passage],
                Part::Table(table) => table.rows.iter().flat_map(|row| &row.cells).collect(),
            })
            .collect()
    }

    pub fn leaves(&self) -> Vec<(String, SharedString)> {
        let mut leaves = Vec::new();
        for part in &self.parts {
            match part {
                Part::Block(block) => {
                    let mut before = String::from('\n');
                    if let Some(marker) = &block.marker {
                        before.push_str(&LIST_INDENT.repeat(block.indent.into()));
                        before.push_str(marker);
                        before.push(' ');
                    }
                    block.passage.add_leaves(before, &mut leaves);
                }
                Part::Table(table) => {
                    for (column, cell) in table
                        .rows
                        .iter()
                        .flat_map(|row| row.cells.iter().enumerate())
                    {
                        let before = if column == 0 { '\n' } else { CELL_BREAK };
                        cell.add_leaves(before.into(), &mut leaves);
                    }
                }
            }
        }
        leaves
    }

    pub fn emoticons(&self) -> impl Iterator<Item = (&MediaRef, &SharedString)> {
        self.passages()
            .into_iter()
            .flat_map(|passage| passage.pieces.iter().flatten())
            .filter_map(|piece| match piece {
                Piece::Emoticon { media, alt, .. } => Some((media, alt)),
                _ => None,
            })
    }

    pub fn refresh_mentions(&mut self, nicknames: &NicknameMap) -> bool {
        let Some(source) = self.mentions.clone() else {
            return false;
        };
        *self = prepare(&source, nicknames);
        true
    }
}

#[cfg(test)]
mod tests {
    use kova_core::SpanStyle;

    use super::*;

    fn span(text: &str) -> Span {
        Span {
            text: text.into(),
            style: SpanStyle::default(),
            link: None,
            emoticon: None,
        }
    }

    fn secret(text: &str) -> Span {
        Span {
            style: SpanStyle {
                spoiler: true,
                ..SpanStyle::default()
            },
            ..span(text)
        }
    }

    fn text(blocks: Vec<Block>) -> RenderedText {
        prepare(
            &Arc::new(RichText {
                blocks,
                ..RichText::default()
            }),
            &NicknameMap::default(),
        )
    }

    #[test]
    fn mentions_get_an_at_sign_and_links_keep_their_targets() {
        let rich = Arc::new(RichText {
            blocks: vec![Block {
                spans: vec![
                    span("hi "),
                    Span {
                        link: Some("https://matrix.to/#/@bob:localhost".into()),
                        ..span("bob")
                    },
                ],
                ..Block::default()
            }],
            ..RichText::default()
        });
        let mut rendered = prepare(&rich, &NicknameMap::default());
        let passage = rendered.passages()[0];
        assert_eq!(passage.text.as_ref(), "hi @bob");
        assert_eq!(passage.links[0].0, 3..7);
        assert_eq!(&*passage.links[0].1, "https://matrix.to/#/@bob:localhost");
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@bob:localhost".into(), "Bobby".into());
        assert!(rendered.refresh_mentions(&nicknames));
        let passage = rendered.passages()[0];
        assert_eq!(passage.text.as_ref(), "hi @Bobby");
        assert_eq!(passage.links[0].0, 3..9);
    }

    #[test]
    fn mentions_written_with_an_at_sign_keep_only_one() {
        let rendered = text(vec![Block {
            spans: vec![Span {
                link: Some("https://matrix.to/#/@bob:localhost".into()),
                ..span("@bob:localhost")
            }],
            ..Block::default()
        }]);
        assert_eq!(rendered.passages()[0].text.as_ref(), "@bob:localhost");
    }

    #[test]
    fn blocks_with_emoticons_split_into_words_images_and_breaks() {
        let blob = kova_core::Emoji::from_key("mxc://localhost/blob", Some("blob"));
        let emoticon = Span {
            emoticon: blob.media,
            ..span(":blob:")
        };
        let rendered = text(vec![Block {
            spans: vec![span("hello big\nworld "), emoticon.clone()],
            ..Block::default()
        }]);
        assert!(!rendered.jumbo);
        let shape: Vec<String> = rendered.passages()[0]
            .pieces
            .iter()
            .flatten()
            .map(|piece| match piece {
                Piece::Text { text, .. } => text.to_string(),
                Piece::Emoticon { alt, .. } => format!("image {alt}"),
                Piece::Break => "break".into(),
            })
            .collect();
        assert_eq!(shape, ["hello ", "big", "break", "world ", "image :blob:"]);
        let alone = Block {
            spans: vec![emoticon],
            ..Block::default()
        };
        assert!(text(vec![alone]).jumbo);
    }

    #[test]
    fn table_rows_join_and_split_into_cells() {
        let row = |kind, spans| Block {
            kind,
            spans,
            ..Block::default()
        };
        let rendered = text(vec![
            row(BlockKind::TableHeader, vec![span("a\tb")]),
            row(BlockKind::TableRow, vec![span("1\t"), span("2\t3")]),
        ]);
        let [Part::Table(table)] = &rendered.parts[..] else {
            panic!("one table");
        };
        assert_eq!(table.columns, 3);
        assert!(table.rows[0].header);
        let cells: Vec<_> = table.rows[1].cells.iter().map(|cell| &*cell.text).collect();
        assert_eq!(cells, ["1", "2", "3"]);
    }

    #[test]
    fn neighbouring_spoiler_spans_are_one_secret() {
        let rendered = text(vec![Block {
            spans: vec![secret("a"), secret("b"), span(" and "), secret("c")],
            ..Block::default()
        }]);
        let secrets: Vec<_> = rendered.passages()[0]
            .highlights
            .iter()
            .filter_map(|highlight| highlight.secret)
            .collect();
        assert_eq!(secrets, [0, 0, 1]);
    }
}

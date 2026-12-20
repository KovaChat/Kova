use crate::cross::FromCore;

use super::*;

#[derive(uniffi::Record)]
pub struct Block {
    pub kind: BlockKind,
    pub spans: Vec<Span>,
    pub indent: u8,
    pub number: Option<u32>,
    pub done: Option<bool>,
    pub level: u8,
    pub language: Option<String>,
    pub tokens: Vec<Token>,
    pub fold: Option<Fold>,
    pub quotes: u8,
}

/// Offsets count UTF-16 units, like the strings of both phones.
#[derive(uniffi::Record)]
pub struct Token {
    pub start: u32,
    pub end: u32,
    pub kind: TokenKind,
}

#[derive(uniffi::Record)]
pub struct Fold {
    pub end: u32,
    pub hidden_lines: u32,
    pub label: String,
}

impl FromCore<kova_core::Block> for Block {
    fn from_core(block: kova_core::Block) -> Self {
        let text: String = block.spans.iter().map(|span| &*span.text).collect();
        let mut place = Utf16Place::new(&text);
        let tokens = block
            .tokens
            .into_iter()
            .map(|token| Token {
                start: place.at(token.range.start),
                end: place.at(token.range.end),
                kind: FromCore::from_core(token.kind),
            })
            .collect();
        let fold = block.fold.map(|fold| Fold {
            end: Utf16Place::new(&text).at(fold.end),
            hidden_lines: FromCore::from_core(fold.hidden_lines),
            label: fold.label(),
        });
        Self {
            kind: FromCore::from_core(block.kind),
            spans: FromCore::from_core(block.spans),
            indent: block.indent,
            number: block.number,
            done: block.done,
            level: block.level,
            language: FromCore::from_core(block.language),
            tokens,
            fold,
            quotes: block.quotes,
        }
    }
}

struct Utf16Place<'a> {
    text: &'a str,
    bytes: usize,
    units: usize,
}

impl<'a> Utf16Place<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            bytes: 0,
            units: 0,
        }
    }

    fn at(&mut self, byte: usize) -> u32 {
        self.units += self.text[self.bytes..byte].encode_utf16().count();
        self.bytes = byte;
        FromCore::from_core(self.units)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_count_utf16_units() {
        let mut place = Utf16Place::new("a\u{e9}\u{1f600}b");
        assert_eq!([place.at(1), place.at(3), place.at(7)], [1, 2, 4]);
    }
}

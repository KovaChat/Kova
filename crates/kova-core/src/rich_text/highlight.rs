use std::ops::Range;

use crate::{Token, TokenKind};

use super::languages::{self, Language, Rules};

const MAX_BYTES: usize = 64 * 1024;
const MAX_TOKENS: usize = 4000;
const ESCAPE: u8 = b'\\';
const COMMENT_OPEN: &str = "<!--";
const COMMENT_CLOSE: &str = "-->";
const DIFF_HEADERS: [&str; 5] = ["+++ ", "--- ", "diff ", "index ", "@@"];

pub(super) fn highlight(code: &str, language: &str) -> Vec<Token> {
    let mut scanner = Scanner {
        code,
        at: 0,
        line_start: true,
        tokens: Vec::new(),
    };
    if code.len() > MAX_BYTES {
        return scanner.tokens;
    }
    match languages::find(language) {
        Some(Language::Words(rules)) => scanner.words(rules),
        Some(Language::Markup) => scanner.markup(),
        Some(Language::Diff) => scanner.diff(),
        None => {}
    }
    scanner.tokens
}

struct Scanner<'a> {
    code: &'a str,
    at: usize,
    line_start: bool,
    tokens: Vec<Token>,
}

impl Scanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.code
            .as_bytes()
            .get(self.at)
            .copied()
            .filter(|_| self.tokens.len() < MAX_TOKENS)
    }

    fn push(&mut self, end: usize, kind: TokenKind) {
        self.tokens.push(Token {
            range: self.at..end,
            kind,
        });
        self.at = end;
    }

    fn words(&mut self, rules: &Rules) {
        while let Some(byte) = self.peek() {
            let line_start = self.line_start;
            self.line_start = byte == b'\n' || line_start && matches!(byte, b' ' | b'\t' | b'-');
            if let Some((end, kind)) = self
                .comment(rules)
                .map(|end| (end, TokenKind::Comment))
                .or_else(|| self.string(rules))
            {
                self.push(end, kind);
            } else if byte == ESCAPE {
                self.at = self.after_escape(self.at);
            } else if byte.is_ascii_digit() {
                self.push(self.number_end(), TokenKind::Number);
            } else if is_word(byte) {
                let end = self.word_end(self.at, rules.keys);
                match self.word_kind(self.at..end, rules, line_start) {
                    Some(kind) => self.push(end, kind),
                    None => self.at = end,
                }
            } else if let Some((end, kind)) = self.marked(byte, rules, line_start) {
                self.push(end, kind);
            } else {
                self.at += 1;
            }
        }
    }

    fn comment(&self, rules: &Rules) -> Option<usize> {
        let rest = &self.code[self.at..];
        if let Some((open, close)) = rules.block_comment
            && let Some(inner) = rest.strip_prefix(open)
        {
            return Some(match inner.find(close) {
                Some(length) => self.at + open.len() + length + close.len(),
                None => self.code.len(),
            });
        }
        let opens = |mark: &&str| {
            rest.starts_with(*mark)
                && (mark.len() > 1 || !self.code[..self.at].ends_with(|letter: char| letter > ' '))
        };
        rules
            .line_comments
            .iter()
            .any(opens)
            .then(|| self.line_end())
    }

    fn string(&self, rules: &Rules) -> Option<(usize, TokenKind)> {
        let rest = &self.code[self.at..];
        let long = rules
            .long_quotes
            .iter()
            .find(|quote| rest.starts_with(**quote));
        let end = match long {
            Some(quote) => self.closing(quote, self.code.len())?,
            None => {
                let quote = rest.get(..1).filter(|quote| rules.quotes.contains(quote))?;
                let end = self.closing(quote, self.line_end())?;
                let inner = &self.code[self.at + 1..end - 1];
                if rules.letters
                    && quote == "'"
                    && !inner.starts_with('\\')
                    && inner.chars().count() != 1
                {
                    return None;
                }
                end
            }
        };
        let kind = if rules.keys && self.is_key(end) {
            TokenKind::Type
        } else {
            TokenKind::String
        };
        Some((end, kind))
    }

    fn closing(&self, quote: &str, limit: usize) -> Option<usize> {
        let mut at = self.at + quote.len();
        while at < limit {
            let bytes = &self.code.as_bytes()[at..limit];
            if bytes.starts_with(quote.as_bytes()) {
                return Some(at + quote.len());
            }
            at += if bytes[0] == ESCAPE { 2 } else { 1 };
        }
        None
    }

    fn marked(&self, mark: u8, rules: &Rules, line_start: bool) -> Option<(usize, TokenKind)> {
        if !rules.marks.contains(char::from(mark)) {
            return None;
        }
        if mark == b'[' {
            return line_start.then(|| (self.line_end(), TokenKind::Keyword));
        }
        let end = self.word_end(self.at + 1, rules.keys);
        let kind = if mark == b'$' {
            TokenKind::Type
        } else {
            TokenKind::Keyword
        };
        (end > self.at + 1).then_some((end, kind))
    }

    fn word_kind(&self, word: Range<usize>, rules: &Rules, line_start: bool) -> Option<TokenKind> {
        let rest = &self.code[word.end..];
        let word = &self.code[word.clone()];
        if rules.keys && line_start && self.is_key(self.at + word.len()) {
            return Some(TokenKind::Type);
        }
        let is_keyword = rules
            .keywords
            .split_ascii_whitespace()
            .any(|known| known == word || rules.any_case && known.eq_ignore_ascii_case(word));
        if is_keyword {
            return Some(TokenKind::Keyword);
        }
        if rest.starts_with('(') || rest.starts_with("!(") {
            return Some(TokenKind::Function);
        }
        let named = !rules.keys
            && !rules.any_case
            && word.starts_with(|letter: char| letter.is_ascii_uppercase())
            && (word.len() == 1 || word.contains(|letter: char| letter.is_ascii_lowercase()));
        named.then_some(TokenKind::Type)
    }

    fn is_key(&self, end: usize) -> bool {
        self.code[end..]
            .trim_start_matches(' ')
            .starts_with([':', '='])
    }

    fn markup(&mut self) {
        while self.peek().is_some()
            && let Some(before) = self.code[self.at..].find('<')
        {
            self.at += before;
            let rest = &self.code[self.at..];
            let name = 1 + usize::from(rest[1..].starts_with(['/', '!', '?']));
            if rest.starts_with(COMMENT_OPEN) {
                let end = rest
                    .find(COMMENT_CLOSE)
                    .map_or(rest.len(), |length| length + COMMENT_CLOSE.len());
                self.push(self.at + end, TokenKind::Comment);
            } else if rest.as_bytes().get(name).copied().is_some_and(is_word) {
                self.push(self.word_end(self.at + name, true), TokenKind::Keyword);
                self.attributes();
            } else {
                self.at += 1;
            }
        }
    }

    fn attributes(&mut self) {
        while let Some(byte) = self.peek() {
            let quote = match byte {
                b'>' => return,
                b'"' => "\"",
                b'\'' => "'",
                _ if is_word(byte) => {
                    self.push(self.word_end(self.at, true), TokenKind::Type);
                    continue;
                }
                _ => {
                    self.at += 1;
                    continue;
                }
            };
            let rest = &self.code[self.at + 1..];
            match rest.find(quote) {
                Some(length) => self.push(self.at + length + 2, TokenKind::String),
                None => self.at += 1,
            }
        }
    }

    fn diff(&mut self) {
        while let Some(byte) = self.peek() {
            let rest = &self.code[self.at..];
            let kind = match byte {
                _ if DIFF_HEADERS.iter().any(|start| rest.starts_with(start)) => {
                    Some(TokenKind::Comment)
                }
                b'+' => Some(TokenKind::Added),
                b'-' => Some(TokenKind::Removed),
                _ => None,
            };
            match kind {
                Some(kind) => self.push(self.line_end(), kind),
                None => self.at = self.line_end(),
            }
            self.at += 1;
        }
    }

    fn line_end(&self) -> usize {
        self.code[self.at..]
            .find('\n')
            .map_or(self.code.len(), |length| self.at + length)
    }

    fn after_escape(&self, at: usize) -> usize {
        let next = self.code[at + 1..].chars().next();
        at + 1 + next.map_or(0, char::len_utf8)
    }

    fn word_end(&self, start: usize, dashes: bool) -> usize {
        self.code.as_bytes()[start..]
            .iter()
            .position(|byte| !(is_word(*byte) || byte.is_ascii_digit() || dashes && *byte == b'-'))
            .map_or(self.code.len(), |length| start + length)
    }

    fn number_end(&self) -> usize {
        let bytes = &self.code.as_bytes()[self.at..];
        bytes
            .iter()
            .enumerate()
            .position(|(index, byte)| match byte {
                b'.' => !bytes.get(index + 1).is_some_and(u8::is_ascii_digit),
                _ => !(byte.is_ascii_alphanumeric() || *byte == b'_'),
            })
            .map_or(self.code.len(), |length| self.at + length)
    }
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds<'a>(code: &'a str, language: &str) -> Vec<(TokenKind, &'a str)> {
        highlight(code, language)
            .into_iter()
            .map(|token| (token.kind, &code[token.range]))
            .collect()
    }

    #[test]
    fn words_strings_numbers_and_comments_are_told_apart() {
        use TokenKind::*;
        assert_eq!(
            kinds(
                "fn f<'a>(x: &'a Str) { g(\"\\\"é\", 'x', 0..1.5) } // é",
                "Rust"
            ),
            vec![
                (Keyword, "fn"),
                (Type, "Str"),
                (Function, "g"),
                (String, "\"\\\"é\""),
                (String, "'x'"),
                (Number, "0"),
                (Number, "1.5"),
                (Comment, "// é"),
            ]
        );
        assert_eq!(
            kinds("echo $A#b 'it' # x", "sh"),
            vec![
                (Keyword, "echo"),
                (Type, "$A"),
                (String, "'it'"),
                (Comment, "# x"),
            ]
        );
        assert_eq!(
            kinds("SELECT 'a' -- b", "sql"),
            vec![(Keyword, "SELECT"), (String, "'a'"), (Comment, "-- b")]
        );
    }

    #[test]
    fn data_markup_and_diffs_have_their_own_rules() {
        use TokenKind::*;
        assert_eq!(
            kinds("{\"a\": \"b\", \"c\" : true}", "json"),
            vec![
                (Type, "\"a\""),
                (String, "\"b\""),
                (Type, "\"c\""),
                (Keyword, "true"),
            ]
        );
        assert_eq!(
            kinds("[main]\nfoo-bar = 1 # c", "toml"),
            vec![
                (Keyword, "[main]"),
                (Type, "foo-bar"),
                (Number, "1"),
                (Comment, "# c"),
            ]
        );
        assert_eq!(
            kinds("é<a href=\"x\">if</a><!-- b", "html"),
            vec![
                (Keyword, "<a"),
                (Type, "href"),
                (String, "\"x\""),
                (Keyword, "</a"),
                (Comment, "<!-- b"),
            ]
        );
        assert_eq!(
            kinds("@@ 1\n+a\n b\n-c", "diff"),
            vec![(Comment, "@@ 1"), (Added, "+a"), (Removed, "-c")]
        );
        assert_eq!(kinds("let x = 1", "unknown"), vec![]);
    }

    #[test]
    fn broken_code_ends_on_letters_in_every_language() {
        let code = "é\\é'\\é\"`$é#é<é<!é='é\"/*--[[{-\"\"\"1é.é\\";
        let names = "rust c cs java kt swift js go zig php css py rb sh ps1 nix sql lua hs json yaml toml html diff";
        for language in names.split(' ') {
            for end in code.char_indices().map(|(index, _)| index) {
                let mut last = 0;
                for token in highlight(&code[..end], language) {
                    assert!(token.range.start >= last && !code[token.range.clone()].is_empty());
                    last = token.range.end;
                }
                assert!(last <= end);
            }
        }
    }
}

use crate::RichText;

use super::small::{code_ranges, covers};

const SPOILER_FALLBACK: &str = "[Spoiler]";
const SPOILER_MARK: &str = "||";
const SPOILER_OPEN: &str = "<span data-mx-spoiler>";
const SPOILER_CLOSE: &str = "</span>";

fn split(text: &str) -> Vec<&str> {
    if text.matches(SPOILER_MARK).nth(1).is_none() {
        return vec![text];
    }
    let code = code_ranges(text);
    let mut parts = Vec::new();
    let mut start = 0;
    for (index, mark) in text.match_indices(SPOILER_MARK) {
        if !covers(&code, index) {
            parts.push(&text[start..index]);
            start = index + mark.len();
        }
    }
    parts.push(&text[start..]);
    parts
}

pub(super) fn mark_spoilers(text: &str) -> Option<String> {
    let parts = split(text);
    if parts.len() < 3 {
        return None;
    }
    let pairs = (parts.len() - 1) / 2;
    let mut marked = String::with_capacity(text.len() + pairs * SPOILER_OPEN.len());
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            marked.push_str(match index {
                index if index > pairs * 2 => SPOILER_MARK,
                index if index % 2 == 1 => SPOILER_OPEN,
                _ => SPOILER_CLOSE,
            });
        }
        marked.push_str(part);
    }
    Some(marked)
}

pub(crate) fn hide_spoilers(text: &str) -> String {
    let parts = split(text);
    if parts.len() < 3 {
        return text.to_owned();
    }
    let pairs = (parts.len() - 1) / 2;
    let mut hidden = String::with_capacity(text.len());
    for (index, part) in parts.iter().enumerate() {
        if index > pairs * 2 {
            hidden.push_str(SPOILER_MARK);
        }
        hidden.push_str(if index % 2 == 1 && index < pairs * 2 {
            SPOILER_FALLBACK
        } else {
            part
        });
    }
    hidden
}

pub(crate) fn show_spoilers(body: &str, rich: &RichText) -> Option<String> {
    let mut secrets: Vec<String> = Vec::new();
    for block in &rich.blocks {
        let mut open = false;
        for span in &block.spans {
            if span.style.spoiler {
                if !open {
                    secrets.push(String::new());
                }
                secrets
                    .last_mut()
                    .expect("a spoiler was started")
                    .push_str(&span.text);
            }
            open = span.style.spoiler;
        }
    }
    if secrets.is_empty() || body.matches(SPOILER_FALLBACK).count() != secrets.len() {
        return None;
    }
    let mut shown = body.to_owned();
    for secret in secrets {
        shown = shown.replacen(
            SPOILER_FALLBACK,
            &format!("{SPOILER_MARK}{secret}{SPOILER_MARK}"),
            1,
        );
    }
    Some(shown)
}

#[cfg(test)]
mod tests {
    use crate::BlockKind;

    use super::super::{from_html, tests::texts};
    use super::*;

    #[test]
    fn spoiler_bars_become_spoiler_spans_and_read_back() {
        assert_eq!(mark_spoilers("no spoilers || here"), None);
        let marked = mark_spoilers("a ||b|| c ||d|| e || f").unwrap();
        assert_eq!(
            marked,
            "a <span data-mx-spoiler>b</span> c <span data-mx-spoiler>d</span> e || f"
        );
        let rich = from_html(&marked);
        let spans = &rich.blocks[0].spans;
        assert_eq!(
            texts(&rich),
            vec![(BlockKind::Paragraph, vec!["a ", "b", " c ", "d", " e || f"])]
        );
        assert!(spans[1].style.spoiler && spans[3].style.spoiler);
        assert!(!spans[0].style.spoiler && !spans[4].style.spoiler);
    }

    #[test]
    fn bars_in_code_are_no_spoilers() {
        let text = "||a|| `b || c || d`\n\n```\nif x || y || z\n```";
        assert_eq!(
            mark_spoilers(text).unwrap(),
            text.replace("||a||", "<span data-mx-spoiler>a</span>")
        );
        assert_eq!(hide_spoilers(text), text.replace("||a||", "[Spoiler]"));
    }

    #[test]
    fn plain_bodies_hide_spoilers_and_come_back_for_editing() {
        let hidden = hide_spoilers("a ||b|| c ||d|| e || f");
        assert_eq!(hidden, "a [Spoiler] c [Spoiler] e || f");
        assert_eq!(hide_spoilers("no || here"), "no || here");
        let rich = from_html(&mark_spoilers("a ||b|| c ||d|| e || f").unwrap());
        assert_eq!(
            show_spoilers(&hidden, &rich).as_deref(),
            Some("a ||b|| c ||d|| e || f")
        );
        assert_eq!(show_spoilers("a b", &rich), None);
    }
}

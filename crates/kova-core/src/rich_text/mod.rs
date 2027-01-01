mod builder;
mod elements;
mod fold;
mod highlight;
mod images;
mod languages;
mod limits;
mod small;
mod spoilers;

use matrix_sdk::ruma::{
    events::room::message::{FormattedBody, MessageFormat},
    html::Html,
};

use crate::{
    Block, RichText, Span, SpanStyle, embeds::shown_links, linkify::linkify,
    one_line::without_towers,
};

use builder::Builder;
use images::link_images;
use limits::is_safe_to_parse;
use small::mark_small;
pub(crate) use small::unsanitized;
pub use small::without_small_marks;
use spoilers::mark_spoilers;
pub(crate) use spoilers::{hide_spoilers, show_spoilers};

pub(crate) fn mark(text: &str) -> Option<String> {
    [mark_spoilers, link_images, mark_small]
        .iter()
        .fold(None, |marked, mark| {
            mark(marked.as_deref().unwrap_or(text)).or(marked)
        })
}

pub(crate) fn plain(text: &str) -> RichText {
    let mut rich = RichText {
        blocks: vec![Block {
            spans: vec![Span {
                text: without_towers(text).into(),
                style: SpanStyle::default(),
                link: None,
                emoticon: None,
            }],
            ..Block::default()
        }],
        ..RichText::default()
    };
    linkify(&mut rich);
    rich
}

pub(crate) fn formatted(plain_body: &str, formatted: Option<&FormattedBody>) -> RichText {
    let mut rich = read(plain_body, formatted);
    rich.previews = shown_links(plain_body, &rich);
    rich
}

fn read(plain_body: &str, formatted: Option<&FormattedBody>) -> RichText {
    match formatted {
        Some(FormattedBody {
            format: MessageFormat::Html,
            body,
            ..
        }) if is_safe_to_parse(body) => {
            let rich = from_html(body);
            if rich.blocks.is_empty() {
                plain(plain_body)
            } else {
                rich
            }
        }
        _ => plain(plain_body),
    }
}

fn from_html(html: &str) -> RichText {
    let document = Html::parse(html);
    let mut builder = Builder::default();
    for child in document.children() {
        builder.visit(&child, SpanStyle::default(), None);
    }
    builder.finish_block();
    linkify(&mut builder.rich);
    builder.rich
}

#[cfg(test)]
mod tests {
    use crate::BlockKind;

    use super::*;

    pub(super) fn texts(rich: &RichText) -> Vec<(BlockKind, Vec<&str>)> {
        rich.blocks
            .iter()
            .map(|block| {
                (
                    block.kind,
                    block.spans.iter().map(|span| &*span.text).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn inline_styles_links_and_blocks_are_kept() {
        let rich = from_html(
            "<mx-reply><blockquote>old</blockquote></mx-reply>hi <b>bold <i>both</i></b> \
             <a href=\"https://example.org\">link</a><pre><code>let x = 1;\n</code></pre>",
        );
        assert_eq!(
            texts(&rich),
            vec![
                (
                    BlockKind::Paragraph,
                    vec!["hi ", "bold ", "both", " ", "link"]
                ),
                (BlockKind::Code, vec!["let x = 1;"]),
            ]
        );
        let spans = &rich.blocks[0].spans;
        assert!(spans[2].style.bold && spans[2].style.italic);
        assert_eq!(spans[4].link.as_deref(), Some("https://example.org"));
        assert!(rich.blocks[1].spans[0].style.code);
    }

    #[test]
    fn source_newlines_collapse_but_breaks_stay() {
        let rich = from_html("<p>First line<br />\nSecond  line</p>\n<p>Third</p>");
        assert_eq!(
            texts(&rich),
            vec![
                (BlockKind::Paragraph, vec!["First line\nSecond line"]),
                (BlockKind::Paragraph, vec!["Third"]),
            ]
        );
    }

    #[test]
    fn emoticons_become_inline_spans_with_their_alt_text() {
        let rich = from_html(
            "hi <img data-mx-emoticon src=\"mxc://localhost/blob\" alt=\":blob:\" height=\"32\">\
             <img src=\"mxc://localhost/cat\" title=\":cat:\"> <img src=\"https://x.org/a.png\">ok",
        );
        assert_eq!(
            texts(&rich),
            vec![(
                BlockKind::Paragraph,
                vec!["hi ", ":blob:", ":cat:", " ", "https://x.org/a.png", "ok"]
            )]
        );
        let spans = &rich.blocks[0].spans;
        assert_eq!(
            spans[1].emoticon.as_ref().map(|media| &*media.key),
            Some("mxc://localhost/blob")
        );
        assert!(spans[2].emoticon.is_some());
        assert!(spans[0].emoticon.is_none() && spans[4].emoticon.is_none());
        assert_eq!(spans[4].link.as_deref(), Some("https://x.org/a.png"));
    }

    #[test]
    fn line_breaks_and_quotes_split_correctly() {
        let rich = from_html("one<br>two<blockquote>quoted</blockquote>after");
        assert_eq!(
            texts(&rich),
            vec![
                (BlockKind::Paragraph, vec!["one\ntwo"]),
                (BlockKind::Quote, vec!["quoted"]),
                (BlockKind::Paragraph, vec!["after"]),
            ]
        );
    }

    #[test]
    fn lists_keep_their_numbers_and_nesting() {
        let rich = from_html(
            "<ol start=\"3\"><li>three<ul><li><p>inner</p><p>more</p></li></ul></li><li>four</li></ol>",
        );
        let shape: Vec<_> = rich
            .blocks
            .iter()
            .map(|block| {
                (
                    block.kind,
                    block.number,
                    block.indent,
                    &*block.spans[0].text,
                )
            })
            .collect();
        assert_eq!(
            shape,
            vec![
                (BlockKind::ListItem, Some(3), 0, "three"),
                (BlockKind::ListItem, None, 1, "inner"),
                (BlockKind::Paragraph, None, 1, "more"),
                (BlockKind::ListItem, Some(4), 0, "four"),
            ]
        );
    }

    #[test]
    fn quoted_paragraphs_tables_and_rules_keep_their_kind() {
        let rich = from_html(
            "<blockquote>\n<p>one</p>\n<pre><code class=\"language-rust\">fn</code></pre></blockquote><hr>\
             <table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td>2</td></tr></table>",
        );
        assert_eq!(
            texts(&rich),
            vec![
                (BlockKind::Quote, vec!["one"]),
                (BlockKind::Code, vec!["fn"]),
                (BlockKind::Rule, vec![]),
                (BlockKind::TableHeader, vec!["a\tb"]),
                (BlockKind::TableRow, vec!["1\t2"]),
            ]
        );
        assert_eq!(rich.blocks[1].quotes, 1);
        assert_eq!(rich.blocks[1].language.as_deref(), Some("rust"));
    }

    #[test]
    fn colors_formulas_and_spoiler_reasons_are_read_and_odd_links_dropped() {
        let rich = from_html(
            "<span data-mx-color=\"#ff0000\">red</span><span data-mx-spoiler=\"ending\">dies</span>\
             <span data-mx-maths=\"x^2\"><code>x squared</code></span><a href=\"javascript:x\">no</a>",
        );
        let spans = &rich.blocks[0].spans;
        assert_eq!(spans[0].style.color, Some(0xff0000));
        assert_eq!(&*spans[1].text, "(ending) ");
        assert!(!spans[1].style.spoiler && spans[2].style.spoiler);
        assert_eq!((&*spans[3].text, spans[3].style.math), ("x^2", true));
        assert_eq!(spans[4].link, None);
    }

    #[test]
    fn small_lines_are_their_own_blocks_and_real_subscripts_stay() {
        let rich = from_html(
            "one<br />\n<sub data-md=\"-#\">two <em>three</em></sub><br />\nfour H<sub>2</sub>O",
        );
        assert_eq!(
            texts(&rich),
            vec![
                (BlockKind::Paragraph, vec!["one"]),
                (BlockKind::Small, vec!["two ", "three"]),
                (BlockKind::Paragraph, vec!["four H", "2", "O"]),
            ]
        );
        assert!(rich.blocks[2].spans[1].style.subscript);
    }

    #[test]
    fn quotes_in_quotes_tasks_and_code_in_items_keep_their_place() {
        let rich = from_html(
            "<blockquote>a<blockquote>b</blockquote>c</blockquote>\
             <ul><li>[x] done</li><li>[ ] open</li>\
             <li><pre><code>x</code></pre></li></ul>",
        );
        let shape: Vec<_> = rich
            .blocks
            .iter()
            .map(|block| {
                let text: String = block.spans.iter().map(|span| &*span.text).collect();
                (block.kind, block.quotes, block.done, text)
            })
            .collect();
        assert_eq!(
            shape,
            vec![
                (BlockKind::Quote, 1, None, "a".into()),
                (BlockKind::Quote, 2, None, "b".into()),
                (BlockKind::Quote, 1, None, "c".into()),
                (BlockKind::ListItem, 0, Some(true), "done".into()),
                (BlockKind::ListItem, 0, Some(false), "open".into()),
                (BlockKind::ListItem, 0, None, String::new()),
                (BlockKind::Code, 0, None, "x".into()),
            ]
        );
    }

    #[test]
    fn cells_keep_their_column_when_empty_or_holding_paragraphs() {
        let rich =
            from_html("<table><tr><td></td><td><p>a</p><p>b</p></td><td>c</td></tr></table>after");
        assert_eq!(
            texts(&rich),
            vec![
                (BlockKind::TableRow, vec!["\ta\nb\tc"]),
                (BlockKind::Paragraph, vec!["after"]),
            ]
        );
    }

    #[test]
    fn hostile_bodies_stay_small_and_fast() {
        const SIZE: usize = 64_000;
        let of = |part: &str| part.repeat(SIZE / part.len());
        let started = kova_platform::clock::Instant::now();
        for html in [
            of("<b>"),
            of("<blockquote>"),
            of("<ul><li>"),
            of("<p>a"),
            of("<tr><td>a"),
            format!("<table><tr>{}", of("<td>a")),
            of("a<br>"),
            of("a<!---->"),
            of("<sub data-md=\"-#\">a"),
            of("</p></b>&#x;<a href="),
            of("<b><!--</b>-->"),
            of("<b><i title=\"</b>\"></i>"),
            of("<b><textarea></b></textarea>"),
            of("<div><table><td></div></table>"),
            format!("<p>{}</p>{}", of("<b id=1>"), of("<p>x")),
            of("<p>a</p>"),
            format!("<pre><code class=\"language-rust\">{}", of("a")),
            format!("<pre><code class=\"language-{}\">a", of("a")),
        ] {
            let rich = formatted("", Some(&FormattedBody::html(&*html)));
            assert!(rich.blocks.len() <= 501);
            for block in &rich.blocks {
                assert!(block.indent <= 8 && block.quotes <= 8 && block.tokens.len() <= 4000);
                let name = block.language.as_deref().unwrap_or_default();
                assert!(name.len() <= 24);
                let tabs = block
                    .spans
                    .iter()
                    .map(|span| span.text.matches('\t').count());
                assert!(tabs.sum::<usize>() < 20);
            }
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(20));
    }
}

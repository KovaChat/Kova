use pulldown_cmark::{Event, Parser, Tag, TagEnd};

const MEDIA_PREFIX: &str = "mxc://";

/// Other apps remove pictures from the web, so a message with one would arrive empty.
pub(super) fn link_images(text: &str) -> Option<String> {
    if !text.contains("![") {
        return None;
    }
    let mut linked = String::with_capacity(text.len());
    let mut copied = 0;
    let mut events = Parser::new(text).into_offset_iter();
    while let Some((event, range)) = events.next() {
        let Event::Start(Tag::Image { dest_url, .. }) = event else {
            continue;
        };
        if dest_url.starts_with(MEDIA_PREFIX) || range.start < copied {
            continue;
        }
        linked.push_str(&text[copied..range.start]);
        copied = range.start + 1;
        if matches!(events.next(), Some((Event::End(TagEnd::Image), _))) {
            linked.push_str(&dest_url);
            copied = range.end;
        }
    }
    (copied > 0).then(|| linked + &text[copied..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_from_the_web_are_sent_as_links() {
        assert_eq!(
            link_images("a ![cat](https://x.org/a.png) `![b](c)` ![](https://x.org/b.png)")
                .as_deref(),
            Some("a [cat](https://x.org/a.png) `![b](c)` https://x.org/b.png")
        );
        assert_eq!(link_images("![blob](mxc://x.org/a)"), None);
    }
}

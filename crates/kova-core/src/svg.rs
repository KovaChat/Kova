use std::{io::Cursor, time::Duration};

use image::{DynamicImage, ImageFormat, RgbaImage};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{
        ImageHrefResolver, Options, Tree,
        roxmltree::{Document, Node, NodeId, ParsingOptions},
    },
};
use rustc_hash::FxHashMap;

const MAX_BYTES: usize = 1024 * 1024;
const MAX_NODES: u32 = 40_000;
const MAX_DEPTH: usize = 128;
const MAX_COST: u64 = 50_000;
const MAX_SIDE: u32 = 2048;
const SNIFFED_BYTES: usize = 1024;
const ROOT: &[u8] = b"<svg";
const ENTITY: &str = "<!ENTITY";
const TIMEOUT: Duration = Duration::from_secs(5);
const SLOW_FILTERS: [&str; 3] = ["feTurbulence", "feConvolveMatrix", "feMorphology"];

pub(crate) fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(SNIFFED_BYTES)];
    let start = head.trim_ascii_start();
    let start = start.strip_prefix(b"\xef\xbb\xbf").unwrap_or(start);
    start.first() == Some(&b'<') && head.windows(ROOT.len()).any(|window| window == ROOT)
}

pub(crate) fn decode(bytes: &[u8], size: u32) -> Option<DynamicImage> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    if text.contains(ENTITY) {
        return None;
    }
    let parsing = ParsingOptions {
        allow_dtd: true,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(text, parsing).ok()?;
    if Costs::of(&document).is_none_or(|cost| cost > MAX_COST) {
        return None;
    }
    let options = Options {
        resources_dir: None,
        image_href_resolver: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    };
    let tree = Tree::from_xmltree(&document, &options).ok()?;
    let natural = tree.size();
    let size = size.min(MAX_SIDE) as f32;
    let scale = size / natural.width().max(natural.height());
    let side = |length: f32| (length * scale).round().clamp(1.0, size) as u32;
    let mut pixmap = Pixmap::new(side(natural.width()), side(natural.height()))?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixels).map(DynamicImage::ImageRgba8)
}

pub(crate) async fn to_png(bytes: Vec<u8>, size: u32) -> Option<Vec<u8>> {
    let drawing = kova_platform::task::spawn_blocking(move || encode(&bytes, size));
    kova_platform::time::timeout(TIMEOUT, drawing)
        .await
        .ok()?
        .ok()?
}

fn encode(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    decode(bytes, size)?
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(png)
}

struct Costs<'a, 'input> {
    ids: FxHashMap<&'a str, Node<'a, 'input>>,
    known: FxHashMap<NodeId, Option<u64>>,
    shared: Vec<&'a str>,
    marker: u64,
}

impl<'a, 'input> Costs<'a, 'input> {
    fn of(document: &'a Document<'input>) -> Option<u64> {
        let mut costs = Self {
            ids: FxHashMap::default(),
            known: FxHashMap::default(),
            shared: Vec::new(),
            marker: 0,
        };
        let mut markers = Vec::new();
        for node in document.descendants().filter(Node::is_element) {
            let name = node.tag_name().name();
            if SLOW_FILTERS.contains(&name) {
                return None;
            }
            if let Some(id) = node.attribute("id") {
                costs.ids.insert(id, node);
            }
            match name {
                "style" => costs
                    .shared
                    .extend(references(node.text().unwrap_or_default())),
                "marker" => markers.push(node),
                _ => {}
            }
        }
        let mut marker = 0_u64;
        for node in markers {
            let nested = node.descendants().skip(1).any(|inner| {
                inner
                    .attributes()
                    .any(|attribute| attribute.name().starts_with("marker"))
            });
            if nested {
                return None;
            }
            marker = marker.checked_add(costs.cost(node, 0)?)?;
        }
        costs.known.clear();
        costs.marker = marker;
        costs.cost(document.root_element(), 0)
    }

    fn cost(&mut self, node: Node<'a, 'input>, depth: usize) -> Option<u64> {
        if depth > MAX_DEPTH {
            return None;
        }
        if let Some(known) = self.known.get(&node.id()) {
            return *known;
        }
        self.known.insert(node.id(), None);
        let mut total = 1_u64;
        let mut targets = self.shared.clone();
        for attribute in node.attributes() {
            let value = attribute.value();
            match attribute.name() {
                "href" => targets.extend(value.trim().strip_prefix('#')),
                "d" | "points" => {
                    let vertices = value.len() as u64 / 2 + 1;
                    total = total.checked_add(vertices.checked_mul(self.marker)?)?;
                }
                _ => targets.extend(references(value)),
            }
        }
        for target in targets {
            if let Some(target) = self.ids.get(target).copied()
                && !node.ancestors().any(|ancestor| ancestor == target)
            {
                total = total.checked_add(self.cost(target, depth + 1)?)?;
            }
        }
        for child in node.children().filter(Node::is_element) {
            total = total.checked_add(self.cost(child, depth + 1)?)?;
        }
        self.known.insert(node.id(), Some(total));
        Some(total)
    }
}

fn references(value: &str) -> impl Iterator<Item = &str> {
    value.split("url(").skip(1).filter_map(|rest| {
        rest.split(')')
            .next()?
            .trim_matches(|character: char| character.is_whitespace() || "\"'".contains(character))
            .strip_prefix('#')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(body: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 20 10">{body}</svg>"#
        )
    }

    #[test]
    fn drawings_fill_the_requested_size() {
        let source = svg(
            r##"<defs><linearGradient id="g"><stop stop-color="#f00"/></linearGradient></defs><rect width="20" height="10" fill="url(#g)"/>"##,
        );
        assert!(is_svg(source.as_bytes()));
        assert!(is_svg(
            format!("\u{feff}<?xml version=\"1.0\"?>\n<!DOCTYPE svg>{source}").as_bytes()
        ));
        assert!(!is_svg(b"<html><body></body></html>"));
        assert!(!is_svg(b"\x89PNG <svg"));
        let image = decode(source.as_bytes(), 64).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (64, 32));
        assert_eq!(image.get_pixel(10, 10).0, [255, 0, 0, 255]);
    }

    #[test]
    fn pictures_from_elsewhere_are_never_opened() {
        let file = std::env::temp_dir().join("kova-svg-test.png");
        let mut png = Vec::new();
        RgbaImage::from_pixel(4, 4, image::Rgba([0, 255, 0, 255]))
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        kova_platform::fs::write(&file, &png).unwrap();
        let source = svg(&format!(
            r#"<image width="20" height="10" xlink:href="{0}"/><image width="20" height="10" href="file://{0}"/>"#,
            file.display()
        ));
        let image = decode(source.as_bytes(), 20).unwrap().into_rgba8();
        kova_platform::fs::remove_file(file).unwrap();
        assert!(image.pixels().all(|pixel| pixel.0[3] == 0));
    }

    #[test]
    fn small_files_that_expand_without_end_are_refused() {
        let mut uses = String::from(r#"<g id="l0"><rect width="1" height="1"/></g>"#);
        for level in 1..20 {
            let copies = format!(r##"<use href="#l{}"/>"##, level - 1).repeat(10);
            uses.push_str(&format!(r#"<g id="l{level}">{copies}</g>"#));
        }
        assert!(decode(svg(&uses).as_bytes(), 64).is_none());

        let entities = format!(
            r#"<!DOCTYPE svg [<!ENTITY a "aaaaaaaaaa">]>{}"#,
            svg("<g/>")
        );
        assert!(decode(entities.as_bytes(), 64).is_none());

        let circle = svg(r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##);
        assert!(decode(circle.as_bytes(), 64).is_none());

        let deep = svg(&format!("{}{}", "<g>".repeat(5000), "</g>".repeat(5000)));
        assert!(decode(deep.as_bytes(), 64).is_none());

        let slow = svg(r#"<filter id="f"><feTurbulence numOctaves="99999999"/></filter>"#);
        assert!(decode(slow.as_bytes(), 64).is_none());

        let dots = format!(
            r##"<marker id="m">{}</marker><path marker-mid="url(#m)" d="{}"/>"##,
            "<rect/>".repeat(100),
            "M0 0L1 1".repeat(5000)
        );
        assert!(decode(svg(&dots).as_bytes(), 64).is_none());
    }
}

use serde_json::{Value, json};

use super::{PackUsage, shortcode::unique_shortcode};

pub(super) const MAX_PACK_BYTES: usize = 60 * 1024;
const BYTES_PER_KILOBYTE: usize = 1024;
const EMOTICON_USAGE: &str = "emoticon";
const STICKER_USAGE: &str = "sticker";

pub(super) enum Change {
    Rename(String),
    SetAvatar(String),
    SetUsage(PackUsage),
    RenameImage { from: String, to: String },
    SetBody { shortcode: String, body: String },
    SetImage { shortcode: String, image: Value },
    Remove(Vec<String>),
    Insert(Vec<(String, Value)>),
    Clear,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Applied {
    pub added: Vec<(String, String)>,
    pub skipped: Vec<String>,
    pub full: Vec<String>,
}

pub(super) fn apply(content: &mut Value, changes: Vec<Change>) -> Result<Applied, String> {
    let mut applied = Applied::default();
    for change in changes {
        apply_one(content, change, &mut applied)?;
    }
    fit(content, &mut applied)?;
    Ok(applied)
}

pub(super) fn image_entries(content: &Value, shortcodes: &[String]) -> Vec<(String, Value)> {
    shortcodes
        .iter()
        .filter_map(|code| Some((code.clone(), content.get("images")?.get(code)?.clone())))
        .collect()
}

pub(crate) fn object_entry<'a>(value: &'a mut Value, key: &str) -> &'a mut Value {
    if !value.is_object() {
        *value = json!({});
    }
    let entry = value
        .as_object_mut()
        .expect("value is an object")
        .entry(key)
        .or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    entry
}

fn apply_one(content: &mut Value, change: Change, applied: &mut Applied) -> Result<(), String> {
    match change {
        Change::Rename(name) => {
            let meta = object_map(content, "pack");
            let name = name.trim();
            if name.is_empty() {
                meta.remove("display_name");
            } else {
                meta.insert("display_name".into(), json!(name));
            }
        }
        Change::SetAvatar(url) => {
            object_map(content, "pack").insert("avatar_url".into(), json!(url));
        }
        Change::SetUsage(usage) => {
            let meta = object_map(content, "pack");
            match usage {
                PackUsage::Both => meta.remove("usage"),
                PackUsage::Emoticon => meta.insert("usage".into(), json!([EMOTICON_USAGE])),
                PackUsage::Sticker => meta.insert("usage".into(), json!([STICKER_USAGE])),
            };
        }
        Change::RenameImage { from, to } => {
            let images = object_map(content, "images");
            if from == to {
                return Ok(());
            }
            if images.contains_key(&to) {
                return Err(format!(":{to}: is already in this pack"));
            }
            let image = images
                .remove(&from)
                .ok_or_else(|| format!(":{from}: is no longer in this pack"))?;
            images.insert(to, image);
        }
        Change::SetBody { shortcode, body } => {
            let image = image_map(content, &shortcode)?;
            let body = body.trim();
            if body.is_empty() {
                image.remove("body");
            } else {
                image.insert("body".into(), json!(body));
            }
        }
        Change::SetImage {
            shortcode,
            image: replacement,
        } => {
            let image = image_map(content, &shortcode)?;
            for key in ["url", "info"] {
                match replacement.get(key) {
                    Some(value) => image.insert(key.into(), value.clone()),
                    None => image.remove(key),
                };
            }
        }
        Change::Remove(shortcodes) => {
            let images = object_map(content, "images");
            for code in shortcodes {
                images.remove(&code);
            }
        }
        Change::Insert(entries) => {
            let images = object_map(content, "images");
            for (code, image) in entries {
                let url = image.get("url");
                if url.is_some() && images.values().any(|known| known.get("url") == url) {
                    applied.skipped.push(code);
                    continue;
                }
                let unique = unique_shortcode(&code, |taken| images.contains_key(taken));
                images.insert(unique.clone(), image);
                applied.added.push((code, unique));
            }
        }
        Change::Clear => *content = json!({}),
    }
    Ok(())
}

fn fit(content: &mut Value, applied: &mut Applied) -> Result<(), String> {
    while size(content) > MAX_PACK_BYTES {
        let Some((code, unique)) = applied.added.pop() else {
            return Err(format!(
                "the pack would be {} KB, over the {} KB limit",
                size(content).div_ceil(BYTES_PER_KILOBYTE),
                MAX_PACK_BYTES / BYTES_PER_KILOBYTE
            ));
        };
        object_map(content, "images").remove(&unique);
        applied.full.push(code);
    }
    applied.full.reverse();
    Ok(())
}

fn size(content: &Value) -> usize {
    serde_json::to_vec(content).map_or(usize::MAX, |bytes| bytes.len())
}

fn object_map<'a>(content: &'a mut Value, key: &str) -> &'a mut serde_json::Map<String, Value> {
    object_entry(content, key)
        .as_object_mut()
        .expect("entry is an object")
}

fn image_map<'a>(
    content: &'a mut Value,
    shortcode: &str,
) -> Result<&'a mut serde_json::Map<String, Value>, String> {
    object_map(content, "images")
        .get_mut(shortcode)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!(":{shortcode}: is no longer in this pack"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(id: &str) -> Value {
        json!({ "url": format!("mxc://localhost/{id}"), "info": { "w": 32, "h": 32 } })
    }

    #[test]
    fn object_entries_replace_values_of_the_wrong_shape() {
        let mut content = json!({ "images": [], "pack": { "display_name": "x" } });
        object_entry(&mut content, "images")
            .as_object_mut()
            .unwrap()
            .insert("a".into(), json!({ "url": "mxc://localhost/a" }));
        assert_eq!(content["images"]["a"]["url"], "mxc://localhost/a");
        assert_eq!(content["pack"]["display_name"], "x");
    }

    #[test]
    fn edits_merge_into_the_latest_content_and_keep_unknown_fields() {
        let mut latest = json!({
            "images": {
                "blob": { "url": "mxc://localhost/theirs", "body": "theirs", "x.custom": 1 },
                "cat": image("cat")
            },
            "pack": { "display_name": "Old", "x.custom": true }
        });
        let applied = apply(
            &mut latest,
            vec![
                Change::Rename("New".into()),
                Change::SetUsage(PackUsage::Emoticon),
                Change::RenameImage {
                    from: "cat".into(),
                    to: "kitty".into(),
                },
                Change::SetBody {
                    shortcode: "kitty".into(),
                    body: "a cat".into(),
                },
                Change::Insert(vec![
                    ("blob".into(), image("mine")),
                    ("again".into(), json!({ "url": "mxc://localhost/theirs" })),
                ]),
            ],
        )
        .unwrap();
        assert_eq!(latest["pack"]["display_name"], "New");
        assert_eq!(latest["pack"]["x.custom"], true);
        assert_eq!(latest["pack"]["usage"], json!(["emoticon"]));
        assert_eq!(latest["images"]["blob"]["url"], "mxc://localhost/theirs");
        assert_eq!(latest["images"]["blob"]["x.custom"], 1);
        assert_eq!(latest["images"]["blob_2"]["url"], "mxc://localhost/mine");
        assert_eq!(latest["images"]["kitty"]["body"], "a cat");
        assert_eq!(latest["images"]["kitty"]["info"]["w"], 32);
        assert!(latest["images"].get("cat").is_none());
        assert_eq!(
            applied.added,
            vec![("blob".to_string(), "blob_2".to_string())]
        );
        assert_eq!(applied.skipped, vec!["again".to_string()]);
        assert!(latest["images"].get("again").is_none());
    }

    #[test]
    fn renames_onto_a_taken_shortcode_fail() {
        let mut content = json!({ "images": { "a": image("a"), "b": image("b") } });
        let error = apply(
            &mut content,
            vec![Change::RenameImage {
                from: "a".into(),
                to: "b".into(),
            }],
        )
        .unwrap_err();
        assert_eq!(error, ":b: is already in this pack");
        let gone = apply(
            &mut content,
            vec![Change::SetBody {
                shortcode: "zzz".into(),
                body: String::new(),
            }],
        );
        assert!(gone.is_err());
    }

    #[test]
    fn a_bulk_batch_becomes_one_content_value() {
        let mut content = json!({});
        let entries = (0..80)
            .map(|index| (format!("e{index}"), image(&index.to_string())))
            .collect();
        let applied = apply(
            &mut content,
            vec![
                Change::Insert(entries),
                Change::Remove(vec!["e3".into(), "e4".into()]),
            ],
        )
        .unwrap();
        assert_eq!(applied.added.len(), 80);
        assert_eq!(content["images"].as_object().unwrap().len(), 78);
    }

    #[test]
    fn packs_over_the_size_limit_drop_the_newest_additions() {
        let mut content = json!({});
        let entries: Vec<(String, Value)> = (0..1000)
            .map(|index| {
                (
                    format!("emoji_{index:04}"),
                    image(&format!("{index}{}", "x".repeat(40))),
                )
            })
            .collect();
        let applied = apply(&mut content, vec![Change::Insert(entries)]).unwrap();
        assert!(size(&content) <= MAX_PACK_BYTES);
        assert!(!applied.full.is_empty());
        assert_eq!(applied.added.len() + applied.full.len(), 1000);
        assert_eq!(applied.full.last().unwrap(), "emoji_0999");
        assert!(content["images"].get("emoji_0999").is_none());
        let mut huge = json!({ "pack": { "display_name": "x".repeat(MAX_PACK_BYTES) } });
        assert!(apply(&mut huge, vec![Change::Remove(Vec::new())]).is_err());
    }

    #[test]
    fn clearing_empties_the_pack() {
        let mut content = json!({ "images": { "a": image("a") }, "pack": {} });
        apply(&mut content, vec![Change::Clear]).unwrap();
        assert_eq!(content, json!({}));
    }
}

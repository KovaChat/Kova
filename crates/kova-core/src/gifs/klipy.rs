use kova_platform::fs;
use std::{
    io,
    sync::{Arc, RwLock},
    time::Duration,
};

use matrix_sdk::reqwest::{self, Url};
use serde::{Deserialize, de::DeserializeOwned};

use crate::{folders::data_directory, storage::new_passphrase};

use super::{Gif, GifError};

const API_BASE: &str = "https://api.klipy.com/api/v1/";
const KEY_VARIABLE: &str = "KLIPY_API_KEY";
const SHARE_URL: &str = "https://klipy.com/gifs/";
const CUSTOMER_ID_FILE: &str = "klipy-customer-id";
const DEFAULT_LOCALE: &str = "en_US";
const FORMAT_FILTER: &str = "gif";
const SUGGESTION_LIMIT: &str = "8";
const SLUG_BATCH: usize = 50;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug)]
pub struct KlipyPage {
    pub gifs: Vec<Gif>,
    pub has_next: bool,
}

#[derive(Clone, Debug)]
pub struct KlipyCategory {
    pub name: Arc<str>,
    pub query: Arc<str>,
}

#[derive(Clone)]
pub(super) struct Klipy {
    http: reqwest::Client,
    key: Arc<RwLock<Option<Arc<str>>>>,
    customer_id: Arc<str>,
    locale: Arc<str>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    data: Vec<Item>,
    #[serde(default)]
    has_next: bool,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    slug: String,
    #[serde(default)]
    file: Sizes,
}

#[derive(Default, Deserialize)]
struct Sizes {
    sm: Option<Formats>,
    xs: Option<Formats>,
    md: Option<Formats>,
}

#[derive(Deserialize)]
struct Formats {
    gif: Option<Media>,
}

#[derive(Deserialize)]
struct Media {
    url: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

#[derive(Deserialize)]
struct Categories {
    #[serde(default)]
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    category: String,
    query: String,
}

impl Klipy {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            key: Arc::new(RwLock::new(
                std::env::var(KEY_VARIABLE)
                    .ok()
                    .and_then(|key| clean_key(&key)),
            )),
            customer_id: customer_id().unwrap_or_default().into(),
            locale: locale().into(),
        }
    }

    pub fn has_key(&self) -> bool {
        self.key().is_some()
    }

    pub fn set_key(&self, key: Option<&str>) {
        if let Ok(mut current) = self.key.write() {
            *current = key.and_then(clean_key);
        }
    }

    fn key(&self) -> Option<Arc<str>> {
        self.key.read().ok().and_then(|key| key.clone())
    }

    pub async fn page(&self, query: &str, page: u32, per_page: u32) -> Result<KlipyPage, GifError> {
        let page = page.to_string();
        let per_page = per_page.to_string();
        let country = self
            .locale
            .rsplit('_')
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let mut parameters = vec![
            ("page", page.as_str()),
            ("per_page", per_page.as_str()),
            ("customer_id", &*self.customer_id),
            ("locale", country.as_str()),
            ("format_filter", FORMAT_FILTER),
        ];
        let path = if query.is_empty() {
            "gifs/trending"
        } else {
            parameters.push(("q", query));
            "gifs/search"
        };
        let page: Envelope<Page> = self.get(&[path], &parameters).await?;
        Ok(KlipyPage {
            gifs: page.data.data.into_iter().filter_map(Item::gif).collect(),
            has_next: page.data.has_next,
        })
    }

    pub async fn categories(&self) -> Result<Vec<KlipyCategory>, GifError> {
        let categories: Envelope<Categories> = self
            .get(&["gifs/categories"], &[("locale", &*self.locale)])
            .await?;
        Ok(categories
            .data
            .categories
            .into_iter()
            .map(|category| KlipyCategory {
                name: category.category.into(),
                query: category.query.into(),
            })
            .collect())
    }

    pub async fn suggestions(&self, query: &str) -> Result<Vec<Arc<str>>, GifError> {
        let suggestions: Envelope<Vec<String>> = self
            .get(
                &["search-suggestions", query],
                &[("limit", SUGGESTION_LIMIT)],
            )
            .await?;
        Ok(suggestions
            .data
            .into_iter()
            .filter(|suggestion| !suggestion.eq_ignore_ascii_case(query))
            .map(Into::into)
            .collect())
    }

    pub async fn items(&self, slugs: &[Arc<str>]) -> Result<Vec<Gif>, GifError> {
        let mut gifs = Vec::with_capacity(slugs.len());
        for batch in slugs.chunks(SLUG_BATCH) {
            let joined = batch.join(",");
            let page: Envelope<Page> = self
                .get(&["gifs/items"], &[("slugs", joined.as_str())])
                .await?;
            gifs.extend(page.data.data.into_iter().filter_map(Item::gif));
        }
        Ok(gifs)
    }

    pub async fn share(&self, slug: &str, query: &str) {
        let Ok(url) = self.url(&["gifs/share", slug], &[]) else {
            return;
        };
        let body = serde_json::json!({ "customer_id": &*self.customer_id, "q": query });
        let _ = self
            .http
            .post(url)
            .timeout(REQUEST_TIMEOUT)
            .header("content-type", "application/json")
            .body(body.to_string())
            .send()
            .await;
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        parameters: &[(&str, &str)],
    ) -> Result<T, GifError> {
        let url = self.url(path, parameters)?;
        let bytes = self
            .http
            .get(url)
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| GifError::Klipy(error.to_string()))?
            .bytes()
            .await
            .map_err(|error| GifError::Klipy(error.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|error| {
            crate::report_error("read the answer of Klipy", &error);
            GifError::Klipy(error.to_string())
        })
    }

    fn url(&self, path: &[&str], parameters: &[(&str, &str)]) -> Result<Url, GifError> {
        let key = self.key().ok_or(GifError::MissingKlipyKey)?;
        let key = &*key;
        let mut url = Url::parse_with_params(API_BASE, parameters)
            .map_err(|error| GifError::Klipy(error.to_string()))?;
        url.path_segments_mut()
            .map_err(|()| GifError::Klipy("invalid api address".into()))?
            .pop_if_empty()
            .push(key)
            .extend(path.iter().flat_map(|segment| segment.split('/')));
        Ok(url)
    }
}

impl Item {
    fn gif(self) -> Option<Gif> {
        let media = [self.file.sm, self.file.xs, self.file.md]
            .into_iter()
            .flatten()
            .find_map(|formats| formats.gif)?;
        if self.slug.is_empty() {
            return None;
        }
        Some(Gif {
            url: format!("{SHARE_URL}{}", self.slug).into(),
            src: media.url.into(),
            width: media.width,
            height: media.height,
            klipy_slug: Some(self.slug.into()),
            unavailable: false,
            encrypted: None,
        })
    }
}

pub(super) fn slug_from_url(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let slug = rest.strip_prefix("klipy.com/gifs/")?;
    let slug = slug.split(['?', '#', '/']).next()?;
    (!slug.is_empty()).then_some(slug)
}

fn customer_id() -> Option<String> {
    let path = data_directory().ok()?.join(CUSTOMER_ID_FILE);
    match fs::read_to_string(&path) {
        Ok(existing) if !existing.trim().is_empty() => Some(existing.trim().to_string()),
        Err(error) if error.kind() != io::ErrorKind::NotFound => None,
        _ => {
            let created = new_passphrase().ok()?;
            fs::create_dir_all(path.parent()?).ok()?;
            fs::write(&path, &created).ok()?;
            Some(created)
        }
    }
}

fn clean_key(key: &str) -> Option<Arc<str>> {
    let key = key.trim();
    (!key.is_empty()).then(|| Arc::from(key))
}

fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|variable| std::env::var(variable).ok())
        .find_map(|value| {
            let locale = value.split(['.', '@']).next()?.to_string();
            let (language, region) = locale.split_once('_')?;
            (language.len() == 2 && region.len() == 2).then_some(locale)
        })
        .unwrap_or_else(|| DEFAULT_LOCALE.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klipy_links_yield_their_slug() {
        assert_eq!(
            slug_from_url("https://klipy.com/gifs/happy-cat-12?x=1"),
            Some("happy-cat-12")
        );
        assert_eq!(
            slug_from_url("https://www.klipy.com/gifs/dance"),
            Some("dance")
        );
        assert_eq!(slug_from_url("https://tenor.com/view/dance"), None);
        assert_eq!(slug_from_url("https://klipy.com/gifs/"), None);
    }

    #[test]
    fn pages_parse_and_prefer_small_gif_renditions() {
        let json = r#"{"result":true,"data":{"data":[
            {"slug":"a","file":{"sm":{"gif":{"url":"https://s/a-sm.gif","width":220,"height":124}},"md":{"gif":{"url":"https://s/a-md.gif","width":498,"height":280}}}},
            {"slug":"b","file":{"md":{"gif":{"url":"https://s/b-md.gif","width":498,"height":300}}}},
            {"type":"ad"}
        ],"current_page":1,"per_page":50,"has_next":true}}"#;
        let page: Envelope<Page> = serde_json::from_str(json).expect("page parses");
        assert!(page.data.has_next);
        let gifs: Vec<Gif> = page.data.data.into_iter().filter_map(Item::gif).collect();
        assert_eq!(gifs.len(), 2);
        assert_eq!(&*gifs[0].src, "https://s/a-sm.gif");
        assert_eq!(&*gifs[0].url, "https://klipy.com/gifs/a");
        assert_eq!(&*gifs[1].src, "https://s/b-md.gif");
    }

    #[test]
    fn urls_put_the_key_and_path_in_segments() {
        let klipy = Klipy {
            http: reqwest::Client::new(),
            key: Arc::new(RwLock::new(Some("key".into()))),
            customer_id: "id".into(),
            locale: DEFAULT_LOCALE.into(),
        };
        let url = klipy
            .url(&["search-suggestions", "cats & dogs"], &[("limit", "8")])
            .expect("url builds");
        assert_eq!(
            url.as_str(),
            "https://api.klipy.com/api/v1/key/search-suggestions/cats%20&%20dogs?limit=8"
        );
        let missing = Klipy {
            key: Arc::new(RwLock::new(None)),
            ..klipy
        };
        assert!(matches!(
            missing.url(&["gifs/trending"], &[]),
            Err(GifError::MissingKlipyKey)
        ));
    }
}

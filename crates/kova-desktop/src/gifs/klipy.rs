use std::{sync::Arc, time::Duration};

use gpui::{Context, SharedString, Task};
use kova_core::{Gif, GifCommand, GifError, KlipyCategory, KlipyPage};

use super::{GifBrowser, View};

const PAGE_SIZE: u32 = 50;
const DEBOUNCE: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Klipy {
    pub gifs: Vec<Gif>,
    pub loading: bool,
    pub error: Option<SharedString>,
    pub categories: Vec<KlipyCategory>,
    pub suggestions: Vec<Arc<str>>,
    query: String,
    page: u32,
    has_next: bool,
    request: u64,
    suggestion_request: u64,
    categories_requested: bool,
    debounce: Option<Task<()>>,
}

impl GifBrowser {
    pub(super) fn klipy_activate(&mut self, cx: &mut Context<Self>) {
        if !self.klipy.categories_requested {
            self.klipy.categories_requested = true;
            self.client.gifs(GifCommand::KlipyCategories);
        }
        let stale = self.klipy.query != self.query.trim();
        if stale || (self.klipy.gifs.is_empty() && !self.klipy.loading) {
            self.klipy_query_changed(cx);
        }
    }

    pub(super) fn klipy_query_changed(&mut self, cx: &mut Context<Self>) {
        self.klipy.suggestions.clear();
        self.klipy.error = None;
        if self.query.trim().is_empty() {
            self.klipy.debounce = None;
            self.klipy_fetch(1);
            return;
        }
        self.klipy.loading = true;
        self.klipy.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, _| {
                this.klipy_fetch(1);
                this.klipy.suggestion_request += 1;
                this.client.gifs(GifCommand::KlipySuggestions {
                    id: this.klipy.suggestion_request,
                    query: this.query.trim().to_string(),
                });
            });
        }));
    }

    pub(super) fn klipy_load_more(&mut self) {
        if !self.klipy.loading && self.klipy.has_next && self.klipy.error.is_none() {
            self.klipy_fetch(self.klipy.page + 1);
        }
    }

    pub(super) fn klipy_results(
        &mut self,
        id: u64,
        page: u32,
        result: Result<KlipyPage, GifError>,
        cx: &mut Context<Self>,
    ) {
        if id != self.klipy.request {
            return;
        }
        self.klipy.loading = false;
        match result {
            Ok(results) => {
                if page == 1 {
                    self.klipy.gifs = results.gifs;
                } else {
                    self.klipy.gifs.extend(results.gifs);
                }
                self.klipy.page = page;
                self.klipy.has_next = results.has_next;
            }
            Err(error) => {
                if page == 1 {
                    self.klipy.gifs.clear();
                }
                self.klipy.has_next = false;
                self.klipy.error = Some(error.to_string().into());
            }
        }
        if self.view == View::Klipy {
            self.refilter(page == 1, cx);
        }
    }

    pub(super) fn klipy_suggestions(&mut self, id: u64, suggestions: Vec<Arc<str>>) {
        if id == self.klipy.suggestion_request && !self.query.trim().is_empty() {
            self.klipy.suggestions = suggestions;
        }
    }

    fn klipy_fetch(&mut self, page: u32) {
        self.klipy.request += 1;
        self.klipy.loading = true;
        self.klipy.query = self.query.trim().to_string();
        self.client.gifs(GifCommand::Klipy {
            id: self.klipy.request,
            query: self.query.trim().to_string(),
            page,
            per_page: PAGE_SIZE,
        });
    }
}

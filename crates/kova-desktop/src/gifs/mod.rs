mod decode;
mod grid;
mod header;
mod klipy;
mod layout;
mod navigation;
mod player;
mod previews;
mod render;
mod sidebar;
mod tagging;

use std::{
    hash::{BuildHasher, RandomState},
    rc::Rc,
    sync::Arc,
};

use crate::zoom::px;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle,
    SharedString, Subscription, Task, Window, point,
};
use kova_core::{Client, Collection, Gif, GifCommand, GifEvent, GifLibrary, ImportReport};
use rustc_hash::FxHashMap;

use crate::input::TextInput;
use klipy::Klipy;
use layout::Masonry;
use previews::Previews;
use tagging::{TagEditor, Tagging};

pub use decode::decode;
pub use render::{ToggleGifs, bind_keys};

const CONTEXT: &str = "GifBrowser";
const SEARCH_CONTEXT: &str = "GifSearch";
const CHAT_CONTEXT: &str = "Chat";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Favorites,
    Recent,
    Klipy,
}

const VIEWS: [View; 3] = [View::Favorites, View::Recent, View::Klipy];

impl View {
    fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::Recent => "Recent",
            Self::Klipy => "Klipy",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Favorites => "Search favorites by link or tag",
            Self::Recent => "Search recent GIFs by link or tag",
            Self::Klipy => "Search KLIPY",
        }
    }

    fn collection(self) -> Option<Collection> {
        match self {
            Self::Favorites => Some(Collection::Favorites),
            Self::Recent => Some(Collection::Recent),
            Self::Klipy => None,
        }
    }
}

pub struct GifBrowser {
    client: Rc<Client>,
    composer: Entity<TextInput>,
    focus_handle: FocusHandle,
    search: Entity<TextInput>,
    library: Arc<GifLibrary>,
    tag_counts: (Vec<u32>, u32),
    open: bool,
    view: View,
    query: SharedString,
    active_tag: Option<Arc<str>>,
    untagged: bool,
    items: Vec<Gif>,
    layout: Masonry,
    layout_dirty: bool,
    viewport: (f32, f32),
    width: f32,
    tile_size: u16,
    focused: Option<usize>,
    selection: Option<FxHashMap<Arc<str>, Gif>>,
    klipy: Klipy,
    previews: Previews,
    next_frame: Option<Task<()>>,
    scroll: ScrollHandle,
    tagging: Option<Tagging>,
    tag_editor: Option<TagEditor>,
    tags_shown: bool,
    armed_delete: Option<Arc<str>>,
    armed_clear: bool,
    status: Option<SharedString>,
    _search_subscription: Subscription,
}

pub struct LibraryChanged;

pub struct ChosenGif {
    pub gif: Gif,
    pub query: String,
}

impl EventEmitter<LibraryChanged> for GifBrowser {}
impl EventEmitter<ChosenGif> for GifBrowser {}

impl GifBrowser {
    pub fn is_favorite(&self, url: &str) -> bool {
        self.library.favorite(url).is_some()
    }

    pub fn is_on_this_device_only(&self, url: &str) -> bool {
        self.library
            .favorite(url)
            .is_some_and(|favorite| favorite.gif.is_on_this_device_only())
    }

    pub fn set_favorite(&self, gif: Gif, favorite: bool) {
        self.client.gifs(GifCommand::SetFavorite {
            gifs: vec![gif],
            favorite,
        });
    }

    pub fn favorite_media(&self, media: kova_core::MediaRef, size: Option<(u32, u32)>) {
        let (width, height) = size.unwrap_or_default();
        self.client.gifs(GifCommand::FavoriteMedia {
            media,
            width,
            height,
        });
    }

    pub fn new(client: Rc<Client>, composer: Entity<TextInput>, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new(View::Favorites.placeholder(), false, cx));
        let subscription = cx.observe(&search, |this, search, cx| {
            if search.read(cx).text() != this.query.as_ref() {
                this.query = search.read(cx).text().to_string().into();
                this.query_changed(cx);
            }
        });
        client.gifs(GifCommand::LoadLibrary);
        let library = Arc::new(GifLibrary::default());
        Self {
            client,
            composer,
            focus_handle: cx.focus_handle(),
            search,
            tag_counts: library.tag_counts(),
            tile_size: library.tile_size,
            library,
            open: false,
            view: View::Favorites,
            query: SharedString::default(),
            active_tag: None,
            untagged: false,
            items: Vec::new(),
            layout: Masonry::default(),
            layout_dirty: true,
            viewport: (0.0, 0.0),
            width: 0.0,
            focused: None,
            selection: None,
            klipy: Klipy::default(),
            previews: Previews::default(),
            next_frame: None,
            scroll: ScrollHandle::new(),
            tagging: None,
            tag_editor: None,
            tags_shown: false,
            armed_delete: None,
            armed_clear: false,
            status: None,
            _search_subscription: subscription,
        }
    }

    pub fn toggle(
        &mut self,
        composer: Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open {
            self.close(window, cx);
        } else {
            self.open(composer, window, cx);
        }
    }

    fn open(&mut self, composer: Entity<TextInput>, window: &mut Window, cx: &mut Context<Self>) {
        self.composer = composer;
        if !self.open {
            self.open = true;
            self.status = None;
            self.refilter(true, cx);
            if self.view == View::Klipy {
                self.klipy_activate(cx);
            }
        }
        self.focus_search(window, cx);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn follow(&mut self, composer: Entity<TextInput>) {
        self.composer = composer;
    }

    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = self.open;
        if open {
            self.escape(window, cx);
        }
        open
    }

    pub fn send_random_favorite(&mut self, tag: &str, cx: &mut Context<Self>) -> bool {
        let wanted = self.library.find_tag(tag);
        if wanted.is_none() && !tag.is_empty() {
            return false;
        }
        let gifs = self
            .library
            .filter(Collection::Favorites, "", wanted, false);
        let Some(gif) = random_index(gifs.len()).map(|index| gifs[index].clone()) else {
            return false;
        };
        cx.emit(ChosenGif {
            gif,
            query: String::new(),
        });
        true
    }

    pub fn handle(&mut self, event: GifEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            GifEvent::Library(library) => {
                self.tag_counts = library.tag_counts();
                self.layout_dirty |= self.tile_size != library.tile_size;
                self.tile_size = library.tile_size;
                self.active_tag
                    .take_if(|tag| library.find_tag(tag).is_none());
                self.library = library;
                cx.emit(LibraryChanged);
                if self.open && self.view != View::Klipy {
                    self.refilter(false, cx);
                }
            }
            GifEvent::Klipy { id, page, result } => self.klipy_results(id, page, result, cx),
            GifEvent::Categories(categories) => self.klipy.categories = categories,
            GifEvent::Suggestions { id, suggestions } => self.klipy_suggestions(id, suggestions),
            GifEvent::Preview { src, bytes } => self.preview_loaded(src, bytes, window, cx),
            GifEvent::ImportProgress { done, total } => {
                self.status = Some(format!("Importing {done} of {total}.").into());
            }
            GifEvent::Imported(result) => {
                self.status = Some(match result {
                    Ok(report) => import_summary(&report).into(),
                    Err(error) => error.to_string().into(),
                });
            }
            GifEvent::Embed { .. } => {}
        }
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.tagging = None;
        self.tag_editor = None;
        self.selection = None;
        self.armed_delete = None;
        self.armed_clear = false;
        self.previews.shrink();
        self.next_frame = None;
        self.items = Vec::new();
        self.layout = Masonry::default();
        self.search
            .update(cx, |search, cx| search.clear(window, cx));
        self.layout_dirty = true;
        let focus = self.composer.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        if self.view == View::Klipy {
            self.klipy_query_changed(cx);
        } else {
            self.refilter(true, cx);
        }
        cx.notify();
    }

    fn refilter(&mut self, reset: bool, cx: &mut Context<Self>) {
        self.items = match self.view.collection() {
            None => self.klipy.gifs.clone(),
            Some(collection) => {
                let tag = self
                    .active_tag
                    .as_ref()
                    .and_then(|tag| self.library.find_tag(tag));
                self.library
                    .filter(collection, &self.query, tag, self.untagged)
            }
        };
        self.layout_dirty = true;
        if reset {
            self.tags_shown = false;
            self.focused = None;
            self.scroll.set_offset(point(px(0.0), px(0.0)));
        } else if self.focused.is_some_and(|index| index >= self.items.len()) {
            self.focused = None;
        }
        cx.notify();
    }

    fn toggle_favorite(&mut self, gif: Gif) {
        let favorite = self.library.favorite(&gif.url).is_none();
        self.client.gifs(GifCommand::SetFavorite {
            gifs: vec![gif],
            favorite,
        });
    }

    fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.search.focus_handle(cx);
        window.focus(&focus, cx);
    }
}

impl Focusable for GifBrowser {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn random_index(len: usize) -> Option<usize> {
    (len > 0).then(|| (RandomState::new().hash_one(len) % len as u64) as usize)
}

pub fn import_summary(report: &ImportReport) -> String {
    let mut summary = format!(
        "Imported {} GIFs and {} tags, skipped {} duplicates.",
        report.imported, report.tags, report.skipped
    );
    if report.uploaded > 0 {
        summary.push_str(&format!(
            " Uploaded {} GIFs to your homeserver.",
            report.uploaded
        ));
    }
    if !report.failures.is_empty() {
        let reasons: Vec<String> = report
            .failures
            .iter()
            .map(|(failure, count)| format!("{count} {failure}"))
            .collect();
        summary.push_str(&format!(
            " {} failed: {}.",
            report.failed(),
            reasons.join(", ")
        ));
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    use kova_core::ImportFailure;

    #[test]
    fn import_summary_lists_failure_reasons() {
        let report = ImportReport {
            imported: 3,
            skipped: 2,
            tags: 1,
            uploaded: 2,
            failures: vec![
                (ImportFailure::Unreachable, 2),
                (ImportFailure::NotAnImage, 1),
            ],
        };
        assert_eq!(
            import_summary(&report),
            "Imported 3 GIFs and 1 tags, skipped 2 duplicates. Uploaded 2 GIFs to your homeserver. 3 failed: 2 link expired or unreachable, 1 not an image."
        );
    }

    #[test]
    fn random_index_stays_in_range() {
        assert_eq!(random_index(0), None);
        assert!((0..100).all(|_| random_index(3).is_some_and(|index| index < 3)));
    }
}

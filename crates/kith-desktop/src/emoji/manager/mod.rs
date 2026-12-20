mod bulk;
mod editor;
mod grid;
mod menu;
mod packs;
mod plan;
mod report;

use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{
    App, Context, Div, ElementId, Entity, ExternalPaths, Focusable, Pixels, Point, ScrollStrategy,
    SharedString, Stateful, Subscription, UniformListScrollHandle, Window, div, prelude::*, rgb,
};
use kith_core::{
    EditReport, EmojiCommand, ManagedPack, PackEdit, PackLibrary, PackRef, ShortcodeProblem,
    one_line,
};
use rustc_hash::FxHashSet;

use crate::{
    files,
    input::{Submitted, TextInput},
    theme,
    ui::{self, ButtonKind},
};

use super::{EmojiStore, Scope};

pub use packs::pack_name;
use report::summary;

const HEIGHT: f32 = 560.0;
const LIST_AVATAR: f32 = 24.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 8.0;
const DISABLED_OPACITY: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    Pack,
    Selected,
    Focused,
}

enum View {
    Grid,
    Create,
    Bulk(plan::Plan),
}

pub struct EmojiManager {
    scope: Scope,
    library: Option<Arc<PackLibrary>>,
    requested: bool,
    seen_revision: u64,
    seen_report: Option<Arc<EditReport>>,
    pack: Option<PackRef>,
    view: View,
    search: Entity<TextInput>,
    query: String,
    filtered: Vec<usize>,
    labels: Vec<SharedString>,
    checked: FxHashSet<Arc<str>>,
    focused: Option<Arc<str>>,
    shortcode: Entity<TextInput>,
    body: Entity<TextInput>,
    name: Entity<TextInput>,
    renaming: bool,
    create_room: usize,
    menu: Option<(menu::Menu, Point<Pixels>)>,
    confirm: Option<Confirm>,
    waiting: bool,
    status: Option<(SharedString, bool)>,
    scroll: UniformListScrollHandle,
    grid_width: f32,
    _subscriptions: Vec<Subscription>,
}

impl EmojiManager {
    pub fn new(scope: Scope, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new("Search this pack", false, cx));
        let shortcode = cx.new(|cx| TextInput::new("Shortcode", false, cx));
        let body = cx.new(|cx| TextInput::new("Description", false, cx));
        let name = cx.new(|cx| TextInput::new("Pack name", false, cx));
        let subscriptions = vec![
            cx.observe(&search, |this, search, cx| {
                let query = search.read(cx).text().trim().to_lowercase();
                if query != this.query {
                    this.query = query;
                    this.filter();
                    cx.notify();
                }
            }),
            cx.observe(&shortcode, |_, _, cx| cx.notify()),
            cx.observe(&name, |_, _, cx| cx.notify()),
            cx.subscribe(&shortcode, |this, _, _: &Submitted, cx| {
                this.submit_editor(cx)
            }),
            cx.subscribe(&body, |this, _, _: &Submitted, cx| this.submit_editor(cx)),
            cx.subscribe(&name, |this, _, _: &Submitted, cx| this.submit_name(cx)),
            cx.observe_global::<EmojiStore>(|this, cx| this.store_changed(cx)),
        ];
        let store = cx.global::<EmojiStore>();
        let mut manager = Self {
            requested: false,
            seen_revision: store.pack_revision(),
            seen_report: store.report().cloned(),
            library: None,
            pack: None,
            view: View::Grid,
            search,
            query: String::new(),
            filtered: Vec::new(),
            labels: Vec::new(),
            checked: FxHashSet::default(),
            focused: None,
            shortcode,
            body,
            name,
            renaming: false,
            create_room: 0,
            menu: None,
            confirm: None,
            waiting: false,
            status: None,
            scroll: UniformListScrollHandle::new(),
            grid_width: 0.0,
            _subscriptions: subscriptions,
            scope,
        };
        if let Some(library) = cx.global::<EmojiStore>().library(&manager.scope).cloned() {
            manager.set_library(library);
        }
        manager
    }

    fn store_changed(&mut self, cx: &mut Context<Self>) {
        let store = cx.global::<EmojiStore>();
        if store.pack_revision() != self.seen_revision {
            self.seen_revision = store.pack_revision();
            if self.requested {
                store.command(EmojiCommand::LoadLibrary(self.scope.clone()));
            }
        }
        let library = store.library(&self.scope).cloned();
        let report = store.report().cloned();
        if let Some(library) = library
            && !self
                .library
                .as_ref()
                .is_some_and(|known| Arc::ptr_eq(known, &library))
        {
            self.set_library(library);
        }
        if let Some(report) = report
            && !self
                .seen_report
                .as_ref()
                .is_some_and(|seen| Arc::ptr_eq(seen, &report))
        {
            self.seen_report = Some(report.clone());
            if self.waiting {
                self.waiting = false;
                self.reported(report);
            }
        }
        cx.notify();
    }

    fn set_library(&mut self, library: Arc<PackLibrary>) {
        let known = self
            .pack
            .as_ref()
            .is_some_and(|pack| library.packs.iter().any(|managed| managed.pack == *pack));
        self.library = Some(library);
        if !known {
            let first = self.library_packs().first().map(|pack| pack.pack.clone());
            self.show_pack(first);
            return;
        }
        let codes: FxHashSet<Arc<str>> = self
            .current()
            .map(|pack| {
                pack.entries
                    .iter()
                    .map(|entry| entry.shortcode.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.checked.retain(|code| codes.contains(code));
        if self
            .focused
            .as_ref()
            .is_some_and(|code| !codes.contains(code))
        {
            self.focused = None;
        }
        self.refilter();
    }

    fn reported(&mut self, report: Arc<EditReport>) {
        self.status = Some(summary(&report));
        match &mut self.view {
            View::Create if report.error.is_none() => {
                self.view = View::Grid;
                self.show_pack(Some(report.pack.clone()));
            }
            View::Bulk(plan) => plan.finished(report),
            _ => {}
        }
    }

    fn library_packs(&self) -> &[ManagedPack] {
        self.library
            .as_ref()
            .map_or(&[], |library| library.packs.as_slice())
    }

    fn current(&self) -> Option<&ManagedPack> {
        let pack = self.pack.as_ref()?;
        self.library_packs()
            .iter()
            .find(|managed| managed.pack == *pack)
    }

    fn targets(&self) -> Vec<&ManagedPack> {
        self.library_packs()
            .iter()
            .filter(|pack| pack.editable && Some(&pack.pack) != self.pack.as_ref())
            .collect()
    }

    fn show_pack(&mut self, pack: Option<PackRef>) {
        self.pack = pack;
        self.checked.clear();
        self.focused = None;
        self.confirm = None;
        self.renaming = false;
        self.menu = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.refilter();
    }

    fn refilter(&mut self) {
        self.labels = self.current().map_or_else(Vec::new, |pack| {
            let codes = pack.entries.iter().map(|entry| &entry.shortcode);
            codes.map(|code| one_line(code).into()).collect()
        });
        self.filter();
    }

    fn filter(&mut self) {
        let query = self.query.as_str();
        self.filtered = self
            .current()
            .map(|pack| {
                pack.entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| {
                        query.is_empty()
                            || entry.shortcode.contains(query)
                            || entry
                                .image
                                .body
                                .as_deref()
                                .is_some_and(|body| body.to_lowercase().contains(query))
                    })
                    .map(|(index, _)| index)
                    .collect()
            })
            .unwrap_or_default();
    }

    fn edit(&mut self, edits: Vec<PackEdit>, cx: &mut Context<Self>) {
        if let Some(pack) = self.pack.clone() {
            self.send(EmojiCommand::EditPack { pack, edits }, cx);
        }
    }

    fn send(&mut self, command: EmojiCommand, cx: &mut Context<Self>) {
        self.waiting = true;
        self.confirm = None;
        self.status = Some(("Saving".into(), false));
        cx.global::<EmojiStore>().command(command);
        cx.notify();
    }

    fn submit_name(&mut self, cx: &mut Context<Self>) {
        if !self.renaming {
            return;
        }
        match self.view {
            View::Create => self.create(cx),
            _ => {
                let name = self.name.read(cx).text().trim().to_string();
                self.renaming = false;
                self.edit(vec![PackEdit::Rename(name)], cx);
            }
        }
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().trim().to_string();
        let room = self
            .library
            .as_ref()
            .and_then(|library| library.rooms.get(self.create_room))
            .map(|room| room.room_id.clone());
        if let Some(room_id) = room
            && !name.is_empty()
        {
            self.renaming = false;
            self.send(
                EmojiCommand::CreatePack {
                    room_id,
                    name,
                    image: None,
                },
                cx,
            );
        }
    }

    fn start_naming(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming = true;
        self.name
            .update(cx, |input, cx| input.set_text(text, window, cx));
        let focus = self.name.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn choose_picture(&mut self, cx: &mut Context<Self>) {
        self.pick_image(
            |this, path, cx| this.edit(vec![PackEdit::SetAvatar(path)], cx),
            cx,
        );
    }

    pub fn close_layer(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.menu.take().is_some()
            || self.confirm.take().is_some()
            || std::mem::take(&mut self.renaming)
            || self.focused.take().is_some()
            || !std::mem::take(&mut self.checked).is_empty();
        if closed {
            if matches!(self.view, View::Create) {
                self.view = View::Grid;
            }
            cx.notify();
        }
        closed
    }

    fn may_add(&self) -> bool {
        matches!(self.view, View::Grid) && self.current().is_some_and(|pack| pack.editable)
    }

    fn pick_image(
        &mut self,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        files::pick_one("Choose", cx, then);
    }
}

impl Render for EmojiManager {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.requested {
            self.requested = true;
            cx.global::<EmojiStore>()
                .command(EmojiCommand::LoadLibrary(self.scope.clone()));
        }
        let frame = div()
            .id("emoji-manager")
            .h(px(HEIGHT))
            .w_full()
            .pr(px(PADDING))
            .flex()
            .bg(rgb(theme::BACKGROUND))
            .text_size(px(theme::TEXT_SIZE))
            .text_color(rgb(theme::TEXT));
        if self.library.is_none() {
            return frame
                .items_center()
                .justify_center()
                .text_color(rgb(theme::MUTED))
                .child("Loading emoji packs");
        }
        let status = match &self.view {
            View::Bulk(_) => None,
            View::Grid | View::Create => self.status.clone(),
        };
        let detail = match &self.view {
            View::Grid => self.render_pack(cx),
            View::Create => self.render_create(cx),
            View::Bulk(plan) => self.render_bulk(plan, cx),
        };
        let frame = frame.when(self.may_add(), |this| {
            this.drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::SURFACE)))
                .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    this.collect_files(paths.paths().to_vec(), cx)
                }))
        });
        frame
            .children(self.render_menu(cx))
            .child(self.render_list(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(detail)
                    .children(status.map(|(text, error)| {
                        div()
                            .flex_none()
                            .px(px(PADDING))
                            .py(px(GAP / 2.0))
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(if error {
                                theme::ERROR
                            } else {
                                theme::TEXT_SECONDARY
                            }))
                            .child(text)
                    })),
            )
    }
}

pub fn button<T: 'static>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    enabled: bool,
    cx: &Context<T>,
    handler: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let button = ui::button(id, label, kind);
    if enabled {
        button.on_click(cx.listener(move |this, _, window, cx| handler(this, window, cx)))
    } else {
        button.opacity(DISABLED_OPACITY).cursor_default()
    }
}

pub fn problem_text(problem: ShortcodeProblem, code: &str) -> SharedString {
    match problem {
        ShortcodeProblem::Empty => "Give it a shortcode.".into(),
        ShortcodeProblem::Invalid => "Use lowercase letters, digits, _, - and + only.".into(),
        ShortcodeProblem::Taken => format!(":{code}: is already in this pack.").into(),
    }
}

pub fn typed_shortcode(input: &Entity<TextInput>, cx: &App) -> String {
    input.read(cx).text().trim().trim_matches(':').to_string()
}

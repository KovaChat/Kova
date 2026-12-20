use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Entity, StyleRefinement, ViewElement, WeakEntity, Window, div,
    prelude::*,
};

use super::{ChatView, header, rail, sidebar};

type Draw = fn(&mut ChatView, &mut Context<ChatView>) -> AnyElement;

pub struct Pane {
    chat: WeakEntity<ChatView>,
    draw: Draw,
}

pub struct Panes {
    rail: Entity<Pane>,
    sidebar: Entity<Pane>,
    header: Entity<Pane>,
    side: Entity<Pane>,
}

impl Panes {
    pub fn new(cx: &mut Context<ChatView>) -> Self {
        let chat = cx.weak_entity();
        let mut pane = |draw: Draw| {
            let chat = chat.clone();
            cx.new(|_| Pane { chat, draw })
        };
        let panes = Self {
            rail: pane(|view, cx| rail::render(view, cx).into_any_element()),
            sidebar: pane(|view, cx| sidebar::render(view, cx).into_any_element()),
            header: pane(|view, cx| header::render(view, cx).into_any_element()),
            side: pane(ChatView::render_side),
        };
        cx.observe_self(|this, cx| this.panes.notify(cx)).detach();
        panes
    }

    fn notify(&self, cx: &mut App) {
        for pane in [&self.rail, &self.sidebar, &self.header, &self.side] {
            pane.update(cx, |_, cx| cx.notify());
        }
    }

    pub fn rail(&self) -> ViewElement<Entity<Pane>> {
        column(&self.rail, rail::WIDTH)
    }

    pub fn sidebar(&self) -> ViewElement<Entity<Pane>> {
        column(&self.sidebar, sidebar::WIDTH)
    }

    pub fn side(&self, width: f32) -> ViewElement<Entity<Pane>> {
        column(&self.side, width)
    }

    pub fn header(&self) -> ViewElement<Entity<Pane>> {
        self.header.clone().cached(
            StyleRefinement::default()
                .flex_none()
                .w_full()
                .h(px(header::HEIGHT)),
        )
    }
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.chat.update(cx, |chat, cx| (self.draw)(chat, cx)).ok();
        div().size_full().flex().flex_col().children(content)
    }
}

fn column(pane: &Entity<Pane>, width: f32) -> ViewElement<Entity<Pane>> {
    pane.clone()
        .cached(StyleRefinement::default().flex_none().h_full().w(px(width)))
}

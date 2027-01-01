use std::sync::Arc;

use gpui::{Context, Task};
use tokio::sync::mpsc;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

use super::{
    EXIT_LABEL, OPEN_LABEL,
    icon::{ICON_SIZE, icon},
};
use crate::{TITLE, controller::Controller};

const OPEN: &str = "open";
const EXIT: &str = "exit";
const ARGB_BYTES: usize = 4;

enum Message {
    Open,
    Exit,
}

pub struct Tray {
    attention: bool,
    icon: Option<TrayIcon>,
    _task: Task<()>,
}

impl Tray {
    pub fn new(cx: &mut Context<Controller>) -> Self {
        let (sender, mut messages) = mpsc::unbounded_channel();
        let clicks = sender.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = clicks.send(Message::Open);
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let _ = match event.id().as_ref() {
                OPEN => sender.send(Message::Open),
                EXIT => sender.send(Message::Exit),
                _ => Ok(()),
            };
        })));
        let task = cx.spawn(async move |controller, cx| {
            while let Some(message) = messages.recv().await {
                match message {
                    Message::Open => {
                        if controller.update(cx, Controller::show).is_err() {
                            return;
                        }
                    }
                    Message::Exit => cx.update(|cx| cx.quit()),
                }
            }
        });
        Self {
            attention: false,
            icon: build(),
            _task: task,
        }
    }

    pub fn set_attention(&mut self, attention: bool) {
        if std::mem::replace(&mut self.attention, attention) != attention
            && let Some(tray) = &self.icon
        {
            #[cfg(target_os = "macos")]
            let _ = tray.set_icon_templated(image(attention));
            #[cfg(not(target_os = "macos"))]
            let _ = tray.set_icon(image(attention));
        }
    }
}

fn build() -> Option<TrayIcon> {
    let menu = Menu::with_items(&[
        &MenuItem::with_id(OPEN, OPEN_LABEL, true, None),
        &MenuItem::with_id(EXIT, EXIT_LABEL, true, None),
    ])
    .ok()?;
    let builder = TrayIconBuilder::new();
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(image(false)?);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.with_icon(image(false)?);
    builder
        .with_tooltip(TITLE)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()
}

fn image(attention: bool) -> Option<Icon> {
    let mut pixels = icon(attention);
    for pixel in pixels.as_chunks_mut::<ARGB_BYTES>().0 {
        pixel.rotate_left(1);
        #[cfg(target_os = "windows")]
        on_black(pixel);
    }
    Icon::from_rgba(pixels, ICON_SIZE as u32, ICON_SIZE as u32).ok()
}

#[cfg(target_os = "windows")]
fn on_black([colors @ .., alpha]: &mut [u8; ARGB_BYTES]) {
    for color in colors {
        *color = (u16::from(*color) * u16::from(*alpha) / u16::from(u8::MAX)) as u8;
    }
    *alpha = u8::MAX;
}

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use jiff::{Timestamp, tz::TimeZone};
use kith_core::{Device, QrLoginCommand, SecurityCommand};

use crate::{chat::format_time, icons, theme};

use super::{
    controls::{Page, button, danger_button, group, note, page, row},
    prompt::Ask,
    view::{SettingsEvent, SettingsView},
};

const MAPPED_ADDRESS: &str = "::ffff:";
const GAP: f32 = 12.0;
const ROW_PADDING: f32 = 9.0;
const MINUTE_MS: u64 = 60 * 1000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;
const WEEK_MS: u64 = 7 * DAY_MS;
const DATE_FORMAT: &str = "%-d %B %Y";

pub struct Session {
    pub(super) device: Device,
    title: SharedString,
    detail: SharedString,
}

impl Session {
    fn new(device: Device, zone: &TimeZone, now_ms: u64) -> Self {
        let seen = match device.last_seen_ms {
            Some(seen) => format!("last seen {}", relative_time(seen, now_ms, zone)),
            None => "never seen online".into(),
        };
        let title = if device.current {
            format!("{} (this device)", device.name)
        } else {
            device.name.to_string()
        };
        Self {
            detail: match &device.last_seen_ip {
                Some(address) => {
                    let address = address.strip_prefix(MAPPED_ADDRESS).unwrap_or(address);
                    format!("{seen} from {address}, {}", device.id)
                }
                None => format!("{seen}, {}", device.id),
            }
            .into(),
            title: title.into(),
            device,
        }
    }
}

pub fn relative_time(then_ms: u64, now_ms: u64, zone: &TimeZone) -> String {
    let elapsed = now_ms.saturating_sub(then_ms);
    match elapsed {
        elapsed if elapsed < MINUTE_MS => "just now".into(),
        elapsed if elapsed < HOUR_MS => plural(elapsed / MINUTE_MS, "minute"),
        elapsed if elapsed < DAY_MS => plural(elapsed / HOUR_MS, "hour"),
        elapsed if elapsed < 2 * DAY_MS => "yesterday".into(),
        elapsed if elapsed < WEEK_MS => plural(elapsed / DAY_MS, "day"),
        _ => format!("on {}", format_time(then_ms, DATE_FORMAT, zone)),
    }
}

fn plural(count: u64, unit: &str) -> String {
    if count == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{count} {unit}s ago")
    }
}

impl SettingsView {
    pub fn set_devices(&mut self, devices: Vec<Device>, cx: &mut Context<Self>) {
        let zone = TimeZone::system();
        let now = u64::try_from(Timestamp::now().as_millisecond()).unwrap_or_default();
        self.sessions = Some(
            devices
                .into_iter()
                .map(|device| Session::new(device, &zone, now))
                .collect(),
        );
        cx.notify();
    }

    pub(super) fn render_sessions_page(&self, cx: &mut Context<Self>) -> Page {
        let another: Vec<AnyElement> = self
            .qr_login_offered
            .then(|| render_qr_login(cx))
            .into_iter()
            .chain(self.render_login_code(cx))
            .collect();
        page(
            "Sessions",
            "The devices and apps where you are logged in. Log out the ones you don't know.",
            [
                (!another.is_empty()).then(|| group("Another device", another)),
                Some(group("Logged in", self.render_sessions(cx))),
            ]
            .into_iter()
            .flatten()
            .collect(),
        )
    }

    fn render_sessions(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(sessions) = &self.sessions else {
            return vec![note("Loading your sessions")];
        };
        if sessions.is_empty() {
            return vec![note("No sessions found.")];
        }
        sessions
            .iter()
            .enumerate()
            .map(|(index, session)| {
                let device = &session.device;
                let (verify_id, sign_out_id) = (device.id.clone(), device.id.clone());
                let name = SharedString::from(device.name.clone());
                let (rename_id, renamed) = (device.id.clone(), device.id.clone());
                let rename_name = name.clone();
                let controls = div()
                    .flex()
                    .flex_none()
                    .gap(px(ROW_PADDING / 2.0))
                    .child(button(
                        ("rename-session", index),
                        "Rename",
                        false,
                        Box::new(move |this, _, window, cx| {
                            let ask = Ask::RenameSession {
                                id: rename_id.clone(),
                                name: rename_name.clone(),
                            };
                            this.ask(ask, window, cx)
                        }),
                        cx,
                    ))
                    .when(!device.current && !device.verified, |this| {
                        this.child(button(
                            ("verify-session", index),
                            "Verify",
                            false,
                            Box::new(move |this, _, _, cx| {
                                this.client.security(SecurityCommand::VerifyOwnDevice(Some(
                                    verify_id.clone(),
                                )));
                                cx.emit(SettingsEvent::Close);
                            }),
                            cx,
                        ))
                    })
                    .when(!device.current, |this| {
                        this.child(danger_button(
                            ("sign-out", index),
                            "Log out",
                            Box::new(move |this, _, window, cx| {
                                this.ask(
                                    Ask::SignOutSession {
                                        id: sign_out_id.clone(),
                                        name: name.clone(),
                                    },
                                    window,
                                    cx,
                                )
                            }),
                            cx,
                        ))
                    });
                let (icon, color, state) = if device.verified {
                    (icons::SHIELD_CHECK, theme::TEXT_SECONDARY, "Verified")
                } else {
                    (icons::SHIELD_ALERT, theme::ERROR, "Not verified")
                };
                let row = div()
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .py(px(ROW_PADDING))
                    .child(div().flex_none().text_color(rgb(color)).child(icon))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_color(rgb(theme::TEXT))
                                    .child(session.title.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(ROW_PADDING / 2.0))
                                    .text_size(px(theme::SMALL_TEXT_SIZE))
                                    .child(div().flex_none().text_color(rgb(color)).child(state))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(rgb(theme::MUTED))
                                            .child(session.detail.clone()),
                                    ),
                            ),
                    )
                    .child(controls);
                div()
                    .flex()
                    .flex_col()
                    .child(row)
                    .children(self.render_prompt_for(
                        |ask| matches!(ask, Ask::RenameSession { id, .. } if *id == renamed),
                        cx,
                    ))
                    .into_any_element()
            })
            .collect()
    }
}

fn render_qr_login(cx: &mut Context<SettingsView>) -> AnyElement {
    row(
        "Log in with a QR code",
        "Scan it with Kith or Element X on a new device. It is logged in and verified in one go.",
        button(
            "show-login-code",
            "Show the code",
            false,
            Box::new(|this, _, _, _| this.client.qr_login(QrLoginCommand::ShowCode)),
            cx,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_seen_reads_as_relative_time() {
        let zone = TimeZone::UTC;
        let now = 1_000 * DAY_MS;
        assert_eq!(relative_time(now - 5_000, now, &zone), "just now");
        assert_eq!(relative_time(now - MINUTE_MS, now, &zone), "1 minute ago");
        assert_eq!(relative_time(now - 3 * HOUR_MS, now, &zone), "3 hours ago");
        assert_eq!(
            relative_time(now - DAY_MS - HOUR_MS, now, &zone),
            "yesterday"
        );
        assert_eq!(relative_time(now - 3 * DAY_MS, now, &zone), "3 days ago");
        assert!(relative_time(now - 30 * DAY_MS, now, &zone).starts_with("on "));
        assert_eq!(relative_time(now + MINUTE_MS, now, &zone), "just now");
    }
}

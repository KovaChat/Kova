use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, prelude::*};
use kith_core::{MembershipChange, PolicyCommand, PolicyKind, PolicyList, PolicyRule};

use crate::{
    block_lists,
    chat::change_for,
    input::{Submitted, TextInput},
    ui::choice,
};

use super::{
    controls::{Page, button, danger_button, group, note, page, row},
    pages::FIELD_WIDTH,
    view::SettingsView,
};

const GAP: f32 = 8.0;
const SHOWN_RULES: usize = 100;
const FILTER_FROM: usize = 12;
const KINDS: [(PolicyKind, &str); 3] = [
    (PolicyKind::User, "Person"),
    (PolicyKind::Room, "Room"),
    (PolicyKind::Homeserver, "Homeserver"),
];
const SUGGESTED: &str = "#community-moderation-effort-bl:neko.dev";
const PURPOSE: &str = "Shared lists of people, rooms and homeservers. Messages and invites of blocked people are hidden.";

type Submit = fn(&mut SettingsView, &mut Window, &mut Context<SettingsView>);

pub struct BlockListFields {
    name: Entity<TextInput>,
    address: Entity<TextInput>,
    entity: Entity<TextInput>,
    reason: Entity<TextInput>,
    filter: Entity<TextInput>,
    kind: PolicyKind,
    open: Option<Arc<str>>,
    following: Option<Arc<str>>,
}

impl BlockListFields {
    pub fn new(window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let filter = cx.new(|cx| TextInput::new("Filter the rules", false, cx));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let mut submitting = |placeholder, submit: Submit| {
            let input = cx.new(|cx| TextInput::new(placeholder, false, cx));
            cx.subscribe_in(&input, window, move |this, _, _: &Submitted, window, cx| {
                submit(this, window, cx)
            })
            .detach();
            input
        };
        Self {
            name: submitting("Name of the list", SettingsView::create_list),
            address: submitting("#list:example.org", SettingsView::follow_list),
            entity: submitting("@name:example.org", SettingsView::add_rule),
            reason: submitting("Reason", SettingsView::add_rule),
            filter,
            kind: PolicyKind::User,
            open: None,
            following: None,
        }
    }
}

impl SettingsView {
    pub fn takes_joined_list(&mut self, address: &str, room_id: &Arc<str>) -> bool {
        if self.block_lists.following.as_deref() != Some(address) {
            return false;
        }
        self.block_lists.following = None;
        self.client
            .policy(PolicyCommand::Subscribe(room_id.clone()));
        true
    }

    pub(super) fn render_block_lists(&self, cx: &mut Context<Self>) -> Page {
        let policies = block_lists::policies(cx);
        let open = policies
            .lists
            .iter()
            .find(|list| Some(&list.room_id) == self.block_lists.open.as_ref());
        let groups = match open {
            Some(list) => self.render_list(list, &policies.rules, cx),
            None => vec![
                self.render_lists(&policies.lists, &policies.rules, cx),
                self.render_add_list(cx),
            ],
        };
        page("Block lists", PURPOSE, groups)
    }

    fn render_lists(
        &self,
        lists: &[PolicyList],
        rules: &[PolicyRule],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if lists.is_empty() {
            return group(
                "Suggested",
                vec![row(
                    "Community Moderation Effort",
                    format!("A list that many communities share, at {SUGGESTED}."),
                    button(
                        "follow-suggested",
                        "Follow",
                        true,
                        Box::new(|this, _, _, cx| this.follow_address(SUGGESTED, cx)),
                        cx,
                    ),
                )],
            );
        }
        group(
            "Your lists",
            lists
                .iter()
                .enumerate()
                .map(|(index, list)| {
                    let count = rules
                        .iter()
                        .filter(|rule| rule.list_id == list.room_id)
                        .count();
                    let (open, leave) = (list.room_id.clone(), list.room_id.clone());
                    row(
                        SharedString::from(list.name.clone()),
                        rule_count(count),
                        controls(vec![
                            button(
                                ("open-list", index),
                                if list.can_edit { "Edit" } else { "Show" },
                                false,
                                Box::new(move |this, _, _, cx| {
                                    this.block_lists.open = Some(open.clone());
                                    cx.notify();
                                }),
                                cx,
                            ),
                            danger_button(
                                ("leave-list", index),
                                "Stop using",
                                Box::new(move |this, _, _, _| {
                                    this.client
                                        .policy(PolicyCommand::Unsubscribe(leave.clone()))
                                }),
                                cx,
                            ),
                        ]),
                    )
                })
                .collect(),
        )
    }

    fn render_add_list(&self, cx: &mut Context<Self>) -> AnyElement {
        group(
            "Add a list",
            vec![
                row(
                    "Follow a list",
                    "Joins the room of the list, so its rules stay up to date.",
                    controls(vec![
                        field(&self.block_lists.address),
                        button(
                            "follow-list",
                            "Follow",
                            false,
                            Box::new(|this, _, window, cx| this.follow_list(window, cx)),
                            cx,
                        ),
                    ]),
                ),
                row(
                    "Make your own",
                    "Only you can change it, until you invite others to its room.",
                    controls(vec![
                        field(&self.block_lists.name),
                        button(
                            "create-list",
                            "Create",
                            false,
                            Box::new(|this, _, window, cx| this.create_list(window, cx)),
                            cx,
                        ),
                    ]),
                ),
            ],
        )
    }

    fn create_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = take(&self.block_lists.name, window, cx);
        if !name.is_empty() {
            self.client.policy(PolicyCommand::Create { name });
        }
    }

    fn add_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(list_id) = self.block_lists.open.clone() else {
            return;
        };
        let entity = take(&self.block_lists.entity, window, cx);
        if !entity.is_empty() {
            self.client.policy(PolicyCommand::AddRule {
                list_id,
                kind: self.block_lists.kind,
                entity,
                reason: take(&self.block_lists.reason, window, cx),
            });
        }
    }

    fn follow_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = take(&self.block_lists.address, window, cx);
        self.follow_address(&address, cx);
    }

    fn follow_address(&mut self, address: &str, cx: &mut Context<Self>) {
        match change_for(address) {
            Some(MembershipChange::JoinAddress(address)) => {
                self.block_lists.following = Some(address.as_str().into());
                self.status = None;
                self.client
                    .change_membership(MembershipChange::JoinAddress(address));
            }
            _ => self.status = Some("Enter the address of a list, like #list:example.org.".into()),
        }
        cx.notify();
    }

    fn render_list(
        &self,
        list: &PolicyList,
        rules: &[PolicyRule],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let filter = self
            .block_lists
            .filter
            .read(cx)
            .text()
            .trim()
            .to_lowercase();
        let own: Vec<&PolicyRule> = rules
            .iter()
            .filter(|rule| rule.list_id == list.room_id)
            .collect();
        let total = own.len();
        let matching: Vec<&PolicyRule> = own
            .into_iter()
            .filter(|rule| filter.is_empty() || rule.entity.to_lowercase().contains(&filter))
            .collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        if total > FILTER_FROM {
            rows.push(
                div()
                    .child(self.block_lists.filter.clone())
                    .into_any_element(),
            );
        }
        rows.extend(
            matching
                .iter()
                .take(SHOWN_RULES)
                .enumerate()
                .map(|(index, rule)| render_rule(index, rule, list.can_edit, cx)),
        );
        if matching.is_empty() {
            rows.push(note(if total == 0 {
                "This list has no rules yet."
            } else {
                "No rule matches."
            }));
        } else if matching.len() > SHOWN_RULES {
            rows.push(note(format!(
                "Showing {SHOWN_RULES} of {}. Type to find the others.",
                matching.len()
            )));
        }
        let mut groups = vec![group(
            "List",
            vec![row(
                SharedString::from(list.name.clone()),
                rule_count(total),
                button(
                    "close-list",
                    "All lists",
                    false,
                    Box::new(|this, _, _, cx| {
                        this.block_lists.open = None;
                        cx.notify();
                    }),
                    cx,
                ),
            )],
        )];
        if list.can_edit {
            groups.push(self.render_add_rule(cx));
        }
        groups.push(group("Rules", rows));
        groups
    }

    fn render_add_rule(&self, cx: &mut Context<Self>) -> AnyElement {
        let kinds = controls(
            KINDS
                .map(|(kind, label)| {
                    choice(label, label, self.block_lists.kind == kind)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.block_lists.kind = kind;
                            let example = match kind {
                                PolicyKind::User => "@name:example.org",
                                PolicyKind::Room => "!room:example.org",
                                PolicyKind::Homeserver => "example.org",
                            };
                            this.block_lists
                                .entity
                                .update(cx, |input, cx| input.set_placeholder(example, cx));
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .into(),
        );
        group(
            "Add a rule",
            vec![
                row(
                    "What to block",
                    "Use * for any text, like *.example.org.",
                    kinds,
                ),
                controls(vec![
                    field(&self.block_lists.entity),
                    field(&self.block_lists.reason),
                    button(
                        "add-rule",
                        "Add",
                        true,
                        Box::new(|this, _, window, cx| this.add_rule(window, cx)),
                        cx,
                    ),
                ]),
            ],
        )
    }
}

fn render_rule(
    index: usize,
    rule: &PolicyRule,
    can_edit: bool,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let kind = KINDS
        .iter()
        .find(|(kind, _)| *kind == rule.kind)
        .map_or("", |(_, label)| label);
    let description = match rule.reason.as_deref().filter(|reason| !reason.is_empty()) {
        Some(reason) => format!("{kind}, {reason}"),
        None => kind.to_owned(),
    };
    let control = if can_edit {
        let rule = rule.clone();
        button(
            ("remove-rule", index),
            "Remove",
            false,
            Box::new(move |this, _, _, _| {
                this.client.policy(PolicyCommand::RemoveRule(rule.clone()))
            }),
            cx,
        )
    } else {
        div().into_any_element()
    };
    row(
        SharedString::from(rule.entity.clone()),
        description,
        control,
    )
}

fn rule_count(count: usize) -> String {
    match count {
        0 => "No rules".into(),
        1 => "1 rule".into(),
        count => format!("{count} rules"),
    }
}

fn field(input: &Entity<TextInput>) -> AnyElement {
    div()
        .w(px(FIELD_WIDTH))
        .child(input.clone())
        .into_any_element()
}

fn controls(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .children(children)
        .into_any_element()
}

fn take(input: &Entity<TextInput>, window: &Window, cx: &mut Context<SettingsView>) -> String {
    let text = input.read(cx).text().trim().to_owned();
    input.update(cx, |input, cx| input.clear(window, cx));
    text
}

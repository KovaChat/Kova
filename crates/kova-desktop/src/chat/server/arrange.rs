use std::sync::Arc;

use kova_core::{Channel, ChannelKind, Place};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landing {
    At(Arc<str>),
    Into(Arc<str>),
}

impl Landing {
    pub fn target(&self) -> &Arc<str> {
        match self {
            Self::At(target) | Self::Into(target) => target,
        }
    }

    pub fn place(&self) -> Place {
        match self {
            Self::At(target) => Place::At(target.clone()),
            Self::Into(target) => Place::Into(target.clone()),
        }
    }
}

pub fn inside<'a>(channels: &'a [Channel], category: &'a str) -> FxHashSet<&'a str> {
    let mut inside = FxHashSet::from_iter([category]);
    for channel in channels {
        if inside.contains(&*channel.parent) {
            inside.insert(&channel.id);
        }
    }
    inside
}

pub fn moved(channels: &[Channel], id: &str, landing: &Landing) -> Option<Vec<Channel>> {
    let find = |id: &str| channels.iter().find(|channel| &*channel.id == id);
    let channel = find(id)?;
    let target = find(landing.target())?;
    let (parent, before) = match landing {
        Landing::At(_) => (&target.parent, Some(target)),
        Landing::Into(_) => (&target.id, None),
    };
    let stays = *parent == channel.parent;
    if target.id == channel.id
        || inside(channels, id).contains(&**parent)
        || stays && before.is_none_or(|before| before.kind != channel.kind)
    {
        return None;
    }
    let mut families: FxHashMap<&str, Vec<&Channel>> = FxHashMap::default();
    for channel in channels {
        families.entry(&channel.parent).or_default().push(channel);
    }
    let position = |family: &[&Channel], id: &str| family.iter().position(|one| &*one.id == id);
    let root = families
        .keys()
        .copied()
        .find(|parent| find(parent).is_none())?;
    let to = before
        .filter(|before| before.kind == channel.kind)
        .and_then(|before| position(families.get(&**parent)?, &before.id));
    let old = families.get_mut(&*channel.parent)?;
    old.remove(position(old, id)?);
    let placed = Channel {
        parent: parent.clone(),
        ..channel.clone()
    };
    let family = families.entry(parent).or_default();
    family.insert(to.unwrap_or(family.len()), &placed);
    let mut arranged = Vec::with_capacity(channels.len());
    arrange(root, channel_depth(channels), &families, &mut arranged);
    Some(arranged)
}

fn channel_depth(channels: &[Channel]) -> u8 {
    channels
        .iter()
        .map(|channel| channel.depth)
        .min()
        .unwrap_or(0)
}

fn arrange(
    parent: &str,
    depth: u8,
    families: &FxHashMap<&str, Vec<&Channel>>,
    arranged: &mut Vec<Channel>,
) {
    let family = families.get(parent).map_or(&[][..], Vec::as_slice);
    for kind in [ChannelKind::Room, ChannelKind::Category] {
        for channel in family.iter().filter(|channel| channel.kind == kind) {
            arranged.push(Channel {
                depth,
                ..(*channel).clone()
            });
            if kind == ChannelKind::Category {
                arrange(&channel.id, depth.saturating_add(1), families, arranged);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels() -> Vec<Channel> {
        let channel = |id: &str, kind, parent: &str, depth| Channel {
            id: id.into(),
            name: id.into(),
            kind,
            is_voice: false,
            parent: parent.into(),
            depth,
        };
        use ChannelKind::{Category, Room};
        vec![
            channel("a", Room, "space", 0),
            channel("b", Room, "space", 0),
            channel("c", Room, "space", 0),
            channel("work", Category, "space", 0),
            channel("d", Room, "work", 1),
            channel("e", Room, "work", 1),
            channel("deep", Category, "work", 1),
            channel("f", Room, "deep", 2),
            channel("home", Category, "space", 0),
            channel("g", Room, "home", 1),
        ]
    }

    fn after(id: &str, landing: Landing) -> Option<String> {
        let moved = moved(&channels(), id, &landing)?;
        Some(
            moved
                .iter()
                .map(|channel| format!("{}{}", channel.id, channel.depth))
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    #[test]
    fn a_channel_takes_the_place_of_its_target() {
        let at = |target: &str| Landing::At(target.into());
        let into = |target: &str| Landing::Into(target.into());
        let rest = "work0 d1 e1 deep1 f2 home0 g1";
        assert_eq!(after("a", at("b")), Some(format!("b0 a0 c0 {rest}")));
        assert_eq!(after("a", at("c")), Some(format!("b0 c0 a0 {rest}")));
        assert_eq!(after("c", at("a")), Some(format!("c0 a0 b0 {rest}")));
        let mixed = "b0 c0 work0 d1 a1 e1 deep1 f2 home0 g1";
        assert_eq!(after("a", at("e")).as_deref(), Some(mixed));
        let last = "b0 c0 work0 d1 e1 a1 deep1 f2 home0 g1";
        assert_eq!(after("a", into("work")).as_deref(), Some(last));
        let swapped = "a0 b0 c0 home0 g1 work0 d1 e1 deep1 f2";
        assert_eq!(after("work", at("home")).as_deref(), Some(swapped));
        let nested = "a0 b0 c0 work0 d1 e1 deep1 f2 home1 g2";
        assert_eq!(after("home", into("work")).as_deref(), Some(nested));
    }

    #[test]
    fn a_move_that_changes_nothing_has_no_result() {
        for (id, landing) in [
            ("a", Landing::At("a".into())),
            ("d", Landing::Into("work".into())),
            ("work", Landing::Into("deep".into())),
            ("work", Landing::At("f".into())),
            ("a", Landing::At("work".into())),
            ("a", Landing::At("gone".into())),
        ] {
            assert_eq!(after(id, landing.clone()), None, "{id} {landing:?}");
        }
    }
}

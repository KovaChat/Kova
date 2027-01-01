use kova_platform::clock::Instant;
use std::iter;

use livekit::prelude::{ParticipantIdentity, RemoteParticipant, TrackSource};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::{
    Event,
    calls::{
        deafened,
        legacy::Legacy,
        members::{
            announced, live_member, members_by_identity, memberships_of, next_expiry, other_member,
        },
        membership::{Announced, Membership},
        state::{LiveMember, LiveParticipant, Media, MediaEncryption, participants},
    },
};

use super::{KEY_RETRIES, Live, Timer};

pub(super) struct Remote {
    pub identity: String,
    pub tracks: Vec<(TrackSource, bool)>,
    pub deafened: bool,
}

fn tracks(participant: &RemoteParticipant) -> impl Iterator<Item = (TrackSource, bool)> {
    participant
        .track_publications()
        .into_values()
        .map(|publication| (publication.source(), publication.is_muted()))
}

impl Live {
    pub(super) async fn announce_again(&self) {
        if let Err(error) = self.joined.announcement.join().await {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    pub(super) async fn refresh_members(&mut self) {
        let leave = self.joined.announcement.latest_leave().await;
        let removed = leave.is_some() && leave != self.known_leave;
        self.known_leave = leave;
        if removed {
            self.announce_again().await;
        }
        let announced = announced(&self.joined.room).await;
        self.follow_servers(&announced);
        self.follow_expiry(&announced);
        let memberships = memberships_of(&announced);
        if memberships == self.memberships {
            return;
        }
        let listed = |memberships: &[Membership]| {
            memberships
                .iter()
                .any(|member| self.joined.announcement.is_own(member))
        };
        if !removed && listed(&self.memberships) && !listed(&memberships) {
            self.announce_again().await;
        }
        self.members = members_by_identity(&self.joined.room, &memberships).await;
        self.apply_volumes();
        self.memberships = memberships;
        self.key_retries = KEY_RETRIES;
        self.distribute_keys().await;
        self.follow_move().await;
        self.emit();
    }

    fn follow_expiry(&mut self, announced: &[Announced]) {
        let Some(left) = next_expiry(announced) else {
            return;
        };
        let expiry = Instant::now() + left;
        if self.next_expiry.is_none_or(|next| expiry < next) {
            self.next_expiry = Some(expiry);
            self.schedule(left, Timer::MemberExpired);
        }
    }

    pub(super) fn schedule_refresh(&self) {
        self.schedule(
            self.joined.announcement.refresh_after(),
            Timer::RefreshMembership,
        );
    }

    pub(super) async fn tell_deafened(&self, receivers: Vec<ParticipantIdentity>) {
        let _ = self
            .joined
            .livekit
            .local_participant()
            .publish_data(deafened::message(self.state.deafened, receivers))
            .await;
    }

    pub(super) fn is_alone(&self) -> bool {
        self.memberships
            .iter()
            .all(|member| self.joined.announcement.is_own(member))
    }

    pub(super) async fn ring(&self, legacy: &Legacy) -> UnboundedReceiver<()> {
        if self.is_alone() {
            legacy
                .ring_room(&self.joined.room, &self.joined.membership)
                .await
        } else {
            mpsc::unbounded_channel().1
        }
    }

    pub(super) async fn declined(&self) {
        let room = &self.joined.room;
        if let Some(user_id) = other_member(room).await {
            let LiveMember { user_id, name, .. } = live_member(room, &user_id).await;
            let _ = self.events.send(Event::CallDeclined { user_id, name });
        }
    }

    // Who speaks on one call server and listens on another is connected to both.
    pub(super) fn remotes(&self) -> Vec<Remote> {
        let mut remotes: Vec<Remote> = Vec::new();
        for participant in self
            .rooms()
            .flat_map(|livekit| livekit.remote_participants().into_values())
        {
            let identity = self.known(&participant.identity());
            let deafened = self.deafened.contains(participant.identity().as_str());
            match remotes
                .iter_mut()
                .find(|remote| remote.identity == identity)
            {
                Some(remote) => {
                    remote.tracks.extend(tracks(&participant));
                    remote.deafened |= deafened;
                }
                None => remotes.push(Remote {
                    identity,
                    tracks: tracks(&participant).collect(),
                    deafened,
                }),
            }
        }
        remotes
    }

    pub(crate) fn emit(&mut self) {
        self.copy_moved_sound();
        let encryption = self.joined.encryption.as_ref();
        let waiting = if encryption.is_some() {
            MediaEncryption::Waiting
        } else {
            MediaEncryption::Off
        };
        let local = self.own.clone();
        let remote: Vec<(String, Media, bool)> = self
            .remotes()
            .into_iter()
            .map(|remote| {
                let media = Media::of(remote.tracks.into_iter());
                (remote.identity, media, remote.deafened)
            })
            .collect();
        self.watched.retain(|device| {
            remote
                .iter()
                .any(|(identity, media, _)| identity == device && media.screen_share)
        });
        let own = LiveParticipant {
            identity: local.as_str(),
            media: Media {
                muted: self.state.muted || self.state.deafened,
                camera: self.state.camera,
                screen_share: self.state.screen_share.is_some(),
            },
            deafened: self.state.deafened,
            encryption: self.encryption_state(local.as_str(), MediaEncryption::Working),
            key_index: encryption.map(|encryption| encryption.own_index()),
            own: true,
            sound: self.sounding.get(local.as_str()).cloned(),
        };
        let live = iter::once(own).chain(remote.iter().map(|(identity, media, deafened)| {
            LiveParticipant {
                identity: identity.as_str(),
                media: *media,
                deafened: *deafened,
                encryption: self.encryption_state(identity.as_str(), waiting),
                key_index: encryption
                    .and_then(|encryption| encryption.received_index(identity.as_str())),
                own: false,
                sound: self.sounding.get(identity.as_str()).cloned(),
            }
        }));
        let speaking = self
            .speaking
            .iter()
            .chain(self.listening.speaking())
            .cloned()
            .collect();
        let participants = participants(live, &self.members, &speaking, &self.unknown_name);
        self.state.participants = participants;
        self.state.key_index = encryption.map(|encryption| encryption.own_index());
        self.state.videos = self
            .camera
            .iter()
            .map(|camera| camera.preview.feed.clone())
            .chain(
                self.screen
                    .iter()
                    .map(|sharing| sharing.preview.feed.clone()),
            )
            .chain(
                self.videos
                    .iter()
                    .filter(|video| self.is_watched(video))
                    .map(|video| video.shown.feed.clone()),
            )
            .collect();
        if self.sent.as_ref() != Some(&self.state) {
            self.sent = Some(self.state.clone());
            let _ = self.events.send(Event::Call(self.sent.clone()));
        }
    }
}

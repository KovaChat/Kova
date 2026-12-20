use livekit::{DataPacket, RoomEvent, prelude::ParticipantIdentity};
use rustc_hash::FxHashSet;

const TOPIC: &str = "dev.kova.deafened";
const DEAFENED: &[u8] = b"1";
const HEARING: &[u8] = b"0";

#[derive(Default)]
pub struct Deafened(FxHashSet<String>);

impl Deafened {
    pub fn contains(&self, identity: &str) -> bool {
        self.0.contains(identity)
    }

    pub fn follow(&mut self, event: &RoomEvent) {
        match event {
            RoomEvent::DataReceived {
                payload,
                topic: Some(topic),
                participant: Some(participant),
                ..
            } if topic == TOPIC => self.set(participant.identity().0, payload),
            RoomEvent::ParticipantDisconnected(participant) => {
                self.0.remove(participant.identity().as_str());
            }
            _ => {}
        }
    }

    fn set(&mut self, identity: String, payload: &[u8]) {
        if payload == DEAFENED {
            self.0.insert(identity);
        } else {
            self.0.remove(&identity);
        }
    }
}

pub fn message(deafened: bool, receivers: Vec<ParticipantIdentity>) -> DataPacket {
    DataPacket {
        payload: if deafened { DEAFENED } else { HEARING }.to_vec(),
        topic: Some(TOPIC.to_owned()),
        reliable: true,
        destination_identities: receivers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_message_of_a_participant_counts() {
        let mut known = Deafened::default();
        known.set("bob".into(), &message(true, Vec::new()).payload);
        assert!(known.contains("bob"));
        known.set("bob".into(), &message(false, Vec::new()).payload);
        assert!(!known.contains("bob"));
    }
}

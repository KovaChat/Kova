import {
  BaseKeyProvider,
  CryptorErrorReason,
  KeyProviderEvent,
  Room,
  RoomEvent,
  createKeyMaterialFromBuffer,
  setLogLevel,
} from "livekit-client";
import { held, hold } from "./objects.js";

setLogLevel("error");

const LOOK_AGAIN = 1000;
const WORKER = "livekit-client.e2ee.worker.mjs";

// Keys arrive one after the other, and a new one is only used when the app says so.
class Keys extends BaseKeyProvider {
  #known = new Map();
  #waiting = Promise.resolve();

  set(identity, index, bytes) {
    this.#then(async () => {
      const key = await createKeyMaterialFromBuffer(bytes.buffer);
      this.#known.set(`${identity}-${index}`, key);
      this.#send(key, identity, index, false);
    });
  }

  use(identity, index) {
    this.#then(() => {
      const key = this.#known.get(`${identity}-${index}`);
      if (key) this.#send(key, identity, index, true);
    });
  }

  #send(key, participantIdentity, keyIndex, used) {
    const info = { key, participantIdentity, keyIndex };
    this.keyInfoMap.set(`${participantIdentity}-${keyIndex}`, info);
    if (used) this.latestManuallySetKeyIndex = keyIndex;
    this.emit(KeyProviderEvent.SetKey, info, used);
  }

  #then(work) {
    this.#waiting = this.#waiting.then(work).catch((error) => console.error("call key", error));
  }
}

export const createKeys = (keyringSize, ratchetWindowSize, failureTolerance) =>
  hold(new Keys({ keyringSize, ratchetWindowSize, failureTolerance, sharedKey: false }));

export const setKey = (keys, identity, index, key) => held(keys).set(identity, index, key.slice());

export const useKey = (keys, identity, index) => held(keys).use(identity, index);

const described = (publication) => ({
  sid: publication.trackSid,
  kind: publication.kind,
  source: publication.source,
  simulcasted: publication.simulcasted ?? false,
});

async function progress({ trackPublications }) {
  const reports = await Promise.all(
    [...trackPublications.values()].map(({ track }) => track?.getRTCStatsReport()),
  );
  return reports
    .flatMap((report) => [...(report?.values() ?? [])])
    .filter(({ type }) => type === "inbound-rtp")
    .map((stats) => ({
      id: stats.id,
      received: stats.packetsReceived ?? 0,
      decoded:
        stats.framesDecoded ?? (stats.totalSamplesReceived ?? 0) - (stats.concealedSamples ?? 0),
    }));
}

// The worker never says that an error is over, and grows silent about one that lasts. So until
// everything that arrives is decoded again, this looks once a second.
function whenDecoded(participant, over) {
  let before;
  const timer = setInterval(async () => {
    const now = await progress(participant).catch(() => []);
    const arriving = now.flatMap((track) => {
      const last = before?.find(({ id }) => id === track.id);
      return last && track.received > last.received ? [track.decoded > last.decoded] : [];
    });
    before = now;
    if (arriving.length === 0 || arriving.includes(false)) return;
    stop();
    over();
  }, LOOK_AGAIN);
  const stop = () => clearInterval(timer);
  return stop;
}

export async function connectRoom(url, token, dynacast, keys, listener) {
  const worker = keys && new Worker(new URL(WORKER, document.baseURI), { type: "module" });
  const room = new Room({
    dynacast,
    adaptiveStream: false,
    encryption: keys && { keyProvider: held(keys), worker },
    disconnectOnPageLeave: true,
  });
  const tell = (type, more, payload) => listener(JSON.stringify({ type, ...more }), payload);
  const about = (type) => (participant) => tell(type, { identity: participant.identity });
  const changed = (type) => (_, participant) => tell(type, { identity: participant.identity });
  let connected = false;
  const published = new Set();
  const failing = new Map();

  room
    .on(RoomEvent.ParticipantConnected, about("joined"))
    .on(RoomEvent.ParticipantActive, about("active"))
    .on(RoomEvent.ParticipantDisconnected, about("left"))
    .on(RoomEvent.TrackPublished, changed("published"))
    .on(RoomEvent.TrackUnpublished, changed("unpublished"))
    .on(RoomEvent.TrackMuted, changed("muted"))
    .on(RoomEvent.TrackUnmuted, changed("unmuted"))
    .on(RoomEvent.ActiveSpeakersChanged, (speakers) =>
      tell("speakers", { identities: speakers.map((speaker) => speaker.identity) }),
    )
    .on(RoomEvent.LocalTrackPublished, (publication) => {
      const again = published.has(publication.source);
      published.add(publication.source);
      tell(again ? "localRepublished" : "localPublished", { publication: described(publication) });
    })
    .on(RoomEvent.TrackSubscribed, (track, publication, participant) => {
      tell("subscribed", {
        identity: participant.identity,
        publication: described(publication),
        track: hold({ track: track.mediaStreamTrack }),
      });
    })
    .on(RoomEvent.TrackUnsubscribed, (track, publication, participant) =>
      tell("unsubscribed", {
        identity: participant.identity,
        publication: described(publication),
        track: hold({ track: track.mediaStreamTrack }),
      }),
    )
    .on(RoomEvent.DataReceived, (payload, participant, _, topic) =>
      tell("data", { identity: participant?.identity, topic }, payload),
    )
    .on(RoomEvent.ParticipantEncryptionStatusChanged, (encrypted, participant) => {
      if (keys && participant)
        tell("encryption", {
          identity: participant.identity,
          state: encrypted ? "ok" : "missingKey",
        });
    })
    .on(RoomEvent.EncryptionError, (error, participant) => {
      if (!participant) return;
      const { identity } = participant;
      const missing = error.reason === CryptorErrorReason.MissingKey;
      tell("encryption", { identity, state: missing ? "missingKey" : "decryptionFailed" });
      failing.get(identity)?.();
      const over = () => tell("encryption", { identity, state: "ok" });
      failing.set(identity, whenDecoded(participant, over));
    })
    .on(RoomEvent.Reconnecting, () => tell("reconnecting"))
    .on(RoomEvent.SignalReconnecting, () => tell("reconnecting"))
    .on(RoomEvent.Reconnected, () => tell("reconnected"))
    .on(RoomEvent.Disconnected, () => {
      worker?.terminate();
      for (const stop of failing.values()) stop();
      if (connected) tell("disconnected");
    });
  try {
    if (keys) await room.setE2EEEnabled(true);
    await room.connect(url, token);
  } catch (error) {
    worker?.terminate();
    throw error;
  }
  connected = true;
  tell("connected");
  return hold({ room, sent: new Map(), released: () => room.disconnect() });
}

const participant = (id, identity) => {
  const { room } = held(id);
  return room.localParticipant.identity === identity
    ? room.localParticipant
    : room.remoteParticipants.get(identity);
};

const publication = (id, identity, sid) =>
  participant(id, identity)?.trackPublications.get(sid);

export async function closeRoom(id) {
  await held(id).room.disconnect();
}

export const localIdentity = (id) => held(id).room.localParticipant.identity;

export const canPublishData = (id) => held(id).room.localParticipant.permissions?.canPublishData;

export const remoteIdentities = (id) => [...held(id).room.remoteParticipants.keys()];

export const isEncrypted = (id, identity) => participant(id, identity)?.isEncrypted ?? false;

export const publications = (id, identity) =>
  JSON.stringify(
    [...(participant(id, identity)?.trackPublications.values() ?? [])].map(described),
  );

export const isMuted = (id, identity, sid) => publication(id, identity, sid)?.isMuted ?? true;

export const setEnabled = (id, identity, sid, enabled) =>
  publication(id, identity, sid)?.setEnabled?.(enabled);

export const setQuality = (id, identity, sid, quality) =>
  publication(id, identity, sid)?.setVideoQuality?.(quality);

export function setMuted(id, sid, muted) {
  const { room } = held(id);
  const track = room.localParticipant.trackPublications.get(sid);
  const change = muted ? track?.mute() : track?.unmute();
  change?.catch((error) => console.error("mute", error));
}

export const publishData = (id, payload, topic, reliable, destinationIdentities) =>
  held(id).room.localParticipant.publishData(payload, { topic, reliable, destinationIdentities });

export async function publishTrack(id, source, name, muted, json) {
  const { videoEncoding, simulcastLayers, ...options } = JSON.parse(json);
  const { room, sent } = held(id);
  const { ready } = held(source);
  const track = (await ready).clone();
  const layers = simulcastLayers?.map((layer) => ({ ...layer, resolution: layer }));
  const screen = options.source === "screen_share";
  const publication = await room.localParticipant.publishTrack(track, {
    ...options,
    name,
    ...(videoEncoding && { [screen ? "screenShareEncoding" : "videoEncoding"]: videoEncoding }),
    ...(layers && { [screen ? "screenShareSimulcastLayers" : "videoSimulcastLayers"]: layers }),
    stopMicTrackOnMute: false,
  });
  if (muted) await publication.mute();
  sent.set(publication.trackSid, track);
  return JSON.stringify(described(publication));
}

export async function unpublishTrack(id, sid) {
  const { room, sent } = held(id);
  const track = room.localParticipant.trackPublications.get(sid)?.track;
  if (track) await room.localParticipant.unpublishTrack(track, true);
  sent.delete(sid);
}

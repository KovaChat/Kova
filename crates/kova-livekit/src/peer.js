import { held, hold } from "./objects.js";

const HANDLERS = {
  candidate: "onicecandidate",
  track: "ontrack",
  connection: "onconnectionstatechange",
  gathering: "onicegatheringstatechange",
  channel: "ondatachannel",
};

export function createPeer(configuration) {
  const connection = new RTCPeerConnection(JSON.parse(configuration));
  return hold({ connection, streams: new Map(), released: () => connection.close() });
}

export const configurePeer = (id, configuration) =>
  held(id).connection.setConfiguration(JSON.parse(configuration));

const TELLS = {
  candidate: (listener) => ({ candidate }) => {
    if (candidate?.candidate)
      listener(candidate.candidate, candidate.sdpMid ?? "", candidate.sdpMLineIndex ?? 0);
  },
  track: (listener) => ({ track, streams }) =>
    listener(track.kind, hold({ track }), streams[0]?.id ?? ""),
  connection: (listener, connection) => () => listener(connection.connectionState),
  gathering: (listener, connection) => () => listener(connection.iceGatheringState),
  channel: (listener) => ({ channel }) => listener(holdChannel(channel)),
};

export function onPeer(id, event, listener) {
  const { connection } = held(id);
  connection[HANDLERS[event]] = listener ? TELLS[event](listener, connection) : null;
}

export const signalingState = (id) => held(id).connection.signalingState;

export function addSource(id, sourceId, name) {
  const { connection, streams } = held(id);
  const source = held(sourceId);
  if (!streams.has(name)) streams.set(name, new MediaStream());
  const sender = connection.addTrack(source.track, streams.get(name));
  const follow = (track) => sender.replaceTrack(track).catch(() => {});
  source.followers.add(follow);
  return hold({ sender, released: () => source.followers.delete(follow) });
}

export const removeSender = (id, sender) => held(id).connection.removeTrack(held(sender).sender);

export async function createDescription(id, kind, iceRestart) {
  const { connection } = held(id);
  const description =
    kind === "offer"
      ? await connection.createOffer({ iceRestart })
      : await connection.createAnswer();
  return description.sdp;
}

// A page can't name its streams, and the other side knows them by the name.
export function withOwnNames(id, sdp) {
  const { streams } = held(id) ?? {};
  let named = sdp;
  for (const [name, { id: stream }] of streams ?? []) named = named.replaceAll(stream, name);
  return named;
}

export async function setDescription(id, local, type, sdp) {
  const { connection } = held(id);
  const description = type === "rollback" ? { type } : { type, sdp };
  await (local
    ? connection.setLocalDescription(description)
    : connection.setRemoteDescription(description));
}

export const addCandidate = (id, sdpMid, sdpMLineIndex, candidate) =>
  held(id).connection.addIceCandidate({ sdpMid, sdpMLineIndex, candidate });

export const closePeer = (id) => held(id).connection.close();

function holdChannel(channel) {
  channel.binaryType = "arraybuffer";
  return hold({ channel });
}

export const createChannel = (id, label) => holdChannel(held(id).connection.createDataChannel(label));

export const channelState = (id) => held(id).channel.readyState;

const ENCODER = new TextEncoder();

export function onChannel(id, event, listener) {
  const { channel } = held(id);
  if (event === "message") {
    channel.onmessage = ({ data }) =>
      typeof data === "string"
        ? listener(ENCODER.encode(data), false)
        : listener(new Uint8Array(data), true);
  } else {
    channel.onopen = channel.onclosing = channel.onclose = () => listener(channel.readyState);
  }
}

export function sendOn(id, data, binary) {
  held(id).channel.send(binary ? data.slice() : new TextDecoder().decode(data));
}

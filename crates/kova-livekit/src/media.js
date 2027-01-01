import { held, hold } from "./objects.js";

const SAMPLE_RATE = 48000;
const FADE_SECONDS = 0.03;
const PLACEHOLDER_SIDE = 2;

let shared;

// Browsers keep sound off until the person touched the page.
function context() {
  if (!shared) {
    shared = new AudioContext({ sampleRate: SAMPLE_RATE, latencyHint: "interactive" });
    const resume = () => {
      if (shared.state !== "running") shared.resume().catch(() => {});
    };
    for (const event of ["pointerdown", "keydown"]) addEventListener(event, resume, true);
    resume();
  }
  return shared;
}

async function useSpeaker(device) {
  const audio = context();
  const wanted = device ?? "";
  if (audio.setSinkId && audio.sinkId !== wanted) await audio.setSinkId(wanted);
}

// A source has a track from the start, so a connection can be set up before the person allowed
// the device.
function createSource(placeholder) {
  const settled = Promise.withResolvers();
  const over = Promise.withResolvers();
  settled.promise.catch(() => {});
  const source = {
    track: placeholder,
    awaited: false,
    get ready() {
      source.awaited = true;
      return settled.promise;
    },
    ended: over.promise,
    followers: new Set(),
    stopped: false,
    use(track) {
      if (source.stopped) return track.stop();
      source.track = track;
      track.addEventListener("ended", () => over.resolve());
      for (const follow of source.followers) follow(track);
      settled.resolve(track);
    },
    fail: (reason) => settled.reject(new Error(reason)),
    stop() {
      source.stopped = true;
      source.track.stop();
      settled.reject(new Error("the capture is over"));
      over.resolve();
    },
    released: () => source.stop(),
  };
  return source;
}

export function createAudioSource() {
  const destination = new MediaStreamAudioDestinationNode(context(), { channelCount: 2 });
  const source = createSource(destination.stream.getAudioTracks()[0]);
  source.destination = destination;
  source.use(source.track);
  return hold(source);
}

export function createVideoSource() {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = PLACEHOLDER_SIDE;
  canvas.getContext("2d").fillRect(0, 0, PLACEHOLDER_SIDE, PLACEHOLDER_SIDE);
  return hold(createSource(canvas.captureStream().getVideoTracks()[0]));
}

export const stopSource = (id) => held(id)?.stop();

// Says whether somebody waits for the track, and so hears about it.
export function failSource(id, reason) {
  const source = held(id);
  source.fail(reason);
  return source.awaited;
}

export const sourceEnded = (id) => held(id).ended;

export async function openCamera(id, device, width, height) {
  const source = held(id);
  const stream = await navigator.mediaDevices.getUserMedia({
    video: {
      width: { ideal: width },
      height: { ideal: height },
      frameRate: { ideal: 30 },
      ...(device && { deviceId: { ideal: device } }),
    },
  });
  source.use(stream.getVideoTracks()[0]);
}

const screenLimits = (height, frameRate) => ({
  frameRate: { ideal: frameRate, max: frameRate },
  ...(height > 0 && { height: { max: height } }),
});

let screenSound = Promise.resolve();

export async function openScreen(id, height, frameRate, sound, wholeSystem) {
  const source = held(id);
  const shown = navigator.mediaDevices.getDisplayMedia({
    video: screenLimits(height, frameRate),
    audio: sound && {
      echoCancellation: false,
      noiseSuppression: false,
      autoGainControl: false,
      restrictOwnAudio: true,
    },
    systemAudio: wholeSystem ? "include" : "exclude",
    windowAudio: wholeSystem ? "system" : "window",
  });
  screenSound = shown.then((stream) => stream.getAudioTracks()[0]);
  screenSound.catch(() => {});
  const [track] = (await shown).getVideoTracks();
  track.contentHint = "detail";
  source.use(track);
}

export const resizeScreen = (id, height, frameRate) =>
  held(id).track.applyConstraints(screenLimits(height, frameRate));

export async function openScreenSound(id) {
  const source = held(id);
  const track = await screenSound;
  if (!track) return false;
  const node = new MediaStreamAudioSourceNode(context(), { mediaStream: new MediaStream([track]) });
  node.connect(source.destination);
  source.ended.then(() => {
    node.disconnect();
    track.stop();
  });
  return true;
}

export async function listDevices() {
  const devices = (await navigator.mediaDevices?.enumerateDevices()) ?? [];
  return JSON.stringify(
    devices
      .filter(({ deviceId }) => deviceId && deviceId !== "default" && deviceId !== "communications")
      .map(({ kind, deviceId, label }) => ({ kind, id: deviceId, name: label })),
  );
}

export function createFrames(id) {
  const from = held(id);
  const video = document.createElement("video");
  video.muted = true;
  video.playsInline = true;
  const show = (track) => {
    video.srcObject = new MediaStream([track]);
    video.play().catch(() => {});
  };
  const frames = {
    video,
    canvas: new OffscreenCanvas(1, 1),
    waiting: undefined,
    over: false,
    released() {
      frames.over = true;
      frames.waiting?.resolve(undefined);
      from.followers?.delete(show);
      video.srcObject = null;
    },
  };
  show(from.track);
  from.followers?.add(show);
  return hold(frames);
}

export function nextFrame(id) {
  const frames = held(id);
  if (!frames || frames.over) return Promise.resolve(undefined);
  const { video } = frames;
  frames.waiting = Promise.withResolvers();
  const { promise, resolve } = frames.waiting;
  video.requestVideoFrameCallback(() => resolve([video.videoWidth, video.videoHeight]));
  return promise;
}

export function drawFrame(id, width, height, pixels) {
  const { video, canvas } = held(id);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const drawing = canvas.getContext("2d", { willReadFrequently: true, alpha: false });
  drawing.drawImage(video, 0, 0, width, height);
  pixels.set(drawing.getImageData(0, 0, width, height).data);
  return true;
}

export const stopFrames = (id) => held(id)?.released();

export function createMix(lost) {
  const output = new GainNode(context());
  output.connect(context().destination);
  const mix = {
    output,
    input: new GainNode(context()),
    lost,
    voices: new Map(),
    clips: new Map(),
    microphone: undefined,
    released() {
      closeInput(mix);
      for (const voice of mix.voices.values()) voice.stop();
      for (const clip of [...mix.clips.values()].flat()) clip.node.stop();
      output.disconnect();
    },
  };
  return hold(mix);
}

export const openSpeaker = (_, device) => useSpeaker(device);

function closeInput(mix) {
  mix.microphone?.stop();
  mix.microphone = undefined;
}

export const closeMicrophone = (id) => closeInput(held(id));

export async function openMicrophone(id, sourceId, device, noiseSuppression) {
  const mix = held(id);
  const source = held(sourceId);
  closeInput(mix);
  const mediaStream = await navigator.mediaDevices.getUserMedia({
    audio: {
      echoCancellation: true,
      autoGainControl: true,
      noiseSuppression,
      ...(device && { deviceId: { ideal: device } }),
    },
  });
  const [track] = mediaStream.getAudioTracks();
  if (held(id) !== mix) return track.stop();
  const node = new MediaStreamAudioSourceNode(context(), { mediaStream });
  node.connect(mix.input).connect(source.destination);
  track.addEventListener("ended", () => mix.lost());
  mix.microphone = {
    stop() {
      node.disconnect();
      mix.input.disconnect();
      track.stop();
    },
  };
}

export function setLevels(id, input, output) {
  const mix = held(id);
  mix.input.gain.value = input;
  mix.output.gain.value = output;
}

export function playTrack(id, voice, trackId, gain) {
  const mix = held(id);
  mix.voices.get(voice)?.stop();
  const mediaStream = new MediaStream([held(trackId).track]);
  // Chrome only decodes a received track while an element plays it.
  const element = new Audio();
  element.muted = true;
  element.srcObject = mediaStream;
  element.play().catch(() => {});
  const node = new MediaStreamAudioSourceNode(context(), { mediaStream });
  const level = new GainNode(context(), { gain });
  node.connect(level).connect(mix.output);
  mix.voices.set(voice, {
    level,
    stop() {
      node.disconnect();
      level.disconnect();
      element.srcObject = null;
    },
  });
}

export function setGain(id, voice, gain) {
  const level = held(id).voices.get(voice)?.level;
  if (level) level.gain.value = gain;
}

export function stopTrack(id, voice) {
  const { voices } = held(id);
  voices.get(voice)?.stop();
  voices.delete(voice);
}

function clip(samples, rate, channels, gain, target, loop = false) {
  const length = samples.length / channels;
  const buffer = new AudioBuffer({ length, sampleRate: rate, numberOfChannels: channels });
  for (let channel = 0; channel < channels; channel += 1) {
    const data = buffer.getChannelData(channel);
    for (let frame = 0; frame < length; frame += 1) data[frame] = samples[frame * channels + channel];
  }
  const node = new AudioBufferSourceNode(context(), { buffer, loop });
  const level = new GainNode(context(), { gain });
  node.connect(level).connect(target);
  node.addEventListener("ended", () => level.disconnect());
  node.start();
  return { node, level };
}

export function playClip(id, name, samples, rate, channels, gain) {
  const mix = held(id);
  const playing = clip(samples, rate, channels, gain, mix.output);
  const clips = mix.clips.get(name) ?? [];
  mix.clips.set(name, [...clips, playing]);
  playing.node.addEventListener("ended", () => {
    const left = (mix.clips.get(name) ?? []).filter((other) => other !== playing);
    if (left.length) mix.clips.set(name, left);
    else mix.clips.delete(name);
  });
}

export function setClipGain(id, name, gain) {
  for (const { level } of held(id).clips.get(name) ?? []) level.gain.value = gain;
}

export function stopClips(id, name) {
  for (const { node } of held(id).clips.get(name) ?? []) node.stop();
}

export function playSound(device, samples, rate, channels, gain, repeats) {
  useSpeaker(device).catch(() => {});
  const playing = clip(samples, rate, channels, gain, context().destination, repeats);
  return hold({
    released() {
      const { currentTime } = context();
      playing.level.gain.setValueAtTime(playing.level.gain.value, currentTime);
      playing.level.gain.linearRampToValueAtTime(0, currentTime + FADE_SECONDS);
      playing.node.stop(currentTime + FADE_SECONDS);
    },
  });
}


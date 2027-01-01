const PROBE_PATIENCE = 10_000;

const open = (bytes) =>
  Object.assign(document.createElement("video"), {
    src: URL.createObjectURL(new Blob([bytes])),
    playsInline: true,
    preload: "auto",
  });

function close(video) {
  video.pause();
  URL.revokeObjectURL(video.src);
  video.removeAttribute("src");
  video.load();
}

function fitted({ videoWidth, videoHeight }, [maxWidth, maxHeight]) {
  const scale = Math.min(1, maxWidth / videoWidth, maxHeight / videoHeight);
  const side = (length) => Math.max(1, Math.round(length * scale));
  return [side(videoWidth), side(videoHeight)];
}

const milliseconds = (seconds) => (Number.isFinite(seconds) ? seconds * 1000 : undefined);

export class Player {
  #video;
  #canvas = new OffscreenCanvas(1, 1);
  #size;
  #shown;
  #wanted = true;
  #closed = false;

  constructor(bytes, width, height, position, shown, over) {
    this.#size = [width, height];
    this.#shown = shown;
    this.#video = open(bytes);
    const video = this.#video;
    video.currentTime = position / 1000;
    video.addEventListener("ended", () => over(false));
    video.addEventListener("error", () => this.#closed || over(true));
    this.#follow();
    this.#play();
  }

  #follow() {
    this.#video.requestVideoFrameCallback((_, { mediaTime }) => {
      if (this.#closed) return;
      this.#draw(mediaTime);
      this.#follow();
    });
  }

  #draw(time) {
    if (this.#video.videoWidth === 0) return;
    const [width, height] = fitted(this.#video, this.#size);
    if (this.#canvas.width !== width || this.#canvas.height !== height) {
      Object.assign(this.#canvas, { width, height });
    }
    const drawing = this.#canvas.getContext("2d", { willReadFrequently: true });
    drawing.drawImage(this.#video, 0, 0, width, height);
    const { data } = drawing.getImageData(0, 0, width, height);
    this.#shown(width, height, new Uint8Array(data.buffer), milliseconds(time));
  }

  // Browsers keep media with sound back until somebody touched the page.
  #play() {
    this.#video.play().catch(({ name }) => {
      if (name !== "NotAllowedError") return;
      const again = () => this.#wanted && !this.#closed && this.#play();
      addEventListener("pointerdown", again, { once: true, capture: true });
    });
  }

  setPlaying(playing) {
    this.#wanted = playing;
    if (playing) this.#play();
    else this.#video.pause();
  }

  setMuted(muted) {
    this.#video.muted = muted;
  }

  setVolume(volume) {
    this.#video.volume = volume;
  }

  setSize(width, height) {
    this.#size = [width, height];
    if (this.#video.paused && this.#video.readyState >= 2) this.#draw(this.#video.currentTime);
  }

  seek(position) {
    this.#video.currentTime = position / 1000;
  }

  position = () => milliseconds(this.#video.currentTime);

  duration = () => milliseconds(this.#video.duration);

  close() {
    this.#closed = true;
    close(this.#video);
  }
}

// The size, the length and a small picture, or nothing when it has none of them.
export async function probe(bytes, maxWidth, maxHeight, quality) {
  const video = open(bytes);
  video.muted = true;
  try {
    const seen = await new Promise((resolve) => {
      setTimeout(() => resolve(false), PROBE_PATIENCE);
      video.addEventListener("error", () => resolve(false));
      video.addEventListener("loadedmetadata", () => video.videoWidth || resolve(false));
      video.requestVideoFrameCallback(() => resolve(true));
      video.play().catch(() => {});
    });
    if (!seen) return undefined;
    const [width, height] = fitted(video, [maxWidth, maxHeight]);
    const canvas = new OffscreenCanvas(width, height);
    canvas.getContext("2d").drawImage(video, 0, 0, width, height);
    const picture = await canvas.convertToBlob({ type: "image/jpeg", quality });
    return [
      video.videoWidth,
      video.videoHeight,
      milliseconds(video.duration) ?? 0,
      width,
      height,
      new Uint8Array(await picture.arrayBuffer()),
    ];
  } finally {
    close(video);
  }
}

const SAMPLE_RATE = 48000;
const MICROSECONDS = 1_000_000;
const LOUDEST = 32767;

export class Voice {
  #context = new AudioContext({ sampleRate: SAMPLE_RATE });
  #encoder;
  #stream;
  #samples = 0;
  #over = false;

  constructor(device, bitrate, heard, packed, failed) {
    this.#open(device, bitrate, heard, packed, failed).catch((error) => this.#over || failed(String(error)));
  }

  async #open(device, bitrate, heard, packed, failed) {
    this.#encoder = new AudioEncoder({
      output: (chunk, metadata) => {
        const bytes = new Uint8Array(chunk.byteLength);
        chunk.copyTo(bytes);
        const head = metadata?.decoderConfig?.description;
        const view = head && (ArrayBuffer.isView(head) ? head.buffer : head);
        packed(bytes, chunk.duration, view && new Uint8Array(view));
      },
      error: (error) => failed(String(error)),
    });
    this.#encoder.configure({
      codec: "opus",
      sampleRate: SAMPLE_RATE,
      numberOfChannels: 1,
      bitrate,
    });
    const [stream] = await Promise.all([
      navigator.mediaDevices.getUserMedia({
        audio: { channelCount: 1, ...(device && { deviceId: { ideal: device } }) },
      }),
      this.#context.audioWorklet.addModule(new URL("recorder.js", document.baseURI)),
    ]);
    if (this.#over) return stream.getTracks().forEach((track) => track.stop());
    this.#stream = stream;
    stream.getTracks()[0].addEventListener("ended", () => failed("the microphone is gone"));
    const source = new MediaStreamAudioSourceNode(this.#context, { mediaStream: stream });
    const tap = new AudioWorkletNode(this.#context, "recorder", {
      numberOfOutputs: 0,
      channelCount: 1,
      channelCountMode: "explicit",
    });
    tap.port.onmessage = ({ data }) => this.#hear(data, heard);
    source.connect(tap);
  }

  #hear(samples, heard) {
    if (this.#over) return;
    const levels = Int16Array.from(samples, (sample) =>
      Math.round(Math.max(-1, Math.min(1, sample)) * LOUDEST),
    );
    heard(new Uint8Array(levels.buffer));
    const audio = new AudioData({
      format: "f32",
      sampleRate: SAMPLE_RATE,
      numberOfFrames: samples.length,
      numberOfChannels: 1,
      timestamp: (this.#samples / SAMPLE_RATE) * MICROSECONDS,
      data: samples,
    });
    this.#samples += samples.length;
    this.#encoder.encode(audio);
    audio.close();
  }

  pause() {
    this.#context.suspend();
  }

  async finish() {
    this.#stop();
    await this.#encoder?.flush();
  }

  #stop() {
    if (this.#over) return;
    this.#over = true;
    this.#stream?.getTracks().forEach((track) => track.stop());
    this.#context.close();
  }

  close() {
    this.#stop();
    if (this.#encoder && this.#encoder.state !== "closed") this.#encoder.close();
  }
}

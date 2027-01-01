const FRAMES = 960;

// Opus packs 20 milliseconds at a time, so the page hears as much at once.
registerProcessor(
  "recorder",
  class extends AudioWorkletProcessor {
    #samples = new Float32Array(FRAMES);
    #filled = 0;

    process([[channel]]) {
      for (const sample of channel ?? []) {
        this.#samples[this.#filled] = sample;
        this.#filled += 1;
        if (this.#filled === FRAMES) {
          this.port.postMessage(this.#samples, [this.#samples.buffer]);
          this.#samples = new Float32Array(FRAMES);
          this.#filled = 0;
        }
      }
      return true;
    }
  },
);

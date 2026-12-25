// Runs next to the sound card's clock: passes the microphone on in blocks of 20 ms, as whole numbers.
// After app/audio.js in Opensky, Copyright (c) 2026 Saad Kamal and Opensky contributors, MIT licence (same words as LICENSE).
registerProcessor("tap", class extends AudioWorkletProcessor {
  block = new Int16Array(Math.round(sampleRate / 50));
  n = 0;
  process([input]) {
    for (const s of input[0] ?? []) {
      this.block[this.n++] = Math.max(-1, Math.min(1, s)) * 32767;
      if (this.n === this.block.length) {
        this.port.postMessage(this.block.slice());
        this.n = 0;
      }
    }
    return true;
  }
});

// Hold a key or the microphone and talk. The sound goes to the program on this computer while it is made, and the words come
// back into the chat line, from where they go to the agent like typed ones. The microphone is open only while it is held,
// or while hands-free is on.
import { canvas } from "./draw.ts";
import { live } from "./key.ts";
import { app } from "./state.ts";
import { chat } from "./chat.ts";
import "./dock.ts";
import { copyRow, h, note, pop, row } from "./dom.ts";

const KEY = "m";
const RATE = 16_000;
/** Letting go this soon was a click, not a word. */
const CLICK = 250;
/** Sound still on its way when the key comes up: the end of the last word. */
const TAIL = 100;
/** Time to read the words, and to stop them with Escape, before they go to the agent. */
const LOOK = 500;

const form = document.querySelector<HTMLFormElement>("#talk form")!;
const input = document.querySelector<HTMLInputElement>("#say")!;
const mic = document.querySelector<HTMLElement>("#mic")!;
const bars = h("span", { id: "level", "aria-hidden": "true" }, ...Array.from({ length: 5 }, () => h("i")));
const hint = h("span", { id: "hear", role: "status" });
input.after(hint);
document.querySelector("#send")!.before(bars);

const finger = matchMedia("(pointer: coarse)").matches;
type State = "off" | "opening" | "listening" | "reading" | "showing";
let state: State = "off";
let free = false;
/** What was in the chat line before. Those words stay, and then nothing is sent by itself. */
let before = "";
let pressed = 0;
let showing = 0;
let wasOpen = false;

const kept = (key: string) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};
const keep = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch { /* private window */ }
};
const own = { get browser() { return kept("whiteboard-voice") === "browser" && !!Recognition; }, get check() { return kept("whiteboard-voice-check") === "yes"; } };

function show(next: State): void {
  state = next;
  if (next === "off") delete form.dataset.voice;
  else form.dataset.voice = next;
  mic.setAttribute("aria-pressed", String(next === "listening" || free));
  mic.dataset.voice = next;
  hint.textContent = {
    off: "",
    opening: "One moment, opening the microphone",
    listening: finger ? (free ? "Listening. Tap to stop" : "Let go to send") : free ? "Listening. Just talk. Esc to stop" : "Listening. Let go to send, Esc to cancel",
    reading: "Writing it down",
    showing: "",
  }[next];
  if (next !== "listening") level(0);
}
function put(words: string): void {
  input.value = [before.trim(), words].filter(Boolean).join(" ").slice(0, 4000);
  input.dispatchEvent(new Event("input"));
  // A long sentence shows its end, which is what was said last.
  input.scrollLeft = input.scrollWidth;
}

let last = [0, 0, 0, 0, 0];
function level(loud: number): void {
  last = loud ? [...last.slice(1), loud] : [0, 0, 0, 0, 0];
  bars.childNodes.forEach((b, i) => ((b as HTMLElement).style.transform = `scaleY(${Math.max(0.14, last[i]!)})`));
}

// The program, which turns sound into words

let line: WebSocket | null = null;
function connect(): Promise<WebSocket> {
  if (line && line.readyState <= WebSocket.OPEN) {
    const now = line;
    return now.readyState === WebSocket.OPEN ? Promise.resolve(now) : new Promise((done, fail) => {
      now.addEventListener("open", () => done(now));
      now.addEventListener("error", fail);
    });
  }
  line = live("/voice");
  line.binaryType = "arraybuffer";
  line.onmessage = (e) => hear(JSON.parse(e.data));
  line.onclose = () => state !== "off" && stop("Not connected to the board program.");
  return connect();
}
const tell = (t: string, more: object = {}) => line?.readyState === WebSocket.OPEN && line.send(JSON.stringify({ t, ...more }));

function hear(m: { t: string; text?: string; say?: string; run?: string[] }): void {
  if (state === "off") return;
  // Hands-free, the next sentence can begin while the last one is still shown.
  if (m.t === "heard") flush();
  else if (m.t === "part") put(m.text!);
  else if (m.t === "words") finish(m.text!);
  else if (m.t === "wrong") stop(m.text);
  else if (m.t === "no") {
    stop();
    missing(m.say!, m.run!);
  }
}

// The microphone

let sound: { context: AudioContext; tap: AudioWorkletNode } | null = null;
let stream: MediaStream | null = null;
let source: MediaStreamAudioSourceNode | null = null;
/** Which opening this is, so one that was given up does not come back. */
let turn = 0;

async function makeSound(rate?: number): Promise<NonNullable<typeof sound>> {
  const context = new AudioContext(rate ? { sampleRate: rate } : {});
  await context.audioWorklet.addModule("/voice-tap.js");
  const tap = new AudioWorkletNode(context, "tap", { numberOfOutputs: 0 });
  tap.port.onmessage = (e) => block(slower(e.data as Int16Array, context.sampleRate));
  return { context, tap };
}
/** For browsers that insist on the sound card's own rate. */
function slower(b: Int16Array, rate: number): Int16Array {
  if (rate === RATE) return b;
  const out = new Int16Array(Math.round((b.length * RATE) / rate)), step = b.length / out.length;
  for (let i = 0; i < out.length; i++) {
    const from = Math.floor(i * step), to = Math.max(from + 1, Math.floor((i + 1) * step));
    let sum = 0;
    for (let k = from; k < to; k++) sum += b[k]!;
    out[i] = sum / (to - from);
  }
  return out;
}
function block(b: Int16Array): void {
  if (!stream || state === "off") return;
  if (state === "opening") show("listening");
  if (line?.readyState === WebSocket.OPEN) line.send(b as Int16Array<ArrayBuffer>);
  if (state !== "listening") return;
  let sum = 0;
  for (const s of b) sum += s * s;
  level(Math.min(1, (Math.sqrt(sum / b.length) / 9000) ** 0.6));
}

async function open(): Promise<void> {
  const mine = ++turn;
  const got = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
  if (mine !== turn) return got.getTracks().forEach((t) => t.stop());
  stream = got;
  sound ??= await makeSound(RATE);
  try {
    source = sound.context.createMediaStreamSource(got);
  } catch {
    sound = await makeSound();
    source = sound.context.createMediaStreamSource(got);
  }
  if (mine !== turn) return;
  source.connect(sound.tap);
  await sound.context.resume();
}
function shut(): void {
  turn++;
  source?.disconnect();
  source = null;
  stream?.getTracks().forEach((t) => t.stop());
  stream = null;
  void sound?.context.suspend();
}

// Holding and letting go

async function start(handsFree = false): Promise<void> {
  if (state === "showing") flush();
  if (state !== "off") return;
  if (!app.linked) return note("Not connected to the board program.");
  if (!own.browser && !navigator.mediaDevices) return note("This window has no microphone. To talk to the board, open it in your browser.", 7000);
  before = input.value;
  pressed = performance.now();
  // The words are written into the chat line, so it has to be there.
  wasOpen = chat.isOpen;
  chat.open(true, false);
  free = handsFree;
  show("opening");
  if (own.browser) return browserStart();
  const mine = turn;
  try {
    const [l] = await Promise.all([connect().then((l) => (tell("start", { free, language: navigator.language }), l)), open()]);
    if (!l || state === "off") tell("stop");
  } catch (e) {
    if (mine + 1 < turn) return;
    const why = (e as Error).name;
    stop(why === "NotAllowedError" ? "The browser may not use the microphone. Allow it next to the address, then hold again."
      : why === "NotFoundError" ? "No microphone found." : "The microphone could not be opened.");
  }
}

function letGo(): void {
  if (free || (state !== "opening" && state !== "listening")) return;
  if (performance.now() - pressed < CLICK) {
    stop();
    return note("Hold M or the microphone while you talk, and let go when you are done.");
  }
  if (own.browser) {
    show("reading");
    return recognizer?.stop();
  }
  if (state === "opening") return stop("The microphone was not open yet. Hold until the red bars move, then talk.");
  show("reading");
  tell("let go");
  const mine = turn;
  setTimeout(() => {
    if (mine !== turn) return;
    tell("all");
    shut();
  }, TAIL);
}

/** Ends everything. What was in the chat line before is back there. */
function stop(why?: string): void {
  const was = state;
  tell("stop");
  shut();
  recognizer?.abort();
  recognizer = null;
  clearTimeout(showing);
  free = false;
  show("off");
  if (was !== "showing" && was !== "off") {
    input.value = before;
    input.dispatchEvent(new Event("input"));
    // Nothing was said: everything is as it was.
    if (!wasOpen) chat.open(false);
  }
  if (why) note(why, 7000);
}

/** The words are there: into the chat line, and after a moment to the agent. */
function finish(words: string): void {
  if (!words) {
    if (free) return;
    return stop("I heard no words. Hold and talk a little louder.");
  }
  put(words);
  if (!free) shut();
  if (own.check || before.trim()) {
    const stay = free;
    before = input.value;
    if (!stay) show("off");
    return input.focus();
  }
  if (!free) show("showing");
  clearTimeout(showing);
  showing = window.setTimeout(flush, LOOK);
}
/** Sends what is being shown, now. */
function flush(): void {
  if (!showing) return;
  clearTimeout(showing);
  showing = 0;
  if (!free) show("off");
  form.requestSubmit();
}
// Enter sends at once, and then not a second time.
form.addEventListener("submit", () => {
  clearTimeout(showing);
  showing = 0;
  if (state === "showing") show("off");
  before = "";
});

const writing = () => document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
addEventListener("keydown", (e) => {
  if (e.key === "Escape" && state !== "off") {
    e.preventDefault();
    e.stopImmediatePropagation();
    if (state === "showing" || showing) {
      // They stay in the line, to be changed or sent by hand.
      clearTimeout(showing);
      showing = 0;
      if (!free) show("off");
      return input.focus();
    }
    return stop();
  }
  // Over the board lies something else, such as the welcome, where an M is only a letter.
  if (e.key.toLowerCase() !== KEY || e.metaKey || e.ctrlKey || e.altKey || writing() || document.querySelector("dialog[open]")) return;
  e.preventDefault();
  if (e.repeat) return;
  if (free) stop();
  else void start();
}, true);
addEventListener("keyup", (e) => e.key.toLowerCase() === KEY && letGo(), true);
addEventListener("blur", letGo);
// Never in the background.
document.addEventListener("visibilitychange", () => document.hidden && state !== "off" && stop());

let held = false;
mic.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  // The chat line keeps what it has, and the board keeps the keyboard.
  e.preventDefault();
  if (free) return stop();
  held = true;
  mic.setPointerCapture(e.pointerId);
  void start();
});
mic.addEventListener("pointerup", () => {
  if (!held) return;
  held = false;
  if (performance.now() - pressed >= CLICK) return letGo();
  stop();
  menu();
});
mic.addEventListener("pointercancel", () => {
  held = false;
  stop();
});
mic.addEventListener("contextmenu", (e) => e.preventDefault());
// Enter or Space on the button.
mic.addEventListener("click", (e) => e.detail === 0 && menu());

// Choices

function menu(): void {
  const on = (pressed: boolean, label: string, act: () => void) => {
    const r = row(label, act);
    r.setAttribute("aria-pressed", String(pressed));
    return r;
  };
  pop(mic, [
    h("p", {}, "Hold M or this button, talk, and let go."),
    on(free, "Hands-free: listen until I stop it", () => void start(true)),
    on(own.check, "Let me check the words first", () => keep("whiteboard-voice-check", own.check ? "no" : "yes")),
    ...(Recognition ? [
      h("hr"),
      on(!own.browser, "Words made on this computer", () => keep("whiteboard-voice", "here")),
      on(own.browser, "Words made by the browser", () => keep("whiteboard-voice", "browser")),
      h("p", { style: "margin-top: 8px; font-size: 13px" }, FAR),
    ] : []),
  ], "above");
}
const FAR = "The browser's own way needs nothing installed, but Chrome sends the sound to Google.";

function missing(say: string, run: string[]): void {
  pop(mic, [
    h("h2", {}, "Talking needs one more thing"),
    h("p", {}, say),
    ...(run.length ? [h("p", {}, run.length > 1 ? "Run these in a terminal, then hold again:" : "Run this in a terminal, then hold again:")] : []),
    ...run.map(copyRow),
    ...(Recognition && run.length ? [
      h("hr"),
      row("Use the browser's own way instead", () => {
        keep("whiteboard-voice", "browser");
        note("Hold and talk. The browser makes the words now.");
      }),
      h("p", { style: "font-size: 13px" }, FAR),
    ] : []),
  ], "above");
}

// The browser's own speech recognition, only when somebody chose it

interface Recognizer extends EventTarget {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  start(): void;
  stop(): void;
  abort(): void;
  onresult: ((e: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
  onstart: (() => void) | null;
  onend: (() => void) | null;
  onerror: ((e: { error: string }) => void) | null;
}
declare const webkitSpeechRecognition: (new () => Recognizer) | undefined;
const Recognition = typeof webkitSpeechRecognition === "undefined" ? undefined : webkitSpeechRecognition;
let recognizer: Recognizer | null = null;
function browserStart(): void {
  const r = (recognizer = new Recognition!());
  let words = "";
  Object.assign(r, { lang: navigator.language, continuous: true, interimResults: true });
  r.onstart = () => recognizer === r && show("listening");
  r.onresult = (e) => {
    if (recognizer !== r) return;
    words = Array.from(e.results, (x) => x[0]!.transcript).join(" ").replace(/\s+/g, " ").trim();
    put(words);
  };
  r.onerror = (e) => recognizer === r && e.error !== "no-speech" && stop(e.error === "not-allowed" ? "The browser may not use the microphone. Allow it next to the address." : `The browser could not make words: ${e.error}.`);
  r.onend = () => {
    if (recognizer !== r) return;
    recognizer = null;
    const again = free;
    finish(words);
    if (again) browserStart();
  };
  r.start();
}

show("off");
canvas.addEventListener("pointerdown", () => state === "showing" && flush());

// Runs in the closed frame (src/cage.rs has its page). It takes a part from White, lets its script run in a worker, and shows
// what that gives back once it has come through the wall. White hears three things of it: new fields, its state in words, and how it is.
import { asWords, clean, morph, plain } from "./wall.ts";
import { script } from "./worker.ts";

/** An answer that takes longer than this does not come any more. The first one may, because everything starts. */
const PATIENCE = 1000, FIRST = 4000;
/** Nobody sees more pictures than this in a second. */
const PAUSE = 33;

const root = document.querySelector<HTMLElement>("#part")!;
let port: MessagePort | null = null, worker: Worker | null = null;
let fields: Record<string, string> = {}, size = { w: 0, h: 0, dark: false };

addEventListener("message", (e) => {
  if (port || e.source !== parent || !e.ports[0]) return;
  port = e.ports[0];
  port.onmessage = ({ data }) => hear(data);
  begin(e.data);
  setInterval(() => tell({ t: "here" }), 1000);
});
const tell = (m: object) => port?.postMessage(m);
function stop(why: string): void {
  if (!worker) return;
  worker.onmessage = worker.onerror = null;
  worker.terminate();
  worker = null;
  clearTimeout(waiting?.timer);
  clearTimeout(next);
  clearInterval(pulse);
  tell({ t: "state", is: "stopped", why });
}

function begin(m: { file: string; fields: Record<string, string>; size: typeof size }): void {
  // Read in a document in which nothing runs and nothing is fetched.
  const doc = new DOMParser().parseFromString(m.file, "text/html"), take = (what: string) => [...doc.querySelectorAll(what)].map((e) => (e.remove(), e.textContent)).join("\n");
  const css = take("style"), code = take("script"), canvas = doc.querySelector("canvas");
  document.head.append(Object.assign(document.createElement("style"), { textContent: css }));
  hearSize(m);
  let paper: OffscreenCanvas | undefined;
  if (canvas) {
    const c = document.createElement("canvas"), sharp = Math.min(2, devicePixelRatio);
    [c.width, c.height] = [size.w * sharp, size.h * sharp];
    c.style.cssText = "display:block;width:100%;height:100%";
    root.replaceChildren(c);
    paper = c.transferControlToOffscreen();
  } else {
    root.replaceChildren(...(clean(doc.body.innerHTML) ?? []));
  }
  if (!code.trim()) return tell({ t: "state", is: "runs", why: "" });
  worker = new Worker(URL.createObjectURL(new Blob([script(code)], { type: "text/javascript" })));
  worker.onmessage = ({ data }) => answered(data);
  // Its own first line is the second one of the file.
  worker.onerror = (e) => stop(`Its script has a mistake${e.lineno > 1 ? ` in line ${e.lineno - 1}` : ""}: ${String(e.message ?? "").slice(0, 200)}`);
  ask({ t: "draw", canvas: paper }, paper ? [paper] : []);
  pulse = setInterval(() => waiting || ask({ t: "here" }), 2000) as unknown as number;
}
function hearSize(m: { fields?: Record<string, string>; size?: typeof size }): void {
  if (m.fields) fields = m.fields;
  if (m.size) size = m.size;
}
// Until White says that somebody uses it, nothing in here can be clicked, written in or given the keyboard.
root.inert = true;
function hear(m: any): void {
  if (m.t === "use") root.inert = !m.on;
  if (m.t !== "set") return;
  hearSize(m);
  draw();
}

// One question at a time, and one answer to each. Whatever else comes is counted, and too much of it ends the part.
let count = 0, waiting: { n: number; timer: number } | null = null, more: object[] = [], next = 0, pulse = 0, early = 0;
const words = () => Object.fromEntries(Object.entries(fields).map(([k, v]) => [k, asWords(v)]));
function ask(what: object, over: Transferable[] = []): void {
  if (!worker) return;
  const n = ++count;
  waiting = { n, timer: setTimeout(() => stop("It stood still for more than a second."), n === 1 ? FIRST : PATIENCE) as unknown as number };
  worker.postMessage({ n, fields: words(), size, ...what }, over);
}
let wanted = false;
const draw = () => (waiting ? void (wanted = true) : ask({ t: "draw" }));
const happened = (name: string, value: string) => {
  if (root.inert) return;
  const m = { t: "on", name, value };
  if (!waiting) ask(m);
  else if (more.length < 20) more.push(m);
};
function answered(a: any): void {
  if (!waiting || a?.n !== waiting.n) {
    if (++early > 200) stop("It says too much.");
    return;
  }
  clearTimeout(waiting.timer);
  waiting = null;
  if (typeof a.wrong === "string") tell({ t: "state", is: "wrong", why: plain(a.wrong) });
  if (typeof a.html === "string") {
    const nodes = clean(a.html);
    if (!nodes) return stop("It gave back too much for one part.");
    morph(root, nodes);
    tell({ t: "state", is: "runs", why: "" });
  } else if ("every" in a) tell({ t: "state", is: "runs", why: "" });
  if (typeof a.say === "string") tell({ t: "say", words: plain(a.say) });
  if (a.fields && typeof a.fields === "object") tell({ t: "fields", fields: Object.fromEntries(Object.entries(a.fields).slice(0, 50).map(([k, v]) => [k, plain(String(v)).slice(0, 2000)])) });
  if ("every" in a) {
    clearTimeout(next);
    if (a.every > 0) next = setTimeout(draw, Math.max(PAUSE, Math.min(a.every, 86_400_000))) as unknown as number;
  }
  const m = more.shift();
  if (m) ask(m);
  else if (wanted) wanted = false, ask({ t: "draw" });
}

// What somebody does in it. White only lets anything through while the part is in use.
const named = (e: Event) => (e.target as Element).closest?.<HTMLElement>("[data-on]");
root.addEventListener("click", (e) => {
  const at = named(e);
  if (at && !/^(INPUT|SELECT|TEXTAREA)$/.test(at.tagName)) happened(at.dataset.on!, at.dataset.value ?? "");
});
root.addEventListener("input", (e) => {
  const at = named(e) as HTMLInputElement | null;
  if (at) happened(at.dataset.on!, at.type === "checkbox" ? String(at.checked) : at.value.slice(0, 2000));
});
let moved: PointerEvent | null = null;
for (const n of ["pointerdown", "pointermove", "pointerup"] as const) root.addEventListener(n, (e) => {
  if (!(e.target instanceof HTMLCanvasElement)) return;
  if (n === "pointerdown") e.target.setPointerCapture(e.pointerId);
  const say = (e: PointerEvent, what: string) => happened("point", JSON.stringify({ x: Math.round(e.offsetX), y: Math.round(e.offsetY), down: e.buttons > 0, what }));
  if (n !== "pointermove") return say(e, n.slice(7));
  // One for each picture is enough.
  if (!moved) requestAnimationFrame(() => (say(moved!, "move"), (moved = null)));
  moved = e;
});
addEventListener("keydown", (e) => {
  if (e.key === "Escape") e.preventDefault(), tell({ t: "leave" });
});
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", (e) => e.preventDefault());

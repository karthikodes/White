// Quick ways to do more: grow a map from the keyboard, point something out to the agent, tidy with a
// preview, pictures, and a look at the board as it was before the agent's last step.
import { blank, onGrid, outer, type Fields, type Item, type Point } from "./look.ts";
import { overlay } from "./draw.ts";
import { readyField, startEditing, stopEditing } from "./edit.ts";
import { adding, hit, pick } from "./input.ts";
import { arrive, reveal, slideFrom } from "./motion.ts";
import { copyText, note } from "./dom.ts";
import { LANGUAGE } from "./name.ts";
import { api, now } from "./key.ts";
import { app, around, ask, boundsOf, commit, hooks, items, newId, select, selection, send, tell, touched, touches, toWorld, type Change, type Op } from "./state.ts";

// Branches: Tab grows a new item from the chosen one, Enter one beside it

export const quick = {
  last: "",
  /** Set while the program looks for a place. What ends the writing, and all that comes after it, waits here. */
  ahead: null as (KeyboardEvent | string)[] | null,
};
/** `side` is where it goes, such as "below". Without one the program follows the way the arrows run. */
export async function branch(next: boolean, side = ""): Promise<void> {
  const from = items.get([...selection][0] ?? "");
  if (!from || quick.ahead) return;
  const gesture = newId("q"), ahead: (KeyboardEvent | string)[] = (quick.ahead = []);
  // The field takes the words from this moment on, however they come: keys, dictation, an input method, paste.
  const here = readyField(from);
  const answer = app.linked ? ask({ t: "branch", from: from.id, next, side, gesture }) : new Promise<never>(() => {});
  const a = await Promise.race([answer, new Promise<null>((r) => setTimeout(r, app.linked ? 1500 : 0, null))]);
  // One of the page's own is another step, so that a late answer can be taken back without it.
  const step = a ? gesture : newId("q"), id: string = a ? a.made[0] : besideHere(from, next, step);
  if (!a) void answer.then(() => send({ t: "undo", gesture }));
  quick.ahead = null;
  quick.last = id;
  arrive([id, ...[...items.values()].filter((i) => i.kind === "arrow" && i.to === id).map((i) => i.id)]);
  startEditing(id, { gesture: step, from: from.id, words: here.value });
  if (here.left) stopEditing();
  reveal([id]);
  replay(ahead);
}
/** Without the program the page finds a place itself. It may be moved later. */
function besideHere(from: Item, next: boolean, gesture: string): string {
  const source = next ? items.get([...items.values()].find((i) => i.kind === "arrow" && i.to === from.id)?.from ?? "") : from;
  const kind = from.kind === "note" || from.kind === "text" ? from.kind : "box";
  const i = { ...blank(newId("b"), kind), ...(kind === from.kind ? { shape: from.shape, color: from.color, style: from.style, size: from.size, meaning: from.meaning } : {}) } as Item;
  [i.w, i.h] = kind === from.kind ? [from.w, from.h] : [144, 72];
  [i.x, i.y] = next ? [from.x, from.y + from.h + 28] : [from.x + from.w + 90, from.y];
  while ([...items.values()].some((o) => o.kind !== "arrow" && o.kind !== "section" && o.kind !== "legend" && touches(o, i))) i.y += 24;
  const arrow = source ? [{ ...blank(newId("a"), "arrow"), from: source.id, to: i.id } as Item] : [];
  commit(adding([i, ...arrow]), gesture);
  return i.id;
}
function replay(ahead: (KeyboardEvent | string)[]): void {
  for (const k of ahead) {
    const at = document.activeElement;
    // One of them grew another item: the rest belongs there.
    if (quick.ahead) quick.ahead.push(k);
    else if (at instanceof HTMLTextAreaElement && (typeof k === "string" || (k.key.length === 1 && !k.metaKey && !k.ctrlKey))) {
      at.setRangeText(typeof k === "string" ? k : k.key, at.selectionStart, at.selectionEnd, "end");
      at.dispatchEvent(new Event("input"));
    } else if (typeof k !== "string") {
      (at ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key: k.key, shiftKey: k.shiftKey, metaKey: k.metaKey, ctrlKey: k.ctrlKey, bubbles: true, cancelable: true }));
    }
  }
}

// Pointing: circle or tap something, and the next line in the chat carries it

export const pointed = { at: null as Point | null, changed: () => {} };
export function forget(): void {
  overlay.pointed = [];
  pointed.at = null;
  overlay.trail = [];
  pointed.changed();
  tell("paint");
}
function inLoop(p: Point, loop: Point[]): boolean {
  let inside = false;
  for (let i = 0, j = loop.length - 1; i < loop.length; j = i++) {
    const a = loop[i]!, b = loop[j]!;
    if (a[1] > p[1] !== b[1] > p[1] && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0]) inside = !inside;
  }
  return inside;
}
export function pointAt(x0: number, y0: number, touch: boolean) {
  forget();
  const trail: Point[] = [[x0, y0]];
  overlay.trail = trail;
  return {
    move(x: number, y: number) {
      trail.push([x, y]);
      tell("paint");
    },
    end(x: number, y: number) {
      const r = around(trail.map(([x, y]) => ({ x, y, w: 0, h: 0 })))!;
      if (Math.max(r.w, r.h) < 14) {
        const h = hit(x, y, touch);
        overlay.trail = [];
        overlay.pointed = h && "id" in h ? [h.id] : [];
      } else {
        const all = [...items.values()].filter((i) => {
          const b = boundsOf(i);
          return b && inLoop([b.x + b.w / 2, b.y + b.h / 2], trail) && (i.kind !== "section" || (b.w < r.w && b.h < r.h));
        });
        // A line drawn across something means that thing.
        const crossed = all.length ? null : trail.map(([x, y]) => hit(x, y, touch)).find((h) => h && "id" in h);
        // Arrows between circled items go without saying.
        const things = all.filter((i) => i.kind !== "arrow");
        overlay.pointed = crossed && "id" in crossed ? [crossed.id] : (things.length ? things : all).map((i) => i.id);
      }
      pointed.at = [Math.round(r.x + r.w / 2), Math.round(r.y + r.h / 2)];
      pick("select");
      pointed.changed();
      tell("paint");
    },
    cancel: forget,
  };
}

// Tidying: shown here first, and only sent when the person keeps it

interface Trial {
  ids: string[];
  how: string;
  was: Map<string, Fields>;
  to: Map<string, Fields>;
}
export const tidying = { trial: null as Trial | null, changed: () => {} };
const some = (i: Item, keys: string[]) => Object.fromEntries(keys.map((k) => [k, (i as unknown as Record<string, unknown>)[k]])) as Fields;
function put(places: Map<string, Fields>): void {
  for (const [id, to] of places) {
    const i = items.get(id);
    if (!i) continue;
    slideFrom(i);
    Object.assign(i, to);
  }
  touched();
  tell("items");
}
export async function tidy(ids: string[] = [...selection], how = "flow"): Promise<void> {
  if (!app.linked) return hooks.note("Not connected to the board program.");
  putBack();
  if (items.size < 2) return hooks.note("There is nothing to tidy yet.");
  // One item is nothing to tidy, but a section is: what is in it.
  const chosen = ids.length === 1 && items.get(ids[0]!)?.kind !== "section" ? [] : ids;
  const a = await ask({ t: "tidy", ids: chosen, as: how });
  const to = new Map(Object.entries(a.places as Record<string, Fields>).filter(([id]) => items.has(id)));
  const was = new Map([...to].map(([id, f]) => [id, some(items.get(id)!, Object.keys(f))]));
  tidying.trial = { ids: chosen, how, was, to };
  put(to);
  tidying.changed();
  reveal(chosen.length ? chosen : [...items.keys()]);
}
export function putBack(): void {
  const t = tidying.trial;
  if (!t) return;
  tidying.trial = null;
  put(t.was);
  tidying.changed();
}
export function keepTidy(): void {
  const t = tidying.trial;
  if (!t) return;
  tidying.trial = null;
  tidying.changed();
  commit([...t.to].filter(([id]) => items.has(id)).map(([set, to]) => ({ set, to })));
}

// Before and after

/** The agent's last step, and what its items were before it: `null` for those it made. */
export const lastStep = { step: 0, was: new Map<string, Item | null>() };
let present: Map<string, Item> | null = null;
export function rememberBefore(c: Change, before: Map<string, Item>): void {
  if (lastStep.step !== c.step) Object.assign(lastStep, { step: c.step, was: new Map() });
  for (const op of c.ops) if ("add" in op && !lastStep.was.has(op.add.id!)) lastStep.was.set(op.add.id!, null);
  for (const [id, i] of before) if (!lastStep.was.has(id)) lastStep.was.set(id, i);
}
/** Shows the board without the agent's last step for as long as somebody holds the button. */
export function showBefore(on: boolean): void {
  if (on === (present !== null)) return;
  if (!on) return showInstead(null);
  const next = new Map(items);
  for (const [id, i] of lastStep.was) i ? next.set(id, i) : next.delete(id);
  showInstead(next);
}
/** Shows other items in place of the board's own, or the board again. Nothing is changed by looking. */
export function showInstead(other: Map<string, Item> | null): void {
  if (!other && !present) return;
  const next = other ?? present!;
  present = other ? (present ?? new Map(items)) : null;
  const on = !!other;
  if (!on) hooks.shown();
  items.clear();
  for (const [id, i] of next) items.set(id, i);
  touched();
  document.body.classList.toggle("before", on);
  tell("paint", "items");
}

hooks.newRun = () => Object.assign(lastStep, { step: 0, was: new Map() });

// Anything the person does goes on from what they see. What others do comes first for the items it touches.
hooks.settle = () => {
  showBefore(false);
  keepTidy();
};
hooks.others = (ops: Op[]) => {
  showBefore(false);
  const t = tidying.trial;
  if (!t) return;
  for (const op of ops) {
    const id = "set" in op ? op.set : "remove" in op ? op.remove : "";
    const was = t.was.get(id), i = items.get(id);
    if (was && i) Object.assign(i, was);
    t.was.delete(id);
    t.to.delete(id);
  }
};

// Pictures: kept as files next to the board, not in it

export async function addPictures(files: File[], at: Point): Promise<void> {
  const made: Item[] = [];
  let x = at[0];
  for (const f of files) {
    try {
      const size = await createImageBitmap(f);
      const r = await api("/files", { method: "POST", body: f });
      if (!r.ok) throw new Error(r.status === 413 ? "This picture is too large. 25 MB is the most." : await r.text());
      const k = Math.min(1, 480 / Math.max(size.width, size.height));
      const i = { ...blank(newId("i"), "image"), src: (await r.json()).src, w: Math.max(24, Math.round(size.width * k)), h: Math.max(24, Math.round(size.height * k)) } as Item;
      // Its name helps to find it, for people and for agents. A pasted one has none.
      i.text = /^image\.\w+$/.test(f.name) ? "" : f.name.replace(/\.\w+$/, "").slice(0, 200);
      [i.x, i.y] = [Math.round(made.length ? x : x - i.w / 2), Math.round(at[1] - i.h / 2)];
      x = i.x + i.w + 24;
      made.push(i);
    } catch (e) {
      hooks.note(e instanceof Error && !(e instanceof DOMException) && !(e instanceof TypeError) ? e.message : "This picture could not be read.");
    }
  }
  if (!made.length) return;
  commit(made.map((i) => ({ add: Object.fromEntries(Object.entries(i).filter(([, v]) => v !== null && v !== "")) })));
  pick("select");
  select(made.map((i) => i.id));
}
const PICTURES = /^image\/(png|jpeg|gif|webp)$/;
/** Everything that is dropped, pasted or chosen comes in here. What cannot be shown says why. */
export async function bring(files: File[], at: Point): Promise<void> {
  const shown = files.filter((f) => PICTURES.test(f.type)), rest = files.filter((f) => !shown.includes(f));
  for (const f of rest) hooks.note(`"${f.name}" cannot be shown yet. Pictures can: PNG, JPEG, GIF and WebP.`);
  if (shown.length) await addPictures(shown, at);
}
export function chooseFiles(): void {
  const f = Object.assign(document.createElement("input"), { type: "file", multiple: true });
  f.onchange = () => void bring([...f.files!], toWorld(innerWidth / 2, innerHeight / 2));
  f.click();
}
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", (e) => {
  e.preventDefault();
  const d = e.dataTransfer, files = [...(d?.files ?? [])], at = toWorld(e.clientX, e.clientY);
  if (files.length) return void bring(files, at);
  const words = d?.getData("text/plain").trim();
  if (words) hooks.words(words, at);
  else hooks.note("There was nothing in it that a board can hold.");
});

/** The nearest free place for something this large around a spot, on the grid of the board. */
export function freeRoom(w: number, h: number, x: number, y: number): Point {
  const x0 = onGrid(x - w / 2), y0 = onGrid(y - h / 2);
  // A section it lies in is no obstacle, everything else is.
  const walls = [...items.values()].filter((i) => i.kind !== "arrow" && i.kind !== "legend" && !(i.kind === "section" && x > i.x && y > i.y && x < i.x + i.w && y < i.y + i.h)).map(outer);
  const free = (x: number, y: number) => !walls.some((b) => touches(b, { x: x - 11, y: y - 11, w: w + 22, h: h + 22 }));
  for (let ring = 0; ring < 60; ring++) {
    let best: Point | null = null, far = Infinity;
    for (let a = -ring; a <= ring; a++) {
      for (const [dx, dy] of [[a, -ring], [a, ring], [-ring, a], [ring, a]] as Point[]) {
        const away = Math.hypot(dx, dy);
        if (away < far && free(x0 + dx * 24, y0 + dy * 24)) [best, far] = [[x0 + dx * 24, y0 + dy * 24], away];
      }
    }
    if (best) return best;
  }
  return [x0, y0];
}

// The board as lines

/** Lines for these items, or for the whole board. Waits for the answer: a copy has to be ready at once. */
export const linesNow = (ids: string[] | null): string | null => now("/chalk", { ids })?.trimEnd() ?? null;
export async function copyLines(ids: string[] | null): Promise<void> {
  const text = linesNow(ids);
  if (text === null) return note("Not connected to the board program.");
  await copyText(text);
  note(`Copied as lines of ${LANGUAGE}. Paste them here, or give them to an agent.`);
}

// What the page knows, and its live connection. A person's changes show at once and are sent;
// for a field with an unanswered change of ours, news from others about that field is ignored.
import { sums, type Sum } from "./facts.ts";
import { blank, born, isOpen, outer, type Fields, type Item, type Point, type Rect } from "./look.ts";
import { live, onNewKey, pageId, whyNot } from "./key.ts";
import { BAND, SIDE, unfold, type Shape } from "./unfold.ts";
import { routes, type Memory, type Route } from "./route.ts";

export type Op = { add: Fields } | { set: string; to: Fields } | { remove: string };
export interface Line {
  n: number;
  at: string;
  who: string;
  agent: boolean;
  text: string;
  step: number | null;
  undone: boolean;
  choices: string[];
  heard: boolean;
  shown: string;
}
export interface Agent {
  key: string;
  name: string;
  doing: string;
  mood: "idle" | "working" | "listening";
  ago: number;
  at: Point | null;
}
export interface Elsewhere {
  key: string;
  name: string;
  listening: boolean;
  page: string;
  title: string;
}
/** When the last news about agents came in, to tell a pause from an agent that has gone. */
export const agentNews = { at: 0 };
export interface Change {
  who: string;
  agent: boolean;
  label?: string;
  ops: Op[];
  step?: number;
  origin?: [number, number];
  turned?: { step: number; undone: boolean };
}

/** Everything on the board, also what is inside boxes. */
export const all = new Map<string, Item>();
/**
 * What this person sees: the level they are on, and what is in the boxes that are open for them. Everything that draws,
 * finds or moves something works with this. Where nothing is opened these are the items themselves. Otherwise they are
 * copies at the places where they are seen, and `commit` turns changes to them into changes to what is stored.
 */
export const items = new Map<string, Item>();
/** Where this person is, and what is open for them. Everybody has their own, and it is never written into the board. */
export const here = { inside: null as string | null, level: 1, open: new Map<string, boolean>(), preview: false };
/** The boxes one looks into, on this level. */
export const opened = new Set<string>();
/** How much is in each box, at any depth, and how much of it is still open. */
export const inner = new Map<string, { all: number; open: number }>();
/** Arrows that stand for finer ones further inside. One sees them, and changes the finer ones. */
export const stands = new Set<string>();
export const selection = new Set<string>();
export const view = { x: 0, y: 0, zoom: 1 };
export const app = {
  title: "",
  file: "",
  /** Where the program itself is, for the lines that connect an agent. */
  program: "",
  /** Agents that work on other pages. */
  elsewhere: [] as Elsewhere[],
  lines: [] as Line[],
  agents: [] as Agent[],
  undo: false,
  redo: false,
  /** What is wrong with the file. `unsaved` if something on the board is not in it. */
  trouble: null as { text: string; unsaved: boolean } | null,
  linked: false,
  /** Why it is not linked: the program is not there, has a new key, or this page is gone. */
  why: "away" as "away" | "locked" | "gone",
  ready: false,
  /** New things are laid out the compact way, and what the whole board is painted with: a palette, or nothing for the look of whoever sees it. */
  snug: false,
  palette: "",
  looks: {} as Record<string, object>,
  /** Item whose words are being edited, so the canvas leaves them out. */
  editing: null as string | null,
  /** Show only what is still open at full strength. */
  onlyOpen: false,
};

type Events = "items" | "select" | "view" | "level" | "chat" | "agents" | "link" | "title" | "undo" | "paint";
const listeners = new Map<Events, (() => void)[]>();
export function on(names: Events | Events[], act: () => void): void {
  for (const n of [names].flat()) listeners.set(n, [...(listeners.get(n) ?? []), act]);
}
export function tell(...names: Events[]): void {
  for (const n of names) for (const act of listeners.get(n) ?? []) act();
}

/** Set by agent.ts: hears about an agent's changes, with the items as they were before. */
export const hooks = {
  toScreen: (at: Point): Point => toScreen(...at),
  agentChange: (_c: Change, _before: Map<string, Item>) => {},
  note: (_text: string, _ms?: number, _act?: [string, () => unknown]) => {},
  /** News about an AI that is called from the board. */
  ask: (_m: any): void => {},
  /** How it should look, as the program keeps it. Nothing as long as nobody chose. */
  look: (_look: string | null | undefined) => {},
  /** The board has another palette now. */
  palette: () => {},
  /** The three questions, asked for from the menu. */
  setUp: () => {},
  /** This person changed something. */
  mine: (_ops: Op[]): unknown => 0,
  /** Something was just marked as done. */
  done: (_id: string): unknown => 0,
  opened: () => {},
  /** The program was started again: its numbers of steps begin anew. */
  newRun: () => {},
  /** True while the person has something in hand. */
  busy: () => false,
  /** Whether something is in hand that would be lost if one went into a box now. */
  held: (): boolean => false,
  /** The view was rewritten in the numbers of another level. */
  rebased: (_by: (v: { x: number; y: number; zoom: number }) => { x: number; y: number; zoom: number }): void => {},
  /** Before this person changes something: what was only shown so far is settled. */
  settle: () => {},
  /** This page was moved to the trash. */
  gone: () => {},
  /** This board goes on under another address. */
  moved: (_page: string) => {},
  /** The box one was in is gone. */
  lost: () => {},
  /** Somebody else decides now where the view goes. */
  stopped: () => {},
  /** All of what is seen is about to be shown, or a part of it. */
  framed: (_to: { x: number; y: number; zoom: number }) => {},
  /** The view has arrived where it was going. */
  landed: () => {},
  /** Whether there is a box to go into at this place on the screen. */
  leads: (_x: number, _y: number): boolean => false,
  /** Back on the level where this person was the last time. */
  level: (_inside: string | null, _level: number): void => {},
  /** Opens the numbers of a chart, to write in them. */
  numbers: (_id: string, _how: { row?: number; column?: number; gesture?: string }): void => {},
  /** The board shows itself again, after it showed something else for a while. */
  shown: () => {},
  /** Before somebody else's change arrives. */
  others: (_ops: Op[]) => {},
};

// Items

const list = (f: Fields): Item => assign({ ...blank(f.id!, f.kind!), snug: false }, f);
function assign(item: Item, f: Fields): Item {
  for (const [k, v] of Object.entries(f)) {
    (item as unknown as Record<string, unknown>)[k] = v === null && ["text", "by", "edited_by", "src", "from_row", "to_row", "goal", "with", "icon", "fill", "line", "letters", "path", "sent", "no", "hue", "tag", "lay"].includes(k) ? "" : v ?? (k === "times" ? 0 : k === "opacity" ? 1 : k === "exact" || k === "snug" || k === "by_hand" ? false : null);
  }
  return item;
}

let sorted: Item[] | null = null;
/** Nothing on it that can be seen. */
export const isEmpty = () => inOrder().length === 0;
/** Drawing order: big sections first, then everything by age. */
export const inOrder = (): Item[] => (sorted ??= ordered(items.values()));
export function ordered(list: Iterable<Item>): Item[] {
  // What others lie on comes first: sections, and boxes one looks into.
  const ground = (i: Item) => i.kind === "section" || opened.has(i.id);
  // The pieces of a drawing lie on each other in their order, and all of them where the drawing lies among the other things.
  const layer = (i: Item): Item => { const d = i.inside && i.kind !== "arrow" ? all.get(i.inside) : undefined; return d?.kind === "drawing" ? d : i; };
  return [...list].filter((i) => i.kind !== "legend").sort((a, b) => {
    const [s, t] = [ground(a), ground(b)];
    if (s !== t) return s ? -1 : 1;
    if (s && a.w * a.h !== b.w * b.h) return b.w * b.h - a.w * a.h;
    const [p, q] = [layer(a), layer(b)];
    if (p !== q) return p.z - q.z || (p.id < q.id ? -1 : 1);
    if (p === a || q === b) return p === a && q === b ? 0 : p === a ? -1 : 1;
    return a.z - b.z || (a.id < b.id ? -1 : 1);
  });
}
const memory: Memory = new Map();
let ways: Map<string, Route> | null = null;
export function allRoutes(): Map<string, Route> {
  ways ??= routes(items, memory, opened);
  return ways;
}
export const routesWith = (shown: Map<string, Item>) => routes(shown, memory, opened);

/** After items changed: order and arrows have to be worked out again. */
export function touched(): void {
  sorted = null;
  ways = null;
  version++;
}

/** Set once something lies in a box. Until then all of this costs nothing. */
let deep = false;
/** Goes up by one with every change, for whoever keeps something that was worked out from the items. */
export let version = 0;

export interface Fold {
  /** How wide rows may be before they go on below. */
  shape: Shape;
  items: Map<string, Item>;
  open: Set<string>;
  stands: Set<string>;
}
/** One level of a board as it is seen, with what is in the boxes that are open. */
export function fold(from: ReadonlyMap<string, Item>, inside: string | null, level = 1, chosen: Map<string, boolean> = new Map(), shape?: Shape): Fold {
  const legend = [...from.values()].find((i) => i.kind === "legend"), solid = new Map(from);
  if (legend) solid.delete(legend.id);
  const u = unfold(solid, inside, level, chosen, shape), out: Fold = { shape: u.shape, items: new Map(), open: u.open, stands: new Set() };
  for (const [id, r] of u.places) {
    const i = from.get(id)!;
    out.items.set(id, i.x === r.x && i.y === r.y && i.w === r.w && i.h === r.h ? i : { ...i, ...r });
  }
  const at = (a: Point | null, b: Point | null) => a === b || !!a && !!b && a[0] === b[0] && a[1] === b[1];
  for (const a of u.arrows) {
    const i = a.item, [start, end] = u.ends.get(i.id) ?? [null, null], real = i.from === a.from && i.to === a.to;
    if (!real) out.stands.add(i.id);
    out.items.set(i.id, real && a.text === i.text && at(start, i.start) && at(end, i.end) ? i : { ...i, from: a.from, to: a.to, start, end, text: a.text });
  }
  if (legend && !inside) out.items.set(legend.id, legend);
  return out;
}
/** The shape of what is open, kept while one works on it: rows break anew when something is opened or shut, and not at a letter more. */
let shape: { of: string; is: Shape } | null = null;
/** Works out again what is seen. */
export function refold(): void {
  if (here.inside && !all.has(here.inside)) {
    // Somebody took the box away one was in.
    here.inside = null;
    hooks.lost();
  }
  const of = JSON.stringify([here.inside, here.level, [...here.open]]), f = fold(all, here.inside, here.level, here.open, shape?.of === of ? shape.is : undefined);
  shape = { of, is: f.shape };
  items.clear();
  for (const [id, i] of f.items) items.set(id, i);
  for (const [to, now] of [[opened, f.open], [stands, f.stands]] as const) to.clear(), now.forEach((id) => to.add(id));
  inner.clear();
  for (const i of all.values()) {
    if (!i.inside || (i.snug && i.kind === "text" && i.size === "xl") || i.kind === "section" || i.kind === "pen" || i.kind === "arrow" || pieceOf(i.id)) continue;
    const seen = new Set<string>();
    for (let b: string | null = i.inside; b && !seen.has(b); b = all.get(b)?.inside ?? null) {
      seen.add(b);
      if (all.get(b)?.kind === "drawing") continue;
      const n = inner.get(b) ?? { all: 0, open: 0 };
      inner.set(b, { all: n.all + 1, open: n.open + Number(isOpen(i)) });
    }
  }
  // One that shares an inside says how much is there, too.
  for (const i of all.values()) if (i.same && sourceOf(i.id) !== i.id) inner.set(i.id, inner.get(sourceOf(i.id)) ?? { all: 0, open: 0 });
  for (const id of selection) if (!items.has(id)) selection.delete(id);
  touched();
}
export const isDeep = () => deep;
/** The drawing something is a piece of. */
export const pieceOf = (id: string): string | null => { const d = all.get(all.get(id)?.inside ?? ""); return d?.kind === "drawing" ? d.id : null; };
/** The drawing one works in: that of the pieces one has chosen. */
export const drawingNow = (): string | null => { for (const id of selection) return pieceOf(id); return null; };
/** The level something lies on. A drawing is none: its pieces are where it is. */
export function levelOf(i: Item): string | null {
  let b = i.inside;
  for (let k = 0; b && all.get(b)?.kind === "drawing" && k < 100; k++) b = all.get(b)!.inside;
  return b;
}

// One inside for several boxes, as in src/inside.rs

/** Where the inside of a box really is: in itself, or in the one it shares it with. */
export function sourceOf(id: string): string {
  let at = id;
  for (let k = 0; k < 100; k++) {
    const next = all.get(at)?.same;
    if (!next || next === id || !all.has(next)) break;
    at = next;
  }
  return at;
}
/** The boxes that have the inside of this one, too, oldest first. */
export const sharersOf = (id: string): Item[] => (deep ? [...all.values()].filter((i) => i.same === id).sort((a, b) => a.z - b.z || (a.id < b.id ? -1 : 1)) : []);
/** Before a box goes: if others share its inside, that moves to the oldest of them which stays. */
function handOver(id: string): void {
  const given = new Set<string>();
  for (;;) {
    const going = new Set([id, ...within([id]).map((i) => i.id)]);
    const from = [...going].find((b) => !given.has(b) && sharersOf(b).some((s) => !going.has(s.id)));
    if (!from) return;
    const stay = sharersOf(from).filter((s) => !going.has(s.id)), heir = all.get(from)!.same ?? stay[0]!.id;
    for (const s of stay) s.same = s.id === heir ? null : heir;
    for (const i of all.values()) if (i.inside === from) i.inside = heir;
    // Whoever is in there stays in there.
    if (here.inside === from) here.inside = heir;
    given.add(from);
  }
}

/** Everything in these boxes, at any depth. */
export function within(ids: Iterable<string>): Item[] {
  const out: Item[] = [], seen = new Set(ids);
  if (!deep) return out;
  for (let more = true; more; ) {
    more = false;
    for (const i of all.values()) if (i.inside && seen.has(i.inside) && !seen.has(i.id)) seen.add(i.id), out.push(i), (more = true);
  }
  return out;
}
/** The open box a place on the screen lies in, the innermost one. `but`: what is being moved is not in itself. */
export function boxAt(x: number, y: number, but: ReadonlySet<string> = new Set(), walls: ReadonlyMap<string, Rect> = items): string | null {
  let best: string | null = null, least = Infinity;
  for (const id of opened) {
    const b = walls.get(id);
    if (b && !but.has(id) && has(b, x, y) && b.w * b.h < least) [best, least] = [id, b.w * b.h];
  }
  return best ?? here.inside;
}
/** How far what is seen of a level lies from what is stored, near a place. */
export function shiftAt(box: string | null, x: number, y: number, but: ReadonlySet<string> = new Set()): Point {
  if (!opened.size) return [0, 0];
  let best: Point | null = null, far = Infinity;
  for (const i of items.values()) {
    const real = all.get(i.id);
    if (!real || i.kind === "arrow" || i.inside !== box || but.has(i.id)) continue;
    const d = Math.hypot(i.x + i.w / 2 - x, i.y + i.h / 2 - y);
    if (d < far) [best, far] = [[i.x - real.x, i.y - real.y], d];
  }
  const b = box ? items.get(box) : undefined;
  return best ?? (b ? [b.x + SIDE, b.y + BAND] : [0, 0]);
}

/** Where things were when somebody took them in hand. While others make room, the way one has moved them still counts from there. */
let grip = { gesture: "", at: new Map<string, { seen: Item; real: Item }>() };
/** What somebody did to what they see, as changes to what is stored. */
function real(ops: Op[], gesture = ""): Op[] {
  if (!opened.size && !here.inside && !ops.some((op) => "set" in op && pieceOf(op.set))) return ops;
  if (!gesture || gesture !== grip.gesture) grip = { gesture, at: new Map() };
  const less = (p: Point | null | undefined, by: Point): Point | null | undefined => p && [p[0] - by[0], p[1] - by[1]];
  return ops.map((op) => {
    if ("add" in op) {
      const f = op.add;
      if (f.inside !== undefined || f.kind === "arrow" && f.from && f.to) return op;
      const [x, y] = f.kind === "arrow" ? (f.start ?? f.end ?? [0, 0]) as Point : [f.x! + (f.w ?? 0) / 2, f.y! + (f.h ?? 0) / 2], box = boxAt(x, y, new Set([f.id!])), by = shiftAt(box, x, y, new Set([f.id!]));
      const to: Fields = { ...f, ...(box ? { inside: box } : {}) };
      if (f.kind !== "arrow") [to.x, to.y] = [Math.round(f.x! - by[0]), Math.round(f.y! - by[1])];
      for (const k of ["start", "end"] as const) if (f[k]) to[k] = less(f[k], by)!;
      return { add: to };
    }
    if (!("set" in op)) return op;
    const now = items.get(op.set), old = all.get(op.set);
    // A new place in another box is said in the numbers of that box already.
    if (!now || !old || now === old || "inside" in op.to) return op;
    let g = grip.at.get(op.set);
    if (!g) grip.at.set(op.set, (g = { seen: { ...now }, real: { ...old } }));
    const to = { ...op.to };
    const fine = old.exact ? 10 : 1;
    for (const k of ["x", "y", "w", "h"] as const) if (to[k] !== undefined) to[k] = Math.round((g.real[k] + to[k]! - g.seen[k]) * fine) / fine;
    for (const k of ["start", "end"] as const) {
      const p = to[k];
      if (p) to[k] = less(p, g.seen[k] && g.real[k] ? [g.seen[k]![0] - g.real[k]![0], g.seen[k]![1] - g.real[k]![1]] : shiftAt(boxAt(...p), ...p))!;
    }
    return { set: op.set, to };
  });
}

/** Puts an item on the page, or takes it off, while nothing lies in boxes. An arrow is there when both its ends are. */
function level(i: Item): void {
  const ends = [i.from, i.to].filter((e) => e !== null);
  if (i.kind !== "arrow" || !ends.length || ends.every((e) => items.has(e))) items.set(i.id, i);
}
function apply(op: Op, skip?: (id: string, field: string) => boolean): void {
  const newer = (id: string, f: Fields) => (skip ? Object.fromEntries(Object.entries(f).filter(([k]) => !skip(id, k))) as Fields : f);
  if ("add" in op) {
    const there = all.get(op.add.id!);
    // The answer to an addition of ours may come after more was written into it.
    if (there) assign(there, newer(op.add.id!, op.add));
    else all.set(op.add.id!, list(op.add));
    deep ||= !!op.add.inside || !!op.add.same;
    if (!deep) level(all.get(op.add.id!)!);
  } else if ("set" in op) {
    const item = all.get(op.set);
    if (!item) return;
    if (op.to.done && !item.done) hooks.done(op.set);
    assign(item, newer(op.set, op.to));
    deep ||= !!op.to.inside || !!op.to.same;
  } else {
    if (deep) handOver(op.remove);
    const gone = new Set([op.remove, ...within([op.remove]).map((i) => i.id)]);
    for (const i of [...all.values()].filter((i) => gone.has(i.id) || gone.has(i.from ?? "") || gone.has(i.to ?? ""))) {
      all.delete(i.id);
      items.delete(i.id);
      selection.delete(i.id);
    }
  }
}
/** After changes: what is seen is worked out again where it is more than the items themselves. */
const anew = () => (deep || here.inside ? refold() : touched());

// The connection

const stored = (key: string, make: () => string) => {
  try {
    const old = localStorage.getItem(key);
    if (old) return old;
    const fresh = make();
    localStorage.setItem(key, fresh);
    return fresh;
  } catch {
    return make();
  }
};
export const newId = (start = "") => start + Math.random().toString(36).slice(2, 8).padEnd(6, "0");
export const me = { conn: 0, key: stored("whiteboard-me", () => newId("p")), name: stored("whiteboard-name", () => "Person") };

/** The run of the program that this tab last heard from. */
let run = "";
let socket: WebSocket | null = null;
let count = 0;
let waiting: { n: number; ops: Op[]; gesture?: string }[] = [];
let tries = 0;

/** Only once the program has said which board it holds. Before that a message could reach another one. */
export function send(message: object): void {
  if (app.linked && socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify(message));
}

const answers = new Map<number, (m: Record<string, any>) => void>();
/** Asks the program for something only it can work out, such as where there is room. */
export const ask = (message: object) =>
  new Promise<Record<string, any>>((done) => {
    answers.set(++count, done);
    send({ ...message, n: count });
  });

/** Changes the board: here at once, and for everybody else through the program. */
export function commit(ops: Op[], gesture?: string): void {
  if (!ops.length) return;
  hooks.settle();
  hooks.mine(ops);
  keep(real(ops, gesture), gesture);
}
/** Shows a change here without telling anybody, for the moments between two messages while something is in hand. */
export function preview(ops: Op[], gesture: string): void {
  for (const op of real(ops, gesture)) apply(op);
  anew();
  tell("paint", "items");
}
/** Changes to what is stored. */
export function keep(ops: Op[], gesture?: string): void {
  for (const op of ops) apply(op);
  anew();
  const message = { n: ++count, ops: structuredClone(ops), ...(gesture ? { gesture } : {}) };
  waiting.push(message);
  if (app.linked) send({ t: "change", ...message });
  tell("items");
}

export function select(ids: Iterable<string>): void {
  const next = [...ids].filter((i) => items.has(i) && items.get(i)!.kind !== "legend");
  if (next.length === selection.size && next.every((i) => selection.has(i))) return;
  selection.clear();
  next.forEach((i) => selection.add(i));
  tell("select");
}
on("select", () => send({ t: "select", ids: [...selection] }));

let holding = "";
/** Tells the program which items this person has in hand. Agents cannot move or reword those. */
export function hold(ids: string[]): void {
  const key = ids.join();
  if (key === holding) return;
  holding = key;
  send({ t: "hold", ids });
}

/** What the board itself says: how things are laid out on it, and its palette. */
function about(m: Record<string, any>): void {
  const was = JSON.stringify([app.palette, app.snug]);
  [app.snug, app.palette, app.looks] = [m.snug, m.palette, m.looks];
  born.snug = !!m.snug;
  if (JSON.stringify([app.palette, app.snug]) !== was) hooks.palette();
}
function hear(m: Record<string, any>): void {
  switch (m.t) {
    case "hello": {
      // Nothing made for one board may ever land on another.
      if (m.board !== pageId) return location.reload();
      if (run !== m.run) hooks.newRun();
      run = m.run;
      me.conn = m.conn;
      app.title = m.title;
      about(m.about);
      app.file = m.file;
      app.program = m.program;
      app.elsewhere = m.elsewhere;
      app.lines = m.lines;
      app.agents = m.agents;
      app.undo = m.undo;
      app.redo = m.redo;
      app.trouble = m.trouble;
      if ("look" in m) hooks.look(m.look);
      app.linked = true;
      items.clear();
      all.clear();
      for (const f of m.items) all.set(f.id, list(f));
      deep = [...all.values()].some((i) => i.inside || i.same);
      // Arrows last, when it is known where their ends are.
      if (!deep) for (const arrows of [false, true]) for (const i of all.values()) if ((i.kind === "arrow") === arrows) level(i);
      // Changes made while the connection was away.
      const again = [...unsent(), ...waiting];
      waiting = [];
      anew();
      for (const w of again) keep(w.ops, w.gesture);
      for (const id of selection) if (!items.has(id)) selection.delete(id);
      const first = !app.ready;
      app.ready = true;
      if (first) hooks.opened();
      if (document.visibilityState === "visible") send({ t: "here" });
      const h = holding;
      holding = "";
      if (h) hold(h.split(","));
      tell("items", "select", "chat", "agents", "link", "title", "undo", "view");
      break;
    }
    case "change": {
      const c = m as Change;
      if (c.origin && c.origin[0] === me.conn) {
        waiting = waiting.filter((w) => w.n !== c.origin![1]);
        if (!waiting.length) quiet.splice(0).forEach((done) => done());
      }
      const busy = new Set<string>();
      for (const w of waiting) {
        for (const op of w.ops) if ("set" in op) for (const k in op.to) busy.add(`${op.set}.${k}`);
      }
      if (c.origin?.[0] !== me.conn) hooks.others(c.ops);
      const before = new Map<string, Item>();
      if (c.agent || c.turned) {
        for (const op of c.ops) {
          const id = "set" in op ? op.set : "remove" in op ? op.remove : "", i = items.get(id);
          if (i) before.set(id, { ...i });
        }
      }
      const own = c.origin?.[0] === me.conn;
      for (const op of c.ops) {
        // The answer to an addition of ours that we have removed again since.
        if (own && "add" in op && !all.has(op.add.id!)) continue;
        apply(op, busy.size ? (id, k) => busy.has(`${id}.${k}`) : undefined);
        const i = "set" in op ? all.get(op.set) : undefined;
        if (i) i.edited_by = c.who;
      }
      anew();
      if (c.agent || c.turned) hooks.agentChange(c, before);
      if (c.turned) {
        for (const l of app.lines) if (l.step === c.turned.step) l.undone = c.turned.undone;
        tell("chat");
      }
      tell("items", "select");
      break;
    }
    case "line": {
      // What a step says about itself grows with it.
      const old = app.lines.findLast((l) => l.n === m.line.n);
      if (old) Object.assign(old, m.line);
      else app.lines.push(m.line);
      tell("chat");
      break;
    }
    case "unsaid":
      app.lines = app.lines.filter((l) => l.step !== m.step);
      tell("chat");
      break;
    case "heard":
      for (const l of app.lines) if (m.lines.includes(l.n)) l.heard = true;
      tell("chat");
      break;
    case "agents":
      app.agents = m.agents;
      agentNews.at = performance.now();
      tell("agents");
      break;
    case "ask":
      hooks.ask(m);
      break;
    case "setup":
      if (m.look) hooks.look(m.look);
      break;
    case "elsewhere":
      app.elsewhere = m.agents;
      tell("agents");
      break;
    case "place":
      app.file = m.file;
      break;
    case "gone":
      hooks.gone();
      break;
    case "moved":
      hooks.moved(m.page);
      break;
    case "undo":
      app.undo = m.undo;
      app.redo = m.redo;
      tell("undo");
      break;
    case "title":
      app.title = m.title;
      about(m);
      tell("title");
      break;
    case "answer":
      answers.get(m.n)?.(m);
      answers.delete(m.n);
      break;
    case "note":
      hooks.note(m.text);
      break;
    case "trouble":
      app.trouble = m.trouble;
      tell("link");
      break;
  }
}

const quiet: (() => void)[] = [];
/** When everything this person did has arrived, or cannot arrive now. */
export const settled = (): Promise<void> =>
  waiting.length && app.linked ? Promise.race([new Promise<void>((done) => quiet.push(done)), new Promise<void>((done) => setTimeout(done, 1500))]) : Promise.resolve();

// Changes that did not reach the program when a tab was closed wait in the browser for the next one with this page
const UNSENT = `white-unsent ${pageId} `;
addEventListener("pagehide", () => {
  if (waiting.length) localStorage.setItem(UNSENT + newId(), JSON.stringify(waiting));
});
function unsent(): typeof waiting {
  try {
    const keys = Object.keys(localStorage).filter((k) => k.startsWith(UNSENT));
    const all = keys.flatMap((k) => JSON.parse(localStorage.getItem(k)!) as typeof waiting);
    keys.forEach((k) => localStorage.removeItem(k));
    return all;
  } catch {
    return [];
  }
}

let later = 0;
export function connect(): void {
  clearTimeout(later);
  socket?.close();
  const mine = (socket = live("/ws", { me: me.key, name: me.name }));
  mine.onmessage = (e) => {
    tries = 0;
    if (socket === mine) hear(JSON.parse(e.data));
  };
  mine.onclose = async () => {
    if (socket !== mine) return;
    app.linked = false;
    tell("link");
    const why = await whyNot();
    if (socket !== mine) return;
    app.why = why === "ok" ? "away" : why;
    tell("link");
    later = window.setTimeout(connect, why === "locked" ? 15_000 : Math.min(4000, 250 * 2 ** tries++));
  };
}
onNewKey(() => app.linked || connect());
addEventListener("focus", () => send({ t: "here" }));

// Where things are

export const right = (r: Rect) => r.x + r.w;
export const bottom = (r: Rect) => r.y + r.h;
export const has = (r: Rect, x: number, y: number) => x >= r.x && x <= right(r) && y >= r.y && y <= bottom(r);
export const touches = (a: Rect, b: Rect) => a.x < right(b) && b.x < right(a) && a.y < bottom(b) && b.y < bottom(a);
export function around(rects: Iterable<Rect>): Rect | null {
  let [x, y, r, b] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const i of rects) {
    x = Math.min(x, i.x);
    y = Math.min(y, i.y);
    r = Math.max(r, right(i));
    b = Math.max(b, bottom(i));
  }
  return x === Infinity ? null : { x, y, w: r - x, h: b - y };
}

/** The room an item takes, also for arrows. */
export function boundsOf(i: Item): Rect | null {
  if (i.kind === "legend") return null;
  if (i.kind !== "arrow") return i;
  const r = allRoutes().get(i.id);
  return r ? around(r.points.map(([x, y]) => ({ x, y, w: 0, h: 0 }))) : null;
}
/** With the names of sections, which stand above them. */
export const boundsOfAll = (list: Iterable<Item> = items.values()) =>
  around([...list].filter((i) => i.kind !== "legend").map((i) => (i.kind === "section" ? outer(i) : boundsOf(i))).filter((r): r is Rect => r !== null));

/** The section something is in, the smallest one, or else its box. The same rule as in the program. */
function homeOf(i: Item, sections: Item[]): string | null {
  const [x, y] = [i.x + i.w / 2, i.y + i.h / 2];
  let best: Item | null = null;
  for (const s of sections) {
    if (s.id === i.id || s.inside !== i.inside) continue;
    const holds = i.kind === "section" ? s.w * s.h > i.w * i.h && i.x >= s.x - 1 && i.y >= s.y - 1 && right(i) <= right(s) + 1 && bottom(i) <= bottom(s) + 1 : has(s, x, y);
    if (holds && (!best || s.w * s.h < best.w * best.h || s.w * s.h === best.w * best.h && s.id < best.id)) best = s;
  }
  return best?.id ?? i.inside;
}
let cards: { of: number; is: Map<string, boolean>; frames: Item[] } | null = null;
/** A table of the compact way that stands in no section has a pane of its own. */
export function isCard(i: Item): boolean {
  if (!i.snug || i.kind !== "table") return false;
  if (cards?.of !== version) cards = { of: version, is: new Map(), frames: [...all.values()].filter((s) => s.kind === "section") };
  let is = cards.is.get(i.id);
  if (is === undefined) {
    const me = all.get(i.id) ?? i, [x, y] = [me.x + me.w / 2, me.y + me.h / 2];
    cards.is.set(i.id, (is = !cards.frames.some((s) => s.inside === me.inside && has(s, x, y))));
  }
  return is;
}
let summed: { of: number; is: Map<string, Sum[]> } | null = null;
/** What the numbers in boxes and sections come to. Worked out once for each state of the board, also while something is being moved. */
export function allSums(): Map<string, Sum[]> {
  if (summed?.of !== version) {
    const sections = [...all.values()].filter((i) => i.kind === "section");
    summed = { of: version, is: sums(all, (i) => homeOf(i, sections), sourceOf) };
  }
  return summed.is;
}

/** What a section carries when it moves. The same rule as in the program. */
export function contents(s: Item): Item[] {
  if (s.kind !== "section") return [];
  const area = { x: s.x - 1, y: s.y - 1, w: s.w + 2, h: s.h + 2 };
  return inOrder().filter((i) => {
    // What is in an open box in it goes along with that box.
    if (i.id === s.id || i.inside !== s.inside) return false;
    if (i.kind === "section") {
      return i.w * i.h < s.w * s.h && i.x >= area.x && i.y >= area.y && right(i) <= right(area) && bottom(i) <= bottom(area);
    }
    if (i.kind === "arrow") return [i.start, i.end].some((p) => p && has(s, p[0], p[1]));
    return has(s, i.x + i.w / 2, i.y + i.h / 2);
  });
}

export const toWorld = (x: number, y: number): Point => [view.x + x / view.zoom, view.y + y / view.zoom];
export const toScreen = (x: number, y: number): Point => [(x - view.x) * view.zoom, (y - view.y) * view.zoom];

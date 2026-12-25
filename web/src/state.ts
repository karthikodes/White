// What the page knows, and its live connection. A person's changes show at once and are sent;
// for a field with an unanswered change of ours, news from others about that field is ignored.
import { blank, type Fields, type Item, type Point, type Rect } from "./look.ts";
import { live, onNewKey, pageId, whyNot } from "./key.ts";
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
/** What is on the level one is on. Everything that draws, finds or moves something works with this. */
export const items = new Map<string, Item>();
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
  trouble: null as string | null,
  linked: false,
  /** Why it is not linked: the program is not there, has a new key, or this page is gone. */
  why: "away" as "away" | "locked" | "gone",
  ready: false,
  /** Item whose words are being edited, so the canvas leaves them out. */
  editing: null as string | null,
  /** Show only what is still open at full strength. */
  onlyOpen: false,
};

type Events = "items" | "select" | "view" | "chat" | "agents" | "link" | "title" | "undo" | "paint";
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
  note: (_text: string) => {},
  /** News about an AI that is called from the board. */
  ask: (_m: any): void => {},
  /** Something was just marked as done. */
  done: (_id: string): unknown => 0,
  opened: () => {},
  /** The program was started again: its numbers of steps begin anew. */
  newRun: () => {},
  /** True while the person has something in hand. */
  busy: () => false,
  /** Before this person changes something: what was only shown so far is settled. */
  settle: () => {},
  /** This page was moved to the trash. */
  gone: () => {},
  /** The board shows itself again, after it showed something else for a while. */
  shown: () => {},
  /** Before somebody else's change arrives. */
  others: (_ops: Op[]) => {},
};

// Items

const list = (f: Fields): Item => assign(blank(f.id!, f.kind!), f);
function assign(item: Item, f: Fields): Item {
  for (const [k, v] of Object.entries(f)) {
    (item as unknown as Record<string, unknown>)[k] = v === null && ["text", "by", "edited_by", "src", "from_row", "to_row", "icon"].includes(k) ? "" : v;
  }
  return item;
}

let sorted: Item[] | null = null;
/** Nothing on it that can be seen. */
export const isEmpty = () => inOrder().length === 0;
/** Drawing order: big sections first, then everything by age. */
export function inOrder(): Item[] {
  sorted ??= [...items.values()].filter((i) => i.kind !== "legend").sort((a, b) => {
    const [s, t] = [a.kind === "section", b.kind === "section"];
    if (s !== t) return s ? -1 : 1;
    if (s && a.w * a.h !== b.w * b.h) return b.w * b.h - a.w * a.h;
    return a.z - b.z || (a.id < b.id ? -1 : 1);
  });
  return sorted;
}
const memory: Memory = new Map();
let ways: Map<string, Route> | null = null;
export function allRoutes(): Map<string, Route> {
  ways ??= routes(items, memory);
  return ways;
}
export const routesWith = (shown: Map<string, Item>) => routes(shown, memory);

/** After items changed: order and arrows have to be worked out again. */
export function touched(): void {
  sorted = null;
  ways = null;
}

/** Puts an item on the level that is seen, or takes it off. An arrow is there when both its ends are. */
function level(i: Item): void {
  const ends = [i.from, i.to].filter((e) => e !== null), was = items.has(i.id);
  const seen = i.kind === "arrow" && ends.length ? ends.every((e) => items.has(e)) : i.inside === null;
  if (seen) items.set(i.id, i);
  else if (items.delete(i.id)) selection.delete(i.id);
  if (was !== seen && i.kind !== "arrow") for (const a of all.values()) if (a.from === i.id || a.to === i.id) level(a);
}
function apply(op: Op, skip?: (id: string, field: string) => boolean): void {
  const newer = (id: string, f: Fields) => (skip ? Object.fromEntries(Object.entries(f).filter(([k]) => !skip(id, k))) as Fields : f);
  if ("add" in op) {
    const there = all.get(op.add.id!);
    // The answer to an addition of ours may come after more was written into it.
    if (there) assign(there, newer(op.add.id!, op.add));
    else all.set(op.add.id!, list(op.add));
    level(all.get(op.add.id!)!);
  } else if ("set" in op) {
    const item = all.get(op.set);
    if (!item) return;
    if (op.to.done && !item.done) hooks.done(op.set);
    assign(item, newer(op.set, op.to));
    if ("inside" in op.to || "from" in op.to || "to" in op.to) level(item);
  } else {
    for (const i of [all.get(op.remove), ...[...all.values()].filter((i) => i.from === op.remove || i.to === op.remove)]) {
      if (!i) continue;
      all.delete(i.id);
      items.delete(i.id);
      selection.delete(i.id);
    }
  }
}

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
  for (const op of ops) apply(op);
  touched();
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

function hear(m: Record<string, any>): void {
  switch (m.t) {
    case "hello": {
      // Nothing made for one board may ever land on another.
      if (m.board !== pageId) return location.reload();
      if (run !== m.run) hooks.newRun();
      run = m.run;
      me.conn = m.conn;
      app.title = m.title;
      app.file = m.file;
      app.program = m.program;
      app.elsewhere = m.elsewhere;
      app.lines = m.lines;
      app.agents = m.agents;
      app.undo = m.undo;
      app.redo = m.redo;
      app.trouble = m.trouble;
      app.linked = true;
      items.clear();
      all.clear();
      for (const f of m.items) all.set(f.id, list(f));
      // Arrows last, when it is known where their ends are.
      for (const i of all.values()) if (i.kind !== "arrow") level(i);
      for (const i of all.values()) if (i.kind === "arrow") level(i);
      // Changes made while the connection was away.
      const again = [...unsent(), ...waiting];
      waiting = [];
      touched();
      for (const w of again) commit(w.ops, w.gesture);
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
      touched();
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
    case "undo":
      app.undo = m.undo;
      app.redo = m.redo;
      tell("undo");
      break;
    case "title":
      app.title = m.title;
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
      app.trouble = m.text;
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
export const boundsOfAll = (list: Iterable<Item> = items.values()) =>
  around([...list].filter((i) => i.kind !== "legend").map(boundsOf).filter((r): r is Rect => r !== null));

/** What a section carries when it moves. The same rule as in the program. */
export function contents(s: Item): Item[] {
  if (s.kind !== "section") return [];
  const area = { x: s.x - 1, y: s.y - 1, w: s.w + 2, h: s.h + 2 };
  return inOrder().filter((i) => {
    if (i.id === s.id) return false;
    if (i.kind === "section") {
      return i.w * i.h < s.w * s.h && i.x >= area.x && i.y >= area.y && right(i) <= right(area) && bottom(i) <= bottom(area);
    }
    if (i.kind === "arrow") return [i.start, i.end].some((p) => p && has(s, p[0], p[1]));
    return has(s, i.x + i.w / 2, i.y + i.h / 2);
  });
}

export const toWorld = (x: number, y: number): Point => [view.x + x / view.zoom, view.y + y / view.zoom];
export const toScreen = (x: number, y: number): Point => [(x - view.x) * view.zoom, (y - view.y) * view.zoom];

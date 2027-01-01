// Movement: the view gliding, an agent's items appearing one by one, moved items sliding to their new place.
import { type Item, type Point, type Rect } from "./look.ts";
import { all, app, around, boundsOf, here, hooks, inOrder, items, on, pieceOf, send, tell, toWorld, touches, view, type Change } from "./state.ts";
import { pageId } from "./key.ts";
import { seenOf } from "./legend.ts";

const calm = matchMedia("(prefers-reduced-motion: reduce)");
export const still = () => calm.matches;
export const ease = (t: number) => 1 - (1 - t) ** 3;

/** When each new item shows. Until then it is not drawn and cannot be clicked. */
export const arrivals = new Map<string, number>();
export const ARRIVE = 340;
/** Things land with a small bounce. */
export const landing = (t: number) => (t >= 1 ? 1 : 1 + 2.4 * (t - 1) ** 3 + 1.4 * (t - 1) ** 2);
/** Lets items of this person appear like the others: boxes land, arrows draw themselves. */
export function arrive(ids: Iterable<string>): void {
  if (!still()) for (const id of ids) arrivals.set(id, performance.now());
}
/** Tasks that were finished a moment ago, for their tick. */
export const ticks = new Map<string, number>();
export const TICK = 420;
hooks.done = (id) => still() || ticks.set(id, performance.now());
/** Where moved items slide from. */
const slides = new Map<string, { from: Rect; start: number; ms?: number }>();
const SLIDE = 380;
/** Items an agent has just touched, for a short highlight. */
export const glows = new Map<string, number>();
export const GLOW = 1100;

interface Stop {
  t: number;
  x: number;
  y: number;
}
/** The agent's pointer: where it has to be, and when. */
export const pointer = { x: 0, y: 0, name: "", doing: "", seen: 0, stops: [] as Stop[], placed: false };

export const hasArrived = (id: string, now: number) => (arrivals.get(id) ?? 0) <= now;
export const isDrawing = (now = performance.now()) => pointer.stops.length > 0 || [...arrivals.values()].some((t) => t > now);

export function shownRect(i: Item, now: number): Rect {
  const s = slides.get(i.id);
  if (!s) return i;
  const t = ease(Math.min(1, (now - s.start) / (s.ms ?? SLIDE)));
  const f = s.from;
  return { x: f.x + (i.x - f.x) * t, y: f.y + (i.y - f.y) * t, w: f.w + (i.w - f.w) * t, h: f.h + (i.h - f.h) * t };
}
export const sliding = () => slides.size > 0;
/** Lets everything glide from where it was to where it is now. What was not there comes out of the place `from` gives it. */
export function slideAll(was: ReadonlyMap<string, Rect>, from: (i: Item) => Rect | null, ms: number): void {
  if (still()) return;
  const now = performance.now();
  for (const i of items.values()) {
    const old = was.get(i.id) ?? from(i);
    if (i.kind !== "arrow" && old && (old.x !== i.x || old.y !== i.y || old.w !== i.w || old.h !== i.h)) slides.set(i.id, { from: { x: old.x, y: old.y, w: old.w, h: old.h }, start: now, ms });
  }
}
/** Lets an item slide from where it is now to where it is about to be put. */
export const slideFrom = (i: Item) => {
  const now = performance.now();
  if (!still()) slides.set(i.id, { from: { ...shownRect(i, now) }, start: now });
};

/** Somebody works deeper inside: the box one can see glows. */
function lit(id: string, now: number): void {
  let i = all.get(id);
  for (let k = 0; i && !items.has(i.id) && k < 100; k++) i = all.get(i.inside ?? "");
  if (i) glows.set(i.id, now);
}
hooks.agentChange = (c: Change, before: Map<string, Item>) => {
  const now = performance.now();
  for (const op of c.ops) {
    if (!("set" in op)) continue;
    const old = before.get(op.set), i = items.get(op.set);
    if (!i && c.agent) lit(op.set, now);
    if (!old || !i) continue;
    if (!still() && (old.x !== i.x || old.y !== i.y || old.w !== i.w || old.h !== i.h)) {
      slides.set(i.id, { from: shownRect(old, now), start: now });
    }
    if (c.agent) glows.set(i.id, now);
  }
  if (!c.agent) return;
  for (const op of c.ops) if ("add" in op && !items.has(op.add.id!)) lit(op.add.id!, now);
  const added = c.ops.flatMap((op) => ("add" in op ? [items.get(op.add.id!)] : [])).filter((i): i is Item => !!i);
  const things = added.filter((i) => i.kind !== "arrow");
  const arrows = new Set(added.filter((i) => i.kind === "arrow"));
  pointer.name = c.who;
  pointer.doing = c.label ?? "";
  pointer.seen = now;
  recent = c.ops.map((op) => ("add" in op ? op.add.id! : "set" in op ? op.set : op.remove));
  follow(added.length === items.size);
  const each = still() ? 0 : Math.max(45, Math.min(190, 3600 / Math.max(1, added.filter((i) => !pieceOf(i.id)).length)));
  let clock = Math.max(now + (still() ? 0 : 260), ...pointer.stops.map((s) => s.t));
  const shown = new Set<string>();
  const placed = (id: string | null) => !id || shown.has(id) || !things.some((i) => i.id === id);
  const show = (i: Item, wait: number) => {
    clock += wait;
    shown.add(i.id);
    if (!still()) arrivals.set(i.id, clock);
    const r = boundsOf(i);
    if (r) pointer.stops.push({ t: clock, x: r.x + r.w - 6, y: r.y + r.h - 4 });
  };
  // The pieces of a drawing come quickly after each other: all of them together are one thing.
  const pieces = things.filter((i) => pieceOf(i.id)), few = Math.min(12, 900 / Math.max(1, pieces.length));
  for (const i of things.filter((i) => !pieces.includes(i))) {
    show(i, each);
    for (const a of arrows) {
      if (placed(a.from) && placed(a.to)) {
        arrows.delete(a);
        show(a, each * 0.6);
      }
    }
  }
  for (const [k, i] of pieces.entries()) {
    shown.add(i.id);
    if (!still()) arrivals.set(i.id, (clock += few));
    if (k % 12 === 0) pointer.stops.push({ t: clock, x: i.x + i.w - 6, y: i.y + i.h - 4 });
  }
  for (const a of arrows) show(a, each * 0.6);
  if (!added.length) {
    const r = around(c.ops.flatMap((op) => ("set" in op && items.get(op.set) ? [boundsOf(items.get(op.set)!)] : [])).filter((r) => r !== null));
    if (r) pointer.stops.push({ t: now + 300, x: r.x + r.w - 6, y: r.y + r.h - 4 });
  }
  if (!pointer.placed) {
    const mid = toWorld(innerWidth / 2, innerHeight / 2);
    [pointer.x, pointer.y] = app.agents.find((a) => a.name === c.who)?.at ?? mid;
    pointer.placed = true;
  }
};

/** Moves everything on by one frame. Returns true while something is still moving. */
export function advance(now: number): boolean {
  for (const [id, s] of slides) if (now - s.start > (s.ms ?? SLIDE) || !items.has(id)) slides.delete(id);
  for (const [id, t] of arrivals) if (now - t > ARRIVE || !items.has(id)) arrivals.delete(id);
  for (const [id, t] of glows) if (now - t > GLOW) glows.delete(id);
  for (const [id, t] of ticks) if (now - t > TICK) ticks.delete(id);
  const next = pointer.stops.find((s) => s.t > now - 40);
  if (next) {
    pointer.stops = pointer.stops.filter((s) => s.t > now - 40);
    const k = still() ? 1 : 0.24;
    pointer.x += (next.x - pointer.x) * k;
    pointer.y += (next.y - pointer.y) * k;
    pointer.seen = now;
  } else if (pointer.stops.length) {
    const last = pointer.stops[pointer.stops.length - 1]!;
    [pointer.x, pointer.y] = [last.x, last.y];
    pointer.stops = [];
    tell("agents");
  }
  const gliding = glide(now);
  return slides.size + arrivals.size + glows.size + ticks.size + pointer.stops.length > 0 || gliding;
}

// The view

let trip: { from: typeof view; to: typeof view; start: number; ms: number } | null = null;
const TRIP = 420;

function glide(now: number): boolean {
  if (!trip) return false;
  const t = Math.min(1, (now - trip.start) / trip.ms), k = ease(t);
  const { from, to } = trip;
  // Zoom evenly, and keep the middle of the screen on a straight way.
  const zoom = from.zoom * (to.zoom / from.zoom) ** k;
  const mid = (v: typeof view): Point => [v.x + innerWidth / 2 / v.zoom, v.y + innerHeight / 2 / v.zoom];
  const [a, b] = [mid(from), mid(to)];
  view.zoom = zoom;
  view.x = a[0] + (b[0] - a[0]) * k - innerWidth / 2 / zoom;
  view.y = a[1] + (b[1] - a[1]) * k - innerHeight / 2 / zoom;
  if (t >= 1) trip = null;
  tell("view");
  if (t >= 1) hooks.landed();
  return trip !== null;
}

/** One went into a box, or came out of one: the same picture in the numbers of the other level. */
export function rebase(by: (v: typeof view) => typeof view): void {
  Object.assign(view, by(view));
  if (trip) [trip.from, trip.to] = [by(trip.from), by(trip.to)];
  hooks.rebased(by);
}
/** True once the person has moved or zoomed the board. From then on the view is theirs. */
let mine = false;
export const takeView = () => {
  mine = true;
  stopTrip();
};
/** Whether the person has chosen where to look. */
export const isTheirs = () => mine;
/** Shows everything, and hands the view back: it follows the agent again. */
export function overview(smooth = true): void {
  mine = false;
  fit(smooth);
}

/** What the agent touched last. */
let recent: string[] = [];
let later = 0;
const controls = ["#lines", "#doing", "#ready", "#talk form", "#dock", "#zoom", "#title", "#tabs", "#actions"].map((s) => document.querySelector(s)!);

/** True if all of these can be seen: on the screen, and not under the chat or another control. */
function canSee(list: Iterable<Item>): boolean {
  const v = trip?.to ?? view;
  const covers = controls.map((c) => c.getBoundingClientRect()).filter((r) => r.width > 0);
  for (const i of list) {
    if (i.kind === "arrow") continue;
    const r = { x: (i.x - v.x) * v.zoom, y: (i.y - v.y) * v.zoom, w: i.w * v.zoom, h: i.h * v.zoom };
    if (r.x < 6 || r.y < 6 || r.x + r.w > innerWidth - 6 || r.y + r.h > innerHeight - 6) return false;
    if (covers.some((c) => touches(r, { x: c.x, y: c.y, w: c.width, h: c.height }))) return false;
  }
  return true;
}

/**
 * Keeps in sight what an agent draws, also when its words or answers come to lie over it.
 * Never once the person has moved or zoomed the board, and not while they have something in hand.
 */
export function follow(first = false): void {
  clearTimeout(later);
  if (mine || !recent.length || !items.size) return;
  if (hooks.busy()) {
    later = window.setTimeout(follow, 400);
    return;
  }
  if (canSee(inOrder())) return;
  const least = innerWidth < 720 ? 0.5 : 0.35;
  const most = first ? 1.15 : (trip?.to ?? view).zoom;
  const all = seenOf(items.values());
  if (!all) return;
  if (zoomFor(all) >= least) return fit(true, all, most);
  // Too much to read all at once: stay with what the agent is working on.
  const now = recent.map((id) => items.get(id)).filter((i): i is Item => !!i);
  const area = around(now.map(boundsOf).filter((r) => r !== null));
  if (area && !canSee(now)) fit(true, area, Math.max(most, least));
}
addEventListener("resize", () => follow());
/** Moves the view no more than it takes to see these items. */
export function reveal(ids: string[]): void {
  const list = ids.map((id) => items.get(id)).filter((i): i is Item => !!i);
  const r = around(list.map(boundsOf).filter((r) => r !== null));
  if (!r || canSee(list)) return;
  takeView();
  const m = margins(), z = view.zoom, room = { w: (innerWidth - m.left - m.right) / z, h: (innerHeight - m.top - m.bottom) / z };
  if (r.w > room.w || r.h > room.h) return fit(true, r, z);
  const x = Math.min(r.x - m.left / z, Math.max(view.x, r.x + r.w - (innerWidth - m.right) / z));
  const y = Math.min(r.y - m.top / z, Math.max(view.y, r.y + r.h - (innerHeight - m.bottom) / z));
  goTo({ x, y, zoom: z });
}

export function goTo(to: typeof view, smooth = true, ms = TRIP): void {
  hooks.stopped();
  if (smooth && !still()) {
    trip = { from: { ...view }, to, start: performance.now(), ms };
  } else {
    trip = null;
    Object.assign(view, to);
  }
  tell("view", "paint");
}
export function stopTrip(): void {
  trip = null;
  hooks.stopped();
}

const talk = document.querySelector("#talk")!;
/** Space the controls take at each edge, so nothing important hides under them. */
export function margins(): { top: number; right: number; bottom: number; left: number } {
  const chat = innerHeight - talk.getBoundingClientRect().top + 22;
  return innerWidth < 720 ? { top: 76, right: 24, bottom: Math.max(110, chat), left: 24 } : { top: document.querySelector("#tabs")!.getBoundingClientRect().height ? 106 : 84, right: 64, bottom: Math.max(96, chat), left: document.querySelector("#dock")!.getBoundingClientRect().right + 34 };
}
function zoomFor(area: Rect): number {
  const m = margins();
  return Math.min((innerWidth - m.left - m.right) / Math.max(area.w, 1), (innerHeight - m.top - m.bottom) / Math.max(area.h, 1));
}

/** On a phone a wide board starts at its beginning, large enough to read. The rest is a swipe away. */
function readable(area: Rect): Rect {
  const least = 0.62, z = zoomFor(area);
  if (innerWidth >= 720 || z >= least || z < 0.16) return area;
  const m = margins(), w = Math.min(area.w, (innerWidth - m.left - m.right) / least), h = Math.min(area.h, (innerHeight - m.top - m.bottom) / least);
  return { x: area.x, y: area.y, w, h };
}
export function fit(smooth = true, area: Rect | null = seenOf(items.values()), most = 1.15): void {
  const to = aim(area, most);
  hooks.framed(to);
  goTo(to, smooth);
}
/** The view that shows an area as large as the window allows. */
export function aim(area: Rect | null, most = 1.15): typeof view {
  if (!area) return { x: -innerWidth / 2, y: -innerHeight / 2, zoom: 1 };
  const m = margins(), zoom = Math.max(0.08, Math.min(most, zoomFor(area)));
  return {
    x: area.x + area.w / 2 - (m.left + (innerWidth - m.left - m.right) / 2) / zoom,
    y: area.y + area.h / 2 - (m.top + (innerHeight - m.top - m.bottom) / 2) / zoom,
    zoom,
  };
}

export function zoomAt(x: number, y: number, zoom: number, smooth = false): void {
  // Towards a box with something in it there is no end: one goes in.
  const z = Math.max(0.05, Math.min(hooks.leads(x, y) ? 200 : 6, zoom));
  const [wx, wy] = toWorld(x, y);
  goTo({ x: wx - x / z, y: wy - y / z, zoom: z }, smooth);
}

let told = 0;
const tellView = () => send({ t: "view", x: Math.round(view.x), y: Math.round(view.y), w: Math.round(innerWidth / view.zoom), h: Math.round(innerHeight / view.zoom), inside: here.inside });
// What is pasted or grown from now on belongs there.
on("level", tellView);
on("view", () => {
  clearTimeout(told);
  told = window.setTimeout(() => {
    tellView();
    try {
      localStorage.setItem(`white-view ${pageId}`, JSON.stringify({ ...view, mine, inside: here.inside, level: here.level }));
    } catch { /* private window */ }
  }, 200);
});

hooks.opened = () => {
  try {
    const old = JSON.parse(localStorage.getItem(`white-view ${pageId}`) ?? "");
    if (items.size && old.mine && [old.x, old.y, old.zoom].every(Number.isFinite)) {
      mine = true;
      hooks.level(old.inside ?? null, old.level ?? 1);
      return goTo({ x: old.x, y: old.y, zoom: old.zoom }, false);
    }
  } catch { /* first visit */ }
  const all = seenOf(items.values());
  fit(false, all && readable(all));
};

// Boxes inside boxes: going in and out, and how many levels are open at once. Where somebody is belongs to them alone.
import { $, h, icon, keep, kept, narrow } from "./dom.ts";
import { LINES } from "./icons.ts";
import { between, nameOf, type Item, type Rect } from "./look.ts";
import { aim, fit, goTo, margins, overview, rebase, slideAll, still, stopTrip, takeView } from "./motion.ts";
import { all, app, around, boundsOf, fold, here, hooks, inner, isDeep, items, levelOf, on, opened, pieceOf, refold, select, sharersOf, sourceOf, tell, toWorld, version, view } from "./state.ts";
import { seenOf } from "./legend.ts";
import type { Route } from "./route.ts";
import { room } from "./unfold.ts";
import { originOf } from "./free.ts";

type View = typeof view;
/** How long it takes to go in, to come out, and to open a level. */
const FLY = 620, OPEN = 600;
/** One is in a box when it covers so much of the window, and out again below that. */
const IN = 0.8, OUT = 0.62;
/** Behind the last level there is no more. */
export const ALL = 1000;

// What is in a box, as it is seen from outside

export interface Inside {
  items: Map<string, Item>;
  bounds: Rect | null;
  /** Added by whoever draws it. */
  order?: Item[];
  ways?: Map<string, Route>;
}
const known = new Map<string, Inside>();
let of = -1;
/** What lies in a box, on its own level. Worked out once for each state of the board. */
export function insideOf(box: string): Inside {
  if (of !== version) known.clear(), (of = version);
  box = sourceOf(box);
  let i = known.get(box);
  if (!i) {
    const f = fold(all, box);
    known.set(box, (i = { items: f.items, bounds: around([...f.items.values()].filter((i) => i.kind !== "arrow")) }));
  }
  return i;
}
/** How the inside of a box is drawn in it: a point of the inside is at `x + px * scale`. */
export const roomOf = (box: Item) => room(box, insideOf(box.id).bounds);
/** A view of the level around a box, in the numbers of its inside, and the other way round. */
const into = (box: Item) => { const r = roomOf(box); return (v: View): View => ({ zoom: v.zoom * r.scale, x: (v.x - r.x) / r.scale, y: (v.y - r.y) / r.scale }); };
const outOf = (box: Item) => { const r = roomOf(box); return (v: View): View => ({ zoom: v.zoom / r.scale, x: r.x + v.x * r.scale, y: r.y + v.y * r.scale }); };
/** The view of the level around, for drawing what lies there behind. */
export const viewAround = (box: Item, v: View): View => outOf(box)(v);
/** The page itself, as seen from inside a box. */
export function levelItems(level: string | null): Inside {
  if (level) return insideOf(level);
  if (of !== version) known.clear(), (of = version);
  let i = known.get("");
  if (!i) known.set("", (i = { items: fold(all, null).items, bounds: null }));
  return i;
}

/** A thing in the numbers of the level it lies on: a piece of a drawing has the numbers of that. */
function onLevel(b: Item | undefined): Item | undefined {
  const d = b && all.get(pieceOf(b.id) ?? "");
  if (!d) return b;
  const [x, y] = originOf(d);
  return { ...b, x: b.x + x, y: b.y + y };
}
/** The boxes one is in, from the page inwards. */
export function way(to = here.inside): Item[] {
  const out: Item[] = [];
  for (let b = to ? all.get(to) : undefined; b && out.length < 200; b = b.inside ? all.get(b.inside) : undefined) out.unshift(b);
  return out;
}

/** By which box one went into an inside that several share. Without an entry it is the one that has it. */
const gates = new Map<string, string>();
/** The box one went in by, for an inside: that is where one comes out again. */
function gateOf(inside: string): Item | undefined {
  const by = all.get(gates.get(inside) ?? "");
  return by && sourceOf(by.id) === inside ? by : all.get(inside);
}
/** Where one is, as the box one went in by. */
const at = () => (here.inside ? gateOf(here.inside) : undefined);
/** The boxes one came through, from the page inwards. The way at the top says where that really is (`way`). */
export function trail(): Item[] {
  const out: Item[] = [];
  for (let b = at(); b && out.length < 200; b = b.inside ? gateOf(b.inside) : undefined) out.unshift(b);
  return out;
}

// Going in and out

/** How much of the window a box covers, with this view of the level it lies on. */
const share = (box: Rect, v: View) => Math.max((box.w * v.zoom) / innerWidth, (box.h * v.zoom) / innerHeight);
/** Where a flight ends, and for each box one is in, how small it may become before one is out of it. */
let landing: { goal: string | null; path: Item[]; view: View; pick?: string[] } | null = null;
const floors = new Map<string, number>();
/** How much of the wall of a box one sees when it covers so much of the window: none once one is well inside. */
export const wallOf = (box: Item, share: number): number => { const f = floors.get(box.id) ?? OUT; return 1 - between(f * 1.02, f * 1.24, share); };
/** The view one had before going into a box. */
const before = new Map<string, View>();

function change(to: string | null): void {
  here.inside = to;
  here.level = 1;
  here.open.clear();
  select([]);
  refold();
  drawLevels();
  tell("items", "level");
}
function goIn(box: Item): void {
  if (!landing) before.set(box.id, { ...view });
  rebase(into(box));
  floors.set(box.id, OUT);
  const real = sourceOf(box.id);
  if (real === box.id) gates.delete(real);
  else gates.set(real, box.id);
  change(real);
}
function goOut(): void {
  const box = at()!;
  rebase(outOf(box));
  change(box.inside);
}
/** After every move of the view: whoever comes near enough is in, whoever goes far enough is out. The picture stays the same. */
function settle(): void {
  if (opened.size || !app.ready || hooks.held() || !isDeep() && !here.inside) return;
  for (let k = 0; k < 40; k++) {
    const box = at(), goal = landing ? landing.path.map((i) => i.id) : null;
    if (box && !goal?.includes(box.id) && share(box, outOf(box)(view)) < (floors.get(box.id) ?? OUT)) {
      goOut();
      continue;
    }
    const [x, y] = toWorld(innerWidth / 2, innerHeight / 2);
    const next = [...items.values()].find((i) => (goal ? goal.includes(i.id) : inner.has(i.id)) && x >= i.x && y >= i.y && x <= i.x + i.w && y <= i.y + i.h && share(i, view) > IN);
    if (!next) return;
    goIn(next);
  }
}
on("view", settle);
hooks.landed = () => {
  if (!landing) return settle();
  const { path, view: to, pick } = landing;
  landing = null;
  // Rounding, or a very small window: what is left of the way is done at once.
  while (here.inside && !path.some((b) => b.id === at()?.id)) goOut();
  for (const b of path.slice(path.findIndex((b) => b.id === at()?.id) + 1)) goIn(b);
  Object.assign(view, to);
  const box = at();
  // A small inside does not fill a large window. One is in it all the same, until one goes away from it.
  if (box) floors.set(box.id, Math.min(OUT, share(box, outOf(box)(view)) * 0.8));
  if (pick) select(pick);
  tell("view");
};
hooks.stopped = () => (landing = null);
/** One stays in a box while what is in it is shown, however little of the window that takes. */
hooks.framed = (to) => {
  const box = at();
  if (box) floors.set(box.id, Math.min(floors.get(box.id) ?? OUT, share(box, outOf(box)(to)) * 0.8));
};
hooks.leads = (x, y) => {
  const [a, b] = toWorld(x, y);
  return [...items.values()].some((i) => inner.has(i.id) && a >= i.x && b >= i.y && a <= i.x + i.w && b <= i.y + i.h);
};
hooks.lost = () => {
  stopTrip();
  requestAnimationFrame(() => (fit(false), drawLevels()));
};

/** What one sees of a level when one comes to it. */
function whole(level: string | null): View {
  const r = seenOf((level === here.inside ? items : fold(all, level).items).values());
  if (!level) return aim(r);
  // At least as large as the room a box has, so that a single note is not huge. On a phone that would be too small to read.
  const b = r ?? { x: 0, y: 0, w: 0, h: 0 }, w = Math.max(b.w, narrow() ? 300 : 900), hi = Math.max(b.h, narrow() ? 420 : 520);
  return aim({ x: b.x + b.w / 2 - w / 2, y: b.y + b.h / 2 - hi / 2, w, h: hi });
}
/** Flies to a level, in or out, over as many others as there are between. `path`: the boxes one goes through. */
export function visit(goal: string | null, to: View = whole(goal), smooth = true, pick?: string[], path = way(goal)): void {
  if (opened.size) toLevel(1, false);
  takeView();
  if (!smooth || still()) {
    landing = { goal, path, view: to, pick };
    return hooks.landed();
  }
  // Where that is, in the numbers of the level one is on now: first out to a box both lie in, then in again.
  const mine = trail(), its = path, common = mine.filter((b, k) => its[k]?.id === b.id).length;
  let v = to;
  for (const b of its.slice(common).reverse()) v = outOf(b)(v);
  for (const b of mine.slice(common)) v = into(b)(v);
  goTo(v, true, FLY);
  landing = { goal, path, view: to, pick };
  drawLevels();
}
/** Shows items wherever they are, and chooses them if `pick`: goes there first if need be. */
export function showThem(ids: string[], most = 1, pick = false): boolean {
  const list = ids.map((id) => all.get(id)).filter((i): i is Item => !!i), room = (r: Rect): Rect => ({ x: r.x - 260, y: r.y - 180, w: r.w + 520, h: r.h + 360 });
  if (!list.length) return false;
  const seen = around(list.map((i) => (items.has(i.id) ? boundsOf(items.get(i.id)!) : null)).filter((r) => r !== null));
  if (seen && list.every((i) => items.has(i.id))) {
    if (pick) select(ids);
    takeView();
    fit(true, room(seen), most);
    return true;
  }
  // The level most of them are on.
  const homes = list.map((i) => (i.kind === "arrow" ? levelOf(all.get(i.from ?? i.to ?? "") ?? i) : levelOf(i)) ?? null), home = homes.sort((a, b) => homes.filter((h) => h === b).length - homes.filter((h) => h === a).length)[0]!;
  const there = around(list.filter((i) => i.kind !== "arrow" && levelOf(i) === home).map((i) => onLevel(i)!));
  visit(home, there ? aim(room(there), most) : whole(home), true, pick ? ids : undefined);
  return true;
}
/** Goes into a box, also one with nothing in it yet. By one that shares an inside one gets to the box that has it, and comes out again where one went in. */
export function enter(box: Item, to?: View): void {
  const real = sourceOf(box.id), mine = trail();
  // From where one is. Somebody who comes from elsewhere has the usual way there.
  const before_ = (box.inside ?? null) === here.inside ? mine : way(box.inside);
  visit(real, to ?? whole(real), true, undefined, [...before_, box]);
}
/** One level out. Pressed again on the way it is one more. */
export function leave(): boolean {
  const through = landing ? landing.path : trail(), box = through[through.length - 1];
  if (!box) return false;
  const to = box.inside, old = before.get(box.id);
  before.delete(box.id);
  // Back to what one saw, if that still shows the box one was in.
  visit(to, old && share(box, old) < IN && !narrow() ? old : whole(to), true, undefined, through.slice(0, -1));
  return true;
}

// Levels

/** Opens so many levels at once, where they stand. */
export function toLevel(n: number, smooth = true): void {
  landing = null;
  here.level = n;
  here.open.clear();
  glideTo(smooth);
}
/** Opens or closes one box where it stands. */
export function toggle(id: string): void {
  here.open.set(id, !opened.has(id));
  glideTo(true, id);
}
function glideTo(smooth: boolean, about?: string): void {
  const was = new Map([...items].map(([id, i]) => [id, { x: i.x, y: i.y, w: i.w, h: i.h }]));
  // What comes out of a box starts where one would have seen it in there.
  const rooms = new Map([...items.values()].filter((i) => inner.has(i.id) && !opened.has(i.id)).map((i) => [i.id, roomOf(i)]));
  refold();
  if (smooth) {
    slideAll(was, (i) => {
      let r: Rect = onLevel(all.get(i.id)!)!;
      for (let b = all.get(levelOf(i) ?? ""); b; b = b.inside ? all.get(b.inside) : undefined) {
        const t = rooms.get(b.id) ?? roomOf(b);
        r = { x: t.x + r.x * t.scale, y: t.y + r.y * t.scale, w: r.w * t.scale, h: r.h * t.scale };
        if (rooms.has(b.id)) return r;
      }
      return null;
    }, OPEN);
  }
  drawLevels();
  tell("items", "select", "level");
  const box = about ? items.get(about) : undefined;
  if (!smooth) return;
  if (!box) return overview();
  // The box this was about stays where it is, and moves only as far as it takes to see all of it.
  takeView();
  const old = was.get(box.id)!, m = margins(), z = view.zoom, room = { w: (innerWidth - m.left - m.right) / z, h: (innerHeight - m.top - m.bottom) / z };
  if (box.w > room.w || box.h > room.h) return goTo(aim(box, z), true, OPEN);
  const keep = (from: number, size: number, was: number, before: number, after: number, room: number) => Math.max(from + size - before - room, Math.min(from - before, was + after));
  goTo({
    x: keep(box.x, box.w, view.x, m.left / z, box.x + box.w / 2 - old.x - old.w / 2, room.w),
    y: keep(box.y, box.h, view.y, m.top / z, box.y + box.h / 2 - old.y - old.h / 2, room.h), zoom: z,
  }, true, OPEN);
}
hooks.level = (inside, level) => {
  if (inside && !all.has(inside)) return;
  here.inside = inside;
  here.level = [1, 2, 3, ALL].includes(level) ? level : 1;
  refold();
  for (const b of way()) floors.set(b.id, 0.3);
  drawLevels();
};
export function setPreview(on: boolean): void {
  here.preview = on;
  keep("preview", on ? "1" : "");
  drawLevels();
  tell("paint");
}
here.preview = kept("preview") === "1";

/** Escape: out of what is open, then out of the box. True when there was something to do. */
export function back(): boolean {
  if (opened.size) return toLevel(1), true;
  return leave();
}

// The way one came, and the switch for the levels

const path = $("#path"), levels = $("#levels");
let shown = "";
export function drawLevels(): void {
  const goal = landing ? landing.goal : here.inside, boxes = way(goal), also = goal ? sharersOf(goal).map((s) => nameOf(s) || "another box") : [], key = JSON.stringify([also, boxes.map((b) => [b.id, nameOf(b)]), app.title, here.level, [...here.open], opened.size, isDeep(), here.preview]);
  if (key === shown) return;
  shown = key;
  path.hidden = !boxes.length;
  document.body.classList.toggle("deep", !!boxes.length);
  $("#title").title = boxes.length ? "Back to the page" : "All boards (G)";
  // On a long way only its beginning and its end.
  const near = boxes.slice(narrow() ? -1 : -4);
  path.replaceChildren(
    h("button", { class: "up", "aria-label": "Out of this box", title: "Out of this box (Esc)", on: () => void back() }, icon("M12.2 4.5 6.7 10l5.5 5.5")),
    ...(near.length < boxes.length ? [h("i", {}, "...")] : []),
    ...near.flatMap((b, k) => [...(k || near.length < boxes.length ? [h("i", {}, "/")] : []), h("button", { ...(k === near.length - 1 ? { "aria-current": "location" } : {}), on: () => visit(b.id) }, nameOf(b) || "A box")]),
    ...(also.length ? [h("span", { class: "everywhere", title: `What is in here is in ${also.join(", ")} as well. A change counts for all of them.` }, `also in ${also[0]}${also.length > 1 ? ` and ${also.length - 1} more` : ""}`)] : []),
  );
  levels.hidden = !isDeep() || !inner.size;
  const button = (n: number, name: string, title: string) => h("button", { "aria-pressed": String(here.level === n && !here.open.size), title, "aria-label": title, on: () => toLevel(n) }, name);
  levels.replaceChildren(h("span", {}, "Levels"), button(1, "1", "Names only (1)"), button(2, "2", "Open every box once (2)"), button(3, "3", "Open two levels (3)"), button(ALL, "All", "Open everything (0)"),
    h("button", { class: "eye", "aria-pressed": String(here.preview), title: "Preview: a small picture of what is in a closed box", "aria-label": "Preview", on: () => setPreview(!here.preview) }, icon(LINES.eye)));
}
on(["items", "title"], drawLevels);
/** The number keys belong to the levels as soon as there are any. */
export const hasLevels = () => isDeep() && inner.size > 0;
/** Where something is on the screen, and how large one of its points is there, on whatever level it lies. For the tests. */
export function onScreen(id: string): [x: number, y: number, size: number] {
  const i = onLevel(all.get(id))!, its = way(levelOf(i)), mine = trail(), common = mine.filter((b, k) => its[k]?.id === b.id).length;
  let v = view as View;
  for (const b of mine.slice(common).reverse()) v = outOf(b)(v);
  for (const b of its.slice(common)) v = into(b)(v);
  return [(i.x - v.x) * v.zoom, (i.y - v.y) * v.zoom, v.zoom];
}

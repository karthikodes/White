// Walking through a board, for oneself or for others: one part after the other in the order one reads them, with nothing else
// on the screen. The parts are the sections and headings, the same as in a document. Without them it goes from step to step
// along the arrows.
import { $, close, h, icon, narrow, note, pop } from "./dom.ts";
import { canvas, overlay } from "./draw.ts";
import { extraKeys, pick, tool, type Tool } from "./input.ts";
import { enter, insideOf, visit } from "./levels.ts";
import { nameOf, outer, type Item, type Rect } from "./look.ts";
import { goTo, stopTrip, takeView } from "./motion.ts";
import { actions } from "./palette.ts";
import { read } from "./table.ts";
import { all, app, around, bottom, contents, has, here, inner, items, on, opened, pieceOf, select, tell, toWorld, view } from "./state.ts";

interface Stop {
  id: string;
  name: string;
  /** What it is about. Everything else steps back. Null: all of it. */
  ids: Set<string> | null;
  area: Rect;
  /** How large it may get. */
  most: number;
}
const root = document.documentElement, bar = $("#walk");
let list: Stop[] = [], at = 0, before: Tool = "select", full = false;
/** The level these are on, and the ones one came from, with the place one was at. */
let level: string | null = null, from: { level: string | null; list: Stop[]; at: number }[] = [];
export const walking = () => root.classList.contains("walking");

/** Row by row, each from left to right. The same rule as for documents. */
function reading(some: Item[]): Item[] {
  const rows: Item[][] = [], box = new Map(some.map((i) => [i, outer(i)]));
  for (const i of [...some].sort((a, b) => box.get(a)!.y - box.get(b)!.y || a.x - b.x)) {
    const r = box.get(i)!, row = rows.at(-1), f = row && box.get(row[0]!)!;
    if (f && Math.min(bottom(f), bottom(r)) - Math.max(f.y, r.y) > 0.5 * Math.min(f.h, r.h)) row.push(i);
    else rows.push([i]);
  }
  return rows.flatMap((row) => row.sort((a, b) => a.x - b.x));
}
/** Along the arrows: whatever nothing leads to first, and each of the others after the first one that leads to it. */
function along(some: Item[]): Item[] {
  const ids = new Map(some.map((i) => [i.id, i])), leads = new Map<string, string[]>(), led = new Set<string>(), out = new Set<Item>();
  for (const a of items.values()) if (a.kind === "arrow" && ids.has(a.from ?? "") && ids.has(a.to ?? "")) leads.set(a.from!, [...(leads.get(a.from!) ?? []), a.to!]), led.add(a.to!);
  const go = (first: Item) => {
    for (const next = [first]; next.length; ) {
      const i = next.shift()!;
      if (out.has(i)) continue;
      out.add(i);
      next.push(...some.filter((s) => leads.get(i.id)?.includes(s.id)));
    }
  };
  // One group after the other: all that hangs on a beginning, and rings from wherever one reads them first.
  for (const i of some) if (!led.has(i.id)) go(i);
  some.forEach(go);
  return [...out];
}
const words = (i: Item) => (i.kind === "table" ? read(i.text).name : nameOf(i)).replace(/\*\*|~~|==|`|\[([^\]]*)\]\([^)]*\)/g, "$1").split("\n")[0]!.trim();
/** With the arrows between them. */
const withArrows = (some: Item[]): Set<string> => {
  const ids = new Set(some.map((i) => i.id));
  for (const a of items.values()) if (a.kind === "arrow" && (a.from || a.to) && [a.from, a.to].every((e) => !e || ids.has(e))) ids.add(a.id);
  return ids;
};
function stops(): Stop[] {
  const solid = [...items.values()].filter((i) => !["arrow", "legend"].includes(i.kind) && !(i.inside && opened.has(i.inside)) && !pieceOf(i.id));
  if (!solid.length) return [];
  const held = new Set(solid.filter((i) => i.kind === "section").flatMap(contents).map((i) => i.id)), groups: { name: string; some: Item[] }[] = [];
  let open = false;
  for (const i of reading(solid.filter((i) => !held.has(i.id) && i.kind !== "pen"))) {
    const name = words(i), heads = i.kind === "text" && (i.size === "l" || i.size === "xl");
    if (name && (i.kind === "section" || i.kind === "table" || heads)) {
      // A heading holds what comes after it, up to the next part.
      groups.push({ name, some: [i, ...contents(i)] });
      open = heads;
    } else if (open) groups.at(-1)!.some.push(i);
    else groups.push({ name: "", some: [i, ...contents(i)] }), (open = true);
  }
  const all_: Stop = { id: "", name: here.inside ? words(all.get(here.inside)!) : app.title, ids: null, area: around(solid.map(outer))!, most: 1.4 };
  if (groups.filter((g) => g.name).length > 1) {
    return [all_, ...groups.map(({ name, some }) => ({ id: some[0]!.id, name: name || words(some[0]!), ids: withArrows(some), area: around(some.filter((i) => i.kind !== "arrow").map(outer))!, most: 1.9 }))];
  }
  const steps = along(reading(solid.filter((i) => i.kind !== "section" && i.kind !== "pen")));
  // As long as one can read all of it nothing moves, and one thing after the other lights up.
  const calm = viewOf(all_).zoom > 0.75;
  return [all_, ...steps.map((i, k) => ({ id: i.id, name: words(i), ids: withArrows(steps.slice(0, k + 1)), area: calm ? all_.area : outer(i), most: calm ? all_.most : 1.5 }))];
}

/** The view that shows a stop. Only the small bar at the bottom needs room. */
function viewOf(s: Stop): typeof view {
  const side = narrow() ? 18 : 64, top = narrow() ? 24 : 48, low = 104, w = innerWidth - 2 * side, high = innerHeight - top - low;
  const zoom = Math.max(0.05, Math.min(s.most, w / Math.max(s.area.w, 1), high / Math.max(s.area.h, 1)));
  return { x: s.area.x + s.area.w / 2 - (side + w / 2) / zoom, y: s.area.y + s.area.h / 2 - (top + high / 2) / zoom, zoom };
}
function show(move = true): void {
  const s = list[at];
  if (!s) return end();
  overlay.walk = s.ids;
  if (move) takeView(), goTo(viewOf(s), true, 620);
  bar.replaceChildren(
    h("button", { class: "round", "aria-label": "Back", title: "Back (\u2190)", disabled: at === 0 && !from.length, on: () => go(-1) }, icon("M12 4.5 6.5 10l5.5 5.5")),
    h("button", { class: "name", title: "All parts", on: (e: Event) => all_(e.currentTarget as HTMLElement) }, h("small", {}, `${at + 1} of ${list.length}`), h("b", { role: "status" }, s.name || "Something without words")),
    h("button", { class: "round yes", "aria-label": "Next", title: "Next (\u2192, or a click)", on: () => go(1) }, icon("M8 4.5 13.5 10 8 15.5")),
    ...(document.fullscreenEnabled ? [h("button", { class: "round", "aria-label": "Full screen", title: "Full screen (F)", on: fill }, icon("M4 8V4h4M12 4h4v4M16 12v4h-4M8 16H4v-4"))] : []),
    h("button", { class: "round", "aria-label": "End", title: "End (Esc)", on: end }, icon("M5.5 5.5l9 9M14.5 5.5l-9 9")),
  );
  tell("paint");
}
function all_(by: HTMLElement): void {
  pop(by, list.map((s, k) => h("button", { class: "row", ...(k === at ? { "aria-current": "step" } : {}), on: () => (close(), (at = k), show()) }, s.name || "Something without words", h("kbd", {}, String(k + 1)))), "above");
}
function go(by: number): void {
  close();
  if (at + by < 0) return void (from.length && out());
  // After the last one there is nothing: out of the box one is in, or the end.
  if (at + by >= list.length) return from.length ? out() : note("That was the last part. Esc ends it.", 2500);
  at += by;
  show();
}
/** Out of a box, to the place one went in from. */
function out(): void {
  const last = from.pop()!;
  [list, at, level] = [last.list, last.at, last.level];
  show(false);
  visit(level, viewOf(list[at]!));
}
function into(box: Item): void {
  from.push({ level: here.inside, list, at });
  overlay.walk = null;
  const area = insideOf(box.id).bounds;
  enter(box, area ? viewOf({ id: "", name: "", ids: null, area, most: 1.4 }) : undefined);
}
on("level", () => {
  if (!walking() || here.inside === level) return;
  // Also when somebody went in or out with two fingers.
  const k = from.findIndex((f) => f.level === here.inside), known = from[k];
  if (known) [list, at] = [known.list, known.at], from.splice(k);
  else [list, at] = [stops(), 0];
  level = here.inside;
  show(false);
});
on("items", () => {
  if (!walking() || here.inside !== level) return;
  // Somebody may work on it meanwhile. One stays where one is.
  const id = list[at]?.id;
  list = stops();
  at = Math.max(0, list.findIndex((s) => s.id === id));
  show(false);
});

export function walk(): void {
  if (walking()) return end();
  [list, at, level, from] = [stops(), 0, here.inside, []];
  if (list.length < 3) return note(list.length ? "There is only one thing here. Walking needs a few." : "There is nothing on the board yet.");
  close();
  select([]);
  before = tool.now;
  pick("hand");
  root.classList.add("walking");
  show();
  moved();
}
function end(): void {
  if (!walking()) return;
  close();
  overlay.walk = null;
  root.classList.remove("walking", "rests");
  if (full && document.fullscreenElement) void document.exitFullscreen();
  full = false;
  pick(before);
  stopTrip();
  tell("view", "paint", "level");
}
function fill(): void {
  if (document.fullscreenElement) return void document.exitFullscreen();
  full = true;
  root.requestFullscreen().catch(() => note("The browser did not allow it."));
}
addEventListener("resize", () => walking() && list[at] && goTo(viewOf(list[at]!), false));

const KEYS: Record<string, () => void> = {
  ArrowRight: () => go(1), ArrowDown: () => go(1), PageDown: () => go(1), " ": () => go(1), Enter: () => go(1),
  ArrowLeft: () => go(-1), ArrowUp: () => go(-1), PageUp: () => go(-1), Backspace: () => go(-1),
  Home: () => ((at = 0), show()), End: () => ((at = list.length - 1), show()),
  Escape: () => (from.length ? out() : end()), w: end, f: fill,
};
addEventListener("keydown", (e) => {
  if (!walking() || e.metaKey || e.ctrlKey || e.altKey || document.querySelector("dialog[open]")) return;
  const act = KEYS[e.key.length === 1 ? e.key.toLowerCase() : e.key];
  // In the list of parts, and on a button, the keys belong to that.
  const button = document.activeElement instanceof HTMLButtonElement && (e.key === " " || e.key === "Enter"), listed = !$("#pop").hidden && e.key === "Escape";
  if (e.key !== "Tab" && !button && !listed) e.stopImmediatePropagation();
  if (!act || button || listed) return;
  e.preventDefault();
  act();
}, true);

// A click goes on, on the left side back, and on a box with something in it into that. A drag moves the board.
let pressed: { x: number; y: number } | null = null;
canvas.addEventListener("pointerdown", (e) => (pressed = walking() && $("#pop").hidden && e.button === 0 ? { x: e.clientX, y: e.clientY } : null), true);
canvas.addEventListener("pointerup", (e) => {
  const p = pressed;
  pressed = null;
  if (!p || !walking() || Math.hypot(e.clientX - p.x, e.clientY - p.y) > 6) return;
  const [x, y] = toWorld(e.clientX, e.clientY), box = [...items.values()].find((i) => inner.has(i.id) && !opened.has(i.id) && has({ ...i, h: i.h + 14 }, x, y));
  if (box) into(box);
  else go(e.clientX < innerWidth * 0.25 ? -1 : 1);
});

// While nothing moves the bar steps back, too.
let rest: ReturnType<typeof setTimeout> | undefined;
function moved(): void {
  root.classList.remove("rests");
  clearTimeout(rest);
  if (walking()) rest = setTimeout(() => walking() && root.classList.add("rests"), 3000);
}
addEventListener("pointermove", moved);
addEventListener("pointerdown", moved, true);

extraKeys.w = walk;
actions.push({ name: "Walk through it", key: "W", also: "present slides show tour next section", run: walk });

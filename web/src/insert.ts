// Insert: everything that is not used every minute, in one drawer. Each says in a few words what one gets.
import { blank, onGrid, heightFor, type Item } from "./look.ts";
import { close, h, icon, pop } from "./dom.ts";
import { ART, LINES } from "./icons.ts";
import { newTable } from "./cells.ts";
import { startEditing } from "./edit.ts";
import { adding, pick, tool } from "./input.ts";
import { chooseFiles } from "./files.ts";
import { freeRoom } from "./more.ts";
import { arrive } from "./motion.ts";
import type { ChartKind } from "./chart.ts";
import { example, kindThings, kinds, openNumbers } from "./numbers.ts";
import { more } from "./palette.ts";
import { openTemplates } from "./templates.ts";
import { load, saved, tiles, type Saved } from "./styles.ts";
import { commit, newId, select, toWorld } from "./state.ts";

interface Thing {
  name: string;
  about: string;
  /** Other words somebody may look for. */
  also: string;
  art: string;
  /** Instead of a drawing. */
  picture?: () => HTMLElement;
  act: () => void;
}
const middle = () => toWorld(innerWidth / 2, innerHeight * 0.42);
/** Puts something new into free room near the middle of the screen, ready to be written over. */
function put(i: Item, least = 0): void {
  const [x, y] = middle();
  i.h = Math.max(heightFor(i), least);
  [i.x, i.y] = freeRoom(i.w, i.h, x, y);
  const gesture = newId("n");
  commit(adding([i]), gesture);
  arrive([i.id]);
  pick("select");
  select([i.id]);
  startEditing(i.id, { gesture });
}
const THINGS: Thing[] = [
  { name: "Template", about: "a ready form: plan, SWOT, roadmap", also: "framework form start kanban canvas retro", art: "M3 3.5h14v4H3zM3 10.5h6v6H3zM12 10.5h5v6h-5z", act: () => void openTemplates(by ?? document.querySelector<HTMLElement>('#dock [aria-label="Insert"]')!) },
  { name: "File", about: "a picture, a PDF, or any other", also: "picture image photo pdf document upload excel word csv", art: ART.picture!, act: () => chooseFiles() },
  { name: "Table", about: "rows and columns, also from a spreadsheet", also: "cells grid spreadsheet excel", art: ART.table!, act: () => sizes() },
  { name: "Section", about: "a frame with a name around things", also: "group frame area", art: ART.section!, act: () => pick("section") },
  { name: "Heading", about: "begins a new part of the board", also: "title words large", art: "M5 4v12M15 4v12M5 10h10", act: () => { pick("text"); tool.size = "l"; tool.changed(); } },
  { name: "Checklist", about: "a note with boxes to tick", also: "tasks todo", art: LINES.tasks, act: () => put({ ...blank(newId("n"), "note"), text: "[ ] ", w: 240 } as Item) },
  { name: "Chart", about: "numbers one can see, in nine kinds", also: "graph diagram numbers visual", art: "M3.5 16.500h13M5.500 13.500v-4M10 13.500v-9M14.500 13.500V7".replaceAll(".500", ".5"), act: () => charts() },
  { name: "Line", about: "divides the board", also: "divider rule across", art: "M2.500 10h15".replace(".500", ".5"), act: line },
];
function line(): void {
  const wide = innerWidth * 0.6, [x, y] = toWorld((innerWidth - wide) / 2, innerHeight * 0.42), to = toWorld((innerWidth + wide) / 2, 0)[0];
  const i = { ...blank(newId("a"), "arrow"), heads: "none", start: [onGrid(x), onGrid(y)], end: [onGrid(to), onGrid(y)] } as Item;
  commit(adding([i]));
  arrive([i.id]);
  pick("select");
  select([i.id]);
}

/** A new one in a saved style, as large as the one it was saved from. */
const styled = (s: Saved) => put({ ...blank(newId("n"), s.fields.kind ?? "box"), ...s.fields, w: s.w } as Item, s.h);
more.push(() => saved.map((s) => ({ name: `Insert: ${s.name}`, also: "new add style saved yours", run: () => styled(s) })));

let by: HTMLElement;
/** The drawer. Writing looks for a name, Enter takes the first. */
export function openInsert(button: HTMLElement): void {
  by = button;
  const find = h("input", { type: "search", placeholder: "What do you need?", "aria-label": "Find something to insert", spellcheck: false }) as HTMLInputElement, list = h("div", { class: "things" }), own = h("div", {});
  const show = () => {
    const q = find.value.trim().toLowerCase();
    const mine = tiles(saved.filter((s) => !q || `${s.name} style saved yours`.toLowerCase().includes(q)), (s) => { close(); styled(s); }, show);
    // Kinds of charts are found by their own names, and would only fill the drawer otherwise.
    const fits = [...THINGS, ...(q.length > 1 ? kindThings().map((k): Thing => ({ ...k, art: "", act: () => insertChart(k.kind) })) : [])].filter((t) => !q || `${t.name} ${t.also} ${t.about}`.toLowerCase().includes(q));
    list.replaceChildren(...fits.map((t) => h("button", { class: "thing", on: () => { close(); t.act(); } }, h("span", { class: "tile" }, t.picture ? t.picture() : icon(t.art)), h("span", {}, h("b", {}, t.name), h("small", {}, t.about)))),
      ...(fits.length || mine ? [] : [h("p", {}, "Nothing by that name yet.")]));
    own.replaceChildren(...(mine ? [mine] : []));
  };
  find.addEventListener("input", show);
  find.addEventListener("keydown", (e) => {
    if (e.key !== "Enter") return;
    // Or the key would write a new line into what it has just made.
    e.preventDefault();
    (own.querySelector("button") ?? list.querySelector("button"))?.click();
  });
  show();
  pop(button, [find, own, list], "above");
  // Another tab, or a file that somebody put there, may have made one since.
  const shown = saved;
  void load().then(() => saved !== shown && own.isConnected && show());
  if (matchMedia("(pointer: fine)").matches) find.focus({ preventScroll: true });
}
/** A new chart in the middle of the screen, and the first of its numbers ready to be written over. */
function insertChart(kind: ChartKind): void {
  const i = example(kind), gesture = newId("n");
  [i.x, i.y] = freeRoom(i.w, i.h, ...middle());
  commit(adding([i]), gesture);
  arrive([i.id]);
  pick("select");
  select([i.id]);
  openNumbers(i.id, { row: 1, column: 0, gesture });
}
/** All kinds of charts as small pictures. One comes with numbers that are ready to be written over. */
export function charts(): void {
  pop(by ?? document.querySelector<HTMLElement>('#dock [aria-label="Insert"]')!, [h("h2", {}, "Chart"), kinds((k) => { close(); insertChart(k); }), h("p", { class: "hint" }, "Or paste numbers from a spreadsheet")], "above", true);
}
/** A small table to point at: this many columns and rows. */
export function sizes(): void {
  const words = "Pick how many columns and rows", say = h("p", { class: "hint" }, words), list: HTMLElement[] = [];
  const show = (c: number, r: number) => {
    list.forEach((b, k) => b.classList.toggle("on", k % 8 < c && Math.floor(k / 8) < r));
    say.textContent = c ? `${c} columns, ${r} rows` : words;
  };
  for (let k = 0; k < 48; k++) {
    const [c, r] = [(k % 8) + 1, Math.floor(k / 8) + 1], b = h("button", { "aria-label": `${c} columns, ${r} rows`, on: () => { close(); newTable(c, r); } });
    b.addEventListener("pointerenter", () => show(c, r));
    b.addEventListener("focus", () => show(c, r));
    list.push(b);
  }
  const grid = h("div", { class: "size" }, ...list);
  grid.addEventListener("pointerleave", () => show(0, 0));
  pop(by ?? document.querySelector<HTMLElement>('#dock [aria-label="Insert"]')!, [grid, say, h("p", { class: "hint" }, "Or paste cells from a spreadsheet")], "above", true);
}
export const things = THINGS;

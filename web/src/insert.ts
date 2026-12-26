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
import { more } from "./palette.ts";
import { load, saved, tiles, type Saved } from "./styles.ts";
import { commit, newId, select, toWorld } from "./state.ts";

interface Thing {
  name: string;
  about: string;
  /** Other words somebody may look for. */
  also: string;
  art: string;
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
  { name: "File", about: "a picture, a PDF, or any other", also: "picture image photo pdf document upload excel word csv", art: ART.picture!, act: () => chooseFiles() },
  { name: "Table", about: "rows and columns, also from a spreadsheet", also: "cells grid spreadsheet excel", art: ART.table!, act: () => sizes() },
  { name: "Section", about: "a frame with a name around things", also: "group frame area", art: ART.section!, act: () => pick("section") },
  { name: "Heading", about: "begins a new part of the board", also: "title words large", art: "M5 4v12M15 4v12M5 10h10", act: () => { pick("text"); tool.size = "l"; tool.changed(); } },
  { name: "Checklist", about: "a note with boxes to tick", also: "tasks todo", art: LINES.tasks, act: () => put({ ...blank(newId("n"), "note"), text: "[ ] ", w: 240 } as Item) },
  { name: "Bars", about: "numbers as long as they are large", also: "chart graph numbers", art: "M4 5h6.500M4 10h12M4 15h9".replace(".500", ".5"), act: () => put({ ...blank(newId("t"), "table"), style: "bars", text: "\nThis month | 120\nLast month | 80\nGoal {aim} | 150", cols: [120, 240], w: 360 } as Item) },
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
    const fits = THINGS.filter((t) => !q || `${t.name} ${t.also} ${t.about}`.toLowerCase().includes(q));
    list.replaceChildren(...fits.map((t) => h("button", { class: "thing", on: () => { close(); t.act(); } }, h("span", { class: "tile" }, icon(t.art)), h("span", {}, h("b", {}, t.name), h("small", {}, t.about)))),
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

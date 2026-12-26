// One key to find an item by its words, or to do something by its name.
import { SHAPES, nameOf, type Item } from "./look.ts";
import { about } from "./files.ts";
import { fileOf, isPdf } from "./sharp.ts";
import { showThem } from "./levels.ts";
import { all, app } from "./state.ts";

export interface Action {
  name: string;
  key?: string;
  /** Other words somebody may type for it. */
  also?: string;
  /** Left out when this says no. */
  when?: () => boolean;
  run: () => void;
}
export const actions: Action[] = [];
/** What there is to do that changes while the page is open. */
export const more: (() => Action[])[] = [];

const dialog = document.querySelector<HTMLDialogElement>("#find")!;
const field = dialog.querySelector("input")!, list = dialog.querySelector("ul")!;
let hay: { i: Item; words: string; more: string; page?: string }[] = [];
let found: { name: string; hint: string; run: () => void }[] = [];
let at = 0;

/** Lower is better, -1 is no match: the whole, the start, the start of a word, somewhere, all words in any order. */
export function rank(words: string, q: string): number {
  if (words === q) return 0;
  const k = words.indexOf(q);
  if (k === 0) return 1;
  if (k > 0) return words.includes(` ${q}`) ? 2 : 3;
  return q.includes(" ") && q.split(/\s+/).every((p) => words.includes(p)) ? 4 : -1;
}

export function search(q: string, most = 9): typeof found {
  q = q.trim().toLowerCase();
  const out: { r: number; long: number; name: string; hint: string; run: () => void }[] = [];
  for (const a of [...actions, ...more.flatMap((m) => m())]) {
    if (a.when && !a.when()) continue;
    const r = q ? Math.max(rank(a.name.toLowerCase(), q), a.also && rank(a.also, q) >= 0 ? 3 : -1) : 0;
    if (r >= 0) out.push({ r: r + (q ? 0.5 : 0), long: 0, name: a.name, hint: a.key ?? "", run: a.run });
  }
  if (q) {
    for (const h of hay) {
      const r = rank(h.words, q), m = r < 0 ? rank(h.more, q) : -1;
      if (r >= 0 || m >= 0) out.push({ r: r >= 0 ? r : 5, long: h.words.length, name: h.page ? near(h.page, h.words, q) : h.i.text.replace(/\s+/g, " "), hint: h.more.split("|")[0]!, run: () => show(h.i) });
    }
    out.sort((a, b) => a.r - b.r || a.long - b.long);
  }
  return out.slice(0, most);
}
/** The part of a page where the words stand. */
function near(page: string, low: string, q: string): string {
  const at = Math.max(0, low.indexOf(q.split(/\s+/)[0]!) - 30);
  return `${at ? "..." : ""}${page.slice(at, at + 110).trim()}`;
}
/** What is written on the pages of a PDF is found, too. It is read the first time somebody searches. */
async function addPages(): Promise<void> {
  const sheets = [...all.values()].filter((i) => i.kind === "image" && isPdf(i.src));
  for (const file of new Set(sheets.map((i) => fileOf(i.src)[0]))) {
    const k = await about(file, true);
    for (const i of sheets) {
      const [f, n] = fileOf(i.src), page = f === file ? k?.words?.[n - 1]?.replace(/\s+/g, " ") : "";
      if (page) hay.push({ i, words: page.toLowerCase(), more: `page ${n} of a PDF|`, page });
    }
  }
  if (sheets.length && dialog.open && field.value) draw();
}
function show(i: Item): void {
  // Near enough to read it, with what is around it.
  showThem([i.id], 1, true);
}

function draw(): void {
  found = search(field.value);
  at = Math.min(at, Math.max(0, found.length - 1));
  list.replaceChildren(...found.map((f, k) => {
    const row = document.createElement("li");
    row.id = `find-${k}`;
    row.role = "option";
    row.ariaSelected = String(k === at);
    const name = document.createElement("span"), hint = document.createElement("small");
    name.textContent = f.name;
    hint.textContent = f.hint;
    row.append(name, hint);
    row.onpointermove = () => k !== at && ((at = k), draw());
    row.onclick = () => run(k);
    return row;
  }));
  field.setAttribute("aria-activedescendant", found.length ? `find-${at}` : "");
  dialog.classList.toggle("none", !found.length);
}
function run(k: number): void {
  const f = found[k];
  if (!f) return;
  dialog.close();
  f.run();
}
export function openPalette(): void {
  if (dialog.open) return dialog.close();
  hay = [...all.values()].filter((i) => i.text && i.kind !== "legend").map((i) => ({
    i, words: i.text.toLowerCase().replace(/\s+/g, " "),
    more: `${i.meaning ?? (i.kind === "box" && i.shape !== SHAPES[0] ? (i.shape === "cylinder" ? "database" : i.shape) : i.kind)}${i.done ? ", done" : ""}${i.inside ? `, in ${nameOf(all.get(i.inside) ?? i)}` : ""}| ${i.kind}`,
  }));
  void addPages();
  field.value = "";
  at = 0;
  dialog.showModal();
  draw();
}
field.addEventListener("input", () => ((at = 0), draw()));
dialog.addEventListener("keydown", (e) => {
  e.stopPropagation();
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (step && found.length) {
    e.preventDefault();
    at = (at + step + found.length) % found.length;
    draw();
  } else if (e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    run(at);
  } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    dialog.close();
  }
});
dialog.addEventListener("pointerdown", (e) => e.target === dialog && dialog.close());
dialog.addEventListener("close", () => !app.editing && document.activeElement?.tagName !== "TEXTAREA" && document.querySelector<HTMLElement>("#board")!.focus({ preventScroll: true }));
addEventListener("keydown", (e) => {
  if (dialog.open || !(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey || e.key.toLowerCase() !== "k") return;
  e.preventDefault();
  e.stopPropagation();
  openPalette();
}, true);

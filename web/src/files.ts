// Everything that comes in from outside: pictures, PDFs, tables, words, links, and any other file as a card that opens
// it. One door, and it never says nothing.
import { blank, heightFor, up, type Item, type Point } from "./look.ts";
import { close, h, note, pop } from "./dom.ts";
import { fitted } from "./edit.ts";
import { adding, pick } from "./input.ts";
import { api, post } from "./key.ts";
import { freeRoom } from "./more.ts";
import { arrive, fit, reveal, takeView } from "./motion.ts";
import { safe } from "./rich.ts";
import { fileOf, isPdf } from "./sharp.ts";
import { text, usual } from "./table.ts";
import { app, around, ask, commit, contents, hooks, items, me, newId, select, selection, tell, toWorld, touches } from "./state.ts";

const LARGEST = 200 << 20;
/** So many letters fit into a note, and so many rows into a table one still wants to look at. */
const LETTERS = 4000, ROWS = 100, COLUMNS = 20;
/** Pages of a PDF: so many come at first, this wide. */
const FIRST = 10, PAGE = 288, GAP = 24;

export const size = (bytes: number) => (bytes < 1000 ? `${bytes} bytes` : bytes < 1e6 ? `${Math.round(bytes / 1000)} KB` : `${(bytes / 1e6).toFixed(bytes < 1e7 ? 1 : 0)} MB`);
const endOf = (name: string) => name.match(/\.(\w{1,8})$/)?.[1]?.toLowerCase() ?? "";
const stem = (name: string) => name.replace(/\.\w{1,8}$/, "").slice(0, 200) || name;
/** What people call a kind of file, and its icon. */
const KINDS: [ends: string, name: string, icon: string][] = [
  ["xls xlsx xlsm", "Excel", "sheet"], ["csv tsv", "Table", "sheet"], ["numbers", "Numbers", "sheet"], ["ods", "Spreadsheet", "sheet"], ["doc docx", "Word", "file"], ["pages", "Pages", "file"],
  ["odt rtf", "Document", "file"], ["ppt pptx", "PowerPoint", "slides"], ["key", "Keynote", "slides"], ["odp", "Slides", "slides"], ["pdf", "PDF", "file"], ["txt md", "Text", "file"],
  ["zip gz tar rar 7z", "Archive", "archive"], ["mp3 m4a wav aac flac", "Sound", "music"], ["mp4 mov webm mkv avi", "Video", "video"], ["png jpg jpeg gif webp heic svg tif tiff psd ai", "Picture", "image"],
  ["js ts py rs go c cpp java rb sh json yaml yml toml html css", "Code", "code"],
];
const kindOf = (end: string): [name: string, icon: string] => {
  const k = KINDS.find(([ends]) => ends.split(" ").includes(end));
  return k ? [k[1], k[2]] : [end ? `${end.toUpperCase()} file` : "File", "file"];
};

interface Kept {
  src: string;
  kind: "picture" | "pdf" | "text" | "file";
  pages: [w: number, h: number][];
  size: number;
  heavy: number | null;
}
let warned = false;
async function keep(f: File): Promise<Kept | null> {
  if (f.size > LARGEST) return note(`"${f.name}" is ${size(f.size)}. ${size(LARGEST)} is the most.`, 8000), null;
  if (!f.size) return note(`"${f.name}" is empty.`), null;
  const r = await api("/files", { method: "POST", body: f }, { name: f.name }).catch(() => null);
  if (!r) return note(app.linked ? `"${f.name}" could not be read. If it is a folder, bring in what is in it.` : "Not connected to the board program, so files cannot come in now.", 8000), null;
  if (!r.ok) return note(await r.text(), 8000), null;
  const k = (await r.json()) as Kept;
  if (k.heavy && !warned) {
    warned = true;
    note(`The files of this board are ${size(k.heavy)} together. That is a lot to copy, send or keep in Git.`, 10_000);
  }
  return k;
}

/** Brings one kind of thing onto the board, as one step to undo. */
class Coming {
  readonly gesture = newId("f");
  readonly made: string[] = [];
  /** Worth a look at once: the view goes there. */
  large = false;
  put(list: Item[], show = list[0]!): void {
    commit(adding(list), this.gesture);
    arrive(list.map((i) => i.id));
    this.made.push(show.id);
  }
  /** A thing of its own in the nearest free room. */
  beside(i: Item, at: Point): Item {
    [i.x, i.y] = freeRoom(i.w, i.h, ...at);
    return i;
  }
  done(): void {
    if (!this.made.length) return;
    pick("select");
    select(this.made);
    const r = around(this.made.map((id) => items.get(id)).filter((i) => i !== undefined));
    if (!this.large || !r) return reveal(this.made);
    takeView();
    fit(true, { x: r.x, y: r.y - 24, w: r.w, h: r.h + 24 }, 1);
  }
}

async function picture(f: File, k: Kept, at: Point, go: Coming): Promise<void> {
  const as = await measure(k.src, f);
  // One that nobody can read is still a file.
  if (!as) return card(f.name, k, at, go);
  const [w, h] = as;
  // At a good size: small ones as they are, large ones so that one sees all of them.
  const s = Math.min(1, 480 / Math.max(w, h)) || 1;
  const i = { ...blank(newId("i"), "image"), src: k.src, w: Math.max(24, Math.round(w * s)), h: Math.max(24, Math.round(h * s)) } as Item;
  // Its name helps to find it, for people and for agents. A pasted one has none.
  i.text = /^image\.\w+$/.test(f.name) ? "" : f.name.slice(0, 200);
  go.put([go.beside(i, at)]);
}
async function measure(src: string, f: File): Promise<Point | null> {
  const url = URL.createObjectURL(/\.(svg|jpg)$/.test(src) && !f.type.includes("svg") && !f.type.includes("jpeg") ? await (await api(`/files/${src}`)).blob() : f);
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    return [img.naturalWidth || 300, img.naturalHeight || 200];
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(url);
  }
}

/** A card: the name, what kind and how large, and the file behind it. */
function card(name: string, k: { src: string; size: number }, at: Point, go: Coming): void {
  const [what, icon] = kindOf(endOf(name) || endOf(k.src));
  const i = { ...blank(newId("f"), "box"), text: `${name.replace(/\s+/g, " ").slice(0, 120)}\n${what}, ${size(k.size)}`, icon, src: k.src, w: 192 } as Item;
  Object.assign(i, fitted(i, true));
  go.put([go.beside(i, at)]);
}

// Pages

const page = (src: string, n: number, [w, h]: [number, number], x: number, y: number) =>
  ({ ...blank(newId("p"), "image"), src: `${src}#${n}`, text: `Page ${n}`, x, y, w: PAGE, h: Math.max(24, Math.round((PAGE * h) / w)) }) as Item;
const tall = (pages: [number, number][]) => Math.max(...pages.map(([w, h]) => Math.round((PAGE * h) / w)));
/** How pages stand in their section: so many beside each other that one sees them as large as the window allows. */
class Sheet {
  readonly beside: number;
  readonly count: number;
  readonly high: number;
  constructor(count: number, high: number) {
    [this.count, this.high] = [count, high];
    const fits = (n: number) => Math.min((innerWidth - 60) / this.wide(n), (innerHeight - 220) / this.tall(n));
    this.beside = Array.from({ length: count }, (_, k) => k + 1).reduce((best, n) => (fits(n) > fits(best) ? n : best), 1);
  }
  private wide = (n: number) => GAP + n * (PAGE + GAP);
  private tall = (n: number) => GAP + Math.ceil(this.count / n) * (this.high + GAP);
  get w(): number { return up(this.wide(this.beside), 12); }
  get h(): number { return up(this.tall(this.beside), 12); }
  at(n: number, x: number, y: number): Point {
    return [x + GAP + ((n - 1) % this.beside) * (PAGE + GAP), y + GAP + Math.floor((n - 1) / this.beside) * (this.high + GAP)];
  }
}

function pdf(f: File, k: Kept, at: Point, go: Coming): void {
  const count = k.pages.length;
  known.set(k.src, { pages: k.pages, words: null });
  go.large = true;
  if (count === 1) return go.put([go.beside({ ...page(k.src, 1, k.pages[0]!, 0, 0), text: f.name.slice(0, 200) }, at)]);
  const first = k.pages.slice(0, FIRST), sheet = new Sheet(first.length, tall(first));
  const s = go.beside({ ...blank(newId("s"), "section"), text: f.name.slice(0, 200), w: sheet.w, h: sheet.h } as Item, at);
  go.put([s, ...first.map((p, n) => page(k.src, n + 1, p, ...sheet.at(n + 1, s.x, s.y)))]);
  if (count > FIRST) note(`The first ${FIRST} of ${count} pages are here.`, 14_000, [`Show all ${count}`, () => showAll(s.id, k.src)]);
}
interface Known {
  pages: [number, number][];
  /** Read when somebody searches. */
  words: string[] | null;
}
const known = new Map<string, Known | null>();
/** The pages of a PDF and what is written on them. `null` until the program has answered, or when the file is gone. */
export async function about(file: string, words = false): Promise<Known | null> {
  const k = known.get(file);
  if (k && (k.words || !words)) return k;
  const r = await api("/files/words", {}, { name: file }).catch(() => null), a = r?.ok ? ((await r.json()) as Known) : null;
  known.set(file, a);
  return a;
}
/** The PDF that is chosen, and how many of its pages are not on the board. */
export function pagesOf(list: Item[]): { file: string; section: string | null; all: number; missing: number } | null {
  const [one] = list, inside = one?.kind === "section" && list.length === 1 ? contents(one) : list;
  const sheets = inside.filter((i) => i?.kind === "image" && isPdf(i.src)), file = sheets[0] && fileOf(sheets[0].src)[0];
  if (!file || (one!.kind !== "section" && list.length > 1) || !sheets.every((i) => fileOf(i.src)[0] === file)) return null;
  const k = known.get(file);
  if (k === undefined) void about(file).then(() => tell("select"));
  if (!k) return null;
  const s = one!.kind === "section" ? one! : [...items.values()].find((s) => s.kind === "section" && contents(s).includes(one!));
  const there = new Set([...items.values()].filter((i) => fileOf(i.src)[0] === file).map((i) => fileOf(i.src)[1]));
  return { file, section: s?.id ?? null, all: k.pages.length, missing: k.pages.length - there.size };
}
/** All pages in one section, which moves if something is in the way of its new size. What somebody put between the pages
 * stays where it is, and the new pages come below. */
export async function showAll(section: string | null, file: string): Promise<void> {
  const k = await about(file);
  if (!k) return note("This PDF is not beside the board any more.");
  const go = new Coming(), one = [...items.values()].find((i) => fileOf(i.src)[0] === file), all = new Sheet(k.pages.length, tall(k.pages));
  let s = items.get(section ?? "");
  if (!s) {
    s = go.beside({ ...blank(newId("s"), "section"), text: file.replace(/-\w{8}(\.pdf)$/, "$1").replaceAll("-", " "), w: all.w, h: all.h } as Item, one ? [one.x + all.w / 2, one.y + all.h / 2] : toWorld(innerWidth / 2, innerHeight / 2));
    go.put([s]);
  }
  const mine = contents(s), ids = new Set([s.id, ...mine.map((i) => i.id)]), there = new Map(mine.filter((i) => fileOf(i.src)[0] === file).map((i) => [fileOf(i.src)[1], i]));
  // Only its pages in it: they are laid out anew, all together.
  const only = mine.every((i) => there.get(fileOf(i.src)[1]) === i), missing = k.pages.map((_, n) => n + 1).filter((n) => !there.has(n));
  const low = only ? 0 : Math.max(...mine.map((i) => i.y + i.h - s!.y)), sheet = only ? all : new Sheet(missing.length, tall(k.pages));
  const now = { ...s, w: only ? sheet.w : Math.max(s.w, sheet.w), h: up(low + sheet.h, 12) };
  const blocked = [...items.values()].some((i) => i.kind !== "arrow" && !ids.has(i.id) && touches(i, now));
  const [x, y] = blocked ? freeRoom(now.w, now.h, now.x + now.w / 2, now.y + now.h / 2, ids) : [s.x, s.y], [dx, dy] = [x - s.x, y - s.y];
  const place = (n: number) => sheet.at(only ? n : missing.indexOf(n) + 1, x, y + low);
  commit([
    { set: s.id, to: { x, y, w: now.w, h: now.h } },
    ...mine.filter((i) => i.kind !== "arrow").map((i) => { const [px, py] = only ? place(fileOf(i.src)[1]) : [i.x + dx, i.y + dy]; return { set: i.id, to: { x: px, y: py } }; }),
  ], go.gesture);
  const more = missing.map((n) => page(file, n, k.pages[n - 1]!, ...place(n)));
  if (more.length) commit(adding(more), go.gesture), arrive(more.map((i) => i.id));
  go.large = true;
  go.made.push(s.id);
  go.done();
}

// Words and tables: what should they become?

const WORDS = /^(txt|text|md|markdown|csv|tsv)$/;
const isWords = (f: File) => f.size < 2 << 20 && (WORDS.test(endOf(f.name)) || (!endOf(f.name) && f.type.startsWith("text/")));

/** Cells separated by commas, semicolons or tabs, with quotes around those that hold one. */
export function cellsOf(words: string): string[][] {
  const head = words.split("\n", 1)[0]!, by = ["\t", ";", ","].map((c) => [c, head.split(c).length] as const).sort((a, b) => b[1] - a[1])[0]![0];
  const rows: string[][] = [[""]];
  let quoted = false;
  for (let k = 0; k < words.length; k++) {
    const c = words[k]!, row = rows.at(-1)!;
    if (quoted) {
      if (c === '"' && words[k + 1] === '"') row[row.length - 1] += words[++k];
      else if (c === '"') quoted = false;
      else row[row.length - 1] += c;
    } else if (c === '"' && !row.at(-1)) quoted = true;
    else if (c === by) row.push("");
    else if (c === "\n") rows.push([""]);
    else if (c !== "\r") row[row.length - 1] += c;
  }
  return rows.filter((r) => r.some((c) => c.trim()));
}
type Way = "table" | "note" | "boxes" | "file";
function ways(name: string, words: string): [Way, string, string][] {
  const out: [Way, string, string][] = [], rows = /^(csv|tsv)$/.test(endOf(name)) ? cellsOf(words) : [];
  if (rows.length > 1 && rows[0]!.length > 1) out.push(["table", "As a table", `${rows.length} rows, ${rows[0]!.length} columns`]);
  if (!rows.length && /^\s*(graph|flowchart)\s|-->|->|^\s*\|.*\|\s*$|^\s*([-*+]|\d+[.)])\s.*\n\s*([-*+]|\d+[.)])\s/m.test(words)) out.push(["boxes", "As boxes and arrows", "lists, steps and charts are drawn"]);
  out.push(["note", "As a note", words.length > LETTERS ? "its beginning, and the file beside it" : "its words"]);
  out.push(["file", "As a file", "a card that opens it"]);
  return out;
}
/** Asks once, at the place where it was dropped. */
function choose(files: File[], first: string, at: Point): Promise<Way | null> {
  const spot = document.querySelector<HTMLElement>("#spot")!, [x, y] = hooks.toScreen(at);
  Object.assign(spot.style, { left: `${x}px`, top: `${y}px` });
  return new Promise((done) => {
    const list = ways(files[0]!.name, first).map(([way, name, more]) => h("button", { class: "row", on: () => { done(way); close(); } }, h("span", { class: "both" }, name, h("small", {}, files.length > 1 && way === "table" ? "each its own" : more))));
    pop(spot, [h("h2", {}, files.length > 1 ? `${files.length} files with words` : files[0]!.name), ...list], "below", true);
    list[0]!.focus();
    // Closed without an answer: the person thought again.
    new MutationObserver((_, o) => { if (document.querySelector<HTMLElement>("#pop")!.hidden) o.disconnect(), done(null); }).observe(document.querySelector("#pop")!, { attributes: true, attributeFilter: ["hidden"] });
  });
}
async function wordsIn(f: File, words: string, way: Way, at: Point, go: Coming): Promise<void> {
  const whole = async () => { const k = await keep(f); if (k) card(f.name, k, at, go); };
  if (way === "file") return whole();
  if (way === "boxes" && app.linked) {
    const a = await ask({ t: "paste", text: words, x: at[0], y: at[1] });
    if (!a.words) return void go.made.push(...a.made);
    note("There was nothing to draw in it, so it became a note.");
  }
  if (way === "table") {
    const rows = cellsOf(words), wide = Math.min(COLUMNS, Math.max(...rows.map((r) => r.length)));
    const shown = rows.slice(0, ROWS + 1).map((r) => Array.from({ length: wide }, (_, k) => r[k] ?? ""));
    const i = { ...blank(newId("t"), "table"), text: text(stem(f.name), shown) } as Item;
    i.cols = usual(i);
    i.w = i.cols.reduce((a, b) => a + b, 0);
    i.h = heightFor(i);
    go.put([go.beside(i, at)]);
    if (rows.length <= ROWS + 1 && rows.every((r) => r.length <= COLUMNS)) return;
    note(`The first ${Math.min(rows.length - 1, ROWS)} of ${rows.length - 1} rows${wide === COLUMNS ? ` and ${COLUMNS} columns` : ""} are in the table. All of it is in the file beside it.`, 9000);
    return whole();
  }
  go.put([go.beside(noteOf(words), at)]);
  if (words.trim().length > LETTERS) await whole();
}
export function noteOf(words: string): Item {
  const t = words.trim(), i = { ...blank(newId("n"), "note"), text: t.length > LETTERS ? `${t.slice(0, LETTERS - 3)}...` : t, w: t.length > 160 ? 288 : 192 } as Item;
  i.h = Math.max(72, up(heightFor(i), 24));
  return i;
}
/** Words that were pasted or dropped: a drawing if they are one, a link, or a note. */
export async function takeWords(words: string, at: Point, title = ""): Promise<void> {
  const go = new Coming();
  if (safe(words) && !/\s/.test(words)) link(words, title, at, go);
  else {
    const a = app.linked ? await ask({ t: "paste", text: words, x: at[0], y: at[1] }) : { words: true };
    if (!a.words) {
      if (a.problems) note(a.problems === 1 ? "One line could not be read." : `${a.problems} lines could not be read.`);
      go.made.push(...a.made);
    } else {
      go.put([go.beside(noteOf(words), at)]);
      if (words.trim().length > LETTERS) {
        const f = new File([words], "Pasted words.txt"), k = await keep(f);
        if (k) card(f.name, k, at, go), note("A note holds the beginning. All of it is in the file beside it.", 8000);
      }
    }
  }
  go.done();
}
/** An address as a card with a name and where it leads. Nothing is fetched, so the name comes from the address. */
function link(address: string, title: string, at: Point, go: Coming): void {
  const u = new URL(address), host = u.host.replace(/^www\./, "");
  const last = decodeURIComponent(u.pathname.split("/").filter(Boolean).at(-1) ?? "").replace(/\.\w{2,5}$/, "").replace(/[-_+]+/g, " ").trim();
  const said = /[a-z]{3}/i.test(last) && !/^[\da-f ]{12,}$/i.test(last) ? last[0]!.toUpperCase() + last.slice(1) : host;
  const name = (title.replace(/\s+/g, " ").replace(/[[\]]/g, "").trim() || said).slice(0, 80);
  const i = { ...blank(newId("l"), "box"), text: `[${name}](${address})\n${host}`, icon: "globe", w: 192 } as Item;
  Object.assign(i, fitted(i, true));
  go.put([go.beside(i, at)]);
}

/** Everything that is dropped, pasted or chosen comes in here. */
export async function bring(files: File[], at: Point): Promise<void> {
  const go = new Coming(), spot: Point = [...at];
  const slow = setTimeout(() => note(files.length > 1 ? `Bringing in ${files.length} files` : `Bringing in ${files[0]!.name}`, 2500), 700);
  const words = files.filter(isWords), rest = files.filter((f) => !words.includes(f));
  for (const f of rest) {
    const k = await keep(f);
    if (!k) continue;
    if (k.kind === "picture") await picture(f, k, spot, go);
    else if (k.kind === "pdf") pdf(f, k, spot, go);
    else card(f.name, k, spot, go);
  }
  clearTimeout(slow);
  if (words.length) {
    const all = await Promise.all(words.map((f) => f.text().catch(() => ""))), way = await choose(words, all[0]!, at);
    if (way) for (const [n, f] of words.entries()) await wordsIn(f, all[n]!, way, spot, go);
  }
  go.done();
}
export function chooseFiles(): void {
  const f = Object.assign(document.createElement("input"), { type: "file", multiple: true });
  f.onchange = () => void bring([...f.files!], toWorld(innerWidth / 2, innerHeight / 2));
  f.click();
}
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", (e) => {
  e.preventDefault();
  const d = e.dataTransfer, at = toWorld(e.clientX, e.clientY);
  const folders = new Set([...(d?.items ?? [])].map((i) => i.webkitGetAsEntry?.()).filter((f) => f?.isDirectory).map((f) => f!.name)), files = [...(d?.files ?? [])].filter((f) => !folders.has(f.name));
  for (const name of folders) note(`"${name}" is a folder. Open it and bring in what is in it.`, 8000);
  if (files.length) return void bring(files, at);
  const words = d?.getData("text/plain").trim();
  if (words) void takeWords(words, at, titleIn(d!.getData("text/html"), words));
  else if (!folders.size) note("There was nothing in it that a board can hold.");
});
/** The name a link had where it came from. */
export function titleIn(html: string, address: string): string {
  const a = html && new DOMParser().parseFromString(html, "text/html").querySelector("a[href]"), t = a ? a.textContent!.trim() : "";
  return t === address ? "" : t;
}

/** Opens the file behind an item with what this computer has for it. */
export async function openFile(i: Item): Promise<void> {
  try {
    const { opened } = await post("/files/open", { src: i.src, conn: me.conn });
    if (!opened) note("It is shown in its folder. Files of this kind could do something by being opened, so that is up to you.", 8000);
  } catch (e) {
    note(app.linked ? (e as Error).message : "Not connected to the board program.");
  }
}
/** Items copied on another board bring their files along. False when that failed. */
export async function fetchFrom(from: string, list: Item[]): Promise<boolean> {
  const names = [...new Set(list.map((i) => i.src).filter(Boolean))];
  if (!names.length) return true;
  return post("/files/from", { from, names, conn: me.conn }).then(() => true, (e) => (note((e as Error).message), false));
}
/** A card that is chosen alone, with a file behind it. */
export const fileChosen = (): Item | null => {
  const i = selection.size === 1 ? items.get([...selection][0]!) : undefined;
  return i?.src ? i : null;
};

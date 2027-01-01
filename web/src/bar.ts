// The bar at what is selected: its own buttons, with words.
import { isDate, readFacts } from "./facts.ts";
import { isPlain, letters as lettersOf, penOf, penWords } from "./free.ts";
import { COLORS, ICONS, ICON_WORDS, LOOK, MEANINGS, SHAPES, STATES, fontSize, nameOf, type Font, type Item, type Kind, type Meaning, type Shape, type Size, type State, type Style } from "./look.ts";
import { $, CMD, close, h, html, icon, narrow, pop, row, type Child, type Side } from "./dom.ts";
import { LINES, SHAPE_ICONS } from "./icons.ts";
import { NO, YES, decide } from "./maybe.ts";
import { chat } from "./chat.ts";
import { addColumn, addRow, colorOf, paintLine, removeColumn, removeRow } from "./cells.ts";
import { at as cell } from "./table.ts";
import { hasNumbers, isChart } from "./chart.ts";
import { buttons, kindPop, numbersOpen, openNumbers } from "./numbers.ts";
import { swatch } from "./dock.ts";
import { listed, mark, restyle, startEditing } from "./edit.ts";
import { boxUp, duplicate, isBusy, join, ownInside, removeChosen, restack, shareInside, takeOutOf, toggleDone, tool, lineable, lineUp, type Edge } from "./input.ts";
import { enter, toggle } from "./levels.ts";
import { openFile, pagesOf, showAll } from "./files.ts";
import { copyLines, tidying } from "./more.ts";
import { isPdf } from "./sharp.ts";
import { saved, saveStyle, tiles } from "./styles.ts";
import { openExport } from "./takeout.ts";
import { shownRect } from "./motion.ts";
import { meansNow, sayMeans } from "./legend.ts";
import { badgeOf, chipInks, faceOf, inLine, paint, tone, wash } from "./paint.ts";
import { all, app, around, boundsOf, commit, hooks, inner, items, on, opened, selection, toScreen } from "./state.ts";

const bar = $("#bar");
const bullet = (m: Meaning) => {
  const b = badgeOf({ meaning: m, color: "ink", done: null, state: null, kind: "box", style: "outline" });
  return html(`<span class="bullet" style="background:${b.back};color:${b.ink}"><svg class="i" viewBox="0 0 24 24"><path d="${LOOK.meanings[m]}"/></svg></span>`);
};
/** How a state looks, as in a legend. */
const chip = (s: string) => {
  const [fill, edge, shadow] = chipInks(s);
  return h("i", { class: "chip", style: `background:${fill || "none"};${edge ? `border:1.5px ${s === "later" || s === "partly" ? "dashed" : "solid"} ${edge};` : ""}${shadow ? `box-shadow:0 2px 6px -1px ${shadow}` : ""}` });
};
export const chosen = () => [...selection].map((i) => items.get(i)).filter((i): i is Item => !!i);
const only = (...k: Kind[]) => chosen().every((i) => k.includes(i.kind));
/** The value all chosen items share, if they do. */
const common = <K extends keyof Item>(list: Item[], k: K): Item[K] | undefined => (list.every((i) => i[k] === list[0]![k]) ? list[0]![k] : undefined);

/** One button: a drawing with its word. Pressing it does not take the keyboard away from the words. */
const b = (word: string, label: string, content: Child, act: (e: HTMLElement) => void, more: Record<string, unknown> = {}) => {
  const e = h("button", { "aria-label": label, title: label, ...more }, h("span", { class: "art" }, content), h("span", { class: "word" }, word));
  e.addEventListener("click", () => act(e));
  return e;
};
bar.addEventListener("mousedown", (e) => app.editing && e.preventDefault());
const letters = (t: string, style: string) => h("b", { class: "letters", style }, t);
/** While somebody writes, the bar has what can be done with words. */
const writing = () => [
  b("Bold", `Bold (${CMD}B)`, letters("B", "font-weight:700"), () => mark("**")),
  b("Strike", "Strike through", letters("S", "text-decoration:line-through"), () => mark("~~")),
  b("Mark", "Highlight", letters("M", "background:var(--mark)"), () => mark("==")),
  b("Code", "Code", letters("<>", "font-family:'White Code',monospace"), () => mark("`")),
  b("Link", "Link", icon(LINES.link), () => mark("link")),
  h("hr"),
  b("List", "List", icon(LINES.list), () => listed("- ")),
  b("Tasks", "List with checkboxes", icon(LINES.tasks), () => listed("[ ] ")),
];

let barKey = "";
/** `anew` when only the colours have changed. */
export function drawBar(anew = false): void {
  const list = chosen();
  if (anew) barKey = "";
  if (!list.length) {
    barKey = "";
    return placeBar();
  }
  if (app.editing) {
    if (barKey !== "writing") bar.replaceChildren(...writing());
    barKey = "writing";
    return placeBar();
  }
  const kinds = new Set(list.map((i) => i.kind));
  const shape = common(list, "shape"), color = common(list, "color"), style = common(list, "style"), meaning = common(list, "meaning");
  const heads = common(list, "heads"), done = list.every((i) => i.done);
  const key = JSON.stringify([[...kinds].sort(), heads, shape, color, style, meaning, common(list, "state"), done, common(list, "maybe"), list.map((i) => `${i.fill}|${i.line}|${i.letters}`).join().slice(0, 400), paint.key, list.length === 1 ? list[0]!.id : list.length, list.length === 1 && list[0]!.kind === "table" && (isChart(list[0]!) || hasNumbers(list[0]!)), pagesOf(list)?.missing, [...opened].join(), list.length === 1 && inner.has(list[0]!.id)]);
  if (key === barKey) return placeBar();
  barKey = key;
  const ids = () => [...selection];
  const side: Side = narrow() ? "above" : "below";
  const dot = h("span", { class: `dot ${style ?? ""}`, style: `--c:${color ? (color === "ink" && only("box") && style === "fill" ? "var(--accent)" : only("arrow", "pen") ? inLine(color) : tone(color)) : `conic-gradient(${["red", "yellow", "green", "blue", "red"].map(tone).join()})`}` });
  const rows = list.length === 1 && list[0]!.kind === "table" ? list[0]! : null, chart = rows && isChart(rows) ? rows : null, table = chart ? null : rows;
  const file = list.length === 1 && list[0]!.kind !== "section" ? list[0]!.src && list[0]! : "", pdf = pagesOf(list);
  const idea = list.every((i) => i.maybe);
  // A drawing has no look of its own: a second click takes one of its pieces.
  const whole = kinds.has("drawing");
  const parts = [
    idea && b("Keep", "Keep it", icon(YES), () => decide(chosen(), true), { class: "hi" }),
    idea && b("Drop", "Drop it", icon(NO), () => decide(chosen(), false)),
    list.length === 1 && inner.has(list[0]!.id) && (opened.has(list[0]!.id) ? b("Close", "Close this box", icon(LINES.inside), () => toggle(list[0]!.id)) : b("Inside", "Go inside (Enter)", icon(LINES.inside), () => enter(list[0]!))),
    file && (list[0]!.kind === "box" || isPdf(list[0]!.src)) && b("Open", "Open the file (double click)", icon(LINES.open), () => void openFile(file)),
    pdf && pdf.missing > 0 && b(`All ${pdf.all}`, `Show all ${pdf.all} pages`, icon(LINES.pages), () => void showAll(pdf.section, pdf.file)),
    chart && b("Kind", "Another kind of chart, or a table", icon(LINES.chart), (e) => kindPop(e, side, chart)),
    chart && b("Numbers", "Write in the numbers (double click)", icon(LINES.table), () => openNumbers(chart.id, { row: 0, column: 0 })),
    table && hasNumbers(table) && b("Chart", "Show the numbers as a chart", icon(LINES.chart), (e) => kindPop(e, side, table)),
    !whole && !only("image") && b("Colour", "Colour and fill", dot, (e) => colorPop(e, side)),
    only("box", "note", "text") && b("Shape", "Shape", icon(kinds.size === 1 && kinds.has("box") && shape ? SHAPE_ICONS[shape] : kinds.has("note") ? LINES.note : LINES.text), (e) => shapePop(e, side)),
    table && b("Row", "This row: colour, more, less", icon(LINES.row), (e) => linePop(e, side, table, "row")),
    table && b("Column", "This column: colour, more, less", icon(LINES.column), (e) => linePop(e, side, table, "column")),
    only("section") && list.every((i) => i.snug) && b("Order", "How what is in it stands", icon(LINES.list), (e) => orderPop(e, side)),
    only("arrow") && b("Ends", "Heads: at the end, at both, or none", icon(heads === "both" ? "M3 10h14M6.5 6.5 3 10l3.5 3.5M13.5 6.5 17 10l-3.5 3.5" : heads === "none" ? "M3 10h14" : "M3 10h14M13.5 6.5 17 10l-3.5 3.5"),
      () => restyle(ids(), { heads: ({ end: "both", both: "none", none: "end" } as const)[heads ?? "none"] })),
    only("arrow") && list.length === 1 && b("Write", "Write on it (Enter)", icon(LINES.write), () => startEditing(list[0]!.id)),
    !whole && !only("image", "arrow") && !list.some((i) => i.path) && b(only("pen") ? "Size" : "Text", only("pen") ? "Thickness" : "Size, font and marks of the words", icon(LINES.size), (e) => textPop(e, side)),
    lineable().length > 1 && b("Line up", "Line them up, or give them equal gaps", icon("M4 3v14M7 5.5h9.5v3.2H7zM7 11.3h6v3.2H7z"), (e) => linesPop(e, side)),
    !only("arrow", "pen") && b("Connect", list.length > 1 ? "Join them with arrows" : "Join it to another item", icon(LINES.connect), join),
    !whole && !only("arrow", "pen") && b("Meaning", "Meaning, state and icon", meaning ? bullet(meaning) : icon(LINES.meaning), (e) => meaningPop(e, side)),
    (list.some((i) => i.meaning || i.done) || only("note")) && b("Done", "Done (X)", icon(LINES.done), toggleDone, { "aria-pressed": done }),
    h("hr"),
    !only("arrow") && b("Copy", `Make a copy beside it (${CMD}D)`, icon(LINES.copy), duplicate),
    b("Delete", "Delete", icon(LINES.bin), removeChosen),
    b("More", "More", icon(LINES.more), (e) => morePop(e, side)),
    b(narrow() ? "Ask" : list.length > 1 ? "Ask about these" : "Ask about this", "Ask the AI about it", icon(LINES.ask), () => chat.about(ids()), { class: "hi" }),
  ];
  bar.replaceChildren(...parts.filter((c): c is HTMLElement => !!c));
  placeBar();
}

function placeBar(): void {
  const r = around(chosen().map((i) => (i.kind === "arrow" ? boundsOf(i) : shownRect(i, performance.now()))).filter((r) => r !== null));
  const hide = !r || (!!app.editing && !only("box", "note", "text", "table")) || !!tidying.trial || isBusy() || tool.now !== "select" || !!numbersOpen() || (chat.isOpen && narrow());
  if (bar.hidden !== hide) {
    bar.hidden = hide;
    // On a phone it takes the place of the dock.
    document.body.classList.toggle("barred", !hide);
    if (!hide) bar.scrollLeft = 0;
  }
  if (hide || narrow()) return;
  const [x, y] = toScreen(r.x + r.w / 2, r.y), low = toScreen(0, r.y + r.h)[1];
  const w = bar.offsetWidth, tall = bar.offsetHeight, floor = innerHeight - 16, wall = $("#dock").getBoundingClientRect().right + 12;
  let top = y - tall - 42;
  if (top < 66) top = low + 42 + tall < floor ? low + 42 : Math.max(66, y + 16);
  bar.style.left = `${Math.max(wall, Math.min(innerWidth - w - 14, x - w / 2))}px`;
  bar.style.top = `${Math.min(top, floor - tall)}px`;
}

function means(color: string): HTMLElement {
  const f = h("input", { type: "text", value: meansNow(color), placeholder: "say what it stands for", maxLength: 60, "aria-label": `What ${color} means` }) as HTMLInputElement;
  f.addEventListener("change", () => sayMeans(color, f.value));
  f.addEventListener("keydown", (e) => e.key === "Enter" && (f.blur(), close()));
  return h("label", { class: "row means" }, "Means", f);
}
/** A line in another colour, as wide as it is. */
const inColor = (i: Item, color: string): string => penWords({ ...(penOf(i.line) ?? { width: 1.5, dash: [], round: false }), color });
/** What the colour of a thing is: of one that is painted plainly it is its body, or its line where it has none. */
const colourOf = (i: Item): string => (!isPlain(i) || i.kind === "text" ? i.color : i.fill && i.fill !== "none" ? i.fill : penOf(i.line)?.color ?? i.color);
const recolour = (i: Item, color: string): Partial<Item> => (!isPlain(i) || i.kind === "text" ? { color } : (i.fill && i.fill !== "none") || !penOf(i.line) ? { fill: color } : { line: inColor(i, color) });
/** Body and edge in exactly the colour somebody picks. The words on it stay readable by themselves. */
function ownColours(list: Item[]): HTMLElement {
  const one = (name: string, now: string, put: (i: Item, color: string) => Partial<Item>) => {
    const pick = h("input", { type: "color", "aria-label": name, value: /^#[0-9a-f]{6}/i.test(now) ? now.slice(0, 7) : "#5B9DFF" }) as HTMLInputElement;
    pick.addEventListener("change", () => each((i) => put(i, pick.value)));
    return h("label", { class: now ? "own on" : "own", title: `${name}: exactly this colour` }, pick, name);
  };
  const first = list[0]!;
  return h("div", { class: "ways" },
    one("Body", first.fill, (_, fill) => ({ fill })), one("Edge", penOf(first.line)?.color ?? "", (i, color) => ({ line: inColor(i, color) })),
    ...(list.some((i) => i.fill || i.line) ? [h("button", { title: "As the look has it", on: () => { each(() => ({ fill: "", line: "" })); close(); } }, "Neither")] : []));
}
const each = (to: (i: Item) => Partial<Item>) => commit(chosen().map((i) => ({ set: i.id, to: to(i) })));
/** A number somebody can write, with what happens when it changes. */
function number_(name: string, now: number, most: number, put: (n: number) => void): HTMLElement {
  const f = h("input", { type: "number", min: "0", max: String(most), step: "1", value: String(Math.round(now * 10) / 10), "aria-label": name }) as HTMLInputElement;
  f.addEventListener("change", () => f.value !== "" && Number.isFinite(f.valueAsNumber) && put(Math.max(0, Math.min(most, f.valueAsNumber))));
  f.addEventListener("keydown", (e) => e.key === "Enter" && f.blur());
  return h("label", { class: "row means" }, name, f);
}
function colorPop(by: HTMLElement, side: Side): void {
  const list = chosen(), now = list.every((i) => colourOf(i) === colourOf(list[0]!)) ? colourOf(list[0]!) : undefined, style = common(list, "style");
  const set = (color: string) => {
    for (const i of chosen()) if (!isPlain(i)) tool.color[i.kind] = color;
    tool.changed();
    each((i) => recolour(i, color));
  };
  const custom = h("input", { type: "color", "aria-label": "Your own colour", value: now?.startsWith("#") ? now : "#8a5a36" }) as HTMLInputElement;
  custom.addEventListener("change", () => set(custom.value));
  const arrows = list.every((i) => i.kind === "arrow"), styled = list.every((i) => i.kind !== "text" && i.kind !== "pen" && i.kind !== "table" && i.kind !== "section" && !isPlain(i));
  const ways: [Style, string][] = arrows ? [["fill", "Solid"], ["dashed", "Dashed"]] : [["outline", "Outline"], ["fill", "Filled"], ["dashed", "Dashed"]];
  pop(by, [
    h("div", { class: "cells", style: "--n:9" },
      ...COLORS.map((c) => h("button", { class: "cell", "aria-label": c, title: c, "aria-pressed": now === c, on: () => { set(c); close(); } }, swatch(c))),
      h("label", { class: "cell", title: "Your own colour" }, custom)),
    // What the colour stands for goes into the legend beside the heading.
    ...(now && now !== "ink" ? [means(now)] : []),
    ...(styled ? [h("div", { class: "ways" }, ...ways.map(([s, name]) => h("button", { "aria-pressed": style === s, on: () => { restyle(selection, { style: s }); close(); } }, h("i", { class: s }), name)))] : []),
    ...(list.every((i) => ["box", "note", "section"].includes(i.kind) || (i.kind === "pen" && i.path)) ? [ownColours(list)] : []),
  ], side);
}
/** How what is in a part stands: as White thinks best, or one way. */
function orderPop(by: HTMLElement, side: Side): void {
  const now = common(chosen(), "lay"), ways = [["", "As it fits best"], ["list", "A list of steps"], ["row", "In a row"], ["column", "Below each other"], ["grid", "In a grid"]] as const;
  pop(by, ways.map(([lay, name]) => h("button", { class: "row", "aria-pressed": now === lay, on: () => { restyle(selection, { lay }); close(); } }, name)), side);
}
function shapePop(by: HTMLElement, side: Side): void {
  const list = chosen(), kinds = new Set(list.map((i) => i.kind)), shape = common(chosen(), "shape"), boxes = kinds.size === 1 && kinds.has("box");
  const to = (kind: Kind, s?: Shape) => () => {
    restyle(selection, boxes && s ? { shape: s } : { kind, ...(s ? { shape: s } : {}), style: kind === "text" ? "fill" : "outline" });
    close();
  };
  const cell = (name: string, d: string, pressed: boolean, act: () => void) => h("button", { class: "cell", "aria-label": name, title: name, "aria-pressed": pressed, on: act }, icon(d));
  const mine = tiles(saved, (s) => { restyle(selection, s.fields); close(); });
  // On a compact board also a small picture of what goes in or comes out.
  pop(by, [h("div", { class: "cells", style: `--n:${app.snug ? 9 : 8}` },
    ...[...SHAPES, ...(app.snug ? ["frame" as const] : [])].map((s) => cell(s, SHAPE_ICONS[s], boxes && shape === s, to("box", s))),
    cell("note", LINES.note, kinds.has("note"), to("note")), cell("text", LINES.text, kinds.has("text"), to("text"))),
  ...(boxes && shape === "rounded" ? [number_("Corner", list[0]!.round ?? paint.radius, 200, (round) => each(() => ({ round })))] : []),
  ...(mine ? [h("hr"), mine] : [])], side);
}
const SIZES: [Size, string, string][] = [["xl", "Title", "Very thick"], ["l", "Heading", "Thick"], ["m", "Text", "Medium"], ["s", "Small", "Thin"]];
const FONTS: [Font, string][] = [["plain", "Plain"], ["hand", "Hand"], ["code", "Code"]];
const fontOf = (f: Font) => `font-family:${faceOf(f, "words", false)[0].family.replaceAll('"', "'")}`;
function textPop(by: HTMLElement, side: Side): void {
  const list = chosen(), now = common(list, "size"), font = common(list, "font"), pen = list.every((i) => i.kind === "pen");
  const set = (to: Partial<Item>) => () => { restyle(selection, to); if (to.font) for (const i of chosen()) tool.font[i.kind] = to.font; close(); };
  const ways = (...parts: HTMLElement[]) => h("div", { class: "ways" }, ...parts);
  // A step in size takes the place of a number somebody wrote.
  const sizes = SIZES.map(([size, name, thick]) => h("button", { class: "row", "aria-pressed": now === size, style: pen ? null : `font-size:${{ xl: 25, l: 20, m: 15.5, s: 13.5 }[size]}px`, on: set({ size, ...(only("box", "note", "text") ? { letters: "" } : {}) }) }, pen ? thick : name));
  if (pen) return pop(by, sizes, side);
  const centre = list.every((i) => (i.align ?? (i.kind === "box" ? "center" : "left")) === "center");
  const plain = only("section", "image", "table");
  const sign = (name: string, sign: string, style: string) => h("button", { "aria-label": name, title: name, on: () => { mark(sign); close(); } }, h("b", { class: "letters", style }, name[0]!));
  pop(by, [
    ...sizes,
    ...(only("table") ? [h("hr"), ways(...FONTS.map(([f, name]) => h("button", { "aria-pressed": font === f, style: fontOf(f), on: set({ font: f }) }, name)))] : []),
    ...(only("box", "note", "text") ? [number_("Letters", lettersOf(list[0]!)?.[0] ?? fontSize(list[0]!.kind, list[0]!.size), 400, (n) => n >= 1 && restyle(selection, { letters: `${n} ${lettersOf(list[0]!)?.[1] ?? (list[0]!.kind === "box" ? 700 : 400)}` }))] : []),
    ...(plain ? [] : [h("hr"),
      ways(...FONTS.map(([font_, name]) => h("button", { "aria-pressed": font === font_, style: fontOf(font_), on: set({ font: font_ }) }, name))),
      ways(sign("Bold", "**", "font-weight:700"), sign("Strike through", "~~", "text-decoration:line-through"), sign("Mark", "==", "background:var(--mark)"),
        h("button", { "aria-label": "List", title: "List", on: () => { listed("- "); close(); } }, icon(LINES.list)), h("button", { "aria-label": "Tasks", title: "List with checkboxes", on: () => { listed("[ ] "); close(); } }, icon(LINES.tasks))),
      ways(h("button", { "aria-label": "Left", title: "Left", "aria-pressed": !centre && common(list, "align") !== "right", on: set({ align: "left" }) }, icon(LINES.left)), h("button", { "aria-label": "Centre", title: "Centre", "aria-pressed": centre, on: set({ align: "center" }) }, icon(LINES.centre)), h("button", { "aria-label": "Right", title: "Right", "aria-pressed": common(list, "align") === "right", on: set({ align: "right" }) }, icon(LINES.right)))]),
  ], side);
}
function meaningPop(by: HTMLElement, side: Side): void {
  const now = common(chosen(), "meaning");
  const set = (meaning: Meaning | null) => () => {
    restyle(selection, { meaning });
    close();
  };
  const state = common(chosen(), "state"), icon_ = common(chosen(), "icon");
  const far = (s: State | null) => () => {
    restyle(selection, { state: s });
    close();
  };
  pop(by, [h("div", { class: "two" },
    ...MEANINGS.map((m) => h("button", { class: "row", "aria-pressed": now === m, on: set(m) }, bullet(m), m === "pain" ? LOOK.hurts : m[0]!.toUpperCase() + m.slice(1))),
    h("button", { class: "row", on: set(null) }, h("span", { class: "bullet" }), "None")),
  h("hr"), h("div", { class: "two" },
    ...STATES.map((s) => h("button", { class: "row", "aria-pressed": state === s, on: far(s) }, chip(s), LOOK.states[s])),
    ...(state ? [h("button", { class: "row", on: far(null) }, h("i", { class: "chip" }), "No state")] : [])),
  h("hr"), h("button", { class: "row", on: () => iconPop(by, side) }, icon(ICONS[icon_ || "star"]!, 24), icon_ ? "Another icon" : "Give it an icon"),
  often(), ...(chosen().length === 1 && ["box", "note", "text", "section"].includes(chosen()[0]!.kind) ? [numbers(chosen()[0]!)] : []),
  ], side);
}
/** What somebody wrote about a thing: numbers with a name, and other short words, which stand at its right as they are. */
export function readBeside(words: string): { facts: Item["facts"]; tag: string } | null {
  const facts: Record<string, string> = {}, tags: string[] = [];
  for (const p of words.split(/,(?!\d{3}(?!\d))/).map((p) => p.trim()).filter(Boolean)) {
    const f = readFacts(p);
    if (f && !Object.entries(f).some(([n, v]) => isDate(n, v))) Object.assign(facts, f);
    else if (p.length <= 44 && !/[|[\]"<=]/.test(p)) tags.push(p);
    else return null;
  }
  return Object.keys(facts).length <= 6 && tags.length <= 6 ? { facts: Object.keys(facts).length ? facts : null, tag: tags.join(", ") } : null;
}
/** Numbers about something, as one writes them: size 4 GB, cost 1,200. */
function numbers(i: Item): HTMLElement {
  // On a compact board other short words can stand there as well: new, 14 km.
  const words = i.snug && i.kind !== "text";
  let said = [...Object.entries(i.facts ?? {}).map(([n, v]) => `${n} ${v}`), ...(words && i.tag ? [i.tag] : [])].join(", ");
  const n = h("input", { type: "text", value: said, placeholder: words ? "14 km, new, cost 1,200" : "size 4 GB, cost 1,200", "aria-label": words ? "What stands at its right" : "Numbers about it" }) as HTMLInputElement;
  const take = (): boolean => {
    if (n.value.trim() === said) return true;
    const read = words ? readBeside(n.value) : null, facts = read ? read.facts ?? {} : words ? null : readFacts(n.value);
    n.setAttribute("aria-invalid", String(!facts));
    if (!facts) return hooks.note(words ? "Short words with commas between them, such as: 14 km, new" : "Write a name and a number each, such as: size 4 GB, cost 1,200"), false;
    said = n.value.trim();
    restyle([i.id], { facts: Object.keys(facts).length ? facts : null, ...(read ? { tag: read.tag } : {}) });
    return true;
  };
  n.addEventListener("keydown", (e) => {
    if (e.key === "Enter") e.preventDefault(), take() && close();
  });
  n.addEventListener("change", take);
  return h("label", { class: "row often numbers" }, h("span", { class: "bullet" }, "#"), n);
}
/** How often something is there, in a row, such as six layers that are all alike. */
function often(): HTMLElement {
  const now = common(chosen(), "times") ?? 0, n = h("input", { type: "number", min: "1", max: "9999", value: String(now || 1), "aria-label": "How often it is there" }) as HTMLInputElement;
  // Taken once: the field speaks up again when it goes, and by then somebody else may have said another number.
  let said = now || 1;
  const take = () => {
    const times = Math.round(Number(n.value));
    if (times < 1 || times > 9999 || times === said) return;
    said = times;
    restyle(selection, { times: times > 1 ? times : 0 });
  };
  n.addEventListener("keydown", (e) => {
    if (e.key === "Enter") e.preventDefault(), take(), close();
  });
  n.addEventListener("change", take);
  return h("label", { class: "row often" }, h("span", { class: "bullet" }, "\u00d7"), "There", n, "times");
}
/** The small icons, with a field to find one by a word. */
function iconPop(by: HTMLElement, side: Side): void {
  const now = common(chosen(), "icon"), names = Object.keys(ICONS);
  const set = (icon: string) => () => {
    restyle(selection, { icon });
    close();
  };
  const find = h("input", { type: "text", placeholder: "Find an icon", "aria-label": "Find an icon" }) as HTMLInputElement, all = h("div", { class: "icons" });
  const show = () => {
    const q = find.value.trim().toLowerCase(), also = (n: string) => Object.entries(ICON_WORDS).some(([w, to]) => to === n && w.startsWith(q));
    all.replaceChildren(...names.filter((n) => !q || n.includes(q) || also(n)).map((n) => h("button", { class: "cell", "aria-label": n, title: n, "aria-pressed": now === n, on: set(n) }, icon(ICONS[n]!, 24))));
  };
  find.addEventListener("input", show);
  find.addEventListener("keydown", (e) => e.key === "Enter" && all.querySelector("button")?.click());
  show();
  pop(by, [h("label", { class: "row" }, find), all, ...(now ? [row("No icon", set(""))] : [])], side, true);
  find.focus({ preventScroll: true });
}
/** What can be done with the row or the column of the chosen cell. */
export function linePop(by: HTMLElement, side: Side, i: Item, what: "row" | "column"): void {
  const now = colorOf(i, what), n = Math.max(1, cell.row), name = what === "row" ? "row" : "column";
  const set = (c: string | null) => () => { paintLine(i, what, c); close(); };
  const add = (after: number) => () => (what === "row" ? addRow(i, n + after) : addColumn(i, cell.column + after));
  pop(by, [
    h("div", { class: "cells" }, ...COLORS.map((c) => h("button", { class: "cell", "aria-label": c, title: c, "aria-pressed": now === c, on: set(c) }, h("span", { class: "dot", style: `background:${wash(c)}` })))),
    ...(now ? [row("No colour", set(null))] : []),
    h("hr"),
    row(what === "row" ? "Add one above" : "Add one before", add(0)), row(what === "row" ? "Add one below" : "Add one after", add(1)),
    ...(isChart(i) && what === "row" ? [row(now === "aim" ? "Not lifted any more" : "Lift this one", set(now === "aim" ? null : "aim"))] : []),
    row(`Delete this ${name}`, () => (what === "row" ? removeRow(i) : removeColumn(i))),
  ], side);
}
const EDGES: [Edge, string, string][] = [
  ["left", "Left edges", "M3.5 3v14M6.5 5.5h10v3h-10zM6.5 11.5h6v3h-6z"], ["centre", "Centres", "M10 3v14M5 5.5h10v3H5zM7 11.5h6v3H7z"], ["right", "Right edges", "M16.5 3v14M3.5 5.5h10v3h-10zM7.5 11.5h6v3h-6z"], ["across", "Equal gaps across", "M3 3.5v13M17 3.5v13M7.5 6h5v8h-5z"],
  ["top", "Top edges", "M3 3.5h14M5.5 6.5h3v10h-3zM11.5 6.5h3v6h-3z"], ["middle", "Middles", "M3 10h14M5.5 5h3v10h-3zM11.5 7h3v6h-3z"], ["bottom", "Bottom edges", "M3 16.5h14M5.5 3.5h3v10h-3zM11.5 7.5h3v6h-3z"], ["down", "Equal gaps down", "M3.5 3h13M3.5 17h13M6 7.5h8v5H6z"],
];
function linesPop(by: HTMLElement, side: Side): void {
  const cell = ([how, name, art]: (typeof EDGES)[number]) => h("button", { class: "cell", "aria-label": name, title: name, on: () => lineUp(how) }, icon(art));
  pop(by, [h("div", { class: "cells" }, ...EDGES.slice(0, 4).map(cell)), h("div", { class: "cells" }, ...EDGES.slice(4).map(cell))], side);
}
function morePop(by: HTMLElement, side: Side): void {
  const one = chosen().length === 1 ? chosen()[0]! : null;
  pop(by, [
    ...(one && one.kind !== "pen" && one.kind !== "image" ? [row(one.kind === "arrow" ? "Write on it" : "Write", () => startEditing(one.id), inner.has(one.id) ? "F2" : "Enter")] : []),
    // Every box can have a board of its own.
    ...(one && !inner.has(one.id) && ["box", "note", "text", "image"].includes(one.kind) ? [row("Go inside", () => enter(one))] : []),
    ...(one && inner.has(one.id) ? [one.same ? row("Give it an inside of its own", () => ownInside(one)) : row("Another box with this inside", () => shareInside(one))] : []),
    row("Export this", () => void openExport("chosen")), ...(chosen().some((i) => i.kind !== "arrow") ? [row("Put in a box", boxUp)] : []), ...(chosen()[0]?.inside ? [row(`Take out of ${nameOf(all.get(chosen()[0]!.inside!)!).slice(0, 24) || "the box"}`, takeOutOf)] : []),
    row("Copy as text", () => void copyLines([...selection]), `${CMD}C`), row("To the front", () => restack(true), "]"), row("To the back", () => restack(false), "["),
    ...(one && ["box", "note", "text"].includes(one.kind) ? [row("Save this style", () => saveStyle(by, one, side))] : []),
    ...(one?.by ? [h("p", { class: "small" }, one.edited_by && one.edited_by !== one.by ? `By ${one.by}, changed by ${one.edited_by}` : `By ${one.by}`)] : []),
  ], side);
}
buttons.line = linePop;
on(["items", "select", "view", "paint", "chat"], drawBar);

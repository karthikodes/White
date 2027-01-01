// The dock: everything common, one click each. A click takes a tool, a drag carries the item to the board.
import { COLORS, SHAPES, type Kind, type Size } from "./look.ts";
import { inLine, tone } from "./paint.ts";
import { $, close, finger, narrow, h, html, icon, kept, keep, pop } from "./dom.ts";
import { ARROWS, ART, LINES, SHAPE_ICONS, arrowArt } from "./icons.ts";
import { carry, pick, tool, type Tool } from "./input.ts";
import { chat } from "./chat.ts";
import { openInsert } from "./insert.ts";
import { tidy } from "./more.ts";
import { items, on, selection } from "./state.ts";

interface Stop {
  id: string;
  name: string;
  key: string;
  art: () => string;
  /** Something to pick or a word of help, shown above the dock. */
  tray?: () => HTMLElement[];
  act?: () => void;
}
const TOOLS: Stop[] = [
  { id: "select", name: "Select", key: "V", art: () => ART.select! },
  { id: "box", name: "Box", key: "B", art: () => SHAPE_ICONS[tool.shape], tray: () => [shapes(), hint("then click on the board, or drag it out")] },
  { id: "note", name: "Note", key: "N", art: () => LINES.note, tray: () => [colors("note"), hint("then click on the board")] },
  { id: "text", name: "Text", key: "T", art: () => LINES.text, tray: () => [hint("Click where you want to write")] },
  { id: "arrow", name: "Arrow", key: "A", art: () => ART.arrow!, tray: () => (tool.from ? [hint("Now click where it goes")] : [arrows(), hint("then click one item, and then another")]) },
  { id: "pen", name: "Pen", key: "P", art: () => LINES.write, tray: () => [widths(), colors("pen")] },
];
const DOES: Stop[] = [
  { id: "insert", name: "Insert", key: "I", art: () => ART.insert!, act: () => openInsert(made.get("insert")!) },
  { id: "tidy", name: "Tidy", key: "", art: () => LINES.tidy, act: () => void tidy(selection.size > 1 || items.get([...selection][0] ?? "")?.kind === "section" ? [...selection] : []) },
  { id: "ask", name: "Ask AI", key: "/", art: () => ART.ask!, act: () => chat.open(!chat.isOpen) },
];

// Trays

const hint = (words: string) => h("p", { class: "hint" }, finger.matches ? words.replace(/click/g, "tap").replace("Click", "Tap") : words);
const cells = (...list: HTMLElement[]) => h("div", { class: "cells" }, ...list);
function cell(name: string, content: Node, pressed: boolean, act: () => void): HTMLElement {
  return h("button", { class: "cell", "aria-label": name, title: name, "aria-pressed": pressed, on: act }, content);
}
const shapes = () => cells(...SHAPES.map((s) => cell(s, icon(SHAPE_ICONS[s]), tool.shape === s, () => { pick("box", s); close(); })));
export const swatch = (c: string) => h("span", { class: "dot", style: `background:${tone(c)}` });
const colors = (kind: Kind) => cells(...COLORS.map((c) => cell(c, swatch(c), (tool.color[kind] ?? "ink") === c, () => {
  tool.color[kind] = c;
  pick(kind);
  kind === "pen" ? open("pen") : close();
})));
const WIDTHS: [Size, string, number][] = [["s", "Thin", 2], ["m", "Medium", 3.5], ["l", "Thick", 7], ["xl", "Very thick", 12]];
const eraser = () => [h("hr"), cell("Eraser", icon(ART.eraser!), tool.now === "eraser", () => { pick("eraser"); close(); })];
const widths = () => cells(...WIDTHS.map(([s, name, w]) => cell(name, html(`<svg viewBox="0 0 32 32"><path d="M6 20c5-9 9 5 20-7" fill="none" stroke="${inLine(tool.color.pen ?? "ink")}" stroke-width="${w}" stroke-linecap="round"/></svg>`), tool.pen === s, () => {
  tool.pen = s;
  pick("pen");
  open("pen");
})), ...eraser());
const arrows = () => cells(...ARROWS.map(([name, heads, style, d]) => cell(name, html(arrowArt(d)), tool.arrow.heads === heads && tool.arrow.style === style, () => {
  tool.arrow = { heads, style };
  pick("arrow");
  close();
})));
function open(id: string): void {
  const s = TOOLS.find((t) => t.id === id)!;
  if (s.tray) pop(made.get(id)!, s.tray(), "above", true);
}

// The row itself

const dock = $("#dock"), made = new Map<string, HTMLElement>();
function stop(s: Stop): HTMLElement {
  const b = h("button", { class: "stop", "aria-label": s.name, ...(s.id === "ask" ? { id: "ask" } : {}), ...(TOOLS.includes(s) ? { "data-tool": s.id } : {}) },
    h("span", { class: "art" }), s.id === "ask" && h("i", { id: "agent" }), h("span", { class: "word" }, s.name), h("span", { class: "tip" }, h("b", {}, s.name), s.key && h("kbd", {}, s.key)));
  made.set(s.id, b);
  b.addEventListener("click", () => {
    if (dropped) return void (dropped = false);
    // The drawer closes itself when its button is pressed again.
    if (s.act) return void (s.id === "insert" || close(), s.act());
    const again = tool.now === s.id;
    pick(s.id as Tool);
    if (s.tray) pop(b, s.tray(), "above", !again);
    else close();
  });
  if (["box", "note", "text", "arrow"].includes(s.id)) carried(b, s.id as "box");
  return b;
}
/** Set by a drag, so that the click the browser may send after it does nothing. */
let dropped = false;
addEventListener("pointerdown", () => (dropped = false), true);
function carried(b: HTMLElement, kind: Parameters<typeof carry>[0]): void {
  b.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    let load: ReturnType<typeof carry> | null = null;
    const over = (m: PointerEvent) => { const d = dock.getBoundingClientRect(); return narrow() ? m.clientY > d.top - 6 : m.clientX < d.right + 6; };
    const move = (m: PointerEvent) => {
      // On a phone a finger along the dock scrolls it. Up and out of it carries.
      if (!load && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) > 8 && !over(m)) {
        load = carry(kind);
        dropped = true;
        close();
        b.classList.add("away");
      }
      load?.move(m.clientX, m.clientY);
    };
    const end = (m: PointerEvent) => {
      for (const [n, f] of list) b.removeEventListener(n, f as EventListener);
      b.classList.remove("away");
      load?.end(m.type === "pointerup" && !over(m));
    };
    const list = [["pointermove", move], ["pointerup", end], ["pointercancel", end]] as const;
    for (const [n, f] of list) b.addEventListener(n, f as EventListener);
    b.setPointerCapture(e.pointerId);
  });
}

dock.append(h("div", { class: "group", id: "tools", role: "toolbar", "aria-label": "Tools" }, ...TOOLS.map(stop), stop(DOES[0]!)), h("div", { class: "group" }, ...DOES.slice(1).map(stop)));

const drawn = new Map<string, string>();
/** Draws what has changed: the shape the next box will have, and which tool is in use. */
export function drawDock(): void {
  for (const s of [...TOOLS, ...DOES]) {
    const b = made.get(s.id)!, art = s.art();
    if (drawn.get(s.id) !== art) {
      drawn.set(s.id, art);
      b.firstElementChild!.replaceChildren(icon(art));
    }
    if (TOOLS.includes(s)) b.setAttribute("aria-pressed", String(tool.now === s.id || (s.id === "select" && (tool.now === "hand" || tool.now === "point")) || (s.id === "pen" && tool.now === "eraser")));
  }
}
tool.changed = () => {
  drawDock();
  document.body.classList.toggle("pointing", tool.now === "point");
  // Somebody who took a tool wants the empty board, not the starts on it.
  document.body.classList.toggle("armed", tool.now !== "select");
  if (tool.from) open("arrow");
  const says = SAYS[tool.now] ?? (tool.now === "text" && tool.size === "l" ? "Click where the heading goes" : "");
  if (says) pop(made.get(tool.now === "eraser" ? "pen" : "insert")!, [hint(says)], "above", true);
};

// Words under the drawings, for as long as somebody wants them

export const words = { get on() { return kept("words") !== "no"; }, set on(to: boolean) { keep("words", to ? "yes" : "no"); dressed(); } };
function dressed(): void {
  dock.classList.toggle("bare", !words.on);
  drawDock();
}
dressed();
on("chat", () => made.get("ask")!.setAttribute("aria-expanded", String(chat.isOpen)));
/** A tool that has no button of its own says what to do in a line above the dock. */
const SAYS: Partial<Record<Tool, string>> = { section: "Drag a frame around things, or click", eraser: "Drag over pen lines to wipe them out" };
/** The same as the buttons, for the search box. */
export const stops = TOOLS;

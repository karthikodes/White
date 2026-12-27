// Writing in place: a text field laid exactly over the item, with the same letters and line breaks.
import { hueOf, LINE, fontSize, heightFor, role, sidesOf, sizeAs, title, up, type Item, type Size } from "./look.ts";
import { leadOf, natural as naturalWidth, safe } from "./rich.ts";
import { drawnWays, labelBox } from "./draw.ts";
import { bodyOf, faceOf, inWords, own, paint } from "./paint.ts";
import { branch, quick } from "./more.ts";
import { isChart } from "./chart.ts";
import { refit } from "./plot.ts";
import { PAD as SNUG_PAD, band, headingSize, isRow, isTitle, placeOf } from "./snug.ts";
import { isLiteral, letters as lettersOf, refit as rehang } from "./free.ts";
import { renamed, step, withWords, wordsOf } from "./cells.ts";
import { DIFFERENCE, at as cell, grid, padding, part, read, widened } from "./table.ts";
import { app, commit, hold, items, newId, on, select, selection, send, tell, preview, stands, hooks, opened, view, type Op } from "./state.ts";

const field = document.querySelector<HTMLTextAreaElement>("#words")!;
let gesture = "";
let before = "";
let timer = 0;

/** Size that fits the words. A text item also follows its widest line until somebody sets a width. */
export function fitted(i: Item, wasNatural: boolean): { x?: number; y?: number; w?: number; h?: number; cols?: number[] } {
  // What is exact keeps the size somebody gave it, and lines of letters of a given size stay where they hang.
  if (isLiteral(i)) return rehang(items.get(i.id) ?? i, i);
  if (i.exact && i.kind !== "table") return {};
  if (i.kind === "text") {
    const limit = (460 * fontSize(i.kind, i.size)) / 15.5;
    const w = wasNatural ? Math.ceil(Math.min(naturalWidth(i), limit) + 3) : i.w;
    const h = heightFor({ ...i, w });
    if (i.snug) return { w: isTitle(i) ? Math.max(i.w, w) : w, h };
    return { w, h: i.size === "l" || i.size === "xl" ? up(h, 12) : h };
  }
  if (i.kind === "box" || i.kind === "note") return { h: Math.max(i.h, i.snug ? heightFor(i) : up(heightFor(i), 24)) };
  if (isChart(i)) return refit(items.get(i.id) ?? i, { ...i });
  if (i.kind === "table") {
    // Always told, also when it grew a moment ago on this screen only.
    const now = { cols: i.cols, w: i.w, ...widened(i) };
    return { ...now, h: heightFor({ ...i, ...now }) };
  }
  return {};
}
export const isNatural = (i: Item) => i.kind === "text" && Math.abs(i.w - Math.min(naturalWidth(i), (460 * fontSize(i.kind, i.size)) / 15.5) - 3) < 4;

let natural = true;
/** The words being written: all of an item, or one cell of a table. */
const said = (i: Item) => (i.kind === "table" ? wordsOf(i) : i.text);
const whole = (i: Item, words: string) => (i.kind === "table" ? withWords(i, words) : words);

/** Set for an item grown with Tab or Enter: where it came from, and Enter ends the writing. */
let grown = "";
/** Items of a drawing that is ready to be written over: Enter goes on to the next one. */
let rest: string[] | null = null;

export function startEditing(id: string, how: { gesture?: string; from?: string; over?: string[]; words?: string } = {}): void {
  const i = items.get(id);
  if (!i || i.kind === "pen" || i.kind === "image" || i.kind === "drawing") return;
  if (stands.has(id)) return hooks.note("This arrow stands for one further inside. Open the box to change it.");
  if (app.editing) stopEditing();
  // The numbers of a chart are written beside it. Only its name stands on it.
  if (isChart(i) && (cell.id !== id || cell.row >= 0)) return hooks.numbers(id, { ...(cell.id === id ? { row: cell.row, column: cell.column } : {}), ...(how.gesture ? { gesture: how.gesture } : {}) });
  if (i.kind === "table" && cell.id !== id) Object.assign(cell, { id, row: 0, column: 0 });
  app.editing = id;
  gesture = how.gesture ?? newId("w");
  grown = how.from ?? "";
  rest = how.over ?? null;
  before = i.text;
  natural = i.text === "" || isNatural(i);
  hold([id]);
  select([id]);
  // Words that are there already stay as they are: somebody may be in the middle of composing one.
  if (!how.words) field.value = said(i);
  field.hidden = false;
  lay();
  field.focus({ preventScroll: true });
  if (!how.words) field.setSelectionRange(rest ? 0 : field.value.length, field.value.length);
  tell("paint", "select");
  if (how.words) field.dispatchEvent(new Event("input"));
}

/** Opens the field for an item that is still on its way, next to the one it grows from. */
export function readyField(from: Item): { readonly value: string; readonly left: boolean } {
  field.value = "";
  field.hidden = false;
  field.placeholder = "";
  Object.assign(field.style, {
    transform: `translate(${(from.x + from.w + 105 - view.x) * view.zoom}px, ${(from.y + from.h / 2 - 11 - view.y) * view.zoom}px) scale(${view.zoom})`,
    width: "200px", height: "24px", fontSize: `${fontSize("box", from.size)}px`, fontFamily: faceOf("plain", "name", false)[0].family, fontWeight: faceOf("plain", "name", false)[0].weight, lineHeight: `${LINE}`, textAlign: "left", color: paint.text, caretColor: paint.text,
  });
  field.focus({ preventScroll: true });
  return { get value() { return field.value; }, get left() { return document.activeElement !== field; } };
}

function lay(): void {
  const i = items.get(app.editing ?? "");
  if (!i) return;
  // The letters of the look, a little larger or smaller than those lines are broken with.
  const which = i.snug && (i.kind === "section" || (i.kind === "table" && cell.row < 0)) ? "name" : i.kind !== "table" ? role(i) : cell.row < 0 ? "heading" : part(i, cell.row, cell.column, read(i.text).rows[cell.row]?.[cell.column] ?? "");
  const [f, scale] = faceOf(i.kind === "arrow" ? "plain" : i.font, which, false), line = (i.kind === "table" && cell.row < 0 ? (i.snug ? headingSize(i) : fontSize("text", i.size === "s" ? "m" : i.size === "m" ? "l" : "xl")) : i.snug ? sizeAs(i, which) : lettersOf(i)?.[0] ?? fontSize(i.kind, i.size)) * LINE, size = (line / LINE) * scale;
  const letters = { fontSize: `${size}px`, fontWeight: f.weight, fontFamily: f.family, lineHeight: `${line}px` };
  let x = 0, y = 0, w = 0, h = 0, color = paint.text, align = "left";
  if (i.kind === "arrow") {
    const r = drawnWays.get(i.id);
    if (!r) return;
    const box = labelBox({ ...i, text: field.value || "Words" }, r)!;
    w = Math.max(box.rect.w + 14, 90);
    h = box.rect.h;
    x = r.label[0] - w / 2;
    y = r.label[1] - h / 2 + 3;
    align = "center";
  } else if (i.kind === "table") {
    const g = grid(i), PAD = padding(i), more = cell.row >= 0 && g.wise?.bars[cell.column] ? DIFFERENCE : 0, [r, k] = [cell.row, cell.column], name = r < 0;
    x = i.x + (name ? 0 : g.xs[k]! + PAD[0]);
    w = name ? i.w : g.xs[k + 1]! - g.xs[k]! - 2 * PAD[0] - more + 1;
    y = i.y + (name ? (g.ys[0] ? 0 : -line - 8) : g.ys[r]! + PAD[1]);
    Object.assign(field.style, { width: `${w}px`, height: "0", ...letters });
    h = Math.max(line, field.scrollHeight) + 2;
    if (!name) align = g.sides[r]![k]!;
    color = which === "head" ? paint.head : which === "hurts" ? paint.coral : paint.text;
  } else {
    const sides = sidesOf(i), [left, , above, below] = sides, at = placeOf(i, i, 0, sides);
    x = i.x + left;
    w = at.room + 1;
    // With its signs a line is wider than without them.
    const wide = Math.max(0, ...field.value.split("\n").map((l) => [...l].reduce((sum, c) => sum + f.wide(c) * size, 0)));
    if (i.kind === "text" && natural) w = Math.max(w, Math.min(wide, (460 * size) / 15.5) + size, 60);
    if (i.kind === "section") [x, w] = i.snug ? [i.x + SNUG_PAD + 4, i.w - 2 * SNUG_PAD - 8] : [i.x + 4, Math.max(60, i.w - 8, Math.min(wide + size, 400))];
    Object.assign(field.style, { width: `${w}px`, height: "0", ...letters });
    const total = Math.max(line, field.scrollHeight);
    h = total + 2;
    y = i.kind === "section" && i.snug ? i.y + (band({ ...i, text: "x" }) + 3 - line) / 2 : i.snug && !i.exact ? placeOf(i, i, total, sides).y : i.kind === "section" ? (i.text.trim() ? title({ ...i, text: field.value || i.text }).y : i.y - line - 8) : i.y + above + Math.max(0, (i.h - above - below - total) / 2);
    align = i.align ?? (i.kind === "box" && !isRow(i) ? "center" : "left");
    // The name of a box one looks into stands at its top left.
    if (opened.has(i.id)) [x, y, w, align] = [i.x + 26, i.y + 27 - line / 2, i.w - 52, "left"];
    color = opened.has(i.id) ? paint.text : i.kind === "box" || i.kind === "note" ? bodyOf(i).text : i.kind === "section" && hueOf(i) === "ink" ? paint.text : inWords(hueOf(i));
  }
  if (isLiteral(i)) {
    // Its lines do not break, and hang where they hung.
    const more = Math.max(w, ...field.value.split("\n").map((l) => [...l].reduce((sum, c) => sum + f.wide(c) * size, 0))) + size;
    x = align === "center" ? i.x + i.w / 2 - more / 2 : align === "right" ? i.x + i.w - more : i.x;
    w = more;
    color = own(hueOf(i), true);
  }
  Object.assign(field.style, {
    transform: `translate(${(x - view.x) * view.zoom}px, ${(y - view.y) * view.zoom}px) scale(${view.zoom})`,
    width: `${w}px`, height: `${h}px`, ...letters, textAlign: align, color, caretColor: color,
  });
  field.placeholder = i.kind === "section" || (i.kind === "table" && cell.row < 0) ? "Title" : i.kind === "arrow" ? "Words" : "Write";
}

/** Sends the words as they stand. While typing this happens every now and then, as one undo step. */
function push(): void {
  clearTimeout(timer);
  timer = 0;
  const i = items.get(app.editing ?? "");
  if (!i) return;
  const text = whole(i, field.value);
  if (i.text === text) return;
  const arrows = i.kind === "table" ? renamed(i.id, i.text, text) : [];
  commit([{ set: i.id, to: { text, ...fitted({ ...i, text }, natural) } }, ...arrows], gesture);
}

field.addEventListener("input", () => {
  const i = items.get(app.editing ?? "");
  if (!i) return;
  // Grow at once, send a little later.
  preview([{ set: i.id, to: fitted({ ...i, text: whole(i, field.value) }, natural) }], gesture);
  lay();
  timer ||= window.setTimeout(push, 350);
});

export function stopEditing(): void {
  const id = app.editing;
  if (!id) return;
  // "# " and "## " in front of free text say how large it is.
  const large = items.get(id)?.kind === "text" && field.value.match(/^(#{1,3}) +(?=\S)/);
  if (large) {
    field.value = field.value.slice(large[0].length);
    const i = items.get(id)!, size = (["xl", "l", "m"] as Size[])[large[1]!.length - 1]!, next = { ...i, text: field.value, size };
    clearTimeout(timer);
    timer = 0;
    commit([{ set: id, to: { text: field.value, size, ...fitted(next, natural) } }], gesture);
  } else push();
  app.editing = null;
  field.hidden = true;
  const i = items.get(id);
  hold([]);
  if (grown && i && !i.text.trim()) {
    // Nothing was written: the new item, its arrow and the room made for it go as one. Never "the last step",
    // which may be another one by now.
    if (app.linked) send({ t: "undo", gesture });
    else commit([{ remove: id }], gesture);
    select([grown]);
  } else if (i?.kind === "text" && !i.text.trim()) commit([{ remove: id }], before === "" ? gesture : undefined);
  // On a compact board the others make room for it, as part of the same step.
  if (i && app.snug && i.snug && !i.by_hand && i.text !== before && items.has(id)) send({ t: "wrote", id, gesture });
  document.querySelector<HTMLCanvasElement>("#board")!.focus({ preventScroll: true });
  tell("paint", "select");
}

field.addEventListener("blur", () => setTimeout(() => document.activeElement !== field && stopEditing()));
field.addEventListener("beforeinput", (e) => {
  // Something that ended the writing is waiting for its turn, so this has to wait behind it.
  if (!quick.ahead?.length || e.data === null || e.isComposing) return;
  quick.ahead.push(e.data);
  e.preventDefault();
});
field.addEventListener("keydown", (e) => {
  e.stopPropagation();
  if (quick.ahead) {
    const ends = (e.key === "Enter" && !e.shiftKey && !e.isComposing) || e.key === "Tab" || e.key === "Escape";
    const paste = (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "v";
    if (!ends && (!quick.ahead.length || paste || ["Shift", "Meta", "Control", "Alt"].includes(e.key))) return;
    quick.ahead.push(e);
    return e.preventDefault();
  }
  if (rest && !e.isComposing && !e.shiftKey && (e.key === "Enter" || e.key === "Tab")) {
    e.preventDefault();
    const next = rest.filter((id) => items.has(id));
    stopEditing();
    if (next.length) startEditing(next[0]!, { over: next.slice(1) });
    return;
  }
  const i = items.get(app.editing ?? "");
  if (i?.kind === "table" && !e.isComposing && (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey))) {
    // From cell to cell, as in every table.
    e.preventDefault();
    const way = e.key === "Enter" ? "down" : e.shiftKey ? "back" : "next";
    stopEditing();
    return step(i.id, way);
  }
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "b") {
    e.preventDefault();
    return mark("**");
  }
  const single = i?.kind === "section" || i?.kind === "arrow" || grown;
  if (e.key === "Escape" || (e.key === "Enter" && !e.isComposing && (e.metaKey || e.ctrlKey || (single && !e.shiftKey)))) {
    e.preventDefault();
    stopEditing();
  } else if (e.key === "Enter" && !e.isComposing && i?.kind !== "arrow" && i?.kind !== "section") {
    // A list goes on by itself, and an empty line of it ends it.
    const at = field.selectionStart, from = field.value.lastIndexOf("\n", at - 1) + 1, line = field.value.slice(from, at);
    const spaces = line.match(/^ */)![0], lead = leadOf(line.slice(spaces.length));
    if (!lead) return;
    e.preventDefault();
    if (line.length === spaces.length + lead[1]) field.setRangeText("", from, at, "end");
    else field.setRangeText(`\n${spaces}${typeof lead[0] === "boolean" ? "[ ] " : lead[0] === "dot" ? "- " : `${parseInt(lead[0]) + 1}. `}`, at, field.selectionEnd, "end");
    field.dispatchEvent(new Event("input"));
  } else if (e.key === "Tab" && i && i.kind !== "arrow" && !e.shiftKey) {
    e.preventDefault();
    const more = !!field.value.trim();
    stopEditing();
    if (more) void branch(false);
  }
});
on(["view", "items"], () => {
  if (!app.editing) return;
  if (!items.has(app.editing)) {
    app.editing = null;
    field.hidden = true;
  } else lay();
});

// Marks by button. While somebody writes they go around what is selected there, otherwise around all words of the items.

/** Puts a sign such as ** around words, or takes it away. */
export function signed(text: string, sign: string): string {
  if (text.length > 2 * sign.length && text.startsWith(sign) && text.endsWith(sign)) return text.slice(sign.length, -sign.length);
  return `${sign}${text}${sign}`;
}
function rewrite(make: (text: string) => string): void {
  commit([...selected()].flatMap((i) => {
    const text = make(i.text);
    return text === i.text ? [] : [{ set: i.id, to: { text, ...fitted({ ...i, text }, isNatural(i)) } }];
  }));
}
const selected = () => [...selection].map((id) => items.get(id)).filter((i): i is Item => !!i && (i.kind === "box" || i.kind === "note" || i.kind === "text"));
export function mark(sign: string): void {
  if (!app.editing) {
    return rewrite((t) => t.split("\n").map((l) => {
      const spaces = l.match(/^ */)![0], lead = leadOf(l.slice(spaces.length)), from = spaces.length + (lead?.[1] ?? 0);
      return l.slice(from).trim() ? l.slice(0, from) + signed(l.slice(from), sign) : l;
    }).join("\n"));
  }
  let [a, b] = [field.selectionStart, field.selectionEnd];
  const t = field.value;
  if (a === b) {
    // The word the cursor stands in.
    while (a > 0 && /\S/.test(t[a - 1]!)) a--;
    while (b < t.length && /\S/.test(t[b]!)) b++;
  }
  const inside = t.slice(a, b), link = sign === "link";
  const made = link ? `[${inside || "words"}](https://)` : a === b ? sign + sign : signed(inside, sign);
  field.setRangeText(made, a, b, "select");
  if (link) field.setSelectionRange(a + made.length - 9, a + made.length - 1);
  else if (a === b) field.setSelectionRange(a + sign.length, a + sign.length);
  field.dispatchEvent(new Event("input"));
}
/** Makes the lines a list with "- " or "[ ] ", or takes that away. */
export function listed(sign: string): void {
  const make = (t: string) => {
    const lines = t.split("\n"), wants = sign === "- " ? "dot" : false;
    const all = lines.every((l) => !l.trim() || (leadOf(l.trimStart())?.[0] ?? null) === wants);
    return lines.map((l) => {
      const rest = l.trimStart(), lead = leadOf(rest), bare = rest.slice(lead?.[1] ?? 0);
      return all ? bare : bare || lines.length === 1 ? sign + bare : l;
    }).join("\n");
  };
  if (!app.editing) return rewrite(make);
  const [a, b] = [field.value.lastIndexOf("\n", field.selectionStart - 1) + 1, field.selectionEnd];
  field.setRangeText(make(field.value.slice(a, b)), a, b, "end");
  field.dispatchEvent(new Event("input"));
}
/** Ticks a checkbox in the words, or takes the tick away. */
export function tick(i: Item, line: number): void {
  const lines = i.text.split("\n");
  lines[line] = lines[line]!.replace(/\[([ xX])\]/, (_, c) => (c === " " ? "[x]" : "[ ]"));
  commit([{ set: i.id, to: { text: lines.join("\n") } }]);
}
export function follow(link: string): void {
  if (safe(link)) window.open(link, "_blank", "noopener");
}

/** Applies fields to the chosen items, with their size kept right for their words. */
export function restyle(ids: Iterable<string>, to: Partial<Item>): void {
  const ops: Op[] = [];
  for (const id of ids) {
    const i = items.get(id);
    if (!i) continue;
    const next = { ...i, ...to };
    const size = "size" in to || "shape" in to || "kind" in to || "font" in to || "facts" in to || "tag" in to || "letters" in to ? fitted(next, isNatural(i)) : {};
    ops.push({ set: id, to: { ...to, ...size } });
  }
  // What makes a thing larger or orders a part is followed by the others on a compact board, as part of the same step.
  const more = app.snug && ops.length === 1 && ["lay", "tag", "facts", "shape", "size", "kind"].some((k) => k in to), i = more ? items.get((ops[0] as { set: string }).set) : null;
  const step = i?.snug && !i.by_hand ? newId("w") : undefined;
  commit(ops, step);
  if (step) send({ t: "wrote", id: i!.id, gesture: step });
  if (app.editing) lay();
}

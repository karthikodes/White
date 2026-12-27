// Things that are laid out the compact way. Mirrors src/draw/snug.rs.
import { badge, body, c, icon, mainInks, need, outline, rowsOf, writeRow, type Inks } from "./draw.ts";
import { number } from "./chart.ts";
import { penOf } from "./free.ts";
import { hueOf, LINE, blank, sidesOf, signsOf, textWidth, type Item, type Rect, type Role } from "./look.ts";
import { badgeOf, bodyOf, faceOf, hurting, inWords, inkOn, own, strongOf, paint, paneOf, tone, wash, type Body } from "./paint.ts";
import { height, type Row } from "./rich.ts";
import { CARD, DISC, FIGURE, FRAME, PAD, SMALL, TAG, aside, asideName, cardLine, discAt, figures, hasDisc, heading, headingBelow, headingSize, headingTag, isTitle, nameOf, placeOf, pillOf, snugTitle, tagsOf, valueSize } from "./snug.ts";
import { DIFFERENCE, at as cell, padding, read, tint, type Grid } from "./table.ts";
import { app, view } from "./state.ts";
import type { Wise } from "./wise.ts";

/** One line of words that begins at `x`, or ends there. Measured with the letters of this look, and squeezed into `room`. */
function line(words: string, x: number, y: number, high: number, size: number, room: number, end: boolean, role: Role, color: string): number {
  const [f, scale, low] = faceOf("plain", role, false);
  let w = 0;
  for (const l of words) w += f.wide(l);
  w *= size * scale;
  const k = Math.min(1, room / Math.max(1, w)), s = size * scale * k, at = end ? x - w * k : x;
  if (size * view.zoom < 4) {
    // Too small to read, as in draw.ts.
    const alpha = c.globalAlpha;
    c.globalAlpha = alpha * 0.35;
    c.fillStyle = color;
    c.fillRect(at, y + high * 0.36, w * k, size * 0.42);
    c.globalAlpha = alpha;
    return w * k;
  }
  c.font = need(f).css(s);
  c.textAlign = "left";
  c.fillStyle = color;
  c.fillText(words, at, y + low * size + (high - (f.up + f.down) * s) / 2 + f.up * s);
  return w * k;
}
const wide = (words: string, size: number) => { const [f, scale] = faceOf("plain", "name", false); let w = 0; for (const l of words) w += f.wide(l); return w * size * scale; };
/** A word on a ground of its own. */
export function pill(words: string, r: Rect, [back, ink]: readonly [string, string]): void {
  c.beginPath();
  c.roundRect(r.x, r.y, r.w, r.h, r.h / 2);
  c.fillStyle = back;
  c.fill();
  if (paint.drawn) c.strokeStyle = paint.text, c.lineWidth = 1.4, c.stroke();
  const w = Math.min(textWidth(words, SMALL, "name"), r.w - 10), own = wide(words, SMALL), k = Math.min(1, (Math.max(1, w) * 1.04) / Math.max(1, own));
  line(words, r.x + r.w / 2 - (own * k) / 2, r.y, r.h, SMALL, r.w - 8, false, "name", ink);
}
/** The strong colour of a thing, and what can be read on it. On a body that is full of it, the other way round. */
function strong(i: Item): readonly [string, string] {
  const [c, ink] = strongOf(colorOf(i));
  return i.style === "fill" && hueOf(i) !== "ink" && paint.deep ? [ink, c] : [c, ink];
}
/** Steps without a colour get one each, so that one finds them again. */
const TURN = ["teal", "blue", "yellow", "violet", "green"];
export function colorOf(i: Item): string {
  const k = parseInt(i.no);
  return hueOf(i) !== "ink" || i.style !== "bare" || !k ? hueOf(i) : TURN[(Math.max(1, k) - 1) % TURN.length]!;
}

/** The words of an item where they belong in it. */
export function said(i: Item, r: Rect, inks: Inks): void {
  if (!i.text.trim() || app.editing === i.id) return;
  const sides = sidesOf(i, r), room = placeOf(i, r, 0, sides).room, { rows, high } = rowsOf(i, room), at = placeOf(i, r, high, sides);
  for (const l of rows) writeRow(i, l, at.x, at.y + l.y, at.room, at.align === "center" ? true : at.align === "right" ? "right" : false, inks);
}
/** A box or a note: the disc, the words, and what stands at the right. */
export function row(i: Item, r: Rect, b: Body): void {
  if (cardLine(i)) return lineOfCard(i, r);
  const bare = i.style === "bare", [first, second] = bare ? [paint.text, paint.second] : [b.text, b.second];
  if (view.zoom < FAR && !paint.drawn) return fromFar(i, r, first, second);
  if (hasDisc(i)) {
    const [x, y] = discAt(i, r), [k, all] = i.no.split("/").map(Number), sign = signsOf(i)[0], hurts = hurting(i);
    if (all) {
      // In a list a line leads from one to the next.
      const gap = DISC / 2 + 3;
      c.beginPath();
      if (k! > 1) c.moveTo(x, r.y), c.lineTo(x, y - gap);
      if (k! < all) c.moveTo(x, y + gap), c.lineTo(x, r.y + r.h);
      c.strokeStyle = paint.rule;
      c.lineWidth = 2;
      c.lineCap = "butt";
      c.stroke();
    }
    const [back, ink] = hurts ? [paint.hurts.edge, inkOn(paint.hurts.edge)] : strong(i);
    c.beginPath();
    c.arc(x, y, DISC / 2, 0, 7);
    c.fillStyle = back;
    c.fill();
    if (paint.drawn) c.strokeStyle = paint.text, c.lineWidth = 1.4, c.stroke();
    if (view.zoom < 0.2) void 0;
    else if (sign && !i.no) icon(sign, x, y, DISC * 0.58, ink);
    else line(i.no.split("/")[0]!, x - wide(i.no.split("/")[0]!, 14) / 2, y - 12, 24, 14, 30, false, "name", ink);
  }
  const at = aside(i);
  if (at) {
    const [words, isPill, w] = at, end = r.x + r.w - (bare ? 2 : 16), y = r.y + r.h / 2;
    if (isPill) pill(words, { x: end - w, y: y - 10.5, w, h: 21 }, strong(i));
    else {
      const size = valueSize(i);
      line(words, end, y - size * 0.62, size * 1.24, size, w * 1.02, true, "name", first);
      const n = asideName(i);
      if (n) line(n, end - w, y - size * 0.62 + (size - 13.5) * 0.35, size * 1.24, 13.5, w, false, "words", second);
    }
  }
  // A note is quiet, and what is bold in it is not.
  const quiet = i.kind === "note" && hueOf(i) === "ink" && !i.meaning;
  said(i, r, { first: quiet ? second : first, second, plate: bare || i.style !== "fill", strong: first });
}

/** So small that a disc is a dot and words are bars: nothing is measured there that one cannot see. */
const FAR = 0.14;
function fromFar(i: Item, r: Rect, first: string, second: string): void {
  if (hasDisc(i)) {
    const [x, y] = discAt(i, r);
    c.fillStyle = hurting(i) ? paint.hurts.edge : strong(i)[0];
    c.fillRect(x - DISC * 0.42, y - DISC * 0.42, DISC * 0.84, DISC * 0.84);
  }
  if (i.tag || i.facts) {
    const at = aside(i);
    if (at) {
      const end = r.x + r.w - (i.style === "bare" ? 2 : 16), y = r.y + r.h / 2, alpha = c.globalAlpha;
      c.fillStyle = at[1] ? strong(i)[0] : first;
      if (!at[1]) c.globalAlpha = alpha * 0.35;
      c.fillRect(end - at[2], y - (at[1] ? 9 : 4), at[2], at[1] ? 18 : 8);
      c.globalAlpha = alpha;
    }
  }
  const quiet = i.kind === "note" && hueOf(i) === "ink" && !i.meaning;
  said(i, r, { first: quiet ? second : first, second, plate: i.style !== "fill", strong: first });
}

/** One line of a card with several notes. The first and the last one have the round corners of the card. */
function lineOfCard(i: Item, r: Rect): void {
  const [k, n, pane] = cardLine(i)!, first = k === 1, last = k === n;
  if (pane) {
    const [fill, , edge] = paneOf("ink"), q = Math.min(paint.section.radius, r.h / 2), [a, b] = [first ? q : 0, last ? q : 0], half = paint.section.width / 2;
    c.beginPath();
    c.roundRect(r.x, r.y, r.w, r.h, [a, a, b, b]);
    if (fill) c.fillStyle = fill, c.fill();
    const [x0, y0, x1, y1] = [r.x + half, r.y + (first ? half : 0), r.x + r.w - half, r.y + r.h - (last ? half : 0)];
    c.beginPath();
    c.moveTo(x0, last ? y1 - q : y1);
    if (first) c.lineTo(x0, y0 + q), c.arcTo(x0, y0, x0 + q, y0, q), c.lineTo(x1 - q, y0), c.arcTo(x1, y0, x1, y0 + q, q);
    else c.lineTo(x0, y0), c.moveTo(x1, y0);
    c.lineTo(x1, last ? y1 - q : y1);
    if (last) c.arcTo(x1, y1, x1 - q, y1, q), c.lineTo(x0 + q, y1), c.arcTo(x0, y1, x0, y1 - q, q);
    c.strokeStyle = edge;
    c.lineWidth = paint.section.width;
    c.stroke();
  }
  const sides = sidesOf(i, r), { rows } = rowsOf(i, r.w - sides[0] - sides[1]), high = rows[0] ? rows[0].size * LINE : 18, x = r.x + sides[0] - 13.5, y = r.y + sides[2] + high / 2, sign = signsOf(i)[0];
  if (sign && view.zoom > 0.25) icon(sign, x, y, 14.5, hurting(i) ? paint.coral : paint.second);
  else {
    c.beginPath();
    c.arc(x, y, 2.6, 0, 7);
    c.fillStyle = hurting(i) ? paint.coral : paint.second;
    c.fill();
  }
  said(i, r, { first: hueOf(i) === "ink" ? paint.second : inWords(hueOf(i)), second: paint.second, plate: true, strong: paint.text });
}

/** The least letters of a name on the screen. */
const READ = 12;
/** A pane with its name in it. */
export function section(i: Item, r: Rect, name = true): void {
  let [top, low, edge] = paneOf(hueOf(i));
  if (i.fill) top = low = i.fill === "none" ? "" : own(i.fill, false);
  const pen = penOf(i.line), width = pen?.width ?? paint.section.width;
  if (pen) edge = own(pen.color, true);
  else if (i.line) edge = "#00000000";
  if (i.style !== "bare") {
    if (paint.drawn && view.zoom > 0.25) body("section", i.shape, r, { top, low: top, edge, width, dash: i.style === "dashed" || i.state === "later", light: "", shadow: [], text: "", second: "" }, i.id);
    else {
      outline("section", i.shape, r, width / 2);
      if (top) {
        if (top !== low && view.zoom > 0.15) {
          const g = c.createLinearGradient(0, r.y, 0, r.y + r.h);
          g.addColorStop(0, top);
          g.addColorStop(1, low);
          c.fillStyle = g;
        } else c.fillStyle = top;
        c.fill();
      }
      if (i.style === "dashed" || i.state === "later" || pen?.dash.length) c.setLineDash([6, 5]);
      c.strokeStyle = edge;
      c.lineWidth = Math.max(width, 0.7 / view.zoom);
      c.stroke();
      c.setLineDash([]);
    }
  }
  const [words, quiet] = heading(i);
  if (!name || !words || app.editing === i.id) return;
  const at = { ...i, ...r }, t = snugTitle(at), size = headingSize(i), color = hueOf(i) === "ink" ? paint.text : inWords(hueOf(i)), room = r.x + r.w - PAD - t.x - headingTag(i);
  const tag = tagsOf(i)[0];
  if (tag) line(tag, r.x + r.w - PAD - 4, t.y, t.h, size * TAG, r.w * 0.6, true, "name", color);
  // From far away it gets larger, as long as the band has room for it.
  const large = Math.min(READ / view.zoom, 31);
  if (large > size * 1.25) {
    const [f, k] = faceOf("plain", "name", false);
    let s = words;
    while (s.length > 1 && [...s].reduce((a, l) => a + f.wide(l), 0) * large * k > room) s = `${s.slice(0, -2).trimEnd()}\u2026`;
    line(s, t.x, t.y + t.h / 2 - large * 0.62, large * 1.24, large, room, false, "name", color);
    return;
  }
  const w = line(words, t.x, t.y, t.h, size, room, false, "name", color);
  if (!quiet) return;
  if (headingBelow(at)) line(quiet, t.x, t.y + t.h - 1, 13.5 * LINE, 13.5, room, false, "words", paint.second);
  else if (room - 4 - w - 8 > 30) line(quiet, t.x + w + 8, t.y + size * 0.07, t.h, 13.5, room - 4 - w - 8, false, "words", paint.second);
}

/** A small picture of something that goes in or comes out, with its name below. */
export function frame(i: Item, r: Rect): void {
  const p = { x: r.x, y: r.y, w: r.w, h: Math.min(FRAME, r.h) }, b = bodyOf(i), x = p.x + p.w / 2, y = p.y + p.h / 2;
  if (i.style !== "bare") body("box", "rounded", p, { ...b, light: "", shadow: [], ...(b.dash ? { top: "", low: "", edge: paint.second } : {}) }, i.id);
  const color = hueOf(i) === "ink" ? (b.dash ? paint.second : paint.text) : inWords(hueOf(i)), sign = signsOf(i)[0];
  if (sign) icon(sign, x, y, 27, color);
  else if (b.dash) line("?", x - wide("?", 26) / 2, p.y, p.h, 26, 60, false, "name", color);
  else {
    c.beginPath();
    c.arc(x, y, 8.5, 0, 7);
    c.fillStyle = color;
    c.fill();
  }
  said(i, r, { first: paint.second, second: paint.second, plate: true, strong: paint.text });
}

/** Words on the ground: a title with its numbers beside it, a heading, or a quiet line. */
export function text(i: Item, r: Rect): void {
  // A heading with nothing below it is not shown.
  if (i.no === "0") return;
  const large = i.size === "l" || i.size === "xl", color = hueOf(i) === "ink" ? paint.text : inWords(hueOf(i));
  said(i, r, { first: large || hueOf(i) !== "ink" ? color : paint.second, second: paint.second, plate: true, strong: color });
  if (!isTitle(i)) return;
  const bottom = r.y + r.h;
  for (const [v, name, end] of figures(i, r.w)) {
    line(name, r.x + end, bottom - 13.5 * LINE, 13.5 * LINE, 13.5, 400, true, "words", paint.second);
    line(v, r.x + end, bottom - (13.5 + FIGURE) * LINE - 1, FIGURE * LINE, FIGURE, 400, true, "name", color);
  }
}

/** What the numbers in a section come to, at the end of its name. */
export function total(i: Item, words: string, q: Rect, over: boolean): void {
  line(words, q.x + q.w, q.y, q.h, headingSize(i), q.w * 1.04, true, "name", over ? paint.hurts.edge : hueOf(i) === "ink" ? paint.text : inWords(hueOf(i)));
}
/** The words of an arrow, beside it. */
export function label(i: Item, [x, y]: readonly [number, number]): void {
  const [w, h] = pillOf(i.text), r = { x: x - w / 2, y: y - h / 2, w, h };
  const usual = (): readonly [string, string] => { const b = bodyOf({ ...blank("p", "box"), style: "fill" }); return [b.top.slice(0, 7), b.text]; };
  pill(i.text.replaceAll("\n", " "), r, hueOf(i) !== "ink" ? strongOf(hueOf(i)) : paint.deep?.pill ? [paint.deep.pill, paint.deep.pill_ink] : usual());
  for (const sign of signsOf(i)) badge(i, sign, r.x - 9, y, 22, badgeOf(i));
}
/** The pane behind a table or a chart that stands by itself. */
export function card(i: Item, r: Rect, chart: boolean): void {
  section({ ...i, kind: "section", text: "", style: "fill", ...(chart ? { color: "ink" } : {}) }, { x: r.x - CARD[0], y: r.y - CARD[1], w: r.w + 2 * CARD[0], h: r.h + 2 * CARD[1] }, false);
}
/** What stands small beside the name of a table or a chart: `On time (in percent)`. */
export function beside(i: Item, name: Row[], r: Rect): void {
  const last = name[name.length - 1], quiet = last && nameOf(read(i.text).name)[1];
  if (i.snug && last && quiet && r.w - last.w - 8 > 30) line(quiet, r.x + last.w + 8, r.y + last.y + 1.2, last.size * LINE, 13.5, r.w - last.w - 8, false, "words", paint.second);
}
/** The hues of the columns of a table. */
const HUES = ["teal", "blue", "violet", "green", "orange", "yellow"];
/** A table that is read by itself: numbers at the right, the best of them lifted, bars for differences, cells in the hue of their column. */
export function table(i: Item, r: Rect, g: Grid, w: Wise): void {
  const [px, py] = padding(i, w.tiles), rows = g.cells.length, near = view.zoom > 0.2, all = read(i.text).rows, inks = mainInks();
  const block = (x: number, y: number, w: number, h: number, round: number, color: string) => {
    c.beginPath();
    c.roundRect(x, y, w, h, Math.min(round, w / 2, h / 2));
    c.fillStyle = color;
    c.fill();
  };
  const at = (k: number, n: number): Rect => ({ x: r.x + g.xs[n]!, y: r.y + g.ys[k]!, w: g.xs[n + 1]! - g.xs[n]!, h: g.ys[k + 1]! - g.ys[k]! });
  const mark = !paint.deep ? tone("yellow").slice(0, 7) : paint.dark ? paint.deep.pill : tone("blue").slice(0, 7), good = inWords("green"), bad = inWords("red");
  // Under everything: what is one's own, and colours that somebody has given.
  g.cells.forEach((_, k) => w.own_rows[k] && block(r.x + 1, r.y + g.ys[k]! + 1, r.w - 2, g.ys[k + 1]! - g.ys[k]! - 2, 7, mark + (paint.dark ? "1C" : "17")));
  if (w.own_column > 0) { const q = at(0, w.own_column); block(q.x, q.y, q.w, r.y + g.ys[rows]! - q.y, 7, mark + (paint.dark ? "17" : "12")); }
  g.tints.forEach((row, k) => row.forEach((t, n) => { if (t && t !== "aim" && t !== "hurts") { const q = at(k, n); block(q.x, q.y, q.w, q.h, 0, wash(t)); } }));
  if (near && !w.tiles) for (let k = 1; k < rows; k++) {
    c.beginPath();
    c.moveTo(r.x, r.y + g.ys[k]!);
    c.lineTo(r.x + r.w, r.y + g.ys[k]!);
    c.strokeStyle = k === 1 ? paint.under_head : paint.between;
    c.lineWidth = k === 1 ? 1.4 : 1;
    c.stroke();
  }
  g.cells.forEach((row, k) => row.forEach((words, n) => {
    const q = at(k, n), hue = HUES[(Math.max(1, n) - 1) % HUES.length]!, quiet = w.quiet[k]![n]!, best = w.best[k]![n]!, bars = w.bars[n];
    const given = k && n ? tint(all[k]![n]!)[1] : null;
    let color = given && given !== "aim" && given !== "hurts" ? inWords(given) : paint.text, bold = paint.text, side = g.sides[k]![n]!;
    if (w.tiles && k && n) {
      const [x, y, wt, h] = [q.x + 2.5, q.y + 2.5, q.w - 5, q.h - 5];
      c.lineWidth = 1;
      if (quiet) {
        side = "center";
        c.beginPath();
        c.roundRect(x, y, wt, h, 7);
        c.strokeStyle = paint.rule;
        c.setLineDash([4, 4]);
        c.stroke();
        c.setLineDash([]);
      } else {
        const b = bodyOf({ ...blank("t", "box"), color: hue });
        block(x, y, wt, h, 7, b.low);
        if (near) c.strokeStyle = b.edge, c.stroke();
        [color, bold] = [b.second, b.text];
      }
    }
    if (quiet) color = paint.second;
    else if (best) color = good;
    else if (!k && w.tiles && n) color = inWords(hue);
    else if (!k) color = w.own_column === n ? paint.text : paint.head;
    else if (bars) {
      const [most, below, above] = bars, t = tint(all[k]![n]!)[0], v = (number(t.replace(/^[+\-\u2212]+/, ""), false)?.v ?? 0) * (/^[-\u2212]/.test(t) ? -1 : 1), ink = v < 0 ? bad : good;
      // The numbers stand before their bars, and zero in the middle if there are both.
      const room = DIFFERENCE - 4, from = q.x + q.w - px - room, [zero, per] = below && above ? [from + room / 2, room / 2] : below ? [q.x + q.w - px, room] : [from, room], long = Math.max(1.5, (Math.abs(v) / Math.max(1e-9, most)) * per);
      block(v < 0 ? zero - long : zero, q.y + q.h / 2 - 4, long, 8, long > 6 ? 4 : 0, ink);
      if (below && above) block(zero - 0.5, q.y + 4, 1, q.h - 8, 0, paint.rule);
      color = v === 0 ? paint.second : ink;
    }
    if (app.editing === i.id && cell.row === k && cell.column === n) return;
    const high = height(words), strongly = best || (k > 0 && w.own_column === n && !quiet) || (!k && w.tiles) || (!!bars && k > 0), room = q.w - 2 * px - (bars ? DIFFERENCE : 0), y = w.tiles ? q.y + Math.max(py, (q.h - high) / 2) : q.y + py;
    for (const l of words) {
      const over = side === "right" && !l.listed ? Math.max(0, room - l.w) : 0, as = strongly ? { ...l, role: "name" as const } : k ? l : { ...l, role: "words" as const };
      writeRow(i, as, q.x + px + over, y + l.y, room - over, side === "center", { ...inks, first: color, strong: bold });
    }
  }));
}

// The controls around the board: name, undo, export, menu, zoom, and everything that can be found by its name.
import { isOpen } from "./look.ts";
import { overlay } from "./draw.ts";
import { LOOKS, full, paint, setPaint } from "./paint.ts";
import { $, CMD, close, h, icon, keep, kept, mac, narrow, pop, row } from "./dom.ts";
import { LINES } from "./icons.ts";
import { LANGUAGE, NAME } from "./name.ts";
import { NO, YES, decide, ideas } from "./maybe.ts";
import { drawBar } from "./bar.ts";
import { chat, connectHelp, letGo } from "./chat.ts";
import { drawDock, stops, words } from "./dock.ts";
import { things } from "./insert.ts";
import { openExport, takeOut } from "./takeout.ts";
import { copyLines, keepTidy, putBack, tidy, tidying } from "./more.ts";
import { actions, openPalette } from "./palette.ts";
import { ALL, back, enter as goInside, hasLevels, setPreview, showThem, toLevel } from "./levels.ts";
import { boxUp, duplicate, extraKeys, onPress, pick, redo, removeChosen, takeOutOf, toggleDone, undo, type Tool } from "./input.ts";
import { overview, takeView, zoomAt } from "./motion.ts";
import { app, here, hooks, inner, items, me, on, opened, selection, send, tell, view } from "./state.ts";
import { note } from "./dom.ts";
import { post } from "./key.ts";
import "./start.ts";

onPress(() => {
  close();
  letGo();
});
hooks.note = (t, ms = 9000, act) => note(t, ms, act);

// Top right

$("#undo").append(icon(LINES.undo));
$("#redo").append(icon(LINES.redo));
$("#menu").append(icon(LINES.menu));
$("#undo").onclick = undo;
$("#redo").onclick = redo;
$("#undo").title = `Undo (${CMD}Z)`;
$("#redo").title = `Redo (${mac ? "⇧⌘Z" : "Ctrl Y"})`;
const zoomBy = (k: number) => {
  takeView();
  zoomAt(innerWidth / 2, innerHeight / 2, view.zoom * k, true);
};
$("#all").onclick = () => overview();
$("#less").append(icon("M4.5 10h11"));
$("#less").onclick = () => zoomBy(1 / 1.3);
$("#more").append(icon("M10 4.5v11M4.5 10h11"));
$("#more").onclick = () => zoomBy(1.3);
const openButton = $("#open");
openButton.onclick = () => {
  app.onlyOpen = !app.onlyOpen;
  counts();
  tell("paint");
};
function counts(): void {
  // With what lies in the boxes one can see.
  const n = [...items.values()].reduce((n, i) => n + Number(isOpen(i)) + (opened.has(i.id) ? 0 : inner.get(i.id)?.open ?? 0), 0);
  openButton.hidden = n === 0 && !app.onlyOpen;
  if (n === 0) app.onlyOpen = false;
  openButton.replaceChildren(`${n}`, h("span", {}, "open"));
  openButton.setAttribute("aria-pressed", String(app.onlyOpen));
}

// How it looks: Glass by day or by night, or Notebook. Only here: agents say `red` and never hear of looks.

const night = matchMedia("(prefers-color-scheme: dark)");
const wish = {
  look: kept("look") === "notebook" ? "notebook" : "glass",
  light: ({ light: "day", day: "day", dark: "night", night: "night" }[kept("theme") ?? ""] ?? "auto") as "auto" | "day" | "night",
};
const isNight = () => (wish.light === "auto" ? night.matches : wish.light === "night");
export type Wish = "auto" | "day" | "night" | "notebook";
export const worn = (): Wish => (wish.look === "notebook" ? "notebook" : wish.light);
/** What the person chose is kept by the program too, so that the window on a Mac and every browser agree. `told`: it said so. */
export function dress(to: Partial<typeof wish> = {}, told = false): void {
  Object.assign(wish, to);
  if ((to.look || to.light) && !told) void post("/setup", { look: worn() }).catch(() => {});
  if (to.look) keep("look", to.look);
  if (to.light) keep("theme", to.light);
  // A palette is that of the board. Otherwise it is the look of whoever sees it, and compact boards have the deeper one.
  const usual = wish.look === "notebook" ? "notebook" : isNight() ? "night" : "day", deep = app.looks.all ?? app.looks[usual] as Record<string, unknown> | undefined;
  setPaint(deep ? { ...deep, key: app.palette ? ((deep as { dark: boolean }).dark ? "night" : "day") : usual } as unknown as typeof paint : LOOKS[usual]);
  const root = document.documentElement, p = paint, u = p.ui;
  root.classList.toggle("dark", p.dark);
  root.classList.toggle("drawn", p.drawn);
  // The buttons are made of the same glass or paper as the board.
  const all: Record<string, string> = {
    board: p.board, text: p.text, soft: p.second, coral: p.coral, hurts: p.hurts.edge, me: p.me, line: p.line, patch: p.patch, mark: full("yellow"), badge: p.badge.back, dots: p.dots, "accent-flat": p.accent.top.slice(0, 7),
    ...Object.fromEntries(Object.entries(u).map(([k, v]) => [k.replace("_", "-"), v])), font: `"${u.font}", sans-serif`, title: `"${u.title}", sans-serif`,
  };
  for (const [name, value] of Object.entries(all)) root.style.setProperty(`--${name}`, value);
  // The ground lies behind the canvas, so it costs nothing while things move.
  const clouds = p.clouds.map(([x, y, w, h, end, c]) => `radial-gradient(${+w! * 100}% ${+h! * 100}% at ${+x! * 100}% ${+y! * 100}%, ${c} 0, ${c}00 ${+end! * 100}%)`);
  root.style.setProperty("--ground", [...(p.grain ? [`url(${grain()})`] : []), ...clouds, p.fade.length ? `linear-gradient(${p.fade[0]}, ${p.fade[1]} 80%, ${p.fade[2]})` : `linear-gradient(${p.board}, ${p.board})`].join());
  document.querySelectorAll("meta[name=theme-color]").forEach((m) => m.setAttribute("content", p.board));
  send({ t: "look", look: p.key });
  drawBar(true);
  drawDock();
  tell("paint");
}
/** A small piece of paper, a little uneven. The same as in src/draw.rs. */
let paper = "";
function grain(): string {
  if (paper) return paper;
  const c = h("canvas", { width: 128, height: 128 }) as HTMLCanvasElement, x = c.getContext("2d")!, d = x.createImageData(128, 128);
  for (let k = 0, n = 7; k < d.data.length; k += 4) {
    n = (Math.imul(n, 1664525) + 1013904223) >>> 0;
    d.data.set([115, 92, 56, Math.floor((n >>> 24) * 0.075)], k);
  }
  x.putImageData(d, 0, 0);
  return (paper = c.toDataURL());
}
night.addEventListener("change", () => dress());
/** What the program keeps. As long as it knows nothing, what this browser kept so far counts. */
hooks.palette = () => dress();
hooks.look = (look) => {
  if (!look) return void ((kept("look") || kept("theme")) && dress({ look: wish.look, light: wish.light }));
  if (look !== worn()) dress(look === "notebook" ? { look } : { look: "glass", light: look as "auto" }, true);
};
on("link", () => app.linked && send({ t: "look", look: paint.key }));

/** A palette and the colours it is known by: the ground, and three that stand on it. All of it is in src/palette.rs. */
const PALETTES: Record<string, string[]> = {
  night: ["Night", "#0F1224", "#46CFE0", "#6EA8FF", "#B793FF"], black: ["Black", "#040508", "#46CFE0", "#6EA8FF", "#B793FF"], day: ["Day", "#FBFAF8", "#0F97AB", "#3D74E8", "#E8851C"], sunset: ["Sunset", "#2A1030", "#FFC15E", "#FF8A6B", "#FF6FA5"],
  forest: ["Forest", "#0D211B", "#E8B44C", "#A9D468", "#7FE0C4"], ocean: ["Ocean", "#07202E", "#FFA96B", "#5CC4F5", "#5FE0C0"], sand: ["Sand", "#F6EFE3", "#D9772B", "#3F7CAC", "#5B8C3A"],
};
/** For everybody on this board, as one step that can be undone. */
const paletteOf = (palette: string) => send({ t: "palette", palette });
function looks(): void {
  const choice = (label: string, list: [string, string][], now: () => string, act: (v: string) => void) =>
    h("div", { class: "ways", role: "group", "aria-label": label }, ...list.map(([v, name]) => h("button", { "data-v": v, "aria-pressed": now() === v, on: () => { act(v); looks(); } }, name)));
  // One colour is enough for a palette of one's own.
  const own = h("input", { type: "color", "aria-label": "A palette from a colour", value: app.palette.startsWith("#") ? app.palette : "#5b9dff" }) as HTMLInputElement;
  own.addEventListener("change", () => (paletteOf(own.value), looks()));
  pop(narrow() ? $("#menu") : $("#look"), [
    h("div", { class: "label" }, "This board"),
    h("div", { class: "palettes", role: "group", "aria-label": "Palette of this board" },
      h("button", { "aria-pressed": !app.palette, title: "As everybody has it", on: () => { paletteOf(""); looks(); } }, h("i", { class: "none" }), "None"),
      ...Object.entries(PALETTES).map(([p, [name, ground, ...tones]]) => h("button", { "aria-pressed": app.palette === p, on: () => { paletteOf(p); looks(); } }, h("i", { style: `background:${ground}` }, ...tones.map((t) => h("b", { style: `background:${t}` }))), name)),
      h("label", { class: app.palette.startsWith("#") ? "on" : "" }, h("i", { style: `background:${app.palette.startsWith("#") ? app.palette : "conic-gradient(#e8851c,#b98a00,#179a68,#3d74e8,#8a55e0,#e8851c)"}` }), "Yours", own)),
    ...(app.palette ? [] : [h("div", { class: "label" }, "Every board, for you"),
    choice("Look", [["glass", "Glass"], ["notebook", "Notebook"]], () => wish.look, (look) => dress({ look })),
    ...(wish.look === "glass" ? [choice("Light", [["auto", "Auto"], ["day", "Day"], ["night", "Night"]], () => wish.light, (light) => dress({ light: light as "auto" }))] : [])]),
  ], "below", true);
}
$("#look").append(icon(LINES.look));
$("#look").onclick = () => looks();

$("#menu").onclick = () => {
  const name = h("input", { type: "text", value: me.name, maxLength: 30, "aria-label": "Your name" }) as HTMLInputElement;
  name.addEventListener("change", () => {
    me.name = name.value.trim() || "Person";
    keep("name", me.name);
    send({ t: "name", name: me.name });
  });
  name.addEventListener("keydown", (e) => e.key === "Enter" && (name.blur(), close()));
  pop($("#menu"), [
    row("Find or do something", openPalette, `${CMD}K`), row("Show everything", () => overview(), "1"), row("Walk through it", () => extraKeys.w!(), "W"),
    ...(narrow() && app.redo ? [row("Redo", redo)] : []),
    h("hr"),
    row("Look: glass or notebook, day or night", looks),
    h("button", { class: "row", "aria-pressed": words.on, on: () => { close(); words.on = !words.on; } }, "Words under the buttons"),
    h("label", { class: "row" }, "Your name", name),
    row(`Set up ${NAME}`, () => hooks.setUp()), row("Connect an agent", connectHelp), h("button", { class: "row keys", on: () => { close(); shortcuts(); } }, "Shortcuts", h("kbd", {}, "?")),
    h("p", { class: "small" }, `Saved in ${app.file}`),
  ]);
};

function shortcuts(): void {
  const list: [string, string][] = [
    ["Write", "double click, or Enter"], ["Insert a table, a file and more", "I"], ["Next item, item beside it", "Tab, Enter"], ["Find or do something", `${CMD}K`],
    ["Show the agent something", "hold K and circle it"], ["Move the board", "Space and drag, or two fingers"], ["Zoom", "pinch, or mouse wheel"],
    ...(hasLevels() ? [["Into a box, and out again", "Enter, Esc"], ["Open one level, two, three, all", "1  2  3  0"], ["Write in a box that has an inside", "F2"]] as [string, string][]
      : [["Show everything", "1"], ["Zoom to the selection", "2"], ["Actual size", "0"]] as [string, string][]),
    ["Select more", "Shift and click"], ["Copy while dragging", "Alt and drag"], ["No snapping", `${mac ? "⌘" : "Ctrl"} and drag`],
    ["Join two items", "drag a dot next to an item"], ["Done, not done", "X"], ["Front, back", "]  ["],
    ["Duplicate", `${CMD}D`], ["Undo, redo", mac ? "⌘Z  ⇧⌘Z" : "Ctrl Z  Ctrl Y"], ["Write to the agent", "/"], ["Talk to the agent", "hold M"],
    ["Walk through it, part by part", "W"], ["Paste", "pictures, lists, Mermaid"],
  ];
  const keys = $<HTMLDialogElement>("#keys");
  if (keys.open) return keys.close();
  keys.replaceChildren(h("h2", {}, "Shortcuts"), h("dl", {}, ...list.map(([a, b]) => h("div", {}, h("dt", {}, a), h("dd", {}, b)))));
  // A click beside it closes it, and so does its own key.
  keys.onclick = (e) => e.target === keys && keys.close();
  keys.onkeydown = (e) => { if (e.key === "?") e.preventDefault(), e.stopPropagation(), keys.close(); };
  keys.showModal();
}
extraKeys["?"] = shortcuts;
extraKeys["i"] = () => $('#dock [aria-label="Insert"]').click();

// Tidying waits for a yes
const trial = $("#trial");
tidying.changed = () => {
  const t = tidying.trial;
  trial.hidden = !t;
  overlay.quiet = !!t;
  document.body.classList.toggle("trying", !!t);
  if (!t) return;
  const ways: [string, string][] = [["flow", "Flow"], ["tree", "Tree"], ["grid", "Grid"], ["columns", "Columns"]];
  trial.replaceChildren(
    h("span", {}, t.to.size ? "Like this?" : "Already tidy"),
    ...ways.map(([how, name]) => h("button", { "aria-pressed": t.how === how, on: () => void tidy(t.ids, how) }, name)),
    h("hr"), ...(t.to.size ? [h("button", { on: putBack }, "Put back"), h("button", { class: "yes", on: keepTidy }, "Keep")] : [h("button", { on: putBack }, "Close")]),
  );
};

// Title and state

function drawState(): void {
  const s = $("#state");
  const t = app.linked ? app.trouble : null, bar = $("#unsaved");
  s.className = app.trouble || !app.linked ? "bad" : "";
  const lost = {
    away: `${NAME} is not running. Start it again, your changes wait here.`,
    locked: `${NAME} was started again. Open ${NAME} once, and this page goes on by itself. Nothing is lost.`,
    gone: "This board is not there any more. It may be in the trash.",
  }[app.why];
  s.textContent = t ? (t.unsaved ? "" : t.text) : app.linked || !app.ready ? "" : lost;
  bar.hidden = !t?.unsaved;
  if (t?.unsaved && bar.dataset.says !== t.text) {
    bar.dataset.says = t.text;
    // The page itself goes along when the program says "moved".
    const go = h("button", { type: "button", class: "yes", on: () => void post("/unsaved/new").catch((e) => note((e as Error).message, 9000)) }, "Save as a new board");
    bar.replaceChildren(h("p", {}, h("b", {}, "This board is not being saved. "), t.text), go);
  }
}

let lost = 0;
on("link", () => {
  // A short break is nobody's business.
  clearTimeout(lost);
  lost = window.setTimeout(drawState, app.linked ? 0 : 900);
});
on("undo", () => {
  ($("#undo") as HTMLButtonElement).disabled = !app.undo;
  ($("#redo") as HTMLButtonElement).disabled = !app.redo;
});
on(["items", "link"], counts);
on("view", () => ($("#all").textContent = `${Math.round(view.zoom * 100)}%`));

// Everything that can be found by its name

const chose = () => selection.size > 0;
actions.push(
  { name: "Write to the agent", key: "/", also: "chat say ask", run: () => chat.open(true) },
  { name: "Show the agent something", key: "K", also: "point circle laser", run: () => pick("point") },
  { name: "Tidy the selection", also: "arrange clean layout align", when: () => selection.size > 1, run: () => void tidy() },
  { name: "Tidy the board", also: "arrange clean layout align", run: () => void tidy([]) },
  { name: "Go inside", key: "Enter", also: "box deeper level open zoom", when: () => selection.size === 1 && ["box", "note", "text", "image"].includes(items.get([...selection][0]!)?.kind ?? ""), run: () => goInside(items.get([...selection][0]!)!) },
  { name: "Out of this box", key: "Esc", also: "back up level leave", when: () => !!here.inside, run: () => void back() },
  { name: "Put in a box", also: "group nest inside wrap level", when: chose, run: boxUp },
  { name: "Take out of this box", also: "ungroup nest outside level", when: () => !!items.get([...selection][0] ?? "")?.inside, run: takeOutOf },
  { name: "Names only", key: "1", also: "levels close shut boxes", when: hasLevels, run: () => toLevel(1) },
  { name: "Open every box once", key: "2", also: "levels detail inside", when: hasLevels, run: () => toLevel(2) },
  { name: "Open everything", key: "0", also: "levels detail inside all expand", when: hasLevels, run: () => toLevel(ALL) },
  { name: "Preview of what is in the boxes", also: "levels eye picture peek", when: hasLevels, run: () => setPreview(!here.preview) },
  { name: "Show everything", get key() { return hasLevels() ? undefined : "1"; }, also: "fit zoom overview", run: () => overview() },
  { name: "Show what is open", also: "pain question task todo filter", when: () => !openButton.hidden, run: () => openButton.click() },
  ...things.map((t) => ({ name: `Insert: ${t.name.toLowerCase()}`, also: `new add ${t.also}`, run: t.act })),
  { name: `Copy the board as text (${LANGUAGE})`, also: "export mermaid lines", run: () => void copyLines(null) },
  { name: "Undo", key: `${CMD}Z`, when: () => app.undo, run: undo },
  { name: "Redo", key: mac ? "⇧⌘Z" : "Ctrl Y", when: () => app.redo, run: redo },
  ...stops.map(({ id, name, key }) => ({ name: id === "select" ? "Select" : `New ${name.toLowerCase()}`, key, also: "tool draw", run: () => pick(id as Tool) })),
  { name: "Duplicate", key: `${CMD}D`, when: chose, run: duplicate },
  { name: "Done, not done", key: "X", when: chose, run: toggleDone },
  { name: "Delete", key: "Delete", also: "remove", when: chose, run: removeChosen },
  { name: "Export", also: "save share print download", run: () => void openExport() },
  { name: "Save as picture (PNG)", also: "export image", run: () => void takeOut("png") },
  { name: "Save as PDF", also: "export print paper document", run: () => void takeOut("pdf") },
  { name: "Save as drawing (SVG)", also: "export vector", run: () => void takeOut("svg") },
  { name: "Words under the buttons", also: "labels dock names", run: () => (words.on = !words.on) },
  { name: "Look", also: "theme colours background style", run: looks },
  { name: "Night", also: "theme dark colours", when: () => paint.key !== "night", run: () => dress({ look: "glass", light: "night" }) },
  { name: "Day", also: "theme light colours", when: () => paint.key !== "day", run: () => dress({ look: "glass", light: "day" }) },
  { name: "Notebook", also: "theme paper ink sketch", when: () => paint.key !== "notebook", run: () => dress({ look: "notebook" }) },
  ...Object.entries(PALETTES).map(([p, [name]]) => ({ name: `Palette: ${name}`, also: "theme colours background board", when: () => app.palette !== p, run: () => paletteOf(p) })),
  { name: "Palette: none", also: "theme colours board", when: () => !!app.palette, run: () => paletteOf("") },
  { name: `Set up ${NAME}`, also: "welcome questions settings look agent start", run: () => hooks.setUp() },
  { name: "Connect an agent", also: "mcp claude codex", run: connectHelp },
  { name: "Shortcuts", key: "?", also: "help keys", run: shortcuts },
);

// What agents suggest, all at once

const maybes = $("#maybes");
let suggested = "";
function drawIdeas(): void {
  const some = ideas(), by = [...new Set(some.map((i) => i.by).filter(Boolean))], who = by.length === 1 ? by[0]! : "Your AI";
  const now = !some.length ? "" : narrow() ? `${some.length} ${some.length === 1 ? "idea" : "ideas"}` : `${who} suggests ${some.length === 1 ? "one thing" : `${some.length} things`}`;
  if (now === suggested) return;
  suggested = now;
  maybes.hidden = !now;
  maybes.replaceChildren(
    h("button", { title: "Show them", on: () => showThem(ideas().map((i) => i.id), 1, true) }, now),
    h("button", { class: "yes", on: () => decide(ideas(), true) }, icon(YES), some.length > 1 ? "Keep all" : "Keep"),
    h("button", { on: () => decide(ideas(), false) }, icon(NO), some.length > 1 ? "Drop all" : "Drop"),
  );
}
on(["items", "level"], drawIdeas);
addEventListener("resize", drawIdeas);

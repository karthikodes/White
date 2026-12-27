// The name of the board, and behind it the list of all others: search, a new one, earlier versions, the trash.
import { blank, type Item } from "./look.ts";
import { stopEditing } from "./edit.ts";
import { extraKeys } from "./input.ts";
import { api, pageId, post } from "./key.ts";
import { showInstead } from "./more.ts";
import { showThem, visit } from "./levels.ts";
import { fit, goTo as glideTo } from "./motion.ts";
import { actions } from "./palette.ts";
import { close as closePop, h, icon, note, pop } from "./dom.ts";
import { size } from "./files.ts";
import { openWall } from "./wall.ts";
import { app, fold, here, hooks, on, opened, send, settled, view } from "./state.ts";

export interface Listed {
  id: string;
  title: string;
  items: number;
  open: number;
  changed: number;
  mini: string;
  trouble: string | null;
  agents: string[];
  /** The board and its files, in bytes. */
  size: number;
}
export interface Project {
  id: string;
  name: string;
  folder: string;
  here: boolean;
  /** One file that somebody opened where it lies. */
  alone: boolean;
  used: number;
  pages: Listed[];
}
interface Found {
  page: string;
  title: string;
  item: string;
  text: string;
  what: string;
}
export interface All {
  projects: Project[];
  found: Found[];
  trash: number;
  now: number;
}

const title = document.querySelector<HTMLElement>("#title")!, back = document.querySelector<HTMLElement>("#back")!;
const NEW = "New board";

// Going from page to page is ordinary browsing, so back works, and nothing of one page can stay behind on another

const TRAIL = "white-trail", AIM = "white-aim";
const trail = (): string[] => JSON.parse(sessionStorage.getItem(TRAIL) ?? "[]");
export async function goTo(id: string, item = ""): Promise<void> {
  stopEditing();
  closePop();
  if (id === pageId) return item ? show(item) : undefined;
  await settled();
  sessionStorage.setItem(TRAIL, JSON.stringify([...trail(), pageId].slice(-30)));
  if (item) sessionStorage.setItem(AIM, item);
  location.href = `/p/${id}`;
}
function show(id: string): void {
  showThem([id], 1, true);
}
back.append(icon("M12.2 4.5 6.7 10l5.5 5.5"));
back.hidden = !trail().length;
back.onclick = async () => {
  const t = trail(), last = t.pop();
  sessionStorage.setItem(TRAIL, JSON.stringify(t));
  stopEditing();
  await settled();
  if (last) location.href = `/p/${last}`;
};
let first = true;
on("link", () => {
  if (!app.linked || !first) return;
  first = false;
  const aim = sessionStorage.getItem(AIM);
  sessionStorage.removeItem(AIM);
  if (aim) setTimeout(() => show(aim), 60);
});

// The list

export const ago = (then: number, now: number) => {
  const s = Math.max(0, now - then), d = new Date(then * 1000);
  if (s < 90) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  const time = d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const days = Math.round((new Date(now * 1000).setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86_400_000);
  if (days < 1) return time;
  if (days === 1) return `yesterday ${time}`;
  return days < 7 ? `${d.toLocaleDateString([], { weekday: "long" })} ${time}` : d.toLocaleDateString([], { day: "numeric", month: "short", year: "numeric" });
};
export const TRASH = "M4 5.5h12M8 5.5V3.8h4v1.7M5.5 5.5l.8 11h7.4l.8-11";

function row(p: Listed, now: number): HTMLElement {
  const small = h("span", { class: "mini" });
  // Drawn by the program from places and colours only.
  small.innerHTML = p.mini;
  const facts = p.trouble ? `Cannot be opened: ${p.trouble}` : [p.agents.length ? `${p.agents.join(" and ")} ${p.agents.length > 1 ? "are" : "is"} here` : "", p.open ? `${p.open} open` : "", p.items ? "" : "empty", ago(p.changed, now)].filter(Boolean).join(", ");
  const go = h("button", { class: "row page", ...(p.id === pageId ? { "aria-current": "page" } : {}), disabled: !!p.trouble, on: () => void goTo(p.id) },
    small, h("span", {}, h("b", {}, p.title), h("small", { class: p.trouble ? "bad" : p.agents.length ? "hi" : "" }, facts)));
  return h("div", { class: "pagerow" }, go, !p.trouble && h("button", { class: "drop", title: "Move to the trash", "aria-label": `Move ${p.title} to the trash`, on: () => void drop(p) }, icon(TRASH)));
}

export async function fetchAll(find = ""): Promise<All> {
  return (await api("/list", {}, find ? { find } : {})).json();
}

/** What this board is called, its pages, and what else belongs to it alone. All others are on the wall. */
async function open(): Promise<void> {
  stopEditing();
  const all = await fetchAll().catch(() => null);
  if (!all) return note("Not connected to the board program.");
  const name = h("input", { type: "text", class: "name", value: app.title, maxLength: 80, "aria-label": "Name of this board", spellcheck: false }) as HTMLInputElement;
  const rename = () => {
    const t = name.value.trim();
    if (t && t !== app.title) send({ t: "title", title: t });
  };
  name.addEventListener("change", rename);
  name.addEventListener("keydown", (e) => {
    e.stopPropagation();
    if (e.key === "Escape") name.value = app.title;
    if (e.key === "Enter" || e.key === "Escape") {
      name.blur();
      closePop();
    }
  });
  const here = all.projects.find((p) => p.here);
  pop(title, [
    name,
    h("div", { class: "pages" },
      ...((here?.pages.length ?? 0) > 1 ? here!.pages.map((p) => row(p, all.now)) : []),
      h("button", { class: "row add", on: () => void add(here!) }, icon("M10 4v12M4 10h12"), (here?.pages.length ?? 0) > 1 ? "Another page here" : "Add a second page to this board")),
    h("hr"),
    h("button", { class: "row", on: () => (closePop(), void openWall()) }, "All boards", h("kbd", {}, "G")),
    h("button", { class: "row", on: () => void add() }, NEW),
    h("button", { class: "row", on: () => void versions() }, "Earlier versions"),
  ]);
  // A board without a name wants one. Otherwise nothing takes the keyboard, and a phone keeps its screen.
  if (app.title === NEW) name.select();
}
// In a box the title is the way back to the page.
title.onclick = () => (here.inside ? visit(null) : void open());

// The pages of this project, as small tabs under the title. In a box the way inside stands there instead, and on a phone
// the title says which one of how many this is.

const tabs = document.querySelector<HTMLElement>("#tabs")!;
let beside: Listed[] = [], known = "";
export async function drawTabs(anew = true): Promise<void> {
  if (anew) {
    const all = await fetchAll().catch(() => null);
    if (!all) return;
    beside = all.projects.find((p) => p.here)?.pages.filter((p) => !p.trouble) ?? [];
  }
  const at = beside.findIndex((p) => p.id === pageId), many = beside.length > 1 && at >= 0;
  title.toggleAttribute("data-many", many);
  if (many) title.dataset.many = `${at + 1} of ${beside.length}`;
  tabs.hidden = !many;
  // Under the title, wherever that stands.
  tabs.style.left = `${title.getBoundingClientRect().left}px`;
  const key = JSON.stringify(beside.map((p) => [p.id, p.id === pageId ? app.title : p.title]));
  if (key === known || !many) return;
  known = key;
  tabs.replaceChildren(
    ...beside.map((p) => h("button", { ...(p.id === pageId ? { "aria-current": "page" } : {}), title: p.id === pageId ? "This page" : `Go to ${p.title}`, on: () => (p.id === pageId ? void open() : void goTo(p.id)) }, p.id === pageId ? app.title : p.title)),
    h("button", { class: "plus", title: "Another page", "aria-label": "Another page", on: () => void fetchAll().then((a) => add(a.projects.find((p) => p.here))) }, icon("M10 5v10M5 10h10")),
  );
  tabs.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" });
}
/** The page after this one, or before it. After the last one comes the first. */
async function turn(by: number): Promise<void> {
  const now = () => beside.findIndex((p) => p.id === pageId);
  // Right after a page has opened its neighbours are not known yet.
  if (now() < 0) await drawTabs();
  const at = now();
  if (at < 0 || beside.length < 2) return note("This board has one page. Press G for all boards.", 3000);
  void goTo(beside[(at + by + beside.length) % beside.length]!.id);
}
addEventListener("keydown", (e) => {
  // A browser keeps Ctrl Tab for its own tabs. In a window of its own White gets it.
  const tab = e.key === "Tab" && e.ctrlKey, page = (e.key === "PageDown" || e.key === "PageUp") && !(document.activeElement instanceof HTMLTextAreaElement) && !document.querySelector("dialog[open]");
  if (!tab && !page || document.documentElement.classList.contains("walking")) return;
  e.preventDefault();
  void turn(tab ? (e.shiftKey ? -1 : 1) : e.key === "PageDown" ? 1 : -1);
}, true);
let others = "";
on("agents", () => {
  // An agent may have made a page beside this one.
  const now = JSON.stringify(app.elsewhere);
  if (now !== others) others = now, void drawTabs();
});
document.addEventListener("visibilitychange", () => !document.hidden && app.ready && void drawTabs());

export async function add(to?: Project): Promise<void> {
  const { page } = await post("/new", to ? { project: to.id } : {});
  if (page === pageId) return closePop(), note("This one is new and empty already.");
  await goTo(page);
}

export async function drop(p: Listed, then: () => unknown = open): Promise<void> {
  if (p.id === pageId) await settled();
  const r = await api("/trash", { method: "POST" }, { page: p.id });
  if (!r.ok) return note(await r.text());
  const { name, next } = await r.json();
  const undo = async () => {
    const { page } = await post("/restore", { name });
    p.id === pageId ? void (location.href = `/p/${page}`) : void then();
  };
  if (p.id === pageId) {
    sessionStorage.setItem("white-dropped", JSON.stringify({ title: p.title, name }));
    location.replace(`/p/${next}`);
    return;
  }
  closePop();
  await then();
  void drawTabs();
  note(`"${p.title}" is in the trash.`, 9000, name ? ["Put it back", undo] : undefined);
}
/** The page this tab showed was moved to the trash, here or in another tab. */
/** A board that could not be saved goes on in a new file. */
hooks.moved = (page: string) => location.replace(`/p/${page}`);
hooks.gone = () => {
  sessionStorage.setItem("white-dropped", JSON.stringify({ title: app.title, name: "" }));
  location.replace("/");
};
const dropped = JSON.parse(sessionStorage.getItem("white-dropped") ?? "null") as { title: string; name: string } | null;
sessionStorage.removeItem("white-dropped");
if (dropped) {
  note(`"${dropped.title}" is in the trash.`, 9000, dropped.name ? ["Put it back", async () => void (location.href = `/p/${(await post("/restore", { name: dropped.name })).page}`)] : undefined);
}

export async function trash(by: HTMLElement = title): Promise<void> {
  const all = (await (await api("/trash")).json()) as { name: string; title: string; at: number; size: number }[];
  const now = Date.now() / 1000;
  closePop();
  const boards = all.length === 1 ? "1 board" : `${all.length} boards`, weight = size(all.reduce((n, t) => n + t.size, 0));
  // Asks once, in the same place. Only what is shown here goes, not what somebody throws away meanwhile.
  const foot = h("div", { class: "empties" }), ask = () => {
    const keep = h("button", { type: "button", on: () => foot.replaceChildren(empty) }, "Keep");
    foot.replaceChildren(h("p", { role: "alert" }, `Delete ${boards} for good? This cannot be undone.`), h("div", { class: "choices" },
      h("button", { type: "button", class: "bad", on: async () => {
        closePop();
        await post("/trash/empty", { names: all.map((t) => t.name) }).then(() => note(`${boards} deleted, ${weight} freed.`), (e) => note((e as Error).message));
      } }, "Delete"), keep));
    keep.focus();
  };
  const empty = h("button", { type: "button", class: "row", on: ask }, "Empty trash", h("kbd", {}, `${boards}, ${weight}`));
  foot.append(empty);
  pop(by, [
    h("h2", {}, "Trash"),
    ...all.map((t) => h("button", { class: "row", on: async () => goTo((await post("/restore", { name: t.name })).page) }, t.title || "Without a name", h("kbd", {}, `${ago(t.at, now)}, ${size(t.size)}`))),
    h("p", {}, "A click puts a board back where it was. White deletes nothing here by itself."),
    ...(all.length ? [foot] : []),
  ]);
}

// Earlier versions

const trial = document.querySelector<HTMLElement>("#trial")!;
let looking: typeof view | null = null;
async function versions(): Promise<void> {
  const { versions, now } = (await (await api("/versions")).json()) as { versions: { at: number; why: string }[]; now: number };
  closePop();
  const why: Record<string, string> = { outside: "written by another program", before: "before going back" };
  pop(title, [
    h("h2", {}, "Earlier versions"),
    ...versions.map((v) => h("button", { class: "row", on: () => void look(v.at, ago(v.at, now)) }, ago(v.at, now), why[v.why] ? h("kbd", {}, why[v.why]!) : null)),
    h("p", {}, versions.length ? "Look at one first. Going back can be undone." : "None yet. White keeps one now and then while you work, twenty for each board."),
  ]);
}
async function look(at: number, when: string): Promise<void> {
  closePop();
  const r = await api("/version", {}, { at: String(at) });
  if (!r.ok) return note(await r.text());
  const old = (await r.json()) as { items: Item[] };
  // The page itself, whatever box one is in.
  if (here.inside || opened.size) visit(null, undefined, false);
  showInstead(fold(new Map(old.items.map((i) => [i.id, { ...blank(i.id, i.kind), ...i, snug: !!i.snug }])), null).items);
  looking = { ...view };
  const close = () => showInstead(null);
  trial.replaceChildren(h("span", {}, `As it was ${when}`), h("button", { on: close }, "Close"), h("button", { class: "yes", on: () => { close(); send({ t: "back", at }); } }, "Go back to this"));
  trial.hidden = false;
  fit(true);
}
hooks.shown = () => {
  if (!looking) return;
  trial.hidden = true;
  glideTo(looking);
  looking = null;
};

// The name, on the board and on the tab

on("title", () => {
  title.textContent = app.title;
  document.title = app.title;
  void drawTabs();
});
extraKeys["g"] = () => void openWall();
actions.push(
  { name: "All boards", key: "G", also: "pages projects list open switch go wall", run: () => void openWall() },
  { name: "Next page", key: "Page Down", also: "tab switch go", when: () => beside.length > 1, run: () => turn(1) },
  { name: "New board", also: "page create", run: () => void add() },
  { name: "Earlier versions", also: "history back undo", run: () => void versions() },
  { name: "Rename the board", also: "title name", run: () => void open().then(() => document.querySelector<HTMLInputElement>("#pop .name")?.select()) },
);

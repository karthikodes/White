// The name of the board, and behind it the list of all others: search, a new one, earlier versions, the trash.
import { blank, type Item } from "./look.ts";
import { stopEditing } from "./edit.ts";
import { extraKeys } from "./input.ts";
import { api, pageId, post } from "./key.ts";
import { showInstead } from "./more.ts";
import { fit, goTo as glideTo, takeView } from "./motion.ts";
import { actions } from "./palette.ts";
import { close as closePop, h, icon, note, pop } from "./dom.ts";
import { size } from "./files.ts";
import { app, boundsOf, hooks, items, on, select, send, settled, view } from "./state.ts";

interface Listed {
  id: string;
  title: string;
  items: number;
  open: number;
  changed: number;
  mini: string;
  trouble: string | null;
  agents: string[];
}
interface Project {
  id: string;
  name: string;
  folder: string;
  here: boolean;
  pages: Listed[];
}
interface Found {
  page: string;
  title: string;
  item: string;
  text: string;
  what: string;
}
interface All {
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
  const r = items.has(id) ? boundsOf(items.get(id)!) : null;
  if (!r) return;
  select([id]);
  takeView();
  fit(true, { x: r.x - 260, y: r.y - 180, w: r.w + 520, h: r.h + 360 }, 1);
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

const ago = (then: number, now: number) => {
  const s = Math.max(0, now - then), d = new Date(then * 1000);
  if (s < 90) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  const time = d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const days = Math.round((new Date(now * 1000).setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86_400_000);
  if (days < 1) return time;
  if (days === 1) return `yesterday ${time}`;
  return days < 7 ? `${d.toLocaleDateString([], { weekday: "long" })} ${time}` : d.toLocaleDateString([], { day: "numeric", month: "short", year: "numeric" });
};
const TRASH = "M4 5.5h12M8 5.5V3.8h4v1.7M5.5 5.5l.8 11h7.4l.8-11";

function row(p: Listed, now: number): HTMLElement {
  const small = h("span", { class: "mini" });
  // Drawn by the program from places and colours only.
  small.innerHTML = p.mini;
  const facts = p.trouble ? `Cannot be opened: ${p.trouble}` : [p.agents.length ? `${p.agents.join(" and ")} ${p.agents.length > 1 ? "are" : "is"} here` : "", p.open ? `${p.open} open` : "", p.items ? "" : "empty", ago(p.changed, now)].filter(Boolean).join(", ");
  const go = h("button", { class: "row page", ...(p.id === pageId ? { "aria-current": "page" } : {}), disabled: !!p.trouble, on: () => void goTo(p.id) },
    small, h("span", {}, h("b", {}, p.title), h("small", { class: p.trouble ? "bad" : p.agents.length ? "hi" : "" }, facts)));
  return h("div", { class: "pagerow" }, go, !p.trouble && h("button", { class: "drop", title: "Move to the trash", "aria-label": `Move ${p.title} to the trash`, on: () => void drop(p) }, icon(TRASH)));
}

async function fetchAll(find = ""): Promise<All> {
  return (await api("/list", {}, find ? { find } : {})).json();
}

let showAll = false;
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
  const find = h("input", { type: "search", placeholder: "Search all boards", "aria-label": "Search all boards", spellcheck: false }) as HTMLInputElement;
  const list = h("div", { class: "pages" });
  let asked = 0;
  find.addEventListener("input", async () => {
    const n = ++asked, q = find.value.trim(), a = await fetchAll(q);
    if (n === asked) draw(q ? a : all, q);
  });
  const draw = (a: All, q: string) => {
    if (q) {
      const titles = a.projects.flatMap((p) => p.pages).filter((p) => p.title.toLowerCase().includes(q.toLowerCase()));
      list.replaceChildren(
        ...titles.slice(0, 6).map((p) => row(p, a.now)),
        ...a.found.map((f) => h("button", { class: "row found", on: () => void goTo(f.page, f.item) }, h("span", {}, h("b", {}, f.text), h("small", {}, `${f.what} on ${f.title}`)))),
        ...(titles.length + a.found.length ? [] : [h("p", {}, "Nothing with these words.")]),
      );
      return;
    }
    const here = a.projects.find((p) => p.here), rest = a.projects.filter((p) => !p.here);
    const many = (here?.pages.length ?? 0) > 1, few = showAll ? rest.length : 6;
    list.replaceChildren(
      ...(many ? [h("h3", {}, here!.name), ...here!.pages.map((p) => row(p, a.now))] : []),
      h("button", { class: "row add", on: () => void add(here!) }, icon("M10 4v12M4 10h12"), many ? "Another page here" : "Add a second page to this board"),
      ...(rest.length ? [h("h3", {}, "Other boards")] : []),
      ...rest.slice(0, few).flatMap((p) => (p.pages.length > 1 ? [h("h4", {}, p.name), ...p.pages.slice(0, showAll ? 99 : 4).map((x) => row(x, a.now))] : p.pages.map((x) => row(x, a.now)))),
      ...(rest.length > few ? [h("button", { class: "row", on: () => { showAll = true; draw(a, ""); } }, `Show all ${rest.length}`)] : []),
    );
  };
  draw(all, "");
  pop(title, [
    name,
    ...(all.projects.length > 1 || (all.projects[0]?.pages.length ?? 0) > 1 ? [find] : []),
    list,
    h("hr"),
    h("div", { class: "foot" },
      h("button", { class: "yes", on: () => void add() }, icon("M10 4v12M4 10h12"), NEW),
      h("button", { on: () => void versions() }, "Earlier versions"),
      ...(all.trash ? [h("button", { on: () => void trash() }, `Trash (${all.trash})`)] : [])),
  ]);
  // A board without a name wants one. Otherwise nothing takes the keyboard, and a phone keeps its screen.
  if (app.title === NEW) name.select();
}
title.onclick = () => void open();

async function add(to?: Project): Promise<void> {
  const { page } = await post("/new", to ? { project: to.id } : {});
  if (page === pageId) return closePop(), note("This one is new and empty already.");
  await goTo(page);
}

async function drop(p: Listed): Promise<void> {
  if (p.id === pageId) await settled();
  const r = await api("/trash", { method: "POST" }, { page: p.id });
  if (!r.ok) return note(await r.text());
  const { name, next } = await r.json();
  const undo = async () => {
    const { page } = await post("/restore", { name });
    p.id === pageId ? void (location.href = `/p/${page}`) : void open();
  };
  if (p.id === pageId) {
    sessionStorage.setItem("white-dropped", JSON.stringify({ title: p.title, name }));
    location.replace(`/p/${next}`);
    return;
  }
  closePop();
  await open();
  note(`"${p.title}" is in the trash.`, 9000, name ? ["Put it back", undo] : undefined);
}
/** The page this tab showed was moved to the trash, here or in another tab. */
hooks.gone = () => {
  sessionStorage.setItem("white-dropped", JSON.stringify({ title: app.title, name: "" }));
  location.replace("/");
};
const dropped = JSON.parse(sessionStorage.getItem("white-dropped") ?? "null") as { title: string; name: string } | null;
sessionStorage.removeItem("white-dropped");
if (dropped) {
  note(`"${dropped.title}" is in the trash.`, 9000, dropped.name ? ["Put it back", async () => void (location.href = `/p/${(await post("/restore", { name: dropped.name })).page}`)] : undefined);
}

async function trash(): Promise<void> {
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
  pop(title, [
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
  showInstead(new Map(old.items.map((i) => [i.id, { ...blank(i.id, i.kind), ...i }])));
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
});
extraKeys["g"] = () => void open();
actions.push(
  { name: "All boards", key: "G", also: "pages projects list open switch go", run: () => void open() },
  { name: "New board", also: "page create", run: () => void add() },
  { name: "Earlier versions", also: "history back undo", run: () => void versions() },
  { name: "Rename the board", also: "title name", run: () => void open().then(() => document.querySelector<HTMLInputElement>("#pop .name")?.select()) },
);

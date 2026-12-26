// All boards as pictures on a wall, by project, the last used first. G opens it, and so does the sign at the top left.
import { $, close, h, icon, narrow, note, pop } from "./dom.ts";
import { stopEditing } from "./edit.ts";
import { size } from "./files.ts";
import { api, pageId, post } from "./key.ts";
import { TRASH, add, ago, drawTabs, drop, fetchAll, goTo, trash, type All, type Listed, type Project } from "./pages.ts";
import { paint } from "./paint.ts";

// Not a modal one: the trash and the short notes have to show above it.
const wall = $<HTMLDialogElement>("#wall"), PLUS = "M10 4v12M4 10h12";

/** Pictures that were drawn already, until the board or the look changes. */
const drawn = new Map<string, string>();
const near = new IntersectionObserver((list) => {
  for (const e of list) if (e.isIntersecting) near.unobserve(e.target), void picture(e.target as HTMLElement);
}, { root: wall, rootMargin: "400px" });
async function picture(frame: HTMLElement): Promise<void> {
  const [id, changed] = [frame.dataset.page!, frame.dataset.changed!], key = `${id} ${changed} ${paint.key}`;
  let url = drawn.get(key);
  if (!url) {
    const r = await api(`/picture/${id}`, {}, { look: paint.key }).catch(() => null);
    if (!r?.ok) return;
    drawn.set(key, (url = URL.createObjectURL(await r.blob())));
  }
  const i = new Image();
  i.alt = "";
  i.src = url;
  await i.decode().catch(() => {});
  if (frame.isConnected) frame.replaceChildren(i);
}

function card(p: Listed, now: number, words = ""): HTMLElement {
  const frame = h("span", { class: "frame", "data-page": p.id, "data-changed": String(p.changed) });
  // At once, from places and colours only. The picture comes when it is near enough to be seen.
  frame.innerHTML = p.mini;
  if (p.items && !p.trouble) near.observe(frame);
  const facts = p.trouble ? `Cannot be opened: ${p.trouble}` : [p.agents.length ? `${p.agents.join(" and ")} ${p.agents.length > 1 ? "are" : "is"} here` : "", p.open ? `${p.open} open` : "", p.items ? size(p.size) : "empty", ago(p.changed, now)].filter(Boolean).join(", ");
  const go = h("button", { class: "card", ...(p.id === pageId ? { "aria-current": "page" } : {}), disabled: !!p.trouble, on: () => (wall.close(), void goTo(p.id)) },
    frame, h("b", {}, p.title), h("small", { class: p.trouble ? "bad" : p.agents.length ? "hi" : "" }, words || facts));
  const all = h("div", { class: "hangs", "data-page": p.id }, go, !p.trouble && h("button", { class: "drop", title: "Move to the trash", "aria-label": `Move ${p.title} to the trash`, on: () => void drop(p, draw) }, icon(TRASH)));
  if (!p.trouble && !narrow()) carry(all, p);
  return all;
}

let shown: All | null = null;
/** What hangs together: a project with several pages, or all boards that have only one. */
interface Group {
  name: string;
  project: Project | null;
  pages: Listed[];
  used: number;
}
function groups(a: All): Group[] {
  const many = a.projects.filter((p) => p.pages.length > 1).map((p): Group => ({ name: p.name, project: p, pages: p.pages, used: p.here ? Infinity : p.used }));
  const single = a.projects.filter((p) => p.pages.length === 1);
  if (single.length) many.push({ name: many.length ? "Boards of one page" : "Your boards", project: null, pages: single.map((p) => p.pages[0]!), used: Math.max(...single.map((p) => (p.here ? Infinity : p.used))) });
  return many.sort((x, y) => (y.used === x.used ? 0 : y.used - x.used));
}

const find = h("input", { type: "search", placeholder: "Search all boards", "aria-label": "Search all boards", spellcheck: false }) as HTMLInputElement;
const body = h("div", { class: "groups" }), foot = h("div", { class: "foot" });
let asked = 0;
async function draw(): Promise<void> {
  const n = ++asked, q = find.value.trim(), a = await fetchAll(q).catch(() => null);
  if (n !== asked) return;
  if (!a) return wall.close(), note("Not connected to the board program.");
  shown = a;
  if (q) {
    const titles = a.projects.flatMap((p) => p.pages).filter((p) => p.title.toLowerCase().includes(q.toLowerCase()));
    body.replaceChildren(
      ...(titles.length ? [h("section", {}, h("h2", {}, "Boards"), h("div", { class: "cards" }, ...titles.slice(0, 12).map((p) => card(p, a.now))))] : []),
      ...(a.found.length ? [h("section", {}, h("h2", {}, "On the boards"), h("div", { class: "finds" }, ...a.found.map((f) => h("button", { class: "row found", on: () => (wall.close(), void goTo(f.page, f.item)) }, h("span", {}, h("b", {}, f.text), h("small", {}, `${f.what} on ${f.title}`))))))] : []),
      ...(titles.length + a.found.length ? [] : [h("p", { class: "none" }, "Nothing with these words.")]),
    );
  } else {
    body.replaceChildren(...groups(a).map((g) => h("section", { "data-project": g.project?.id ?? "" },
      h("h2", {}, g.name, h("small", {}, `${g.pages.length === 1 ? "1 page" : `${g.pages.length} pages`}, ${size(g.pages.reduce((n, p) => n + p.size, 0))}`)),
      h("div", { class: "cards" }, ...g.pages.map((p) => card(p, a.now)),
        ...(g.project ? [h("div", { class: "hangs" }, h("button", { class: "card new", on: () => (wall.close(), void add(g.project!)) }, h("span", { class: "frame" }, icon(PLUS)), h("b", {}, "Another page")))] : [])))));
  }
  const bin = h("button", { on: () => void trash(bin) }, icon(TRASH), `Trash (${a.trash})`);
  foot.replaceChildren(...(a.trash ? [bin] : []), ...(sweep ? [sweep] : []));
}
interface Spare {
  page: string;
  title: string;
  name: string;
  size: number;
}
const BROOM = "M12.500 3.500 8.500 9M5 9.500l6.500 3.500-2 4.500c-3 0-5.500-1.500-7-3.500zM8.500 9 5 9.500M11.500 13 8.500 9".replaceAll(".500", ".5");
let sweep: HTMLElement | null = null;
/** Files that lie beside the boards and that nothing needs any more. Looked for when the wall is open already. */
async function look(): Promise<void> {
  const all = (await (await api("/unused")).json().catch(() => [])) as Spare[];
  sweep?.remove();
  sweep = null;
  if (!all.length) return;
  const weight = size(all.reduce((n, f) => n + f.size, 0)), count = all.length === 1 ? "1 file" : `${all.length} files`;
  const by = (sweep = h("button", { on: () => cleanUp(by, all, count, weight) }, icon(BROOM), `Clean up (${weight})`));
  foot.append(by);
}
function cleanUp(by: HTMLElement, all: Spare[], count: string, weight: string): void {
  // The words of a PDF lie beside it. One knows them by the PDF.
  const seen = all.filter((f) => !f.name.endsWith(".pdf.txt")).sort((a, b) => b.size - a.size), few = seen.slice(0, 8);
  const called = (n: string) => (/^[0-9a-f]{16}\./.test(n) ? `A picture (${n.split(".")[1]})` : n.replace(/-[0-9a-f]{8}(\.[^.]+)$/, "$1"));
  const at = h("div", { class: "empties" });
  const ask = () => {
    const keep = h("button", { type: "button", on: () => at.replaceChildren(go) }, "Keep");
    at.replaceChildren(h("p", { role: "alert" }, `Delete ${count} for good? This cannot be undone.`), h("div", { class: "choices" },
      h("button", { type: "button", class: "bad", on: async () => {
        close();
        const r = await api("/unused", { method: "POST", body: JSON.stringify(all.map(({ page, name }) => ({ page, name }))), headers: { "content-type": "application/json" } }).catch(() => null);
        if (!r?.ok) return note(r ? await r.text() : "Not connected to the board program.");
        const { gone, freed } = await r.json();
        note(!gone ? "Nothing was deleted. All of it is needed again." : gone === 1 ? `1 file deleted, ${size(freed)} freed.` : `${gone} files deleted, ${size(freed)} freed.`);
        await draw();
        void look();
      } }, "Delete"), keep));
    keep.focus();
  };
  const go = h("button", { type: "button", class: "row", on: ask }, "Remove them", h("kbd", {}, `${count}, ${weight}`));
  at.append(go);
  pop(by, [
    h("h2", {}, "Files nobody uses"),
    ...few.map((f) => h("p", { class: "spare" }, called(f.name), h("small", {}, `${f.title}, ${size(f.size)}`))),
    ...(seen.length > few.length ? [h("p", {}, `and ${seen.length - few.length} more`)] : []),
    h("p", {}, "No board shows them, no earlier version needs them, and no undo would bring them back."),
    at,
  ], "above");
}
export async function openWall(): Promise<void> {
  if (wall.open) return wall.close();
  stopEditing();
  find.value = "";
  wall.replaceChildren(
    h("header", {}, h("h1", {}, "All boards"), find,
      h("button", { class: "yes", on: () => (wall.close(), void add()) }, icon(PLUS), "New board"),
      h("button", { class: "round", "aria-label": "Close", title: "Close (Esc)", on: () => wall.close() }, icon("M5.5 5.5l9 9M14.5 5.5l-9 9"))),
    body, foot);
  await draw();
  if (!shown) return;
  wall.show();
  void look();
  // On a phone the keyboard would cover half of it.
  if (narrow()) return;
  find.focus();
}
find.addEventListener("input", () => void draw());
wall.addEventListener("close", () => $("#board").focus({ preventScroll: true }));
// Also when nothing on it has the keyboard, as after a click on an empty place or on the strip that holds the window.
addEventListener("keydown", (e) => wall.open && document.activeElement === document.body && keys(e), true);
wall.addEventListener("keydown", keys);
function keys(e: KeyboardEvent): void {
  e.stopPropagation();
  if (e.key === "Escape" && !$("#pop").hidden) return;
  if (e.key === "Escape") return wall.close();
  if (e.key.toLowerCase() === "g" && document.activeElement !== find) return e.preventDefault(), wall.close();
  const by = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, [number, number]>)[e.key];
  if (!by || (document.activeElement === find && by[0])) return;
  // The nearest one that way.
  const all = [...body.querySelectorAll<HTMLElement>(".card:not(:disabled), .found")], from = all.find((c) => c === document.activeElement);
  e.preventDefault();
  if (!from) return void all[0]?.focus();
  const mid = (c: HTMLElement) => { const r = c.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2] as const; }, [x, y] = mid(from);
  const best = all.map((c) => ({ c, d: mid(c) })).filter(({ d }) => (d[0] - x) * by[0] + (d[1] - y) * by[1] > 20)
    .sort((a, b) => { const far = ({ d }: typeof a) => Math.abs(d[0] - x) * (by[0] ? 1 : 3) + Math.abs(d[1] - y) * (by[1] ? 1 : 6); return far(a) - far(b); })[0];
  best ? best.c.focus() : by[1] < 0 && find.focus();
}
$("#logo").onclick = () => void openWall();

// A page is carried to another place in its project, into another project, or out of it

const mark = h("i", { class: "mark" });
/** The line where a carried page would land: before a card, or after the last one. */
function markAt(cards: HTMLElement, next: HTMLElement | undefined): void {
  const at = next ?? [...cards.querySelectorAll<HTMLElement>(".hangs[data-page]")].at(-1);
  if (!at) return;
  cards.append(mark);
  Object.assign(mark.style, { left: `${next ? at.offsetLeft - 10 : at.offsetLeft + at.offsetWidth + 7}px`, top: `${at.offsetTop}px`, height: `${at.querySelector<HTMLElement>(".frame")!.offsetHeight}px` });
}
function carry(it: HTMLElement, p: Listed): void {
  it.addEventListener("pointerdown", (e) => {
    if (e.button || (e.target as HTMLElement).closest(".drop") || find.value.trim()) return;
    const [x0, y0] = [e.clientX, e.clientY], from = it.closest("section")!;
    let ghost: HTMLElement | null = null, to: { project: string | null; before: string | null; name: string } | null = null;
    const move = (e: PointerEvent) => {
      if (!ghost) {
        if (Math.hypot(e.clientX - x0, e.clientY - y0) < 6) return;
        ghost = it.cloneNode(true) as HTMLElement;
        ghost.className = "hangs ghost";
        wall.append(ghost);
        it.classList.add("away");
      }
      ghost.style.translate = `${e.clientX + 12}px ${e.clientY + 10}px`;
      to = null;
      mark.remove();
      wall.querySelectorAll(".joins").forEach((c) => c.classList.remove("joins"));
      const on = document.elementsFromPoint(e.clientX, e.clientY).find((c) => c.closest("section") && !ghost!.contains(c)) as HTMLElement | undefined, section = on?.closest<HTMLElement>("section");
      if (!section) return;
      const cards = [...section.querySelectorAll<HTMLElement>(".hangs[data-page]")].filter((c) => c !== it), id = section.dataset.project!;
      if (id) {
        // Between two pages of a project: before the first one that begins after the pointer.
        const next = cards.find((c) => { const r = c.getBoundingClientRect(); return e.clientY < r.bottom && (e.clientY < r.top || e.clientX < r.x + r.width / 2); });
        to = { project: id, before: next?.dataset.page ?? null, name: "" };
        markAt(section.querySelector(".cards")!, next);
        return;
      }
      const over = on!.closest<HTMLElement>(".hangs[data-page]"), project = over && over !== it ? shown!.projects.find((q) => q.pages[0]!.id === over.dataset.page) : undefined;
      if (project) {
        // On a single board: the two become one project.
        over!.classList.add("joins");
        to = { project: project.id, before: null, name: "" };
      } else if (from.dataset.project) to = { project: null, before: null, name: "" }, markAt(section.querySelector(".cards")!, cards[0]);
    };
    /** Escape puts it back where it was. */
    const stop = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !ghost) return;
      e.preventDefault();
      e.stopPropagation();
      void end(e);
    };
    const end = async (e: Event) => {
      removeEventListener("keydown", stop, true);
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", end);
      removeEventListener("pointercancel", end);
      if (!ghost) return;
      // Letting go is no click on the card. After Escape that comes later.
      const click = (c: Event) => c.stopPropagation(), over = () => setTimeout(() => removeEventListener("click", click, true), 0);
      addEventListener("click", click, true);
      e.type === "keydown" ? addEventListener("pointerup", over, { once: true }) : over();
      ghost.remove();
      mark.remove();
      it.classList.remove("away");
      wall.querySelectorAll(".joins").forEach((c) => c.classList.remove("joins"));
      if (!to || e.type !== "pointerup") return;
      await post("/move", { page: p.id, ...to }).catch((e) => note((e as Error).message, 7000));
      await draw();
      void drawTabs();
    };
    addEventListener("keydown", stop, true);
    addEventListener("pointermove", move);
    addEventListener("pointerup", end);
    addEventListener("pointercancel", end);
  });
}

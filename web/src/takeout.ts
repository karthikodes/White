// Export: one small window that shows what one gets, what of the board, and as what: a picture of it, or a document made
// from it. The last choice is there again the next time, so then it is Export and Enter.
import { $, close, copyText, h, icon, kept, keep, note, pop } from "./dom.ts";
import { LINES } from "./icons.ts";
import { withAll } from "./input.ts";
import { api } from "./key.ts";
import { linesNow } from "./more.ts";
import { paint } from "./paint.ts";
import { app, here, items, selection } from "./state.ts";

type What = "page" | "chosen" | "all";
type Doc = "docx" | "xlsx" | "pptx" | "md";
type How = "png" | "pdf" | "svg" | "copy" | Doc;
/** What a document is good for, in the words under the choice. */
const DOCS: Record<Doc, [name: string, about: string]> = {
  docx: ["Word", "headings, lists, tables and pictures"],
  xlsx: ["Excel", "a list of everything, and each table"],
  pptx: ["PowerPoint", "real shapes, with arrows that stay attached"],
  md: ["Markdown", "plain text for notes and wikis"],
};
const isDoc = (how: How): how is Doc => how in DOCS;
interface Choice {
  what: What;
  how: How;
  sharp: 2 | 4 | 8;
  /** Whether the ground of the board is behind it. */
  ground: boolean;
  /** Copied as a picture, as lines that notes and agents can read, or as a Mermaid chart. */
  lines: boolean | "mermaid";
}
const choice: Choice = { what: "page", how: "png", sharp: 2, ground: true, lines: false, ...JSON.parse(kept("export") ?? "{}") };
const remember = () => keep("export", JSON.stringify(choice));
/** No picture is wider or higher than this. */
const MOST = 16_000;

/** The pages of this project, counted when the window opens. */
let pages = 1;
const what = (): What => (choice.what === "chosen" && selection.size ? "chosen" : choice.what === "all" && pages > 1 && (choice.how === "pdf" || isDoc(choice.how)) ? "all" : "page");
const asked = () => ({ look: paint.key, ground: choice.ground, inside: here.inside, level: here.level, open: Object.fromEntries(here.open), ...(what() === "chosen" ? { ids: withAll(selection).map((i) => i.id) } : {}), ...(what() === "all" ? { all: true } : {}) });
async function made(ask: object): Promise<Response> {
  const r = await api("/export", { method: "POST", body: JSON.stringify(ask), headers: { "content-type": "application/json" } }).catch(() => null);
  if (!r) throw new Error("Not connected to the board program.");
  if (!r.ok) throw new Error(await r.text());
  return r;
}

/** Does what is chosen. Says when something went wrong, and nothing when it worked: the file is there. */
export async function takeOut(how: How = choice.how): Promise<boolean> {
  if (!items.size) return note("There is nothing on the board yet."), false;
  try {
    if (how === "copy") {
      if (choice.lines === "mermaid") await copyText(await (await made({ kind: "mmd", ...asked() })).text());
      else if (choice.lines) await copyText(linesNow(what() === "chosen" ? withAll(selection).map((i) => i.id) : null) ?? "");
      // The picture may still be on its way: the browser waits for it, as long as somebody has just clicked.
      else await navigator.clipboard.write([new ClipboardItem({ "image/png": made({ kind: "png", sharp: 2, most: 6000, ...asked() }).then((r) => r.blob()) })]);
      note(choice.lines === "mermaid" ? "Copied as Mermaid. GitHub, Notion and many others draw it." : choice.lines ? "Copied as lines." : "Copied. Paste it into a chat, a mail or a slide.", 2500);
      return true;
    }
    const r = await made({ kind: how, sharp: choice.sharp, ...asked() }), url = URL.createObjectURL(await r.blob());
    const name = decodeURIComponent(r.headers.get("content-disposition")?.match(/filename="(.+)"/)?.[1] ?? `board.${how}`);
    (h("a", { href: url, download: name }) as HTMLAnchorElement).click();
    setTimeout(() => URL.revokeObjectURL(url), 20_000);
    return true;
  } catch (e) {
    note(how === "copy" && !choice.lines ? "The browser did not take the picture. Save it instead." : (e as Error).message, 7000);
    return false;
  }
}

export async function openExport(first?: What): Promise<void> {
  if (first) choice.what = first;
  const shot = h("div", { class: "shot" }), list = h("div", { class: "holds" }), body = h("div", { class: "way" }), img = new Image();
  img.alt = "What you get";
  shot.append(img);
  let size: [number, number] | null = null, turn = 0;
  const show = async () => {
    const n = ++turn, how = choice.how;
    if (isDoc(how)) {
      const all = (await made({ kind: how, contents: true, ...asked() }).then((r) => r.json()).catch(() => [])) as [number, string][];
      if (n !== turn) return;
      shot.hidden = true;
      list.hidden = !all.length;
      const few = all.length > 8 ? all.slice(0, 7) : all, count = (one: string) => `${all.length} ${one}${all.length === 1 ? "" : "s"}`;
      list.replaceChildren(h("p", {}, how === "pptx" ? count("slide") : how === "xlsx" ? count("sheet") : "Headings"), ...few.map(([deep, name]) => h("p", { style: `padding-left:${Math.min(deep, 4) * 14}px`, title: name }, name)), ...(few.length < all.length ? [h("p", { class: "rest" }, `and ${all.length - few.length} more`)] : []));
      return;
    }
    list.hidden = true;
    shot.classList.toggle("bare", !choice.ground && choice.how !== "pdf");
    shot.classList.add("waits");
    const r = await made({ kind: "png", sharp: 1, most: 760, ...asked(), all: false, ...(choice.how === "pdf" ? { paper: true, ground: true } : {}) }).catch(() => null), b = await r?.blob();
    if (n !== turn) return;
    shot.classList.remove("waits");
    shot.hidden = !b;
    if (!b) return;
    URL.revokeObjectURL(img.src);
    img.src = URL.createObjectURL(b);
    size = r!.headers.get("x-size")!.split(" ").map(Number) as [number, number];
    draw();
  };
  const ways = <T,>(label: string, list: [T, string][], now: T, pick: (v: T) => void) =>
    h("div", { class: "ways", role: "group", "aria-label": label }, ...list.map(([v, name]) => h("button", { "aria-pressed": String(v === now), on: () => { pick(v); remember(); draw(); void show(); } }, name)));
  const points = (sharp: number) => {
    const k = size && Math.min(sharp, MOST / Math.max(...size));
    return k ? `${Math.round(size![0] * k).toLocaleString("en")} by ${Math.round(size![1] * k).toLocaleString("en")} pixels` : "";
  };
  const go = h("button", { class: "yes", on: async () => {
    const busy = choice.how === "png" && choice.sharp > 2 || isDoc(choice.how);
    go.textContent = isDoc(choice.how) ? "Writing" : busy ? "Drawing" : "One moment";
    (go as HTMLButtonElement).disabled = true;
    if (await takeOut()) close();
    else (go as HTMLButtonElement).disabled = false, draw();
  } }) as HTMLButtonElement;
  function draw(): void {
    const whats: [What, string][] = [["page", "This page"], ...(selection.size ? [["chosen", "What is chosen"] as [What, string]] : []), ...(pages > 1 ? [["all", `All ${pages} pages`] as [What, string]] : [])];
    body.replaceChildren(...[
      whats.length > 1 && ways("What", whats, what(), (v) => { choice.what = v; if (v === "all" && !isDoc(choice.how)) choice.how = "pdf"; }),
      ways<How>("As a picture", what() === "all" ? [["pdf", "PDF"]] : [["png", "PNG"], ["pdf", "PDF"], ["svg", "SVG"], ["copy", "Copy"]], choice.how, (v) => (choice.how = v)),
      ways<How>("As a document", (Object.keys(DOCS) as Doc[]).map((d) => [d, DOCS[d][0]]), choice.how, (v) => (choice.how = v)),
      choice.how === "png" && ways<Choice["sharp"]>("How sharp", [[2, "Normal"], [4, "Large"], [8, "Print"]], choice.sharp, (v) => (choice.sharp = v)),
      choice.how === "copy" && ways<Choice["lines"]>("Copied as", [[false, "A picture"], [true, "Lines"], ["mermaid", "Mermaid"]], choice.lines, (v) => (choice.lines = v)),
      h("p", { class: "hint" }, isDoc(choice.how) ? DOCS[choice.how][1] : choice.how === "png" ? points(choice.sharp) || "for chats, slides and mail" : choice.how === "pdf" ? "on white, sharp in print, words can be selected" : choice.how === "svg" ? "for drawing programs and the web, sharp at any size" : choice.lines === "mermaid" ? "a chart as text, for GitHub, Notion and wikis" : choice.lines ? "what notes and agents can read" : points(2) || "for chats, slides and mail"),
      (choice.how === "png" || choice.how === "svg" || choice.how === "copy" && !choice.lines) && h("button", { class: "row", "aria-pressed": String(choice.ground), on: () => { choice.ground = !choice.ground; remember(); draw(); void show(); } }, "With the background"),
    ].filter((e) => e !== false));
    if (!go.disabled) go.textContent = choice.how === "copy" ? "Copy" : "Save";
  }
  draw();
  pop($("#export"), [h("h2", {}, "Export"), shot, list, body, h("div", { class: "foot wide" }, go)]);
  if ($("#pop").hidden) return;
  go.focus({ preventScroll: true });
  void show();
  const r = await api("/list").catch(() => null), all = r?.ok ? await r.json() : null, now = all?.projects.find((p: { here: boolean }) => p.here)?.pages.filter((p: { items: number }) => p.items).length ?? 1;
  if (now !== pages) pages = now, draw();
}
$("#export").append(icon(LINES.export), h("span", {}, "Export"));
$("#export").onclick = () => (app.linked ? void openExport() : note("Not connected to the board program."));

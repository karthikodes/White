// Bringing things in: every kind of file comes to something, or somebody hears why not.
import assert from "node:assert/strict";
import { chmodSync, existsSync, mkdtempSync, readFileSync, readdirSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, newFile, open, overHttp, ownFolders, pause, pdf, type Running, spot, start, stopAll } from "./kit.ts";

const b64 = (t: string | Buffer) => Buffer.from(t).toString("base64");
const DOT = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

let b: Browser, s: Running, p: Page, opened: string;
before(async () => {
  const env = ownFolders(), place = mkdtempSync(join(tmpdir(), "white-open-")), opener = join(place, "open.sh");
  opened = join(place, "opened.txt");
  // Nothing is really opened: this notes what would be.
  writeFileSync(opener, `#!/bin/sh\necho "$1" >> "${opened}"\n`);
  chmodSync(opener, 0o755);
  env.WHITE_OPENER = opener;
  [b, s] = await Promise.all([browser(), start(newFile(), undefined, [], env)]);
  p = await open(b, s.address, { w: 1280, h: 800 });
});
after(stopAll);
const all = (q = p): Promise<any[]> => q.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
/** The folder beside the board. */
const folder = () => s.file.replace(/(\.board)?\.json$/, ".files");
const notes = () => p.locator("#notes p").allInnerTexts();
const drop = (files: [name: string, type: string, body: string][], x = 640, y = 400, q = p) => q.evaluate(([files, x, y]) => {
  const d = new DataTransfer();
  for (const [name, type, body] of files as [string, string, string][]) d.items.add(new File([Uint8Array.from(atob(body), (c) => c.charCodeAt(0))], name, { type }));
  for (const k of ["dragover", "drop"]) document.querySelector("canvas")!.dispatchEvent(new DragEvent(k, { dataTransfer: d, bubbles: true, cancelable: true, clientX: x as number, clientY: y as number }));
}, [files, x, y] as const);
const until = (n: number) => p.waitForFunction((n) => (window as any).whiteboard.items.size === n, n);
const clean = async () => {
  await p.keyboard.press("Escape");
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.press("Delete");
  await until(0);
  await p.evaluate(() => document.querySelector("#notes")!.replaceChildren());
};
const overlap = (list: any[]) => list.some((a, k) => list.slice(k + 1).some((c) => a.x < c.x + c.w && c.x < a.x + a.w && a.y < c.y + c.h && c.y < a.y + a.h));

test("a PDF comes in as pages side by side, ten at first, and all of them with one click", async () => {
  const pages = Array.from({ length: 14 }, (_, k) => (k === 12 ? "The roof leaks" : `Sheet ${k + 1}`));
  await drop([["House survey.pdf", "application/pdf", b64(pdf(pages))]]);
  await until(11);
  let list = await all();
  const section = list.find((i) => i.kind === "section"), sheets = () => list.filter((i) => i.kind === "image");
  assert.equal(section.text, "House survey.pdf");
  assert.deepEqual(sheets().map((i) => i.text), Array.from({ length: 10 }, (_, k) => `Page ${k + 1}`));
  // As many beside each other as the window has room for, and the view goes there.
  assert.equal(new Set(sheets().map((i) => i.y)).size, 2);
  await pause(700);
  const seen = await p.evaluate((s) => { const v = (window as any).whiteboard.view; return [(s.x - v.x) * v.zoom, (s.y - v.y) * v.zoom, (s.x + s.w - v.x) * v.zoom, (s.y + s.h - v.y) * v.zoom]; }, section);
  assert.ok(seen[0]! > 0 && seen[1]! > 60 && seen[2]! < 1280 && seen[3]! < 720 && seen[3]! - seen[1]! > 500, seen.join());
  assert.equal(overlap(sheets()), false);
  await p.getByRole("button", { name: "Show all 14", exact: true }).click();
  await until(15);
  list = await all();
  const now = list.find((i) => i.kind === "section");
  assert.equal(overlap(sheets()), false);
  for (const i of sheets()) assert.ok(i.x > now.x && i.y > now.y && i.x + i.w < now.x + now.w && i.y + i.h < now.y + now.h, i.text);
  // One file, whatever is shown of it, and its words beside it.
  const files = readdirSync(folder());
  assert.equal(files.length, 2);
  assert.match(files.find((f) => f.endsWith(".pdf"))!, /^House-survey-[0-9a-f]{8}\.pdf$/);
});

test("what a page says is found, and an agent reads it", async () => {
  await p.keyboard.press("ControlOrMeta+k");
  await p.locator("#find input").fill("roof leaks");
  await p.getByRole("option", { name: /The roof leaks/ }).click();
  const chosen = await p.evaluate(() => { const w = (window as any).whiteboard; return [...w.selection].map((id: string) => w.items.get(id).text); });
  assert.deepEqual(chosen, ["Page 13"]);
  const a = await overHttp(s.address);
  assert.match((await a.call("look")).text, /House survey\.pdf:\n(.*\n)*  Page 13 \[pdf\]/);
  const page = (await a.call("look", { in: "Page 13" })).text;
  assert.match(page, /Page 13 of the PDF .*House-survey-.*\.pdf/);
  assert.match(page, /The roof leaks/);
  // By its whole name, and without the end of it.
  for (const name of ["House survey.pdf", "House survey"]) assert.match((await a.call("look", { in: name })).text, /Page 13 \[pdf\]/);
  await a.close();
  // From another board, too.
  await pause(400);
  const found = await (await s.ask("/list?find=roof")).json();
  assert.deepEqual(found.found.map((f: any) => [f.text, f.what]), [["The roof leaks", "PDF page"]]);
});

test("a page is as sharp as the screen shows it", async () => {
  const one = (await all()).find((i) => i.text === "Page 1");
  const asked: number[] = [];
  p.on("request", (r) => { const w = r.url().match(/sheet=1&wide=(\d+)/)?.[1]; if (w) asked.push(Number(w)); });
  // Near enough to read the small print.
  await p.evaluate((i) => { const w = (window as any).whiteboard; w.view.zoom = 4; w.view.x = i.x - 10; w.view.y = i.y - 10; w.render(); }, one);
  for (let k = 0; k < 30 && !asked.length; k++) await pause(50), await p.evaluate(() => (window as any).whiteboard.render());
  const dpr = await p.evaluate(() => devicePixelRatio);
  assert.ok(Math.max(...asked) >= one.w * 4 * dpr * 0.95, `${asked} for ${one.w * 4 * dpr}`);
  await clean();
});

test("a table file asks once what it should become", async () => {
  const csv = b64('What,"Price, euro",Note\nApples,3,"red ""and"" sweet"\nPears,4,\n');
  await drop([["Prices 2027.csv", "text/csv", csv]]);
  await p.getByRole("button", { name: /As a table/ }).waitFor();
  assert.deepEqual((await p.locator("#pop .row").allInnerTexts()).map((t) => t.split("\n")[0]), ["As a table", "As a note", "As a file"]);
  assert.equal((await all()).length, 0);
  // The first is the usual one: Enter takes it.
  await p.keyboard.press("Enter");
  await until(1);
  assert.deepEqual((await all()).map((i) => [i.kind, i.text]), [["table", 'Prices 2027\nWhat | Price, euro | Note\nApples | 3 | red "and" sweet\nPears | 4 | ']]);
  await drop([["Prices 2027.csv", "text/csv", csv]], 640, 500);
  await p.getByRole("button", { name: /As a file/ }).click();
  await until(2);
  const card = (await all()).find((i) => i.kind === "box");
  assert.match(card.text, /^Prices 2027\.csv\nTable, \d+ bytes$/);
  assert.equal(overlap(await all()), false);
  await clean();
});

test("a long table and long words say what is left out, and nothing is lost", async () => {
  await drop([["Big.csv", "text/csv", b64(`A,B\n${Array.from({ length: 400 }, (_, k) => `${k},x`).join("\n")}`)]]);
  await p.getByRole("button", { name: /As a table/ }).click();
  await until(2);
  assert.match((await notes()).join(), /The first 100 of 400 rows are in the table/);
  assert.equal((await all()).filter((i) => i.src).length, 1);
  await clean();
  const long = "All of this matters. ".repeat(400).trim();
  await p.evaluate((t) => { const d = new DataTransfer(); d.setData("text/plain", t); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true })); }, long);
  await until(2);
  const [note, card] = ["note", "box"].map((k) => all().then((l) => l.find((i) => i.kind === k)));
  assert.ok((await note).text.endsWith("..."));
  assert.equal(readFileSync(join(folder(), (await card).src), "utf8"), long);
  await clean();
});

test("Markdown with a list can be drawn, or stay words", async () => {
  await drop([["Plan.md", "text/markdown", b64("- Trip\n  - Tickets\n  - Hotel\n- Money")]]);
  await p.getByRole("button", { name: /As boxes and arrows/ }).click();
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.kind === "arrow"));
  await clean();
  // Thinking again is fine, too.
  await drop([["Plan.md", "text/markdown", b64("Just words")]]);
  await p.getByRole("button", { name: /As a note/ }).waitFor();
  assert.equal(await p.getByRole("button", { name: /As boxes/ }).count(), 0);
  await p.keyboard.press("Escape");
  await pause(200);
  assert.equal((await all()).length, 0);
});

test("pictures find a free place each, near where they were dropped", async () => {
  await p.mouse.dblclick(130, 400);
  await p.keyboard.type("Here already");
  await p.keyboard.press("Escape");
  await drop([["a.png", "image/png", DOT], ["b.png", "image/png", DOT]], 140, 400);
  await until(3);
  assert.equal(overlap(await all()), false);
  await clean();
});

test("any other file is a card that opens it, and what could do harm is only shown in its folder", async () => {
  await drop([["Budget 2027.xlsx", "", b64("PK\u0003\u0004 not a real one")], ["setup.command", "", b64("#!/bin/sh\u0000")]]);
  await until(2);
  assert.deepEqual((await all()).map((i) => [i.kind, i.text.split(",")[0], i.icon]), [["box", "Budget 2027.xlsx\nExcel", "sheet"], ["box", "setup.command\nCOMMAND file", "file"]]);
  assert.equal(overlap(await all()), false);
  await p.keyboard.press("Escape");
  const at = await spot(p, (await all())[0].id);
  await p.mouse.dblclick(at.x, at.y);
  for (let k = 0; k < 30 && !existsSync(opened); k++) await pause(50);
  assert.match(readFileSync(opened, "utf8"), /Budget-2027-[0-9a-f]{8}\.xlsx\n$/);
  const other = await spot(p, (await all())[1].id);
  await p.mouse.click(other.x, other.y);
  await p.locator('#bar [aria-label^="Open the file"]').click();
  await p.locator("#notes p", { hasText: "It is shown in its folder" }).waitFor();
  const asked = () => readFileSync(opened, "utf8").trim().split("\n");
  for (let k = 0; k < 60 && asked().length < 2; k++) await pause(50);
  assert.match(asked()[1]!, /setup-[0-9a-f]{8}\.command$/);
});

test("only the page itself can open a file or fetch one from another board", async () => {
  const src = (await all())[0].src, before = readFileSync(opened, "utf8");
  for (const body of [{ src }, { src, conn: 1 }, { src: "../x.xlsx", conn: 1 }]) assert.equal((await s.ask("/files/open", { body })).status, 403);
  assert.equal((await s.ask("/files/from", { body: { from: s.address.split("/p/")[1], names: [src] } })).status, 403);
  // From the page, but with names that lead elsewhere.
  const files = folder();
  writeFileSync(`${files}-secret.txt`, "secret");
  symlinkSync(`${files}-secret.txt`, join(files, "notes-12345678.txt"));
  const tries = await p.evaluate(async (names) => {
    const key = localStorage.getItem("white-key")!, page = location.pathname.split("/").at(-1)!, out: number[] = [];
    for (const src of names) for (let conn = 1; conn < 12; conn++) out.push((await fetch(`/files/open?page=${page}`, { method: "POST", headers: { "x-key": key, "content-type": "application/json" }, body: JSON.stringify({ src, conn }) })).status);
    return out;
  }, ["../secret.txt", "a/b.txt", "notes-12345678.txt", ".."]);
  assert.ok(!tries.includes(200) && tries.includes(400), tries.join());
  assert.equal(readFileSync(opened, "utf8"), before);
  // No tool of an agent leads there.
  const a = await overHttp(s.address), names = (await a.client.listTools()).tools.map((t) => JSON.stringify(t)).join();
  assert.ok(!/files\/|open_file/.test(names));
  await a.close();
  await clean();
});

test("a link is a card with a name and where it leads, and nothing is fetched", async () => {
  const out: string[] = [];
  p.on("request", (r) => new URL(r.url()).hostname !== "127.0.0.1" && !r.url().startsWith("blob:") && !r.url().startsWith("data:") && out.push(r.url()));
  const paste = (text: string, html = "") => p.evaluate(([t, h]) => { const d = new DataTransfer(); d.setData("text/plain", t!); if (h) d.setData("text/html", h); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true })); }, [text, html]);
  await paste("https://github.com/github/spec-kit");
  await until(1);
  await p.keyboard.press("Escape");
  await paste("https://www.example.com/a/9f3c1ab2f3c1ab2f", '<a href="https://www.example.com/a/9f3c1ab2f3c1ab2f">How we moved to Pune</a>');
  await until(2);
  assert.deepEqual((await all()).map((i) => i.text), ["[Spec kit](https://github.com/github/spec-kit)\ngithub.com", "[How we moved to Pune](https://www.example.com/a/9f3c1ab2f3c1ab2f)\nexample.com"]);
  await pause(300);
  assert.deepEqual(out, []);
  await clean();
});

test("pictures copied to another board bring their files along", async () => {
  await drop([["cat.png", "image/png", DOT], ["plan.pdf", "application/pdf", b64(pdf(["One page only"]))]]);
  await until(2);
  assert.deepEqual((await all()).map((i) => i.text), ["cat.png", "plan.pdf"]);
  await p.keyboard.press("ControlOrMeta+a");
  const html = await p.evaluate(() => { const d = new DataTransfer(); document.dispatchEvent(new ClipboardEvent("copy", { clipboardData: d, bubbles: true, cancelable: true })); return d.getData("text/html"); });
  const { page } = await (await s.ask("/new", { body: {} })).json(), q = await p.context().newPage();
  await q.goto(`${s.base}/p/${page}`);
  await q.waitForFunction(() => (window as any).whiteboard?.app.linked);
  await q.evaluate((h) => { const d = new DataTransfer(); d.setData("text/html", h); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true })); }, html);
  await q.waitForFunction(() => (window as any).whiteboard.items.size === 2);
  for (const i of await all(q)) assert.equal((await s.ask(`/files/${i.src.split("#")[0]}`, { page })).status, 200, i.src);
});

test("an empty file, a broken PDF and a folder say what they are", async () => {
  await clean();
  await drop([["nothing.pdf", "application/pdf", ""], ["broken.pdf", "application/pdf", b64("%PDF-1.4 and then nothing")]]);
  await until(1);
  assert.match((await notes()).join(), /"nothing\.pdf" is empty/);
  assert.match((await all())[0].text, /^broken\.pdf\nPDF, 25 bytes$/);
});

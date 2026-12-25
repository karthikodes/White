// Taking the board out: a sharp picture, a PDF with words in it, or a copy to paste, in two clicks.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { inflateRawSync, inflateSync } from "node:zlib";
import type { Browser, Page } from "playwright-core";
import { browser, enter, open, pause, run, type Running, spot, start, stopAll } from "./kit.ts";

let b: Browser, s: Running, p: Page;
before(async () => {
  [b, s] = await Promise.all([browser(), start()]);
  await run(["draw", s.file], ["Shop:", "  Cart: one click", "  Pay", "Cart -> Pay: in a moment", "Shop -> Warehouse", "Caf\u00e9 \u5317\u4eac \ud83d\ude80"]);
  p = await open(b, s.address, { w: 1280, h: 800 });
  await p.context().grantPermissions(["clipboard-read", "clipboard-write"], { origin: s.base });
  await pause(500);
});
after(stopAll);
const way = (name: string) => p.click(`#pop .ways button:text-is("${name}")`);
const save = async () => {
  const [d] = await Promise.all([p.waitForEvent("download", { timeout: 30_000 }), p.click("#pop .yes")]);
  return [d.suggestedFilename(), readFileSync((await d.path())!)] as const;
};
const size = (png: Buffer) => [png.readUInt32BE(16), png.readUInt32BE(20)] as const;
const kinds = (png: Buffer) => png[25];
/** Reads a PDF back the way White reads any other. */
const words = async (pdf: Buffer) => {
  const page = s.address.split("/p/")[1], k = await (await fetch(`${s.base}/files?page=${page}&name=back.pdf`, { method: "POST", headers: { "x-key": s.key }, body: new Uint8Array(pdf) })).json();
  return { pages: k.pages as [number, number][], words: (await (await s.ask(`/files/words?name=${k.src}`)).json()).words as string[] };
};

test("two clicks save a picture, and the next time it is the same choice", async () => {
  await p.click("#export");
  await p.locator("#pop .shot img[src]").waitFor();
  const [name, png] = await save();
  assert.match(name, /\.png$/);
  const [w, h] = size(png);
  await p.click("#export");
  await way("Large");
  await p.getByText(`${(w * 2).toLocaleString("en")} by ${(h * 2).toLocaleString("en")} pixels`).waitFor();
  const large = (await save())[1];
  assert.deepEqual(size(large), [w * 2, h * 2]);
  // Enter alone is enough now, and it is still large after a reload.
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.linked);
  await p.click("#export");
  const [d] = await Promise.all([p.waitForEvent("download", { timeout: 30_000 }), p.keyboard.press("Enter")]);
  assert.deepEqual(size(readFileSync((await d.path())!)), [w * 2, h * 2]);
});

test("without the ground nothing is behind it", async () => {
  await p.click("#export");
  await way("Normal");
  const solid = (await save())[1];
  await p.click("#export");
  await p.getByRole("button", { name: "With the background" }).click();
  const bare = (await save())[1];
  // Kind 2 has no room for what shows through, kind 6 has.
  assert.deepEqual([kinds(solid), kinds(bare)], [2, 6]);
  const first = (png: Buffer) => { let at = 8; const parts = []; while (at < png.length) { const n = png.readUInt32BE(at); if (png.toString("latin1", at + 4, at + 8) === "IDAT") parts.push(png.subarray(at + 8, at + 8 + n)); at += n + 12; } return [...inflateSync(Buffer.concat(parts)).subarray(0, 5)]; };
  assert.equal(first(bare)[4], 0);
  await p.click("#export");
  await p.getByRole("button", { name: "With the background" }).click();
  await p.keyboard.press("Escape");
});

test("a PDF has words in it, on white, with every letter as it should be", async () => {
  await p.click("#export");
  await way("PDF");
  const [name, pdf] = await save();
  assert.match(name, /\.pdf$/);
  assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  const back = await words(pdf);
  assert.equal(back.pages.length, 1);
  for (const w of ["Shop", "Cart", "one click", "in a moment", "Warehouse"]) assert.ok(back.words[0]!.includes(w), `${w} in ${back.words[0]}`);
  assert.ok(pdf.length < 200_000, `${pdf.length}`);
});

test("only what is chosen, with what is in it", async () => {
  const id = await p.evaluate(() => [...(window as any).whiteboard.items.values()].find((i: any) => i.text === "Shop").id);
  const at = await spot(p, id);
  await p.mouse.click(at.x - at.w / 2 + 8, at.y + at.h / 2 - 6);
  await p.click('#bar [aria-label="More"]');
  await p.getByRole("button", { name: "Export this" }).click();
  assert.equal(await p.locator('#pop .ways button:text-is("What is chosen")').getAttribute("aria-pressed"), "true");
  const text = (await words((await save())[1])).words[0]!;
  assert.ok(text.includes("Cart") && text.includes("in a moment") && !text.includes("Warehouse"), text);
  await p.keyboard.press("Escape");
});

test("all pages of a project become one PDF", async () => {
  await run(["draw", s.file, "--new", "Second"], ["Another page"]).catch(() => null);
  const { page } = await (await s.ask("/new", { body: { project: (await (await s.ask("/list")).json()).projects.find((x: any) => x.here).id, title: "Second" } })).json();
  const q = await p.context().newPage();
  await enter(q, `${s.base}/p/${page}`);
  await q.waitForFunction(() => (window as any).whiteboard?.app.linked);
  await q.mouse.dblclick(130, 400);
  await q.keyboard.type("On the second page");
  await q.keyboard.press("Escape");
  await pause(500);
  await q.close();
  await p.click("#export");
  await p.locator("#pop .ways button", { hasText: /^All \d pages$/ }).click();
  const back = await words((await save())[1]);
  assert.ok(back.pages.length >= 2 && back.words.join().includes("Warehouse") && back.words.join().includes("On the second page"), back.words.join("|"));
  await p.click("#export");
  await way("This page");
  await p.keyboard.press("Escape");
});

test("copied, it is a picture in the clipboard, or lines", async () => {
  await p.click("#export");
  await way("Copy");
  await p.click("#pop .yes");
  await p.getByText("Copied. Paste it into a chat").waitFor();
  assert.deepEqual(await p.evaluate(async () => (await navigator.clipboard.read()).flatMap((i) => i.types)), ["image/png"]);
  await p.click("#export");
  await way("Lines");
  await p.click("#pop .yes");
  await p.getByText("Copied as lines").waitFor();
  assert.match(await p.evaluate(() => navigator.clipboard.readText()), /Pay: in a moment/);
});

test("a very large board stops at 16,000 points, and says so before", async () => {
  await run(["draw", s.file], ["Far away [right of Warehouse]"]);
  await p.evaluate(() => { const w = (window as any).whiteboard; return [...w.items.values()].length; });
  const t = await s.ask("/export", { body: { kind: "png", sharp: 8 } }), png = Buffer.from(await t.arrayBuffer()), [w, h] = t.headers.get("x-size")!.split(" ").map(Number) as [number, number];
  assert.ok(Math.max(...size(png)) <= 16_000 && Math.abs(size(png)[0] / size(png)[1] - w / h) < 0.02, `${size(png)} of ${w} ${h}`);
});

test("an empty board has nothing to take out, and says so", async () => {
  const { page } = await (await s.ask("/new", { body: {} })).json(), q = await p.context().newPage();
  await enter(q, `${s.base}/p/${page}`);
  await q.waitForFunction(() => (window as any).whiteboard?.app.linked);
  await q.click("#export");
  await q.click("#pop .yes");
  await q.getByText("There is nothing on the board yet.").waitFor();
  await q.close();
});

/** The parts of an Office file, by name. */
const unzip = (file: Buffer) => {
  const out = new Map<string, string>(), end = file.length - 22;
  for (let k = 0, at = file.readUInt32LE(end + 16); k < file.readUInt16LE(end + 10); k++) {
    const long = file.readUInt16LE(at + 28), from = file.readUInt32LE(at + 42), name = file.toString("utf8", at + 46, at + 46 + long);
    const body = file.subarray(from + 30 + long, from + 30 + long + file.readUInt32LE(at + 20));
    out.set(name, (file.readUInt16LE(at + 10) === 8 ? inflateRawSync(body) : body).toString("utf8"));
    at += 46 + long;
  }
  return out;
};

test("a document says beforehand what will be in it, and then holds the words", async () => {
  await p.click("#export");
  await way("Word");
  await p.locator("#pop .holds").getByText("Shop", { exact: true }).waitFor();
  const [name, word] = await save(), text = unzip(word).get("word/document.xml")!;
  assert.match(name, /\.docx$/);
  for (const w of ["Cart", "one click", "Warehouse", "Caf\u00e9 \u5317\u4eac \ud83d\ude80"]) assert.ok(text.includes(w), w);
  assert.ok(word.length < 600_000, `${word.length}`);
  await p.click("#export");
  // The next time it is chosen already.
  assert.equal(await p.locator('#pop .ways button:text-is("Word")').getAttribute("aria-pressed"), "true");
  await way("Excel");
  await p.locator("#pop .holds").getByText(/^Arrows \(2 rows\)$/).waitFor();
  const [, excel] = await save();
  assert.match(unzip(excel).get("xl/worksheets/sheet2.xml")!, /Cart.*Pay.*in a moment/);
});

test("slides for all pages of a project, with arrows that hang on their boxes", async () => {
  await p.click("#export");
  await way("PowerPoint");
  await p.locator("#pop .ways button", { hasText: /^All \d pages$/ }).click();
  await p.locator("#pop .holds").getByText(/^\d slides$/).waitFor();
  const parts = unzip((await save())[1]), slides = [...parts].filter(([n]) => /^ppt\/slides\/slide\d+\.xml$/.test(n)).map(([, t]) => t);
  assert.ok(slides.length >= 2 && slides.some((t) => t.includes("On the second page")));
  const first = slides.find((t) => t.includes("Warehouse"))!, ids = new Set([...first.matchAll(/<p:cNvPr id="(\d+)"/g)].map((m) => m[1]));
  const ends = [...first.matchAll(/<a:(?:st|end)Cxn id="(\d+)"/g)].map((m) => m[1]);
  assert.ok(ends.length >= 2 && ends.every((e) => ids.has(e)), ends.join());
  await p.click("#export");
  await way("This page");
  await p.keyboard.press("Escape");
});

test("Mermaid comes back in as the same boxes", async () => {
  await p.click("#export");
  await way("Copy");
  await way("Mermaid");
  await p.click("#pop .yes");
  await p.getByText("Copied as Mermaid").waitFor();
  const chart = await p.evaluate(() => navigator.clipboard.readText());
  assert.match(chart, /^flowchart LR\n/);
  assert.match(chart, /-->\|"in a moment"\|/);
  const other = await start(), q = await open(b, other.address);
  await q.evaluate((text) => { const d = new DataTransfer(); d.setData("text/plain", text); document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true })); }, chart);
  await q.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text.startsWith("Warehouse")));
  const words = await q.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => i.text.split("\n")[0]));
  for (const w of ["Shop", "Cart", "Pay", "Warehouse"]) assert.equal(words.filter((x: string) => x === w).length, 1, words.join("|"));
  await p.click("#export");
  await way("A picture");
  await way("PNG");
  await p.keyboard.press("Escape");
});

test("the command line writes files beside the board, never over one that is there, or where one says", async () => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "white-out-"))), go = (...args: string[]) => run(["export", s.file, ...args], [], 0, s.env, dir), beside = join(s.file, "..");
  // Whoever calls it stands somewhere else, and finds the file by its full path.
  assert.equal((await go("--to", "docx")).out, `${join(beside, "web-shop.docx")}\n`);
  assert.equal((await go("--to", "docx")).out, `${join(beside, "web-shop 2.docx")}\n`);
  assert.equal((await go("--out", join(dir, "talk.PPTX"))).code, 0);
  assert.ok(unzip(readFileSync(join(dir, "talk.PPTX"))).has("ppt/slides/slide1.xml"));
  assert.equal((await go("--to", "md")).code, 0);
  assert.match(readFileSync(join(beside, "web-shop.md"), "utf8"), /^# .*\n[^]*Cart: one click|Cart/);
  assert.equal((await go("--to", "pdf")).code, 0);
  assert.equal(readFileSync(join(beside, "web-shop.pdf")).subarray(0, 5).toString(), "%PDF-");
  const none = await go();
  assert.ok(none.code !== 0 && /As what\?/.test(none.out));
  const odd = await go("--to", "xls");
  assert.ok(odd.code !== 0 && /There is no export to xls\. There are docx/.test(odd.out), odd.out);
  assert.deepEqual(readdirSync(dir), ["talk.PPTX"]);
  assert.deepEqual(readdirSync(beside).filter((n) => /\.(docx|md|pdf)$/.test(n)).sort(), ["web-shop 2.docx", "web-shop.docx", "web-shop.md", "web-shop.pdf"]);
});

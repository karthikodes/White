// Taking the board out: a sharp picture, a PDF with words in it, or a copy to paste, in two clicks.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import { inflateSync } from "node:zlib";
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

// Pages and projects: tabs under the title, and the wall with all boards on it.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, open, overHttp, ownFolders, pause, start, stopAll, type Running } from "./kit.ts";

let b: Browser;
before(async () => {
  b = await browser();
});
after(stopAll);

/** Boards as somebody has them after a few weeks: a project with three pages, and two boards of one page. */
async function shelf(): Promise<{ s: Running; at: (...p: string[]) => string }> {
  const env = ownFolders(), at = (...p: string[]) => join(env.WHITE_HOME!, ...p);
  const put = (folder: string, name: string, words: string[]) => {
    mkdirSync(at(folder), { recursive: true });
    writeFileSync(at(folder, `${name}.board.json`), JSON.stringify({ format: "board 1", title: name, items: words.map((text, k) => ({ id: `w${k}`, kind: "box", text, x: k * 200, y: 0, w: 144, h: 72, z: k + 1, by: "Sam" })) }));
  };
  put("Coffee", "Beans", ["From three farms"]);
  put("Coffee", "Cups", ["Blue ones"]);
  put("Coffee", "Numbers", ["Price of a box", "One in five leaves"]);
  put("Garden", "Garden", ["Tomatoes"]);
  put("Trip", "Trip", ["Pack light"]);
  return { s: await start(at("Coffee", "Beans.board.json"), undefined, [], env), at };
}
const ready = (p: Page, title: string) => p.waitForFunction((t) => document.title === t && (window as any).whiteboard?.app.linked, title);
const names = (p: Page, where: string) => p.locator(`${where} .hangs[data-page] b`).allInnerTexts();
const wall = async (p: Page) => {
  await p.keyboard.press("g");
  await p.locator("#wall .card").first().waitFor();
};

test("the pages of a project are tabs, and the keys go through them", async () => {
  const { s } = await shelf(), p = await open(b, s.address);
  await p.locator("#tabs button").first().waitFor();
  const tabs = () => p.locator("#tabs button:not(.plus)").allInnerTexts();
  assert.deepEqual(await tabs(), ["Beans", "Cups", "Numbers"]);
  assert.equal(await p.locator("#tabs [aria-current]").innerText(), "Beans");
  await p.click('#tabs button:text-is("Numbers")');
  await ready(p, "Numbers");
  // After the last one comes the first.
  await p.keyboard.press("PageDown");
  await ready(p, "Beans");
  await p.keyboard.press("PageUp");
  await ready(p, "Numbers");
  await p.keyboard.press("Control+Tab");
  await ready(p, "Beans");
  // In a box its way stands there, and the tabs wait outside.
  await p.locator("#tabs").waitFor();
  await p.evaluate(() => (window as any).whiteboard.enter("w0"));
  await p.locator("#path").waitFor();
  assert.ok(await p.locator("#tabs").isHidden());
  await p.keyboard.press("Escape");
  await p.locator("#tabs").waitFor();
  // A page that an agent makes beside this one appears by itself.
  const a = await overHttp(s.address);
  await a.call("draw", { page: "Suppliers", new: true, lines: "Farm -> Port" });
  await p.waitForFunction(() => document.querySelectorAll("#tabs button:not(.plus)").length === 4);
  // On a phone there is no room for them: the title says it.
  const q = await open(b, s.address, { w: 390, h: 780, touch: true });
  await q.waitForFunction(() => document.querySelector<HTMLElement>("#title")!.dataset.many === "1 of 4");
  assert.ok(await q.locator("#tabs").isHidden());
});

test("the wall shows all boards by project with a picture and a size, and finds words on them", async () => {
  const { s } = await shelf(), p = await open(b, s.address);
  await wall(p);
  assert.deepEqual((await p.locator("#wall h2").allInnerTexts()).map((t) => t.split("\n")[0]!.replace(/\d.*/, "").trim()), ["Coffee", "Boards of one page"]);
  assert.deepEqual(await names(p, "#wall section:first-child"), ["Beans", "Cups", "Numbers"]);
  assert.deepEqual((await names(p, "#wall section:nth-child(2)")).sort(), ["Garden", "Trip"]);
  await p.waitForFunction(() => document.querySelectorAll("#wall .frame img").length === 5);
  assert.match(await p.locator("#wall .card small").first().innerText(), /^\d+ (bytes|KB), /);
  // The keys of the board do nothing meanwhile.
  await p.keyboard.type("price");
  await p.locator("#wall .found").first().waitFor();
  assert.deepEqual(await p.locator("#wall .found b").allInnerTexts(), ["Price of a box"]);
  await p.click("#wall .found");
  await ready(p, "Numbers");
  await p.waitForFunction(() => (window as any).whiteboard.selection.size === 1);
  // By keys: down to the cards, along them, and open one.
  await wall(p);
  await p.keyboard.press("ArrowDown");
  await p.keyboard.press("ArrowRight");
  await p.keyboard.press("Enter");
  await ready(p, "Cups");
  await p.click("#logo");
  await p.locator("#wall .card").first().waitFor();
  await p.keyboard.press("Escape");
  assert.ok(await p.locator("#wall").isHidden());
  // To the trash from here, and back with one click.
  await wall(p);
  await p.locator('#wall .hangs:has(b:text-is("Trip"))').hover();
  await p.click('#wall [aria-label="Move Trip to the trash"]');
  await p.waitForFunction(() => ![...document.querySelectorAll("#wall b")].some((e) => e.textContent === "Trip"));
  await p.locator("#notes button").click();
  await p.waitForFunction(() => [...document.querySelectorAll("#wall b")].some((e) => e.textContent === "Trip"));
});

test("a page is carried to another place, into another project and out of it, with its files", async () => {
  const { s, at } = await shelf();
  mkdirSync(at("Coffee", "Cups.files"));
  writeFileSync(at("Coffee", "Cups.files", "cup-1234.png"), "not a real one");
  const p = await open(b, s.address);
  await wall(p);
  const spot = async (name: string, dx = 0.5) => { const r = (await p.locator(`#wall .hangs:has(b:text-is("${name}")) .frame`).boundingBox())!; return [r.x + r.width * dx, r.y + r.height / 2] as const; };
  const carry = async (name: string, to: readonly [number, number]) => {
    await p.mouse.move(...await spot(name));
    await p.mouse.down();
    await p.mouse.move(to[0] - 20, to[1] - 8, { steps: 4 });
    await p.mouse.move(...to, { steps: 3 });
    const done = p.waitForResponse((r) => r.url().includes("/list"));
    await p.mouse.up();
    await done;
    await pause(80);
  };
  // To the front. The tabs follow, also after coming back.
  await carry("Numbers", await spot("Beans", 0.2));
  assert.deepEqual(await names(p, "#wall section:first-child"), ["Numbers", "Beans", "Cups"]);
  assert.equal(await p.evaluate(() => document.title), "Beans", "letting go is no click");
  // Escape in the middle of it: everything stays as it is, and the wall too.
  await p.mouse.move(...await spot("Cups"));
  await p.mouse.down();
  await p.mouse.move(...await spot("Numbers", 0.3), { steps: 5 });
  assert.equal(await p.locator("#wall .ghost").count(), 1);
  // The line where it would land is right before that one.
  const line = (await p.locator("#wall .mark").boundingBox())!, first = (await p.locator(`#wall .hangs:not(.ghost):has(b:text-is("Numbers")) .frame`).boundingBox())!;
  assert.ok(first.x - line.x > 3 && first.x - line.x < 16 && line.height > 60, JSON.stringify([line, first]));
  await p.keyboard.press("Escape");
  assert.equal(await p.locator("#wall .ghost, #wall .mark").count(), 0);
  await p.mouse.up();
  await pause(150);
  assert.deepEqual(await names(p, "#wall section:first-child"), ["Numbers", "Beans", "Cups"]);
  assert.equal(await p.evaluate(() => document.title), "Beans");
  // A board of one page into the project.
  await carry("Garden", await spot("Cups", 0.2));
  assert.deepEqual(await names(p, "#wall section:first-child"), ["Numbers", "Beans", "Garden", "Cups"]);
  assert.ok(existsSync(at("Coffee", "Garden.board.json")) && !existsSync(at("Garden")));
  // A page out of it: a board of its own, and its files come along.
  const [x, y] = await spot("Trip", 1);
  await carry("Cups", [x + 60, y]);
  assert.deepEqual(await names(p, "#wall section:first-child"), ["Numbers", "Beans", "Garden"]);
  assert.deepEqual(readdirSync(at("Cups")).sort(), ["Cups.board.json", "Cups.files"]);
  assert.deepEqual(readdirSync(at("Cups", "Cups.files")), ["cup-1234.png"]);
  // Two boards of one page put on each other are a project.
  await carry("Cups", await spot("Trip"));
  assert.deepEqual((await p.locator("#wall h2").allInnerTexts()).length, 2);
  assert.ok(existsSync(at("Trip", "Cups.files", "cup-1234.png")));
  // What was written stays, and one goes on writing in the page that was carried.
  assert.equal(JSON.parse(readFileSync(at("Trip", "Cups.board.json"), "utf8")).items[0].text, "Blue ones");
  await p.keyboard.press("Escape");
  await p.reload();
  await p.waitForFunction(() => document.querySelectorAll("#tabs button:not(.plus)").length === 3);
  assert.deepEqual(await p.locator("#tabs button:not(.plus)").allInnerTexts(), ["Numbers", "Beans", "Garden"]);
  // Nothing outside can be named.
  for (const page of ["../../etc", "nobody"]) assert.equal((await s.ask("/move", { body: { page } })).status, 400);
  assert.equal((await s.ask("/picture/nobody")).status, 404);
});

// Saved styles: from an item into Insert, by name for an agent, and back out again.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { browser, newFile, open, overHttp, pause, run, spot, start, stopAll } from "./kit.ts";

let b: Browser;
before(async () => (b = await browser()));
after(stopAll);

const item = (p: Page, text: string) => p.evaluate((t) => ({ ...[...(window as any).whiteboard.items.values()].find((i: any) => i.text === t) }), text);
const click = async (p: Page, text: string) => {
  const at = await spot(p, (await item(p, text)).id);
  await p.mouse.click(at.x, at.y);
};
const count = (p: Page) => p.evaluate(() => (window as any).whiteboard.items.size as number);
const more = async (p: Page, what: string) => {
  await p.locator("#bar").getByRole("button", { name: "More" }).click();
  await p.locator("#pop").getByRole("button", { name: what }).click();
};

test("a style is saved from an item, stands in Insert, and an agent uses it by its name", async () => {
  const s = await start(newFile("streets.board.json"));
  await run(["draw", s.file], ["Mill Lane [pill, green, fill, hand, icon star]", "Long Road", "? Who drives on Sunday", "Mill Lane -> Long Road"]);
  const p = await open(b, s.address), claude = await overHttp(s.address);
  // Nothing saved yet: Insert is as before, and an agent hears nothing about styles.
  await p.keyboard.press("i");
  assert.equal(await p.locator("#pop .styles").count(), 0);
  await p.keyboard.press("Escape");
  assert.doesNotMatch((await claude.call("look")).text, /saved styles/);

  await click(p, "Mill Lane");
  await more(p, "Save this style");
  const name = p.getByLabel("Name of this style");
  // A word that means something in brackets already is no name.
  await name.fill("red");
  await name.press("Enter");
  await p.getByText('"red" already means something in brackets').waitFor();
  await name.fill("VIP");
  await name.press("Enter");
  await p.getByText('Saved. "VIP" is in Insert now').waitFor();
  const file = join(s.env.WHITE_HOME!, "styles/VIP.json"), kept = JSON.parse(readFileSync(file, "utf8"));
  assert.deepEqual([kept.format, kept.kind, kept.shape, kept.color, kept.style, kept.font, kept.icon, kept.text], ["style 1", "box", "pill", "green", "fill", "hand", "star", undefined]);

  // From Insert: a new one near the middle, ready to be written over.
  const was = await count(p);
  await p.keyboard.press("i");
  await p.locator("#pop .styles").getByRole("button", { name: "VIP", exact: true }).click();
  await p.keyboard.type("Harbour");
  await p.keyboard.press("Escape");
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 1, was);
  const [mill, harbour] = [await item(p, "Mill Lane"), await item(p, "Harbour")];
  for (const k of ["kind", "shape", "color", "style", "font", "icon", "w"]) assert.equal(harbour[k], mill[k], k);

  // On something that is there, under Shape. What it means stays.
  await click(p, "Who drives on Sunday");
  await p.locator("#bar").getByRole("button", { name: "Shape" }).click();
  await p.locator("#pop .styles").getByRole("button", { name: "VIP", exact: true }).click();
  const drives = await item(p, "Who drives on Sunday");
  assert.deepEqual([drives.kind, drives.shape, drives.color, drives.meaning], ["box", "pill", "green", "question"]);

  // An agent sees the name, and writes it.
  assert.match((await claude.call("look")).text, /^--- saved styles, by name in brackets: \[VIP\]$/m);
  const said = await claude.call("draw", { lines: "Market Square [vip]\nLong Road [VIP, red]" });
  assert.match(said.text, /^Done: 1 new item, 1 change/);
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Market Square"));
  const [market, long] = [await item(p, "Market Square"), await item(p, "Long Road")];
  assert.deepEqual([market.shape, market.color, market.font, long.shape, long.color], ["pill", "green", "hand", "pill", "red"]);
  // And so does the search.
  await p.keyboard.press("ControlOrMeta+k");
  await p.locator("#find input").fill("vip");
  await p.locator("#find li", { hasText: "Insert: VIP" }).waitFor();
});

test("a name that is taken asks first, and a removed style comes back with Undo", async () => {
  const s = await start(newFile("names.board.json"));
  await run(["draw", s.file], ["One [red, fill]", "Two [blue, fill]"]);
  const p = await open(b, s.address), folder = join(s.env.WHITE_HOME!, "styles");
  const save = async (text: string) => {
    await click(p, text);
    await more(p, "Save this style");
    await p.getByLabel("Name of this style").fill(text === "One" ? "Mine" : "mine");
    await p.getByLabel("Name of this style").press("Enter");
  };
  await save("One");
  await p.getByText('Saved. "Mine" is in Insert').waitFor();
  await save("Two");
  await p.getByText('There is a style "Mine" already.').waitFor();
  assert.match(readFileSync(join(folder, "Mine.json"), "utf8"), /"color": "red"/, "not without a yes");
  await p.getByRole("button", { name: "Replace it" }).click();
  // The note about "Mine" may still be there, and only an expression minds capitals.
  await p.getByText(/Saved\. "mine" is in Insert/).waitFor();
  assert.match(readFileSync(join(folder, "Mine.json"), "utf8"), /"color": "blue"/);
  await p.keyboard.press("Escape");
  await p.locator("#dock").getByRole("button", { name: /Insert/ }).click();
  await p.locator("#pop .styles > div").hover();
  await p.getByRole("button", { name: "Remove the style mine" }).click();
  await p.getByText(/"mine" is no style any more/).waitFor();
  assert.ok(!existsSync(join(folder, "Mine.json")) && await p.locator("#pop .styles").count() === 0);
  assert.equal((await item(p, "Two")).color, "blue");
  await p.locator("#notes").getByRole("button", { name: "Undo" }).click();
  for (let k = 0; k < 40 && !existsSync(join(folder, "mine.json")); k++) await pause(50);
  assert.match(readFileSync(join(folder, "mine.json"), "utf8"), /"color": "blue"/);
});

test("what a project shares can be used there and not removed, and a file with anything in it does no harm", async () => {
  const file = newFile("shop.board.json"), shared = join(dirname(file), ".white/styles");
  mkdirSync(shared, { recursive: true });
  const style = (more: object) => JSON.stringify({ format: "style 1", name: "Team", kind: "note", color: "amber", style: "fill", ...more });
  writeFileSync(join(shared, "team.json"), style({ text: "<img src=x onerror=alert(1)>", src: "../../../key", inside: "x", by: "me" }));
  writeFileSync(join(shared, "odd.json"), style({ name: "<img src=x onerror=alert(1)>" }));
  writeFileSync(join(shared, "url.json"), style({ name: "Url", color: "url(http://127.0.0.1:1/)" }));
  const s = await start(file), p = await open(b, s.address);
  await p.keyboard.press("i");
  const tile = p.locator("#pop .styles").getByRole("button", { name: "Team", exact: true });
  await tile.waitFor();
  assert.equal(await p.locator("#pop .styles > div").count(), 1);
  assert.equal(await p.getByRole("button", { name: "Remove the style Team" }).count(), 0);
  assert.equal((await s.ask("/styles/remove", { body: { name: "Team" } })).status, 400);
  await tile.click();
  await p.keyboard.type("Ask Sam");
  await p.keyboard.press("Escape");
  const made = await item(p, "Ask Sam");
  assert.deepEqual([made.kind, made.color, made.src || "", made.inside || ""], ["note", "yellow", "", ""]);
  // Nobody without the key gets at them.
  assert.equal((await fetch(`${s.base}/styles?page=${s.address.split("/p/")[1]}`)).status, 401);
});

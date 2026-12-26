// The command line: every command knows its own options and no others, and what it does not understand it says.
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { ownFolders, run, stopAll } from "./kit.ts";

after(stopAll);
const place = () => {
  const env = ownFolders(), at = realpathSync(mkdtempSync(join(tmpdir(), "white-line-")));
  return { at, env, white: (words: string[], lines: string[] = []) => run(words, lines, 0, env, at) };
};
const MAP = ["# Map of all", "Map -> Bank", "inside Map:", "  Town -> Harbour", "inside Town:", "  Mill -> Barn", "Old part:", "  Wall -> Gate", "Gate -> Bank"];

test("an export is what was asked for: the look, and the inside of one box", async () => {
  const { at, white } = place();
  assert.equal((await white(["draw", "map.board.json"], MAP)).code, 0);
  const made = async (...more: string[]) => {
    const r = await white(["export", "map.board.json", ...more]);
    assert.equal(r.code, 0, r.out);
    return readFileSync(r.out.trim(), "utf8");
  };
  const all = await made("--to", "svg"), night = await made("--to", "svg", "--look", "night"), inside = await made("--to", "svg", "--in", "Map"), deep = await made("--to", "svg", "--in", "Map / Town");
  assert.ok(/>Bank</.test(all) && !/>Harbour</.test(all) && night !== all && />Bank</.test(night));
  assert.ok(/>Harbour</.test(inside) && !/>Bank</.test(inside));
  assert.ok(/>Barn</.test(deep) && !/>Harbour</.test(deep));
  // A section with its own arrows, and nothing of what lies around it.
  const part = await made("--to", "svg", "--in", "Old part");
  assert.ok(/>Wall</.test(part) && />Gate</.test(part) && !/>Bank</.test(part));
  assert.match(await made("--to", "md", "--in", "Map"), /^# Map\n[^]*Harbour/);
  // Called after what is in it, and never written over each other.
  assert.deepEqual(readdirSync(at).filter((f) => f.endsWith(".svg")).sort(), ["map 2.svg", "map, Map Town.svg", "map, Map.svg", "map, Old part.svg", "map.svg"]);
  for (const [words, why] of [
    [["--to", "png", "--look", "pink"], /--look can be day, night or notebook/],
    [["--to", "docx", "--look", "night"], /--look is for png and svg/],
    [["--to", "png", "--in", "Nowhere"], /there is no item "Nowhere"/],
    [["--to", "png", "--in", "Bank"], /"Bank" has nothing inside/],
    [["--to", "png", "--page", "x"], /`white export` does not know --page\. It knows .*--to.*--in.*--look/],
  ] as const) {
    const r = await white(["export", "map.board.json", "--out", "no.png", ...words]);
    assert.ok(r.code !== 0 && why.test(r.out), r.out);
  }
  assert.ok(!existsSync(join(at, "no.png")));
  const folder = await white(["export", ".", "--to", "pdf", "--in", "Map"]);
  assert.ok(folder.code !== 0 && /--in is for one board/.test(folder.out), folder.out);
});

test("an option that a command does not know is refused, before anything is done", async () => {
  const { at, env, white } = place();
  for (const [words, why] of [
    [["draw", "--in", "Map"], /`white draw` does not know --in\. It knows .*--page/],
    [["look", "--to", "png"], /`white look` does not know --to/],
    [["stop", "--port", "5"], /`white stop` does not know --port\. It knows --anyway/],
    [["connect", "--with", "claude"], /`white connect` does not know --with\. It takes no options/],
    [["--page", "Plan"], /`white` does not know --page/],
    [["draw", "--nonsense"], /There is no option --nonsense/],
    [["map", "--nonsense"], /There is no option --nonsense/],
  ] as const) {
    const r = await white([...words], ["A -> B"]);
    assert.ok(r.code !== 0 && why.test(r.out), `${words}: ${r.out}`);
  }
  assert.ok(!existsSync(join(env.WHITE_DATA!, "running.json")) && readdirSync(at).length === 0);
});

test("`white help` helps, and a word that is neither a command nor a board opens nothing", async () => {
  const { at, env, white } = place();
  const help = await white(["help"]);
  assert.ok(help.code === 0 && /^White, a whiteboard/.test(help.out) && help.out === (await white(["--help"])).out);
  assert.match((await white(["map", "--help"])).out, /^White, a whiteboard/);
  const r = await white(["exprot", "--no-open"]);
  assert.ok(r.code !== 0 && /^There is no command and no board "exprot" here\. A new board begins with `white exprot\.board\.json`\.\n\nWhite, a whiteboard/.test(r.out), r.out);
  assert.ok(!existsSync(join(env.WHITE_DATA!, "running.json")) && readdirSync(at).length === 0);
  // A board goes by its short name when it is there, and a new one by its whole name or its place.
  assert.equal((await white(["draw", "plan.board.json"], ["A"])).code, 0);
  for (const words of [["plan"], ["new.board.json"], ["./other"]]) assert.equal((await white([...words, "--no-open"])).code, 0, words[0]);
});

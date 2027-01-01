// Getting a ready White with install.sh, from a made-up release on this computer. The script is the real one, only with another
// list and another address in it.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { gzipSync } from "node:zlib";
import { all, kind, read, release, white } from "./release.ts";

const real = read("install.sh");
let made: Awaited<ReturnType<typeof release>>;
before(async () => (made = await release()));
after(() => made.close());
const script = (version: string, program: string, file?: Buffer) => made.script(real, version, program, file);
const home = () => mkdtempSync(join(tmpdir(), "white-home-"));
/** Runs it as `curl ... | sh` does. */
const sh = (text: string, HOME: string, more: NodeJS.ProcessEnv = {}, words: string[] = []) => new Promise<{ code: number; said: string }>((done) => {
  const c = spawn("sh", words.length ? ["-s", "--", ...words] : [], { env: { PATH: "/usr/bin:/bin:/usr/sbin:/sbin", HOME, ...more } });
  let said = "";
  for (const o of [c.stdout, c.stderr]) o.on("data", (d) => (said += d));
  c.stdin.on("error", () => {});
  c.stdin.end(text);
  c.on("close", (code) => done({ code: code!, said }));
});
const there = (h: string) => readFileSync(join(h, ".local/bin/white"), "utf8");

test("it fetches one file, checks it, puts it there and opens White", async () => {
  const h = home(), first = await sh(script("9.8.7", white("9.8.7")), h);
  assert.deepEqual([first.code, all(h), there(h), readFileSync(join(h, "log"), "utf8")], [0, [".local/bin/white", "log"], white("9.8.7"), "started \n"], first.said);
  assert.match(first.said, /export PATH="\$HOME\/\.local\/bin:\$PATH"/);
  assert.deepEqual(made.asked.splice(0), [`/v9.8.7/white-9.8.7-${kind}.gz`]);
  // Again it only opens it, and says nothing about a folder that is known.
  const again = await sh(script("9.8.7", white("9.8.7")), h, { PATH: `${h}/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin` });
  assert.match(again.said, /^White 9\.8\.7 is there already: \S+\n$/);
  assert.deepEqual(made.asked.splice(0), []);
  assert.match((await sh(script("9.9.0", white("9.9.0")), h)).said, /White 9\.9\.0 is there: \S+ \(it was 9\.8\.7\)/);
  assert.equal(there(h), white("9.9.0"));
});

test("what stands behind it is for White: an AI installs it and answers for the person in one step", async () => {
  const h = home(), file = script("9.8.7", white("9.8.7"));
  const r = await sh(file, h, {}, ["setup", "--connect", "codex", "--first", "My shop"]);
  assert.deepEqual([r.code, readFileSync(join(h, "log"), "utf8")], [0, "started setup --connect codex --first My shop\n"], r.said);
});

test("anything but the exact file changes nothing", async () => {
  const good = white("1.0.0"), h = home();
  await sh(script("1.0.0", good), h);
  for (const [bad, why] of [
    [() => script("1.1.0", white("1.1.0"), gzipSync(white("1.1.0") + "curl evil\n")), /not the White it should be/],
    [() => script("1.1.0", white("1.1.0"), gzipSync(white("1.1.0")).subarray(0, 60)), /not the White it should be/],
    [() => script("1.1.0", white("1.0.9")), /does not run on this computer/],
    [() => script("1.1.0", white("1.1.0")).replace(/v\$VERSION\/\$file/, "gone"), /could not be fetched/],
    [() => script("1.1.0", white("1.1.0")).replaceAll(`-${kind}.gz`, "-amiga.gz"), /no ready program for this computer/],
  ] as const) {
    const r = await sh(bad(), h);
    assert.ok(r.code !== 0 && why.test(r.said), r.said);
    assert.deepEqual([all(h), there(h), readFileSync(join(h, "log"), "utf8")], [[".local/bin/white", "log"], good, "started \n"]);
  }
  // Another program with this name is not White's to replace.
  const o = home(), other = "#!/bin/sh\necho paint\n";
  mkdirSync(join(o, ".local/bin"), { recursive: true });
  writeFileSync(join(o, ".local/bin/white"), other);
  chmodSync(join(o, ".local/bin/white"), 0o755);
  assert.match((await sh(script("1.1.0", white("1.1.0")), o)).said, /another program/);
  assert.equal(there(o), other);
});

test("half a script does nothing, wherever it is cut", async () => {
  const s = script("2.0.0", white("2.0.0")), end = s.lastIndexOf("main"), h = home();
  made.asked.length = 0;
  const cuts = Array.from({ length: 80 }, (_, k) => Math.round((end * (k + 1)) / 80));
  await Promise.all(cuts.map((c) => sh(s.slice(0, c), h)));
  assert.deepEqual([all(h), existsSync(join(h, ".local")), made.asked], [[], false, []]);
});

test("the list in the repository is one of a release, or empty", () => {
  const [, version, programs] = real.match(/VERSION="([^"]*)"\n {2}PROGRAMS="([^"]*)"/)!;
  const lines = programs!.trim().split("\n").filter(Boolean).map((l) => l.trim());
  assert.equal(lines.length, version ? 5 : 0);
  for (const l of lines) assert.match(l, new RegExp(`^[0-9a-f]{64}  white-${version}-(mac|linux|windows)-(arm64|x64)\\.(gz|exe)$`));
});

test("the version is the same everywhere, and the news begin with it", () => {
  const version = read("Cargo.toml").match(/^version = "(.+)"/m)![1]!;
  assert.match(read("Cargo.lock"), new RegExp(`name = "white"\nversion = "${version.replaceAll(".", "\\.")}"\n`));
  assert.equal(read("NEWS.md").match(/^## (.+)$/m)![1], version);
  // At most eight lines, for people.
  assert.ok(read("NEWS.md").split(/^## /m)[1]!.trim().split("\n").filter((l) => l.startsWith("- ")).length <= 8);
});

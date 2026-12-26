// A made-up release on this computer, for the tests of install.sh and of the plugin's starter.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { arch } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

export const root = fileURLToPath(new URL("../../", import.meta.url));
export const read = (path: string) => readFileSync(join(root, path), "utf8");
export const kind = `${process.platform === "darwin" ? "mac" : "linux"}-${arch()}`;
/** A White that knows its version and writes down how it was started. */
export const white = (version: string) => `#!/bin/sh\n[ "$1" = --version ] && echo "white ${version}" && exit 0\necho "started $*" >> "$HOME/log"\n`;
/** Everything in a folder, by its path. */
export const all = (folder: string) => readdirSync(folder, { recursive: true, withFileTypes: true }).filter((f) => !f.isDirectory()).map((f) => join(f.parentPath, f.name).slice(folder.length + 1)).sort();

export async function release() {
  const files = new Map<string, Buffer>(), asked: string[] = [], how = { slow: 0 };
  const server = createServer((q, a) => {
    asked.push(q.url!);
    const f = files.get(q.url!.split("/").at(-1)!);
    setTimeout(() => (f ? a.end(f) : a.writeHead(404).end()), how.slow);
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const at = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  /** The real script, only with the list of a release in which just this computer's file is there, and with this address. */
  function script(real: string, version: string, program: string, file: Buffer = gzipSync(program)): string {
    const name = `white-${version}-${kind}.gz`, sum = createHash("sha256").update(gzipSync(program)).digest("hex");
    files.set(name, file);
    const s = real.replace(/VERSION="[^"]*"\n {2}PROGRAMS="[^"]*"/, `VERSION="${version}"\n  PROGRAMS="\n    ${sum}  ${name}\n  "`)
      .replaceAll("https://github.com/karthikodes/White/releases/download", at).replace("'=https' --retry 3", "'=http'");
    assert.ok(s.includes(sum) && s.includes("'=http'") && s.includes(at));
    return s;
  }
  return { script, asked, how, close: () => (server.closeAllConnections(), server.close()) };
}

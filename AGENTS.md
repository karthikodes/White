# For agents that change White

White is one Rust program (`src/`) that keeps the boards, serves the page and speaks MCP, and one page in TypeScript (`web/src/`) that draws on a canvas. No framework.

- `src/main.rs` starts it, `src/hub.rs` decides the order of all changes, `src/chalk.rs` reads the language of [LANGUAGE.md](LANGUAGE.md), `src/tools.rs` is what an agent sees.
- Some things exist twice, once for the page and once for pictures and agents: `src/draw.rs` and `web/src/draw.ts`, `src/table.rs` and `web/src/table.ts`, `src/route.rs` and `web/src/route.ts`. Change both. The
  tests compare them.
- `shared/` holds colours, sizes and letter widths for both. Change a colour there and nowhere else.
- `assets/page` is built from `web/src` by `npm run build` in `web`. Never edit it by hand, and commit it with the change.

Before you say you are done: `cargo test`, then in `web` `npm run check` and `npm test`. A test uses its own folders (`ownFolders()` in `web/tests/kit.ts`). Never read or write the boards or the settings of the person
you work for, and never run `white connect` on their computer to try something.

Rules that hold everywhere: the program listens on 127.0.0.1 only, a person's change wins over an agent's, what agents read on every turn stays under 3,700 letters (a test counts), and a new library needs a license
from `deny.toml` and a good reason.

Write as the code around you does: short names in plain words, a comment only where the reason cannot be seen. One change for each pull request, with a sentence on what gets better for a person. Say that an AI helped.

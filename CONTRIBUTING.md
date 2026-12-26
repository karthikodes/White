# Helping with White

Thank you for looking in here. White is young, so a small thing you noticed is worth a lot.

## Start it from the code

You need [Rust](https://www.rust-lang.org/tools/install) 1.92 or newer. For changes to the page also [Node](https://nodejs.org) 24 or newer.

```
cargo run                             # White. This build reads the page from assets/page
cd web && npm ci && npm run build     # after a change in web/src. Then load the page again
```

## Try it

```
cargo test                                          # the program
cd web && npm run check                             # types
npx playwright-core install --only-shell chromium   # once: the browser for the next line
npm test                                            # the page, with a real program and a real browser
node --test tests/table.test.ts                     # one file of it
```

The tests use folders of their own. They never touch your boards or your settings. GitHub runs all of this on macOS, Linux and Windows for every pull request.

## What makes a change easy to take

- **One thing.** A fix of five lines gets in quicker than a fix with a clean-up around it.
- **A fault:** a test that fails before and passes after. No issue needed first.
- **Something new:** open an issue first, so you do not build something for nothing. White stays small on purpose.
- **Something one can see:** a picture, by day and by night.
- **The page:** `npm run build` writes `assets/page`. Please commit it with your change.

Three things are not up for change. White talks only to your own computer. A person's change always wins over an agent's. Libraries need a license that fits MIT (`deny.toml` has the list), and code from other
whiteboards is not copied.

## With an AI

Fine, most of White was written with one. Run the result yourself, understand it well enough to answer a question, and say in one line that an AI helped. [AGENTS.md](AGENTS.md) tells your agent what it needs to know.

## Who answers

I do, Karthik, with some help from an AI that tries out what comes in. This is a project beside my work, so it can take a few days. If I turn something down, I say why.

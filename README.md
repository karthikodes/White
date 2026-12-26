<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/night.png">
<img src="docs/day.png" width="100%" alt="A board in White: how a coffee shop works, how it gets better, where it stands and what is open. Three boxes show that there is more inside.">
</picture>

# White

A whiteboard you and your AI use at the same time. You draw, it draws, and both of you see it at once. If you both grab the same box, you win.

- **Works with the AI you have.** Claude Code, Codex, or anything else that speaks MCP.
- **Stays on your computer.** One small Rust program, no account, no cloud. Only you get in.
- **Boards are plain files.** One line for each thing, so they live well in git.
- **Three looks:** glass by day, glass by night, and a notebook.

This is an early version. It works, I use it on a Mac, and it changes every day.

## Start

You need [Rust](https://www.rust-lang.org/tools/install) 1.92 or newer. The first build takes about two and a half minutes.

```
git clone https://github.com/karthikodes/White
cd White
cargo build --release
target/release/white
```

White opens in your browser. Draw, and it is saved. On a Mac, `target/release/white app` makes White.app: the same program with a window and an icon of its own.

## Bring your AI

```
target/release/white connect
```

It finds Claude Code and Codex on your computer, shows what it would change, and does nothing before you say yes. Other programs that speak MCP start `white mcp` ([how](GUIDE.md#connect-by-hand)).

Then it works from both sides:

- **From your AI:** say *Draw how our checkout works on the whiteboard, then wait for me there.*
- **From the board:** press **Ask AI** and write. White starts the Claude Code or Codex you already have, on your own plan, and gives it the drawing tools only. It cannot open your files or run anything.

## Every box can hold a board

Keep the first picture simple and put the detail inside. Double click a box to go in, Escape to come out. Or press 2, and all boxes open where they stand while the rest makes room.

![The same board with its boxes open](docs/open.png)

## What the AI writes

Most tools make an AI write long JSON. White has its own small language, [Chalk](LANGUAGE.md). These lines are part of the pictures above:

```
Web shop -> Checkout -> Roastery -> Riders -> Your door
inside Roastery:
  Green beans -> Roast -> Cool -> Pack
  ! One roaster, no spare
Next and open:
  ? Do we ship abroad?
  [ ] Order tins, by Friday
```

Nobody says where things go. White lays them out: from top to bottom, on one left edge, with as few crossing arrows as it can.

The board answers in the same lines, so an AI reads a board as easily as it draws one. In my test, Claude Sonnet drew a shop with 16 things and 9 arrows in 4.3 seconds. One run, numbers in the [guide](GUIDE.md#how-fast).

## Also in it

- **A whole project from one sentence:** tell your AI *map this project on the whiteboard*. White knows what such a map needs: what it does, how it works, where it stands, what is open. It also tells your AI which notes are the newest, so the numbers are too.
- **Thirty more forms like that:** a statement of work, a decision record, a risk check. The board tells you what is still missing.
- **Drop anything on it:** PDF pages, pictures, tables from CSV, notes from text. Any other file becomes a card that opens it.
- **Take it out again:** PowerPoint with real shapes and arrows that stay attached, Word, Excel, PDF, SVG, PNG up to 16,000 pixels, Markdown and Mermaid.
- **Your code as a picture:** `white map ~/code/my-project` draws which files use which. No AI needed.
- **Talk to it:** hold a button and speak. The words are made on your computer by whisper.cpp.
- **Many boards:** press G for all projects as pictures, tabs for the pages of one, search over everything, earlier versions and a trash.

![The same board in the notebook look](docs/notebook.png)

More in the [guide](GUIDE.md).

## Not there yet

- On very big boards arrows between sections still cross.
- Going into a box with two fingers is tested with simulated fingers only, not on a real phone.
- Your own notes with your own code in them.
- The Mac app is not signed, so make it on the Mac that uses it. Talking works in the browser only.
- Windows and Linux: every change is built and tested there by machines, on Windows without the tests that click through the page. Nobody has used it there by hand yet.

Ideas and bugs are welcome as [issues](https://github.com/karthikodes/White/issues). Want to change something yourself? [CONTRIBUTING.md](CONTRIBUTING.md) is one page.

## Licence

[MIT](LICENSE). The fonts come under the SIL Open Font License ([assets/fonts/OFL.txt](assets/fonts/OFL.txt)), the icons are from [Lucide](https://lucide.dev) ([assets/LUCIDE.txt](assets/LUCIDE.txt)), and PDFs are read by [hayro](https://github.com/LaurenzV/hayro) ([assets/PDF.txt](assets/PDF.txt)). Built with Claude Code.

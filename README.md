<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/night.png">
<img src="docs/day.png" width="100%" alt="A board in White: how a coffee order travels, with what is still open and what it costs.">
</picture>

# White

A whiteboard you and your AI use at the same time. You draw, it draws, and both of you see it at once. If you both grab the same box, you win.

- **Works with the AI you have.** Claude Code, Codex, or anything else that speaks MCP.
- **Stays on your computer.** One small Rust program, no account, no cloud. Only you get in.
- **Boards are plain files.** One line for each thing, so they live well in git.
- **Three looks:** glass by day, glass by night, and a notebook.

This is an early version. It works, I use it on a Mac, and it changes every day.

## Start

You need [Rust](https://www.rust-lang.org/tools/install) 1.89 or newer.

```
git clone https://github.com/karthikodes/White
cd White
cargo build --release
target/release/white
```

White opens in your browser. Draw, and it is saved.

## Bring your AI

Claude Code, once for all your boards:

```
claude mcp add -s user white -- /full/path/to/White/target/release/white mcp
```

Codex, in `~/.codex/config.toml`:

```toml
[mcp_servers.white]
command = "/full/path/to/White/target/release/white"
args = ["mcp", "--wait", "3500"]
tool_timeout_sec = 3600
```

Then say in any chat: *Draw how our checkout works on the whiteboard, then wait for me there.* From then on you can also write to it from the board.

## What the AI writes

Most tools make an AI write long JSON. White has its own small language, [Chalk](LANGUAGE.md). These lines are half of the picture above:

```
# Coffee to your door
You [pill] -> Web shop: orders
Web shop -> Checkout
Roastery:
  Green beans: from three farms
  Green beans -> Roast -> Pack
Still open:
  ! Beans go stale in summer
  ? Do we ship abroad?
```

The board answers in the same lines, so an AI reads a board as easily as it draws one. In my test, Claude Sonnet drew a shop with 16 things and 9 arrows in 4.3 seconds. One run, numbers in the [guide](GUIDE.md#how-fast).

## Also in it

- **Your code as a picture:** `white map ~/code/my-project` reads who uses whom and draws 10 to 20 boxes. No AI needed.
- **Thirty standard forms:** ask for a statement of work, a decision record or a risk check, and the board tells you what is still missing.
- **Talk to it:** hold a button and speak. The words are made on your computer by whisper.cpp.
- **Many boards:** pages, search over all of them, earlier versions and a trash.

![The same board in the notebook look](docs/notebook.png)

More in the [guide](GUIDE.md).

## Not there yet

- Boxes you can open, with a board inside. I am building that now.
- PDFs and other files on the board, and a sharper picture export.
- A Mac app. For now it opens in the browser, or in its own window with `white --app`.
- Windows and Linux: it should build there, but nobody has tried.

Ideas and bugs are welcome as [issues](https://github.com/karthikodes/White/issues).

## Licence

[MIT](LICENSE). The fonts come under the SIL Open Font License ([assets/fonts/OFL.txt](assets/fonts/OFL.txt)), the icons are from [Lucide](https://lucide.dev) ([assets/LUCIDE.txt](assets/LUCIDE.txt)). Built with Claude Code.

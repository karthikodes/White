<p align="center"><img src="assets/page/icon.svg" width="76" height="76" alt=""></p>
<h1 align="center">White</h1>
<p align="center">A whiteboard you and your AI use at the same time.<br>You draw, it draws, and both of you see it at once.</p>

<p align="center">
<a href="https://github.com/karthikodes/White/actions/workflows/check.yml"><img src="https://img.shields.io/github/actions/workflow/status/karthikodes/White/check.yml?branch=main&label=tests&style=flat-square" alt="Tests on macOS, Linux and Windows"></a>
<a href="https://github.com/karthikodes/White/releases/latest"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fkarthikodes%2FWhite%2Fmain%2FCargo.toml&query=%24.package.version&label=version&style=flat-square&color=424874" alt="Version"></a>
<a href="LICENSE"><img src="https://img.shields.io/github/license/karthikodes/White?style=flat-square&color=424874&label=licence" alt="MIT licence"></a>
<a href="https://github.com/karthikodes/White/commits/main"><img src="https://img.shields.io/github/last-commit/karthikodes/White?style=flat-square&color=424874&label=last%20change" alt="Last change"></a><br>
<img src="https://img.shields.io/badge/runs_on-macOS_%7C_Linux_%7C_Windows-424874?style=flat-square" alt="Runs on macOS, Linux and Windows">
<img src="https://img.shields.io/badge/works_with-Claude_Code_%7C_Codex_%7C_MCP-424874?style=flat-square" alt="Works with Claude Code, Codex and any MCP agent">
</p>

<p align="center">
<a href="#start">Start</a> ·
<a href="#bring-your-ai">Bring your AI</a> ·
<a href="#what-it-can-do">What it can do</a> ·
<a href="#questions">Questions</a> ·
<a href="GUIDE.md">Guide</a> ·
<a href="CONTRIBUTING.md">Help out</a>
</p>

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/night.png">
<img src="docs/day.png" width="680" alt="A board in White: how a parcel travels. A question parts two ways, small parcels by bicycle and large ones in three numbered steps, and both end at your door.">
</picture>
</p>

- **Works with the AI you have.** Claude Code, Codex, or anything else that speaks MCP. If you both grab the same box, you win.
- **Stays on your computer.** One Rust program, a download of about 10 MB. No account, no cloud, and only you get in.
- **Boards are plain files.** One line for each thing, so they live well in git.
- **Good looking by itself:** you say what is on it, White finds the places and the colours. Day, night, a notebook, or any colour of yours.

This is an early version. It works, I use it on a Mac, and it changes every day.

## Start

**Give this to your AI**, in Claude Code or Codex. It installs White, connects itself and opens your first board. You do nothing else:

```
Install White for me and draw a first board: https://raw.githubusercontent.com/karthikodes/White/main/INSTALL.md
```

From the next chat on, just say *draw how our checkout works on the whiteboard*. Or press **Ask AI** on the board and write there.

<details>
<summary><b>I would rather do it myself</b></summary>

**In Claude Code**, on a Mac or Linux, type this. Then say `/white:setup`:

```
/plugin marketplace add karthikodes/White
/plugin install white@white
```

**In a terminal**, on a Mac or Linux:

```
curl -fsSL https://raw.githubusercontent.com/karthikodes/White/main/install.sh | sh
```

It fetches one file for your computer, checks that it is exactly the one it should be, and puts it into `~/.local/bin`. No password, and nothing else is changed. White opens in your
browser, finds the AI you have and connects the ones you tick.

**On Windows**, take the `.exe` from the [newest release](https://github.com/karthikodes/White/releases/latest).

**From the code**, with [Rust](https://www.rust-lang.org/tools/install) 1.92 or newer:

```
git clone https://github.com/karthikodes/White
cd White
cargo build --release
target/release/white
```

`white connect` connects Claude Code and Codex later, and shows what it changes before it does. Other programs that speak MCP start `white mcp` ([how](GUIDE.md#connect-by-hand)).
`white app` makes White.app on a Mac: the same program with a window of its own.

</details>

## Bring your AI

- **From your AI:** say *Draw how our checkout works on the whiteboard, then wait for me there.*
- **From the board:** press **Ask AI** and write. White starts the Claude Code or Codex you already have, on your own plan, and gives it the drawing tools only. It cannot open your files or run anything.
- **Its own ideas are suggestions:** they stand there pale until you keep or drop them.

## You say what, White finds where

These lines are most of the picture at the top. Nothing in them says where anything goes:

```
# How a parcel travels: from the shop to your door [parcels 40 a day, time 2 hours]
On the way -> How heavy is it? -> Small parcels: under 2 kilos
How heavy is it? -> Large parcels: 2 kilos and more
Large parcels:
  Depot: weighs it [14 km]
  Night train: over the hills [420 km]
  Town van: to your street [7.5 km]
  Depot -> Night train -> Town van
Small parcels:
  Bicycle: one rider, one bag [6.5 km]
  ! No rides on ice
```

Days of a week, offers to choose from, a table of results: what is alike stands side by side and lines up.

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/week-night.png">
<img src="docs/week-day.png" width="100%" alt="The week before a move: six days in two rows of three, each in a colour of its own, with who does what, and below them what is still open.">
</picture>
</p>

One click, or two words such as `[palette sunset]`, give the whole board other colours. Drag anything elsewhere, and it stays where you put it.

<p align="center"><img src="docs/sunset.png" width="560" alt="The parcel board in the colours of a sunset."></p>

## Every box can hold a board

Keep the first picture simple and put the detail inside. Double click a box to go in, Escape to come out. Or press 2, and all boxes open where they stand while the rest makes room.

<p align="center"><img src="docs/open.png" width="600" alt="The same board with the depot open: three more steps inside it."></p>

## Numbers become charts

<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/charts-night.png">
<img src="docs/charts-day.png" width="100%" alt="Four charts on a board: sales with their goal, from sales to profit, who becomes a regular, and this year beside last year.">
</picture>

Ask your AI, or take one from **Insert** and type your numbers. Nine kinds you change by hand, too: pull a column, and its number follows. Nine more, such as funnels, flows and heat maps, are drawn by [Apache ECharts](https://echarts.apache.org), which is built in, and your AI can change every detail of them.

## Numbers add up

Give a box a number, such as *memory 4 GB* or *cost 1,200*, and say how often it is there. White adds up what is in it and tells you when it is more than you allowed. Boxes that are alike can share one inside: change it once, and it is changed in all of them.

<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/sums-night.png">
<img src="docs/sums-day.png" width="420" alt="Three boxes below each other: three shop servers, a database and a second one with the same inside. Together they need 26 of 24 GB, 2 too much.">
</picture>

## What the AI writes

Most tools make an AI write long JSON. White has its own small language, [Chalk](LANGUAGE.md), which reads like notes. An AI needs no lessons in it: what it writes anyway is what
White understands. A name with lines below it is a part, `!` is a problem, `?` a question, and what stands in brackets stands beside the name.

The board answers in the same lines, so an AI reads a board as easily as it draws one. In my test, Claude Sonnet drew a shop with 16 things and 9 arrows in 4.3 seconds. One run, numbers in the [guide](GUIDE.md#how-fast).

## What it can do

**Draw**
- **Drop anything on it:** PDF pages, pictures, tables from CSV, notes from text. Any other file becomes a card that opens it.
- **Talk to it:** hold a button and speak. The words are made on your computer by whisper.cpp.
- **Your own styles:** make a box look the way you like, save it under a name, and use it again. Your AI can, too.
- **Many boards:** press G for all projects as pictures, tabs for the pages of one, search over everything, earlier versions and a trash.

**With your AI**
- **A whole project from one sentence:** tell your AI *map this project on the whiteboard*. White knows what such a map needs: what it does, how it works, where it stands, what is open. It also tells your AI which notes are the newest, so the numbers are too.
- **Thirty-one more forms like that:** a statement of work, a decision record, a risk check. The board tells you what is still missing.
- **Your code as a picture:** `white map ~/code/my-project` draws which files use which. No AI needed.

**Take it with you**
- **Present it:** press W and walk through the board part by part, also into the boxes.
- **PowerPoint** with real shapes and arrows that stay attached, **Word**, **Excel**, PDF, SVG, PNG up to 16,000 pixels, Markdown and Mermaid.

<p align="center"><img src="docs/notebook.png" width="560" alt="The same board in the notebook look, as if drawn by hand."></p>

More in the [guide](GUIDE.md).

## Questions

**Do I need an AI?** No. It is a whiteboard without one, too.

**Does anything leave my computer?** Not by itself. When you ask an AI, your line and the board go to whoever makes that AI, as with everything you write to it.

**What does it cost?** White is free. Your AI counts what it does here as usual on your own plan.

**What if I stop using White?** Your boards are readable JSON files in a folder of yours, and every one of them goes out as Word, PDF, SVG or Markdown.

**Can two people draw on one board?** Not yet. It is for you and your AIs, on your computer. Boards in a git project are shared as files.

## Not there yet

- On very big boards arrows between sections still cross.
- Going into a box with two fingers is tested with simulated fingers only, not on a real phone.
- Your own notes with your own code in them.
- The Mac app is not signed, so make it on the Mac that uses it. Talking works in the browser only.
- The plugin does not run on Windows yet.
- Windows and Linux: every change is built and tested there by machines, on Windows without the tests that click through the page. Nobody has used it there by hand yet.

## Help out

Ideas and bugs are welcome as [issues](https://github.com/karthikodes/White/issues). Want to change something yourself? [CONTRIBUTING.md](CONTRIBUTING.md) is one page, and [AGENTS.md](AGENTS.md) is for the AI you do it with. Every change is built and tested on macOS, Linux and Windows.

| Folder | What is in it |
|---|---|
| `src` | the program, in Rust: boards, files, pictures, what an agent sees |
| `web` | the page, in TypeScript, without a framework |
| `shared` | colours, sizes and letter widths for both |
| `frameworks` | the 31 ready forms, one text file each. A new one is an easy first change |
| `bench`, `tools` | how fast and how well agents draw, and small helpers |

Found a security problem? [Tell me in private](SECURITY.md).

## Licence

[MIT](LICENSE). The fonts come under the SIL Open Font License ([assets/fonts/OFL.txt](assets/fonts/OFL.txt)), the icons are from [Lucide](https://lucide.dev) ([assets/LUCIDE.txt](assets/LUCIDE.txt)), and PDFs are read by [hayro](https://github.com/LaurenzV/hayro) ([assets/PDF.txt](assets/PDF.txt)). Built with Claude Code.

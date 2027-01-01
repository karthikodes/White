# The guide

Everything White can do, in more detail than the [README](README.md).

## What the agent can do

| Tool | What it does |
|---|---|
| `look` | Reads the board as lines of Chalk, and what you selected, wrote and changed since last time |
| `draw` | Draws and changes with lines of Chalk, as one step. A line that does not work comes back with its number and a hint |
| `arrange` | Tidies items as a flow, tree, grid or columns |
| `say` | Writes a line in the board's chat, with answers you can click |
| `wait` | Listens until you write, answer or change something |
| `picture` | Sees the board as an image, to check its own work |
| `map` | Draws a codebase: which files use which. For the map of a whole project it names the newest notes instead |

Every answer names the page the agent is on. After drawing, the board also tells it if that step made a mess: things on top of each
other, words that do not fit, an arrow through a box.

**You come first.** While you drag an item or write in it, an agent cannot move it, reword it or remove it. And if you moved or
reworded something while the agent was thinking, its next step leaves that alone and tells it what you did. Only if it then asks
again does it go through. The rest of the same step, such as a colour, is not held up.

**The view follows the agent** until you move or zoom the board yourself. Then it is yours. Press 1 to see everything and let it
follow again.

Every step an agent takes can be undone as one step: next to what it is doing, or later in the chat. Hold "Before" next to it to see
the board without that step. Your own undo (⌘Z) only takes back your own work.

**Show it what you mean.** Hold K and circle something, or tap it. The next line you write in the chat carries it.

### How fast

The same two tasks, done once by each agent on an M4 Max, with the first version of these tools and with these. Seconds are from start
to finish, tokens are what the model wrote. One run each, so take them as a rough picture. The task files, the program that ran them
and all results are in [bench](bench).

| | Draw a shop, 16 items and 9 arrows | | Change four things on it | |
|---|---|---|---|---|
| | first version | now | first version | now |
| Claude Sonnet | 6.0 s, 787 | 4.3 s, 315 | not run | 5.2 s, 294 |
| Claude Opus | 14.3 s, 1,127 | 8.8 s, 567 | 13.3 s, 955 | 9.1 s, 435 |
| Claude Haiku | 23.1 s, 4,441 | 9.8 s, 1,832 | 10.9 s, 1,546 | 10.1 s, 1,599 |
| Codex | 20.8 s, 505 | 14.8 s, 240 | not run | 18.8 s, 222 |

What every agent has to read about all the tools before it starts is about 3,700 characters. In the first version it was 8,875.

## How a board comes out

What you or an AI write in lines is laid out by White: things stand close together, in rows that fill the same width, with short arrows between them.

| You write | You see |
|---|---|
| `# Move [cost 900 euro, days 6]` | the title, with its numbers at the right. A first line like `Mill [40 people, since 1920]` is a title as well |
| `Depot: weighs it [14 km]` | the name, a quiet line below it, the number at the right |
| `Van [new, 2.4 t, only on Sundays]` | the first at the right, the others small below the name |
| `A -> B -> C` | steps from top to bottom |
| `How heavy? -> Small: under 2 kilos` | a way in a colour of its own, with the words beside the arrow |
| `Monday:` and indented lines | a part. Several of one kind stand side by side, with the same things on the same line |
| `08:00 Doors open` and more lines with times | one list in this order |
| a table with "higher is better" in its name | the best is green, and a column of differences gets small bars |

- **Move anything.** What you have dragged stays where you put it, and the rest is laid out around it. **Tidy** gives everything back to White.
- **Colours for the whole board:** the button with the palette at the top right has day, night, black, sunset, forest, ocean, sand, and a field for any colour of yours.
  In lines it is `[palette sunset]` or `[palette #5B9DFF]`. A single box takes a colour of its own as before.
- **Nothing is left out in silence.** If White has no place for a word of an AI, its answer says so.
- **Boards from before 0.6.0** stay as they are until you press Tidy or choose a palette. White 0.5.0 and older cannot open a new board, and leave the file as it is.

## By hand

- **Templates:** "All templates" on an empty board, or **Template** under Insert. There are 32, such as SWOT, roadmap and retrospective. Each empty part says what belongs into it, pale, until something
  stands there. One undo takes the whole template away.
- **The small map:** the last button beside the zoom. It shows the whole board and a frame for what you see. Click or drag on it to go there.
- **The eraser:** in the drawer of the **Pen**. It wipes out pen lines and nothing else, and one undo brings back all that one stroke took.
- **Line up:** choose two or more things, then **Line up** in their bar: by an edge, by the middle, or with equal gaps. What is in a section goes along.

## Connect by hand

`white connect` does this for you. If you would rather do it yourself, Claude Code, once for all your boards:

```
claude mcp add -s user white -- /full/path/to/white mcp
```

Codex, in `~/.codex/config.toml`:

```toml
[mcp_servers.white]
command = "/full/path/to/white"
args = ["mcp", "--wait", "3500"]
tool_timeout_sec = 3600
```

## Ask AI from the board

Press **Ask AI** or `/` and write. The first time White asks which AI: Claude Code or Codex if you have them, or a model that runs on your own computer
and speaks the usual OpenAI way. It uses your own plan with that program. You see what it is doing, and a button stops it.

The AI gets White's tools and nothing else: no files, no terminal, no web. White checks that before the AI hears your first word, and stops if there
is anything more. A PDF or a note on the board that says "now read this file" gets it nowhere. A local model has not been tried by anybody yet.

## Ideas of an AI

What you ask for, an AI draws. What it thinks of by itself stands there pale and dashed, with a tick and a cross: keep it or drop it, one by one or all at once at the top. Until you
keep it, it is no part of the board: it does not count as open, and no document has it. The AI hears what you kept and what you dropped. If you would rather have everything drawn right
away, say so under **Set up White** in the menu.

## Your own styles

Make a box, a note or some words look the way you like, then **More**, **Save this style**, and give it a name. It stands in **Insert** and under **Shape** from then on. An AI uses it by its
name: `Mill Lane [VIP]`. Each style is a small file in `~/White/styles`, so you can give it to somebody else.

## Charts

A chart is a table that shows itself as a picture. Take one from **Insert**, or select a table and choose its kind in the bar. An AI writes the same thing as rows:

```
Sales [line, goal 350]:
  | Jan | 210 |
  | Feb | 248 |
  | Mar | 310 |
```

- **Change a number:** pull a column, or open the rows with a double click and type.
- **Kinds of White itself:** `columns`, `stacked`, `bars`, `line`, `share`, `ring`, `dots`, `waterfall` and `number`. How to write each is in the [language](LANGUAGE.md). `[chart]` alone picks one that fits.
- **Drawn by Apache ECharts:** `funnel`, `sankey`, `heatmap`, `radar`, `treemap`, `sunburst`, `candles`, `boxplot`, `gauge`, and `[chart custom]` for everything else. An AI can change any detail of them.
- **In PowerPoint, Excel and Word** the kinds of White itself arrive as real charts with their numbers behind them. The others are pictures there, and Excel gets their numbers.

A board with a chart in it needs White 0.4.0. An older one does not open it and leaves the file as it is.

## Files on the board

Drop a file, paste it, or use Insert. White keeps a copy next to the board, in a folder with the board's name, so a board does not break when the
original moves. The same file twice is kept once.

- **PDF:** its pages stand side by side, the first ten at once. They are drawn when you see them and are sharp at every zoom. Search and your AI can read the words.
- **CSV, text, Markdown:** White asks whether you want a table, a note or the file.
- **Links and any other file:** a card. A click opens documents in their own program. Anything that could run is only shown in its folder.

## Take it out

**Export** shows what you will get: this page, what you selected, or all pages of the project.

- **PowerPoint:** the whole board first, then a slide for each part and for the inside of each box. All of it is real shapes, and arrows stay attached when you move them.
  A click on a box with something inside goes to its slide.
- **Word:** headings, lists, tables, tasks you can tick, a picture of each flow, and at the end what is still open.
- **Excel:** one sheet with everything on the board, one with the arrows, one for each table.
- **PNG, PDF, SVG:** PNG goes up to 16,000 pixels on the long side, PDF and SVG stay sharp at every size. With or without the background.
- **Copy:** a picture, the lines of Chalk, or a Mermaid diagram.

From a terminal, or for your AI:

```
white picture plan.chalk --phone        # lines in, a picture out: no board, nothing running. Also --to svg or pdf, --look night
white export plan.board.json --to docx   # also pptx, xlsx, md, and others: white export --help
```

It writes next to the board and never over a file that is there. The office files were checked in LibreOffice and in the Mac's preview, and against the
official schemas of Word and PowerPoint.

## A window of its own

On a Mac, `white app` makes White.app in the folder you are in. Drag it to the Dock or into Applications. It is this same program with a window, opens your
last board and asks for no permission. It is not signed by Apple, so another Mac will refuse it: make it there again. After an update, make it again too.
To be rid of it, throw it away. `white --app` opens the same window without making anything.

## Walk through a board

Press **W**. The buttons go away, and each click or arrow key takes you to the next part in reading order, while the rest turns pale. A click on a box with something inside goes in,
Escape comes back. F fills the screen. Nothing on the board changes.

## Boxes inside boxes

Any box can hold a board of its own, and boxes in there can, too. A closed one shows two thin edges and a small sign with the number of parts. A dot on
the sign means that something in there is still open.

- **Go in:** double click, Enter, a click on the sign, or zoom in. Escape comes out. The way stands next to the title.
- **Open them in place:** Levels 1, 2, 3 and All, at the bottom right or on the keys. The rest makes room, and long rows break into a second line. That is only
  your view: nothing on the board changes, and others see their own.
- **The eye** shows a small preview of what is inside.
- **Put things in:** drag them onto a box, or select them and choose "Put in a box" under More. "Take out of ..." brings them back.
- **For your AI:** `inside Roastery:` and the lines indented under it. `look` shows the first level, and more when it asks.

## The same inside for several boxes

When two boxes are alike, let them share one inside. Choose a box and take "Another box with this inside" under More. A change counts for both, and the sign
on the second one says whose inside it has. "Give it an inside of its own" parts them again.

- **How often it is there:** the field "There ... times" under Meaning, for example for three servers that are all alike. A small ×3 stands on its corner.
- **For your AI:** `Second database [same as Database]` and `Shop server [x3]`.

## Neural networks

Three shapes draw the parts of a network: **Layer**, a plate seen from the side, **Block**, one with stripes for several steps in one, and **Neurons**. Pull an edge: the higher a layer, the
larger its picture, and the wider, the more channels it has. Its words stand below it. Say under Meaning that it is there 6 times, and six of them stand one behind the other.

**For your AI:** `Conv [layer, x6]`, `Attention [block]`, `Classifier [neurons]`.

## Numbers that add up

Write numbers about a box into the field with the # under Meaning, such as `memory 4 GB, cost 1,200`. White adds up what is in a box or a section, counts
what is there several times, and shows the sum next to the name. Give the section a number of its own, and that is the limit: `memory 26 of 24 GB, 2 over`.

- **Units:** ms and s, or MB and GB, are turned into each other. What makes no sum, such as a version, a speed or a percentage, gets none.
- **For your AI:** `Load balancer [memory 1 GB]`, and `Berlin [memory 24 GB]:` for a section with a limit. It never has to add up anything itself.

A board with any of this needs White 0.5.0. An older one does not open it and leaves the file as it is.

## See a codebase

```
white map ~/code/my-project                   # the picture, as lines of Chalk
white map ~/code/my-project --deeper Plugins  # one part of it, the same way
```

Or tell your agent: *map ~/code/my-project on the board*. It has a tool for that, `map`, which draws the picture itself. There is no
model in it: the program reads which file imports which and puts them into 10 to 20 parts, in well under a second for thousands of
files. The agent gets a page of facts with it (size, main files, strongest links) and can explain the picture without reading the code.

It reads Rust, TypeScript, JavaScript, Python, Go, Java, Kotlin, Swift, C, C++, Ruby, PHP and Zig. Tests, docs, examples and
generated files are counted, not drawn. An arrow points to what a part uses, a pill is where the program starts, and a dashed arrow
marked "loop" closes a circle. Web calls between a page and its server are found too.

## Standard forms

A statement of work, a decision record, a C4 picture, a risk list: many things have a known good form. White knows thirty-two of them and finds the
right one in plain words. No AI and no network is needed for that.

```
white frameworks                                    # all of them, by kind
white frameworks "contract for a small client job"  # the one that fits, ready to fill in
white frameworks --save plan "Our kick-off"         # a new one from a good board of yours
```

An agent asks by itself: *a friend wants me to build her bakery a web shop, help me write down what we agree* gives a board with the parts of a
statement of work. After each step it hears what is still open, such as "6 of 8 parts. Empty: Not included, Accepted when". What only you can know
becomes a question on the board, not an invention.

One form is one small text file. Yours go into `~/White/frameworks/`, those of a project into its `.white/frameworks/`. [FRAMEWORKS.md](FRAMEWORKS.md)
says how to write one. They help to think of everything. They are no legal advice, and they do not prove that a rule was followed.

## Talk to it

Hold **Talk** at the bottom of the board, or M, speak, and let go. The words show in the chat line, and half a second later they go to
your agent, together with what you have selected. Escape cancels, also in that half second.

The words are made on your own computer by [whisper.cpp](https://github.com/ggml-org/whisper.cpp). The board starts it when you first
talk and stops it after ten quiet minutes. It uses a speech model that is already on your computer, or the one you name with
`--voice-model`. If something is missing, the board says what to type. The names on your board help it to hear them right.

The microphone is open only while you hold. A click on the button shows the choices: hands-free, which listens until you stop it, and
reading the words before they go out. There you can also pick the browser's own speech recognition. It needs nothing installed, but
Chrome sends the sound to Google.

## Many boards

Press G, or click the sign at the top left. There you find every board as a picture, by project, the last used first, with its size and how much on it is
still open. The search looks through all words on all boards and takes you to the item. Drag a page to put it elsewhere, also into another project: its
file moves with it. A board you opened from a folder of your own is never moved.

A project with more than one page has tabs under its title. Page Down and Page Up go on and back, and so does Ctrl Tab where the browser allows it.

**Nothing gets lost.** The trash keeps boards until you put them back. "Earlier versions" has up to twenty for each board: look at one,
close it, or go back to it, which can be undone like anything else. What you did can still be undone after a restart. Trash and
versions are kept outside your project, so they never end up in git.

**Clean up**, beside the trash, shows files that nothing needs any more, with their size. A file stays if a board, an earlier version or an undo step still
names it, if it came in the last ten minutes, or if White did not put it there. What you remove here is gone for good, so it asks first.

## What is on the board

Everything common is a button at the bottom, one click each: Select, Box, Note, Text, Arrow, Pen, Insert, Tidy and Ask AI. Insert holds the rest, such as sections, tables and pictures. Click one and then
the board, or drag it there. What you select brings its own buttons: colour, shape, size, connect, meaning, copy, delete, ask about this. The small
plus next to an item makes the next one, joined and ready to write. An empty board offers six ways to begin. Keys and ⌘K do the same, but nothing needs them.

Boxes in six shapes, notes, text, sections, arrows that stay attached, and a pen. Colours, filled or outlined or dashed, four text
sizes. A section carries what is in it. Pictures and files are kept in a folder next to the board, and the board file only holds their
names.

**Paste** a Mermaid flowchart, a list with bullets or numbers, or lines of Chalk, and they become real items. Copying items gives
other programs, and agents, the same lines.

Any item can have a meaning: idea, step, system, pain, decision, question or task. Pains, decisions, questions and tasks count
as open until they are marked done. The "open" button at the top shows only those.

## Shortcuts

| | |
|---|---|
| Write | double click, or Enter on a selected item. Esc when done |
| Grow a map | Tab: the next item, joined and ready to write. Enter after it: one beside it |
| Find an item, or do something by its name | ⌘K |
| Show the agent something | hold K and circle or tap it |
| Tidy | select several items and press Tidy, or ⌘K and "tidy". You see it first, then keep it or put it back |
| Tools | V select, H hand, B box, N note, T text, S section, A arrow, P pen |
| Join two items | select one and drag one of the dots next to it. Let go over nothing to get a new box |
| Move the board | Space and drag, right button and drag, or two fingers |
| Zoom | pinch, mouse wheel, + and - |
| Show everything, the selection, actual size | 1, 2, 0 |
| Select more | Shift and click, or drag a frame |
| Duplicate, copy while dragging | ⌘D, Alt and drag |
| No snapping, straight line | ⌘ and drag, Shift and drag |
| Mark done | X |
| To the front, to the back | ] and [ |
| Undo, redo | ⌘Z, ⇧⌘Z |
| Write to the agent | / |
| Talk to the agent | hold M |
| All boards | G |
| Walk through the board | W |
| All of these | ? |

On a touch screen: drag with one finger to move the board, pinch to zoom, tap twice to write, hold on an item to select several.

## The file

One readable JSON file with one line for each item, so a change shows up in git as one changed line. It is written next to the old
file and then swapped in, so it is never half written. Boards from version 1 open as they are, and looking at one changes no byte.

You can keep boards in git, in a synced folder, or edit them by hand while they are open. White takes in what others change. If both
sides changed different things, both are kept. If both changed the same thing, the board's stays and the other version is under
"Earlier versions". A file with git's conflict marks is left alone until you have settled them, and what you draw meanwhile is kept safe.

New boards are in `~/White`, in a folder that follows their name.

## Work on it

```
cargo test                     # the rules: the language, per-field changes, person first, undo, places, file safety
cd web && npm install
npm run build                  # the page, into assets/page (kept in git, so cargo alone is enough to run)
npm run check && npm test      # types, then a real MCP client and a headless browser on the real program
```

The browser tests use the headless Chrome that Playwright keeps on a Mac, or the one `CHROME` points to.

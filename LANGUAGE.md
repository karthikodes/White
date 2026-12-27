# Chalk: the board as plain lines

A small language for drawing and changing a board. An agent writes it, a person can read it, and one line is one thing. It exists
because agents spent most of their time writing JSON punctuation. Mermaid and D2 describe a whole picture. Chalk also changes
a picture that somebody else is moving around at the same time, and it knows pains, questions, decisions and tasks.

```
# Web shop
// Drawing the backend
Customer -> Storefront
Backend:
  API -> Orders [db]
  API -> Products [db]
  API -> Order queue: new order
  Order queue -> Worker -> Payments
Storefront -> API: HTTPS
Payments -> Card provider: charge
Still open:
  ! Checkout is slow at noon
  ? Do we need stock per city?
  = One database or two?
  [ ] Ask three shops
```

## Rules

1. **A line is complete on its own** and lines work in order. Good lines are drawn, bad lines come back with their number and a hint.
2. **The words are the name.** Mention an item by its words. Capitals and extra spaces do not matter. If it is not there yet, it
   is created. Mentioning it again changes it and never makes a copy, so sending a line twice does no harm. New words that look like
   a typing mistake of ones that are there are drawn, and the answer asks.
   `API: takes orders from the shop` is a name with a short line under it. It goes by its name: `API -> Orders`. Words may hold Markdown: `**bold**`,
   `~~strike~~`, `==highlight==`, `` `code` ``, `[link](https://...)`, and in notes lists with `- `, `1. ` and `[ ] ` (new lines as `\n` in quotes).
3. **Arrows:** `A -> B`, `A -> B: label`, `A -> B -> C`, `A <-> B` (both ways), `A -- B` (plain line), `A ..> B` (dashed).
   `A -> B, C` is two arrows if B and C are things of their own in the same text. Otherwise "B, C" is a name.
   `-->` means the same as `->`, and `A <- B` is `B -> A`. The way back, `B -> A`, is a second arrow. Details of an arrow stand
   after its colon: `A -> B: label [red]`, or `A -> B: [red]`. Something new between two that are joined goes between them, and what
   comes after moves along.
4. **A section** is a line that ends with `:`. The indented lines below it are inside. A new item belongs to the first section that
   mentions it, also if an arrow outside named it before. One that has a line of its own outside every section stays outside.
   Something new between two items that are already joined in one section belongs in there as well. Sections can hold
   sections. If the `:` is forgotten, indented lines below still make it a section.
   **A table** is a section whose lines are rows with strokes. The first row is the head:

   ```
   Prices:
     | What | Euro {green} |
     | Apples | 3 |
   Shop -> Prices | Apples
   ```

   A line of dashes under the head, as in Markdown, says where the words of a column stand: `|---|---:|:-:|` is left, right, in the middle.
   Numbers are easier to compare on the right. Something else between the rows, such as a note, and the section holds the table and the note. Forgotten outer strokes do no harm.
   Sent again, a row with the same first cell is replaced and others are added. `remove Prices | Apples` takes one out. `{green}` after a head colours the column,
   after a first cell the row. `<br>` is a new line in a cell, `\|` a stroke. An arrow can end at a row: `Prices | Apples`.

   **A chart** is a table with its kind in brackets. The rows stay rows, so a number changes as in every table:

   ```
   Two shops [line, goal 20]:
     | | Downtown | Harbour |
     | Jan | 12 | 5 |
     | Feb | 14 | 8 |
   ```

   The first column says what it is about, each other one is a series, named in the first row. With one series the head may be missing.
   `[chart]` alone picks the kind: a line over time, parts of a hundred as one bar, steps from a start to an end as a waterfall, two different
   numbers for each name as dots, one number large, and columns or bars for the rest. Or name it:

   | Word | Shows | Also |
   |---|---|---|
   | `columns` | upright bars, side by side for several series | column chart, histogram |
   | `stacked` | upright bars on top of each other, with their sum | stacked bars |
   | `bars` | lying bars, good for long names. With a head | bar chart |
   | `line` | how it goes over time | trend, area |
   | `share` | one bar in its parts | part of whole |
   | `ring` | the same as a ring, with the sum in the middle | pie, donut |
   | `waterfall` | steps up and down. `= Profit`, `Total` or a last row that is the sum stands on the ground, and an empty one is worked out | bridge |
   | `dots` | the first number to the right, the second up | scatter |
   | `number` | the last number, large, and how it changed | kpi, metric |

   A short one fits in a line: `Steps [funnel]: Visits 4,200, Baskets 1,900, Orders 1,100`.

   `goal 20` or `goal 20: Break even` draws a line, `no goal` takes it away. A line `Goal: 20` right below the rows, or a column `Goal` with the same number in every row, does the same. In a chart `{aim}` after a first cell lifts that row and the others step
   back, and a colour there or after a head is the colour of that row or series. Numbers are read as people write them: `$2,140`, `3.5k`,
   `12 %`, `1.284,50`. An empty cell is a gap, not a zero. `Two shops [ring]` shows a table that is there in another way, `Two shops [table]` as a table again.

   Every other kind is drawn by Apache ECharts, which is in the program. The page and all pictures show the same:

   | Word | Its rows |
   |---|---|
   | `funnel` | `\| step \| how many \|` |
   | `sankey` | `\| from \| to \| how much \|`. Two flows from one place are two rows |
   | `heatmap` | a grid: the first row names the columns |
   | `radar` | `\| side \| value \| value \|`, a shape for each column |
   | `treemap`, `sunburst` | `\| name \| how much \|` or `\| group \| name \| how much \|` |
   | `candles`, `candlestick` | `\| when \| open \| close \| low \| high \|`, or in the order its first row says |
   | `boxplot` | `\| name \| least \| quarter \| middle \| three quarters \| most \|`, or five and more measured numbers |
   | `gauge` | one number, and `goal` for the end of the scale |

   **`with {...}`** below the rows is JSON that is laid over what White tells ECharts, so anything can be changed: `with {"series": {"label": {"show": false}}}`.
   It may go over several lines. A later `with` takes the place of the one before, and `with {}` takes it away. `[chart custom]` has no kind of its own:
   `with` holds a whole ECharts option, and rows, if there are any, are its `dataset`. Only JSON works, no functions, maps or pictures from elsewhere. What cannot be
   drawn within two seconds is not drawn, and the answer says why.

   ```
   Rain and warmth [chart custom]:
     | Month | Rain | Warmth |
     | Jan | 49 | 7 |
     | Feb | 71 | 9 |
     with {"legend": {}, "xAxis": {"type": "category"}, "yAxis": [{}, {}],
       "series": [{"type": "bar"}, {"type": "line", "yAxisIndex": 1}]}
   ```

   **Inside a box** there can be a board of its own, for detail one does not want to see at once. `inside Checkout:` and the indented
   lines below it are in that box, and it works within itself: `inside Fraud check:` one step deeper. A box that is not there yet is
   made. `Checkout:` alone, when Checkout is a box, means the same. A name means what is on the same level. The ends of an arrow may
   also be in the boxes around: in Checkout, `Pay -> Bank` leads out to the Bank on the page. For anything else say the way there:
   `Checkout / Pay`. `Pay [in Checkout]` puts something into a box, `Checkout / Pay [on the page]` takes it out. `look` shows a closed
   box as `Checkout [12 inside, 3 open]`. Those details change nothing when they come back.

   **The same inside for several boxes:** `Step two [same as Step]`. The inside is there once, in Step, and what goes into Step two goes there. A change counts for
   both, and the answer says so. If Step is removed, its inside stays in Step two. `Step two [own inside]` ends it, and Step two is empty then. A box cannot have the
   inside of a box it is in, and one with things of its own inside keeps those. `look` says `Step two [same as Step, 4 inside]` and writes the inside once.
   In one text it may stand before Step does, and `Step:` with lines below it is then a box as well, and no section.
5. **Meanings** are the first sign on the line: `!` pain, `?` question, `=` decision, `*` idea, `[ ]` task, `[x]` task that is done.
   These become notes. `- text` is a plain note. A sign is followed by a space, so `Paid?` is just a name.
6. **Details go in brackets at the end,** in any order: `Orders [db]`, `Paid? [diamond, green]`, `Card provider [red, fill]`.
   - shape: `box` `rectangle` `ellipse` `diamond` `pill` `db`
   - kind: `note` `text`
   - meaning: `step` `system` `pain` `question` `decision` `idea` `task`
   - state: `done` `open`, and how far a thing is: `works` (there today), `partly`, `later` (not yet), `pick` (the one you suggest, also `suggested`). `hurts`
     for what does not go well. The board explains by itself what these mean, as long as something has them
   - how often it is there, in a row: `Attention [x6]` for six layers that are all alike, also `6 times`. A small ×6 stands on its corner. `x1` takes it away
   - numbers about it: `Cache [size 4 GB]`, `Parse [time 3 ms, cost 1,200]`. A name of one or two words, a number, a unit if it has one, six at most. They stand under its name.
     White adds up what is in a section or a box, with `x6`, and shows it next to the name: never write sums yourself. `Backend [size 12 GB]` with 12.4 GB in it says
     `size 12.4 of 12 GB, 0.4 over`. ms and s, or MB and GB, are turned into each other. Other units cannot be added, and White says so. What makes no sum, such as a version, a
     speed or %, gets none. `look` says `size 12.4 GB inside`, which changes nothing when it comes back. `[size none]` takes one away
   - an icon before the name: `[icon cart]`. There are:
     `alert` `archive` `award` `bell` `bike` `book` `bot` `brain` `branch` `briefcase` `bug` `building` `bulb` `calendar` `camera` `card`
     `cart` `chart` `chat` `check` `clock` `cloud` `code` `coffee` `cpu` `database` `download` `eye` `file` `flag` `flame` `flow` `folder`
     `food` `gift` `globe` `health` `heart` `house` `image` `key` `laptop` `law` `layers` `link` `lock` `mail` `mic` `money` `monitor`
     `music` `package` `phone` `pin` `plant` `plug` `puzzle` `rocket` `school` `search` `send` `server` `settings` `sheet` `shield` `slides`
     `smartphone` `sparkles` `split` `star` `store` `target` `terminal` `trash` `truck` `upload` `user` `users` `video` `wifi` `wrench` `x`
     `zap`
     Many other words lead to one of these, such as `icon payment` to the card. An icon that is not there is left out and said,
     and the rest of the line is drawn.
   - `maybe`, as in `* Gift card [maybe]`: only an idea. It is drawn pale, with a tick and a cross on it, and is no part of the board until the person keeps it. New things in
     a suggested section or box, and arrows at a suggestion, are part of it. `[keep]` keeps it when the person says so in words. What is
     there already never becomes a suggestion. The agent hears what was kept and what was dropped.
   - look: a colour or `#hex`, `fill` `outline` `dashed`, `title` `heading` `small` `large` `huge`, `hand` `code` (fonts), `left` `centre`.
     The colours are `ink` (the usual one) `red` `orange` `yellow` `green` `teal` `blue` `violet`
   - `Costs [heading]` begins a part of the board: what comes after it stands below it, and so do its explanations
   - place, only when it matters (the board lays things out itself, sections in rows from top to bottom in the order they are written): `right of X`, `left of X`, `above X`, `below X`, `in X`, `between X and Y`, `on the page`
     A name with a comma stands in quotes: `below "Alpha, first"`
   - exact place and size, which `look` gives when asked: `at 120,80`, `160x70`
   - `id=o2`, only when two items have the same words. Then `o2` is its name.
   - the name of a style that somebody saved: `Mill Lane [VIP]`. `look` says which there are. Other words beside it win over it.

   Brackets that hold no detail at all belong to the words: `Array [int]`. Forgotten brackets are forgiven where nothing else can be
   meant, and the answer says so: `Worker red`, `Worker done` for a Worker that was there before, and `Cache in Backend`.
7. **Changes:** `Order queue => Orders queue` rewords. `Worker [red]` changes only what is named. `remove Worker` also removes its
   arrows and what is inside it. `remove A -> B` removes one arrow. `One database or two? [done]` settles it.
8. `[green] means paid` says what a colour means on this board. `[later] means next year` gives a state other words. The board then explains it by itself, in one
   line at the top or beside each heading, and only what is used there. So nobody draws a legend by hand. `[green] means` alone takes it away.
9. `---` alone on a line draws a line across the board, between what stands before and after it.
10. `# text` is the title of the board. On a page of a project it is also its name. `// text` is what the agent is doing right now, shown to the person.
11. Words that look like Chalk go in quotes: `"Ratio 3 -> 4"`. Inside quotes, `\"` is a quote and `\n` a new line.
12. A line that starts with `--- ` ends the drawing. `look` writes one before what Chalk has no words for, such as what the person has
    selected, so its whole answer can be sent back and changes nothing.

Leave places, colours and ids out unless they mean something. The board lays new items out along their arrows and never moves what
the person arranged.

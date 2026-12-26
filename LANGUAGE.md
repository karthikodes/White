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

   Something else between the rows, such as a note, and the section holds the table and the note. Forgotten outer strokes do no harm.
   Sent again, a row with the same first cell is replaced and others are added. `remove Prices | Apples` takes one out. `{green}` after a head colours the column,
   after a first cell the row. `<br>` is a new line in a cell, `\|` a stroke. An arrow can end at a row: `Prices | Apples`.

   **Inside a box** there can be a board of its own, for detail one does not want to see at once. `inside Checkout:` and the indented
   lines below it are in that box, and it works within itself: `inside Fraud check:` one step deeper. A box that is not there yet is
   made. `Checkout:` alone, when Checkout is a box, means the same. A name means what is on the same level. The ends of an arrow may
   also be in the boxes around: in Checkout, `Pay -> Bank` leads out to the Bank on the page. For anything else say the way there:
   `Checkout / Pay`. `Pay [in Checkout]` puts something into a box, `Checkout / Pay [on the page]` takes it out. `look` shows a closed
   box as `Checkout [12 inside, 3 open]`. Those details change nothing when they come back.
5. **Meanings** are the first sign on the line: `!` pain, `?` question, `=` decision, `*` idea, `[ ]` task, `[x]` task that is done.
   These become notes. `- text` is a plain note. A sign is followed by a space, so `Paid?` is just a name.
6. **Details go in brackets at the end,** in any order: `Orders [db]`, `Paid? [diamond, green]`, `Card provider [red, fill]`.
   - shape: `box` `rectangle` `ellipse` `diamond` `pill` `db`
   - kind: `note` `text`
   - meaning: `step` `system` `pain` `question` `decision` `idea` `task`
   - state: `done` `open`
   - `maybe`: only an idea. It is drawn pale, with a tick and a cross on it, and is no part of the board until the person keeps it. New things in
     a suggested section or box, and arrows at a suggestion, are part of it. `[keep]` keeps it when the person says so in words. What is
     there already never becomes a suggestion. The agent hears what was kept and what was dropped.
   - look: a colour name or `#hex`, `fill` `outline` `dashed`, `title` `heading` `small`, `hand` `code` (fonts), `left` `centre`
   - place, only when it matters (the board lays things out itself, sections in rows from top to bottom in the order they are written): `right of X`, `left of X`, `above X`, `below X`, `in X`, `between X and Y`, `on the page`
   - exact place and size, which `look` gives when asked: `at 120,80`, `160x70`
   - `id=o2`, only when two items have the same words. Then `o2` is its name.
   - the name of a style that somebody saved: `Mill Lane [VIP]`. `look` says which there are. Other words beside it win over it.

   Brackets that hold no detail at all belong to the words: `Array [int]`. Forgotten brackets are forgiven where nothing else can be
   meant, and the answer says so: `Worker red`, `Worker done` for a Worker that was there before, and `Cache in Backend`.
7. **Changes:** `Order queue => Orders queue` rewords. `Worker [red]` changes only what is named. `remove Worker` also removes its
   arrows and what is inside it. `remove A -> B` removes one arrow. `One database or two? [done]` settles it.
8. `# text` is the title of the board. `// text` is what the agent is doing right now, shown to the person.
9. Words that look like Chalk go in quotes: `"Ratio 3 -> 4"`. Inside quotes, `\"` is a quote and `\n` a new line.
10. A line that starts with `--- ` ends the drawing. `look` writes one before what Chalk has no words for, such as what the person has
    selected, so its whole answer can be sent back and changes nothing.

Leave places, colours and ids out unless they mean something. The board lays new items out along their arrows and never moves what
the person arranged.

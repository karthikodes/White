# Frameworks: standard forms that people and agents can fill in

Many things people draw have a known good form: an architecture, a decision, a statement of work, a risk list, a data contract. White knows these forms. Somebody
asks for one in their own words, White finds the form, the agent fills it in, and the board says what is still missing.

## One framework is one small text file
Almost all of it is Chalk, so a person can read it, an agent can use it at once, and anybody can add one with a pull request.

```
---
name: Statement of work
kind: agreement
use: Agree what gets built, for whom, by when and for how much, before the work starts
words: sow, scope, contract, proposal, client project, freelance, deliverables
rows: Goal, Deliverables | Not included, Who does what | Timeline | Price and payment, Accepted when, Risks
source: White, from common practice. Not legal advice
licence: MIT
---
# Statement of work: <project>
Goal (1):
  // What is different for the client when this is done? One sentence.
Deliverables (3 to 7):
  // Things one can hold or open. Each with how it is checked.
Not included (1+):
  // What could somebody expect, but will not get?
Timeline (2+, joined):
  // Stages in order, each with a date.
Who does what (2+):
  // Both sides. Names or roles, and what each must provide.
Price and payment (1+):
Accepted when (1+):
  // The test both sides agree on.
Risks (optional):
  ! What could stop this?
```

- **Header:** name, kind, use (one sentence), words people would say, source, licence. Many good words cost nothing: they are only for finding.
- **Rows** say which parts stand next to each other, from top to bottom, with `|` between rows. A part that is missing leaves no hole, and a section that the form
  does not know goes into the next row with room. `<Who> stacked` puts sections with an open name under each other, like lanes. Without `rows` the board
  finds its own.
- **Parts** are sections. The number in brackets says how many items make the part complete: `(1)` and `(2+)` at least, `(3 to 7)` also not more. `joined`
  means arrows are expected. `optional` is never counted as missing. Details of the section can come after it in square brackets.
  Colours are possible, but the built-in forms have none: colour stays for what notes mean.
- **`//` lines** in a part are the question it answers. An agent reads them, the board shows them pale in an empty part. Above the first part they hold for all.
- `<project>` is a gap to fill in. A part with a gap as its name, `<Who> (2 to 5):`, stands for several sections: lanes, options, stages.
- A part may hold a small example of its form: a first arrow, a first `! <pain>`. Arrows between parts stand at the end, not indented.
- At most 40 lines and 350 tokens. A form that needs more is two forms. Names of parts have at most 22 letters, or they do not fit over one note.
- `white frameworks --check <file>` says with line numbers what is wrong.

**What works on a board** (learned from pictures of real ones): put the decision or advice first. Keep a risk and what is done about it on one line,
`! <risk> -> <measure>`: arrows between two sections full of notes become a knot. On boards from before the compact way the same words in two parts are one item, so ask for lines that differ,
such as "Prices: Rosa decides" and "Prices: Ana types them in". No colon in a name that has an arrow, because the colon starts the label.

## Where they live
1. Built in: `frameworks/*.md`, packed into the program.
2. Yours: `~/White/frameworks/`. 3. A project's: `.white/frameworks/`, shared through git. A file with the same name wins over the one before it.
**Save as framework** turns a good board into a new file: sections become parts, items become the pale questions.

## How an agent uses them
- `look` with `framework: "contract for a small client project"` finds the best form by its words (on this computer, no AI) and gives it, with the names of
  the next two. No word fits: the kinds are listed.
- It fills the form with `draw`. The board remembers its form.
- After each step the board says what is still open: "Statement of work: 6 of 8 parts. Empty: Not included, Accepted when." A part that holds only a
  question waits for an answer. It is not empty and not done.
- The agent puts a question where only the person knows the answer, instead of inventing it. The rule comes with the form, so the tool text stays short.

## How a person uses them
- On an empty board, next to Flow and Mind map: **Frameworks**, a gallery with search and small pictures, by kind.
- "7 of 8 parts" stands beside the title. A click goes to the next empty part.
- Export knows the form: a statement of work becomes a Word document with these headings in this order.

## Which standards may be in here
Only forms that are free to use. Structures in our own words, always with source and licence. CC BY-SA texts stay in their own files with their notice. Nothing copied from paid
standards (ISO, TOGAF, DAMA, PMI): a framework may say "helps with ISO 42001", never "is ISO 42001". No legal or compliance promise anywhere.

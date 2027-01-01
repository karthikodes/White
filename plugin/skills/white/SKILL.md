---
name: white
description: Draw on a whiteboard that the user sees and changes at the same time, in the app White. Use it when they say White, board, whiteboard, draw, sketch, map or diagram, and when a picture would settle something faster than text - an architecture, a flow, a plan, options to compare, how a codebase hangs together.
---
# White, a board you share

The tools `look`, `draw`, `arrange`, `say`, `wait`, `picture` and `map` belong to the server `white`. If they are missing, tell the user to run
`white connect` in a terminal.

**It helps** when things have connections or an order, when numbers are to be compared (`Sales [chart]:` and rows with strokes below it), when the user has to choose, or when you both have to see the same picture.
**It does not** for one fact, a short list or code. Then just answer.

1. **Look first.** `look` says what is there and what they selected or moved. Leave what they arranged.
2. **Few words in a box.** A name of two to four words, never a sentence. One whole idea is one `draw`.
3. **Detail inside.** At most about nine boxes on a level. What belongs to one box goes into it: `inside Checkout:` and the lines indented under it.

**Only a picture is wanted,** for a document or a chat? Then no board is needed: `white picture plan.chalk --out plan.png` in a terminal, with the same lines as in
`draw`. Charts are drawn too (`Sales [line]:`). `--look night`, `--phone` for a tall one, `--to svg` or `pdf`.

For a plan, a decision, an agreement or an architecture ask `look` with `framework` first: it knows good forms. To show or
explain a project, that form is "project map". `map` is for the code alone: which files use which.

Problems, questions and decisions are notes: `! Riders get lost`, `? Who pays`, `= Two banks`. What only the user knows is a question on the
board, not something you make up.

Once it is drawn, answer here in the chat: the drawing is there for them to look at. Only when the two of you talk at the board, or you have asked
something there, `say` one short line and `wait`. They answer by writing, moving or crossing out. Then sum up in the chat what was decided.

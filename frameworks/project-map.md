---
name: Project map
kind: architecture
use: Show a whole project on one screen, so that somebody new understands it in two minutes
words: project, map my project, map this project, map a project, project overview, whole project, explain this project, this repo, repository, this folder, onboarding, tour, how does this project work, what is this project, understand the project, show the project, new people
rows: In short | How it works | How it gets better | Where it stands, Next and open
source: White
licence: MIT
---
# <project>
// First `map` with the folder: it names the newest notes. Read those before you draw. Every number and the goal come from the newest note that has them.
// Names are what a visitor would say: "Web player", never "web/". A box is a name and at most five words below it. A name only insiders know gets its meaning, or stays away.
// At most 20 things on this screen. Then open one or two boxes with `inside <Box>:`, 3 to 7 parts each, joined: the heart, and what people ask about next.
// Give each box a line of its own, `Name: short line`, and write the arrows after them.
In short (1 to 2):
  // What it does and for whom. Then the goal it is measured by. One short sentence each.
How it works (4 to 6, joined):
  // The way of one thing through the project, from what goes in to what comes out. One line, left to right. The heart of it gets [fill]. The numbers below belong to this same version, or say which one is drawn.
How it gets better (optional):
  // The second way, if there is one: building, training, testing. 3 to 5, joined. Its last arrow ends at the box above that it improves.
Where it stands (1+):
  // At most eight rows, three columns. Real numbers only. Lines of code never say where a project stands.
  | <note, its date> | Now | Goal |
Next and open (2 to 5):
  ! <what hurts most, in five words>
  [ ] <the next step, with its day>

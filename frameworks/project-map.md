---
name: Project map
kind: architecture
use: Show a whole project on one screen, so that somebody new understands it in two minutes
words: project, map my project, map this project, map a project, project overview, whole project, explain this project, this repo, repository, this folder, onboarding, tour, how does this project work, what is this project, understand the project, show the project, new people
source: White
licence: MIT
---
# <project>
// Read what people wrote first: readme, architecture, then the status or plan. Where they differ, the newest date wins, also for the goal.
// Names are what a visitor would say, never folders or files: "Web player", not "web/". A box is a name and at most five words below it.
// At most 20 things on this screen. Then open one or two boxes with `inside <Box>:`, 3 to 7 parts each, joined: the heart, and what people ask about next.
// Give each box a line of its own, `Name: short line`, and write the arrows after them.
In short (1 to 2):
  // What it does and for whom. Then the goal it is measured by. One short sentence each.
How it works (4 to 6, joined) [below In short]:
  // The way of one thing through the project, from what goes in to what comes out. One line, left to right. The heart of it gets [fill].
How it gets better (optional) [below How it works]:
  // The second way, if there is one: building, training, testing, releasing. 3 to 5, joined. Its last arrow ends at the box above that it improves.
Where it stands (1+) [below How it gets better]:
  // A table with at most eight rows and three columns: what is measured, now, against the goal. Real numbers only.
Next and open (2 to 5) [right of Where it stands]:
  ! <what hurts most, in five words>
  [ ] <the next step, with its day>

---
name: Five whys
kind: problem
use: Get from something that went wrong to a cause one can change
words: five whys, keeps going down, keeps breaking, what to change so it stops, 5 whys, 5 why, root cause, root cause analysis, why did this happen, keeps happening, find the cause, ask why repeatedly, asking why, underlying cause, real reason, trace back, failed again, one problem, chain of causes, again and again
rows: What happened | Why | How we know, What we change, It worked if
source: White, from common practice. The method comes from Toyota
licence: MIT
---
# Why <did this happen>?
// Ask about the way things work, never who is to blame. Every answer is something one can check, not a guess.
What happened (1):
  // Fact, time, how often, who noticed, what it cost.
Why (3 to 7, joined):
  // A chain of arrows, each box the answer to why the one before happened. If there are two causes, let it branch. Stop where we can change something.
  <What happened> -> <because of this> -> <and that because of this>
  // Nobody knows yet: one line for each suspicion.
  <suspicion> -> <what would prove it> -> <what we change then>
How we know (1+):
  // What proves the answers: a record, a test, somebody who saw it. What is not proven stays a ? question.
What we change (1 to 3):
  [ ] <the change at the last cause, not a reminder to be careful>: <name>, <date>
It worked if (1):
  // What we look at, and when.

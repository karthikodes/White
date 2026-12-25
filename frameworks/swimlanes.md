---
name: Process with lanes
kind: work
use: Show who does what in which order, and where work waits when it goes from one to the next
words: process, swimlane, swim lane, workflow, process map, flowchart, bpmn, handover, sipoc, business process, how does it work, step by step, approval process, order process, departments, who hands over, from request to, moves between, handoffs, order to delivery, sign-off steps, passes between people
rows: Starts and ends with | <Who> stacked | Where it waits, Make it better
source: White, from common practice
licence: MIT
---
# Process: <from what to what>
// Draw what really happens today, not what the handbook says. If this is the new way, say so in the title.
Starts and ends with (2):
  // What sets it off, and what somebody has in hand at the end.
<Who> (2 to 5, joined):
  // One section for each role or system, named after it. In it only what they do, as short verbs. Arrows go from step to step, also across the sections.
  <Check the order> -> <Order complete?> [diamond]
  <Order complete?> -> <Ask the customer>: no
Where it waits (1 to 5):
  // Or goes wrong.
  ! <where, how long or how often, and why>
Make it better (1 to 4):
  * <leave a step out, put it in another order, or let it run by itself>

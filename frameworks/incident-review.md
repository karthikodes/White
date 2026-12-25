---
name: Incident review
kind: problem
use: Learn from an outage or accident without blaming anybody
words: postmortem, post-mortem, post mortem, incident report, incident review, incident timeline, outage, downtime, system was down, data breach, blameless, what went wrong, prevent it, accident, broke, went down, failure report, near miss, happened yesterday, never happens again
rows: In short, Who was hurt | Timeline | Causes and changes | What helped, What was in the way | Next steps
source: White, after the postmortem guide of PagerDuty, https://github.com/PagerDuty/postmortem-docs (Apache 2.0)
licence: Apache-2.0
---
# Incident: <what, when>
// Say what people knew at the time and why it made sense then. No names in the causes.
In short (1 to 2):
  // What broke, for how long, and what ended it, for somebody who was not there.
Who was hurt (1 to 4):
  // In numbers: minutes, people, orders, money, data.
Timeline (4 to 10, joined):
  // With the time in front: the change that began it, first sign, somebody notices, attempts, end.
Causes and changes (6 to 15, joined):
  // What set it off, what made it possible, what kept it hidden. Each on one line, up to what we change. Not proven yet: list the likely ones, with what would prove them.
  <cause, or suspicion> -> <what proves it> -> <what we change>
What helped (1 to 3):
  // Also luck. Next time it will not be there.
What was in the way (1 to 3):
  ! <alarm too late, access missing, wrong page>
Next steps (2 to 5):
  [ ] <first what limits the harm if it happens again tomorrow, also what to save before a restart>: <name>, <date>

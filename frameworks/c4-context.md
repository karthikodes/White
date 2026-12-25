---
name: System context (C4 level 1)
kind: architecture
use: Show one system, who uses it and which other systems it talks to, for everybody
words: c4, context diagram, system context, architecture overview, big picture, system landscape, interfaces, integrations, external systems, who uses the system, neighbours, in the middle, outside systems, connected systems, surrounding systems, talks to
rows: People | The system | Other systems | What it does not do, Open
source: White, after the C4 model by Simon Brown, https://c4model.com/diagrams/system-context (CC BY 4.0)
licence: CC BY 4.0
---
# System context: <system>
// No technology here. Write the arrows last, when everything has its section.
People (1 to 5):
  // Roles, not names. Also those who run and support it.
The system (1):
  // One box, with its name.
Other systems (1 to 8):
  // What we do not build: payment, mail, sign-in, data sources. Who runs each?
What it does not do (optional):
  // What people think it does, but another system does.
Open (optional):
  ? <a connection or owner that is not clear>
<Role> -> <System>: <does what, as a verb>
<System> -> <Other system>: <what goes over, and why>

---
name: Building blocks (C4 level 2)
kind: architecture
use: Show the apps, services and databases inside one system, and how they talk to each other
words: c4 container, container diagram, architecture diagram, software architecture, technical design, system design, backend, frontend, services, microservices, components, how is it built, pieces, modules, parts of an app, deployable, api, how the parts talk, inside the system, tech stack
rows: Users | Inside the system | Outside | Why like this, Weak spots
source: White, after the C4 model by Simon Brown, https://c4model.com/diagrams/container (CC BY 4.0)
licence: CC BY 4.0
---
# Building blocks: <system>
// A box is something that runs or stores data, with its technology in the name, such as Orders in PostgreSQL. Every arrow says what for and how.
Users (1 to 4):
  // Who uses it.
Inside the system (3 to 10, joined):
  // Apps, services, stores, queues. Only what is needed: each more is one more to run.
  <App, technology> -> <Store, technology> [db]: <reads or writes what>
Outside (optional):
  // Systems of others that it needs.
Why like this (1 to 3):
  = <a choice that shapes the picture, and its reason>
Weak spots (1 to 4):
  ! <what stops everything if it fails, gets slow with more users, or lets a stranger in>
<User> -> <App, technology>: <does what>

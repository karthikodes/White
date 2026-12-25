---
name: Data contract
kind: data
use: Agree between the team that makes a data set and those who use it what is in it and what one can rely on
words: data contract, odcs, open data contract standard, data product, schema agreement, data sla, data quality agreement, producer and consumer, share data between teams, feed, freshness, promises, fields and types, breaking changes, upstream team, downstream, schema change, expectations between teams
rows: What it is, Owner and help | Fields | Quality, Service | Where and who, When it changes, Price
source: White, after the Open Data Contract Standard 3.2 by Bitol, https://bitol-io.github.io/open-data-contract-standard/latest/ (Apache 2.0)
licence: Apache-2.0
---
# Data contract: <data set>, version <1.0.0>
What it is (2 to 4):
  // What one row stands for, what it is good for, what it must not be used for, and whether this is a draft or active.
Owner and help (2+):
  // Which team answers, where to ask, how fast.
Fields (3 to 10):
  // For each: name, type, meaning, may it be empty, is it the key, is it personal.
  <order_id>: text, key, never empty, <meaning>
Quality (2 to 6):
  // Rules a program can check, and what happens when one fails.
Service (3 to 5):
  // Fresh by when, how far back, how long kept, when it may be down, how fast a fault is noticed, told and repaired.
Where and who (2+):
  // Place and format, who may read it, and how to ask for access.
When it changes (2+):
  // What counts as breaking, how many days before users are told, how long the old one stays.
Price (optional):
  // If somebody pays for it.

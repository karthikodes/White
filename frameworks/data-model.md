---
name: Data model
kind: data
use: Agree which things a system keeps data about, and how they belong together
words: data model, entity relationship, erd, er diagram, database design, database schema, tables, entities, relations, star schema, conceptual model, keys, columns, schema diagram, primary key, foreign key, one to many, relationships, what tables do we need
rows: Things | Fields, Rules | Changes over time, Personal data | Words we agreed on, Open
source: White, from common practice
licence: MIT
---
# Data model: <what for>
// Use the words the business uses, in the singular.
Things (3 to 10, joined):
  // Only names here. How many belong to how many goes on the arrow. A thing between two others often has data of its own.
  <Customer> -> <Order>: has 0 to many
Fields (3 to 10):
  // One line for each thing. What identifies it comes first, and what points to another thing is said.
  <Order>: <number>, <date>, <status>, <which customer>
Rules (2 to 6):
  // What must always be true: unique, never empty, never deleted, one at a time.
Changes over time (1+):
  // What must stay as it was, such as the price on an old order?
Personal data (1+):
  // Which fields, why we keep them, and when they are deleted. Or say that there are none.
Words we agreed on (optional):
  // Where two teams mean different things by one word.
Open (optional):
  ? <what only the business can answer>

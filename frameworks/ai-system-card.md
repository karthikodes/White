---
name: AI system card
kind: risk
use: Tell people honestly what an AI system is for, how well it works and where it fails
words: model card, system card, ai documentation, ai transparency, describe an ai model, ai register, intended use, model documentation, ai inventory, explain our model, what the model can and cannot do, limits of a model, training data, accuracy, honest description, datasheet
rows: What it does, Made for, Not made for | Data, How well it works, Known limits | People in charge, Changes
source: White, after the model card template of Hugging Face, https://github.com/huggingface/huggingface_hub (Apache 2.0), idea by Mitchell and others, https://arxiv.org/abs/1810.03993
licence: Apache-2.0
---
# System card: <system>, version <1>
What it does (1 to 3):
  // In words for somebody without a technical background. Which model is inside, from whom?
Made for (1 to 4):
  // Which people, which task, which languages.
Not made for (2 to 4):
  // What somebody might try, and why it goes wrong.
Data (2 to 4):
  // What it learned from, what it sees while in use, what is kept and for how long.
How well it works (2 to 5):
  // Numbers, on which test, when. Also for the groups or cases where it is worst. No number yet: say so with a ? question.
Known limits (2 to 5):
  ! <where it fails, and how one notices>
People in charge (2 to 4):
  // Who checks its answers, who can stop it, how somebody can object to a result.
Changes (1+):
  // Date of this card, what changed last, when it is tested again.

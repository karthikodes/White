---
name: setup
description: Sets up the whiteboard White with three short questions. Only when the user asks for it, for example with /white:setup.
---
# Set up White

Ask these three questions at once with your question tool, in the user's language:

1. **How should the board look?** As my computer (`auto`), Day (`day`), Night (`night`), Notebook (`notebook`)
2. **What should I do with ideas of my own?** Suggest them, pale until you keep them (`suggest`, the usual), or draw them right away (`draw`)
3. **What are you working on?** Plan a project, Map my code, Decide something, Explain how something works. Or their own words.

Then run this one command with their answers. `--first` takes what they work on as a short title of letters, digits and spaces:

```
sh "${CLAUDE_PLUGIN_ROOT}/start.sh" --data "${CLAUDE_PLUGIN_DATA}" setup --look auto --ideas suggest --first "Plan the summer trip"
```

It keeps the answers, opens the first board in the browser and says in one line each what it did. The first time it may have to fetch
White, which can take a minute. It connects no other program and changes no settings.

- For "Map my code" leave `--first` out, and then draw the map with White's tool `map`.
- If White's tools are not there yet, tell the user to open `/mcp`, choose `white` and then Reconnect.

Afterwards tell them in one or two sentences what is set and that they can write on the board, too. If they began a board, look at it
and ask on it the first question that would help.

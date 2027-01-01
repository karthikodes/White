---
name: setup
description: Sets up the whiteboard White with one short question. Only when the user asks for it, for example with /white:setup.
---
# Set up White

Ask one thing only, in the user's language, and only if they have not said it already: **What are you working on?** Plan a project, Map my code, Decide something, Explain how something
works. Or their own words.

Then run this one command. `--first` takes what they work on as a short title of letters, digits and spaces:

```
sh "${CLAUDE_PLUGIN_ROOT}/start.sh" --data "${CLAUDE_PLUGIN_DATA}" setup --with claude --first "Plan the summer trip"
```

It keeps the answers, opens the first board in the browser and says in one line each what it did. The first time it may have to fetch
White, which can take a minute. It connects no other program and changes no settings.

- For "Map my code" leave `--first` out, and then draw the map with White's tool `map`.
- If White's tools are not there yet, tell the user to open `/mcp`, choose `white` and then Reconnect.

Afterwards tell them in one or two sentences that they can write on the board, too, and that the palette button at the top right has the colours. If they want your own ideas drawn right away instead of
pale first, run the command again with `--ideas draw` in place of `--first` and the title. If they began a board, look at it
and ask on it the first question that would help.

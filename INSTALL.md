# Install White for somebody

This page is for an AI that was asked to install White: a whiteboard that the person and you use at the same time. It is one program that runs on their computer.
It needs no account, no password and no administrator. Their boards stay on it: the only thing fetched is White itself, from its releases on GitHub. Only when they ask an AI on the board
does that AI get to see it, as in any chat with you. The person does not have to do anything in a terminal.

**Do not ask questions first.** Take the usual settings. What the person can change later stands at the end. If they already said what they want to draw, that is the
name of the first board. If not, call it `First board`: the line with `#` in your first drawing gives it its real name.

Names of boards are letters, digits and spaces. Below, `First board` stands for that name.

## You are Claude Code, on a Mac or Linux

1. Install the plugin:

   ```sh
   claude plugin marketplace add karthikodes/White
   claude plugin install white@white
   ```

2. Find the folder it is in. It is the `installPath` of `white@white` in what this prints:

   ```sh
   claude plugin list --json
   ```

3. Open the first board, with that folder in place of `FOLDER`. The first time it fetches White (about 10 MB, and it takes only the exact file it knows the SHA-256 of):

   ```sh
   sh "FOLDER/start.sh" --data "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/plugins/data/white-white" setup --with claude --first "First board"
   ```

White's tools are there from the next chat, or after the person types `/reload-plugins`. You can draw right now without them, see "The first drawing". In that
section, `white` means `sh "FOLDER/start.sh" --data "..."` from step 3.

## You are Codex, or Claude Code without plugins, on a Mac or Linux

Fetch the installer, and let it connect you. Use `claude` in place of `codex` in both places if you are Claude Code:

```sh
curl -fsSL https://raw.githubusercontent.com/karthikodes/White/main/install.sh -o /tmp/white-install.sh
sh /tmp/white-install.sh setup --connect codex --with codex --first "First board"
```

The installer is short, so read it first if you like. It puts one file into `~/.local/bin`, after it has checked its SHA-256. Then White makes itself a tool of yours with `codex mcp add`, adds a
page for you to `~/.codex/skills/white`, and keeps the board in the folder `White` in their home folder. White's tools are there from the
next chat. In this one, `white` is `~/.local/bin/white`.

## You are another program that speaks MCP

Run the two commands above without `--connect codex --with codex`. Then add this to the place where you keep MCP servers, with the full path:

- command: `~/.local/bin/white`, written out in full, since many programs do not know what `~` means
- arguments: `mcp`

## On Windows

Take `white-VERSION-windows-x64.exe` from the [newest release](https://github.com/karthikodes/White/releases/latest), compare it with `SHA256SUMS` there, and keep it as
`%LOCALAPPDATA%\White\white.exe`. Then run it with `setup --connect claude --with claude --first "First board"`, or `codex` in both places.

## The first drawing

The board is open in the person's browser now. Do not leave it empty: draw something small on it that is about them, in one step. What they said they want, or the project you are
in, in three to seven boxes. Lines go in, and White finds the places:

```sh
white draw <<'LINES'
# How a parcel travels
Shop -> Depot -> Night train -> Your door
Depot: weighs it [14 km]
LINES
```

A name has two to four words, and what stands after the colon is small below it. In brackets go numbers with a unit, such as `[14 km]` or `[3 days]`, and they stand at
the right. A time of day is no such number: write `bakes at 4:00` after the colon.

If a command fails, tell the person what it said, in plain words. Do not look for another way around it.

## Then tell the person, in two or three sentences

- White is installed, and the board in their browser is theirs as much as yours: they can move and write everything.
- From the next chat on they just say "draw ... on the whiteboard". Or they press **Ask AI** on the board: that starts you, on their own plan, and you get to see
  that board.
- Anything else only if they ask: the colours are behind the palette button at the top right, and **Set up White** in the menu has all choices. To take White away again:
  `claude plugin uninstall white@white`, or `codex mcp remove white` and the file `~/.local/bin/white`. Their boards stay in the folder `White` in their home folder.

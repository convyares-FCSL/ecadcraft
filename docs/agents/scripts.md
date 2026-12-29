# Scripts: ECAD commands from a file

`ecad-mcp --script <file>` runs a list of ECAD commands on a project and ends. It needs no MCP client and no window, so a
batch file, a build server or a program of your own can draw, change and read projects. It is the same program as the
[agent server](mcp.md), under the same rules: what an agent is refused, a script is refused in the same words.

```
ecad-mcp --automation-read-root <dir> --automation-write-root <dir> --script <file> [--keep-going] [--write]
         [--agent <name>] [--create] [<project.ecadproj>]
```

| Option | Does |
| --- | --- |
| `--script <file>` | the commands to run; `-` reads them from stdin. The file must lie in one of the two folders |
| `--keep-going` | go on after a refused command; without it the script stops there |
| `--write` | let the script change the project; without it only reads run |
| `--agent <name>` | the name its changes have in the history (default: `script`) |

The other options are the server's ([mcp.md](mcp.md#run-it)). Without a project the script runs on a new one in memory, which
is gone at the end.

## Try it

[`examples/script/small-page.txt`](../../examples/script/small-page.txt) draws a page with a coil, a push button, a circuit
breaker and two terminals. In the repository's folder, with a folder `out` made first:

```sh
ecad-mcp --automation-read-root examples --automation-write-root out --script examples/script/small-page.txt \
         --write --create out/pump.ecadproj
```

Open `out/pump.ecadproj` in ECAD to see it.

## A script

One command a line, in the words of the command line in the app: its name or short name, then its values as one JSON
object. A command without values is its name alone. Empty lines and lines that start with `#` are skipped.

```
# A page and a wire on it
newpage {"title": "Pump control"}
wire {"points": [[100, 250], [100, 235]], "potential": "24V"}
checks
```

`printbook {"path": "out/book.pdf"}` saves the project's PDF, with `--write`, in the folder it may write to; `"replace": true` writes over the one
that is there ([The gate](mcp.md#the-gate)).

What each command takes: [commands.md](commands.md). Values typed one after another, as a window asks for them (`wire 0,0
60,0`), are refused, and so are commands that open files. A line cannot use an earlier line's reply; a program that needs the
ID of what it has just made writes to stdin with `--script -`, and reads each answer before it writes the next line.

## The answers

Each command answers one line of JSON on stdout, at once and in order. Anything else, such as which project was opened, goes to
stderr.

```json
{"line":2,"command":"newpage","ok":true,"reply":{"page":"…"}}
{"line":3,"command":"wire","ok":false,"error":"Refused: …","kind":"read_only"}
```

| Field | Holds |
| --- | --- |
| `line` | the line of the script, from 1 |
| `command` | the command as written |
| `ok` | whether it ran |
| `reply` | its reply, when it ran |
| `error`, `kind` | when it was refused: the sentence, and [its kind](mcp.md#the-kind-of-a-refusal) with what that kind holds |
| `not_saved` | said when a change could not be written to the disk: it is only in ECAD's memory |

## The exit code

| Code | It means |
| --- | --- |
| 0 | every command ran |
| 1 | ECAD could not do it: the project does not open, or a file could not be read or written |
| 2 | the command line is wrong, or a file lies outside the two folders |
| 3 | a command was refused. Without `--keep-going` the last answer says which, and nothing after it ran |

What ran before a refusal is kept: each command is a step of its own in the history, and can be undone in ECAD.

## One at a time

- **The file:** while a window or another program has the project open to change it, a script can only read it, and its first
  change is refused with the kind `read_only`; a script that is running keeps others out in the same way.
- **With the window open** (`--connect <port>`, agent access on): the script works in the window's project and has
  [control](mcp.md#control) from its first change to its end. **Take back control** refuses its next change, so it stops.

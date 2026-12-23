# ned

A fast, local app for building a fictional world from plain Markdown files. It is for macOS.
This is an early prototype.

## What it does

- A tree of characters, places, objects, lore, plans and chapters. Group it by kind, tag, family name or home.
- Names in your prose become links. Hover to see a card. Click to open.
- Tabs, splits, back and forward.
- ⌘K search: `c ` characters, `l ` places, `e ` events, `o ` objects, `p ` plans, `#tag`.
- Links open in popups that stack. Keep one as a tab with ⌘O.
- Side notes on any file, kept apart from canon.
- Viewers for pictures, sound and video. A folder such as `assets/references/<note name>/` ties files to a note.
- A link graph, git changes and history, a terminal, a timeline, travel times and maps with pins and zoom.
- Checks for broken links, one-way relations, date conflicts and impossible journeys.
- A viewer only, like Obsidian. An agent that works in the folder does not have to know about ned: the world is plain Markdown, and the rules that ned reads are in the hidden `.ned/rules.md`.
- A Files view of the whole folder, with highlighted source code. Unknown files open in their own app.
- YAML headers: shown as a table of properties, with `tags`, `aliases` and `[[links]]`.
- Headings fold. Any Markdown file can be shown as its source.
- Two zoom levels, one for the text and one for the rest of the window.

## Run it

You need Rust, Zig 0.17 (for the terminal) and the Xcode Command Line Tools.

```sh
cargo run --release -p ned                 # opens the sample world
cargo run --release -p ned -- ~/my-world   # opens a folder
sh scripts/bundle.sh                       # builds target/ned.app
```

Make a new world with `ned init <folder>`. `ned formats` prints how the files are written.
There are also a few commands for you, such as `ned check` and `ned travel`: `ned help` lists them.

## Keys

| Key | Action |
|---|---|
| ⌘K or ⌘P | Search |
| ⌘B, ⌘R, ⌘J | Left, right and bottom panel |
| ⌘\\, ⇧⌘\\ | Split right, split down |
| ⌘[, ⌘] | Back, forward |
| ⌘W | Close the front popup, or the tab |
| Click a link, ⌘ click | Popup, tab |
| ⌘O | Move the front popup to a tab |
| Esc | Close the front popup |
| ⌃Tab, ⇧⌘] | Next tab |
| Pinch, ⌘ scroll | Zoom a map |
| ⌘=, ⌘-, ⌘0 | Zoom the map or the text |
| ⌥⌘=, ⌥⌘-, ⌥⌘0 | Zoom the rest of the window |
| Click ▾ on a heading | Fold or open the section |
| ⇧⌘O | Open a folder |

## Layout

- `crates/ned-core`: the world model. No GUI code.
- `crates/ned`: the app and the command.
- `sample-world`: an invented world, also used by the tests.
- `PLAN.md`: the plan. `IDEAS.md`: ideas and their state.

## Licence

Apache-2.0. See `LICENSE`.

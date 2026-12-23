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
- Made for you only, like Obsidian. An agent that works in the folder does not have to know about ned: the world is plain Markdown, and the rules that ned reads are in the hidden `.ned/rules.md`.
- A Files view of the whole folder. Markdown, Python, YAML, TOML, JSON and shell files are highlighted, other text is plain, and one button opens a file in Zed. Unknown files open in their own app.
- YAML headers: shown as a table of properties, with `tags`, `aliases` and `[[links]]`.
- Headings fold. Any Markdown file can be shown as its source.
- Edit source and code files, and save with ⌘S. A change from another program is loaded, and never written over without your choice.
- Your own calendar: month lengths, leap days, week days and eras, from tables.
- A `templates/` folder with one standard file for each kind of note and table. The + button makes a note from one.
- A `guide/` folder that tells an agent how the files are read, if it wants to know.
- Checkpoints: ⌥⌘S, or `ned checkpoint`, commits everything. ned also keeps the files by itself while they change, apart from your branches, and can put a file or the whole folder back.
- A right click on a file or a tab has the rest: second pane, bottom panel, link, icon, tags, rename and delete. A rename repairs the links, and a delete goes to the Trash.
- ⌘K searches the names of all files too, and ned opens your last folder.
- Two zoom levels, one for the text and one for the rest of the window.
- Pickers in the title bar for folders, worktrees and branches. A git panel with Changes and History, staging, stash and push.
- Graphs you can drag and zoom, where dots push apart and busy notes sit in the middle, and a map drawn as a graph of places and distances.
- Hints with keyboard shortcuts on the buttons.
- A settings panel (⌘,) and a command list (⇧⌘P, or `>` in search) that shows every action with its keys.
- Search shows the line that has your words, and opens the note at that heading. `@` lists the headings of the open note.
- Type a name that no note has, and search offers to make the note from a template. `c Ada` makes a character.
- The status bar counts the words of the open note. Its hint has the count of the manuscript.
- Each note keeps its place while you look at others.
- Search remembers. Before you type it shows recent searches, recent files and notes related to the open one; later it puts what you use often first. This is kept outside the world folder.
- Who knows what, up to any chapter, and a table of claims: what is true, who says it and who believes it (⌘7).
- The timeline shows each person's age at that time.
- Save the filters and open tabs as a named view (⌥⌘V). Drag a tab to the right or lower edge to split.
- Tabs come back when ned starts, and a closed tab comes back with ⇧⌘T.
- Drag a tab along its row, to the other pane, or down into the bottom panel, where a note stays open next to the main view. Every bottom tab can close too; its button in the status bar brings it back.
- Give any note or file its own icon and colour, and find it with `:crown` or `:red` in search.
- A tag guide per project (`.ned/tags.md`) says what each tag means, which kinds it is for and its group. Each kind in the tree has its own filters: its tags, its fields and its colours.
- A git graph, and a timeline drawn the same way, with a lane for each plot.
- Themes: One, macOS Classic and Dracula, or one that follows the system. Put your own theme files in `~/Library/Application Support/ned/themes/`.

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
| ⌘K, ⌘P or ⇧⌘F | Search |
| ⇧⌘P | Command list |
| ⇧⌘K | Go to a heading of this note |
| ⌘Enter in search | Open in a popup |
| Enter in the commit message | Commit |
| ⌘, | Settings |
| ⇧⌘T | Reopen the closed tab |
| ⇧⌘C | Copy a link to the note |
| ⌥⌘R | Show the file in Finder |
| ⌘7 | Who knows what, claims and lies |
| ⌥⌘V | Saved views |
| ⌥⌘C, ⌥⇧⌘C | Copy the path, the relative path |
| F2 | Rename the file |
| ⌥⌘I, ⌥⌘G | Icon and colour, tags of this file |
| ⌥⌘L, ⌥⌘A | Choose the timeline, the chapter to read up to |
| ⌘E | Show or hide the Markdown source |
| ⌘S | Save the file |
| ⌥⌘S | Checkpoint: commit all changes |
| ⌘B, ⌘R, ⌘J | Left, right and bottom panel |
| ⇧⌘J | Move the tab to the bottom panel, or back |
| ⌘1 to ⌘6 | Open a tool of the bottom panel |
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

The fonts are IBM Plex Sans and Lilex, under the Open Font License (`crates/ned/fonts/`). The look follows Zed; the code is ned's own.

The macOS Classic theme is by huacnlee, from the themes of [gpui-component](https://github.com/longbridge/gpui-component) (Apache-2.0). The Dracula theme uses the colours of the public Dracula palette.

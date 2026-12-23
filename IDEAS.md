# Ideas

Ideas for ned, in the order they came. Mark each one: open, building, done, dropped.

## 2026-12-23

| Idea | State |
|---|---|
| Tags on notes, with colours (red, blue and so on) | done |
| Filter by tag | done |
| Group the tree by tag, by last name, and other fields | done |
| A place shows the characters who live there | done |
| Keep building the Markdown vault structure behind the app | building |
| A `scripts/` folder in the vault for small scripts | removed: agents must not know about ned |
| Save ideas in one file | done (this file) |
| Tags on everything: events, scenes, sections of a note, map pins | open |
| Search by tag (`#suspect` in Cmd K, `ned list --tag`) | done for notes |
| Borrow what is interesting from Lorewright | ongoing, see below |
| A small filter icon in place of rows of chips | done |
| Clean, minimal UI like Zed. Quiet timeline. This is a standing rule. | done for now; keep |
| Two views of the codex: everything, and only what the prose has shown so far | done: worked out, not copied |
| A character enters the current view only after appearing in the prose | done, rule in `.ned/rules.md` |
| Each alternate timeline has its own codex | done: overrides only |
| Update rules that can be set | done: `.ned/rules.md` |
| Jobs that check conflicts | done: `ned check --all` |
| Storage efficiency; old alternates archived and restored | done: git tags, no archive files |
| Another version control if better | decided: keep git |
| Fast, token-saving queries for agents, with standard addresses | dropped: agents use their own tools and the structure page |
| Scripts in the vault in place of ned commands | done |
| A `rules/` folder for writing rules; lore stays in `world/lore` | done |
| Graph knowledge base (a graph database or embeddings) | dropped: links in memory are enough |
| Compare with Novelcrafter and list what remains | done, see below |
| Facts that change as the story goes (Novelcrafter calls them progressions) | done: a `Chapter, Note, Fact, Now` table |
| Matrix: which person or place is in which scene | done: the Grid |
| Plots and subplots | done |
| Someone can be in a scene without being named, or without the reader knowing | done: `People` and `Unseen` |
| A pipeline for chapters, scene by scene | done as stages; moving a stage in the app is open |
| A git tag for each chapter, to see the codex as it was then | open |
| Popups for links; a popup can open a popup; ⌘O makes it a tab | done |
| Zoom and move maps with pinch and scroll | done |
| Side notes on every file; non-canon files are notes of their subject | done |
| Travel grid of minutes, history tables, month names | done |
| Arc-like popups and swipes | dropped: keep it like Zed |
| Station tables as routes between stops | open |
| Viewers for pictures, sound and video; asset folders tied to notes | done; video plays in Quick Look |
| Video that plays inside the window | open |

## Taken from Lorewright as ideas (MIT, no code copied yet)

| Idea | State |
|---|---|
| Rename a note; every link follows | done |
| One `context` command: all facts of a note in one call, for an agent | done |
| Cmd K shows the matching line of a text search | done |
| Cmd K offers to make the note when nothing matches | done |
| Claims: what is true, who lies, who believes it (good for a mystery) | open |
| Family tree from parents and partners | open |
| Ages on the timeline | open |
| Undo log for every write that ned makes | open |
| Typed queries, such as `person && tag:suspect && home:Pell` | open |

## Proposed by Claude, not yet asked for

| Idea | State |
|---|---|
| Rename a note and repair every link to it | done (command line) |
| Edit mode in the app (cmd-e), then save | done |
| Real map view: click a pin, see travel from it | open |
| Save a view (grouping, tag filter, open tabs) with a name | open |
| "Who knows what at chapter N" view from the Knows lists | open |
| ned is only a viewer: an agent does not know it is used | done |
| Show any file that an agent makes, with syntax highlighting | done |
| Zoom levels for the UI and for Markdown | done |
| Fold a heading | done |
| YAML headers | done |
| Search the names of all files with ⌘K | done |
| Zoom the terminal with the UI | open |
| Edit files, with raw Markdown and highlighting | done |
| Keep the app light: highlight only Markdown, Python and config files | done |
| Custom calendars | done |
| A templates folder with standard files that the app knows | done |
| Docs for agents on what is computed from the files | done: `guide/` |
| A quick checkpoint command that commits all changes | done: ⌥⌘S and `ned checkpoint` |
| Automatic checkpoints and restore | done |
| Rename and delete inside the app | done |
| Open the last folder | done |
| Jujutsu | not now: plain git checkpoints instead |
| Themes: One, macOS Classic, Dracula and your own files | done |
| Zed-like pickers, git panel, fonts and Markdown layout | done |
| Stage one file, stash and push from the git panel | done |
| Git graph, and a timeline that looks like it | done |
| Links in a soft white, underlined only on hover | done |
| Graphs you can drag, zoom and point at, like Obsidian | done |
| The map as a graph: true places, distances on the lines | done |
| Guide lines in the tree, hints with shortcuts | done |
| Graph physics like Obsidian: repulsion, springs, gravity by links | done |
| Settings panel and command list | done |
| Search that remembers, with related notes | done |
| Tabs that come back, closed tabs that reopen, more shortcuts | done |
| Search and arrow keys in every title bar menu | done |
| File icons in the tree, with the arrow at the far left | done |
| Your own icons and colours, saved in `.ned`, searchable | done |
| A tag guide per project, tags for every file | done |
| Filters that differ for each kind | done |
| Drag tabs along a row, between panes and into the bottom panel | done |
| Notes in the bottom panel; close and reopen each bottom tab | done |
| Go to a heading; search opens a note at the match | done |
| Notes keep their place when you change tabs, fold or edit elsewhere | done |
| Word counts for the note and the manuscript | done |
| Drag a tab to the edge of a pane to split it | open |
| A daily word goal | open |
| A full right click menu for files and folders | done |
| Who knows what at a chapter, claims and lies | done |
| Ages on the timeline | done |
| Drag a tab to an edge to split | done |
| Saved views | done |

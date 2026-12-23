# ned: project plan

ned is a fast, local world navigator for novelists. It feels like a code editor, but for a novel. You read a chapter, point at a name, and move through your world: people, places, objects, arcs, plans, events, maps and history. It is a native app for macOS only, written in Rust with GPUI.

Plan date: 2026-12-23. Status: plan and sample world only. No code exists yet.

**Evidence marks**

- **[V]** Verified. The source is in section 21.
- **[U]** Not verified. It is an estimate or a belief.
- No mark: a design decision or an opinion.

---

## 1. Summary

1. **The first versions are a viewer.** Your files are written by you, in your own editor, or by an agent in the terminal. ned shows them. Text editing in ned comes late. Section 3 lists the few things that ned can write before that.
2. **The main action is one move.** Point at a name to see a card. Click to open it. From there, go to linked plans, places, objects, lore and chapters. Go back with one key.
3. **Fast, local and quick is the first requirement.** No account, no server, no network. Section 4 has speed limits, and a build that breaks them fails.
4. **Your files stay plain Markdown.** ned needs no frontmatter and no template.
5. **Decision: build ned, and borrow parts of Lorewright.** Lorewright is a very similar MIT app on the same UI library. ned starts as a new project and copies chosen files, with credit. It is not a fork. Sections 5.5 and 18.5 say why.
6. **The viewer removes the largest risk.** The `gpui-kit` library already shows Markdown, tables and inline names with hover cards. We do not need a custom text editor for version 1.
7. **Three panels, like a code editor.** A tree on the left, previews in the middle, links and git on the right. A bottom panel holds the terminal, the timeline and travel.
8. **The agent writes, ned renders.** Every feature reads plain Markdown in a known format, so an agent can manage all of it. A `ned` command gives the agent the same answers that the app shows.
9. **Maps, travel times, timeline and checks** come from ordinary tables in your notes.
10. **Personal use comes first, public later.** The licence is Apache-2.0, with only permissive dependencies.

---

## 2. What "helps create good worlds" means

A good world is one you can hold in your head, and one that does not contradict itself. ned helps with four things.

| Need | What ned does |
|---|---|
| **Recall** | Any fact is one hover or one click from the sentence that uses it. |
| **Connection** | It shows what touches what, and what touches nothing. |
| **Consistency** | It finds impossible journeys, date conflicts and broken links. |
| **Growth** | It shows the gaps: places with no people, names with no note, plans with no scene. |

ned does not judge or invent. It shows facts, and every fact has a link to the line it comes from.

### Non-goals

- No cloud, accounts, telemetry, sharing or real-time co-writing.
- No tools for running tabletop games, such as dice, sessions or player secrets.
- No map painting. Draw the map elsewhere. ned pins and reads it.
- No Vim mode in ned. A program in the terminal can do what it wants.
- No forced templates, frontmatter, index files or status fields.
- No plugin system at first.
- macOS only.
- No AI inside ned: no chat panel, no model, no keys. Agents run in the terminal, or outside ned.

---

## 3. Rules that do not change

1. ned works fully offline. The app opens no network connection. A test proves this. Two things can use the network, and only when you start them: a program in the terminal, and `git` for fetch, pull and push.
2. Files on disk are the truth. The index is only a cache, and you can delete it.
3. **Until M6, ned does not change the text of your notes.** It can write only the things in the table below, and only after your click or command.
4. ned puts no cache, config or index into your folders.
5. ned follows `.gitignore`. A folder that you exclude is never read, searched or shown.
6. Text in a note is data. It can never start a command. ned never types into the terminal by itself.
7. Every value that ned computes shows its sources. An estimate is always marked as an estimate.
8. If ned cannot read a table row, it says so in the Checks list. It never drops a row in silence.

**What ned can write**

| Action | What changes on disk | Milestone |
|---|---|---|
| Commit, new branch at the current commit, fetch, push | The git repository only. Note text stays the same. | M3 |
| Bookmark a travel time | One row in one Markdown file, `Travel Bookmarks.md`. ned shows the row first. | M4 |
| Restore an old version, switch branch, pull | **Note text on disk** | M6 |
| Edit, new note, move a pin, rename | **Note text on disk** | M6 |

Before M6 you can still restore, switch and pull with `git` in the terminal. ned then shows the result.

---

## 4. Speed limits

These are requirements, not hopes. They are my proposed numbers, and M0 tests if they are possible. **[U]**

**Test worlds** (made by a script from invented words)

| Size | Notes | World text | Manuscript |
|---|---|---|---|
| Small | the sample world | about 1,000 words | 2 chapters |
| Medium | 500 | 1 million words | 200,000 words |
| Large | 5,000 | 5 million words | 1 million words |

**Reference machine:** a base Apple M4 with 16 GB of memory. All values are for a release build, at the 95th percentile.

| Action | Medium | Large |
|---|---|---|
| Start to a usable window | 0.5 s | 1 s |
| Start to a complete index, no cache | 1 s | 5 s |
| Start to a complete index, with cache | 0.3 s | 1 s |
| Open an entry | 50 ms | 50 ms |
| Peek card, after the hover delay | 30 ms | 50 ms |
| Back or forward | 30 ms | 30 ms |
| Quick open, for each key press | 16 ms | 16 ms |
| Full text search, first results | 50 ms | 150 ms |
| Scroll a long chapter | 120 frames per second | 120 frames per second |
| Pan and zoom a map: 4,000 by 4,000 pixels, 500 pins | 120 frames per second | 120 frames per second |
| Local graph: 60 nodes, layout and first draw | 50 ms | 50 ms |
| Local graph: animation | 120 frames per second | 120 frames per second |
| Open or filter the tree | 16 ms | 16 ms |
| Right panel follows a new focus | 50 ms | 50 ms |
| Terminal: key press to screen | 16 ms | 16 ms |
| Terminal: 100 MB of fast output | the other panels stay smooth | the other panels stay smooth |
| A `ned` command, with a warm cache | 0.3 s | 1 s |
| World graph: pan and zoom | 60 frames per second, 500 nodes | 60 frames per second, 2,000 nodes shown |
| Travel answer | 16 ms | 50 ms |
| A file changed on disk shows in ned | 200 ms | 200 ms |
| Memory, without programs in the terminal | 300 MB | 600 MB |
| Processor use when idle | about 0% | about 0% |

**How we reach them**

- The window opens first. The index fills behind it, starting with the last open entry.
- All parsing, search and layout run off the main thread.
- Long lists and long notes draw only the visible part.
- Peek cards read from the index in memory, never from disk.
- One changed file means one new parse, not a full scan.
- Every action has a timer in the code. A hidden panel shows the values.

---

## 5. Does something like this exist?

**The claim to test:** "Nothing similar and good exists."

**Result: the claim is mostly false.** Similar tools exist, and one of them is very close in both features and technology. I did not find a tool that starts from an unmarked chapter, needs no metadata, and also knows travel times. I read public pages, and for Lorewright its manual and parts of its source. I did not run any of these tools, so I cannot say how good they feel.

### 5.1 The closest tools

| Tool | What it does well **[V]** | The gap for a novelist |
|---|---|---|
| **UniverseView** (Obsidian plugin, free, MIT, version 5.3.1) | The most complete feature list. Maps, routes, travel times, journeys, timelines, invented calendars, family trees, a graph and data checks. It checks chapters for people who move impossibly fast. | It needs Obsidian. It reads structured properties, so each note and chapter needs frontmatter. It is very large. Its author says that AI wrote all of it, with no line-by-line human review. |
| **Lorewright** (free, MIT, Rust, **GPUI and `gpui-kit`**) | The closest to ned. Local Markdown folder, hover cards, quick open, search, back and forward, live editing, nested maps, timeline, own calendar, family trees, a ring graph, "how are these two linked", checks, git history, a command line tool and Rust plugins. It lists names in plain text that have no link. Its own numbers: a full check of 10,275 notes in 28 ms. | Very new: the public repository is five days old. The Mac app is a beta. Typed data lives in YAML frontmatter and `.types/` files. It looks aimed at tabletop worlds as much as at novels. In its manual I found no travel times, no separate manuscript folder, and no clickable unlinked names inside the text. |
| **Chronicler** (free core, Rust and Tauri) | Offline, Markdown files, opens Obsidian vaults, hover previews, link checks. Maps, timelines and a canvas arrived in 2026. An active full-time developer. | The source is visible, but its licence does not allow reuse. I found no travel times or name detection in prose. |
| **Obsidian** with plugins | Fast, mature, huge community. Backlinks and local graph are built in. | You must choose and set up plugins. The Leaflet map plugin is in maintenance mode. |

### 5.2 Other tools

| Tool | What it does well | The gap for a novelist |
|---|---|---|
| **World Anvil** | The largest feature set: maps, timelines, family trees. **[V]** through search results only; its site blocked my reader. | An online service with paid tiers. |
| **LegendKeeper** | Nested maps with pins, timelines, automatic links, clean design, offline mode with later sync. **[V]** | A web app, 9 USD per month. Made mainly for game worlds. |
| **Kanka** | Characters, places, relations, calendars, maps and timelines. Free core. **[V]** | A web service for game campaigns. |
| **Campfire** | Modules for people, maps, timelines, calendars and manuscript. **[V]** | Its own storage. The page I read says nothing about Markdown files. |
| **Aeon Timeline** | A mature timeline for stories, with story order and date order. Works with Scrivener and Ulysses. **[V]** | Time only. No world wiki or map that I found. |
| **Plottr** | Visual plot lines, story bible, templates. **[V]** | Plotting, not worlds. |
| **novelWriter** | Free, open source, plain text, tags and references, active. **[V]** | A writing tool. I found no map, graph or travel feature. |
| **Manuskript** | Free, open source, outline, characters, plots. **[V]** | A writing tool. Same gap. |
| **Chronicle Keeper** | Local, open source, Markdown, maps, timeline, graph. **[V]** | Made for tabletop sessions and recordings. |
| **Cartulary** | One offline HTML file with maps and timelines, MIT. **[V]** | Data lives in browser storage, not in your files. |
| **Tessarios** | Local, Markdown, graph, maps, manuscript. **[V]** | Windows only, and its author has archived it. |

### 5.3 The gap that ned fills

The gap is smaller than expected. It has four parts.

1. **Prose first.** Open a normal chapter with no links and no metadata. The names in it already work. The tools above mostly start from the wiki, not from the chapter.
2. **No setup.** ned reads the folders, links, lists and tables that you already have.
3. **The manuscript can live elsewhere**, for example in iCloud Drive, while the world is in a git folder.
4. **Travel times and scene checks in a native app**, from plain tables. UniverseView has this, but inside Obsidian and with properties.

Native speed alone is **not** a gap, because Lorewright is native too.

### 5.4 Where ned would lose

- Fewer features than World Anvil, UniverseView or Lorewright, probably for a long time.
- No mobile app, no sharing, no web view, no co-writing.
- macOS only.
- No community, no templates, no plugins.
- Name detection makes mistakes. Explicit metadata does not.
- Obsidian can already do quick open, backlinks and a local graph.

### 5.5 What this means for version 1

**The decision: build ned.** It is made for personal use first, and because building it is worth doing for itself. It does not need to beat the other tools. It needs to fit one way of working.

| Path | Result |
|---|---|
| Use Lorewright and add plugins | Not chosen. Useful, but not your own app. |
| Fork all of Lorewright | Not chosen. See section 18.5. |
| **Start ned fresh, and borrow parts of Lorewright** | **Chosen.** |
| Start fresh and borrow nothing | Not chosen. It would repeat good, tested work. |

Still open the sample world in Lorewright for an hour. The purpose is to learn what feels good and what does not, not to decide again.

**Keep the scope small:**

- Build first what the others do not: **navigation from plain prose, with no setup**.
- Do travel times and checks well, but simple. UniverseView has far more map tools. Do not chase it.
- Leave out map drawing, family tree charts, image galleries, templates and game tools.

---

## 6. The world model

### 6.1 Sources

A **world** in ned is a list of folders. Each folder has a job.

| Source | Example | Default |
|---|---|---|
| World | A folder of notes, often in git | Read, index, link |
| Manuscript | A folder of chapters, maybe in iCloud Drive | Read, find names. Always read-only until you allow edits. |

- The world and the manuscript can be in different places. The sample world has both.
- Links work across sources. A chapter can open a character, and a character lists its chapters.
- All files are Markdown. ned reads `.md`, and also `.txt`.
- **iCloud Drive.** macOS can keep a file only in the cloud. The system marks such a file with the `SF_DATALESS` flag. **[V]** in the macOS SDK. ned checks this flag first. It shows "not on this Mac" and does not start a download, because reading the file would do so. **[U]** You download it with one click, through macOS. macOS may also ask you to allow access to the folder. **[U]**
- If a source is missing, ned shows its last known entries as "not available". It does not report hundreds of broken links.

### 6.2 Entries and kinds

- An **entry** is one Markdown file. Its name is the file name.
- Its **kind** comes from its folder: person, place, object, lore, arc, plan, event, alternate, map, chapter, reference, or other.
- On first open, ned guesses the kind of each folder from its name. It shows one page, and you correct it once.
- You can add your own kinds, such as "ship" or "god", with a colour and an icon.
- This setup lives in `~/Library/Application Support/ned/`, not in your folders. You can export it as one file. The `ned kinds` command can read and change it, so an agent does not need the app.

### 6.3 Links and relations

ned reads four levels, from strong to weak.

| Level | How it looks in a note | Result |
|---|---|---|
| Named relation | `- Brother: [[Tobin Dray]]` | An edge with the label "Brother" |
| Table relation | A row with links in it | Edges with the column names as labels |
| Plain link | `She keeps [[The Ninth Bell]] close.` | An edge with no label |
| Mention | `Ilsabet walked to Pell.` | A weak edge, counted |

The rule for a named relation is simple: a line with a short label, a colon, and one or more links. ned accepts any label. You do not need a fixed list.

A few labels have a special meaning. You can rename them in the setup.

| Label | Meaning |
|---|---|
| `Also known as`, `Aliases` | Other names |
| `Part of`, `Located in` | A place inside a place |
| `Born`, `Died`, `Date` | Dates for the timeline and the checks |
| `Home`, `Kept at` | Where someone or something is |
| `Brother`, `Sister`, `Spouse`, `Friend`, `Rival`, `Ally` | Relations that should go both ways |
| `Scale` | The scale of a map |
| `Arc` | The arc that a plan, a scene or an event belongs to |
| `Alternate of` | This note is another version of that note |

Links use the common wiki form: `[[Note]]`, `[[Note|text]]`, `[[Note#Heading]]` and `[[folder/Note]]`. If two notes share a name, ned marks the link as ambiguous and offers both.

### 6.4 Typed data in plain tables

Travel, dates and scenes need numbers. ned finds them in normal Markdown tables, by the column names. The table can be in any note.

**Routes**

```markdown
| From | To | Distance | Way | Closed |
|---|---|---|---|---|
| [[Stonecap Mill]] | [[Hollin Ford]] | 12 | track | |
| [[Stonecap Mill]] | [[Windle Gap]] | 20 | path | Frost, Dark |
```

Optional columns: `Time` (used instead of distance), `One way`, `Notes`.

**Travel modes**

```markdown
| Mode | Speed (km/h) | Hours per day | Ways |
|---|---|---|---|
| Walk | 4 | 8 | road, track, path |
| Boat | 5 | 10 | river |
```

**Calendar:** `Month`, `Days`, and optionally `Season`. A world with no calendar table uses the normal calendar, or plain years.

**Services:** a tram, a ferry or a coach with a timetable.

```markdown
| Service | Mode | From | To | Departs | Takes | Days |
|---|---|---|---|---|---|---|
| Lake ferry | Ferry | [[North Pier]] | [[South Pier]] | 07:00, 12:00, 17:30 | 40 min | not Restday |
| Mill tram | Tram | [[Mill Gate]] | [[Market]] | every 20 min, 06:00-22:00 | 15 min | |
```

Optional columns: `Months`, `Price`, `Notes`. `Days` needs weekday names in the calendar. These places are examples, and are not in the sample world.

**Calendar:** `Month`, `Days`, and optionally `Season`. A second table with the column `Weekday` gives the names of the days, in order. A world with no calendar table uses the normal calendar, or plain years.

**Events:** `Date`, `Event`, `Who`, `Where`. Optional: `Arc`, and `Shown in`, which is the chapter or scene where the reader learns it.

**Scenes:** `Scene`, `Chapter`, `Date`, `Time`, `Place`, `People`. This keeps the chapter itself free of metadata.

**Setups and callbacks:** `Setup`, `Planted in`, `Called back in`. An empty last column means that the callback is still open.

**Travel bookmarks:** `Name`, `From`, `To`, `Modes`, `Leave at`, `Notes`. The time itself is not stored, because ned computes it again when a route changes.

**Pins on a map:** `Place`, `X %`, `Y %`.

Rules:

- A table counts only if its required columns are there. Other tables are normal text.
- Column names can have synonyms. You set them once.
- Units: `km`, `mi`, `days`, `h`. One note cannot mix units in one column.
- A row that ned cannot read goes to the Checks view, with its file and line.
- People who like frontmatter can use it. ned reads `aliases` and simple `key: value` pairs, but never asks for them.

### 6.5 Arcs, plans, events and alternates

These are full kinds, like people and places. Each one has an icon, a place in the tree, links, search and history.

| Kind | What it is | Where it shows |
|---|---|---|
| **Arc** | A line of story over many scenes | Tree, graph, colour on the timeline |
| **Plan** | An outline, a case, a scene plan | Tree, graph, links from each person in it |
| **Event** | A row in an events table, or its own note | Tree, timeline, graph |
| **Alternate** | Another version of a note or chapter | Tree, under its original. The middle pane can show both side by side. |

- An alternate is a file. A git branch is another way to hold a different version. ned shows both, and does not mix them.
- Alternates and plans are not facts. Checks do not use the scenes and dates in an alternate. Counts leave them out unless you ask.
- The words "canon" and "status" are not needed. The folder decides the kind.

### 6.6 The agent contract

**The agent writes the files. ned renders them.** An agent, such as Claude Code, runs in the terminal panel or in any other terminal. It needs no special connection to ned.

1. **The formats are documented in the world.** An `AGENTS.md` file at the top of the world explains the tables and labels of sections 6.3 and 6.4, with one example each.
2. **ned supplies this text, but does not write it for you.** `ned formats` prints it. You or the agent add it to `AGENTS.md`. ned never overwrites an existing file. This keeps rule 4 of section 3. If your agent reads a different file, point that file to `AGENTS.md`.
3. **The same answers.** The command line and the app use the same code in `ned-core`. A test compares them.
4. **Nothing is only in the app.** Every fact is in a Markdown file. Choices that ned stores outside your folders also have a command.

| Command | Answer | Milestone |
|---|---|---|
| `ned open <folder>` | Opens the app | M2 |
| `ned find <text>` | Entries, headings and text, as in Cmd-K | M2 |
| `ned show <entry>` | Kind, other names, headings, facts with file and line | M2 |
| `ned links <entry>` | Links in and out, with the reason for each | M2 |
| `ned names <chapter>` | Names found, and names that fit two entries. Can store a choice. | M2 |
| `ned check` | All checks, with file and line. Can set one aside. | M2, more checks in M4 |
| `ned kinds` | The kind of each folder. Can change it. | M2 |
| `ned formats` | The text for `AGENTS.md`, and the version of the format | M2 |
| `ned travel <from> <to>` | The trip, each part, and the total. Options: `--by`, `--leave`, `--month`. | M4 |
| `ned events` | Events in world time or reading order, and open setups | M4 |

- Each command has `--json`. An exit code says if a check failed.
- Commands never change note text. They open no network connection.
- `ned check` after each change is the main safety for work by an agent. The text of `ned formats` says so.

---

## 7. Finding names in prose

This is the main feature that makes ned different, so it must be right.

**Steps**

1. Collect names: note names, aliases, and name forms that you add.
2. Offer more. If many links to a note use the display text "Ilsa", ned suggests it as an alias. It does not add it alone.
3. For a person, also use the first and last name, but only as weak names.
4. Search all names in one pass with the `aho-corasick` library. The longest match wins.
5. Check the edges: whole words only, possessive forms, straight and curly quotes, line breaks inside a name.
6. Match capitals. "the Gap" matches, "a gap" does not. A first "the" can be small or capital.

**When a name fits two entries**

ned gives each candidate a reason:

1. You already chose for this chapter.
2. The scene table lists only one of them for this scene.
3. The full name of only one appears earlier in the same scene.
4. No reason found.

For cases 1 to 3, ned shows the best candidate with a dotted line and the reason in the card. For case 4, the card shows all candidates. **ned never picks in silence.** You choose with one key, and ned remembers it for that chapter, outside your files.

**Limits, stated in the app**

- ned finds names, not pronouns or descriptions.
- "No match" never means "not in this scene". The text says "no name found".
- You can turn detection off for one entry, one name or one chapter.

**In the sample world:** "Tobin" fits Tobin Dray and Tobin Farrow. The scene table settles both uses. "Tob" fits only one.

---

## 8. Main screens

The sketches use the sample world. The git texts and the setup are invented for the sketch. In the status bar, short words stand for icons.

### 8.1 The whole window

```text
+--------------------------------------------------------------------------------------------+
| <  >   Quern Hills / main                                              Search  Cmd-K       |
+-------------------------+----------------------------------------+-------------------------+
| ALL                     | [01 The Empty Loft] [Ilsabet Dray]     | [Links] Git [File] Proj.|
| v Characters            | characters > Ilsabet Dray > Backstory  | ------------------------|
|   v Ilsabet Dray        |                                        |       Missing Bell      |
|     # Summary           | Ilsabet Dray                           |            |            |
|     # Backstory         | also: Ilsa, the Miller of Stonecap     |   Tobin -- O -- Bell    |
|     # Knows             |                                        |            |            |
|     Places              | Backstory                              |       Stonecap Mill     |
|       Stonecap Mill     | Her mother kept the mill through The   | [open as a tab]         |
|     Arcs and plans      | Still Year and never spoke of it.      |                         |
|       The Missing Bell  |                                        | SEEN IN                 |
|     Objects             | Knows                                  |   01 The Empty Loft   2 |
|       The Ninth Bell    | - The Ninth Bell is missing.           |   02 Weight of Brass  2 |
|     Events              | - She does not know who opened         |   Scene Plan          4 |
|       187 Still Year    |   the bell loft.                       |                         |
|   > Maud Quillon        |                                        | CHECKS (2)              |
|   > Tobin Dray          |                                        |   ! Journey, 15 Shear   |
| > Places                |                                        |   ! Date, year 187      |
| > Objects               |                                        |                         |
+-------------------------+----------------------------------------+-------------------------+
| Terminal | Timeline | [Travel]                                                       v     |
| From [Stonecap Mill]  To [Tarn Abbey]  Leave [06:00]    walk + boat   7.4 h   [Bookmark]   |
+--------------------------------------------------------------------------------------------+
| [=] Ch Pl Ob Ar Ev  |  2 checks                       Term Time Travel  |  Links  Git main |
+--------------------------------------------------------------------------------------------+
```

**The feel.** Like Zed: compact rows, thin borders, few colours, no large buttons, no cards in the main layout. Fast, quiet and clean. Light and dark themes follow macOS.

- **Tabs** at the top of each pane. Under them is one **path line**: folder, entry, heading. Each part is a button.
- **The status bar** at the bottom holds all panel buttons. Left: the tree filters. Right: the bottom panel, Links and Git. A button shows or hides its panel.
- **Icons** are from the Lucide set. `gpui-kit` already includes 1,818 of them. The licence is ISC, and MIT for the older part. **[V]** We use one icon for each kind, in the tree, tabs, search and graph.
- Each kind also has one colour. Icon and colour always go together, so colour alone never carries the meaning.
- The layout is ours to build with the panes, tree, tabs, path line and status bar of `gpui-kit`. **[V]** These parts exist. We take no code, icons or theme from Zed.

### 8.2 Left panel: one tree

There is one tree, not one panel for each kind. The status bar buttons filter it: **All, Characters, Places, Objects, Arcs and plans, Events**. "All" also shows lore, maps, alternates, chapters and reference notes.

An entry opens into two parts, always in this order:

1. **Its headings**, marked with `#`. They come from the Markdown file. A click goes to that heading.
2. **Its links**, in groups: people, places, arcs and plans, objects, events, chapters. ned computes them. Each has its kind icon.

- The tree never repeats without end. A linked entry inside a group has no children there. A click opens it, and "Show in tree" moves to its real position.
- Long groups show eight rows, then "12 more".
- Right-click an entry: open beside, show on map, show on timeline, travel from here, open graph.

### 8.3 Middle: previews

- Each tab is a rendered Markdown preview, or another view: map, timeline, graph, checks.
- Split left and right, or up and down. Drag a tab to move it.
- Names in text have a thin underline in the colour of their kind. Hover for the card, click to open. One key hides all underlines for clean reading.
- A date in the text can open the timeline. A place can open the map.
- A single click in the tree opens a temporary tab, with its title in italics. A double click keeps it.

### 8.4 Right panel: two switches

| | **File**: follows the focused tab | **Project**: stays still |
|---|---|---|
| **Links** | Local graph, seen in, checks for this file | World graph, all checks |
| **Git** | Word changes, file history, branches where this file differs | Changes, commit, history, branches, push state |

- "File" follows the last focused tab in the **middle**. A click in the terminal, the tree or the right panel does not change it.
- For a map or timeline tab, "File" shows the note behind it. If there is none, the panel says so.
- The Git button in the status bar opens this panel in Git mode, and shows the branch.
- The panel is narrow. So it shows one step of the graph, with at most about 20 nodes. "Open as a tab" gives the full graph of section 11.

**Git, File.** Click an old version. The middle pane shows it, with the words that changed. Another click returns to now.

```text
+----------------------------------------+--------------------------------------+
| characters > Ilsabet Dray  (last week) | Links [Git]        [File] Project    |
|                                        | -------------------------------------|
| Summary                                | CHANGES IN THIS FILE                 |
| Keeper of the [-old-] {+highest+} mill |   +1 word  -1 word   not committed   |
| in the hills. She counts things when   |                                      |
| she is afraid.                         | HISTORY                              |
|                                        |   today      Change the mill         |
| Backstory                              | > last week  Add her mother          |
| {+Her mother kept the mill through The |   last month First version           |
| Still Year and never spoke of it.+}    |                                      |
|                                        | DIFFERENT ON BRANCHES                |
| [Now] [Side by side] [Words changed]   |   alt-ending     12 words            |
+----------------------------------------+--------------------------------------+
```

**Git, Project.**

```text
+--------------------------------------------------+
| Links [Git]                    File [Project]    |
| world   main   2 to push                 [Push]  |
|                                                  |
| CHANGES                                          |
| [x] M  characters/Ilsabet Dray      +1 -1 words  |
| [x] A  places/Old Weir              +40 words    |
| [ ] M  reference/Routes             1 row        |
| Message [ Add the old weir               ]       |
| [Commit 2 files]                                 |
|                                                  |
| HISTORY              BRANCHES                    |
| today  Change mill     * main                    |
| last week  Add mother  alt-ending                |
+--------------------------------------------------+
```

If the world and the manuscript are two repositories, a selector at the top changes between them. A source with no repository says "no history".

### 8.5 Bottom panel

Cmd-J opens and closes it. It has three tabs: **Terminal, Timeline, Travel**. Drag its edge to make it larger. Timeline can also open as a tab in the middle. Maps open in the middle, because they need height.

```text
+------------------------------------------------------------------------------------------+
| Terminal | [Timeline] | Travel      Arc [all]    People [Ilsabet, Tobin]    [Open as tab]|
|                                                                                          |
| WORLD TIME     187          13 Shear      14 Shear            15 Shear                   |
| (it happens)    o             o            o     o             o      o                  |
|               Still Year   bell taken    loft   gate       breakfast  lake               |
|                                .           |     |             |      |                  |
| READING ORDER                  .         01.1   01.2          02.1   02.2                |
| (reader learns)                .           o     o             o      o                  |
|                                .           S.....................>....C?                 |
|                                                                                          |
| S = setup: nine hooks, eight bells     C? = callback, still open                         |
+------------------------------------------------------------------------------------------+
```

### 8.6 Map

```text
+----------------------------------------------------+----------------------------------+
| [Map of the Quern Hills]                           | TRAVEL                           |
| Month [Shear]   Show [x] routes  [x] people        | From Stonecap Mill               |
|                                                    | To   Tarn Abbey                  |
|   Stonecap Mill o . . . . . o Windle Gap           | By   walk + boat                 |
|                  \          |  \                   |                                  |
|                   \         |   o Tarn Abbey       | 7.4 hours, 1 day                 |
|        Hollin Ford o~~~~~~~~|~~~                   |   12 km track, walk   3.0 h      |
|                      \      |                      |   22 km river, boat   4.4 h      |
|                       \     |                      |                                  |
|                        o Pell                      | On foot: 8.75 h, 2 days,         |
|                          . The Tin Goose           | by Windle Gap                    |
+----------------------------------------------------+----------------------------------+
```

### 8.7 Checks

```text
+----------------------------------------------------------------------------------------+
| [Checks]                                                  5 open    0 set aside        |
| ! Journey   Ilsabet Dray: The Tin Goose 09:00 to Tarn Abbey 12:00.                     |
|             She has 3 h. The fastest trip needs 5.63 h.            [Scene Plan]        |
| ! Date      Ilsabet Dray is in an event in 187. Born in 188.       [Timeline]          |
| ? Link      "Old Weir" has no note.                                [Hollin Ford]       |
| ? Relation  Tobin Farrow has rival Maud Quillon. Not the other way.                    |
| i Alone     Weather Rhymes has no links in or out.                                     |
+----------------------------------------------------------------------------------------+
```

---

## 9. Walkthroughs

**A. "Who was this again?"**

1. You read chapter 1 and see "the Warden".
2. Hold the pointer on it. The card says Tobin Farrow, toll warden of Pell.
3. Click. His entry opens. In the tree, under Objects, you see The Toll Ledger. Click it.
4. "One page is cut out." In the tree, under Arcs and plans, you see The Missing Bell. Click it.
5. Press Back three times. You are at the same line of chapter 1.

**B. "Can she get there in time?"**

1. In chapter 2, the right panel shows a warning under Checks.
2. Click it. The Travel tab opens with both places and the fastest route. From M5, the map shows it too.
3. She has 3 hours. She needs 5.63.
4. You decide: move the scene, change the date, or make the mystery part of the story. You can then set the warning aside with a note.

**C. "What touches this object?"**

1. Press Cmd-K, type `o bell`, press Enter. The Ninth Bell opens.
2. The right panel shows its local graph: where it was made, its keeper, lore and one plan.
3. Turn on mentions. Chapter 2 appears.

**D. "What did I change?"**

1. Open an entry, and click the Git button in the status bar. The switch is on File.
2. Move along the versions. The middle pane shows the words added and removed.
3. Change the switch to Project. Choose files, write a message, and commit.

**E. "Let the agent do it."**

1. Press Cmd-J, and start your agent in the terminal.
2. Ask: "Add a ferry from Hollin Ford to Tarn Abbey, three times a day."
3. The agent reads the format in `AGENTS.md`, adds one row, and runs `ned check` and `ned travel`.
4. The Travel tab shows the ferry within 200 ms. The Git panel shows one changed row.

**Keys**

| Key | Action |
|---|---|
| Cmd-K | Search everything |
| Cmd-J | Show or hide the bottom panel |
| Cmd-\ | Split the pane to the right. Cmd-Shift-\ splits down. |
| Cmd-[ and Cmd-] | Back, forward. Keeps the scroll position. |
| Cmd-Shift-F | Search in all text |
| Click, Cmd-click | Open, open beside |
| Tab, Shift-Tab | Next or previous name, in a preview |
| Space | Show the card of the selected name, in a preview |
| Cmd-E | Open in your own editor. From M6: edit here. |

- There are no single-letter commands, because the terminal and later the editor need all letters.
- Cmd-K clears the screen in many terminals. In ned it always opens the search. Ctrl-L clears the terminal.

---

## 10. Quick open and search

- **Cmd-K** finds entries, aliases, headings, maps, scenes and commands in one list. Aliases show their entry: "Ilsa, Ilsabet Dray".
- The order uses match quality first, then how often and how recently you opened it.
- **One letter and a space limits the search:**

| Type | Finds |
|---|---|
| `c ` | Characters |
| `l ` | Locations |
| `e ` | Events |
| `o ` | Objects |

- So Cmd-K, `c`, space, `ils` opens Ilsabet. The letter becomes a small label in the box, and Backspace removes it. All other text searches everything, chapters also.
- **Search** covers all text. Results are grouped by kind, with the sentence. For a medium world, a direct scan of the text in memory may be fast enough. **[U]** M0 measures this. If it is not, add a small index.
- **Backlinks** are on every entry page. Name mentions without a link are in their own group.

---

## 11. Graphs

A graph of a full world is pretty, but hard to use. So the local graph is the main one.

| | Local graph | World graph |
|---|---|---|
| Question | "What is near this?" | "What shape is my world? What is cut off?" |
| Size | One to three steps, at most about 60 nodes | Up to about 2,000 nodes |
| Layout | Rings. The entry is in the centre. Each kind keeps its own sector. | Forces, computed in the background |
| Where | Right panel, Links and File. Larger as a tab. | Right panel, Links and Project. Larger as a tab. |
| Milestone | M3 | M3 for up to 500 nodes. M7 for 2,000. |

**Decisions**

- **The local layout is fixed, not animated chaos.** The same entry always gives the same picture. You can learn it.
- If there are more than 60 nodes, ned shows the strongest links and "+23 more". It says what it left out.
- In the narrow right panel, the local graph has one step and at most about 20 nodes.
- Filters: kind, arc, relation label, link strength, chapter range, and one path. "How are these two connected?" shows the shortest path.
- **Chapter limit.** "Up to chapter 5" shows only links that the reader has seen by then.
- The world graph starts grouped by kind or folder. Groups open when you zoom in. Positions are saved, so the picture does not change on each start.
- Every edge can tell you why it exists.

**In GPUI [V].** GPUI has a `canvas` element and can paint paths, boxes and images. `gpui-kit` has no graph component, so we write this. The local layout is a small piece of code. For the world graph, use a simple force layout with a grid or tree for speed. The available force layout crates are small or old, so I would write our own.

---

## 12. Maps

**Kind 1: your picture with pins. (M5)**

- A map is a note with an image: SVG, PNG or JPEG.
- **Pins from an SVG.** If a shape in the file has an `id` that matches a note name, it is a pin. For example, `id="tarn-abbey"` is the note Tarn Abbey. The `usvg` library can find a node by its id and give its position. **[V]** in its documentation.
- **Pins from a table.** For any image, use the pins table from section 6.4.
- Click a pin to peek or open. Click "Show on map" in a place to go the other way.
- A place can be on many maps. A map can link to a more detailed map.
- Routes draw as lines between pins. With a scale, ned can also measure a straight line. It marks that value as an estimate.
- Later, in M6: drag a pin, and ned writes the row in the table.

**Kind 2: a diagram from data. (M7)**

- If you have routes but no picture, ned can draw a simple diagram of places and roads, like a metro map.
- It is a diagram, and its label says so. It is not a map of the land.

**In GPUI.** Images and SVG files draw natively. **[V]** GPUI turns an SVG into pixels, so a deep zoom needs a new picture at the new size. ned shows the old one until the new one is ready. For very large images, cut the picture into tiles. M0 tests the canvas with one map picture. M5 starts with the test for deep zoom.

**Not planned:** painting land, borders, fog, 3D or terrain.

---

## 13. Travel times

All transport is inside the invented world: walking, horse, tram, ferry, or your own. ned uses no real map or travel service.

**Input:** the routes, modes and services tables of section 6.4.

**How it works**

1. Routes make a network of places.
2. For each route, ned takes only the modes that can use that way. A cart cannot use a path.
3. The time is the distance divided by the speed. If the row has a time, ned uses that instead.
4. ned finds the fastest chain of routes. You can also ask for the shortest.
5. **Services.** With a leaving time, ned adds the wait for the next departure. The answer is the earliest arrival. With no leaving time, it shows the time without waits, and the longest possible wait.
6. Days: each part uses a share of a travel day. 3 hours of an 8-hour walking day and 4.4 hours of a 10-hour boat day use 0.82 of a day, so the trip takes 1 day.
7. A route that is closed in the chosen month is left out. A service that does not run on that day is left out.
8. A place with no routes uses the place it is part of. The Tin Goose uses Pell. The answer says so.

**The answer** always shows each part, its row in the table and the total. If there is no route, ned says "no route in your data". It does not guess. With a map scale, it can offer a straight-line estimate, marked as such.

**From here.** The Travel tab starts from the current location:

1. The place that you have open, or
2. the place of the scene that you read, from the scenes table, or
3. the last place that you used.

ned shows which one it chose. You can change it. It then lists the time to places near it, and you choose one or type any other.

**Bookmarks.** Save a trip that you use often, such as "Mill to Abbey, by boat". It is one row in `Travel Bookmarks.md`, so an agent can also write it. ned computes the time again on each change, and shows if it is different from before.

**Also**

- "How far can one get from here in a day?" shows a list of places. From M5, also on the map.
- `ned travel "Stonecap Mill" "Tarn Abbey" --by walk,boat` gives the same answer.
- The journey check in section 15.

**Not planned:** tired people, weather, delays, or a change of horse. You can write your own time in a row.

---

## 14. Timeline

The timeline has **two lines**:

| Line | Question | Order from |
|---|---|---|
| **World time** | When did it happen? | The dates in events, scenes, `Born` and `Died` |
| **Reading order** | When does the reader learn it? | Chapter and scene order, and `Shown in` |

- A thin line joins the two marks of one scene or event. Crossed lines show flashbacks and late reveals.
- An event with no `Shown in` has no mark in reading order. The reader does not know it yet, or you did not say.
- **Setups and callbacks sit on reading order**, because they are about the reader. A curve joins them. An open setup has an open end.
- Chapter order comes from the file order in the manuscript folder: `01`, `02`, and so on. Scenes follow the order in the chapter.
- Arcs give the colour. Filter by arc, person, place or kind.
- Plans can also show, as empty marks. Alternates never show together with the normal scenes. You choose one or the other.
- Your own calendar works: any months, any lengths.
- A date can be a year, a month and year, or a full date with a time. ned keeps a vague date vague. "187" means some time in 187.
- Choose a date to see ages at that time.
- Click a mark to open the scene, event or note at that line.

---

## 15. Checks

Checks are notices, not errors. They never block you. You can set one aside with a reason. That choice is kept outside your files, and `ned check` knows it too. The check returns if the facts change.

The link and name checks arrive in M2. The checks with dates and travel arrive in M4.

| Check | Rule | Certain or possible |
|---|---|---|
| **Impossible journey** | The time between two scenes of one person is shorter than the fastest trip by any mode, with no rest. Waits for a service count when both scenes have a time. | Certain, for your data |
| **Two places at once** | One person is in two scenes at the same time in places that do not contain each other. | Certain, if both have a time |
| **Date conflict** | An event before birth or after death. | Certain, if the dates are exact enough |
| **Broken link** | The target note or heading does not exist. | Certain |
| **Ambiguous link or name** | Two entries fit. | Certain |
| **One-way relation** | A has sister B, but B does not name A. | Possible |
| **Alone** | No links in or out. | Possible |
| **Name with no note** | A capitalised name appears three or more times, with no entry. | Possible |
| **Unused** | An entry that no chapter or plan names. | Possible |
| **Plan with no scene** | A plan that no scene row or chapter uses. | Possible |
| **Callback too early** | A callback comes before its setup in reading order. | Certain |
| **Open setup** | A setup has no callback yet. | Possible |
| **Old bookmark** | A bookmark names a place or service that no longer exists. | Certain |
| **Shorter than a straight line** | A route is shorter than the map distance. | Possible |
| **Unread row** | A table row that ned cannot read. | Certain |

**Vague data gives fewer warnings, not false ones.** If two scenes have dates but no times, ned warns only if the trip is impossible at every possible time.

A small **world summary** shows counts and gaps: places with no people, people with no home, plans with open questions, and entries that you have not opened for a long time.

---

## 16. Git

ned is useful with no git. If a source is a git repository, the right panel has a Git mode. Section 8.4 shows it.

**M3: look**

- **File:** history of a note, with words added and removed. Prose often has one paragraph on one line, so a line diff does not help.
- **File:** branches where this note is different.
- **Project:** changes that are not committed, grouped by kind: 3 people, 1 place, 2 chapters. Also history, branches, and how many commits are not pushed.

**M3: write to the repository**

- Commit chosen files with your message. ned adds no text of its own.
- Make a new branch at the current commit.
- Fetch and push, only when you press the button. Git uses the network here, not ned.
- None of these changes the text of a note on disk. So they agree with rule 3 of section 3.

**M6: write to your files**

- Restore an old version, switch to another branch, and pull. These **do** change note text on disk. They wait for the safe saving of section 17.
- Before that, an old version has a "Copy text" button.

**Always**

- A list of allowed remotes for each source, so private work cannot go to the wrong place.
- No force-push, no history changes, no automatic commit or push.
- Your git hooks run as normal. If one stops a commit, ned shows its message.

**Engine:** run the installed `git` program. It uses your SSH setup and rules as they are. The pure Rust library `gix` does not yet have push in its status list. **[V]**

---

## 17. Editing: what the first versions have, and what comes later

**Honest answer: M1 to M5 have no text editing.** Cmd-E opens the file in your own editor, at the same line. From M2, an editor or an agent can also run in the terminal panel. ned sees each change in about 200 ms and updates.

| Step | What | Milestone |
|---|---|---|
| 0 | Open in your editor. ned follows the change. | M1 |
| 1 | Source editor in ned: visible Markdown marks, spelling, find, names underlined, link completion | M6 |
| 2 | Small edits from the view: new note from a name, add an alias, add a relation, add a route, move a pin. Each shows its text change first. | M6 |
| 3 | Rename an entry with all its links, as one step with one undo | M6 |
| 4 | Live preview while you type | After M6, if wanted |

**How this avoids a dead end**

1. The core works on **text and byte positions**, not on what is on the screen. The viewer and an editor use the same names, links and tables.
2. Every fact keeps its file, position and version. An edit is then "replace these bytes". It never rebuilds a note from data.
3. The `gpui-kit` source editor is in the same library as the viewer. It has syntax colours, find, text marks and a hook for spelling. **[V]** So step 1 adds a component that we already ship.
4. Step 4 now has a good model. Lorewright has a live mode built on the same `gpui-kit` editor. It draws every block as a preview, except the block with the cursor, which shows the source. **[V]** in its source. The file text stays exact, because one normal editor holds the whole note. The second choice is `zorite-editor` (MIT), but it is built for another GPUI version.
5. Avoid Zed's own editor. It is GPL and needs 88 other Zed crates. **[V]**

**Safe saving, from M6:** save only your change, never reformat. Write to a temporary file, then rename. Check the file on disk first, and if another program changed it, show both versions. Keep a recovery copy outside the folder. The travel bookmark of M4 already uses this method for its one file.

---

## 18. Architecture

### 18.1 Crates

```text
ned/
  crates/
    ned-app/    the app: window, panels, previews, graph, map,
                timeline, terminal view, keys
    ned-core/   no GUI: sources, Markdown, entries, names, tables,
                index, search, travel, calendar, checks, git
    ned-cli/    the `ned` command
  sample-world/ the public example and test fixture
```

Files from Lorewright sit in a `borrowed/` folder inside the crate that uses them.

Three crates are enough. `ned-core` must not depend on GPUI. The command proves this, and makes tests simple.

- The app is `Ned.app`. The command is `ned`, and it is inside the app.
- The terminal panel puts this command first in its `PATH`. So it works there with no installation, for you and for an agent.
- The command does not need an open app. It reads the files and the same cache. Two programs can use the cache at the same time.

### 18.2 Parts **[V]** for versions and licences

| Part | Choice | Licence |
|---|---|---|
| UI | `gpui` 0.3.0 | Apache-2.0 |
| Components | `gpui-kit` 1.1.0: panes, tabs, tree, path line, status bar, lists, tables, command list, hover cards, diff view, Markdown view, source editor | Apache-2.0 |
| Markdown positions | `pulldown-cmark` 0.13 | MIT |
| Name search | `aho-corasick` 1.1 | MIT or Unlicense |
| File watching | `notify` 9.0 | CC0-1.0 |
| Map ids | `usvg` 0.51 | Apache-2.0 or MIT |
| Terminal logic | `libghostty-vt` 0.2.2, over Ghostty's own library. See section 18.6. | MIT or Apache-2.0. Ghostty is MIT. |
| Programs in the terminal | `portable-pty` 0.9 | MIT |
| Icons | Lucide, through `gpui-kit-assets` | ISC, and MIT for the older icons |

`gpui` is before 1.0, and releases can break its API. Pin exact versions of `gpui` and `gpui-kit`, and update both together.

**No Xcode needed for the UI [V].** I built a small `gpui-kit` app on an Apple M4 with only the Command Line Tools, through the `runtime_shaders` feature. A cold debug build took 76 seconds. I did not open its window.

### 18.3 The reading view

`gpui-kit` has a `TextView` for Markdown. It has tables, images, selection, custom link clicks, range highlights and "scroll to this position". Its scrolling mode draws only the visible blocks. An official example turns special links into inline mentions with hover cards. **[V]** in the source.

So ned works like this:

1. Read the file and find the links and names.
2. Make a copy **in memory** in which each name is a special link, such as `[Ilsabet](ned:...)`.
3. Keep a table that maps positions in the copy to positions in the file.
4. A small plugin draws these links and their cards.

The file on disk does not change. If many inline elements are slow, use the second way: draw range highlights, and use the view's hit test to find the name under the pointer. **[V]** Both functions exist. M0 measures both.

### 18.4 Data flow

```text
 folders --> watcher --> parse one file --> index in memory --> views
 (ned reads)                                  |     |
                                      names, links, tables
                                              |
                          tree, travel, timeline, checks, graph
                                              |
                              the app  and  the `ned` command
                                              |
                              disk cache (safe to delete)
```

- Each result carries a version number. The app drops results for old text.
- The disk cache is only for a fast start. It uses file size, time and a content hash.

### 18.5 What to borrow from Lorewright

I read the source at commit `85e2f05` (2026-12-23). I did not build or run it. All counts are from that commit. **[V]**

**Recommendation: start ned fresh, and copy chosen files. Do not fork.**

| | Fork the whole app | Fresh, with borrowed parts |
|---|---|---|
| Start | A full app on the first day | An empty window |
| Size | About 145,000 lines of Rust in 69 crates | Only what ned uses |
| Data model | One vault. Types in frontmatter and `.types/`. | Folders, links and tables. More than one source. |
| Text | A note is stored as fields plus body. Windows line ends are changed, and the original text is not kept. | Exact text and byte positions |
| Panels | Most screens are plugins, sent through a widget layer | Direct GPUI code |
| Network | The app has an updater, a package downloader and git sync | None |
| Upstream | About 410 commits already, many each day. A fork that changes the core cannot merge them for long. | Copy a later fix by hand when it is useful |

The main reason is the data model. ned's two special ideas, exact positions in prose and no metadata, touch the center of Lorewright. A fork would replace its core, and then repair everything above it. **I expect that to cost more than a fresh start. [U]**

**Quality**

- Good structure and clear comments. The checks on each change run formatting, strict lints and tests. The latest finished runs of the main check passed.
- About 875 tests. The canvas, text parsing and saving code have good tests. Some panels have few or none.
- Git records AI co-authors on much of the work. It is also very young. So read each file before you copy it, and copy its tests too.
- It uses `gpui` 0.3.0 and `gpui-kit` 1.0.0. ned plans 1.1.0. Small changes may be needed. **[U]**

**Copy, with small changes**

| File | Lines | Ties to Lorewright | Use in ned |
|---|---|---|---|
| `app/src/watch.rs` | 111 | None in code. It expects the `docs/` and `.types/` folders. | File watching, M1. Change it to many sources. |
| `app/src/dock_skin.rs` | 609 | None | A guide for the pane and tab look, M1. ned should look more like Zed. |
| `app/src/mac.rs` | 139 | Its command list | Mac menus, and finding `git` when the app starts from the Dock, M1 |
| `core/src/mdlink.rs` | 417 | Three small helpers from `note.rs` | Markdown links with byte ranges, M1 |
| `app/src/blocks.rs` | 556 | One call | Cut a note into blocks with byte ranges, M1 and live mode |
| `write_atomic` in `core/src/tx.rs` | about 30 | None | Safe saving, M4 for bookmarks, then M6 |
| `app/src/state/drafts.rs` | 197 | None | Recovery copies, M6 |

**Adapt: keep the method, change the types**

| Part | Lines | Ties to Lorewright | Use in ned |
|---|---|---|---|
| **`panel-view/src/canvas/` and `canvas.rs`** | about 4,100, plus 1,100 of tests | Its input is the widget data of the `panel` crate. No frontmatter. | **The best part.** Pan, zoom, hit tests, pictures, labels that do not overlap. The base for graph, timeline and map, M3 to M5. Replace the widget data with plain Rust types. |
| `sync/src/history.rs`, and `run` from `git.rs` | about 400 | Four of six functions use only git. Two use the vault. | Versions of a note through renames, old text, changes since a date, M3 |
| `plugins/graph/src/walk.rs` | 592 | Uses vault and field names | Path between two entries, and going round very common notes, M3 |
| `calendar-model/src/days.rs` | 374 | Uses the calendar type, which comes from a TOML file | Day maths for invented calendars, M4. Fill the type from ned's table. |
| `app/src/hover.rs` | 215 | Uses the app state | The card that stays still while the pointer moves, M1 |
| `app/src/editor/live.rs` | 804 | Part of its note editor | Live mode, after M6 |

**Read for ideas, but write our own**

| Part | Why |
|---|---|
| `core/src/vault.rs`, `note.rs` | One vault, frontmatter fields, changed line ends. Copy only small helpers, such as the one that finds the opening of a note. |
| `core/src/search.rs`, unlinked names | It searches for one note's names at a time, gives one result per line, and ignores capitals. ned needs all names, every position and strict capitals. Its test cases are useful. |
| `calendar-model/src/timeline.rs` | 1,697 lines built around frontmatter fields |
| `plugins/map`, `map/data` | Pins live in JSON files. ned uses SVG ids and tables. The canvas does the hard part. |
| `core/src/tx.rs` | A good design: plan, check, write, undo. It is tied to types, checks and plugins. Follow the design in M6. |

**Ignore:** frontmatter and types (`fm.rs`, `types.rs`, `query.rs`), the plugin system (`plugin*`, `registry`, `panel`), `dataview`, `import`, `exchange`, `site`, `web`, `mobile`, `gen`, `handout`, `rpg-pack`, `sync` rounds, the updater, and its logo, fonts, dictionaries and example world.

**How to copy one part**

1. Read it, and write down what it assumes.
2. Copy the file and its tests in **one commit with no changes**. Name the source commit in the message.
3. Change it in the next commits. The history then shows what is theirs and what is ours.
4. If the adapted part needs more than two other Lorewright files, stop and write our own.

**The MIT notice**

MIT lets us copy, change and publish the code, also inside an Apache-2.0 project. The one condition is that the copyright line and the licence text stay with all copies and large parts. So:

- Keep the full text, with "Copyright (c) 2026 Aaron Bostrom", in `licenses/lorewright-MIT.txt`.
- Put a short header in each borrowed file: where it came from, the commit, "MIT, see licenses/lorewright-MIT.txt", and that ned changed it.
- List the borrowed files in `THIRD_PARTY.md`.
- **Include the licence text in the app itself**, in the About window. A built app is also a copy.
- Do not put an Apache header on borrowed files. The original parts stay under MIT.
- Do this from the first copied file, also while the project is private.
- Thank the project in the README. A friendly message to its author is not required, but it is good manners. Bug fixes in borrowed parts can go back to him.

### 18.6 The terminal

**Decision:** use Ghostty's terminal library, `libghostty-vt`, for the terminal logic. GPUI draws the text. The terminal comes early, in M2, because an agent works there.

| Option | State on 2026-12-23 **[V]** | For ned |
|---|---|---|
| **`libghostty-vt`** (github.com/uzaaft/libghostty-rs) | Safe Rust API over the library. Version 0.2.2, active, about 430 stars. MIT or Apache-2.0. It has no drawing and no process handling. | **Chosen.** We draw the cells in GPUI, and start the shell with `portable-pty`. |
| `gpui-libghostty` (github.com/behzade/gpui-libghostty) | A complete terminal for GPUI. It calls itself alpha. Version 0.4.2-rc.1, MIT. It builds the full Ghostty with its own patches. Its tests cover another GPUI version, not 0.3.0. | A good second choice. On macOS it adds a separate native view to the window, so ned's search box and hover cards may appear behind it. **[U]** |
| `libghostty-render` (github.com/stuffbucket/libghostty-render) | A plan for a shared drawing library. Today it has only its version functions and the raw bindings. No change since November. | Not usable now |
| `alacritty_terminal` 0.26 | The mature terminal logic of Alacritty. Pure Rust. Apache-2.0. | **The fallback.** No Zig needed. |

**The build**

- `libghostty-vt` needs Rust 1.96, and one of two things: a copy of the library that is already built, or **Zig 0.17** to build it with the `vendored` option. **[V]** Homebrew has Zig 0.17.1. **[V]**
- Zig is a tool for building only. Users of ned do not need it.
- The `vendored` build downloads Ghostty's source, and checks its checksum. This is a network use at build time, not in the app.
- Ghostty also publishes a ready library for macOS, for Apple silicon and Intel. **[V]** But it is in the changing `tip` release, and the bindings need the exact matching version. So do not depend on it. Build the library once, keep that copy for the project, and point `GHOSTTY_DIR` to it.
- Pin the version. The terminal sits behind one small interface in `ned-app`, so we can change to the fallback.

**What the terminal must do**

- Run your normal shell, starting in the world folder. Several terminals, as tabs.
- Correct colours, wide characters, accents, scrolling, selection, copy and paste, links, resize, and mouse input for full-screen programs.
- Text input for all languages, with the macOS input window.
- Ask before you paste many lines. Ask before you close a terminal with a running program.
- A program can never read the clipboard in silence.

**What it must not do**

- ned never types a command by itself, and never starts an agent.
- ned stores no terminal output. It can contain secrets.

**Licences.** Ghostty is MIT. Its built library also contains smaller libraries with their own licences. List all of them in `THIRD_PARTY.md` and in the About window.

---

## 19. Roadmap

The order follows daily use: read, then work with an agent, then see links and history, then time and travel, then maps. Text editing is late, because your editor and the agent already do it. M0 to M7 are for personal use. A public release is a separate step, in section 19.10.

I give sizes, not dates. Agents can write this code quickly. The slow parts are testing and taste, and I have no data on those.

| | Milestone | Size | You can |
|---|---|---|---|
| M0 | Three tests | Small to medium | Decide if the preview, the canvas and the terminal are good enough |
| **M1** | **Tree, preview, search** | **Medium** | **Read and move through your world every day** |
| M2 | Terminal and `ned` commands | Medium | Work with an agent inside ned |
| M3 | Right panel: links and git | Medium | See connections and changes, commit and push |
| M4 | Timeline and travel | Medium to large | Find mistakes in time and distance |
| M5 | Maps | Medium | See it on the map |
| M6 | Editing | Medium to large | Change the world in ned |
| M7 | Whole-world views | Medium | See the shape of everything |
| Release | Public version | Small | Share it. Any time after M4. |

### 19.1 M0: three tests

A new repository, with three small tests. This code can be thrown away.

1. **Preview.** One window shows the sample world and a generated Medium world. This tests ned's own idea, so nothing here is borrowed.
2. **Canvas.** Copy Lorewright's canvas, remove its widget data, and draw one map picture with 500 pins and one graph with 60 nodes.
3. **Terminal.** `libghostty-vt` and `portable-pty` in a GPUI 0.3.0 panel, under a preview.

**Accept when**

- A 10,000-word chapter with 1,000 names scrolls at 120 frames per second, and cards open inside the limit.
- The Medium world is indexed inside the limit, and each key press in quick open is under 16 ms.
- The copy in memory maps back to the right line in every fixture.
- The canvas pans and zooms at 120 frames per second with the map picture and pins.
- The canvas works without the `core`, `plugin` and `plugin-ui` crates of Lorewright, and its own tests still pass after the change.
- The terminal runs a shell, a full-screen program and a coding agent for one hour, with no wrong lines after a resize.
- Terminal key presses reach the screen in 16 ms. During 100 MB of output, the preview still scrolls at 120 frames per second.
- The search box opens **above** the terminal.
- A clean Mac can build the project from written steps, with Zig or with the stored library.
- The licence files, file headers and `THIRD_PARTY.md` are in place.

**If a test fails**

- **Preview:** use range highlights. If that also fails, write a small text view on GPUI's own text functions. A viewer is much easier than an editor.
- **Canvas:** write a small one on GPUI's `canvas` element, and use theirs only as a guide. M1 and M2 do not need it.
- **Terminal:** use `alacritty_terminal` with the same drawing code. If the drawing itself is the problem, try `gpui-libghostty`. M1 does not need it.

### 19.2 M1: tree, preview, search

The window of section 8.1 with its status bar, tabs, path line and icons. The tree with filters, headings and computed links. Previews with names and hover cards, splits, back and forward, Cmd-K with prefixes, text search, light and dark themes, live update, open in your editor, world and manuscript sources, iCloud status. Borrowed: file watching, Mac menus, link parsing, the hover card.

**Accept when**

- Walkthrough A works by mouse and by keyboard only.
- All name results in `sample-world/README.md` are correct.
- On a chapter that you mark by hand, ned finds at least 95 of 100 names, and at most 2 of 100 results are wrong.
- The tree shows the correct headings and links for each sample character.
- `c `, `l `, `e ` and `o ` limit the search in every case.
- All M1 limits in section 4 pass on Medium and Large.
- A test shows that ned opens no network connection and changes no file.
- You use it for one week, and open it without thinking about it.

### 19.3 M2: terminal and `ned` commands

The bottom panel with terminal tabs. The M2 commands of section 6.6. The first text for `AGENTS.md`. The link and name checks, as a command and as a tab. The right panel shows them from M3.

**Accept when**

- The terminal rules of section 18.6 pass.
- `ned` works in the terminal panel with no installation.
- Each command gives the same data as the app, for the whole sample world.
- With only `AGENTS.md` and the commands, an agent adds a character with links and other names. `ned check` then finds nothing new.
- No command changes a note or opens a network connection.

### 19.4 M3: right panel, links and git

Both switches. Local graph, seen in, checks. World graph up to 500 nodes. Word changes, history, branches, commit, new branch, fetch, push. Borrowed: the canvas, git history and link paths.

**Accept when**

- Walkthroughs C and D work.
- File scope follows the focused tab. Project scope does not move. A click in the terminal changes neither.
- The same entry gives the same picture on each start, and every edge shows its reason.
- A one-word change in a long paragraph shows as one word.
- A commit contains exactly the chosen files and your message. The note files on disk are the same before and after commit, branch, fetch and push.
- A push to a remote that is not on the list is refused.

### 19.5 M4: timeline and travel

Events, scenes, calendar, two lines, arcs, setups and callbacks. Routes, services, travel from here, bookmarks. The checks with dates and travel. `ned travel` and `ned events`. Borrowed: the canvas and the day maths. The timeline needs an addition to the sample world: a timetable, a weekday table, `Shown in`, one arc, one alternate, one setup with a callback and one without.

**Accept when**

- Walkthroughs B and E work.
- All travel and check results in `sample-world/README.md` are correct, with no extra "certain" results.
- With a timetable, the answer is the earliest arrival. A slow and simple method gives the same results on random data.
- A flashback in the sample shows as crossed lines.
- The app and `ned travel` give the same answer in every fixture.
- A bookmark adds one row and changes nothing else in the file.

### 19.6 M5: maps

Image maps, pins from SVG and tables, routes on the map, "travel from here" on a pin, nested maps. Borrowed: the canvas again.

**Accept when**

- The map limits in section 4 pass.
- Every pin of the sample map is at the correct place, from SVG ids and from the table.
- The route of walkthrough B shows on the map.

### 19.7 M6: editing

Steps 1 to 3 of section 17, new notes, restore, switch branch, pull. Borrowed: safe file writing and recovery copies.

**Accept when**

- Loading and saving every fixture with no edit changes zero bytes.
- `git diff` shows only what you typed.
- Another program changes an open file, and no text is lost. This also includes an agent in the terminal.
- Restore, switch and pull refuse to start when they would lose text that is not saved or not committed.
- A forced quit loses at most five seconds of typing.
- You make a new place, its route and its pin without leaving ned.

### 19.8 M7: whole-world views

World graph up to 2,000 nodes, a table of entries by scene, diagram maps, world summary, chapter limit for spoilers.

**Accept when** the world graph holds its frame rate with 2,000 nodes, and it helps you find one real gap in your own world.

### 19.9 Later, and optional

- Live preview while you type, with Lorewright's live mode as the model.
- A closer link to agents, such as a panel through the Agent Client Protocol. The terminal and the commands may be enough. It would be off by default and separate from the core. Before any AI writing feature, read the current terms of the provider. One limit is fixed now: ned will not help to generate sexual content about anyone under 18.

### 19.10 Public release

Do this when ned is good enough for you, at any time after M4.

**Accept when**

- A signed app installs on a clean Mac with no warning, and the terminal and the `ned` command work in it.
- The About window shows all licence texts, and `cargo-deny` passes.
- The README points of section 20.4 and the checks of section 20.5 are done.

---

## 20. Public project

### 20.1 The name

You can call it **ned**. The name is not unique. **[V]**

| Where | Status |
|---|---|
| crates.io | `ned` is taken by a small terminal editor from 2019. `ned-core` and `ned-cli` were free. |
| GitHub | `nealmick/ned` is an active code editor for macOS, Linux and Windows, with about 390 stars. `foxoman/ned` is another editor. |
| Homebrew | No formula or cask named `ned` exists today. |

**Effects**

- The app and the command can both be `ned`. We do not need the crates.io name, because users install an app, not a crate. Set `publish = false`.
- People who search for "ned editor" will find the other one first. Always write "ned, the world navigator for novelists".
- A person who installs both has two `ned` commands. Ours is always in the terminal panel of the app. Install it for other terminals only if the user asks for it.
- The other active project may not like it. A friendly message before the release costs nothing.
- Do not use "Zed for novels" as a public slogan, and do not use Zed's logo, icons, theme names or code. A similar layout is normal for editors. "Built with GPUI" is a fact and is fine.
- I did not do a trademark search. **[U]** Do one before the public release. If you want to avoid all doubt, choose a longer name now, while it is free to change.

### 20.2 Licence

**Use Apache-2.0** for the code. It matches GPUI and `gpui-kit`, it is simple, and it includes a patent grant. Use CC0 for the sample world, so that anyone can copy it.

| Other choice | Why not |
|---|---|
| GPL-3.0 | It would let us use Zed's GPL crates, but we do not need them. It also stops others from making closed copies. Choose it if that matters more to you than wide use. |
| MIT | Also fine. It has no patent text. |

**Rules**

- No GPL, AGPL or source-available code in the project. This includes Zed's editor crates, Tessarios, novelWriter, Manuskript and Chronicler. Learn from what they do, not from their code.
- Coding agents get the same rule in `AGENTS.md`.
- MIT code from Lorewright is allowed, by the rules in section 18.5.
- The terminal is MIT or Apache-2.0, and the Lucide icons are ISC and MIT. Both fit, if their notices ship with the app.
- `cargo-deny` checks the licences of dependencies on each build. It does not see copied files, or the libraries inside Ghostty, so `THIRD_PARTY.md` lists them by hand.

### 20.3 Installing on macOS

- ned is for macOS only. Ship a signed and notarised `.app` for Apple silicon, in a `.dmg`. Add an Intel build only if people ask.
- This needs the Apple Developer Program, 99 USD per year. Notarisation has no extra fee. **[V]** through search results from Apple's pages.
- An app with no notarisation gives a strong macOS warning. For the first test users this may be acceptable, but not for a public release.
- Start with a personal Homebrew tap. The official cask list needs apps that pass Gatekeeper and are well known. **[V]**
- **No update check by default.** It would break the "no network" rule. Offer it as a setting that is off.
- The terminal must start normal programs in a signed app. macOS asks for folder access in the name of ned, also for programs in its terminal. Test this early. **[U]**
- Build releases in a public workflow, and publish checksums.

### 20.4 The README must say

1. One sentence and one short video of walkthrough A.
2. "ned opens no network connection." Then how to check it. Say clearly that programs in the terminal, and git push, can use the network.
3. What it does not do, and which tool to use instead. Link to the tools in section 5.
4. The table "What ned can write" from section 3.
5. How to open the sample world.
6. The measured speed table, with the machine and the script.
7. The table formats and the `ned` commands, on one page.
8. That name detection can be wrong.
9. Credit to Lorewright, Ghostty and Lucide, with links.
10. If AI helped to write the code, say so, and say how it is tested.

Also add `SECURITY.md`, `CONTRIBUTING.md` and a clear scope. A short "we will not build this" list saves much time.

### 20.5 Before the repository is public

- Tests and examples use only the sample world and generated text.
- Do not put a real manuscript, a real folder path or a private machine name in an issue, a log, a screenshot or a commit.
- Logs and crash reports hold no note text and no file names.
- Read the full git history once before the first push.

### 20.6 Tests

| Kind | What |
|---|---|
| Fixture | Every result in `sample-world/README.md` |
| Speed | All limits in section 4, on generated worlds. A clear slowdown fails the build. Use one fixed machine, because shared build servers give noisy times. |
| No network | Run the app and each `ned` command with network access blocked, and watch for any attempt. Test git fetch and push alone. |
| No writes | Run on a read-only folder. Compare hashes before and after every action, with the table in section 3 as the only list of exceptions. |
| Random input | Broken tables, strange names, huge lines, wrong text encoding |
| Travel | Compare with a simple, slow method on random networks and timetables |
| Same answers | The app data and `ned --json` are equal for every fixture |
| Agent contract | Each example in `ned formats` is read by ned with no error |
| Git | Temporary repositories: renames, two sources, no remote, hooks, conflicts |
| Terminal | Recorded output of real programs, resize, wide characters, paste rules, very fast output |
| Files | Rename, delete, fast repeated changes, missing iCloud files |
| UI | `gpui-kit` headless windows |
| By hand | VoiceOver, trackpad feel, two screens, long reading |

### 20.7 Risks

| Risk | Chance | Harm | Answer |
|---|---|---|---|
| ned grows into a copy of Lorewright | Medium | High | Borrow parts, not the feature list. Prose, no setup and travel come first. |
| A borrowed part brings its old assumptions with it | Medium | Medium | The two-file limit and the copy steps in section 18.5 |
| Nobody fixes borrowed code for us | High | Low | Copy the tests. Treat the code as our own. |
| Name detection is noisy | Medium | High | Show reasons, never guess in silence, easy switches |
| The scope grows to match World Anvil | High | High | The non-goals in section 2 |
| Many inline names slow the view | Medium | Medium | M0 tests two ways |
| GPUI changes its API | High | Medium | Exact versions, planned updates |
| Tables feel like work | Medium | Medium | All tables are optional. M1 needs none. The agent can write them from M2. |
| The terminal takes too much time | Medium | High | M0 tests it. Use the fallback. Do not build a full terminal app. |
| The Ghostty library or its bindings change | High | Medium | Exact version, a stored build, one small interface |
| An agent damages many notes | Medium | High | Git, `ned check`, and the Git panel with word changes. Commit before large work. |
| Three panels feel full on a small screen | Medium | Medium | Each panel can hide. Test at 1,280 pixels wide. |
| People expect editing at once | High | Medium | Say it at the start of the README |
| A name conflict | Medium | Medium | Decide before the public release |

### 20.8 Open decisions

| # | Question | My answer |
|---|---|---|
| 0 | Build ned, or add to Lorewright? | **Decided:** build ned, and borrow parts. |
| 1 | Which file format is the manuscript in? | **Decided:** Markdown for all files. |
| 2 | Is a viewer without editing enough for the first months? | Yes, with your editor, and with the agent in the terminal from M2. |
| 3 | Keep the name `ned`? | Yes, if the trademark search is clean. |
| 4 | Apache-2.0 or GPL? | Apache-2.0. |
| 5 | When does the repository become public? | After M2 at the earliest, as a preview. A signed release after M4. |
| 6 | Pay for the Apple Developer Program? | Yes, but only when you release it. |
| 7 | Travel tables, or frontmatter? | Tables, and read simple frontmatter if it exists. |
| 8 | Which platforms? | **Decided:** macOS only. |
| 9 | Which terminal? | **Decided:** `libghostty-vt`, drawn by GPUI. `alacritty_terminal` is the fallback. |
| 10 | May ned commit and push before it can edit? | **Decided:** yes, in M3. Restore, switch and pull wait for M6. |
| 11 | May ned write the bookmark row in M4? | My answer is yes, for that one file only. If not, the agent writes it. |
| 12 | How do you mark where the reader learns an event? | I propose the `Shown in` column. Check it with your own notes before M4. |

No open question blocks M0.

---

## 21. Sources and limits

**Competitors, read on 2026-12-23**

- UniverseView: community.obsidian.md/plugins/universe-view and the README of github.com/StoutCrow/UniverseView
- Lorewright: README, manual, `docs/Performance.md` and source of github.com/ABostrom/lorewright at commit `85e2f056c9bb4f4d34ff0946c61a39fefa4f5178`
- Chronicler: README of github.com/mak-kirkland/chronicler and chronicler.pro/changelog
- Chronicle Keeper: aronjanosch.github.io/chronicle-keeper
- legendkeeper.com, kanka.io/features, campfirewriting.com, aeontimeline.com, plottr.com/features, novelwriter.io, github.com/olivierkes/manuskript, drakhanas.itch.io/cartulary, alternativeto.net/software/tessarios/about
- Obsidian: obsidian.md/help/plugins/graph, README of github.com/javalent/obsidian-leaflet
- World Anvil: search results only

**Technology, from source code or registries**

- github.com/zed-industries/gpui, github.com/zed-industries/zed, github.com/longbridge/gpui-kit (with `examples/markdown/src/mention.rs` and `website/component/text-view.md`), github.com/packetThrower/zorite-editor
- Terminal: READMEs and build files of github.com/uzaaft/libghostty-rs (`2ebb50d`), github.com/behzade/gpui-libghostty (`585926c`), github.com/stuffbucket/libghostty-render (`d6170cd`), and the releases of github.com/ghostty-org/ghostty
- Icons: LICENSE of github.com/lucide-icons/lucide, and `gpui-kit-assets`
- crates.io, docs.rs/usvg, crate-status.md of github.com/GitoxideLabs/gitoxide

**Distribution**

- docs.brew.sh/Acceptable-Casks, formulae.brew.sh, search results from developer.apple.com

**What I did not do**

- I read the borrowed candidates in section 18.5, some of them only in part. I did not build, run or test them.
- I did not install or use any competing tool. "No setup" is a claim that ned must still prove. The Lorewright speed is its own measurement.
- An automatic reader summarised most web pages. A missing feature in section 5 can mean that the page did not say it.
- I did not build or run any terminal library. I did not test one with GPUI 0.3.0.
- I did not run a GPUI window or measure any speed in section 4.
- I did not test name detection in code. A script checked the links, the travel results and the map positions of the sample world. I checked the name results by reading.
- I did not test iCloud Drive behaviour.
- I am not a lawyer. The licence and name advice is my reading.

## 19. Added while building (23 December 2026)

- **Tags.** A `- Tags: a, b` line in a note. A `Tag | Colour` table gives colours. A tag with a colour name has that colour. The tree filters by tag, search takes `#tag`, and the reading view adds and removes tags. This is the first place where the app writes a note: it changes only the `Tags:` line.
- **Grouping.** The tree groups by kind, tag, family name or home.
- **Residents.** A place shows the people whose `Home`, `Lives`, `Lodges` or `Works at` line points to it or to a part of it.
- **Agents.** No query commands. Agents read the files with their own tools, helped by the structure page in `AGENTS.md`. Scripts cover the computed jobs: checks, travel, views and rename.
- **Vault scaffold.** `ned init`, `ned new`, `ned formats`, with `scripts/` and `rules/` folders. ned never runs a vault script by itself, and `scripts/` is not on the PATH.
- Open ideas are in `IDEAS.md`.

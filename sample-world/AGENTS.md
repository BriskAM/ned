# How this world is written

This folder is a world for ned. Every note is a Markdown file. ned reads the files and draws them.
An agent can change the files directly. Run `ned check` after a change.

## Folders

The folder says what a note is: `characters`, `places`, `objects`, `lore`, `plans`, `events`,
`maps`, `reference` and `manuscript`. The file name is the name of the note.

## Links and facts

- Link with `[[Name]]` or `[[Name|words shown]]`.
- A fact is a list line: `- Key: value`. When the value is a link, the key names the relation.
- Other names: `Also known as: one, two`.
- Tags: `- Tags: suspect, clue`. Colours are in `world/reference/Tags.md`.
- Family name: the last word of the name, or a `- Family:` line.
- Who is at a place: `Home`, `Lives`, `Lives at`, `Lodges`, `Lodges at` or `Works at` on a person.
- A place inside a place: `- Part of: [[Name]]`.

## Tables

ned finds a table by its column names.

| Columns | Meaning |
|---|---|
| From, To, Distance, Way, Closed | Routes, in kilometres |
| Mode, Speed (km/h), Hours per day, Ways | Travel modes |
| Month, Days | The calendar, in order |
| Date, Event, Who, Where | The timeline |
| Scene, Chapter, Date, Time, Place, People | The scene plan |
| Tag, Colour | Tag colours |
| Place, X %, Y % | Pins on a map |

Dates are written as day, month, year: `14 Shear 212`.

## Alternates and the reader view

An alternate is a folder `alts/<name>/` with only what differs. `Name — <name>.md` overrides
`Name.md`: its facts replace facts with the same key, and its `##` sections replace sections with
the same heading. A new title is a new note. Put a chapter in it with the same name to replace one.

The reader view comes from the chapters and from a table of `Chapter | Note | Section |
What the reader learns`. Add rows after each chapter. Never copy note text into it.

Rules for this world are in `ned.md`. Run `ned check --all` after a change.

## Ask ned before you read files

Reading whole files costs far more than asking. Use this order:

1. `ned grep <text>` or `ned find <name>` to locate.
2. `ned brief <name>` for facts, section names with sizes, and links.
3. `ned get "Name#Section"` or `ned get Name.Home` for only the part you need.
4. `ned pack <chapter>` before you write or check a scene.
5. `ned path <a> <b>` to see how two notes are joined.

Open a file only to change it. Add `--as-of <chapter>` to see only what the reader knows,
and `--alt <name>` for an alternate.

Other commands: `ned check [--all]`, `ned list`, `ned who`, `ned travel`, `ned tags`, `ned tag`,
`ned new`, `ned rename` (use `--dry-run` first; rename no other way, so that links follow),
`ned alt`. `ned context <name>` gives one note as JSON.

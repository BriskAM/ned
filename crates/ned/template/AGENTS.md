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

## Commands

`ned check`, `ned find`, `ned show`, `ned links`, `ned names`, `ned travel`, `ned list`,
`ned who`, `ned tags`, `ned tag`, `ned new`, `ned rename`, `ned context`. Add `--json` to most of them for data.

Start with `ned context <name>`: it gives all facts of a note in one call. Rename only with
`ned rename`, so that links follow. Use `--dry-run` first.

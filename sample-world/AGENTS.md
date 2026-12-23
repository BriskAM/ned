# How this world is kept

Plain Markdown files. Read and search them with your own tools.

To make a file, copy one from `templates/`. To learn what is computed from the files (dates,
travel, timeline, checks, views), read `guide/`.

## Where things are

| Folder | What it holds |
|---|---|
| `world/characters`, `places`, `objects`, `lore`, `plans` | Canon. One note for each thing; the file name is its name |
| `world/maps`, `world/reference` | Maps, and the tables that rule travel, time and tags |
| `manuscript` | Chapters, in file name order |
| `rules` | How to write: voice, naming, style. Read before you draft |
| `continuity` or `world/reference` | What the reader has learned |
| `alts/<name>` | An alternate: only what differs from canon |
| `notes`, `non-canon` | Side notes. `Name — Notes.md` or `Name — Non-Canon.md` belong to `Name` and are **not canon** |

Do not add indexes or copies of facts. One fact has one home; link to it.

## Assets

Pictures, sound and video. A file belongs to a note when it is in a folder with the name of the
note, such as `assets/references/Name/` or `assets/audio/Name/`, when its name starts with the
note name, or when the note links to it. Renaming a note renames its folders. Keep large files
out of git.

## A note

- Facts go at the top in a YAML header between two `---` lines, as `- Key: value`, or as rows `| **Key** | value |` in a two-column table.
  Read the top of a note first. It is often enough.
- Then `##` sections. To read one section: `awk '/^## /{p=($0=="## Voice")} p' "file.md"`.
- Link with `[[Name]]`, `[[Name|words shown]]` or `[[Name#Section]]`.
- Find what links to a note: `rg -l '\[\[Name' .`
- `Also known as:` lists other names. `- Tags:` lists tags.
- `.ned/tags.md` is the tag guide: what each tag means and which notes it is for. Use its tags.
- `.ned/looks.md` holds icons, colours, and the tags of files that are not notes.
- Who is at a place: `Home`, `Lives`, `Lodges` or `Works at` on a person. A place in a place: `Part of`.

## Tables, found by their column names

| Columns | Meaning |
|---|---|
| From, To, Distance, Way, Closed | Routes, in kilometres |
| Mode, Speed (km/h), Hours per day, Ways | Travel modes |
| Month, Days | The calendar. See `guide/Calendar.md` |
| Month, Everyday name, Season | A calendar with months of 30 days |
| Date, Event, Who, Where | History |
| When, What happened | History of one note. `Age 14` counts from the birth year |
| From \ To, then place names | Travel times in minutes |
| Scene, Chapter, Date, Time, Place, People, then optional Unseen, Plots, Stage | The scene plan |
| Chapter, Note, Section, What the reader learns | Reveals. Add rows after each chapter |
| Chapter, Who, Knows, then optional How | What a person learns. A `## Knows` list is what they know from the start |
| Claim, Truth, Said by, Believed by, then optional Chapter | Claims and lies. Truth is true, false or open |
| Chapter, Note, Fact, Now | A fact that changes in the story. The note keeps the first value |
| Tag, Colour | Tag colours |
| Place, X %, Y % | Map pins. A text label on the SVG with a place name is a pin too |

Dates are day, month, year: `14 Shear 212`.

## Scenes and plots

The scene plan says who is there. List a person in `People` even when the prose never names them.
Use `Unseen` for a person who is there while the reader does not know it. A plot is a note in
`world/plans` or `world/plots`; a subplot has `- Part of: [[Plot]]`. `Stage` is one of: idea,
planned, drafted, revised, done. Move it when the work moves.

## Alternates and the reader view

In `alts/<name>/`, `Name — <name>.md` overrides `Name.md`: its facts replace facts with the same
key, and its sections replace sections with the same heading. A new title is a new note.

For "what the reader knows", use only the chapters read so far and the reveal rows up to them.

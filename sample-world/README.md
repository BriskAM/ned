# Sample world: the Quern Hills

A small invented world for ned. It is original text, made for this project. It is also the test fixture.

- `world/` is the world folder.
- `manuscript/` is a separate folder on purpose. ned must add it as a second source.

Some mistakes below are on purpose. Do not repair them.

## Expected results

**Mentions**

| Text | Where | Expected |
|---|---|---|
| Tob, Ilsa, Ilsabet, Stonecap, the Warden, the Auditor | Chapters | One match each |
| Tobin (alone) | Chapter 1, scene 2 | Two candidates. The scene plan lists only Tobin Farrow, so ned suggests him. |
| Tobin (alone) | Chapter 2, scene 2 | Two candidates. The scene plan lists only Tobin Dray, so ned suggests him. |
| gap, bell (small letters) | Chapter 1 | No match. The aliases need a capital. |
| the Bell | Chapter 2 | The Ninth Bell |
| the Toll Ledger, the Tin Goose | Chapters | Match, also with a small "the" |
| the miller | Chapter 2 | No match. The alias is "the Miller of Stonecap". |

**Travel**

| From, to | Mode | Hours | Days | Through |
|---|---|---|---|---|
| Stonecap Mill, Pell | Walk | 7.5 | 1 | Hollin Ford |
| Stonecap Mill, Pell | Horse | 3.75 | 1 | Hollin Ford |
| Stonecap Mill, Tarn Abbey | Walk | 8.75 | 2 | Windle Gap |
| Stonecap Mill, Tarn Abbey, in Frost | Walk | 18.75 | 3 | Hollin Ford, Pell, Windle Gap |
| Stonecap Mill, Tarn Abbey | Walk and boat | 7.4 | 1 | Hollin Ford |
| Pell, Tarn Abbey | Any, fastest | 5.63 | 1 | Windle Gap, by horse |
| The Tin Goose, Tarn Abbey | Any, fastest | 5.63 | 1 | Starts at Pell, the parent place |

**Checks**

| Check | Expected |
|---|---|
| Broken link | Old Weir, in the note Hollin Ford |
| No links in or out | Weather Rhymes |
| Impossible travel | Ilsabet Dray is at The Tin Goose at 09:00 and at Tarn Abbey at 12:00 on 15 Shear 212. She has 3 hours. The fastest trip needs 5.63. |
| Date conflict | Ilsabet Dray is in an event in 187. She was born in 188. |
| One-way relation | Tobin Farrow names Maud Quillon as a rival. Her note does not name him. |

# Travel and time

## Trips

- `From`, `To`, `Distance`, `Way`, `Closed`: routes in kilometres. A trip is the fastest chain of routes.
- `Mode`, `Speed (km/h)`, `Hours per day`, `Ways`: how fast each way of travel is, and where it goes.
- `From \ To` with place names across the top: minutes by public transport. A direct time wins over a chain.
- A place with no route of its own uses the place that it is `Part of`.

## Timeline

It joins the `Date`, `Event`, `Who`, `Where` tables, and the `When`, `What happened` table of a
note. `Age 14` counts from the `Born` or `Age` field of that note.

## Scenes

The scene plan table is the only record of who is where. `Stage` is idea, planned, drafted,
revised or done.

#!/bin/sh
# People by family, tags in use, and who is at each place.
cd "$(dirname "$0")/.." || exit 1
ned list --world . --kind person --group family
echo
ned tags --world .
for file in world/places/*.md; do
    [ -e "$file" ] || continue
    name=$(basename "$file" .md)
    people=$(ned who --world . "$name" | cut -f1 | paste -sd ',' - | sed 's/,/, /g')
    [ -n "$people" ] && echo "$name: $people"
done

#!/bin/sh
# Renames a note and repairs every link. Without --yes it only shows the plan.
cd "$(dirname "$0")/.." || exit 1
if [ "$3" = "--yes" ]; then exec ned rename "$1" "$2" --world .; fi
exec ned rename "$1" "$2" --dry-run --world .

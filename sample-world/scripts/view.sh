#!/bin/sh
# Writes an alternate or a reader view to a new temporary folder.
cd "$(dirname "$0")/.." || exit 1
folder=$(mktemp -d "${TMPDIR:-/tmp}/ned-view.XXXXXX") || exit 1
ned export "$folder" --world . "$@" >&2 && echo "$folder"

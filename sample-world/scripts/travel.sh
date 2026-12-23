#!/bin/sh
# Fastest trip. Example: sh scripts/travel.sh "Pell" "Tarn Abbey" --by walk --month Frost
cd "$(dirname "$0")/.." && exec ned travel "$@" --world .

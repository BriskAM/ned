#!/bin/sh
# Problems in canon, then what each alternate adds. Ends with 1 when there are some.
cd "$(dirname "$0")/.." && exec ned check --all --world .

#!/bin/sh
# Lists the problems in this world. Ends with 1 when there are some.
cd "$(dirname "$0")/.." && exec ned check --world .

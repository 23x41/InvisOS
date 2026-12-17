#!/usr/bin/env bash
# Names the source of the programs in userspace/ and the modules as install.sh wants it, so that InvisOS
# can make them again itself: a line /src/FILE=FILE for each file.
set -euo pipefail
cd "$(dirname "$0")/.."
find include userspace modules kernel/kernel.veil -name '*.inc' -o -name '*.iasm' -o -name '*.veil' | LC_ALL=C sort |
    while read -r file; do echo "/src/$file=$file"; done

#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
L=$R/target/release/deps
rustc --edition=2021 -C opt-level=2 -C codegen-units=1 -C panic=abort -L "dependency=$L" --extern taikyoku_shogi=$(echo "$L"/libtaikyoku_shogi-*.rlib) --extern serde_json=$(echo "$L"/libserde_json-*.rlib) "$here/extract.rs" -o extract
if ! test -f games.tsv; then python3 "$here/freeze.py"; fi
time ./extract <games.tsv

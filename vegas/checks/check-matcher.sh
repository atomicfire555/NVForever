#!/usr/bin/env bash
# Compare the Rust code to the pinned original with deterministic synthetic inputs.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
src="$here/../../engine/nvf-assets/src"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"
mkdir src
cp "$src"/vegas_materials.{rs,txt} "$here/matcher/lib.rs" src/
cp "$here/matcher/orc.cpp" .
if [[ -n "${VEGAS_RULES_HEADER:-}" ]]; then
    cp "$VEGAS_RULES_HEADER" MaterialRules.h
else
    curl --fail --silent --show-error --retry 2 -o MaterialRules.h https://raw.githubusercontent.com/adeesababa/VegasShaders/e2fedcb97ac6b27ef44bf034d2b0dad95d2146db/src/core/MaterialRules.h
fi
echo "20e9d00d27d14fc61d8fd171f62b7cddc81b8bd14cd137917c14da4d2ac28e5d  MaterialRules.h" | sha256sum -c -
echo "4b0bed61328db4a988f8c30664dcfbecde1ae3e1505f8bc23d38a34fea2761ba  src/vegas_materials.txt" | sha256sum -c -
python3 "$here/matcher/gen_cases.py"
test "$(wc -l < cases.tsv)" -eq 200000
g++ -O2 -std=c++17 orc.cpp -o reference
./reference > reference.txt
test "$(wc -l < reference.txt)" -eq 200000
# The one name the matcher takes from another crate, as that crate has it.
grep -h '^pub const PBR_DIR' -r "$here/../../crates/fnv-pbr/src" > fnv_pbr.rs
rustc --edition=2021 --crate-type rlib --crate-name fnv_pbr fnv_pbr.rs
rustc --edition=2021 --test -O --extern fnv_pbr=libfnv_pbr.rlib src/lib.rs -o matcher
./matcher
cmp reference.txt rust.txt
echo 'All 200,000 classifications agree.'

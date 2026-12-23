#!/bin/sh
# Fuzz the file readers, starting from the files of the tests.
#
# usage: fuzz/run.sh <seconds per target> [target...]
#   target   midi wav library kits (default: all of them)
#
# What it finds stays in fuzz/artifacts/<target>/, and the script fails.
set -eu
seconds=${1:?usage: fuzz/run.sh <seconds per target> [target...]}
shift
[ $# -gt 0 ] || set -- midi wav library kits
cd "$(dirname "$0")/.."

status=0
for target in "$@"; do
    corpus=fuzz/corpus/$target
    mkdir -p "$corpus"
    case $target in
        midi) cp crates/ordrumbox-logic/tests/fixtures/midi/*.mid "$corpus" ;;
        wav) cp crates/ordrumbox-engine/tests/fixtures/kick.wav "$corpus" ;;
        library) cp crates/ordrumbox-core/tests/fixtures/edge_library.json crates/ordrumbox-core/tests/fixtures/engine_cases.json "$corpus" ;;
        kits) cp assets/data/kits.json crates/ordrumbox-engine/tests/fixtures/generated_sounds.json "$corpus" ;;
        *) echo "unknown target: $target (midi wav library kits)"; exit 1 ;;
    esac
    # A file that takes 10 s or 2 GB to read is a finding too.
    cargo +nightly fuzz run "$target" "$corpus" -- \
        -max_total_time="$seconds" -timeout=10 -rss_limit_mb=2048 -max_len=65536 -print_final_stats=1 || status=1
done
exit $status

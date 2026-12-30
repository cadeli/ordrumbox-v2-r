#!/bin/sh
# Play every shipped library with the window's thread and the audio thread
# running at the same time, under ThreadSanitizer (data races), then
# RealtimeSanitizer (allocations, locks and system calls in the audio callback).
#
# usage: sanitize/run.sh <seconds per sanitizer> [sanitizer...]
#   sanitizer   thread realtime (default: both)
#
# The script fails when one reports something, or misses a fault made on purpose.
set -eu
seconds=${1:?usage: sanitize/run.sh <seconds per sanitizer> [sanitizer...]}
shift
[ $# -gt 0 ] || set -- thread realtime
cd "$(dirname "$0")/.."
host=$(rustc +nightly -vV | sed -n 's/^host: //p')
# The dependencies of the program, at its versions.
cp Cargo.lock sanitize/Cargo.lock
export RTSAN_OPTIONS="suppressions=$PWD/sanitize/rtsan.supp"

status=0
for sanitizer in "$@"; do
    case $sanitizer in
        thread) faults=race report="ThreadSanitizer: data race" ;;
        realtime) faults="allocation lock" report="RealtimeSanitizer: unsafe-library-call" ;;
        *) echo "unknown sanitizer: $sanitizer (thread realtime)"; exit 1 ;;
    esac
    target=sanitize/target/$sanitizer
    # The standard library is the one shipped, built without the sanitizer.
    RUSTFLAGS="-Zsanitizer=$sanitizer -Cunsafe-allow-abi-mismatch=sanitizer" \
        cargo +nightly build --manifest-path sanitize/Cargo.toml --target "$host" --target-dir "$target"
    program=$target/$host/debug/ordrumbox-sanitize
    # The sanitizer works: else the run would pass whatever the program does.
    for fault in $faults; do
        case $("$program" fault "$fault" 2>&1 || true) in
            *"$report"*) echo "$sanitizer: the $fault made on purpose is reported" ;;
            *) echo "$sanitizer: the $fault made on purpose is missed"; exit 1 ;;
        esac
    done
    if "$program" play "$seconds" assets/data/library.json assets/data/demos/*.json; then
        echo "$sanitizer: nothing reported"
    else
        echo "$sanitizer: FAILED"
        status=1
    fi
done
exit $status

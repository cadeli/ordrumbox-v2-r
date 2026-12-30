#!/bin/sh
# Play every shipped library with the window's thread and the audio thread
# running at the same time, under ThreadSanitizer (data races), then
# RealtimeSanitizer (allocations, locks and system calls in the audio
# callback), then as released, each audio callback timed (late blocks).
#
# usage: sanitize/run.sh <seconds per check> [check...]
#   check   thread realtime late (default: all of them)
#
# What is done under the music is drawn from a seed, new each time: SEED=<number>
# in the environment gives the same again.
#
# The script fails when one reports something, or misses a fault made on purpose.
set -eu
seconds=${1:?usage: sanitize/run.sh <seconds per check> [check...]}
shift
[ $# -gt 0 ] || set -- thread realtime late
cd "$(dirname "$0")/.."
host=$(rustc +nightly -vV | sed -n 's/^host: //p')
# The dependencies of the program, at its versions.
cp Cargo.lock sanitize/Cargo.lock
export RTSAN_OPTIONS="suppressions=$PWD/sanitize/rtsan.supp"

seed=${SEED:-$(date +%s)}
echo "seed $seed"
status=0
for check in "$@"; do
    # The standard library is the one shipped, built without the sanitizer.
    flags="-Zsanitizer=$check -Cunsafe-allow-abi-mismatch=sanitizer" profile=dev folder=debug mode=play
    case $check in
        thread) faults=race report="ThreadSanitizer: data race" ;;
        realtime) faults="allocation lock" report="RealtimeSanitizer: unsafe-library-call" ;;
        late) faults=late report="a block is late" flags="" profile=release folder=release mode=time ;;
        *) echo "unknown check: $check (thread realtime late)"; exit 1 ;;
    esac
    target=sanitize/target/$check
    RUSTFLAGS=$flags cargo +nightly build --manifest-path sanitize/Cargo.toml \
        --profile "$profile" --target "$host" --target-dir "$target"
    program=$target/$host/$folder/ordrumbox-sanitize
    # The check works: else the run would pass whatever the program does.
    for fault in $faults; do
        case $("$program" fault "$fault" 2>&1 || true) in
            *"$report"*) echo "$check: the fault made on purpose is reported ($fault)" ;;
            *) echo "$check: the fault made on purpose is missed ($fault)"; exit 1 ;;
        esac
    done
    if "$program" "$mode" "$seconds" "$seed" assets/data/library.json assets/data/demos/*.json; then
        echo "$check: nothing reported"
    else
        echo "$check: FAILED (again: SEED=$seed sanitize/run.sh $seconds $check)"
        status=1
    fi
done
exit $status

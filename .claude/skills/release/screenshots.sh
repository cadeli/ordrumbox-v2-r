#!/bin/zsh
# Retake the pictures of docs/images/screenshots/ (macOS, Retina display).
#
# usage: screenshots.sh <work folder> [view...]
#   <work folder>  a scratch folder: data folders, raw captures (live-<view>.png)
#   view           grid bands gen lfo roll orbit synth kit mix stage jam song (default: all of them)
#   $OUT           where the pictures go (default: docs/images/screenshots)
#
# Each view runs the program in a data folder of its own ($HOME set to
# <work>/home-<view>), on a copy of the starter library: the user's library,
# settings and lock are never touched. settings.json's "resume" opens the
# view with the editors it has at first (a first start folds them), and the song view
# with its track editor; ORDRUMBOX_VIEW opens the views resume cannot
# (grid with its cursor, bands, gen, lfo, roll, orbit, synth, kit, stage, jam). A new data folder is a new
# installation: the pictures are in its colour scheme, Cartoon. The program
# draws the picture itself (ORDRUMBOX_SCREENSHOT: its first frame, without the
# title bar, then it quits): nothing on the screen is captured, so macOS asks
# for no permission.
#
# The crops assume the window the program opens, 1280 x 864 points at
# scale 2 (2560 x 1728 pixels): a picture of another size stops the script,
# and the rects below are then to be measured again.
set -e
work=${1:?usage: screenshots.sh <work folder> [view...]}
shift
views=(grid bands gen lfo roll orbit synth kit mix stage jam song)
(( $# )) && views=("$@")
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
out=${OUT:-$repo/docs/images/screenshots}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)
mkdir -p "$work" "$out"
cd "$repo"

cargo build -p ordrumbox-app --manifest-path "$repo/Cargo.toml"
program=$repo/target/debug/ordrumbox

# The library with another first track in funk-song-intro: the cursor starts
# on the first track, whose part, notes, preset, lane and LFOs the views show.
#   library-piano.json  PIANO, for the Generate tab and the piano roll
#   library-clav.json   PIANO on the preset PIANO_CLAV, for the synth editor
#   library-snare.json  SNARE, an LFO on its volume and one on its pan, for the popup
#   library-chh.json    CHH, some of its hits repeated, for the lane of two bands
python3 -I - "$repo/assets/data/library.json" "$work" <<'EOF'
import json, sys

def save(name, change, file=None):
    lib = json.load(open(sys.argv[1], encoding="utf-8"))
    tracks = next(p for p in lib["patterns"] if p["id"] == "funk-song-intro")["tracks"]
    tracks.insert(0, tracks.pop(next(i for i, t in enumerate(tracks) if t.get("name") == name)))
    change(tracks[0])
    json.dump(lib, open(f"{sys.argv[2]}/library-{file or name.lower()}.json", "w", encoding="utf-8"))

def add_lfos(track):
    track["volumeLfo"] = {"type": "sine", "sync": "2/1", "min": 0.2, "max": 0.9}
    track["panLfo"] = {"type": "sine", "sync": "4/1", "min": -0.6, "max": 0.6}

# Note index in the first 8 beats: hits, rate (in eighths of a step up to 7, then whole steps from 8).
REPEATS = {1: (2, 4), 3: (4, 2), 5: (3, 4), 7: (8, 1), 9: (2, 4), 10: (4, 4), 11: (6, 2), 13: (3, 8), 14: (12, 1)}

def add_repeats(track):
    track["noteKeys"] = ["velocity", "beat", "step", "retriggerCount", "retriggerRate"]
    for i, (hits, rate) in REPEATS.items():
        note = track["notes"][i]
        track["notes"][i] = (note + [0] * (3 - len(note))) + [hits, rate]

save("PIANO", lambda track: None)
save("PIANO", lambda track: track.update(useSynth=True, synthPreset="PIANO_CLAV"), "clav")
save("SNARE", add_lfos)
save("CHH", add_repeats)
EOF

# shoot <view> <resume keys> <ORDRUMBOX_VIEW or ""> <library>
shoot() {
  local name=$1 extra=$2 view=$3 library=$4
  local home=$work/home-$name
  local data="$home/Library/Application Support/orDrumbox"
  rm -rf "$home"
  mkdir -p "$data"
  cp "$library" "$data/library.json"
  cat > "$data/settings.json" <<EOF
{ "version": "$version", "updates": { "check": false },
  "resume": { "pattern": "funk-song-intro", "song": "demo", "mode": "pattern",
    "trackEditor": { "song": true }, "kitEditor": false,
    "synthFolded": [] $extra } }
EOF
  # ORDRUMBOX_ASSETS relative: the kit editor shows assets/kits/matt, not the
  # full path of the user's checkout.
  env HOME="$home" ORDRUMBOX_ASSETS=assets ORDRUMBOX_SCREENSHOT="$work/live-$name.bmp" \
    ${view:+ORDRUMBOX_VIEW=$view} "$program" > "$work/app-$name.log" 2>&1 \
    || { echo "$name: the program failed:"; cat "$work/app-$name.log"; return 1; }
  sips -s format png "$work/live-$name.bmp" --out "$work/live-$name.png" > /dev/null
  local size
  size=$(sips -g pixelWidth -g pixelHeight "$work/live-$name.png" | awk '/pixel/{printf "%s ", $2}')
  [[ $size == "2560 1728 " ]] || { echo "$name: capture of $size, not 2560 x 1728: measure the crops again"; return 1; }
  echo "$name: captured"
}

# crop <capture> <width> <height> <x> <y> <picture>: a part of the window.
crop() {
  sips -c "$3" "$2" --cropOffset "$5" "$4" "$work/live-$1.png" --out "$out/$6" > /dev/null
}

# top <capture> <height> <picture>: the top of the window, on its whole width.
# sips takes an offset of 0 0 for none, and crops the middle: a margin of 64
# pixels is added above and below first.
top() {
  sips -p 1856 2560 "$work/live-$1.png" --out "$work/padded.png" > /dev/null
  sips -c "$2" 2560 --cropOffset 64 0 "$work/padded.png" --out "$out/$3" > /dev/null
}

# whole <capture> <picture>: the whole window.
whole() {
  cp "$work/live-$1.png" "$out/$2"
}

for v in $views; do
  case $v in
    grid)
      shoot grid '' grid "$repo/assets/data/library.json"
      whole grid window-grid.png
      top grid 210 header.png
      crop grid 2452 160 20 1516 live-bar.png
      crop grid 1924 1066 0 218 grid.png
      crop grid 1924 196 0 1288 note-editor.png
      crop grid 616 1240 1942 218 track-editor.png ;;
    bands)
      shoot bands '' bands "$work/library-chh.json"
      crop bands 1924 156 0 1122 lane-bands.png ;;
    lfo)
      shoot lfo '' lfo "$work/library-snare.json"
      crop lfo 1226 632 1330 212 lfo-popup.png ;;
    gen)
      shoot gen '' gen "$work/library-piano.json"
      crop gen 616 704 1942 218 track-editor-gen.png ;;
    roll)
      shoot roll '' roll "$work/library-piano.json"
      whole roll piano-roll.png ;;
    orbit)
      shoot orbit '' orbit "$repo/assets/data/library.json"
      whole orbit orbit.png ;;
    synth)
      shoot synth '' synth "$work/library-clav.json"
      whole synth synth-editor.png ;;
    kit)
      shoot kit '' kit "$repo/assets/data/library.json"
      whole kit kit-editor.png ;;
    mix)
      shoot mix ', "view": "mixer"' '' "$repo/assets/data/library.json"
      whole mix mixer.png ;;
    stage)
      shoot stage '' stage "$repo/assets/data/library.json"
      whole stage stage.png ;;
    jam)
      shoot jam '' jam "$repo/assets/data/library.json"
      whole jam jam.png ;;
    song)
      shoot song ', "view": "song", "mode": "song"' '' "$repo/assets/data/library.json"
      whole song song-panel.png ;;
    *) echo "unknown view: $v (grid bands gen lfo roll orbit synth kit mix stage jam song)"; exit 1 ;;
  esac
done
echo "pictures written to $out"

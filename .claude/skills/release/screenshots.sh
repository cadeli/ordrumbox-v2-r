#!/bin/zsh
# Retake the pictures of docs/images/screenshots/ (macOS, Retina display).
#
# usage: screenshots.sh <work folder> [view...]
#   <work folder>  a scratch folder: data folders, raw captures (live-<view>.png)
#   view           grid gen roll orbit synth kit mix stage song (default: all of them)
#   $OUT           where the pictures go (default: docs/images/screenshots)
#
# Each view runs the program in a data folder of its own ($HOME set to
# <work>/home-<view>), on a copy of the starter library: the user's library,
# settings and lock are never touched. settings.json's "resume" opens the
# view with the track and note editors shown and no Demos window (a first
# start would show both); ORDRUMBOX_VIEW opens the views resume cannot
# (gen, roll, orbit, synth, kit, stage). A new data folder is a new
# installation: the pictures are in its colour scheme, Cartoon. The startup toast is gone after 8 s; the window is
# then captured without its shadow (screencapture -o -l), and the program
# killed (nothing to save: the data folder is a scratch one).
#
# The crops assume the window the program opens, 1280 x 896 points at
# scale 2 (2560 x 1792 pixels, a 64-pixel title bar): a capture of another
# size stops the script, and the rects below are then to be measured again.
set -e
work=${1:?usage: screenshots.sh <work folder> [view...]}
shift
views=(grid gen roll orbit synth kit mix stage song)
(( $# )) && views=("$@")
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
out=${OUT:-$repo/docs/images/screenshots}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)
mkdir -p "$work" "$out"
cd "$repo"

cargo build -p ordrumbox-app --manifest-path "$repo/Cargo.toml"
program=$repo/target/debug/ordrumbox

# The library with PIANO as funk-song-intro's first track: the cursor starts
# on the first track, and the Generate tab, the piano roll and the synth
# editor are shown on PIANO, whose part, notes and preset they show.
python3 -I - "$repo/assets/data/library.json" "$work/library-piano.json" <<'EOF'
import json, sys
lib = json.load(open(sys.argv[1], encoding="utf-8"))
tracks = next(p for p in lib["patterns"] if p["id"] == "funk-song-intro")["tracks"]
tracks.insert(0, tracks.pop(next(i for i, t in enumerate(tracks) if t.get("name") == "PIANO")))
json.dump(lib, open(sys.argv[2], "w", encoding="utf-8"))
EOF

# The window of a process: its CGWindowID, for screencapture -l.
cat > "$work/window-id.js" <<'EOF'
ObjC.import('CoreGraphics');
function run(argv) {
  const pid = parseInt(argv[0]);
  const list = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionAll, 0)));
  const w = list.find(w => w.kCGWindowOwnerPID === pid && w.kCGWindowLayer === 0 && (w.kCGWindowName || "").includes("orDrumbox"));
  return w ? String(w.kCGWindowNumber) : "";
}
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
    "trackEditor": true, "songTrackEditor": true, "noteEditor": true, "kitEditor": false,
    "synthFolded": [] $extra } }
EOF
  # ORDRUMBOX_ASSETS relative: the kit editor shows assets/kits/matt, not the
  # full path of the user's checkout.
  env HOME="$home" ORDRUMBOX_ASSETS=assets ${view:+ORDRUMBOX_VIEW=$view} "$program" > "$work/app-$name.log" 2>&1 &
  local pid=$!
  sleep 8
  local window
  window=$(osascript -l JavaScript "$work/window-id.js" $pid)
  [[ -n $window ]] || { echo "$name: no window found"; kill $pid; return 1; }
  screencapture -x -o -l"$window" "$work/live-$name.png"
  kill $pid
  local size
  size=$(sips -g pixelWidth -g pixelHeight "$work/live-$name.png" | awk '/pixel/{printf "%s ", $2}')
  [[ $size == "2560 1792 " ]] || { echo "$name: capture of $size, not 2560 x 1792: measure the crops again"; return 1; }
  echo "$name: captured"
}

# crop <capture> <width> <height> <x> <y> <picture>. sips leaves an image as
# it is when the crop is nearly its whole size: the full-window pictures are
# 1726 high (the title bar off, and 2 pixels of the window's foot).
crop() {
  sips -c "$3" "$2" --cropOffset "$5" "$4" "$work/live-$1.png" --out "$out/$6" > /dev/null
}

for v in $views; do
  case $v in
    grid)
      shoot grid '' '' "$repo/assets/data/library.json"
      crop grid 2560 1726 0 64 window-grid.png
      crop grid 2560 210 0 64 header.png
      crop grid 2452 160 20 1578 live-bar.png
      crop grid 1924 1064 0 282 grid.png
      crop grid 1924 196 0 1350 note-editor.png
      crop grid 616 1240 1942 282 track-editor.png ;;
    gen)
      shoot gen '' gen "$work/library-piano.json"
      crop gen 616 704 1942 282 track-editor-gen.png ;;
    roll)
      shoot roll '' roll "$work/library-piano.json"
      crop roll 2560 1726 0 64 piano-roll.png ;;
    orbit)
      shoot orbit '' orbit "$repo/assets/data/library.json"
      crop orbit 2560 1726 0 64 orbit.png ;;
    synth)
      shoot synth '' synth "$work/library-piano.json"
      crop synth 2560 1726 0 64 synth-editor.png ;;
    kit)
      shoot kit '' kit "$repo/assets/data/library.json"
      crop kit 2560 1726 0 64 kit-editor.png ;;
    mix)
      shoot mix ', "view": "mixer"' '' "$repo/assets/data/library.json"
      crop mix 2560 1726 0 64 mixer.png ;;
    stage)
      shoot stage '' stage "$repo/assets/data/library.json"
      crop stage 2560 1726 0 64 stage.png ;;
    song)
      shoot song ', "view": "song", "mode": "song"' '' "$repo/assets/data/library.json"
      crop song 2560 1726 0 64 song-panel.png ;;
    *) echo "unknown view: $v (grid gen roll orbit synth kit mix stage song)"; exit 1 ;;
  esac
done
echo "pictures written to $out"

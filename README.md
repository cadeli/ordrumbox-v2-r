# orDrumbox v2 (Rust)

A drum machine and step sequencer: patterns of tracks and notes, songs arranged from patterns,
sample kits and a soft synth, played live or rendered to WAV and MIDI. One native program for
Windows, macOS and Linux.

This native version is the current orDrumbox. It replaces orDrumbox V1, the old Java drum
machine, and the earlier JavaScript/web version (<https://github.com/cadeli/ordrumbox-v2>),
which still runs in a browser but does less; the files it saved open here.

## Documentation

- [User manual](docs/user-manual.html): every view, control, menu and key.
- [Screenshots](docs/screenshots.html) of each part of the window, with legends.
- [AI clients (MCP)](docs/mcp-guide.html): driving the app from an assistant.
- [Building from source, tests](DEVELOPMENT.md).
- [Changelog](CHANGELOG.md).

## Download

- Download page: <https://www.ordrumbox.com/download/download.html>
- GitHub releases: <https://github.com/cadeli/ordrumbox-v2-r/releases>

The app is a single program with its `assets/` folder next to it (on macOS, both inside
`orDrumbox.app`). In the file names below, `<version>` is the release's tag, such as `v0.1.7`.

- **Windows, setup**: `ordrumbox-<version>-windows-x64-setup.exe` installs orDrumbox in `Program Files`,
  with a Start menu shortcut; the setup of a newer version updates it. Uninstalling removes what the
  setup installed, never your library and settings. The setup is not signed: Windows may warn about an
  unknown publisher (More info > Run anyway).
- **Windows, zip**: `ordrumbox-<version>-windows-x64.zip` is the same app without setup: unzip it anywhere
  and start `ordrumbox.exe`.
- **macOS**: `ordrumbox-<version>-macos.zip` holds `orDrumbox.app`: unzip it, move it to Applications.
  It runs on Macs with an Apple chip or an Intel one.
  It is not signed: the first time, right-click > Open.
- **Linux**: unzip `ordrumbox-<version>-linux-x64.zip` anywhere and run `./ordrumbox`. It uses the system's
  ALSA and X11 libraries; on a Debian-like distribution, `sudo apt install libasound2
  libxkbcommon-x11-0 libxkbcommon0`. For an entry in the application menu, copy `ordrumbox.desktop` to
  `~/.local/share/applications/` and `ordrumbox.png` to `~/.local/share/icons/`, and put `Exec=` in the
  `.desktop` file on the full path of `ordrumbox`.

`SHA256SUMS.txt`, beside the files of a release, gives their SHA-256. On Linux, `sha256sum -c --ignore-missing SHA256SUMS.txt`
checks a download.

## First steps

1. At the first start, the Demos window shows the demos by style: choose one, and **Enter** copies it into
   your library and plays it (**File > Demos...** opens it again).
2. **Space** plays and stops. A click on an empty step adds a note, a double-click on a note deletes it.
3. **F2** shows the track editor (sound, effects, LFOs, loop, chords, generation), **F7** the note editor.
4. Pick a style in the GENERATE card and click **♫** to make the pattern again in it.
5. **Edit > Undo** takes back any edit of the library, a generation included.

## Main keys

**F1** in the app lists them all, and **Ctrl F** finds any command by a few letters of its name. On macOS,
**Cmd** stands for Ctrl.

| Key | Action |
|---|---|
| **Space**, **Home** | play / stop, back to the start |
| **F5**, **F4**, **F3** | grid, piano roll, song view |
| **F6**, **F12**, **Ctrl K** | synth editor, mixer, kit editor |
| **Ctrl 2**, **Ctrl 6**, **Ctrl J** | Orbit (the pattern on a record), stage (the mix seen from the listener's place), JAM (pads to play live) |
| **F2**, **F7** | track editor, note editor, shown or folded |
| **Ctrl 1** to **Ctrl 8** | the views in the order of the header's buttons: grid, Orbit, roll, synth, mixer, stage, kit, song |
| **Ctrl 9**, **Ctrl Shift N** | track editor, note editor |
| **1**–**9**, **Q**–**P** | mute a track (**Shift**: solo), hear a track |
| **Ctrl R**, **F9**, **F8** | record notes, metronome, tap tempo |
| **Shift F1**–**F4**, **Shift F5**–**F9** | stutter, Perform triggers |
| **[** **]**, **-** **=** | previous / next pattern, tempo |
| **Ctrl Z**, **Ctrl Y** | undo, redo |
| **Ctrl E**, **Ctrl M** (macOS: **Cmd Shift M**) | export the pattern as WAV, as MIDI |
| **Ctrl =**, **Ctrl -**, **Ctrl 0** | zoom in, out, back to the display's scale |
| **Shift C** | next colour scheme |

## Files

Everything is saved on its own, in the user data folder: `%APPDATA%\orDrumbox` on Windows,
`~/Library/Application Support/orDrumbox` on macOS, `~/.local/share/ordrumbox` elsewhere
(**File > Change user data folder...** moves it; **Help > About** gives its path).

| File | Holds |
|---|---|
| `library.json` | patterns, songs and the synth presets edited |
| `kits.json`, `samples/` | the kits as edited, and the audio added to them |
| `settings.json` | mixer master, preferences, and where you left off |
| `songs/` | projects: a library saved under a name, as an `.odbox` file |
| `exports/`, `backups/` | the first folder offered to exports; files moved aside by a reset or a restore |
| `mcp.json` | the port and token of the AI client link |
| `last-crash.txt` | the report of the last crash, to attach to an issue; it is never sent by itself |
| `startup-error.txt` | why the app could not start, the last time it could not |
| `ordrumbox.lock` | held while the app runs: a second one started warns, since both would write the same library |

**File > Back up user data...** copies your work to a folder, and **File > Restore user data...** puts it back.

## License

MIT: see `LICENSE`. The text fonts: Pixel Operator Mono 8 by Jayvee Enaguas, in
the public domain (CC0): `assets/fonts/LICENSE-PixelOperator.txt`; Atkinson
Hyperlegible Mono by the Braille Institute and Maple Mono by the Maple Mono
Project Authors, under the SIL Open Font License 1.1:
`assets/fonts/LICENSE-AtkinsonHyperlegibleMono.txt` and
`assets/fonts/LICENSE-MapleMono.txt`.
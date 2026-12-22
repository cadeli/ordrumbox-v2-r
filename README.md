# orDrumbox v2 (Rust)

This native version is the current orDrumbox. It replaces orDrumbox V1, the old Java drum
machine, and the earlier JavaScript/web version (<https://github.com/cadeli/ordrumbox-v2>),
which still runs in a browser but does less; the files it saved open here.

## Download

- Download page: <https://www.ordrumbox.com/download/download.html>
- GitHub releases: <https://github.com/cadeli/ordrumbox-v2-r/releases>

The app is a single program with its `assets/` folder next to it (on macOS, both inside
`orDrumbox.app`). In the file names below, `<version>` is the release's tag, such as `v0.1.6`.

On Windows, a release holds a setup and a zip:

- `ordrumbox-<version>-windows-x64-setup.exe` installs orDrumbox in `Program Files`, with a
  Start menu shortcut. Running the setup of a newer version updates it; your library is kept, and File > Demos...
  has the new demos. Help > Factory reset... restores the starter library as shipped (your files are
  backed up first). Uninstalling
  (Windows settings, or the Start menu) removes what the setup installed, never your library
  and settings in the user data folder. The setup is not signed: Windows may warn about an
  unknown publisher (More info > Run anyway).
- `ordrumbox-<version>-windows-x64.zip` is the same app without setup: unzip it anywhere
  and start `ordrumbox.exe`.
- On Linux, `ordrumbox-<version>-linux-x64.zip` holds the same files as the Windows zip:
  unzip it anywhere and run `./ordrumbox`. The binary is built against the system's ALSA
  and X11 libraries; on a Debian-like distribution, `sudo apt install libasound2
  libxkbcommon-x11-0 libxkbcommon0` installs what it links at run time. The window has
  the orDrumbox icon on its own; for the launcher entry and the icon in the application
  menu, copy `ordrumbox.desktop` to `~/.local/share/applications/` and `ordrumbox.png`
  to `~/.local/share/icons/`, and put `Exec=` in the `.desktop` file on the full path of
  `ordrumbox`.
- On macOS, `ordrumbox-<version>-macos.zip` holds `orDrumbox.app`, with the icon: unzip it,
  move it to Applications. It is not signed: the first time, right-click > Open.

## Documentation

- User manual: [`docs/user-manual.html`](docs/user-manual.html), with its
  screenshots in `docs/images/screenshots/`.
- Screenshots of each part of the window, with legends:
  [`docs/screenshots.html`](docs/screenshots.html).
- AI clients (MCP): [`docs/mcp-guide.html`](docs/mcp-guide.html).
- Building from source, tests: [`DEVELOPMENT.md`](DEVELOPMENT.md).

## The library

Your library starts with the starter library: a funk song and a few beats. The other demos
are in **File > Demos...**, by style (house, techno, funk and disco, latin and afro…), shown
at the first start as one row of tiles: Left and Right choose (the arrows at the sides of
the row and the bar under it scroll a page), and the style chosen is summed up below. Enter
or a click on a tile lists its songs and patterns with their descriptions, and Enter or a click copies the one chosen into your library and plays it (the All patterns line, under the songs, copies every pattern of the style at once; a song brings
the patterns it plays). Edit > Undo takes it out again. What your library already holds
under the same name is kept, never replaced. File > Load the starter library... puts the
starter library in the place of yours (one undo step).

User data is saved under the OS user data folder
(`%APPDATA%\orDrumbox` on Windows, `~/Library/Application Support/orDrumbox` on
macOS, `~/.local/share/ordrumbox` elsewhere).

The library's name and whether its edits are saved show at the right of the
menu bar: *saved*, *modified* (saved a moment after the last edit), *new*
(a copy of the starter library, written at the first edit), *save failed*, *not saved*
(no user data folder). The window's title carries the name too, followed by
the state when the edits are not safe on disk (*Name • modified*, *• save failed*, *• not saved*).
Help > About gives the file's path.

## MIDI

MIDI goes both ways, with one place per track of the pattern playing (or selected):
a drum track is on channel 10 at its instrument's GM key (KICK 36, SNARE 38…), whatever
the note's pitch. Any other track (melodic, unknown name, a second track of one drum) has a
channel of its own (1–9, 11–15, in track order), its notes on the key of their pitch: the
track's pitch 0 is its sample's root note, C3 (48) without one and for a synth. Past the 14
channels, the tracks left take keys of channel 10 from 84 up.

- **In**: a note on a track's channel plays that track at the note's pitch; a note on any
  other channel plays the drum track with that key, at its velocity, whether the pattern
  plays or not.
- **Pattern by note** (in): a note on channel 16 chooses a pattern: key 0 (C-2, or C-1 by
  the keyboard's naming) is pattern 1, key 1 pattern 2… up to 128. It applies at once: a
  pattern playing is left for the new one from its first beat. No track is on channel 16, so
  the melodic tracks use channels 1–9 and 11–15, and the tracks left past them take keys of
  channel 10. A pattern the library does not have is refused, and the status line says so.
- **Out**: the notes the pattern plays go out where they come in, with their pitch (the
  track's transpose and pitch LFO included), as long as the note (a step of its track unless
  its **Length** says otherwise). Muted tracks send nothing. A clip recorded from this output
  and played back into the input plays the same tracks at the same pitches.

## The grid

One row per track, a page of beats across: 4 beats, or 8 or 16 when the window is wide
enough for steps of a usable size. A click on an empty step adds a note and selects it; a
click on a note selects it (the note editor shows it) and a double-click deletes it, as in the
piano roll. Drag a note to move it in time or to another track; drag from an empty step to draw
a zone. The notes stacked on one step (a chord) share its cell side by side, each clicked
on its own, and a step's right-click menu adds a chord. The track editor's **Chords** tab is a wheel
of the seven chords that fit the pattern's key: click one to hear it, drag it onto a step of the grid, of Orbit
or of the piano roll, or add it at the cursor (its button, a double-click or **Enter**), which goes on to where the chord ends. A click anywhere on a track's row (its
name, boxes, volume slider, VU stripe or steps) makes it the track you edit, framed and shaded
from end to end. The list at the top of the track editor chooses it too (in song mode, among the tracks of the whole song), and tells the sound each one plays. A track's right-click menu (on its name, its boxes or around its volume slider, whose own menu types a value) sets its **Steps per beat** (triplets, 16ths…) and its **Loop length** without leaving the grid. A note that locks the filter, the reverb or the delay wears a white mark on top of its cell, in the left, middle or right third. A zone, here and in the piano roll,
has a move icon on its top left corner (drag it to move its notes) and an icon on each edge
(drag it to resize the selection). When the tracks do not all fit, a scroll bar at the right
(or the wheel) scrolls them. The lane under the rows names the track it shows. The bar beside **+ NEW TRACK** scrolls
the beats: drag its thumb, or the wheel with Shift held. The two ends of the thumb zoom (drag
one: the other stays), as does Ctrl+wheel around the pointer; down to one beat across. Under the
rows, the **lane** shows one setting of the track editor's track, a bar per note (side by side
when several notes share a step): **VELOCITY**, **CHANCE** (its probability), **RETRIG**
(how many times it plays), **PAN**, **PITCH** (whole semitones, the middle is no change), **LENGTH** (how long it is held, in steps, up to 16 in the lane: a longer note fills its bar) or **SHIFT**
(how early or late it plays, off the grid), picked by the list on its left. Click a bar to set
its value at that height, or drag across the bars to draw them; a drag is one undo step. A bubble gives the
value as you draw and when the pointer rests on a bar. Right-click a bar for a menu: **Reset this step** or
**Reset all notes** puts the notes back to the setting's default (a lock is cleared). Drag the lane's bottom edge (the strip just under the bars) to set its height; **Automatic height** in the same menu gives back the default.
The lane hangs just under **+ NEW TRACK**, the track's name and the list left of the bars, at their foot. By itself it takes the room the rows leave up to 128 px tall (or the height you drag it to, up to 960 px); the rest stays empty under it.

The last three settings in the list are **parameter locks**: **FILTER** (the track's filter cutoff, 20 Hz to
20 kHz), **REVERB** and **DELAY** (the track's reverb and delay mix) while the note plays. A note
without a bar has no lock and leaves the track's own setting; a lock lasts until the track's next
note. Paint a bar down to the bottom of the lane to clear it. A lock turns on what the track has
off (a lowpass filter, a room reverb); a delay of type none stays off.

The **note editor** (the selected note's velocity, pitch, pan, trigger, retrigger,
euclidean, arpeggio and timing settings) is a strip under the grid, Orbit and the piano roll, the
views that edit notes: one card a group, all on one screen, in the synth editor's look (knobs for
the note, spinners for whole numbers and choices, vertical faders for the rest). A spinner's
screen is dragged up or down to step through it (Shift: finer); a click on it opens its list. The track
editor, on the right, holds the track's settings only.

A note's **Length** (a knob beside Velocity, Pitch and Pan, 1 step by default, from a quarter of a step to 1024
steps; the knob turns on a logarithmic scale, so the short lengths stay fine, and right-click > type a value sets
any of them) is how
long a synth note is held before its release, and how long the MIDI note sent or exported
lasts; a sample plays to its own end whatever the length. In the piano roll a note is as wide
as it is long: drag its right edge to draw it out. The bar under the piano roll scrolls and
zooms its beats like the grid's. Under that bar, the same **lane** as the grid's (the setting picked
by its list, at the left, and the same height) shows one bar per note of the roll's track, side by
side when several notes share a step: click or drag a bar to set that note's setting, right-click
for the reset menu, and drag the strip above it to set its height. Its **Shift** moves it off the grid, up
to half a step early or late, with its retriggers.

## Keys

Press **F1** in the app for the full keyboard shortcut list. Keys are the ones the
keyboard's layout marks (Ctrl Z is the key marked Z on AZERTY too), except the two rows
that play: 1–9 (mute, Shift: solo) and Q–P (hear a track) are read by their place. Common keys:

- **The header** is a row of cards, in the note editor's look: PLAY (mode, play, record,
  tempo, the master volume, and in its title **PANIC**, **CLICK** and **TAP**), PATTERN (the pattern list, its length, ◄ ► the pattern before and after, new, duplicate, and INFO: its name, description and tags in one form),
  SPECTRUM (the sound playing in 32 bands, from 30 Hz to 16 kHz), KIT and VIEW (the views, then **TRACK** and **NOTE**, which show or fold
  the track editor and the note editor). **The live bar**, at the window's foot above the help
  line, holds two cards in every view: GENERATE (style, ♫, the drum, bass and chord lines, scale,
  key, QUANT and CLEAR (humanize and compact are in the Edit menu), the groove, the NRG and CPLX
  macros), so a pattern is generated from the song view too, and LIVE: the Perform LED left of its
  title, the **EVOLVE** LED at its right end, the thirteen triggers on two rows and the **VAR** macro;
  in the song view, **ARRANGE** and its buttons instead. Everything that acts on the
  whole pattern is in the header or the live bar; the menus keep it too. A pink **SONG**
  badge starts the title of every card that acts on the song, and the mode (**PATT** or **SONG**, what
  Space plays) ends the PLAY card's title, whatever the view.
- **Generate, Evolve, Perform**: three ways the app writes or plays for you. **Generate** writes
  notes once, on a click, one undo step: the GENERATE card and the **Generate** menu (DRUMS,
  BASS and CHORDS, **Shift D**, **Shift S**, write that part alone); its style list, scale, key and
  knobs change no note, they wait for the next click. **Evolve** writes new lines
  loop after loop on the tracks in Evolve: the EVOLVE LED of the live bar (or **Live >
  Evolve (every track)**) puts every unlocked track in Evolve, or out of it. **Perform** (below) plays moves
  over the notes without changing them. The **VAR** slider of the live bar sets how much Evolve and
  Perform change from loop to loop. A track is **manual** (generation and Perform may change it),
  in **Evolve** (Evolve too; its **↻** box lit) or **locked** (nothing changes it; its padlock box
  lit): a click on the **↻** or padlock box under **M** / **S** in the grid, the track editor's
  Generate tab (**Evolve**, **Lock**, one turning the other off) or **Pattern > Track in
  Evolve** / **Lock the track** set it.
- **Perform**: thirteen triggers to play the pattern live, without touching its notes. One
  pressed while a pattern plays starts on the next beat, in time, and plays to the end of the
  loop (a tenth of a second before a beat, it waits for the beat after). One whose move falls
  on a beat already past (FILL, ECHO and REPEAT on the last beat, pressed during it) plays on
  the next loop. Pressed again while it is heard, it stops on the next beat; before it is
  heard, it is called off. Held (the mouse on its button, or its key) past the first beat its move is
  heard, it stops on the next beat once let go: hold DROP, let go just before the one. A click leaves it on
  to the end of the loop. A SWAP pressed during the loop trades only notes still to come. **FILL** (**Shift F5**): a roll on the loop's last
  beat, louder and louder, the other drums out: the snare's, else a clap's, a percussion's,
  a cowbell's, a hat's or the kick's. **DROP** (**Shift F6**): the kick and the bass out for the loop. **SWEEP**
  (**Shift F7**): a low-pass filter opening over the loop, on the tracks without a filter of
  their own or with a low-pass. **ECHO** (**Shift F8**): the loop's last beat thrown into the
  echo, kick and bass aside. **SWAP** (**Shift F9**): two, four or six notes of the bass or of the
  lead (one of them, drawn, never both) traded two by two: the last note of a beat plays the pitch,
  velocity and length of the last note of another beat, the rhythm unchanged; never two notes of one
  pitch, nor a track playing chords. Eight more have a button but no key: **Octave**, every other note of the bass or of the lead an octave up;
  **Double**, the notes of a drum (never the kick) doubled half a step later, softer;
  **Shuffle**, the steps of a hat, a clap, a cowbell or a percussion shuffled, as many notes
  on other steps; **Percs**, ghost notes now and then on the empty steps of the percussions,
  claps and cowbells; **Repeat**, the loop's first beat played again on its last, on every
  track; **Half**, the drums at half time, the first half of the loop stretched over it;
  **Reverse**, the steps of a drum played back to front; **Gate**, the hats and the melodic tracks
  (bass, piano, organ) cut every other sixteenth, a trance gate, a long note still heard between
  the cuts. Each draws its track, or its notes,
  anew at each loop. Several can be armed for the same loop. A button lights in yellow
  while it waits for its beat or its loop, in green while its move is heard (the last beat for
  FILL, ECHO and REPEAT, the whole loop for the others). They are in the live bar and the **Live** menu;
  not in song mode. The Perform LED of the live bar, left of LIVE (lit while on), or **Live > Perform auto**,
  lets the pattern do it alone as it
  plays, following the song form of Evolve: the melodic tracks wait in the first half of
  the intro, a break section drops the kick and the bass, the last loop before a new section
  sweeps then fills, echoes or repeats its first beat, and the loops in between now and then
  lose a hat or a percussion, get a bitcrush or a saturation, or play their notes reworked
  by a swap, an octave, a double, a shuffle, percs, half time or a reverse. The **VAR** macro sets how often (none at
  0); a locked track never moves. The fills, drops, sweeps, echoes and swaps it plays light their
  buttons as if pressed: yellow from the loop before, green while heard. It is saved with the pattern, one undo step, and the WAV
  and stem exports play it as it was heard (not the MIDI export).
- **YOUR TRIES**, the last card of the live bar: what the generations made of the pattern (♫, DRUMS, BASS, CHORDS, a
  track's new line or random notes), and what it was before, seven places in all. Each is a small picture of its first
  measure; a click goes back to it, in one undo step (the pattern's name stays; the tempo follows only
  when the style is another one). The one shown has a ring. **KEEP** puts the pattern as it is among them with a heart, so
  that no newer try takes its place; lit, it lets it go. Without a heart, the oldest leaves its place to
  the newest. The tries last until the project or the app is closed; your own edits are not tries, but KEEP holds them too
- **STUTTER**: four buttons side by side in the live bar, right of the triggers' first row, **1**, **1/2**, **1/4** and
  **1/8** (**Shift F1** to **Shift F4**), a loop roll as on DJ decks. Held while a pattern plays, every
  track plays the stretch it heard last, a beat or that fraction of one, again and again, from the next
  beat (or half, quarter, eighth of a beat); held past the loop's end, it goes on. Let go, it stops on the
  next one and the pattern plays on where it would have been; **clicked**, it goes on to the start of the
  loop, where the pattern plays again. A stutter held while another is lets that one go. Its button lights
  in yellow while it waits for its first stretch, in green while heard. Clicked or held, it has no line in
  the menus; not in song mode.
- **PATT** / **SONG** (the mode switch of the header): what **Space** plays, the
  pattern in a loop or the song. The switch is the only thing that chooses the mode:
  opening the song panel (F3, the header's **SONG** view) shows it without changing
  the mode, and a pattern playing plays on. The other views (grid, Orbit, piano roll, synth,
  mixer, stage, and their keys) leave the switch as it is. In song mode the grid, Orbit
  and the piano roll show the pattern the song is playing, with its playhead. In song mode,
  a change to a track (volume, pan, mute, solo, sound, effects, any setting) is made to
  the track of the same instrument in every pattern of the song, in one undo step; the
  notes and the track's length stay each pattern's own. Back from the
  song to the pattern, the pattern keeps the song's tempo.
- **The PATTERN list** of the header opens on the styles, each with how many patterns it
  has; a style opens its patterns. Typing searches every pattern by name; the pattern playing
  is marked ► in green. A pattern's style is its first tag that is not a feature
  (bass, chords, lead, pad, synth, organ, strings, brass, piano, clavinet, arpeggio,
  polyrhythm, polymeter). Its tags are edited in the header's INFO form, or with Pattern > Tags...: `funk, bass, chords`, the style first. Style tags teach the
  learned styles; features do not.
- **Space**: play / stop. A song stops where it is and **Space** goes on from that
  measure; **Home** (or the keypad's **Enter**) goes back to the first beat, or measure.
  A **drag** on the song panel's ruler selects the part of the song that plays in a loop:
  whole measures, beats or steps, as fine as the ruler is marked at that zoom. The ruler
  tints it green, with a mark at each end; drag a mark to move that end (on the same
  lines). Another drag selects a new loop. **Ctrl + L** (Play > Loop) turns the
  loop of what the mode plays off and on again (in pattern mode the pattern's, even with the
  song panel open; the panel's **LOOP** button and ruler menu are always the song's): off, it stays on the ruler in grey, its ends still movable. In the
  song, **Ctrl + L** or **LOOP** without a loop makes one over the clips selected, else over
  four measures from the playhead. A **click** on the ruler only puts the cursor on the
  measure clicked. A **right-click** on the song's ruler opens its menu: turn the loop on or
  off or remove it (as Play > Clear the loop), **insert** a measure there or **delete** it,
  **repeat** or **delete** the loop's measures. Clips and automation lanes move together; a
  clip across the place is cut there, its second part starting its pattern over. **Shift + click** on the ruler loops the song from the cursor's measure to
  the one clicked.
  The rulers of the grid and of the piano roll work the same way for the pattern shown: a
  **drag** selects the steps that loop (the steps of the track whose cursor is in the grid,
  or of the roll's track), a **click** puts the play cursor on a step, which the pattern goes
  on from at once when it plays, and from which it plays next time (**Home** brings it back to
  the first beat), **Ctrl + L** and the **right-click** menu turn the loop off, on, or remove it.
  A **double-click** on a clip of the song panel opens its pattern in the grid, in
  pattern mode; while the song plays, the song plays on and the grid stays on that pattern.
- **The song panel**: the song's timeline, one row per pattern, each clip bearing its
  pattern's name; the ruler goes a few measures past the song's end, where clips can be
  added, pasted or dropped. Under it, the song's description (a click edits it). The
  project's name, description, save, open, export and import are in the **File** menu. In the
  header, the **SONG** card has the song list, **NEW**, **DUP** (a copy of the song),
  **REN** (rename) and **DEL**; the **ARRANGE** card, **LOOP**, **CLEAR** (the loop removed),
  **REWIND**, **FOLLOW** (the view turns its pages with the playhead; scrolling sideways
  while the song plays turns it off), **ZOOM -**, **ZOOM +**, **FIT** (the whole song across
  the panel), **RESUME** (every lane taken back, played again), **WAV**, **STEMS** and
  **MIDI** (the song exported), **+ MEAS** and **- MEAS** (a measure inserted or deleted at the
  playhead).
- **Shake it up**, in the same card (and the **Song** menu), for a song that sounds too tidy:
  **SWAP** makes two different parts trade places (the first and the last stay when others can),
  **BREAK** drops the end of a part to its calmest just before the next one, **FINISH** makes the
  last measures climb to the wildest energy. SWAP and BREAK pick at random: undo (**Ctrl + Z**)
  and click again for another. The patterns are never changed, only the song.
- **The rows of the song panel**:
  each row has **M** and **S** beside its name, to mute or solo it in this song (saved with
  it, and heard in its exports). Clips of a row that lie over each other are marked red
  where they do. The track editor is folded in the song panel until **F2** shows it.
- **The energy hills**, over the song panel's ruler: one hill per clip, as high as the clip
  is intense. Pull a hill **up** and that part plays louder, with light hits added between
  the others; pull it **down** and it plays softer and darker, its weakest hits gone. Only
  that part of the song changes, never the pattern, in playback and in the song's WAV exports; a hill
  not touched plays as written. A click on a hill selects its clip; a **right-click** picks an energy, from
  **Wildest** to **Calmest**, or **As written** again.
- **Song panel clicks**: the left button acts, a **right-click** opens the menu of what is
  under it. A **double-click** on an empty cell adds the row's pattern there (a single click
  only selects nothing). A click on a clip selects it, **Shift + click** adds it to the
  selection or takes it out, **Ctrl + A** takes them all, **Esc** none. The clips selected
  move together when one is dragged; **Delete** removes them, **Ctrl + D** repeats them right
  after themselves, **Ctrl + C**, **Ctrl + X** and **Ctrl + V** copy, cut and paste them (at the
  measure under the pointer, else the cursor's), **Alt + Left / Right** moves them a measure.
  A **drag** from an empty cell selects the clips its rectangle touches (**Shift**: added to
  those selected). A right-click on a clip also splits it at the measure clicked. Drag a
  clip's **right edge** to repeat its pattern for longer or shorter, in whole repeats
  (**Shift**: by beats). A click on a row's name shows its pattern;
  a drag moves the row, in that song only. The row of the pattern the editors show is marked.
  **Up** / **Down** scroll the rows, **-** / **=** set the song's tempo, and the **Edit** menu acts on
  the clips. In the song panel, the KIT card's **SYNTH**, **ASSIGN** and **RANDOM** (**Shift H**, **J**, **K**)
  change every pattern of the song. Each edit is one undo step. The help line at the bottom of the window says
  what the mouse does on what is under the pointer, in every view. A name that has a menu
  is drawn lighter under the pointer, with a **v** at its end, and a menu line that has a
  key shows it at its right end.
- **+ NEW PATTERN** in the song panel, at the end of the song's rows and above the
  automation lanes, opens the PATTERN list's styles, each with its patterns; the one
  picked is added to the song at the playhead.
- **Automation lanes** in the song panel: **+ NEW AUTOMATION**, under the song's
  rows and lanes, lists the instruments the song's patterns play; pick one, then the control: **Mute**,
  **Solo**, **Volume**, **Pan**, **Cutoff**, **Q**, **Echo send**, **Reverb send**, **Reverb mix**,
  **Delay mix**, **Delay feedback**, **Saturation**, **Bitcrush**, **Hard clip**, **Comp mix**,
  **Transpose**, **Probability** or **Groove**, and a lane for it appears under the patterns. The panel opens zoomed in
  far enough to show each step (a sixteenth note). Press a step and **drag** along the
  lane to select steps. On a Mute or Solo lane, from a step that is not on, the selection
  is switched on; from a step that is on, it is switched off. On a Volume lane, the height
  you press at is the level, as on a fader: the top is 0 dB, the middle about −15 dB, the
  bottom silent. On a Pan lane the top is right, the middle the center, the bottom left; on a
  Cutoff lane the top is 20 kHz and the bottom 20 Hz, the middle about 630 Hz; on a Q lane the
  bottom is 0.71 and the top 18.7. On the other lanes the bottom is 0 and the top the knob's
  most (100 %, 95 % for the delay's feedback); a Transpose lane goes from −24 to +24
  semitones, in whole semitones. A drag draws a line from it to the pointer's height, which
  plays as a smooth glide; a level set on one step alone (a click) holds for its step. While you draw, and when the mouse is over a lane, a tooltip gives the
  value under it (`KICK Volume -4.5 dB at 2.3`). A press on the line of a level already
  drawn grabs its segment (from its change to the next): drag up or down to move it as one.
  A lane can be one to four rows tall: drag its bottom edge in the names column, or use
  **Taller** / **Shorter** in its menu (saved with the song); a new Volume, Pan or Transpose
  lane starts two rows tall, with a dashed line at its neutral value (0 dB, center, 0 st).
  A **drag with the right button** erases the selection, back to
  what the patterns say; on a level's lane, a **right-click** opens the value's menu: type
  it (in the lane's unit) for the segment, or erase it. A level lane two rows tall or more
  shows its range under its name. The selection is made of whole measures, beats or steps, as fine
  as the ruler is marked at that zoom; hold **Shift** to select steps at any zoom. Only
  the steps selected change. Where a lane sets nothing, the instrument plays as its
  patterns say. A solo that is on silences every other instrument of the song; any other lane
  replaces the track's value (and its LFO) where it is set. A cutoff lane filters a track
  whose filter is off, as a lowpass; an effect lane plays its effect even with its light off,
  but a reverb or a delay of type `none` stays off, and a slap delay stays one echo.
  Transpose, Probability and Groove act on each note as it starts, at the value of its step:
  a transposed note keeps its pitch to its end (the track's transpose LFO still moves it), a
  probability lane decides each note on its own (a repeat too), and a groove lane sets how much of the track's groove plays (a
  straight track swings in pairs of steps). A click, left or
  right, on a lane's name opens its menu: **Bypass lane** (it is kept but not played, drawn
  dim with a **BYP** badge; the badge or **Play the lane** brings it back), **Move up**,
  **Move down**, **Taller**, **Shorter**, clear all its points, delete the lane, or delete
  every lane. Lanes, and their bypass, are saved with the song.
- **Automation and the mixer** while a song plays: the mixer shows what the lanes set (a
  fader moves with its Volume lane, a Pan or a send knob with its lane, M and S light with
  their lanes), and so do the grid's volume sliders and M S boxes and the track editor's
  knobs that have a lane (Volume, Pan, Cutoff, Q, the effects' amounts). Moving a control that
  has a lane takes it back: the lane is no longer played for that instrument, and the
  control keeps the value you gave it. It shows: the control gets an orange mark in its
  corner (the mixer's, the grid's, the track editor's), and the lane is drawn dim with an
  orange **OFF** badge beside its name. A click on the badge (or **Re-enable lane** in the
  lane's menu) plays that lane again; **Play > Resume automation** plays them all. With **REC**
  (beside PLAY in song mode) or **Play > Record automation** on, moving a mixer control (or a track on the stage) while the song plays writes its lane
  instead (the lane is made if there is none; the track itself is left as it is): a fader
  or a knob that can have a lane writes its level on every step
  under the playhead for as long as you hold it; M or S
  writes its new state from the playhead's step to the lane's next change. Each gesture is
  one undo step.
- **Song panel zoom**, as on a DAW timeline: drag an end of the thumb of the
  song's horizontal scroll bar (its light handles) to show more or fewer measures,
  the other end staying where it is; drag its middle to scroll. **Ctrl + wheel** over the
  song zooms around the measure under the pointer.
- **The pointer** tells what a drag does: a hand over the thumb of any scroll bar (a
  drag scrolls; it closes while held), sideways arrows over the song panel's zoom
  handles.
- **F9**: metronome (a click on every beat, the first of a measure higher), **F8**: tap
  the tempo (tap on the beat; a pause of 2 seconds starts the count again)
- **The live controls** stay in the PLAY card in every view: **MASTER** is the mixer's master
  volume (the same value, saved with the master settings, not an undo step), **PANIC** (or
  **Play > Panic**) cuts every sound at once while the pattern or the song plays on (the echo and
  reverb tails ring out), **CLICK** is the metronome (lit when on), **TAP** taps the tempo
- **Ctrl R** (or **REC** beside PLAY, in pattern mode): record. While the pattern plays, **Q–P** also put a note on their track, on
  the step nearest to the playhead, in the track's loop when it loops sooner than the pattern (one undo step
  each; a step that has a note keeps it).
  With **Play > Record off the grid** on, a recorded note also keeps how early or late it
  was played, as its Shift
- **F11**: full screen, **Ctrl W**: close the window (as **Ctrl Q**)
- **Ctrl =** / **Ctrl -**: zoom a quarter at a time, **Ctrl 0** back to the display's scale with the text
  size. **Edit > Preferences > Text size** (normal, large +25%, larger +50%) sets the scale the UI starts
  from: the whole layout grows with its text, so no label is cut short. At normal size the layout needs a
  1280×852 window; a smaller one scrolls.
- **F1–F7** (also **Ctrl 1–7**, for the keyboards whose F keys want Fn): the shortcut list,
  track editor, song panel, piano roll, grid, synth editor, note editor (shown or folded)
- **Ctrl 8**: Orbit (View > Orbit, the **ORBIT** button): the pattern on a record, a ring per track, the first
  in the middle, and an arm that goes round as it plays. A turn is the whole pattern, or 8 beats of
  a longer one: ◄ ► (or the wheel) show the others, **Ctrl + wheel** puts more or fewer beats on a turn.
  A click on an empty step adds a note, a click on a note plays it, a double-click deletes it, and a drag
  moves it along its ring or to another; the smaller notes are the ones a loop, a retrigger or an arpeggio plays again.
  Beside the record, each track has its mute, its solo and its loop length: a ring with a short loop starts over at the
  white line, while the others go on. The DJ in the middle plays or stops. **Esc**: the grid again
- **Ctrl 9**: the stage (View > Stage, the **STAGE** button): the mix seen from the listener's place. Each track
  stands on a stage: left or right by its pan, at the back when it is quiet and at the front when it is loud. Drag it to
  place it (pan and volume at once, one undo step); a click selects and plays it, a double-click mutes it (it falls
  asleep), a right-click opens the track's menu. The selected track has two yellow grips: pull the one on its halo up for
  more **reverb**, the one on its ghosts away for more **echo** (the mixer's sends; a double-click on a grip closes its
  send). Beside the stage, each track has its mute, its solo and its two sends. **Left** / **Right**: the track before or
  after, **Shift + arrows** move it. The DJ at the back plays or stops. **Esc**: the grid again
- **BINAURAL**, over the stage's list (or Play > Binaural): for headphones only. Each track is heard from where it
  stands, ahead or beside you, near or far, instead of being panned. The exports (WAV, stems) are made the same way
  while it is on; switch it off to listen, or to export, for loudspeakers
- **View > Simple view**: the grid alone, both editors folded (again: both shown). The first
  start opens in it; later starts open as the window was left.
- **Cards**, in the synth editor's preset bar: the list of its cards, ▼ shown, ► folded; a pick
  folds a card down to its power LED and title, or unfolds it. Only you fold a card, and the
  cards folded stay folded at the next start.
- **Breed**, in the same bar: the preset and eight children of it, each a character. The mouse on a
  child plays it (and the keyboard plays it at any pitch); a click makes it the parent, and eight
  others are born of it. **Close cousins / Total strangers** sets how far they go, **Mix with** gives
  them a second parent, **Eight new ones** draws others, **Save this sound** keeps the sound as a
  preset of its own and gives the first preset back as it was. Each choice is an undo step, and the
  undo brings the family back. **Esc**: the cards again
- **F12**: the mixer (View > Mixer, the **MIX** button): a strip a track with its equalizer
  (EQ High, Mid and Low, 12 dB up or down), echo and reverb sends, pan, mute, solo and fader,
  then the shared echo and reverb, then the master bus. Under a strip's **M** and **S**, seven LEDs show which effects of the track editor's
  **FX** tab are on (reverb, delay, saturation, compressor, sidechain, filter, EQ, in that
  order; the mouse over one names it); a click on one opens the track on its FX tab. The
  grid shows the same seven marks under each track's volume slider, when its rows are tall
  enough; the mouse over one names it too. **Left**/**Right** go from track to track; when the strips do not all fit, a scroll
  bar under them scrolls them (the wheel on a strip too). The master's fader is as tall as a track's, beside the
  spectrum, which keeps a margin on all four sides. **Esc** goes back to the grid
- **Piano keyboard**: in the synth and kit editors the keys play the preset or sample selected (two
  rows, same place on every layout: **Z..M** and **Q..P**); **Left**/**Right**: octave down/up
- **Ctrl K**: kit editor, **Ctrl M** (macOS: **Cmd Shift M**): export MIDI (**Ctrl E**: export WAV)
- **Kit editor**: **Up**/**Down** choose the sample, **Enter** hears it, **Delete** removes it, **Shift N**
  normalizes the kit, **Shift E** exports its mapping, **Left**/**Right** move the keyboard's octave, **Esc**
  closes it
- **Try others**, in the kit editor (or Kit > Try other sounds): the sounds of every kit for the track's
  instrument (kick, hi-hat, tom...), each a character, one per kit: soft on the left, hard on the right,
  short at the top, long at the bottom. The mouse on one plays it, in the pattern while it plays; a click
  puts it on the track (an undo step). **Up**/**Down** go from track to track, **More sounds** shows the
  next ones, **Esc** goes back to the kit
- **Ctrl F**, or **Search** at the end of the menu bar: type a few letters of what you want to do
  (`export`, `quantize`, `new pat`), in any order, and every command of the menus that has them is
  listed with its menu and its key. **Up**/**Down** choose, **Enter** or a click runs it, **Esc**
  closes. A command that has nothing to act on is greyed out
- **Alt** plus a menu's first letter opens it; with any other key, **Alt** runs nothing. The tooltips, the
  menus and **F1**'s list show the same keys, **Cmd** for **Ctrl** on macOS
- **File > Export pattern as WAV** (**Ctrl E**) and **as MIDI** (**Ctrl M**) first ask how
  many loops of the pattern the file holds (1 to 64, **Left**/**Right**); the count is kept for
  the next export, of either. Tracks in Evolve change their line loop after loop in both
  files alike. The MIDI file's measures are the pattern's: 3/4 for a pattern of 3 beats, 5/4
  for 5, 4/4 for 4, 8 or 16
- **File > Export song as MIDI** (**MIDI** in the song panel): the whole song in one file, one
  track per instrument, at the song's tempo, in 4/4. It has the notes the song plays, with the
  energy of each clip, the rows and tracks muted, and the mute, solo, transpose and probability
  lanes; the lanes of the sound (volume, pan, filter, sends) and the groove are not in it
- **File > Export pattern stems / Export song stems**: one WAV per track in a folder of its own,
  taken before the master bus; tracks with no sound are left out
- **Ctrl -** / **Ctrl =**: zoom out / in a quarter at a time (×1, ×1.25, ×1.5… up to ×4,
  the keypad's keys too), **Ctrl 0**: the display's scale, **View > Zoom: fit to
  window**: the biggest of these scales the window shows whole. The zoom does not depend
  on the window's size: a window too small for it gets scrollbars (drag them,
  click beside the thumb, or turn the wheel where nothing else takes it). A
  window goes down to 320×200. The
  zoom is kept in `settings.json` (`uiZoom`, scale units added to the
  display's, such as `0.5`; whole numbers from earlier versions still read). A
  display at 150 % shows at ×1.5.
- **Shift + C** (View > Next colour scheme): the next of four colour schemes: Indigo, Graphite (a
  neutral grey), **High contrast** (white on black, every text at least 7:1 against its ground), for low
  vision or a bright room, and **Cartoon**: a pastel ground for each view, white or vivid cards, a colour for each
  track's row, notes in the shape of their instrument (the louder, the bigger) and its character beside the track, outlined, many-coloured knobs, sliders and buttons,
  a bold rounded font (for text 12 pixels high and more), and a frame of its own: the views as
  icons, the spectrum as a rainbow, and the DJ at the bottom left, beside **ASK THE DJ** (GENERATE in the other schemes)
  and **MOVES** (LIVE), who works his records on the beat and says the messages. Its
  piano roll has a colour per note name, its song shows each clip's notes, its kit editor a card and a character per
  sample. Kept in `settings.json`
  (`colorScheme`: 1 for indigo, 6 for graphite, 7 for high contrast, 8 for cartoon).
- **Where you left off**: the app starts on the pattern and the song you had
  chosen, in the mode and the view you had open (grid, Orbit, piano roll, song panel, synth,
  mixer, stage), with the track editor, the note editor and the kit editor shown
  or hidden as you left them. It is kept in `settings.json` (`resume`) when you quit.
- **M** / **S**: mute / solo the track under the cursor. The letters that change
  every track want **Shift** (B: the pattern again in its style, C: the next colour
  scheme, D: new drum lines, G, H, J, K: a random kit, synth sounds, Auto sample on
  every track, random samples, X: random notes), so a
  slip off the play rows does nothing; the pattern's length has no key (the
  header's beats list and the menus change it).
- **Ctrl A**: select the whole pattern as a zone. **Shift + arrows** grow a zone from the
  cursor, **Ctrl + click** on a step takes it into the zone (it stays a rectangle); copy,
  cut and delete then act on it.
- **Edit > Quantize...** moves notes towards the lines of a grid (1/4, 1/8, 1/16 or 1/32 of a
  note) by a strength of 25, 50, 75 or 100 %. It takes the zone selected, else the track under
  the cursor, else the whole pattern. At 100 % on the track's own grid it takes the shift off
  notes recorded with *Record off the grid*; a coarser grid also moves their steps (a step
  halfway between two lines goes to the later one); a lower strength keeps what is left as a
  shift. A note pushed past the pattern's end or start wraps round it. One undo step.
- **Edit > Humanize...** plays the same notes (the zone, else the track under the cursor, else
  the whole pattern) a little early or late, and a little softer or louder, by a random amount:
  **Timing** up to ±5, 10, 20 or 30 % of a step (a note stays within half a step of its own),
  **Velocity** up to ±5, 10, 20 or 30 % of the note's (a ghost note stays a ghost); 0 leaves it as it is. Each run
  draws again, on top of the last; one undo step each.
- **Alt + arrows** on a selected note in the grid: up / down a semitone of pitch, left /
  right one step in time (in the piano roll, **Shift + arrows**, and its drag follows the
  same axes: up / down the pitch, sideways the time).
- **Edit > Preferences...** (**Ctrl ,**) gathers the sound output, the MIDI ports and clock,
  the metronome and the toasts in one window. Up / Down go from one setting to the next,
  Left / Right or a list's arrows change it, Enter or a click on a list goes round its
  options and flips an ON/OFF button; **OK** applies, **Cancel** or **Esc** leaves everything
  as it was. The sound
  output and the MIDI input are kept in `settings.json` (`audioDevice`, `midiInput`: empty
  is the system's device or the first port, `"off"` no MIDI). A new output starts the sound
  again; a device gone gives way to the system's, and the status line names the one in use.
  The MIDI output (`midiOutput`: a port's name, none by default), the clock it sends
  (`midiClockOut`, `true` or `false`) and the clock followed (`midiClockIn`) are kept there too.
- **MIDI keyboard or pad**: the notes it plays sound
  the pattern's tracks, drums by their General MIDI key (kick 36, snare 38…), a melodic
  track on its own channel at the note's pitch. With **Ctrl R** on and the pattern playing,
  each note is also written to its track, on the step nearest to the playhead (in the
  track's loop, as **Q–P**), at the velocity played (one undo step each).
- **MIDI output**: the notes the pattern plays go out of the port chosen in the
  Preferences ("MIDI"): drums on channel 10 at their GM key, any other track
  on a channel of its own at its pitch, as long as the note. They leave when the block that
  plays them is rendered, so a sound device with a long buffer plays a few milliseconds after
  them. Choosing another port, or leaving the app, ends the notes still held on the
  instrument ("All Notes Off" on every channel).
- **MIDI clock out** (with a MIDI output): the app sends 24 pulses a beat while it
  plays, **Start** from the first beat, and **Song position** then **Continue** when a song
  plays from a later measure, and **Stop**: a drum machine or a synth set to an external clock
  plays along. The clock follows the tempo, the pattern's length and the swing.
- **MIDI clock in** (with a MIDI input): with *Follow MIDI clock* ON, the machine
  sending to the input is the master. Its **Start**, **Continue**, **Stop** and **Song position**
  start, stop and place the transport; its pulses set the tempo, to a tenth of a beat a
  minute, and keep the playing in step with it. Nothing plays until it starts, so Space does
  nothing while following: turn it OFF to play on its own again. A master that stops
  sending pulses for a second stops the transport.
- **Edit > MIDI controls...** binds the knobs of a MIDI controller. Choose a control with Left / Right (the master volume, the shared echo's
  **feedback** (from the one set up to 0.99: a knob to make the echo build up), then each track
  of the pattern shown: **volume**, **pan**, **cutoff**, **mute**, **echo send**, **reverb send**
  (from the one set up to full: a knob to throw a sound into the echo); the first 16 tracks),
  go to **Learn**, press Enter and turn the knob: its control change (number and channel) is
  bound to it. One knob has one control and a control one knob; **Clear** lets it go. The
  bindings are kept in `settings.json` (`midiControls`). A knob moves its control on top of
  what the track has, so nothing is saved with the library and
  no undo step is made: volumes go from silence (knob down) to the one set; pan and cutoff
  go from the one set (knob in the middle: no change) up to the end of the knob, the cutoff
  by four octaves; a mute is on from the middle of the knob up, and shows on the track's mute
  box. A knob takes its control to its place as soon as it is turned, wherever the control was.
- **On macOS** the menus show **Cmd** in place of Ctrl (the same key here); redo is
  **Cmd Shift Z** (also Cmd Y), and export MIDI is **Cmd Shift M**: Cmd M alone
  minimizes the window.

## Files

The app writes `library.json`, `kits.json`, `settings.json`, `songs/`, `samples/` and
`exports/` in the user data folder. A **project** is the library saved under a name, as an
`.odbox` file in `songs/` (File > Save project, Open project...); a song is one of its
songs. File > Export selected song writes one song alone, with the patterns and synth
presets it plays, as an `.odbox` file: Import song into project adds it to the project,
Import project (replaces all) opens it in the place of the project. Pattern and track settings use camelCase keys; old (JS)
spellings are still read.

The app holds `ordrumbox.lock` there while it runs. Started a second time, it warns that
another orDrumbox is running and lets you quit or continue anyway (two windows can overwrite
each other's library). `ordrumbox --mcp` is not concerned.

The synth presets edited (added, changed from the assets' ones, or deleted: `null`) are part
of the library, under `synthPresets` in `library.json`, and in File > Export library: each library, each project, has its own, and each change is an undo
step (a knob turned is one). A preset of the assets it does not name plays as the assets hold
it. A library saved before has none of its own: it takes those of `synth_presets.json` (or
`generated_sounds.json`), which earlier versions wrote and which is now only read. File >
Import library adds its presets, replacing those of the same name; a song loaded keeps them.

A synth preset has two tags: its **instrument** (an instrument name: BASS, SYNTHLEAD, KICK...)
and its **style** (dub, chiptune, acid...). The lists that choose a preset (the synth
editor's, the track editor's synth screen) open as the instruments, then the styles, each
opening its presets; the arrows beside them still step through every preset. The synth
editor's **Tags** button edits them as `BASS, dub` (the instrument first); a preset without
an instrument is listed under `other`. A preset edited before the presets had tags takes
those of the preset of the same name in `synth_presets.json`.

File > Export kit with its samples makes a folder named after the kit, holding `kit.json`
(the kit's mapping, each sample's path the name of its file there) and the samples' WAV
files. Kit > Import folder as kit (or the folder dropped on the window) reads it back: the
samples are copied to `samples/imported/<kit>/`, the kit replaces the kit of its name. A
folder without `kit.json` is imported as before, each WAV's instrument guessed from its name.

File > Back up user data copies all of it (the library with its synth presets, `kits.json`,
`settings.json`, `samples/`, `songs/`) to a folder `orDrumbox-backup-<date>-<time>` (UTC);
File > Restore user data puts such a folder back, the files there moved to `backups/` first.

## License

MIT: see `LICENSE`. The text fonts: Pixel Operator Mono 8 by Jayvee Enaguas, in
the public domain (CC0): `assets/fonts/LICENSE-PixelOperator.txt`; Atkinson
Hyperlegible Mono by the Braille Institute and Maple Mono by the Maple Mono
Project Authors, under the SIL Open Font License 1.1:
`assets/fonts/LICENSE-AtkinsonHyperlegibleMono.txt` and
`assets/fonts/LICENSE-MapleMono.txt`.
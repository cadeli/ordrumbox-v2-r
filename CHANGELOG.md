# Changelog

## Unreleased

### New
- **A tape, a presence and a limiter on the master**, in the mixer: **Tape**, a saturation that fills the mids and leaves the lows
  clean, **Presence**, a lift of the mids and highs, and **Limiter**, which holds the peaks under its ceiling.
- **A switch for each stage of the master**: the compressor, the low cut, the presence, the tape and the limiter each
  have a card with an LED that turns it on and off, its settings kept. The compressor's curve and the high cut are gone.
- **Multiband**, a knob of the master's compressor: turned up, the lows, the mids and the highs are each compressed on their
  own, so that the kick no longer pulls the rest down. At 0 %, its default, the compressor is as it was.
- **A recommended kit for each demo**, at the end of its description, and the sounds it needs in that kit: fifteen kits have new
  basses, pianos, organs, leads, pads, bells, marimbas, brass and guitars to play notes with.
- **Strings and a dub siren in the kits**: a string ensemble in vintage60, a pizzicato in modal, a dub siren in zap.
- **Bells and mallets in the kits**: a marimba in latin_perc, a vibraphone in modal, a bell in metallic, a glass bell in fm
  and a chip bell in 8bits, each with its synth preset (LAT_MARIMBA, MOD_VIBES, MTL_BELL, FM_BELL, CHIP_BELL).
- **JAM**, the pads under the stage (Ctrl+6), to play live, in the place of the track editor. Thirteen large pads and four
  stutters, and a surface for the filter and the echo of the whole mix, with the tracks placed, mixed and muted above them.
- **Pedals** (**PEDALS** at the top right of the track editor, or **View > Pedals**): the FX tab in large, over any view; **FX**,
  at the same place, or Esc goes back. The effects of a track are seven pedals, in the order its sound goes through them, asleep
  while they are off. Over them, the shared echo and reverb with the tracks that send to them; the track that ducks this one
  holds it on a leash.
- **The stage**: click a track's name to mute it; pulled forward or back, a track keeps its pan. The list of the
  tracks is always beside it, and the DJ, the drummer and the guitarist take turns at the back.
- **Everything in JAM from a MIDI controller**: light **LEARN**, click a control, hit a pad or turn a knob. **Edit > MIDI
  controls** lists the same controls, and now binds pads as well as knobs: the moves and stutters, PERFORM, EVOLVE, the
  variation, the transport, recording, the metronome, the patterns and kits, the tempo, and the filter and echo of the mix.
- **Rock parts**, in **File > Demos... > Rock & Pop**: 19 grooves, 9 breaks and 17 fills to assemble into a rock song, all
  on the same drums, and three songs made from them (Rock Anthem, Rock Shuffle Road, Punk Sprint).
- **Laid-back Trap**, a demo song in **Hip-Hop**, with its four patterns: laid-back half-time trap on a big gliding 808, with ninth
  chords, late snares and a robot voice.
- **Hyperpop Rush**, a demo song in **Phonk, Future Bass & More**, with its five patterns: big clipped 808s with a clean sub, a
  robot voice, supersaws pumped by the kick, a glitch break, and a last drop that goes up a tone.
- **More punch in the synth**: **H** (hold), in its envelope, keeps a note at its peak up to 100 ms before the decay, and
  **Direct**, in the noise's card, sends the noise past the filters and the drive, for an attack that stays bright over a
  closed filter. Two presets show them: `SNAP_BASS`, a plucked bass, and `SNAP_KICK`.
- **A warm filter in the synth**: **Warm**, in the head of the filter's card, saturates its resonance as an analog filter does. It
  sings on soft sounds, is held on loud ones, and sounds by itself at the top of Q. 18 presets have it on, the resonant basses, leads
  and brass (`BASS_ACID`, `ELEC_LEAD`, `SYNTHPAD_SWEEP`...), and the songs that play them sound a little different.
- **32 kit samples rendered again** with the warm filter and the cleaner drive: the acid bass and synth of electro, the leads, the brass
  stabs, the clavinet, the wobble and plucked basses, and the driven drums of industrial, among others.
- **A cleaner drive in the synth**: it runs at up to four times the sample rate, so that high notes pushed hard no longer
  bring tones foreign to them.
- **`TRAP_BASS_HARD`**, a synth preset: a distorted 808 heard on small speakers, its sub kept clean under the drive. It slides
  only to a note that starts while the one before is held, where `TRAP_BASS` slides to every note.
- **Altered States Avenue**, a jazz-rock demo song on extended and altered chords, with its six patterns (**Jazz, Blues &
  Jazz-Rock**).
- **More dub**, in **Reggae & Dub**: two songs, Steppers Dub and Rockers Dub, and five patterns on their own (nyabinghi,
  digital, half-step, drums and bass, echo percussion).
- **Minimal Techno**, a demo song in **Techno**, with its five patterns: a dry kick, a two-note bass and one synth motif, over
  loops of 3, 5, 7 and 12 steps.
- **Deep Tech Roller** and **Minimal Deep Tech**, two demo songs in **House**, with their nine patterns: one led by a swung,
  sliding bass, the other by small percussion around a walking bass, an electric piano and a marimba.
- **Six more LFOs on a track**: the echo and reverb sends, the mix and the feedback of its delay, the probability (the track
  fills up and empties by itself) and the decay of its sample (hats that open and close).
- **A right-click on a knob sets its LFO**: a popup beside the knob types its value, as before, and sets its LFO, with the curve
  live and a button for each wave and rate. It works in the mixer too (volume, pan, echo, reverb), and stays open while playing.
- **A knob, slider or fader an LFO moves** is violet, with a small wave tag and the range it plays, and the mixer's follow their LFO while playing.
- **The lanes show the LFOs**: the wave of the LFO that moves a lane's setting is drawn lightly over it, under the grid and the
  piano roll, and in the song's automation where the lane sets nothing.
- **Lanes of two settings**: RETRIG shows the hits and their rate, one band over the other, and four new lanes do the same,
  FADE (fade and probability of the repeats), CYCLE (cycle and offset), EUCLID (pulses and rotation) and ARP (range and
  octaves), under the grid and the piano roll.
- **LFO rates locked to the tempo**, from 16 measures to 1/16, for tremolos and wobbles: they stopped at half a measure.
- **A steady low end for the synth's basses**, in two new cards. **Sub**: the sub-oscillator's octave, and **Direct**, which sends it
  past the filters and the drive. **Phase**: where each oscillator starts its cycle, and **Restart**, for every mono note to
  start the same way. The sub's level and wave moved there from VCO1's strip.
- **Pattern > Delete pattern** deletes the pattern and its clips in the songs, in one undo step; **Song > Rename song...** does
  what the song panel's REN does.

### Changed
- **Patterns and songs sound fuller and louder**: the master's compressor is gentler by default and lets the hits' fronts
  through, and the new tape, presence and limiter are on. If you had set the master yourself, your settings stay, with
  these added; double-click a knob for its new default, and switch Tape and Presence off for the sound without them.
- **Auto sample keeps to the kit**: a sound the selected kit lacks, with no synth preset of its name, is played by one of that kit
  that stands in for it (its tom for a conga, its bass for a guitar) before the sample of another kit.
- **The demos follow the kit in their melodies too**: their basses, pianos, organs, guitars, brass and leads are in **Auto
  sample**, as their drums were, but for the sounds a kit cannot give (long pads, gliding basses, a chiptune lead...).
- **In song mode, the track selected stays the same** from one pattern to the next, by its instrument. In a pattern without it
  nothing is selected and the track and note editors are greyed out, so that no other track is edited by mistake; the
  track is selected again in the next pattern that has it. It went back to the first track.
- **PANIC cuts the echoes and the reverbs too**: it cut the notes alone, and the tails rang on. The pattern or the song still
  plays on; STOP still lets the tails ring out. **F10** is its key, from anywhere, a menu or a dialog open; the menus open
  with **Alt** alone, no longer with F10.
- **A track both muted and soloed** is heard everywhere: its solo wins. It was silent while its pattern played, but heard in a
  song and written in the MIDI files. The tracks and notes shown pale follow the same rule, and a muted track is heard again
  when it is auditioned.
- **SOLO keeps the sidechain**: a track soloed is still ducked, and compressed, by its Key track, which is not heard; it lost
  it. A Key track that is muted still keys nothing.
- **One colour per instrument**: a track has the colour of its instrument, the same in every pattern, song and view; it was that
  of its row, so a snare changed colour from one pattern to the next.
- **Perform's moves tell what they play on**: red for the drums, violet for the bass or the lead, blue-green for the whole band.
  They come in one order on the live bar, JAM's pads and the Live menu, and wait (orange) and sound (green) the same everywhere.
- **The starter song's bass, piano and brass are heard**: they were 12 to 17 dB under the kick. The starter library opens at the
  song's tempo, 100. A library you already have keeps its own.
- **The first start opens on the starter library**, ready to play with Space, in the simple view: the Demos window no longer comes
  first. **File > Demos...** opens it.
- **The master and the returns are undone** as the other edits: Edit > Undo takes back a volume, the compressor, the echo or the
  reverb, moved in the mixer or by an MCP client. The kits are still not.
- **The synth editor writes the value under each knob** when the window is high enough, as the one the program opens; the
  tooltip said it alone. In a lower window it still does.
- **The arrows do the same in every view**: Alt+arrows move the note, the player or the clip, Shift+arrows grow the selection
  (they moved a note in the piano roll and a player on the stage). Ctrl+click adds a clip to the selection of the song, or a
  note to that of the piano roll.
- **In the song, the wheel goes through the rows** when they do not all fit, and Shift+wheel through the measures.
- **The song's scroll bar shows the whole song**, each clip in its colour.
- **The FX tab lists the effects in the order of the sound**: Filter, EQ, Compressor, Saturation, Room, Delay, Sidechain. **Room**
  is the track's own reverb, so named to tell it from the mixer's, which every track shares.
- **Whole words on the live bar**: Groove, Energy, Complex and VARIATION (they were GRV, NRG, CPLX and VAR). QUANT and CLEAR are
  after the generation's controls, EVOLVE beside PERFORM, ♫ is larger.
- **SYNTHS**, **AUTO** and **RANDOM** are the names of the three buttons that give every track its sound, and the menu says so.
- Orbit's rings are paler than their notes in the Cartoon look; the stage names its two grips, REVERB and ECHO; in the song, the exports
  and the shake-ups have a colour each.
- A sound's name too long for its row ends with an ellipsis, and in the kit editor **NAME** is lit where the file name gives another
  instrument than the one set.
- **A small window keeps its header, its live bar and its status line in place**: only the view between them scrolls. Dialogs, lists
  and messages open in the part that is seen, and a window cannot be made smaller than 640 × 400.
- **The first window holds the whole layout** at the scale of the display, as far as the screen does, and a larger text size
  makes the window grow with it. No word is cut any more at 125 % and 175 %.
- **Preferences** opens a list for each choice (the sound outputs, the MIDI ports), and holds the **colour scheme**, seen at once;
  the metronome is left to **CLICK** and F9.
- **In the dialogs, Enter is the lit button** (it changed the setting it was on), Space opens a list, and a click beside a dialog
  that was changed no longer loses the changes. A click beside a name being typed keeps the name.
- **Edit > MIDI controls** is a list of every control with what it is bound to, the bound ones first, each with **LEARN** and **CLEAR**.
- **The mixer's faders are taller**, the spectrum lower and as wide as the mixer, the master's fader is in the master's strip, and the
  track strips get a little narrower when that makes them all fit.
- **A track that is not heard** (muted, or left out by a solo) is pale and asleep in the grid and in Orbit, as on the stage, and
  the playhead no longer lights it. The lit **M** shows on every colour.
- **The DJ's head is the playhead** in the grid and the piano roll too, over a dark line. A chord keeps its colours as it sounds.
- **The pattern list opens on the patterns of the style shown**, the current one lit. A pattern waiting for the one playing to end shows the beats left (NEXT 5).
- **Right-click menus**: a track's has Mute, Solo, Evolve and Lock; the chords are in **Add chord**, which a drum no longer has; an empty
  cell of the song also plays from there and pastes the clips copied.
- **The Live menu has the four stutters**, F1 is searched by typing, and the messages are smaller, let a click through, and say no more what is
  seen under the pointer.
- The commands of a track act on the one the track editor shows when no step is selected; some were greyed out.
- A song played from **PATT** (Shift+Space) says so, and Perform's moves are refused with the reason: they waited for ever.
- A move refused in the song mode says that **PATT** leaves it, and F1 says what Ctrl+L and the song's arrows do.
- **The cowbells of the `8bits` and `electro` kits** are tuned to C5: the first a quarter tone lower, the second three and a
  half semitones. Your patterns and kits that use them still find them; a kit you edited keeps its own tuning.
- **The basses of the synth** have more body and a clearer attack, and answer the velocity: the sine ones (`BASS_SUB`,
  `BASS_FM`, `SR601_BASS`) are now heard on small speakers, and `BASS_TOUCH`, `BASS_WOBBLE` and `TRAP_BASS` play about 4 dB
  louder. The demos and your patterns that use them sound different; a preset you edited stays as it is.
- **`BASS_ANALOG`, `BASS_PLUCK`, `BASS_TOUCH`, `BASS_WOBBLE` and `BASS_BITE`** keep their low end along the note: it came and
  went with their detuned oscillators, and `BASS_BITE` started almost without it.
- **The kits made with the synth** sound as it does now, drive included: 116 samples in 18 kits are rendered again.
  `industrial` changes the most, the others little.
- A track's name answers the same way in the grid, Orbit, the mixer and the stage's list: a double-click opens the piano
  roll, a right-click the track's menu.
- Volumes, sends and pans read the same in every view: `80 %`, and `L 20`, `center`, `R 20`. A pan is typed from -100
  (left) to 100, the master from 0 to 200 %.
- The effects' amounts (mix, feedback, drive...), those of the shared echo and reverb, and the groove's amount read in
  percent too, and a percentage is written `25 %` everywhere.
- So do the synth editor's amounts (gains, widths, sustains, drive, FM, the matrix...), shown and typed in percent, the
  saturation's tone and the density. The presets are the same.
- On macOS the help line, the tooltips and the messages say **Cmd** where they said Ctrl, as the menus did.
- The track editor's LFO tab lists the LFOs that are on, with **+ ADD LFO**. An LFO shows its ends as the setting it moves
  (`80 %`, `L 20`, `1.2 kHz`), and its rate as the length of a cycle, in measures or as a note value.
- The master's compressor reads as a track's (`8.0:1`, `2.0 ms`), and a frequency is `850 Hz` or `1.2 kHz` in every view.
- A loop's length is in steps in the track editor too, as in Orbit and as it is typed (it read `16.4` for 64 steps).
- A value copied from a knob is pasted on another as it reads.
- **Each view keeps its own track editor and note editor**, shown or folded, at the next start too. The mixer and the synth
  editor now fold the track editor at first, as the song view does; the mixer then has the whole width. **F2** shows it there.
  **Simple view** folds both in every view.
- **Ctrl+1** to **Ctrl+8** show the views in the order of the header's buttons (grid, Orbit, roll, synth, mixer, stage, kit,
  song), and the View menu lists them so; **Ctrl+9** is the track editor, **Ctrl+Shift+N** the note editor. The F keys
  and **Ctrl+K** are as they were. Orbit was Ctrl+8, the stage Ctrl+9, the others had the number of their F key.
- A view's header button pressed again goes back to the grid, as its key does; the help line of each view names that key.
- What a menu, a message or Undo takes away is **deleted** (tracks and songs were removed in one place, deleted in another);
  a kit's sample is removed, as its file stays.
- In the dark colour schemes, the big pads, the players' names, the PERFORM bubble and the surface's values take the
  scheme's colours; a pad is filled with its own while it is heard. They kept the cartoon's white and bright grounds.
- The track, sample, pattern or clip selected has a white ring in every view of the dark schemes (it was pink in the grid,
  the mixer, the kit and the song, yellow on the stage), and Orbit's list rings the track edited from the start.
- In the dark schemes a plain note is green in the piano roll and in the lanes too, as in the grid and in Orbit, and one
  that may not play or repeats has the grid's violet or orange.
- A message pops up above the note editor; it hid its controls.
- **PARTS** (it was SWAP, the name of a move of PERFORM) swaps two parts of a song, **LEARN** (it was MIDI, the name of an
  export) binds a controller, and the tooltip of **RANDOM** no longer calls it Shuffle, a move too.
- **PERFORM** is the one name of the live card, of its light and of JAM's bubble (they were MOVES or LIVE, and Perform auto in the menu).
- In the kit editor a sample has the colour of the track that plays it, and a neutral one when none does.
- **In song mode, EVOLVE and the ♫ of the drums, the bass and the chords** put the same tracks of the song's other patterns
  in Evolve, or out of it, as a track's own **Evolve** does. The new lines stay in the pattern shown.
- **An MCP client that chooses the type of an effect** (`updateTrack`: a filter, a delay, a reverb, a saturation) switches
  the effect on, as a click does, and a groove it picks gets an amount. The amounts it gives itself are kept; the answer
  lists what was set besides.
- The piano roll's lane is laid out as the grid's, its track named above its list; the synth editor's buttons are written
  as the others (NEW, DUP, DEL...).
- A volume lane of a song reads and is typed in percent (it was in dB), on the same curve.
- The lane CHANCE is **PROB**, as the setting it shows; **PERCS** and **GATE** have the same colour in JAM as in the live bar;
  the Edit menu says Copy notes and Cut notes, as the menu of a step.
- **NOTE** is lit only where the note editor is shown; the views that edit no notes say where it goes.
- A right-click on an empty step of the grid has **Add note**, as the piano roll; Copy notes is there when the step has notes.
- One name per thing: the **song view** (it was also the song panel), **Random notes** on a track, **Clear notes** in the
  piano roll, **Repeat** for a clip (it was Next). The messages all tell an edit as done ("added track KICK"), with their
  plurals.

### Fixed
- **A WAV export plays the master as you set it**: volume, knobs and switches. It used the default master
  whatever the mixer said. The echo and reverb returns have your settings from its very first frame too.
- **A MIDI note recorded goes to the track heard**: with a track that has no sound, it could be written on that track while
  another one played it.
- **`TRAP_BASS` plays in tune**: it sounded a major third too high, and an octave under the other basses. The bass of the
  `trap_808` kit is made again from it.
- **The basses of the `vintage60` and `8bits` kits** go out as MIDI, live or exported, at the octave they are heard: they were an
  octave too high. The bass of the `generated` kit was an octave too low. Kits you edited are put right too, but for a
  sample you replaced or normalized.
- A change of an arpeggio's octaves or direction keeps its notes when they are not those of a scale.
- **M** and **S** act on the track shown when no step has the cursor (track editor, piano roll, mixer, stage); they did
  nothing. With no track to act on, they say so.
- A track's volume and transpose LFOs go on from loop to loop in the MIDI exports, as they do when it plays: a slow one
  started again at each loop.
- The tooltips of **RANDOM** (samples of any kit) and of the compressor's
  mix (out of 100 %) say what the controls do.
- The tooltips of the track editor's **FX** tab (it holds no send) and of a sample's **Tune** say what is there.
- A message about the master or the returns names the control and its value as the mixer shows them.
- The list of keys (F1) says that JAM's pads take 1-9 and Q-P, and that Space plays the song in song mode only.
- The header's **BPM**, `-` and `=` are the tempo of what plays: a song played with Shift+Space in pattern mode showed, and
  changed, the patterns' tempo.
- Undoing a new or duplicated pattern goes back to the pattern it was made from, not to the last one of the list.
- The help line follows a change of view made with the keyboard, without waiting for the mouse to move.
- Undoing an edit of a clip names its pattern as the song does; on macOS, the list of keys (F1) is aligned.
- **MIDI out**: another sound device chosen, a restore or a factory reset no longer loses or doubles notes; a port that fails
  as it opens is seen closed.
- **A MIDI port that failed to open** is tried again by the **OK** of Edit > Preferences, the same port chosen; it took another
  choice, or a new start.
- **Toasts** turned off stay off at the next start: Edit > Preferences said the choice was kept, and it was not.
- **EVOLVE** with every track locked says that there is none to write; it said that they would get new lines.
- **The start** says all it has to: a crash, each file opened with the program and the MIDI ports, where the last hid the others.
- The tooltip of the master volume no longer says that it is not undoable: it is.
- **The handles of a waveform** (start, end, loop and decay), in the kit editor and in the track editor, are taken and dragged
  where they are drawn: they were a little off towards the edges.
- **Two songs no longer take the same name**: a new or renamed song is refused another's, in any case, or no name, and says so.
  A new song given no name is **Untitled**, then **Untitled 2**...
- **MCP**: an export no longer replaces, without a word, the file or folder of a former one: it is refused, unless
  `overwrite` is true, once you agree. A change of a kit that is done and saved is told as done when a sample of any kit cannot
  be loaded, which it says too. `repeatClip` counts the measure it does not find from 0, as `moveClip`.
- **An edit made as a loop ends** is heard in the loop that starts: now and then it waited for the one after.
- **A change of a kit while it plays** no longer sounds, for an instant, another sample of the kit in the place of the one meant,
  and a held synth note keeps its random wave.
- **A press on a Perform control** as a loop ends no longer takes the place of one loop and the number of the other.
- **Files that hold a mistake say so**: a synth preset that names a wave, a filter or a matrix target that does not exist, or whose
  sub or phase cannot be read, a song's name that is not a text, an arpeggio of more than 16 notes. **File > Import library** says
  where the first value repaired is, and which song clips were dropped.
- **Breed** no longer comes back open, on the family of another preset, when the synth editor was left by the button or the key of
  another view.
- **MCP**: `updateTrack` keeps a track's `probability` within 0 to 1, and a `loopLength` or a `chokeGroup` of 0 is none.

## 0.1.7

### In short
- **New views**: Orbit (Ctrl+8), the pattern as a record with a ring per track, and the stage (Ctrl+9), the mix seen
  from where you listen, with a binaural mode for headphones.
- **Cartoon look**: the default of a new installation, with a pastel ground for each view, a character per instrument,
  notes in the shape of their instrument and a DJ who plays along; Amber, Deep sea, Crimson and Toxic are gone.
- **Generation**: your tries keep the last seven versions of a pattern, so a good one is never lost, and DRUMS writes
  the drum lines only.
- **Song panel**: energy hills make a part louder or calmer without changing its pattern, SWAP, BREAK and FINISH shake
  a song up, and a whole song can be exported as one MIDI file.
- **Sounds**: Breed finds a synth sound by ear among a preset's children, Try others plays the sounds of every kit for
  a track's instrument, and a Chords tab offers the chords of the pattern's key.
- **Easier to use**: Search finds any menu command (Ctrl+F), the track editor's title chooses the track, the demos are
  all in sight at once, and the window is smoother, on macOS above all.
- **Fixes**: many, including songs and loops that keep their place while playing, a MIDI clock followed without losing
  notes, drums sent to their own MIDI key, edits never lost when a save fails, and a crash report at the next start.

### New
- **Orbit** (Ctrl+8): the pattern on a record, a ring per track and an arm that goes round as it plays; notes are added,
  moved and deleted there as in the grid, and each ring has its own loop length.
- **Stage** (Ctrl+9): the mix seen from the listener's place. Drag a track to set its pan and volume at once, and its two
  grips for its reverb and echo sends.
- **Binaural**, for headphones (the stage's button, or **Play > Binaural**): each track is heard from where it stands. The
  WAV and stem exports follow it. It is off by default.
- **Your tries**: the live bar keeps what each generation made of a pattern, and what it was before, seven in all; a click
  goes back to one, **KEEP** holds one.
- **Chords tab** in the track editor: a wheel of the seven chords that fit the pattern's key, to hear, to drag onto a step
  or to add at the cursor.
- **Energy hills** over the song's ruler: pull a clip's hill up for a louder, busier part, down for a calmer one; the
  pattern does not change.
- **Shake it up**: **SWAP**, **BREAK** and **FINISH** in the song panel (and the **Song** menu) rearrange a song that
  sounds too tidy, one undo step each.
- **Breed**, in the synth editor: eight children of a preset, to hear and to choose from, generation after generation. A
  rasta drummer and a rock guitarist play along beside them.
- **Try others**, in the kit editor (**Kit > Try other sounds on the track**): the sounds of every kit for the track's
  instrument, from soft to hard and short to long; the mouse on one plays it, a click puts it on the track.
- **Search the menus** (Ctrl+F, or **Search** in the menu bar): a few letters find any command.
- **Export song as MIDI**: the whole song in one file, one track per instrument. MCP tool: `exportSongMidi`.
- **Cartoon colour scheme**: the default of a new installation, a light one, with a character per instrument, a rounded font,
  and a DJ who plays along and says the messages.
- **Track list**: the title of the track editor chooses the track, in song mode among those of the whole song, and tells
  the sound each one plays.
- **Crash report**: after a crash, the next start says where its report is (`last-crash.txt`, in the user data folder).
  Nothing is sent.

### Changed
- **Colour schemes**: Amber, Deep sea, Crimson and Toxic are removed; Indigo, Graphite, High contrast and Cartoon stay, with
  Cartoon as the default of a new installation. A removed scheme kept in the settings is reported at start, and Cartoon is used.
- **File > Demos...**: every style in sight at once, in a grid; a style's list draws the parts of each song and the notes of
  each pattern, with the songs' tempo, and descriptions have room to be read.
- **Header**: it fills the window's width, with the track editor shown or folded, and its VIEW card has the new views.
- **Smoother window**, on macOS above all: a frame is shown without being converted to the display's colours first
  (10 ms less each), and while playing the window draws one frame per refresh of the display (120 a second on a
  ProMotion display) instead of as many as it could, leaving the processor free between them. While a song plays, its
  panel is drawn once and only its cursor moves over it, and the synth editor draws in a quarter less time. On a
  wide-gamut display the colours look slightly more vivid.

### Fixed
- **Pan**: a note plays exactly where its pan and its track's put it; it was rounded down to the hundredth, a little to
  the left.
- **Compact tracks** no longer changes what plays when a track or its loop is shorter than the pattern.
- **Steps per beat**: a track's loop keeps its length in beats when they change, from a menu, the editor or an MCP client,
  whose change of them also keeps the notes where they play.
- **Song mode**: Shift+H, Shift+J and Shift+K go to the tracks of the same instrument in every pattern of the song, with one
  sound for each instrument; a track renamed in one pattern no longer changes the sidechain of the others.
- **A song** goes up to 10,000 measures, as its file does: a clip or a loop past them is refused with a message, where it
  was lost at the next start.
- **Your tries** stay when a song is imported or demos are added, and come back with a pattern whose removal is undone.
- **Keyboard**: the cursor stays inside a pattern made shorter, so Enter no longer adds a note that is neither shown nor
  heard; it follows the note moved with Alt+← →, so Delete takes that one; and Shift+arrows select from the step
  clicked last.
- **The piano roll's lane**: a drag sets every note it crosses, those of a chord and those of a fast move too.
- **Quantize and Humanize**, in the piano roll, take the zone selected there.
- **A track of more than 8 steps per beat**, from a file: its notes dragged or pasted land on the step shown.
- **A note dragged past the end of its track** says so, and an MCP client's `copyTrack` keeps the settings of the track
  copied whatever its new name.
- **Default values**: a double-click on a control of the synth editor gives the value a new preset has, not the control's
  lowest (a detune no longer goes to -100), and one on **Loop Length** loops the whole track, not one step.
- **An arpeggio** read from a file keeps its direction when its scale, range or octaves are changed.
- **Tags** taken off a preset that comes with the program stay off.
- **Measure Hits** goes up to 64, as in the files and the tools.
- **The Generate tab** always lights the sub-tab it shows, whatever track was edited before.
- **A sample's decay handle** dragged past where the sound starts makes the decay short, not long again.
- **A track muted, or silenced by another's solo**, is heard when it is auditioned while the pattern plays, from its name
  or from the sound map.
- **MCP**: the settings given to `createSynthPreset` and `updateSynthPreset` come out as given, in whatever order.
- **A song playing** no longer stays on one measure after the window was busy for a while (an export); it goes on from
  the measure it plays when its loop is cleared, set or moved, and stays the same song, or stops, when an undo changes the
  songs. **NEW** stops the song that plays, a cursor past the song's end plays the measure it is shown on, and a song's
  loop and the automation taken back by hand no longer pass to another song or project.
- **A song's second round** plays as its first: a clip that ends inside its pattern starts over from the pattern's start,
  not from where it was cut.
- **A pattern playing** keeps its place when its tempo or its loop changes.
- **Following a MIDI clock**: a loop goes round in its place instead of starting over and over, and a clock that comes a
  little early or late no longer makes notes go missing or sound twice.
- **MIDI output**: changing the sound output while it plays, or losing it, no longer leaves notes held on the instrument
  nor a machine on the clock running; Home after a start from the cursor sends it Start; Perform's **OCTAVE** no longer
  moves a track placed on a drum key to the key of another.
- **Restoring, resetting or changing the user data folder** opens the MIDI ports its settings choose, without a restart.
- **New demos** of an upgrade no longer move the pattern and song shown at start, and are still offered after a start
  where the library could not be read.
- **A project whose kit is not here** says so when it is opened, and which kit plays (`missingKit` for an MCP client).
- **User manual, download page, user data folder**: the window no longer waits for the program that opens them.
- **A sound output unplugged** while nothing plays is said at once, and an `audioDevice` setting that is not a name is
  reported.
- **Check for updates**: the daily check goes on after the computer's clock was ahead for a while.
- **Hard clip and bitcrush** turned off while playing, or absent from a song's next pattern, really go off; they kept
  colouring the sound until the next stop.
- **Reverb, filter, bitcrush and binaural** turned back on no longer play a leftover of the sound from before.
- **Synth resonance**: Q is heard up to 24, the top of its knob and what the curve draws; the sound stopped at 20, and
  near 11 with a 24 dB/oct filter. Sounds set above that ring more (`MOD_RIMSHOT` very slightly).
- **Recording**: a note goes on the step heard when the pattern plays in a loop or from the play cursor, and in the
  pattern heard while the one chosen waits for its turn.
- **LFOs and automation**: the volume, the filter and the sends they move no longer jump for an instant at the start of
  each loop or measure, nor at a note without a lock on a track that has some; the exports too.
- **Kits**: a sound still ringing when a kit's samples change fades out, instead of going on in another sample.
- **Song playing**: the pattern shown no longer changes under a note, a menu, a text or a window (**Quantize**,
  **Humanize**) you are on, which then applied to another pattern; the song is followed again once you let go or close it.
- **Exports and samples picked in a dialog** are of the pattern, the song or the kit selected when the dialog opened,
  whatever is selected before the answer; when it is gone, a message says so.
- **MCP and MIDI pattern changes**: what you held or had open for a track, a clip or a note is let go or closed, and no
  longer goes to the one that took its place. The MCP tools wait for the answer to every confirmation.
- **Undo**: a drag is one step however long it pauses, and two drags are two steps, however close.
- **Delete a track**: a zone selected on it no longer stays on the track that takes its row.
- **Quitting on macOS**: Cmd+Q, **Quit** in the Dock and the end of the session save the last edits, as closing the
  window does.
- **Projects that replaced one another**: a project name keeps its accents and its letters of every alphabet in its
  file's name (two names in Japanese could give the same file), and **Save project** asks before it writes over a
  file the project was neither opened from nor saved to since the start. The MCP tool `saveProject` refuses then, unless
  `overwrite` is given.
- **Edits that could not be saved** (a full disk, a locked file): another sound output, a backup, a restore, another user
  data folder and a factory reset no longer go on without them, and say why; a failed save is tried again after 10
  seconds and when quitting, kits and master settings too, not at every frame. When no file can hold the edits, the notice
  of what would lose them says so.
- **User data folder**: a folder another orDrumbox window uses is refused, and the folder chosen is held as the first one
  was; a crash is reported in the folder in use.
- **Backup, restore and copy**: one that fails half way leaves nothing behind it, and a restore that fails puts your files
  back. A backup kept inside `samples/` or `songs/` is not restored from there.
- **Linked files**: a `library.json` (or another user file) that is a link stays one, the file it leads to is
  written; a file keeps its access rights.
- **System file dialogs** stay the system's after another sound output, a restore or another folder.
- **Damaged samples**: a WAV file holding samples that are not numbers no longer cuts the sound until the app is started
  again; they are played as silence.
- **Files**: a project or kit file with a very large number of keys no longer freezes the app when it is read.
- **Exports**: a WAV or stem export that would take more than 8 GB of memory is refused with a message.
- **MCP**: the tools that read a file refuse network paths (`\\server\share`) and what is not an ordinary file. The link
  serves 32 connections at most, and reads no more than a token from a program that has not given it.
- **DRUMS** writes new drum lines only: it also rewrote the bass and the chords, and removed the melodic tracks without a
  note, locked ones too.
- **New line** on a drum track the style has no part for is refused with a message; it emptied the track.
- **DRUMS**, **BASS** and **CHORDS** say when the tracks of the part are all locked, or when the pattern has no room for one
  more track; a pattern could go over its 64 tracks. Generation asked for by an MCP client no longer puts a locked track in
  auto mode, and its lines are among **your tries**.
- A generated bass or chord line ends with its track: in a pattern shorter than four beats it was looped past the end.
- **Hit variation** also moves the notes that are shifted off the grid; it passed over them.
- **Note variation** no longer spends on a variation that changes nothing (a single hit where there was one, a fill with no
  free step to fall on): a pattern that uses it varies more, and sounds different.
- A clip's energy hill pulled down drops the softest of two notes of a step; it could drop the loudest.
- **Downloads**: the macOS app runs on Macs with an Intel chip too, and holds the licenses; the program of the Linux zip
  can be run as soon as it is unpacked.
- **MCP**: `getPlaybackState` names the pattern heard, and the one waiting for its loop to end, which `selectPattern` tells
  too; `play` refused for want of a song leaves the pattern playing; the tags of a synth preset are in the schema of its
  tools, whose changes are said to be undo steps, as they are. A first call that takes too long says that it may still be
  running, and an app that refuses a connection is no longer said not to run.
- **Keys held**: Space, Enter, a mute or a command runs once, instead of switching in bursts and filling the undo steps;
  undo, the zoom and the previous / next keys still go on.
- `-` and `=` change the tempo in every view, and the letters that open and walk the menus are those the keyboard marks.
- **On a Mac**, a Cmd shortcut no longer types its letter in a name, Option writes its characters there (`@`), and a
  Perform key held stops when the window loses the keyboard. **On Windows and Linux**, coming back to the window no longer
  presses Enter or opens the menus.
- The wheel and the right button over the window's scroll bars no longer act on what they hide, nor the wheel over a list
  open in the kit editor on the table under it.
- **Song view**: the right end of a clip is held at every zoom; the cursor crosses the last measure instead of stopping at
  its start; the end of the scroll bar dragged while the song plays no longer jumps back; a double-click in the strip
  under the last row no longer adds a clip to a pattern out of sight; the automation lanes of a song without a clip have
  their menu.
- **Ctrl+wheel** zooms out at the end of a pattern too, in the grid and the piano roll, and a click takes the step drawn
  under it to the pixel.
- The keyboard shortcuts, and a list as a filter is typed, keep their size. A message too long for the window ends in `…`.
- **History** keeps a line for each drag, and for each edit past the 50 steps that can be undone.
- **Export song stems** writes one file per instrument of the song, under its own name. Instruments were missing, or under
  another's name, when the patterns of the song do not have the same tracks in the same order.
- **MIDI export** and **MIDI out**: a drum goes to the key of its own instrument (RIMSHOT 37, CABA 69, LO_CONGAS 64,
  CHHK 44...); many went out on another's, or as a bass drum. PERC is a high agogo (67).
- **MIDI export**: a muted track stays out when another has its name, a pitch between two keys goes to the nearest one,
  as in the MIDI out, and no drum changes the program of the drum channel.
- **MIDI import**: the floor and mid toms, the china, splash and ride bell come in as toms and cymbals, not PERC. A file
  imported twice makes two names. The message counts the notes off the 1/16 grid (triplets), moved to the nearest step.
- **Import library** refuses a JSON file that is no library (a kit list, settings): it replaced yours by an empty one. A
  library file that is no library at start is told and not saved over.
- A kit imported in the place of a shipped one no longer gets the shipped samples back at the next start.
- **Normalize kit** measures the louder channel of a stereo sample: it could make it far too loud. Stopped by a file that
  cannot be written, it says how many samples it did, and they are heard.
- **MIDI import**: a damaged file no longer fills the memory; a file of more than 64 tracks says that only the first 64
  play; a velocity over 127 is brought under it, and said.
- A file made to play millions of notes, or with thousands of patterns of one name, no longer freezes the window.
- A kit setting out of its knob's range (a gain of 1000 dB), a song's loop or a clip's start that cannot be read as they
  are, and a note past the last beat are brought to what can be played, and said.
- A 24-bit WAV file that says its samples are wider than they are is refused; it played as noise.
- **A song duplicated while it plays** goes on from the measure it plays, not from where play had started.
- **The manual and the key help** say what the keys do: Shift+arrows grow a zone in the grid and move the note in the piano
  roll, 1-9 and Q-P are the piano in the kit and synth editors, and RANDOM takes a sample of any kit.
- **The MCP server** tells its client that changes to the master, the returns and the kits are not undone, and which tools
  write audio files.

## 0.1.6

### In short
- **Live play**: the LIVE card, now at the window's foot with GENERATE, gains a stutter (a DJ loop roll) and a
  trance gate; triggers start on the next beat and stop on the next one when let go.
- **Song mode**: with SONG on, a change to a track goes to the tracks of the same instrument in every pattern of the
  song; a song can be exported alone and imported into another project.
- **Mixer and effects**: every track has a three-band EQ, and the saturation gains tube and fold curves, a tone, a
  split for kicks and basses, and a dry/wet mix.
- **Synth**: a BASS panel in the track editor, a much stronger drive, drum presets that play a soft note duller and
  shorter, and synth editor cards that can be folded.
- **Kits**: five experimental kits (modal, fm, zap, ghost, drone), electro and 8bits made from synth presets you can
  open, and a bass and a guitar in `generated`.
- **Grooves and patterns**: a groove for the whole pattern, seven new groove presets, ◄ ► buttons to step through
  patterns, and the pattern playing marked in its list.
- **Easier to use**: typing in any list filters it, a larger text size in Preferences with a font made to be read,
  one message per action in its toast, and TRACK and NOTE buttons in the header.
- **Fixes**: many, including the keys shown on macOS, loops on screen and in recording, files that are damaged or
  cannot be read, and the MCP link's token readable by your account only.

### New
- **Fuller saturation**: the FX tab's **Saturation** has two more curves, **tube** and **fold** (a wavefolder), and five
  more knobs: **Bias** (even harmonics), **Tone** (darker or brighter), **Split** (the sound under it stays clean, for
  kicks and basses), **Mix** (dry/wet) and **Output** (±12 dB). Its first knob, which was named Mix, is now **Drive**,
  which is what it does. The new knobs start neutral: songs sound as before.
- **Track equalizer**: every track has a three-band EQ, after its filter and before its compressor: a low shelf at
  100 Hz, a bell from 200 Hz to 5 kHz and a high shelf at 8 kHz, each up to 12 dB up or down. Its three gains are on
  the mixer's strips (**EQ High**, **EQ Mid**, **EQ Low**), and the FX tab has an **EQ** effect with the middle band's
  frequency; its LED switches it off with its gains kept. It starts flat: songs sound as before. The mixer's faders
  and spectrum are shorter for it.
- **Bass and guitar in the `generated` kit**: `generated`, which had no bass or guitar sample, gains both, copied
  from the ghost kit's crash (`ghost/crash.wav`): `bass.wav` (`BASS`, root C2) and `guitar.wav` (`GUITAR`, root C3).
  Its BASS and GUITAR tracks play them, and kits that still lack a guitar may pick it too.
- **BASS panel**: the track editor's Sound tab has a BASS panel under the SYNTH cartridge: the BASS synth
  presets (a pick plays one on the track), then Octave (the whole preset), Glide and Accent, and under them
  Cutoff, Q, Env, Decay (the filter envelope's) and Sat. The knobs edit the preset, as the synth editor does. The track editor is a little taller for it.
- **Modal kit**: a new experimental kit of struck bodies built from their own resonances: membranes for the
  kick, snare and toms, a wood block, a small bell, metal plates for the hats and crash, and ringing hands for a
  clap. Its ten synth presets, `MOD_*`, stay in the synth editor.
- **FM, zap, ghost and drone kits**: four more experimental kits. **fm**, frequency-modulated drums, bright at
  the strike; **zap**, laser drums that fall or rise several octaves; **ghost**, an acoustic kit heard through a
  wall, made from the timbres of recorded drums; **drone**, percussion with long, wavering tails. Their presets
  (`FM_*`, `ZAP_*`, `GHO_*`, `DRN_*`) stay in the synth editor.
- **Pattern groove**: the GENERATE card has a groove list and a **GRV** knob, the swing (or any groove) of the
  whole pattern. Every track plays it unless it has a groove of its own: its Loop tab's groove list starts with
  **Pattern**, and moving its Amount makes the pattern's groove its own. The MCP tool `setPatternGroove` sets it.
- **Filter in every list**: typing in an open list keeps only the lines that hold what is typed, shown over its
  control; Backspace takes off a letter, Esc clears it. The lists that open on groups (patterns by style,
  instruments by category, synth presets by instrument and style) search every pattern, instrument or preset at
  once. It replaces the jump to the first letter.
- **Previous and next pattern**: the PATTERN card has **◄** and **►** buttons, the pattern before and after in
  one click (as `[` and `]`). NEW, DUP and INFO are narrower; the header keeps its width.
- **Pattern playing**: the PATTERN list marks the pattern playing with a green ►, on its style and on its line.
- **Grooves**: seven new presets: Pushed, Ghost notes, Funk 16th, House 16th, Samba, Loose and Drunk.
- **Stutter**: the LIVE card has a STUTTER row, **1**, **1/2**, **1/4** and **1/8** (Shift+F1 to Shift+F4), a loop
  roll as on DJ decks. Held while a pattern plays, every track plays the last beat, or that fraction of one, heard
  again and again from the next one, across the loop's end if need be; let go, it stops on the next one and the
  pattern plays on where it would have been; clicked, it goes on to the start of the loop. The logo beside the
  card is a little smaller, so it still fits.
- **Gate**: a thirteenth trigger in the LIVE card, **GATE**, after REVERSE: from the next beat, the hats and the
  melodic tracks are cut every other sixteenth, a trance gate; a long note is still heard between the cuts. It
  has a button and a line in the Live menu, no key, and can be held as the others.
- **Triggers held**: a trigger held, by the mouse or by its key, past the first beat its move is heard stops on
  the next beat once let go (hold DROP, let go on the one). A click still leaves it on to the end of the loop.
  The keyboard's repeat no longer presses Shift+F5 to Shift+F9 again and again.
- **Song mode links tracks**: with the header's **SONG** switch on, an edit of a track (a setting, its sample or
  synth, mute, solo, an effect, from any view or an MCP tool) goes to every track of the same instrument in every
  pattern of the selected song, as one undo step; notes, names and lengths stay each pattern's own.
- **Export and import one song**: **File > Export selected song** writes the selected song alone
  (`<song name>.odbox`), with the patterns it plays and their synth presets; **File > Import song into project** adds
  such a song to the project open, as one undo step. MCP tools: `exportSong`, `importSong`.
- **Text size**: Preferences has a **Text size** row. Text of the larger sizes (and on a HiDPI display) is drawn in
  Atkinson Hyperlegible Mono, a font made to be read; the pixel font stays for the small size.
- **Synth cards folded**: the synth editor's **Cards** button folds the cards you don't use; they stay folded at the
  next start.

### Changed
- **Second start**: the question asked when another orDrumbox is running is the system's own Yes/No dialog,
  on Windows and macOS; on macOS its buttons were **Quit** and **Continue anyway**.
- **Synth drive**: the drive (the filter's D fader, the BASS panel's Sat) is much stronger and keeps the level: the
  sound pushed up to +24 dB into the filter, and bent again after it, so that a bass filtered low still sounds
  driven, saws and squares included. It starts from the clean sound. Eight presets with a little drive have their
  volume set again, to play about as loud as before (BASS_SQUARE, BASS_FM, SR601_BASS…).
- **Electro and 8bits kits**: rendered again by the synth, from presets you can open in the synth editor:
  `ELEC_*` for electro (thirteen new ones) and `CHIP_*` for 8bits (seven new ones beside the former seven). They
  sound as before, a little cleaner, and end sooner.
- **Drum presets and velocity**: most drum presets of the synth now play a softer note shorter and duller, with
  less pitch drop, not only quieter; at full velocity they sound as before. The TOM, COWBELL and CRASH synth
  presets add a layer made from recorded drums, and the timbales and the punch tom of the latin and punch kits
  drop in pitch as they are struck.
- **Perform triggers on the beat**: a trigger pressed while a pattern plays starts on the next beat of the loop
  playing, in time, and plays to the end of the loop; it no longer waits for the next loop (a fill or an echo,
  on the last beat, still does when pressed during it). Pressed again while heard, it stops on the next beat.
- **One logo, in the live bar**: the orDrumbox logo sits at the window's foot, larger, right of the LIVE card, in
  every view, when the window is wide enough; the menu bar no longer shows it. It left the grid's lane and the synth editor's head, and the emblem card left the synth editor,
  whose master card now reaches the right edge.
- **One place per message**: the outcome of an action is said once, in its toast, which now stays two seconds (it
  was one); the status line no longer repeats
  it for four seconds, so the help of what is under the pointer is there right after a click. With toasts hidden
  (View > Toasts), the message still takes the status line for a few seconds, and the action log keeps them all.
- **TRACK and NOTE buttons**: the VIEW card has a last column, **TRACK** over **NOTE**, which shows or folds the
  track editor (F2) and the note editor (F7) from any view, lit while shown. The header is 44 pixels wider.
- **Note length**: the note editor's Length knob goes from a quarter of a step to 1024 steps, as far as a note
  may last (and as the MCP tools take it), on a logarithmic scale. A note drawn out in the piano roll is no longer
  cut to 16 steps when its knob is touched. The lane still sets up to 16 steps; a longer note fills its bar.
- **Spinners**: drag a spinner's screen up or down to step through it (Shift: finer), as a knob: a cycle of 12 is
  one gesture. A click on the screen still opens its list; the arrows and the wheel still step one at a time.
- **One word per concept, no more "Auto" for five things**: a track's auto mode is now **Evolve** (the Generate
  tab's switch, the grid's ↻ box, **Pattern > Track in Evolve**); the sample found by the track's name is
  **Auto sample** (the Sound tab's LED, **Auto sample on every track**, Shift+J); the kit editor's button that
  takes a sample's instrument from its file name is **NAME**; a Density below 0 shows **Form** (the section
  decides); the song panel's **RE-AUTO** is **RESUME**, as **Play > Resume automation**. The Shift+D / Shift+S
  hints say what the keys do: new lines in the style, once.
- **Live bar**: the GENERATE and LIVE cards left the header for a bar at the window's foot, in every view; the header
  has a small spectrum in their place. The smallest window is 1 280 × 852.
- **Song panel and mode**: opening the song panel (F3) only shows it; only the PATT/SONG switch chooses what plays.
  Ctrl+L and **Play > Loop** act on the loop of what plays.
- **Flat look**: the header, the live bar, the synth editor, the mixer and the editors are drawn flat, in the colours
  of the scheme.
- **Grid lane**: the lane hangs right under the tracks, no taller than 128 px unless dragged.
- **MCP**: `exportProject` is replaced by `exportSong` (argument `song`); a project is still saved with `saveProject`.

### Fixed
- **Generation**: a pattern whose file holds an empty style (`"autoGenre": ""`) is made again (♫, **B**) in the
  header's style, as one with no style, instead of a style drawn at random.
- **Kit editor**: the kit's name in its title band keeps its width whatever the counts beside it say; it no
  longer grows or shrinks when a track changes sample.
- **Synth editor**: the **USE ON** button keeps its width and its place, greyed out once the track plays the
  preset shown; the text after it no longer slides under the mouse on a click.
- **Load report**: what a file gives that plays otherwise than written is said when it loads: an arpeggio with
  no intervals, or a number or yes/no in its place (none played), and an `octaves` outside 1–4 or not whole (the
  count played); a melodic density above 1 and a filter slope outside 12–24 dB per octave (their default
  played); a scale whose degrees are not 0–11 going up (not used).
- **Synth presets**: a preset that is not an object is not opened in the synth editor, with a message, instead of
  opening empty and saving the empty one on Revert.
- **Projects**: a project that cannot be opened is named in the message, with why (not JSON, not a project).
- **Keys shown**: the tooltips, the menus and the list of keys (**F1**) read one table of keys. On macOS the
  tooltips said Ctrl where the key is Cmd (New pattern, Record, Loop, Kit editor…), and the menus showed
  "Cmd+Q, Ctrl+W" and "F2, Ctrl+2". The list of keys gave **N** and **E** for the kit editor's **Shift N** and
  **Shift E**, **Ctrl Shift M** off macOS for the MIDI export (**Ctrl M**), and left out **Ctrl Shift T** (the
  toasts) and the kit editor's octave keys. Every help line spells the keys the same way (Esc, Enter,
  Up/Down, Left/Right).
- **Alt**: **Alt** with a key that opens no menu runs nothing (**Alt M** muted the track), and **Alt Shift F5**
  to **F9** no longer toggle a trigger as a click.
- **Tooltips**: the mixer's master knobs, its compressor button and the echo and reverb returns have a
  tooltip; the track editor's Effects tab names the compressor, the ducking and the sends; a note's
  probability is said in %, as shown.
- **Meters**: the track meters, the master's meter and the spectrum's peaks fall by the time elapsed, as fast
  on a 120 Hz display as on a 60 Hz one (they fell twice as fast).
- **MCP token**: `mcp.json`, which holds the port and the secret token of the MCP link, can be read by your
  account only (on macOS and Linux); before, another account of the computer could read it and drive the app.
- **Backups**: a backup or a copy of the user data folder into its own `samples` or `songs` folder is refused,
  and a link that leads back into a folder being copied is an error, instead of copying itself until the path
  is too long.
- **Kits**: a kit folder that cannot be read is left out with a message, and the other kits stay; before, every
  kit was gone and every track silent.
- **MIDI output**: a `midiOutput` setting left empty in `settings.json` opens no port (with a message), instead
  of sending notes and the clock to the first port there is.
- **Crashes**: saving a kit sample whose WAV file gives an absurd sample rate, an audio device that reports no
  channel, and a chord progression without a chord are refused or play nothing, instead of crashing the app.
- **Startup**: when no assets folder is found, the message says why a place could not be searched;
  `ORDRUMBOX_SCREENSHOT` takes any path, UTF-8 or not.
- **Synth noise**: a preset with its Noise card off no longer plays its oscillators softer, and a matrix route to
  the noise mix now lowers the oscillators as it raises the noise. A few factory presets with such a route
  (congas, bongos, `MTL_RIMSHOT`, `MOD_*`) play up to 1 dB softer.
- **Track volume and pan**: a volume, a pan, a filter cutoff or Q that a file gives out of range (or not as a
  number) plays at its bound or its default, as its LFO did, instead of reaching the mixer as it was.
- **Synth tracks**: the random wave of a synth track reads a sample of its own instrument only; with none, it
  draws its own values instead of reading the first sample of another kit.
- **Bass drum**: a track named "BASS DRUM" or "ACOUSTIC BASS DRUM" (General MIDI names) is a kick: a drum,
  polyphonic, generated as a kick, no longer a bass line.
- **LFO**: a track LFO that names its waveform twice (`type` and `waveform`) is reported by the one it plays.
- **Metronome**: the accent falls on the first beat of the pattern every time round; on a pattern of 3 beats it
  moved by a beat each round.
- **Perform**: a ghost note inside a transposed span plays at the span's pitch, as its notes do.
- **Arpeggios**: the note variation that widens an arpeggio keeps its root and its notes under the new top,
  instead of replacing its first interval.
- **Loops on screen**: the grid and the piano roll light the notes as they play: a track shorter than its pattern
  shows its repeats, a note past the loop point lights once, a loop length of 0 no longer lights every step, and
  the repeats stop at the pattern's end.
- **Recording**: a note played while a shorter track loops goes into its loop and plays every time round; on a
  loop of 2 beats in a pattern of 4, a note played on the second time round played once a pass.
- **Loop length menu**: the track menu's loop lengths are the whole track, each whole number of beats, the
  lengths under a beat and the current one; on a long track some useful lengths could not be picked.
- **Damaged files**: a note before the first beat, or a track of 0 beats or 0 steps a beat, is reported and
  loads at its default. A pattern of 0 beats exports a MIDI file of one beat, as it plays.
- **Synth screen**: a synth track without a preset, or whose preset is gone, shows the preset it plays.
- **Kit editor**: "Detected" and the NAME button read the same instrument: the one the sample's file name
  gives in its kit.
- **Undo**: two quick presses on a lane, or on a note's edge in the piano roll, are two undo steps, not one; the
  undo step of EVOLVE, ♫ Drum, ♫ Bass and ♫ Chords is named after what it did ("Auto off", not "Auto on", when a
  locked track stays in auto mode); Humanize at ±0 % no longer rounds the notes played on a MIDI keyboard and
  makes an undo step.
- **New pattern**: Ctrl+N with a kit of more than 64 instruments is refused and leaves nothing, instead of a
  pattern of 64 tracks.
- **Paste**: a block pasted or moved onto a track of coarser steps keeps one note of a pitch on a step, not two.
- **Piano roll**: a note shorter than a quarter step keeps its length until its edge is drawn out; without a
  cursor, ↑ and ↓ start from the middle of the keyboard, as ← and → do; a note dragged is no longer drawn at its
  target after an edit made during the drag.
- **Files dropped**: a project `.json` dropped on the window is imported as a project (after the same question as
  Import project), no longer read as a kit mapping.
- **MCP**: `setPatternGroove` with a groove and an amount is one undo step; a tool refused halfway leaves nothing
  behind; `createSong` refuses a name another song has, as `renameSong` does; the kit tools answer an error when
  the kits could not be saved or samples not loaded; a value out of range and a missing argument are refused in
  one wording.
- **Electro and 8bits**: the 8bits bass and brass and the electro bass and lead were a little louder than the
  other basses and leads; they now sit with them.
- **Names**: the Generate tab's **Spot Variation** is **Hit Variation**, as in its tooltip and the manual; the
  tooltip of **Measure Hits** says the same name.
- **Menus**: **Song > Song view** shows **Ctrl+3** too, as **View > Song** does. A test now checks that every
  shortcut a menu shows runs its command.
- **Window scroll bars**: drawn as the bars of the lists, so the window and its lists look alike.
- **Song panel**: the ruler keeps room for a beat number of any measure a song can have (past 999 they overlapped).
- **Grid**: a track whose steps per beat or beats are out of range in a damaged file has its loop mark and
  ghosts where its notes are drawn.
- **Perform**: the moves pick notes by their step on the grid, not by when they sound: a swung or shifted
  note is no longer doubled or lost by **Reverse** and **Shuffle**. On a grid of 5 or 7 steps a beat,
  **Octave**, **Shuffle**, **Reverse** and **Half** reach the steps the track plays, up to the end of the loop.
  **Octave**, **Percs** and **SWAP** follow the track's loop length, and **SWAP** trades the notes written,
  not their last repeat, arpeggio note or fill.
- **Grid**: **Loop length >** no longer crashes on a track of no beat read from a damaged file.
- **Song panel**: a song duplicated twice gets a name of its own each time (`copy 2`), so MCP tools find both.
- **Song panel**: inserting, deleting or repeating measures, or splitting a clip, no longer moves a pattern
  longer than a measure off its beat: a clip cut in two goes on where its pattern was. A clip may now start
  inside its pattern (`offsetMeasures` in the song file, written only when it does); its repeat marks follow.
- **Piano roll**: a chord progression is written over the beats its track plays, its loop over them all,
  no longer over the pattern's beats (a 4-beat track in an 8-beat pattern played two chords at once).
- **Generate menu**: **Lock track** locks the track focused (cursor or selected note), as its entry says;
  it no longer locks the first track when none is.
- **Files**: a note's arpeggio direction that is not up, down, updown or random is reported when the library
  loads, no longer kept as it was.
- **MCP**: `listAllInstrumentsNames` gives each instrument the pan a new track of its name starts at (−1 to 1),
  no longer an unused number of the catalog.

## 0.1.5

### New
- **Grid**: a track's right-click menu has **Steps per beat >** and **Loop length >**, one undo step each,
  so a polymetric loop or a triplet grid is set without the track editor's Loop tab. A note with a filter,
  reverb or delay lock shows a white mark on top of its cell, one third per lock.
- **Song panel**: clips are resized by their right edge (their pattern repeated for longer or shorter),
  selected several at a time (**Shift + click**, **Ctrl + A**), moved together, copied, cut, pasted,
  repeated and deleted together; **Esc** selects none. Clips bear their pattern's name, and the ruler goes
  a few measures past the song's end.
- **Automation lanes** can be bypassed (kept, not played) and moved up or down; Volume, Pan and Transpose
  lanes start two rows tall, with a line at their neutral value.
- **Song panel**: **+ NEW PATTERN**, at the end of the song's rows and above the automation lanes,
  opens the PATTERN list's styles and their patterns; the one picked is added to the song at the playhead.
- **Song panel**: a **SPECTRUM** card in the header shows the sound playing in 32 bands, from 30 Hz to 16 kHz.
- **File > Demos...**: a new electro song, **Post-Punk Rant**.
- **Perform**: twelve triggers to play a pattern live without touching its notes, each on the next loop:
  **FILL** (a snare roll on the last beat), **DROP** (kick and bass out), **SWEEP** (a low-pass filter opening) and **ECHO**
  (the last beat thrown into the echo), **SWAP** (two to six notes of the bass or the lead traded two by two, the last of
  their beats). In the header's LIVE card, after GENERATE, the **Live** menu, keys **Shift F5–F9**;
  seven more with a button but no key: **Octave**, **Double**, **Shuffle**, **Percs** (ghost notes), **Repeat**
  (the first beat on the last), **Half** (half time) and **Reverse**;
  a button lights yellow while armed, green while its move is heard. One pressed in the last tenth of a
  second of a loop waits for the loop after.
  The Perform LED, left of the LIVE card's title (or **Live > Perform auto**) draws them, and mutes and effects, loop after loop through the song form (the
  **VAR** macro sets how often), lighting the buttons of the triggers it plays; the WAV export plays it too. MCP tool **togglePatternPerform**.
- **Synth**: the filter envelope can move the cutoff in octaves (Filter Env, **curve**), for plucks and basses
  easier to shape in the low range; the sub-oscillator plays a sine, a triangle or a square (VCO1, **SubW**).
  A preset saved before sounds the same.
- **Synth**: three new oscillator waves, shaped by the oscillator's **Width**: **fold** (a sine folded back on
  itself), **warp** (a sine with a bent cycle) and **skew** (a triangle leaning towards a sawtooth). Aim an LFO or
  the mod envelope at the width for timbres that move.
- **Synth**: six wavetables for the oscillators, free of aliasing at every pitch: **vowel**, **organ**,
  **resonant**, **metal**, **digital** and **hardsync**. The oscillator's **Width** moves through each one's eight
  cycles.
- **Synth**: five more wavetables, made from recorded drums of the kits: **crash**, **cowbell**, **tom**, **hitom**
  and **ride**. The **Width** follows the sound from its attack to its end; a note at C3 plays the drum's own
  frequencies.

### Changed
- **Song panel**: opening it chooses **SONG** in the mode switch (a pattern playing plays on until stopped). An empty
  cell now takes a **double-click** to add a clip. The header's SONG card has **NEW**, **DUP**, **REN** and **DEL**,
  and the LIVE card becomes **ARRANGE** (loop, follow and zoom, automation, WAV and stem exports, insert and
  delete a measure). A strip under the timeline holds the song's description; the timeline is drawn even for an
  empty song. The project's name, description and file actions are in the **File** menu, and the pattern list,
  description and tags under the timeline are gone (pick, rename and tag patterns in the header and the
  **Pattern** menu).
- **Song panel**: rows are moved in their song only (kept as the song's `rowOrder`), and the row of the
  pattern shown is marked. **Up** / **Down** scroll the rows, **-** / **=** set the tempo. The **Edit** menu
  names and acts on the clips. **SYNTH**, **ASSIGN** and **SHUF** change every pattern of the song.
  The automation lanes stop where the song ends. A pointer over a clip shows what a drag does.
- **GENERATE and LIVE cards**: the style list, the scale and key spinners and the NRG, CPLX and VAR knobs
  change no note any more; they are kept with the pattern for the next click on ♫, DRUMS, BASS or CHORDS.
- **VU meters**: always shown on the track stripes; **Shift V**, **View > VU meters** and the Preferences line are gone.
- **Grid**: each track has **A** (auto mode) and **L** (lock) boxes under **M** / **S**, a click on one turning
  it on and the other off; they replace the badge after the track's name.
- **Header**: the macro knobs are narrower, and the KIT card has no RND button any more (a random kit is in the
  **Kit** menu, **Shift G**), to make room for the LIVE card.
- **Generate, Evolve, Perform**: the header and the menus tell apart what writes notes once from what changes the
  pattern as it plays. The GENERATE card writes (style, ♫, DRUMS, BASS, CHORDS, scale, key, NRG, CPLX); the new LIVE
  card plays: the **EVOLVE** LED (the AUTO button before: every unlocked track in auto mode, or out of it), the
  **PERFORM** LED, the **VAR** knob, which sets how much both change, and the triggers. A new **Live** menu holds
  Evolve, Perform and the triggers; **Track in auto** and **Lock the track** move to the **Pattern** menu.
- **DRUMS**, **BASS** and **CHORDS** (**Shift D**, **Shift S**) write their lines once and no longer put the tracks in
  auto mode: EVOLVE or a track's **Auto** does that. The MCP tool **toggleGeneration** is unchanged.
- **Tracks**: a track is manual, auto or locked. **Auto** and **Lock** turn each other off, and a lock now reads as
  "nothing changes this track": no generation, Evolve or Perform. The Generate tab's per-track **Variation** slider is now **Drift**, apart from the VAR macro.
- **Synth presets**: the factory presets are rewritten with the new synth, under the same names and about the same
  sounds: folded kicks with a beater click, metallic hi-hats and cymbals, a second filter, drums that react to the
  velocity and vary a little from hit to hit, unison pads, vibratos, organ and vowel wavetables. Presets you edited
  are kept as they are; presets saved by an earlier release still load.
- **Kits**: the kits made with the synth (808, 909, 606, CR-78, Simmons, latin, trap, minimal, 60s, punch) are
  rendered again from the new presets.
- **Four experimental kits**: **metallic** (bells, pipes, a gong, an anvil), **formant** (drums that speak),
  **industrial** (folded and distorted) and **glitch** (bit-crushed, stuttered, never twice the same), each with its
  presets in the synth editor.
- **Demos > Space Age & Concrete**: two songs on the sounds of the new kits, **Moog Parade** (1960s space-age pop,
  metal pipes and talking drums) and **Objets sonores** (an electro-acoustic piece of objects on loops that never
  line up twice).

## 0.1.4

### New
- **File > Demos...**: the demos by style, with twelve new demo songs (house, techno, psytrance, dubstep, amapiano,
  UK garage, lo-fi hip-hop, blues, afrobeat...).
- **A redrawn window**: a pixel font, new header, kit panel, note editor, mixer, track editor and status line.
- **Synth editor** redone, with a second filter; the computer keyboard plays the preset or sample (Z..M, Q..P).
- The **lane** (velocity, chance...) under the piano roll too, a bar per note.

### Changed
- **Swing** becomes **Groove**: straight, swing, shuffle, laid back or accent, with an amount. Old files still load.
- A new library starts with a small **starter library** instead of every demo.
- The CLAP and VST3 plugins are discontinued; the Windows setup installs the app only.

### Fixed
- Many fixes from a full code review: no data lost on save, load errors reported instead of hidden, MIDI
  import and export, song playback and exports, one undo step per action, unique names for MCP clients.

## 0.1.3

### New
- **Mixer** (F12): a strip per track with echo and reverb sends, a tape echo, a spring reverb and the master bus.
- **Song automation**: lanes for mute, solo, volume, pan, filter, sends, effects and more, drawn or recorded.
- **Song loop** on the song panel's ruler (Ctrl+L), and a timeline that zooms.
- **New kits** rendered by the synth: 808, 909, 606, CR-78, Simmons, latin, trap, minimal, vintage 60s, punch.
- **Sample editing** on the waveform: start, end, decay and an inner loop.
- **Choke groups**: a closed hi-hat cuts an open one.
- **Piano roll zones** (copy, cut, paste, move) and **Edit > Humanize...**.
- **Simple view**, and the app starts where you left off.

### Changed
- A song file is now a **project** (File > Open project...); the `.odbox` files stay the same.
- Scroll bars with zoom replace the pages of the grid and the piano roll.
- Patterns are listed by genre; tags are edited on the song screen.
- Synth: the **rnd** wave of the oscillators reads the track's sample instead of random values.
- New pattern (Ctrl+N) has a track for each instrument of the kit; the kit chosen is kept.
- Kits `real`, `open`, `ropen`, `punchy` and `vintage` removed.
- A seventh colour scheme, **High contrast** (Shift C).

## 0.1.2

### New
- **Synth**: unison, modulation matrix, chip controls (pulse width, noise modes) and new factory presets.
- **Samples**: start, end, attack, hold, reverse, loop and gate.
- **Per-track sidechain**, and **parameter locks** (filter, reverb, delay) per note.
- **Quantize** (Edit > Quantize...) and **zone selection** in the grid.
- **MIDI**: input and output, MIDI learn, clock in and out, pattern choice by program change or note.
- **Stems export** of a pattern or a song (File menu, MCP).
- **Preferences** window (Ctrl ,), metronome, tap tempo.
- About twenty new demo patterns and a full demo song.
- Windows setup, CLAP plugin in the release, Linux build.
- VST3 plugin in the release, a separate GPLv3 zip for Windows, Linux and macOS.

### Changed
- New keyboard shortcuts (F1 lists them); PATTERN / SONG mode switch.
- MIDI import and export keep note lengths.
- The filter's highpass is now textbook: a little thinner and quieter.

## 0.1.1

### New
- **CLAP / VST3 plugin**: orDrumbox runs as an instrument in a DAW and follows the
  host's transport and tempo, with automatable parameters. It has 17 stereo outputs:
  the mix, plus one per track when its Output is set to *Own*.
- **Per-track compressor** (normal or parallel) in each track's effects.
- **Kit editor** (Ctrl+K): kit title and notes, sample table, gain, transpose and decay,
  analysis and envelope.
- **Chords**: add minor, major, 7th, suspended… chords from a cell.
- **Retrigger fade**: repeats step down in velocity (Fade slider, 0.6 by default).
- **Zoom and resizable window**; compact view.
- **Save status** in the menu bar (saved, modified, save failed…); Help > About shows
  the library's path.
- Instrument picker, toast messages, F1 lists every shortcut.

### Changed
- Auto-assign: a track missing from the kit now plays the synth preset of its name
  (e.g. `CLAP_SYNTH`) instead of borrowing another kit's sample.
- New colour scheme; track and note editors separated; reworked LFO and steppers.
- Shortcuts work on any keyboard layout (AZERTY included).

### Fixed
- MIDI import: sysex events no longer shift the notes after them; program changes in
  format 0 files are read; a second track of the same instrument is kept (`PERC 2`).
- The triangle LFO stays within its min–max range.
- Some bug fixes.

## 0.1.0

First release.

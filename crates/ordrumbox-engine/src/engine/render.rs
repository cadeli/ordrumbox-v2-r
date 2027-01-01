//! The render half of the engine: the quanta, the events that start voices
//! on their frame, the LFOs and the voices' mix into the strips.

use super::*;
use ordrumbox_dsp::Retrigger;
use ordrumbox_dsp::synth::patch::VoiceMode;

impl Engine {
    /// Render `left.len()` frames (both slices the same length), replacing their content.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.render_split(left, right, |_, _, _, _| {});
    }

    /// [`Self::render`], the tracks the live mix splits ([`HostMix::split`])
    /// left out of the mix and given to `aux` instead: the track, the frame
    /// of the block its samples start at, and its strip's output, left and
    /// right, which the master bus has not touched. A track whose strip is
    /// idle gives nothing: its output is silent there.
    pub fn render_split(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        mut aux: impl FnMut(usize, usize, &[f32], &[f32]),
    ) {
        let frames = left.len().min(right.len());
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(QUANTUM);
            self.render_quantum(&mut left[done..done + n], &mut right[done..done + n], done, &mut aux);
            done += n;
        }
        self.note_out.end_due(self.clock);
        if self.live_next >= self.live.len() {
            self.live.clear();
            self.live_next = 0;
        }
    }

    /// One quantum, `at` frames into the block.
    fn render_quantum(
        &mut self,
        out_left: &mut [f32],
        out_right: &mut [f32],
        at: usize,
        aux: &mut impl FnMut(usize, usize, &[f32], &[f32]),
    ) {
        let n = out_left.len();
        self.render_quantum_voices(n);
        self.mix_strips(out_left, out_right, at, aux);
        let keep_fx = self.keep.fx;
        // The surface: the echo takes the mix unfiltered, the filter what the returns add too.
        self.surface.approach(&self.host.surface, keep_fx);
        self.returns.throw_into_echo(self.surface.echo, out_left, out_right);
        self.returns.render(out_left, out_right, self.host.echo_feedback, keep_fx, self.idle_quanta);
        self.mix_filter.process(self.surface.filter, out_left, out_right);

        // Master bus.
        let target = MasterSettings { master: self.master_target.master * self.host.gain, ..self.master_target };
        self.master_current.approach(&target, keep_fx);
        self.master.process(&self.master_current, out_left, out_right);
        self.landing.process(out_left, out_right);
        self.clock += n as u64;
    }

    /// The voices of a quantum `n` frames long into the strips' inputs,
    /// split at every event and pass end so each starts on its frame.
    fn render_quantum_voices(&mut self, n: usize) {
        let strips = self.strip_count;
        self.input_left[..strips * QUANTUM].fill(0.0);
        self.input_right[..strips * QUANTUM].fill(0.0);
        let mut offset = 0;
        while offset < n {
            let until = self.dispatch_due_events(offset).map_or(n, |frames_left| (offset + frames_left).min(n));
            let until = self.start_live_notes(offset).map_or(until, |frames_left| until.min(offset + frames_left));
            if offset == 0 {
                self.apply_lfos();
            }
            self.render_voices(offset, until);
            self.frame += (until - offset) as u64;
            offset = until;
        }
        self.forget_old_bank();
    }

    /// The strips' inputs through their strips into the bus (`out_left`,
    /// `out_right`), and into the returns by their sends; a strip on an
    /// output of its own goes to `aux` instead, `at` frames into the block.
    fn mix_strips(
        &mut self,
        out_left: &mut [f32],
        out_right: &mut [f32],
        at: usize,
        aux: &mut impl FnMut(usize, usize, &[f32], &[f32]),
    ) {
        let n = out_left.len();
        let strips = self.strip_count;
        out_left.fill(0.0);
        out_right.fill(0.0);
        self.returns.clear();
        let (host, ratios) = (&self.host, &self.cutoff_ratios);
        // The key is the level of another track's sound, before its strip:
        // a strip with a key fills its first `n` frames.
        let mut key = [0.0_f32; QUANTUM];
        for (track, channel) in self.channels[..strips].iter_mut().enumerate() {
            channel.approach(&Self::host_target(host, ratios, channel, track), self.keep);

            let range = track * QUANTUM..track * QUANTUM + n;
            let (in_l, in_r) = (&self.input_left[range.clone()], &self.input_right[range]);
            let silent_input = in_l.iter().chain(in_r).all(|&s| s == 0.0);
            if silent_input && channel.idle > self.idle_quanta {
                self.peaks[track] = 0.0;
                channel.binaural.settle(self.is_binaural);
                continue;
            }
            // Rendered on the side to measure the strip's own level.
            let (mut strip_l, mut strip_r) = ([0.0_f32; QUANTUM], [0.0_f32; QUANTUM]);
            let key = channel.key.filter(|&k| k < strips).map(|k| {
                let range = k * QUANTUM..k * QUANTUM + n;
                let (key_l, key_r) = (&self.input_left[range.clone()], &self.input_right[range]);
                for (level, (l, r)) in key.iter_mut().zip(key_l.iter().zip(key_r)) {
                    *level = l.abs().max(r.abs());
                }
                &key[..n]
            });
            channel.play(
                key,
                (in_l, in_r),
                (&mut strip_l[..n], &mut strip_r[..n]),
                self.is_binaural,
                &mut self.returns,
            );
            let mut peak = 0.0_f32;
            if host_muted(host.split, track) {
                // On an output of its own: not in the mix.
                aux(track, at, &strip_l[..n], &strip_r[..n]);
                peak = strip_l[..n].iter().chain(&strip_r[..n]).fold(peak, |peak, s| peak.max(s.abs()));
            } else {
                for (out, s) in out_left.iter_mut().zip(&strip_l[..n]).chain(out_right.iter_mut().zip(&strip_r[..n])) {
                    *out += s;
                    peak = peak.max(s.abs());
                }
            }
            channel.idle = if silent_input && peak < IDLE_LEVEL { channel.idle.saturating_add(1) } else { 0 };
            self.peaks[track] = peak;
        }
    }

    /// Start the events due at the current frame (moving to the next pass at
    /// the end of this one); frames until the next event or pass end, `None`
    /// when stopped. `offset` is the position in the quantum.
    fn dispatch_due_events(&mut self, offset: usize) -> Option<usize> {
        loop {
            // Taken out and put back, so no reference count changes here.
            let pass = self.current.take()?;
            if self.frame >= pass.frames {
                self.pass_number += 1;
                match self.next.take() {
                    // `pass` is dropped here, never its last reference (the controller keeps one).
                    Some(next) if next.number == self.pass_number => self.load(next, 0),
                    _ => {
                        // Next pass late: play this one again rather than stop.
                        self.transport_tick += u64::from(pass.ticks);
                        self.frame = 0;
                        self.cursor = 0;
                        self.clock_out.restart();
                        self.current = Some(pass);
                    }
                }
                continue;
            }
            let now = self.clock + offset as u64;
            while let Some(event) = pass.events.get(self.cursor).filter(|e| e.frame <= self.frame) {
                self.cursor += 1;
                // It would be heard on a strip opened to audition its track.
                if event.is_key_only && self.channels.get(event.sound.track()).is_some_and(|c| c.is_auditioned) {
                    continue;
                }
                self.start(event, &pass.patches, now, 1.0, 1.0);
                // A track the host mutes sends nothing.
                if !host_muted(self.host.muted, event.sound.track()) {
                    self.note_out.send(event, now);
                }
                self.lock_strip(event, &pass);
            }
            let next_stop = pass.events.get(self.cursor).map_or(pass.frames, |e| e.frame);
            let next_stop = self.clock_out.due(&pass, self.frame, now).map_or(next_stop, |pulse| pulse.min(next_stop));
            let frames_left = usize::try_from(next_stop - self.frame).unwrap_or(usize::MAX);
            self.current = Some(pass);
            return Some(frames_left);
        }
    }

    /// Set the strip of `event`'s track as its note locks it
    /// ([`StripLock`]): at once, like a voice starting, not ramped. What it
    /// does not lock goes on where the track's LFOs have it.
    fn lock_strip(&mut self, event: &Event, pass: &Pass) {
        let track = event.sound.track();
        let (Some(lock), Some(base), Some(channel)) =
            (&event.lock, pass.strips.get(track), self.channels.get_mut(track))
        else {
            return;
        };
        let mut moved = *base;
        let tick = pass.tick_at(self.frame);
        for lfo in pass.lfos.iter().filter(|lfo| lfo.track == track) {
            lfo.apply(tick, &mut moved);
        }
        lock.apply(&moved, &mut channel.target);
        lock.apply(&moved, &mut channel.current);
        channel.lock = *lock;
    }

    /// Start the live notes due at `offset` in the quantum; frames until
    /// the next one, `None` when none is left.
    fn start_live_notes(&mut self, offset: usize) -> Option<usize> {
        let now = self.clock + offset as u64;
        // Taken out and put back, so no reference count changes here.
        let keymap = self.keymap.take();
        while let Some(note) = self.live.get(self.live_next).copied().filter(|n| n.clock <= now) {
            if let Some(keymap) = &keymap
                && let Some((event, ratio)) = keymap.event(note.note.channel, note.note.key)
                && let Some(event) = keymap.pass().events.get(event)
            {
                self.start(event, &keymap.pass().patches, now, note.velocity, ratio);
            }
            self.live_next += 1;
        }
        self.keymap = keymap;
        let next = self.live.get(self.live_next)?;
        usize::try_from(next.clock.saturating_sub(now)).ok()
    }

    /// Set the strip targets from the LFO values of the tick playing; a
    /// note's lock wins over them until the next note.
    pub(super) fn apply_lfos(&mut self) {
        let Some(pass) = &self.current else { return };
        let tick = pass.tick_at(self.frame);
        for lfo in pass.lfos.iter().filter(|l| l.track < MAX_TRACKS) {
            let channel = &mut self.channels[lfo.track];
            lfo.apply(tick, &mut channel.target);
            channel.lock.hold(&mut channel.target);
        }
    }

    /// Release the voices a note of `event` on `track` cuts: the track's own
    /// when it is mono, and those of every track of its choke group.
    fn release_cut(&mut self, track: usize, event: &Event, now_seconds: f64) {
        let (mono, group) = (event.mono, event.choke_group);
        if !mono && group.is_none() {
            return;
        }
        let groups = &self.choke_groups;
        let cuts = |t: usize| (mono && t == track) || group.is_some_and(|g| groups.get(t) == Some(&Some(g)));
        let sample_rate = self.sample_rate;
        for voice in self.voices.iter_mut().filter(|v| v.is_active() && cuts(v.track())) {
            voice.release(sample_rate);
        }
        for synth in self.synths.iter_mut().filter(|v| v.is_active() && cuts(v.track())) {
            synth.release_at(now_seconds);
        }
    }

    /// Start `event` at clock frame `now`, its level scaled by `velocity`
    /// and its pitch by `ratio` (1 for a note as built), its synth patch
    /// taken from `patches`.
    pub(super) fn start(&mut self, event: &Event, patches: &[SynthPatch], now: u64, velocity: f32, ratio: f64) {
        let track = event.sound.track();
        if track >= MAX_TRACKS {
            return;
        }
        let now_seconds = self.seconds(now);
        // Before the cut, which would release the voice a mono note plays over.
        let mono_voice = match event.sound {
            Sound::Synth(synth) => patches.get(synth.patch).and_then(|p| self.mono_voice(track, p, now_seconds)),
            Sound::Sample(_) => None,
        };
        self.choke_groups[track] = event.choke_group;
        self.release_cut(track, event, now_seconds);
        match event.sound {
            Sound::Sample(params) => {
                let Some(sample) = self.bank.get(params.sample) else { return };
                self.serial += 1;
                let slot = free_or_oldest(&self.voices, SampleVoice::is_active, SampleVoice::serial);
                let pan = if self.is_binaural { event.note_pan } else { params.pan };
                let params = VoiceStart { peak: params.peak * velocity, ratio: params.ratio * ratio, pan, ..params };
                self.voices[slot].start(&params, &sample.buffer, self.sample_rate, self.serial);
                self.is_of_old_bank[slot] = false;
            }
            Sound::Synth(synth) => {
                let Some(&patch) = patches.get(synth.patch) else { return };
                self.serial += 1;
                let osc_freq = patch.osc_freq.map(|f| f * ratio);
                let pan = if self.is_binaural { f64::from(event.note_pan) } else { patch.pan };
                let is_drive_oversampled = patch.is_drive_oversampled && !self.is_low_cpu;
                let peak = patch.peak * f64::from(velocity);
                let patch = SynthPatch { peak, osc_freq, pan, is_drive_oversampled, ..patch };
                let slot = match mono_voice {
                    Some((slot, how)) => {
                        // One voice plays the track: any other ends.
                        let playing = |(i, other): &(usize, &mut SynthVoice)| {
                            *i != slot && other.is_active() && other.track() == track
                        };
                        for (_, other) in self.synths.iter_mut().enumerate().filter(playing) {
                            other.release_at(now_seconds);
                        }
                        self.synths[slot].retrigger(&patch, now_seconds, self.serial, how);
                        slot
                    }
                    None => {
                        let slot = free_or_oldest(&self.synths, SynthVoice::is_active, SynthVoice::serial);
                        self.synths[slot].start(&patch, track, now_seconds, self.serial);
                        slot
                    }
                };
                self.synths[slot].release_at(now_seconds + synth.length_seconds);
                self.synth_samples[slot] = synth.sample;
                self.is_synth_of_old_bank[slot] = false;
            }
        }
    }

    /// The voice a note of `patch` on `track` plays over at `now` (seconds),
    /// when the patch is mono or legato: the track's synth voice started last,
    /// if one still sounds, and how it takes the note on (a legato note
    /// after a release starts again, without gliding). A note released less
    /// than a frame ago is still held: notes that touch end and start on
    /// frames rounded each its own way, and no sample has released it yet.
    fn mono_voice(&self, track: usize, patch: &SynthPatch, now: f64) -> Option<(usize, Retrigger)> {
        let how = match patch.voice_mode {
            VoiceMode::Poly => return None,
            VoiceMode::Mono => Retrigger::Glide,
            VoiceMode::Legato => Retrigger::Legato,
        };
        let (slot, voice) = self
            .synths
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_active() && v.track() == track)
            .max_by_key(|(_, v)| v.serial())?;
        let last_frame = now - 1.0 / f64::from(self.sample_rate);
        let how = if how == Retrigger::Legato && !voice.is_held(last_frame) { Retrigger::Restart } else { how };
        Some((slot, how))
    }

    /// Render the sample and synth voices playing, from frame `from` to `to`
    /// of the quantum, into the input of their track's strip.
    fn render_voices(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        for (voice, is_of_old) in self.voices.iter_mut().zip(&self.is_of_old_bank).filter(|(v, _)| v.is_active()) {
            let bank = if *is_of_old { self.old_bank.as_ref() } else { Some(&self.bank) };
            let Some(sample) = bank.and_then(|bank| bank.get(voice.sample())) else {
                *voice = SampleVoice::default();
                continue;
            };
            let base = voice.track() * QUANTUM;
            voice.render(
                &sample.buffer,
                &mut self.input_left[base + from..base + to],
                &mut self.input_right[base + from..base + to],
            );
        }
        let first_frame = self.clock + from as u64;
        let synths = self.synths.iter_mut().zip(&self.synth_samples).zip(&self.is_synth_of_old_bank);
        for ((synth, sample), is_of_old) in synths.filter(|((synth, _), _)| synth.is_active()) {
            let base = synth.track() * QUANTUM;
            // The random wave of the oscillators reads the track's sample.
            let bank = if *is_of_old { self.old_bank.as_ref() } else { Some(&self.bank) };
            let source = sample.zip(bank).and_then(|(i, bank)| bank.get(i)).map_or(&[][..], |s| s.buffer.left());
            synth.render(
                self.sample_rate,
                first_frame,
                source,
                &mut self.input_left[base + from..base + to],
                &mut self.input_right[base + from..base + to],
            );
        }
    }
}

/// A free slot, else the one started first.
fn free_or_oldest<V>(voices: &[V], active: fn(&V) -> bool, serial: fn(&V) -> u64) -> usize {
    voices
        .iter()
        .position(|v| !active(v))
        .unwrap_or_else(|| voices.iter().enumerate().min_by_key(|(_, v)| serial(v)).map_or(0, |(i, _)| i))
}

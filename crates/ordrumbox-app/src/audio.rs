//! The audio output: the default device through cpal (WASAPI on Windows,
//! CoreAudio on macOS), fed by the engine's [`AudioSide`]. The session gets it
//! as an [`AudioOutput`].

use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};
use ordrumbox_core::Scales;
use ordrumbox_core::song::DEFAULT_BPM;
use ordrumbox_engine::{AudioSide, Controller, HostTransport, SampleBank, SynthPresets};
use ordrumbox_ui::{AudioOutput, StartedOutput, Waker};

use crate::midi::Notes;
use crate::midi_out::Queue;
use crate::midi_sync::Clock;

/// Frames rendered per engine call inside a callback (scratch size).
const SCRATCH_FRAMES: usize = 4096;
/// Where, in the next block, a note played on the MIDI keyboard starts: at
/// once, its beginning.
const AT_ONCE: u32 = 0;

/// What the sound output shares with the MIDI threads and the UI thread:
/// the notes played on the input, the messages for the output, the clock
/// followed. Each output stream holds a clone.
#[derive(Debug, Clone, Default)]
pub struct MidiLinks {
    pub(crate) notes: Arc<Notes>,
    pub(crate) out: Arc<Queue>,
    pub(crate) clock: Arc<Clock>,
}

/// Where a stream's errors go.
#[derive(Debug, Clone)]
struct Errors {
    /// The last one, until the UI takes it.
    last: Arc<Mutex<Option<String>>>,
    /// Wakes the UI for it.
    waker: Waker,
}

/// A running output stream; dropping it stops the sound.
struct Output {
    /// `None` once it is dropped.
    stream: Option<cpal::Stream>,
    /// The notes its stream reads.
    notes: Arc<Notes>,
    /// The messages its stream sends.
    midi_out: Arc<Queue>,
    device: String,
    sample_rate: u32,
    /// The last stream error (a device unplugged…), until the UI takes it.
    error: Arc<Mutex<Option<String>>>,
}

impl Drop for Output {
    /// Its stream reads the MIDI notes no more, and what it left playing on
    /// the MIDI output ends: once the stream is gone, as it would play on.
    fn drop(&mut self) {
        self.stream = None;
        self.notes.remove_reader();
        self.midi_out.release();
    }
}

impl AudioOutput for Output {
    fn device(&self) -> &str {
        &self.device
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn take_error(&self) -> Option<String> {
        self.error.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take()
    }
}

impl std::fmt::Debug for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Output").field("device", &self.device).field("sample_rate", &self.sample_rate).finish()
    }
}

/// The name a device is chosen by.
fn name_of(device: &cpal::Device) -> Result<String, String> {
    device.description().map(|d| d.name().to_owned()).map_err(|e| format!("audio device name: {e}"))
}

/// The names of the output devices, for File > Audio output; a name that
/// cannot be read fails the list, since a device is chosen by its name.
pub fn devices() -> Result<Vec<String>, String> {
    let devices = cpal::default_host().output_devices().map_err(|e| format!("audio devices: {e}"))?;
    devices.map(|device| name_of(&device)).collect()
}

/// Open the output device chosen in File > Audio output, else the default
/// one, and start rendering. A device chosen that is gone (unplugged) gives
/// way to the default one, and the name shown says so. Its callback plays
/// the notes of `midi`, follows its clock and sends to its output; `waker`
/// wakes the UI for an error, which it may be too idle to see.
pub fn start(
    midi: &MidiLinks,
    waker: &Waker,
    bank: Arc<SampleBank>,
    scales: Scales,
    synths: SynthPresets,
) -> StartedOutput {
    let host = cpal::default_host();
    let wanted = ordrumbox_ui::chosen_device(ordrumbox_ui::settings_path().as_deref())?;
    let chosen = match wanted.as_deref() {
        Some(wanted) => host
            .output_devices()
            .map_err(|e| format!("audio devices: {e}"))?
            .find(|device| name_of(device).is_ok_and(|name| name == wanted)),
        None => None,
    };
    let missing = wanted.as_deref().filter(|_| chosen.is_none());
    let device = chosen.or_else(|| host.default_output_device()).ok_or("no audio output device")?;
    let name = name_of(&device)?;
    let name = match missing {
        Some(missing) => format!("{name} (\"{missing}\" not found)"),
        None => name,
    };
    let supported = device.default_output_config().map_err(|e| format!("{name}: {e}"))?;
    let config: StreamConfig = supported.config();
    let channels = output_channels(&config).map_err(|e| format!("{name}: {e}"))?;
    let (controller, audio) = Controller::new(config.sample_rate as f32, bank, scales, synths);

    let errors = Errors { last: Arc::default(), waker: waker.clone() };
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config, channels, audio, midi.clone(), errors.clone()),
        SampleFormat::I16 => build::<i16>(&device, &config, channels, audio, midi.clone(), errors.clone()),
        SampleFormat::I32 => build::<i32>(&device, &config, channels, audio, midi.clone(), errors.clone()),
        SampleFormat::U16 => build::<u16>(&device, &config, channels, audio, midi.clone(), errors.clone()),
        other => return Err(format!("{name}: unsupported sample format {other}")),
    }
    .map_err(|e| format!("{name}: {e}"))?;
    stream.play().map_err(|e| format!("{name}: {e}"))?;
    // Removed when the output is dropped: the stream reads the MIDI notes from now on.
    midi.notes.add_reader();
    let output = Output {
        stream: Some(stream),
        notes: midi.notes.clone(),
        midi_out: midi.out.clone(),
        device: name,
        sample_rate: config.sample_rate,
        error: errors.last,
    };
    Ok((Box::new(output), controller))
}

/// The channels of a stream of `config`; none is refused, before the stream
/// starts: the callback divides by it.
fn output_channels(config: &StreamConfig) -> Result<NonZeroUsize, String> {
    NonZeroUsize::new(usize::from(config.channels)).ok_or_else(|| "no output channel".to_owned())
}

/// `left` and `right` written into `out`, interleaved on `channels`
/// channels: their mean on one, else the first two, the others silent. The
/// case is chosen once for the block.
fn interleave<T: SizedSample + FromSample<f32>>(out: &mut [T], channels: NonZeroUsize, left: &[f32], right: &[f32]) {
    match channels.get() {
        1 => {
            for ((mono, l), r) in out.iter_mut().zip(left).zip(right) {
                *mono = T::from_sample((l + r) * 0.5);
            }
        }
        channels => {
            for ((frame, &l), &r) in out.chunks_exact_mut(channels).zip(left).zip(right) {
                if let [first, second, rest @ ..] = frame {
                    *first = T::from_sample(l);
                    *second = T::from_sample(r);
                    rest.fill(T::from_sample(0.0));
                }
            }
        }
    }
}

/// The output stream of `device` in `config`, on `channels` channels,
/// rendered by `audio`.
fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: NonZeroUsize,
    mut audio: AudioSide,
    midi: MidiLinks,
    errors: Errors,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let rate = config.sample_rate;
    let midi_out = midi.out.clone();
    // Where the transport followed is after the last block, gone on with when the MIDI thread holds the clock.
    let mut followed = HostTransport { playing: false, bpm: DEFAULT_BPM, beat: 0.0 };
    // Allocated here, before the stream starts: the callback never allocates.
    let mut left = vec![0.0f32; SCRATCH_FRAMES];
    let mut right = vec![0.0f32; SCRATCH_FRAMES];
    let mut is_first_block = true;
    device.build_output_stream(
        *config,
        move |data: &mut [T], _| {
            if is_first_block {
                // Notes played before this stream started are not for it.
                midi.notes.clear();
                is_first_block = false;
            }
            // The notes played on the MIDI keyboard since the last callback.
            while let Some(note) = midi.notes.pop() {
                audio.trigger(note.channel, note.key, note.velocity, AT_ONCE);
            }
            let mut done = 0;
            for chunk in data.chunks_mut(SCRATCH_FRAMES * channels.get()) {
                let frames = chunk.len() / channels;
                if midi.clock.is_following() {
                    // The MIDI clock's transport, where it is when this chunk plays.
                    let ahead = done as f64 / f64::from(rate);
                    followed = midi.clock.transport(ahead).unwrap_or(followed);
                    audio.render_synced(&mut left[..frames], &mut right[..frames], followed);
                    followed = followed.after(frames as f64 / f64::from(rate));
                } else {
                    audio.render(&mut left[..frames], &mut right[..frames]);
                }
                crate::midi_out::send_block(&mut audio, &midi.out, done, rate);
                done += frames;
                interleave(chunk, channels, &left[..frames], &right[..frames]);
            }
        },
        // Called outside the audio callback: it may lock and allocate.
        move |err| {
            // The device is gone: no callback comes to end the notes it left playing.
            if matches!(err.kind(), ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated) {
                midi_out.release();
            }
            *errors.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(err.to_string());
            errors.waker.wake();
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels(count: usize) -> NonZeroUsize {
        NonZeroUsize::new(count).unwrap()
    }

    #[test]
    fn a_stream_without_a_channel_is_refused() {
        let config = |channels| StreamConfig { channels, sample_rate: 44_100, buffer_size: cpal::BufferSize::Default };
        assert_eq!(output_channels(&config(0)), Err("no output channel".to_owned()));
        assert_eq!(output_channels(&config(2)), Ok(channels(2)));
    }

    #[test]
    fn a_block_is_interleaved_on_one_two_or_more_channels() {
        let (left, right) = ([0.5, -1.0], [0.25, 1.0]);
        let mut mono = [9.0_f32; 2];
        interleave(&mut mono, channels(1), &left, &right);
        assert_eq!(mono, [0.375, 0.0]);
        let mut stereo = [9.0_f32; 4];
        interleave(&mut stereo, channels(2), &left, &right);
        assert_eq!(stereo, [0.5, 0.25, -1.0, 1.0]);
        let mut quad = [9.0_f32; 8];
        interleave(&mut quad, channels(4), &left, &right);
        assert_eq!(quad, [0.5, 0.25, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0]);
    }
}

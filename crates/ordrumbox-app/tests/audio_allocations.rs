//! The rule of the audio thread: what the audio callback calls allocates and
//! frees nothing. Every library shipped is played as the window plays it,
//! under an allocator that counts what a block asks of it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test: a failed expectation fails the test"
)]

use std::path::{Path, PathBuf};
use std::{fs, thread};

use assert_no_alloc::{AllocDisabler, assert_no_alloc, violation_count};
use ordrumbox_engine::{AudioSide, HostTransport};
use ordrumbox_ui::{Command, LibrarySource, Scale, Session, handed_output};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const RATE: u32 = 48_000;
/// Frames per audio callback.
const BLOCK: usize = 512;
/// The GM drum channel, and its key of a kick.
const DRUMS: (u8, u8) = (9, 36);

/// A session on a library, and its audio side rendered as the audio callback does.
struct Player {
    name: String,
    session: Session,
    audio: AudioSide,
    left: [f32; BLOCK],
    right: [f32; BLOCK],
    /// The loudest sample heard.
    peak: f32,
}

impl Player {
    fn open(path: &Path) -> Self {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let (start, sides) = handed_output(RATE);
        let mut session = Session::load(start, LibrarySource::Text(fs::read_to_string(path).unwrap()));
        session.run(Command::Metronome);
        let mut audio = sides.try_recv().expect("the sound started");
        audio.set_clock_out(true);
        Self { name, session, audio, left: [0.0; BLOCK], right: [0.0; BLOCK], peak: 0.0 }
    }

    /// `count` blocks after `what` was done, following `host` when there is
    /// one: the window's part, then the callback's, which must not allocate.
    fn render(&mut self, what: &str, count: usize, mut host: Option<HostTransport>) {
        for block in 0..count {
            self.session.update();
            let (audio, left, right) = (&mut self.audio, &mut self.left, &mut self.right);
            let before = violation_count();
            assert_no_alloc(|| {
                audio.trigger(DRUMS.0, DRUMS.1, 0.8, 3);
                match host {
                    Some(host) => audio.render_synced(left, right, host),
                    None => audio.render(left, right),
                }
                audio.take_notes(|_| {});
                audio.take_clock(|_| {});
            });
            let calls = violation_count() - before;
            assert_eq!(calls, 0, "{}, {what}, block {block}: calls to the allocator", self.name);
            self.peak = left.iter().chain(&*right).fold(self.peak, |peak, v| peak.max(v.abs()));
            if let Some(host) = &mut host {
                host.beat += BLOCK as f64 / f64::from(RATE) * host.bpm / 60.0;
            }
        }
    }

    fn run(&mut self, command: Command, blocks: usize) {
        self.session.run(command);
        self.render(&format!("{command:?}"), blocks, None);
    }
}

/// The library at `path` played: its patterns, its song, and what is changed under the music.
fn play(path: &Path) {
    let library = ordrumbox_core::Library::parse(&fs::read_to_string(path).unwrap()).unwrap().0;
    let mut player = Player::open(path);
    player.render("stopped", 4, None);
    player.run(Command::PlayPattern, 200);
    for _ in 1..library.patterns.len() {
        // About two seconds: the pass posted ahead, then the next pattern's.
        player.run(Command::NextPattern, 200);
    }
    for command in [
        Command::NextKit,
        Command::Mute,
        Command::TempoUp,
        Command::Perform(ordrumbox_core::Trigger::Fill),
        Command::PerformAuto,
        Command::ClearPattern,
        Command::Undo,
        Command::Panic,
    ] {
        player.run(command, 100);
    }
    // JAM's surface held: the filter and the echo of the whole mix.
    player.session.run(Command::Stage);
    for at in [(1100, 900), (1300, 700)] {
        assert!(player.session.surface_press((1500, 1000, Scale::ONE), at), "the surface is at {at:?}");
        player.render("the surface", 50, None);
    }
    player.session.run(Command::Grid);
    player.run(Command::PlayPattern, 20);
    if !library.songs.is_empty() {
        player.run(Command::PlaySong, 600);
        player.run(Command::PlaySong, 20);
    }
    // A MIDI clock followed: started, stopped, started from elsewhere.
    for (playing, beat) in [(true, 0.0), (false, 2.0), (true, 9.0)] {
        player.render("following a clock", 100, Some(HostTransport { playing, bpm: 130.0, beat }));
    }
    assert!(player.peak > 0.01, "{}: nothing was heard", player.name);
}

#[test]
fn no_block_of_any_library_allocates_or_frees() {
    // The count works: else the test would pass whatever the engine does.
    let before = violation_count();
    assert_no_alloc(|| drop(std::hint::black_box(vec![1_u8; 9])));
    assert_eq!(violation_count() - before, 2, "one allocation, one release");

    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
    let mut paths: Vec<PathBuf> = fs::read_dir(data.join("demos")).unwrap().map(|e| e.unwrap().path()).collect();
    paths.push(data.join("library.json"));
    assert!(paths.len() > 10, "{paths:?}");
    // The allocator counts for each thread: a few libraries at a time.
    let workers = thread::available_parallelism().map_or(1, usize::from).min(4);
    thread::scope(|scope| {
        for worker in 0..workers {
            let paths = &paths;
            scope.spawn(move || paths.iter().skip(worker).step_by(workers).for_each(|path| play(path)));
        }
    });
}

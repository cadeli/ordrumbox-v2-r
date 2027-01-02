//! orDrumbox native application.
//!
//! Loads the assets (patterns, kits, samples, synth presets) and
//! the user's library, plays the selected pattern through the default audio
//! device (per-track strips, synth tracks, master bus), and edits it with the
//! menu bar, the mouse and the keyboard (`ordrumbox-ui`: `menu`, `view::HELP`), every
//! edit undoable and saved a moment later.

// No console window in a release build on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod dialog;
mod input;
mod midi;
mod midi_out;
mod midi_sync;
mod ring;
mod window_icon;

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use ordrumbox_ui::ui_input::{Button, KeyEvent, PointerShape, ScrollDelta, single_char};
use ordrumbox_ui::{LibrarySource, Scale, Session, Ui};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopClosed};
use winit::keyboard::PhysicalKey;
use winit::monitor::MonitorHandle;
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{Fullscreen, Window, WindowId};

struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    gfx: Option<Gfx>,
    ui: Ui,
    error: Option<String>,
    /// The MIDI input open, and where its notes, knobs and clock come to the UI thread.
    midi: Option<midi::Input>,
    events: Receiver<midi::Event>,
    events_sender: Sender<midi::Event>,
    /// The notes of the pads bound to a control, for the MIDI thread.
    bound_pads: Arc<midi::BoundPads>,
    /// The MIDI output open.
    midi_out: Option<midi_out::Output>,
    /// The settings the MIDI ports were opened with.
    midi_chosen: Option<ordrumbox_ui::MidiSettings>,
    /// What the MIDI ports share with the sound output.
    midi_links: audio::MidiLinks,
    waker: ordrumbox_system::Waker,
    /// The file dialog open, if any.
    dialog: Option<dialog::Open>,
    /// The cursor the window shows, as the UI last asked for it.
    pointer_shape: PointerShape,
    /// The window's title as last set: the project and its saving state.
    title: String,
    /// `ORDRUMBOX_SCREENSHOT=path`: keep the first frame as a BMP there and
    /// quit, to check the layout without a screen capture.
    screenshot: Option<PathBuf>,
    /// The session was saved on the way out (`quit`, `fail`).
    is_saved: bool,
}

impl App {
    /// Leave on `error`, saving first: the edits made since the last save
    /// are not lost with the window.
    fn fail(&mut self, event_loop: &ActiveEventLoop, context: &str, error: impl std::fmt::Display) {
        self.is_saved = true;
        let mut told = format!("{context}: {error}");
        if let Err(unsaved) = self.ui.session.save_at_exit() {
            told.push('\n');
            told.push_str(&unsaved);
        }
        self.error = Some(told);
        event_loop.exit();
    }

    /// Open the MIDI ports now chosen, the ones open closed first; what is
    /// open and what went wrong, to be said. Nothing when the ones open were
    /// opened with the same settings; what failed to open is tried again.
    fn open_midi(&mut self) -> Vec<String> {
        let mut said = Vec::new();
        let chosen = match ordrumbox_ui::MidiSettings::load(ordrumbox_system::store::settings_path().as_deref()) {
            Ok((chosen, issues)) => {
                said.extend(issues);
                chosen
            }
            Err(e) => {
                said.push(e);
                ordrumbox_ui::MidiSettings::OFF
            }
        };
        if self.midi_chosen.as_ref() == Some(&chosen) {
            return said;
        }
        // Following the clock needs the clock's input: not before the input is open.
        self.midi_links.clock.set_following(false);
        self.midi = None;
        said.extend(self.midi_out.take().and_then(|output| output.close().err()));
        let routes = midi::Routes {
            notes: self.midi_links.notes.clone(),
            clock: self.midi_links.clock.clone(),
            pads: self.bound_pads.clone(),
            ui: self.events_sender.clone(),
            waker: self.waker.clone(),
        };
        // Whether each port chosen opened.
        let mut is_open = true;
        match midi::open(&chosen.input, routes) {
            Ok(Some(input)) => {
                said.push(format!("MIDI input: {}", input.name));
                self.midi = Some(input);
            }
            Ok(None) => {}
            Err(e) => {
                said.push(e);
                is_open = false;
            }
        }
        self.ui.session.set_midi_open(self.midi.is_some());
        is_open &= self.open_midi_out(&chosen, &mut said);
        self.follow_midi_clock(chosen.clock_in, &mut said);
        self.midi_chosen = is_open.then_some(chosen);
        said
    }

    /// Open the MIDI output now chosen, and send the clock through it if asked;
    /// `false` when it failed.
    fn open_midi_out(&mut self, chosen: &ordrumbox_ui::MidiSettings, said: &mut Vec<String>) -> bool {
        let opened = midi_out::open(&chosen.output, self.midi_links.out.clone());
        let is_open = opened.is_ok();
        match opened {
            Ok(Some(output)) => {
                said.push(format!("MIDI output: {}", output.name()));
                self.midi_out = Some(output);
            }
            Ok(None) => {}
            Err(e) => said.push(e),
        }
        self.midi_links.out.set_clock(chosen.clock_out);
        is_open
    }

    /// Follow the clock of the MIDI input, if `asked` and an input is open.
    fn follow_midi_clock(&mut self, asked: bool, said: &mut Vec<String>) {
        let follow = asked && self.midi.is_some();
        self.midi_links.clock.set_following(follow);
        self.ui.session.set_clock_follow(follow);
        if follow {
            said.push("MIDI clock: the transport follows it".to_owned());
        }
    }

    /// Between frames: the MIDI ports chosen are opened, what the input
    /// played reaches the session, and what the output says.
    fn midi_idle(&mut self) -> bool {
        let mut redraw = false;
        if self.ui.session.take_midi_change() {
            // After what the action that changed them said.
            for line in self.open_midi() {
                self.ui.session.say_also(&line);
            }
            redraw = true;
        }
        let errors = [
            self.midi.as_ref().and_then(midi::Input::take_error),
            self.midi_out.as_ref().and_then(midi_out::Output::take_error),
        ];
        let errors: Vec<String> = errors.into_iter().flatten().collect();
        if !errors.is_empty() {
            self.ui.session.say(errors.join("; "));
            redraw = true;
        }
        while let Ok(event) = self.events.try_recv() {
            redraw |= match event {
                midi::Event::Note(note) => {
                    self.ui.session.midi_note(note.channel, note.key, note.velocity);
                    true
                }
                midi::Event::Pattern(index) => {
                    self.ui.session.select_pattern_now(index);
                    true
                }
                midi::Event::Control { channel, controller, value } => {
                    self.ui.session.midi_control(channel, controller, value)
                }
                midi::Event::Pad { note, velocity } => self.ui.session.midi_pad(note, velocity),
                midi::Event::Clock(run) => {
                    self.ui.session.set_clock_running(run == midi_sync::ClockRun::Started);
                    true
                }
            };
        }
        self.bound_pads.set(&self.ui.session.bound_pads());
        redraw
    }

    fn request_redraw(&self) {
        if let Some(gfx) = &self.gfx {
            gfx.window.request_redraw();
        }
    }

    /// Tell the UI the window's current size and scale factor.
    fn sync_size(&mut self) {
        if let Some(gfx) = &self.gfx {
            let size = gfx.window.inner_size();
            let scale = Scale::from_factor(gfx.window.scale_factor());
            self.ui.set_size(size.width as i32, size.height as i32, scale);
        }
    }

    /// Tell the UI the refresh rate of the display the window is on.
    fn sync_refresh_rate(&mut self) {
        if let Some(gfx) = &self.gfx {
            let millihertz = gfx.window.current_monitor().and_then(|monitor| monitor.refresh_rate_millihertz());
            self.ui.set_refresh_rate(millihertz);
        }
    }

    #[expect(clippy::print_stderr, reason = "the screenshot mode is run from a terminal, which reads it")]
    fn redraw(&mut self) -> Result<(), String> {
        self.sync_size();
        let Some(gfx) = &mut self.gfx else { return Ok(()) };
        let size = gfx.window.inner_size();
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(()); // minimised
        };
        gfx.surface.resize(width, height).map_err(|e| format!("resize surface: {e}"))?;
        let mut buffer = gfx.surface.buffer_mut().map_err(|e| format!("get frame buffer: {e}"))?;
        let (width, height) = (pixel_count(width), pixel_count(height));
        self.ui.draw(&mut buffer, width, height);
        // Every change of the project's name or saving state is drawn: the title follows the frame.
        let title = self.ui.session.window_title();
        if title != self.title {
            gfx.window.set_title(&title);
            self.title = title;
        }
        // A failed write exits with an error: whoever asked for the file reads it next.
        if let Some(path) = &self.screenshot {
            if let Err(e) = ordrumbox_ui::save_screenshot(path, &buffer, width, height) {
                eprintln!("{}: {e}", path.display());
                std::process::exit(1);
            }
            std::process::exit(0);
        }
        buffer.present().map_err(|e| format!("present frame: {e}"))
    }

    /// Finish: save, then leave. A write that fails is told as the program
    /// ends (`report_startup_error`), the window gone with its status line.
    fn quit(&mut self, event_loop: &ActiveEventLoop) {
        self.is_saved = true;
        if let Err(unsaved) = self.ui.session.save_at_exit() {
            self.error = Some(unsaved);
        }
        event_loop.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        // The first window holds the layout at the scale of the display it
        // opens on, as far as the screen does. A smaller window scrolls.
        let monitor = event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next());
        let scale = monitor.as_ref().map_or(Scale::ONE, |monitor| Scale::from_factor(monitor.scale_factor()));
        let (width, height) = self.ui.first_size(scale, monitor.as_ref().map(screen_size));
        let initial = PhysicalSize::new(width, height);
        let [min_width, min_height] = ordrumbox_ui::MIN_WINDOW;
        let min_size = LogicalSize::new(f64::from(min_width), f64::from(min_height));
        let attributes = window_icon::with_icon(
            Window::default_attributes()
                .with_title(self.title.clone())
                .with_min_inner_size(min_size)
                .with_inner_size(initial),
        );
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Rc::new(window),
            Err(e) => return self.fail(event_loop, "create window", e),
        };
        let context = match softbuffer::Context::new(window.clone()) {
            Ok(context) => context,
            Err(e) => return self.fail(event_loop, "create graphics context", e),
        };
        match softbuffer::Surface::new(&context, window.clone()) {
            Ok(surface) => {
                self.gfx = Some(Gfx { window, surface });
                self.sync_refresh_rate();
                self.sync_size();
                self.ui.show_start_view();
                if self.screenshot.is_some() {
                    // The first frame is the picture: of the layout, not of a message over it.
                    self.ui.session.say("");
                }
            }
            Err(e) => self.fail(event_loop, "create surface", e),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        self.sync_size();
        let redraw = match event {
            WindowEvent::CloseRequested => {
                self.quit(event_loop);
                false
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    self.fail(event_loop, "redraw", e);
                }
                false
            }
            WindowEvent::Resized(_) => {
                // Full screen left by the system's own means: the menu's check follows.
                if let Some(gfx) = &self.gfx {
                    self.ui.session.set_fullscreen(gfx.window.fullscreen().is_some());
                }
                true
            }
            // On another display, maybe of another refresh rate.
            WindowEvent::Moved(_) => {
                self.sync_refresh_rate();
                false
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.sync_refresh_rate();
                true
            }
            WindowEvent::ModifiersChanged(state) => {
                self.ui.set_modifiers(input::modifiers(state.state()));
                false
            }
            WindowEvent::Focused(false) => self.ui.focus_lost(),
            // The keys held as the window takes or loses the keyboard: nobody
            // pressed them here, and `focus_lost` let go those held.
            WindowEvent::KeyboardInput { is_synthetic: true, .. } => false,
            WindowEvent::KeyboardInput { event, .. } => self.keyboard_input(&event),
            WindowEvent::CursorMoved { position, .. } => self.ui.pointer_moved(position.x, position.y),
            WindowEvent::MouseWheel { delta, .. } => self.ui.wheel(match delta {
                MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines(x, y),
                MouseScrollDelta::PixelDelta(p) => ScrollDelta::Pixels(p.x, p.y),
            }),
            WindowEvent::DroppedFile(path) => self.ui.drop_path(&path),
            WindowEvent::MouseInput { state, button, .. } => self.mouse_input(state, button),
            _ => false,
        };
        if redraw {
            self.request_redraw();
        }
        self.after_event(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.serve_dialog();
        let midi = self.midi_idle();
        let idle = self.ui.idle();
        if idle.redraw || midi {
            self.request_redraw();
        }
        event_loop.set_control_flow(idle.wake_at.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    /// The program ends. On macOS, Cmd+Q, the Dock's Quit and the end of the
    /// user's session come straight here, and `run_app` does not return: what
    /// `quit` does is done now, a failure told at once.
    #[expect(
        clippy::print_stderr,
        reason = "the program is going down: the report's own failure has nowhere else to go"
    )]
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if self.is_saved {
            return;
        }
        self.is_saved = true;
        if let Err(unsaved) = self.ui.session.save_at_exit() {
            eprintln!("{}", ordrumbox_system::startup_error::report(ordrumbox_ui::BUILD, &unsaved));
        }
    }
}

impl App {
    /// A key pressed or let go, given to the UI; whether to redraw.
    fn keyboard_input(&mut self, event: &winit::event::KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else { return false };
        self.ui.key(&KeyEvent {
            key: input::key(code),
            pressed: event.state == ElementState::Pressed,
            repeat: event.repeat,
            unmodified: event.key_without_modifiers().to_text().and_then(single_char),
            text: event.text.as_ref().map(|t| t.to_string()),
        })
    }

    /// A mouse button pressed or let go, given to the UI (the left and the
    /// right only); whether to redraw.
    fn mouse_input(&mut self, state: ElementState, button: MouseButton) -> bool {
        let button = match button {
            MouseButton::Left => Button::Left,
            MouseButton::Right => Button::Right,
            _ => return false,
        };
        match state {
            ElementState::Pressed => self.ui.pointer_pressed(button),
            ElementState::Released => self.ui.pointer_released(button),
        }
    }

    /// Show the dialog the session asked for, and give it the answer of the
    /// one open when it has one.
    fn serve_dialog(&mut self) {
        if let Some(open) = self.dialog.take() {
            match open.poll() {
                Ok(dialog::Answer::Done(request, path)) => self.ui.session.file_chosen(&request, path),
                Ok(dialog::Answer::Lost) => self.ui.session.say("the file dialog closed without an answer"),
                Err(open) => self.dialog = Some(open),
            }
        }
        let Some(request) = self.ui.session.take_file_request() else { return };
        if self.dialog.is_some() {
            self.ui.session.say("a file dialog is already open");
            return;
        }
        match dialog::Open::show(request, self.waker.clone()) {
            Ok(open) => self.dialog = Some(open),
            Err(e) => self.ui.session.say(format!("file dialog not shown: {e}")),
        }
        self.request_redraw();
    }

    /// After each window event: a quit asked from the menus or the keyboard.
    fn after_event(&mut self, event_loop: &ActiveEventLoop) {
        self.update_cursor();
        if let Some(on) = self.ui.session.take_fullscreen_request()
            && let Some(gfx) = &self.gfx
        {
            gfx.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
            self.request_redraw();
        }
        self.grow_window();
        if self.ui.session.quit_requested() {
            self.quit(event_loop);
        }
    }

    /// A larger text size chosen: the window grows with it, as far as the
    /// screen does; one that fills the screen stays as it is.
    fn grow_window(&mut self) {
        let Some(gfx) = &self.gfx else { return };
        let screen = gfx.window.current_monitor().as_ref().map(screen_size);
        let Some((width, height)) = self.ui.take_grown_size(screen) else { return };
        if gfx.window.fullscreen().is_none() && !gfx.window.is_maximized() {
            // The size it takes comes back as an event, or at once, with the next frame.
            if gfx.window.request_inner_size(PhysicalSize::new(width, height)).is_some() {
                gfx.window.request_redraw();
            }
        }
    }

    /// The window's cursor: the pointer's shape where it is now.
    fn update_cursor(&mut self) {
        let shape = self.ui.pointer_shape();
        if shape == self.pointer_shape {
            return;
        }
        self.pointer_shape = shape;
        if let Some(gfx) = &self.gfx {
            gfx.window.set_cursor(input::cursor_icon(shape));
        }
    }
}

/// The pixels of `monitor`'s screen.
fn screen_size(monitor: &MonitorHandle) -> (i32, i32) {
    let size = monitor.size();
    // A screen's sides: well within `i32`.
    (size.width as i32, size.height as i32)
}

/// A side of the window, in pixels, as a buffer's index: a `u32` always
/// fits in the `usize` of the systems the program runs on (32 or 64 bits).
const fn pixel_count(side: NonZeroU32) -> usize {
    side.get() as usize
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `ordrumbox --mcp`, started by an MCP client: the bridge to the window.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--mcp") {
        return Ok(ordrumbox_system::mcp_link::run_bridge(&ordrumbox_ui::MCP_OFFER)?);
    }
    // `ordrumbox --version`: which build this is.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--version") {
        println!("orDrumbox {}", ordrumbox_ui::BUILD);
        return Ok(());
    }
    // A panic from here on, of any thread, leaves a report.
    let crash_log = ordrumbox_system::crash_log::install(ordrumbox_ui::BUILD);
    // A failure from here on keeps the window from opening: told where the
    // user sees it, not on stderr only.
    open_window(crash_log)
        .map_err(|e| ordrumbox_system::startup_error::report(ordrumbox_ui::BUILD, &e.to_string()).into())
}

/// The files given on the command line ("open with").
fn open_arguments(session: &mut Session) {
    for arg in std::env::args_os().skip(1) {
        session.open_argument(std::path::Path::new(&arg));
    }
}

/// The window, until the user quits it.
fn open_window(crash_log: ordrumbox_system::crash_log::CrashLog) -> Result<(), Box<dyn std::error::Error>> {
    // No text without it: stop with where it was looked for.
    ordrumbox_ui::load_font()?;
    // One window per data folder: asked before anything is read or written.
    let Some(instance) = ordrumbox_system::single_instance::enter(dialog::ask_yes_no) else {
        return Ok(());
    };
    let event_loop = EventLoop::new()?;
    let proxy = event_loop.create_proxy();
    let waker = ordrumbox_system::Waker::new(move || match proxy.send_event(()) {
        // Closed: the app is quitting, there is nothing to wake.
        Ok(()) | Err(EventLoopClosed(())) => {}
    });
    let midi_links = audio::MidiLinks::default();
    let mut session = Session::load(
        Box::new({
            let (midi_links, waker) = (midi_links.clone(), waker.clone());
            move |bank, scales, synths| audio::start(&midi_links, &waker, bank, scales, synths)
        }),
        LibrarySource::UserFile,
    );
    // Held as long as the session: the lock outlives the window.
    session.hold_instance(instance);
    session.keep_crash_log(crash_log);
    session.use_native_dialogs();
    session.offer_devices(audio::devices);
    session.offer_midi_inputs(midi::ports);
    session.offer_midi_outputs(midi_out::ports);
    session.note_upgrade();
    session.note_crash();
    session.add_new_demos();
    session.start_updates(waker.clone());
    session.start_mcp(waker.clone());
    open_arguments(&mut session);
    let (events_sender, events) = std::sync::mpsc::channel();
    let title = session.window_title();
    let mut app = App {
        gfx: None,
        ui: Ui::new(session),
        error: None,
        midi: None,
        events,
        events_sender,
        bound_pads: Arc::default(),
        midi_out: None,
        midi_chosen: None,
        midi_links,
        waker,
        dialog: None,
        pointer_shape: PointerShape::Arrow,
        title,
        // A path, which need not be UTF-8.
        screenshot: std::env::var_os("ORDRUMBOX_SCREENSHOT").filter(|v| !v.is_empty()).map(PathBuf::from),
        is_saved: false,
    };
    // After what the start said: a crash, a file opened.
    for line in app.open_midi() {
        app.ui.session.say_also(&line);
    }
    event_loop.run_app(&mut app)?;
    match app.error {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

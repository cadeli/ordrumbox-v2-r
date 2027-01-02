//! How an MCP client reaches the running app. The client starts
//! `ordrumbox --mcp`, the bridge: it answers the protocol on its standard
//! input and output (`mcp.rs`) and passes each tool call to the window over
//! a TCP connection to `127.0.0.1`, on the port the app wrote at start to
//! `mcp.json` in the user data folder, with the token written there.
//!
//! Between the two, one JSON object per line: first `{"token"}`, then for
//! each call `{"name", "arguments"}`; each answered by `{"result"}` or
//! `{"error"}`. The window runs the calls one at a time, between frames;
//! the threads here only carry them.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SendError, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use ordrumbox_core::json::{self, Value};
use ordrumbox_core::num;
use ordrumbox_logic::tools::object;

use crate::background::run_in_background;
use crate::mcp::{self, Offer};
use crate::store;
use crate::waker::Waker;

/// Longest line read, bytes: a call is a few kilobytes.
const MAX_LINE_BYTES: u64 = 16 << 20;
/// Longest first line read from a connection, bytes: it holds the token
/// alone, and whoever sends it has not shown it yet.
const MAX_HELLO_BYTES: u64 = 1024;
/// Connections served at once, one per client: each holds file handles, of
/// which the app needs some to save.
const MAX_CONNECTIONS: usize = 32;
/// How long the bridge waits for the app to accept, and to answer a call.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const REPLY_TIMEOUT: Duration = Duration::from_secs(60);
/// How long the app waits for the token of a new connection: one that says
/// nothing does not keep its thread for ever.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(10);
/// The pause after a connection the system failed to accept, so that a
/// lasting failure (no file handle left) does not spin the listener.
const ACCEPT_RETRY: Duration = Duration::from_millis(200);

/// A tool call from the bridge, waiting for the window's answer.
#[derive(Debug)]
pub struct Request {
    pub name: String,
    pub arguments: Value,
    reply: Sender<Result<Value, String>>,
}

impl Request {
    pub fn answer(self, outcome: Result<Value, String>) {
        match self.reply.send(outcome) {
            // Unsent: the bridge hung up, no one is left to tell.
            Ok(()) | Err(SendError(_)) => {}
        }
    }
}

/// What the listener passes to the window: a call, a connection it
/// failed to accept (told once per run of failures) or that ended on an
/// error, or the end of the link.
#[derive(Debug)]
pub enum Incoming {
    Call(Request),
    Failed(String),
    /// The listener stopped: no call can come any more.
    Stopped,
}

/// The app's end: a listener on a thread of its own, the calls it took.
#[derive(Debug)]
pub struct Server {
    requests: Receiver<Incoming>,
    /// What the endpoint file holds: the port and the token.
    endpoint_text: String,
}

impl Server {
    /// Listen on a free port of `127.0.0.1` and write it, with a new token,
    /// to `endpoint`; `waker` is called once a call is waiting.
    pub fn start(endpoint: &Path, waker: Waker) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| format!("listen: {e}"))?;
        let port = listener.local_addr().map_err(|e| format!("listen: {e}"))?.port();
        let token = new_token();
        let text = object([("port", Value::from(u32::from(port))), ("token", Value::from(token.as_str()))]);
        let (sender, requests) = mpsc::channel();
        let server = Self { requests, endpoint_text: text.to_file_text() };
        server.announce(endpoint)?;
        run_in_background("mcp", move || accept(&listener, &token, &sender, &waker))?;
        Ok(server)
    }

    /// Write the port and the token to `endpoint` (again, when the user
    /// data folder changed: `ordrumbox --mcp` reads them there). Only the
    /// user may read the file: the token lets whoever has it drive the app.
    pub fn announce(&self, endpoint: &Path) -> Result<(), String> {
        store::write_private(endpoint, &self.endpoint_text).map_err(|e| format!("{}: {e}", endpoint.display()))
    }

    /// The next call or failure waiting, if any.
    pub fn poll(&self) -> Option<Incoming> {
        match self.requests.try_recv() {
            Ok(incoming) => Some(incoming),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Incoming::Stopped),
        }
    }
}

/// A token no other program can guess: the standard library's hash keys,
/// drawn from the system's randomness.
fn new_token() -> String {
    use std::hash::{BuildHasher, RandomState};
    let [a, b] = [0u8, 1].map(|i| RandomState::new().hash_one((i, std::process::id())));
    format!("{a:016x}{b:016x}")
}

/// Tell the window that a connection failed to open, and wake it.
fn report_failed_accept(sender: &Sender<Incoming>, waker: &Waker, e: &io::Error) -> Result<(), SendError<Incoming>> {
    sender.send(Incoming::Failed(format!("MCP: a connection failed to open: {e}")))?;
    waker.wake();
    Ok(())
}

/// Serve each connection on a thread of its own. A failure to accept is
/// passed to the window once, until a connection opens again.
fn accept(listener: &TcpListener, token: &str, sender: &Sender<Incoming>, waker: &Waker) {
    let mut failing = false;
    // One clone per connection served, dropped with its thread.
    let open = Arc::new(());
    for stream in listener.incoming() {
        let is_full = Arc::strong_count(&open) > MAX_CONNECTIONS;
        let stream = match stream.and_then(|stream| if is_full { Err(too_many_connections()) } else { Ok(stream) }) {
            Ok(stream) => stream,
            Err(e) => {
                let was_failing = std::mem::replace(&mut failing, true);
                if !was_failing && report_failed_accept(sender, waker, &e).is_err() {
                    // The window is gone: so is whoever would call.
                    return;
                }
                thread::sleep(ACCEPT_RETRY);
                continue;
            }
        };
        failing = false;
        let served = {
            let (token, sender, waker) = (token.to_owned(), sender.clone(), waker.clone());
            let slot = Arc::clone(&open);
            run_in_background("mcp connection", move || {
                let _slot = slot;
                // The bridge reports the error to its client; the window says it too.
                if let Err(e) = serve(stream, &token, &sender, &waker)
                    && sender.send(Incoming::Failed(format!("MCP: a connection ended: {e}"))).is_ok()
                {
                    waker.wake();
                }
            })
        };
        // Closed, its thread refused: the window says it, as for one that fails to open.
        if let Err(e) = served
            && report_failed_accept(sender, waker, &io::Error::other(e)).is_err()
        {
            return;
        }
    }
}

/// Why a connection past [`MAX_CONNECTIONS`] is closed at once.
fn too_many_connections() -> io::Error {
    io::Error::other(format!("{MAX_CONNECTIONS} are open already"))
}

/// One line, up to `max_bytes`; `None` at the end of the stream.
fn read_line(reader: &mut impl BufRead, max_bytes: u64) -> io::Result<Option<String>> {
    let mut line = String::new();
    let count = reader.by_ref().take(max_bytes).read_line(&mut line)?;
    if count == 0 {
        return Ok(None);
    }
    if !line.ends_with('\n') && u64::try_from(count).is_ok_and(|count| count == max_bytes) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
    }
    Ok(Some(line))
}

fn write_line(writer: &mut impl Write, value: &Value) -> io::Result<()> {
    writeln!(writer, "{}", value.to_json())?;
    writer.flush()
}

/// `{"result": value}` or `{"error": message}`.
fn outcome_json(outcome: Result<Value, String>) -> Value {
    match outcome {
        Ok(value) => object([("result", value)]),
        Err(message) => object([("error", Value::from(message))]),
    }
}

/// A call line: the tool's name and arguments.
fn parse_call(line: &str) -> Result<(String, Value), String> {
    let value = json::parse(line).map_err(|e| format!("not JSON: {e}"))?;
    let name = value.get("name").and_then(Value::as_str).ok_or("no tool name")?;
    let arguments = value.get("arguments").cloned().unwrap_or_default();
    Ok((name.to_owned(), arguments))
}

/// The token, then calls until the bridge hangs up.
fn serve(stream: TcpStream, token: &str, sender: &Sender<Incoming>, waker: &Waker) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    writer.set_read_timeout(Some(TOKEN_TIMEOUT))?;
    let Some(hello) = read_line(&mut reader, MAX_HELLO_BYTES)? else { return Ok(()) };
    let given = match json::parse(&hello) {
        Ok(value) => value.get("token").and_then(Value::as_str).map(str::to_owned),
        Err(e) => return write_line(&mut writer, &outcome_json(Err(format!("not JSON: {e}")))),
    };
    if given.as_deref() != Some(token) {
        return write_line(&mut writer, &outcome_json(Err("wrong token: start orDrumbox again".into())));
    }
    // A bridge waits for its client between calls, as long as it likes.
    writer.set_read_timeout(None)?;
    write_line(&mut writer, &outcome_json(Ok(Value::from(crate::version::CURRENT))))?;
    while let Some(line) = read_line(&mut reader, MAX_LINE_BYTES)? {
        let outcome = match parse_call(&line) {
            Ok((name, arguments)) => {
                let (reply, answer) = mpsc::channel();
                if sender.send(Incoming::Call(Request { name, arguments, reply })).is_err() {
                    return Ok(()); // the window is gone
                }
                waker.wake();
                answer.recv().unwrap_or_else(|_| Err("orDrumbox is quitting".into()))
            }
            Err(e) => Err(e),
        };
        write_line(&mut writer, &outcome_json(outcome))?;
    }
    Ok(())
}

// ─── The bridge ──────────────────────────────────────────────────────────────

/// A connection to the app.
#[derive(Debug)]
struct Connection {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Connection {
    /// Connect to the app `endpoint` names, and give its token. An app that
    /// is not there and one that does not take the connection are told apart.
    fn open(endpoint: &Path) -> Result<Self, String> {
        let (mut connection, token) = Self::reach(endpoint)
            .map_err(|e| format!("orDrumbox is not running: start it, then call the tool again ({e})"))?;
        match connection.exchange(&object([("token", Value::from(token))])) {
            Ok(Ok(_version)) => Ok(connection),
            Ok(Err(refusal)) => Err(format!("orDrumbox refused the connection: {refusal}")),
            Err(e) => Err(format!(
                "orDrumbox is running but did not take the connection: it serves {MAX_CONNECTIONS} MCP clients at once, close one, then call the tool again ({e})"
            )),
        }
    }

    /// A connection to the app `endpoint` names, and the token to give it.
    fn reach(endpoint: &Path) -> Result<(Self, String), String> {
        let value = store::load_json(endpoint)?;
        let port = value.get("port").and_then(Value::as_f64).and_then(num::whole).and_then(|p| u16::try_from(p).ok());
        let port = port.filter(|&p| p > 0);
        let token = value.get("token").and_then(Value::as_str);
        let (Some(port), Some(token)) = (port, token) else {
            return Err(format!("{}: no port or no token", endpoint.display()));
        };
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|e| format!("{address}: {e}"))?;
        stream.set_read_timeout(Some(REPLY_TIMEOUT)).map_err(|e| e.to_string())?;
        let reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        Ok((Self { reader, writer: stream }, token.to_owned()))
    }

    /// Send `message`, read the answer.
    fn exchange(&mut self, message: &Value) -> io::Result<Result<Value, String>> {
        write_line(&mut self.writer, message)?;
        let line = read_line(&mut self.reader, MAX_LINE_BYTES)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "the app closed the connection"))?;
        let answer = json::parse(&line).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        Ok(match (answer.get("result"), answer.get("error").and_then(Value::as_str)) {
            (Some(result), _) => Ok(result.clone()),
            (None, Some(error)) => Err(error.to_owned()),
            (None, None) => Err(format!("unexpected answer: {line}")),
        })
    }
}

/// What the bridge keeps between calls.
#[derive(Debug)]
struct Link {
    endpoint: PathBuf,
    connection: Option<Connection>,
}

impl Link {
    /// Run tool `name` in the window.
    fn call(&mut self, name: &str, arguments: &Value) -> Result<Value, String> {
        let message = object([("name", Value::from(name)), ("arguments", arguments.clone())]);
        // A connection kept from an earlier call may lead to an app since
        // quit or restarted: the call never reached it, so it is made once
        // more on a new connection. A call the app may have taken (its
        // answer late or garbled) is not: it would run twice.
        if let Some(connection) = &mut self.connection {
            match connection.exchange(&message) {
                Ok(outcome) => return outcome,
                Err(e) if may_have_run(&e) => {
                    self.connection = None;
                    return Err(no_answer(&e));
                }
                Err(_stale) => self.connection = None,
            }
        }
        let mut connection = Connection::open(&self.endpoint)?;
        let outcome = connection.exchange(&message).map_err(|e| no_answer(&e))?;
        self.connection = Some(connection);
        outcome
    }
}

/// What the client is told of a call whose exchange failed with `error`: that
/// it may still be running, when it may be, so that it is not made twice.
fn no_answer(error: &io::Error) -> String {
    let still = if may_have_run(error) {
        "; the call may still be running: look in the window before making it again"
    } else {
        ""
    };
    format!("orDrumbox did not answer: {error}{still}")
}

/// Whether a call whose exchange failed with `error` may have been run by
/// the app: its answer came too late or could not be read. A connection
/// refused, reset or closed before any answer lost the call.
fn may_have_run(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::InvalidData)
}

/// `ordrumbox --mcp`: answer the client on the standard input and output
/// until it closes them, as a server that offers `offer`.
pub fn run_bridge(offer: &Offer) -> Result<(), String> {
    let endpoint = store::mcp_endpoint_path().ok_or("no user data folder: the app cannot be found")?;
    let mut link = Link { endpoint, connection: None };
    let mut stdout = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| format!("standard input: {e}"))?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = mcp::answer(&line, offer, &mut |name, arguments| link.call(name, arguments)) {
            writeln!(stdout, "{answer}").and_then(|()| stdout.flush()).map_err(|e| format!("standard output: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_goes_to_the_window_and_back() {
        let dir = ordrumbox_test_support::scratch_dir("mcp-link");
        let endpoint = dir.join("mcp.json");
        let server = Server::start(&endpoint, Waker::new(|| {})).unwrap();
        // The window: answers each call with its name and arguments.
        let window = thread::spawn(move || {
            for _ in 0..2 {
                let request = loop {
                    if let Some(Incoming::Call(request)) = server.poll() {
                        break request;
                    }
                    thread::sleep(Duration::from_millis(5));
                };
                let outcome = match request.name.as_str() {
                    "fail" => Err("it failed".to_owned()),
                    _ => {
                        Ok(object([("name", Value::from(request.name.as_str())), ("args", request.arguments.clone())]))
                    }
                };
                request.answer(outcome);
            }
        });
        let mut link = Link { endpoint: endpoint.clone(), connection: None };
        let args = json::parse(r#"{"bpm":128}"#).unwrap();
        assert_eq!(link.call("setBpm", &args).unwrap().to_json(), r#"{"name":"setBpm","args":{"bpm":128}}"#);
        assert_eq!(link.call("fail", &Value::Null), Err("it failed".to_owned()));
        window.join().unwrap();

        // A wrong token is refused.
        let text = std::fs::read_to_string(&endpoint).unwrap();
        let wrong = text.replace("\"token\": \"", "\"token\": \"x");
        std::fs::write(&endpoint, wrong).unwrap();
        let error = Connection::open(&endpoint).unwrap_err();
        assert!(error.starts_with("orDrumbox refused the connection: wrong token"), "{error}");

        // No app: the client is told to start it.
        std::fs::remove_file(&endpoint).unwrap();
        let mut link = Link { endpoint, connection: None };
        let error = link.call("listPatterns", &Value::Null).unwrap_err();
        assert!(error.starts_with("orDrumbox is not running"), "{error}");
    }

    /// The next failure `server` tells, waited for.
    fn next_failure(server: &Server) -> String {
        for _ in 0..1000 {
            if let Some(Incoming::Failed(message)) = server.poll() {
                return message;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no failure told");
    }

    #[test]
    fn a_stranger_can_neither_send_much_nor_open_many_connections() {
        let dir = ordrumbox_test_support::scratch_dir("mcp-link-stranger");
        let endpoint = dir.join("mcp.json");
        let server = Server::start(&endpoint, Waker::new(|| {})).unwrap();
        let port = store::load_json(&endpoint).unwrap().get("port").and_then(Value::as_f64).unwrap() as u16;
        let connect = || TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();

        // A first line longer than a token is not read to its end.
        let mut long = connect();
        long.write_all(&vec![b' '; MAX_HELLO_BYTES as usize]).unwrap();
        assert!(next_failure(&server).contains("line too long"));
        drop(long);

        // Connections that say nothing fill the places, no more.
        let silent: Vec<TcpStream> = (0..=MAX_CONNECTIONS).map(|_| connect()).collect();
        assert!(next_failure(&server).contains("open already"));
        // A client too many is not told to start an app that runs.
        let mut link = Link { endpoint: endpoint.clone(), connection: None };
        let error = link.call("listPatterns", &Value::Null).unwrap_err();
        assert!(error.starts_with("orDrumbox is running but did not take the connection"), "{error}");
        // Gone, they leave their places to a client.
        drop(silent);
        let is_served = (0..1000).any(|_| {
            thread::sleep(Duration::from_millis(5));
            Connection::open(&endpoint).is_ok()
        });
        assert!(is_served);
    }

    #[test]
    fn a_call_the_app_may_have_taken_is_not_made_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // An app that answers `answered` calls and garbles the answer of the next.
        for answered in [1, 0] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let dir = ordrumbox_test_support::scratch_dir("mcp-link-twice");
            let endpoint = dir.join("mcp.json");
            std::fs::write(&endpoint, format!(r#"{{"port": {port}, "token": "t"}}"#)).unwrap();
            // One connection, then it ends with the link; what it took is returned.
            let server = thread::spawn(move || {
                let calls = AtomicUsize::new(0);
                let (stream, _) = listener.accept().unwrap();
                let mut writer = stream;
                let mut reader = BufReader::new(writer.try_clone().unwrap());
                read_line(&mut reader, MAX_LINE_BYTES).unwrap();
                write_line(&mut writer, &outcome_json(Ok(Value::Null))).unwrap();
                while read_line(&mut reader, MAX_LINE_BYTES).unwrap().is_some() {
                    let answer =
                        if calls.fetch_add(1, Ordering::SeqCst) < answered { "{\"result\":1}" } else { "garbled" };
                    writeln!(writer, "{answer}").unwrap();
                }
                calls.load(Ordering::SeqCst)
            });
            let mut link = Link { endpoint: endpoint.clone(), connection: None };
            for _ in 0..answered {
                assert_eq!(link.call("play", &Value::Null), Ok(Value::from(1.0)));
            }
            let error = link.call("exportSongWav", &Value::Null).unwrap_err();
            assert!(error.contains("may still be running"), "{error}");
            drop(link);
            assert_eq!(server.join().unwrap(), answered + 1, "the call is not sent again");
            std::fs::remove_file(&endpoint).unwrap();
        }
    }
}

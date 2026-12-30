//! The loopback channel between an ECAD window and `ecad-mcp`: the token file both ends find, and the window's
//! listening end.
//!
//! The transport is craft-libs' `craft-control`: one JSON object per line, on `127.0.0.1` only. A connection's first
//! request carries the token, which is made anew for every window and kept in a file only its user can read.
//!
//! - A token file belongs to the window that listens on its port. What a killed window left is deleted by the next window of that
//!   port as soon as it has the port ([`listen`]), and by any start of the app ([`clear_left`]).
//! - A request waits at most [`REPLY_WAIT`] for the window to begin it. After that it never runs, whether or not its
//!   client is still there.
//! - At most [`QUEUE`] requests wait for the window; more are refused unrun.
//!
//! Excluded: what the requests mean (the window's agent code), and the client's end (`ecad-mcp`).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use craft_control::auth::{App, pid_path, remove_token_file};
use craft_control::server::{Hub, Protocol, Summary, new_token};
use craft_control::{ControlRequest, Effect};
use ecad_electrical::ErrorKind;
use ecad_store::disk;
use serde_json::{Value, json};

use super::{MAX_REQUEST_BYTES, Refused, access};

/// How long a request may wait for the window to begin it, and for its reply.
pub const REPLY_WAIT: Duration = Duration::from_secs(60);
/// Requests waiting for the window at once.
const QUEUE: usize = 64;
/// Longest request line: an agent's request ([`MAX_REQUEST_BYTES`]) as `ecad-mcp` writes it again, with its session.
const MAX_LINE: usize = 2 * MAX_REQUEST_BYTES;

/// Whose channel this is: where the token files are, and the names used in messages.
pub fn app() -> App {
    App { name: "ECAD", data_dir, env: |_| None, utc: ecad_store::disk::utc, default_port: access::DEFAULT_PORT }
}

/// The user's folder for what belongs to one session on this computer.
fn data_dir() -> Option<PathBuf> {
    let dir = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        dir("LOCALAPPDATA").map(|d| d.join("ECAD"))
    } else {
        dir("XDG_RUNTIME_DIR").or_else(|| dir("HOME").map(|h| h.join(".cache"))).map(|d| d.join("ecad"))
    }
}

/// The token of the window listening on `port`, from its file.
pub fn token(port: u16) -> Option<String> {
    app().client_token(port, None).map(|t| t.token)
}

/// How long a port may take to refuse or take a connection, and what listens there to answer.
const ASK_WAIT: Duration = Duration::from_secs(5);

/// Delete the token files of `app` that no running window owns, which killed windows left. A window owns a file while it listens
/// on the file's port and takes the token in it; the process that wrote the file is not asked about, as its number may
/// be another program's by now. A file nobody can be asked about for certain stays. It can take seconds.
pub fn clear_left(app: &App) {
    let Some(folder) = app.token_path(0).and_then(|p| p.parent().map(Path::to_path_buf)) else { return };
    for file in disk::files_newest_first(&folder, ".token").unwrap_or_default() {
        let Some(port) = file.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u16>().ok()) else { continue };
        // Read before its window is asked: one that takes the port meanwhile writes another token.
        let Some(token) = token_in(&file) else { continue };
        if left(port, &token) {
            clear(&file, &token);
        }
    }
}

fn token_in(file: &Path) -> Option<String> {
    let text = String::from_utf8(disk::read_up_to(file, 4096).ok()?).ok()?;
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

/// Whether surely no window on `port` takes `token`: nothing listens there, or what does refuses it.
fn left(port: u16, token: &str) -> bool {
    let window = match TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), ASK_WAIT) {
        Ok(w) => w,
        Err(e) => return e.kind() == io::ErrorKind::ConnectionRefused,
    };
    // The window's end of the channel answers this itself.
    let ask = json!({"id": 0, "method": "control.running", "token": token});
    let answer = || -> io::Result<String> {
        window.set_read_timeout(Some(ASK_WAIT))?;
        (&window).write_all(format!("{ask}\n").as_bytes())?;
        let mut line = String::new();
        BufReader::new(&window).take(4096).read_line(&mut line)?;
        Ok(line)
    };
    let said = answer().ok().and_then(|line| serde_json::from_str::<Value>(&line).ok());
    said.is_some_and(|v| v["error"].as_str().is_some_and(|e| e.starts_with("unauthorized")))
}

/// Delete `file` if it still holds `token`. It is renamed first, and back when it holds another: the file a window writes
/// between the look and the deletion is never lost.
fn clear(file: &Path, token: &str) {
    let aside = file.with_extension("left");
    if disk::rename(file, &aside).is_err() {
        return;
    }
    if token_in(&aside).as_deref() == Some(token) {
        let _ = disk::remove_file(&aside);
        let _ = disk::remove_file(&pid_path(file));
    } else {
        let _ = disk::put_new(&aside, file);
    }
}

/// The answer to a request that failed.
#[must_use]
pub fn failed(why: &str, kind: ErrorKind) -> Value {
    let mut v = Refused::new(kind, why).json();
    v["ok"] = json!(false);
    v
}

/// A refusal the client may send again: nothing ran.
#[must_use]
pub fn not_run(why: &str, kind: ErrorKind) -> Value {
    let mut v = failed(why, kind);
    v["state"] = json!("not-run");
    v
}

/// The answer to a request the window on `port` closed before it began.
#[must_use]
pub fn closed(port: u16) -> Value {
    not_run(&format!("The ECAD window at 127.0.0.1:{port} closed before it did this; nothing was changed."), ErrorKind::Failed)
}

/// A client's request, waiting for the window.
pub struct Request {
    pub method: String,
    pub params: Value,
    inner: ControlRequest,
    sent: Instant,
}

impl Request {
    /// The window starts on it. `false`: its client gave up on it or it waited too long, so it must not run (it is
    /// answered as not run).
    #[must_use]
    pub fn begin(&self) -> bool {
        if self.sent.elapsed() >= REPLY_WAIT {
            self.inner.ticket.cancel();
        }
        let begun = self.inner.ticket.take();
        if begun {
            self.inner.started.store(true, std::sync::atomic::Ordering::Relaxed);
        } else {
            self.reply(not_run("the request waited too long", ErrorKind::Busy));
        }
        begun
    }

    /// Answer it. A client that is gone gets nothing.
    pub fn reply(&self, v: Value) {
        let _ = self.inner.reply.send(v);
    }
}

/// A window's listening end.
pub struct Listener {
    /// What clients ask, in order. Disconnected: nothing listens (the port is taken, or the token file could not be
    /// written).
    pub requests: Receiver<Request>,
    port: u16,
    token: Arc<OnceLock<String>>,
    wake: Wake,
}

/// What makes the window look at its requests, while there is a window.
type Wake = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

/// The thread that listens outlives the window; what wakes the window, and the window's context in it, goes with it.
impl Drop for Listener {
    fn drop(&mut self) {
        let wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(wake);
    }
}

impl Listener {
    /// Remove the token file (the window is closing), unless another window has written it since.
    pub fn revoke(&self) {
        if let (Some(token), Some(path)) = (self.token.get(), app().token_path(self.port)) {
            remove_token_file(&path, token);
        }
    }
}

/// Listen on `127.0.0.1:port`; `wake` makes the window look at its requests. The port is taken before this returns.
/// The token file is written on a thread of its own, as Windows takes a moment over a file only its user can read; a
/// client that connects meanwhile waits. The file a killed window left on the port is deleted before this returns, so no
/// client goes by its token.
pub fn listen(port: u16, wake: impl Fn() + Send + 'static) -> Listener {
    let (tx, requests) = sync_channel(QUEUE);
    let token = Arc::new(OnceLock::new());
    let held: Wake = Arc::new(Mutex::new(Some(Box::new(wake))));
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
        if let Some(left) = app().token_path(port) {
            let _ = disk::remove_file(&left);
            let _ = disk::remove_file(&pid_path(&left));
        }
        let issued = Arc::clone(&token);
        let held = Arc::clone(&held);
        let wake = move || {
            if let Some(wake) = held.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                wake();
            }
        };
        std::thread::spawn(move || {
            let served = serve(listener, port, &issued, &tx, &wake);
            drop(tx);
            if served.is_err() {
                // The window sees that nothing listens.
                wake();
            }
        });
    }
    Listener { requests, port, token, wake: held }
}

fn serve(listener: TcpListener, port: u16, issued: &OnceLock<String>, window: &SyncSender<Request>, wake: &impl Fn()) -> io::Result<()> {
    let path = app().token_path(port).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no folder for the token file"))?;
    let token = new_token().ok_or_else(|| io::Error::other("no random numbers for the token"))?;
    app().write_token_file(&path, &token)?;
    let _ = issued.set(token.clone());
    let (tx, arrivals) = channel::<ControlRequest>();
    Arc::new(Hub::new(Window, || {}, MAX_LINE)).listen(listener, token, tx, false)?;
    for inner in arrivals {
        let request = Request { method: inner.method.clone(), params: inner.params.clone(), inner, sent: Instant::now() };
        match window.try_send(request) {
            // Woken only now, when the window can see it.
            Ok(()) => wake(),
            Err(TrySendError::Full(r)) => r.reply(not_run("busy: too many queued requests", ErrorKind::Busy)),
            Err(TrySendError::Disconnected(r)) => r.reply(closed(port)),
        }
    }
    Ok(())
}

/// What the transport says about ECAD's requests.
struct Window;

impl Protocol for Window {
    fn summary(&self, method: &str, _: &Value) -> Summary {
        let effect = if matches!(method, "ecad.execute" | "ecad.tool") { Effect::Changes } else { Effect::ReadsOnly };
        Summary { what: format!("`{method}`"), effect, command: None, steps: None, long: false }
    }
    fn document(&self) -> &'static str {
        "project"
    }
    fn change_event(&self) -> &'static str {
        "project.changed"
    }
    fn revision_method(&self) -> &'static str {
        "ecad.hello"
    }
    fn docs(&self) -> &'static str {
        "docs/agents/control-protocol.md"
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A change its client gave up on is never made later, when the window is free again.
    #[test]
    fn a_request_that_waited_too_long_never_begins() {
        let request = |sent: Instant| {
            let (inner, reply) = ControlRequest::new("ecad.execute", json!({}));
            (Request { method: inner.method.clone(), params: inner.params.clone(), inner, sent }, reply)
        };
        let (fresh, _reply) = request(Instant::now());
        assert!(fresh.begin());
        let Some(long_ago) = Instant::now().checked_sub(REPLY_WAIT) else { return };
        let (late, reply) = request(long_ago);
        assert!(!late.begin());
        assert_eq!(reply.try_recv().map(|v| v["state"].clone()), Ok(json!("not-run")));
    }

    /// Whoever looks for the token once a window has the port never finds the one a killed window left there.
    #[test]
    fn a_window_takes_away_what_a_killed_one_left_on_its_port() {
        let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        let left = "0".repeat(64);
        let file = app().token_path(port).unwrap();
        app().write_token_file(&file, &left).unwrap();
        let window = listen(port, || {});
        assert_ne!(token(port), Some(left));
        let end = Instant::now() + Duration::from_secs(240);
        while window.token.get().is_none() || token(port) != window.token.get().cloned() {
            assert!(Instant::now() < end, "the window writes its own");
            std::thread::sleep(Duration::from_millis(5));
        }
        window.revoke();
        assert!(!file.exists());
    }

    /// A start of the app deletes the files no window owns, also when the process number in one is a running program's, and
    /// leaves those of a window that runs, also when the number is of a program that ended.
    #[test]
    fn a_start_deletes_the_files_no_running_window_owns() {
        static FOLDER: OnceLock<PathBuf> = OnceLock::new();
        let tmp = tempfile::tempdir().unwrap();
        FOLDER.set(tmp.path().to_path_buf()).unwrap();
        let here = App { data_dir: || FOLDER.get().cloned(), ..app() };
        let free = || TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let file = |port: u16| here.token_path(port).unwrap();
        let write = |port: u16, token: &str| here.write_token_file(&file(port), token).unwrap();

        let port = free().local_addr().unwrap().port();
        let window = listen(port, || {});
        let end = Instant::now() + Duration::from_secs(240);
        while window.token.get().is_none() {
            assert!(Instant::now() < end, "the window writes its own");
            std::thread::sleep(Duration::from_millis(5));
        }
        write(window.port, window.token.get().unwrap());
        std::fs::write(pid_path(&file(window.port)), "4294967295 1\n").unwrap();
        // Nothing listens here; the file names this process, which runs.
        let gone = free().local_addr().unwrap().port();
        write(gone, &"1".repeat(64));
        // Another program that says nothing of the token.
        let other = free();
        let quiet = other.local_addr().unwrap().port();
        write(quiet, &"2".repeat(64));
        let hangs_up = std::thread::spawn(move || drop(other.accept()));
        clear_left(&here);
        hangs_up.join().unwrap();
        assert!(file(window.port).exists() && pid_path(&file(window.port)).exists(), "its window runs");
        assert!(!file(gone).exists() && !pid_path(&file(gone)).exists(), "nobody owns it");
        assert!(file(quiet).exists(), "not known for certain");

        // A port whose window has another token: the one here is of a window before it.
        write(window.port, &"3".repeat(64));
        clear_left(&here);
        assert!(!file(window.port).exists());

        // Written by a window between the look and the deletion.
        write(gone, &"4".repeat(64));
        clear(&file(gone), &"1".repeat(64));
        assert_eq!(token_in(&file(gone)), Some("4".repeat(64)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(file(gone)).unwrap().permissions().mode() & 0o777, 0o600, "its user's only");
        }
        window.revoke();
    }

    /// The window learns that its port is taken, instead of waiting for agents that never come.
    #[test]
    fn a_taken_port_ends_the_listener() {
        let taken = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let l = listen(taken.local_addr().unwrap().port(), || {});
        assert!(l.requests.recv_timeout(Duration::from_secs(240)).is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected));
    }
}

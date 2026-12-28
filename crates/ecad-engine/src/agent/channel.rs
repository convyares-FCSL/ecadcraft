//! The loopback channel between an ECAD window and `ecad-mcp`: the token file both ends find, and the window's
//! listening end.
//!
//! The transport is craft-libs' `craft-control`: one JSON object per line, on `127.0.0.1` only. A connection's first
//! request carries the token, which is made anew for every window and kept in a file only its user can read.
//!
//! - A request waits at most [`REPLY_WAIT`] for the window to begin it. After that it never runs, whether or not its
//!   client is still there.
//! - At most [`QUEUE`] requests wait for the window; more are refused unrun.
//!
//! Excluded: what the requests mean (the window's agent code), and the client's end (`ecad-mcp`).

use std::io;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use craft_control::auth::{App, remove_token_file};
use craft_control::server::{Hub, Protocol, Summary, new_token};
use craft_control::{ControlRequest, Effect};
use ecad_electrical::ErrorKind;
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
/// client that connects meanwhile waits.
pub fn listen(port: u16, wake: impl Fn() + Send + 'static) -> Listener {
    let (tx, requests) = sync_channel(QUEUE);
    let token = Arc::new(OnceLock::new());
    let held: Wake = Arc::new(Mutex::new(Some(Box::new(wake))));
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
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

    /// The window learns that its port is taken, instead of waiting for agents that never come.
    #[test]
    fn a_taken_port_ends_the_listener() {
        let taken = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let l = listen(taken.local_addr().unwrap().port(), || {});
        assert!(l.requests.recv_timeout(Duration::from_secs(240)).is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected));
    }
}

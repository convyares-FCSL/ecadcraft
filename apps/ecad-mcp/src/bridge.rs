//! The client side of the live bridge: one `ecad-mcp --connect PORT` is
//! headless until an ECAD window answers on the port, and bridged once one does.
//!
//! # Semantics
//! - [`Mode::Undecided`] at start. Each call while undecided probes `127.0.0.1:PORT` (a refused
//!   loopback connect returns at once, else 300 ms). It answers → `ecad.hello` → [`Mode::Bridged`],
//!   which sticks. Nothing → the call runs headless; headless sticks once it records a transaction
//!   or saves ([`Link::stick_headless`]).
//! - Every `ecad.*` request carries the session id (16 hex digits, chosen here) and the agent's
//!   name, so authorship never depends on the connection.
//! - Each call goes on a connection of its own ([`craft_control::client`]) and is sent once: a call whose reply is
//!   lost is never sent again, as the window may have run it. A call refused at the door (no reply `id`: the token was
//!   not this window's) never ran, and is sent once more with the token read again.
//! - A call the window has not begun when its wait ends is taken back, so it never runs. Every error says whether
//!   anything can have changed.
//!
//! Excluded: the window's side (the desktop app's `agent` module), and launching (see
//! [`crate::launch`]).

use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use craft_control::client::{CallError, Connection};
use ecad_engine::agent::bridge::{ALLOWED_METHODS, SAY_HELLO, not_offered};
use ecad_engine::agent::{ErrorKind, Refused, channel};
use serde_json::{Value, json};

/// The port the desktop app listens on by default.
pub const DEFAULT_PORT: u16 = ecad_engine::agent::access::DEFAULT_PORT;
/// How long the probe waits for the window to accept.
pub const PROBE_TIMEOUT: Duration = Duration::from_millis(300);
/// How long `ecad.bye` may take when the server stops.
pub const BYE_TIMEOUT: Duration = Duration::from_secs(1);

/// Where the server's calls go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Not known yet: the next call probes.
    Undecided,
    /// Headless; `stuck` once it recorded a transaction or saved (then it never probes again).
    Headless { stuck: bool },
    /// The ECAD window; sticks.
    Bridged,
}

impl Mode {
    /// The mode's word in `ecad_connection`.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Undecided => "undecided",
            Mode::Headless { .. } => "headless",
            Mode::Bridged => "bridged",
        }
    }
}

/// The address of the window's port.
pub fn addr(port: u16) -> String {
    format!("127.0.0.1:{port}")
}

/// Whether something accepts connections on `127.0.0.1:port` now.
pub fn probe(port: u16) -> bool {
    let sa = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&sa, PROBE_TIMEOUT).is_ok()
}

/// Said when the window went away after the server bridged to it.
pub fn not_answering(port: u16) -> String {
    format!("The ECAD window at {} is not answering (closed?). Reopen ECAD with agent access on; nothing was changed.", addr(port))
}

/// What `craft-control` puts in the place of the reply of a request its app let go unanswered: the window went away.
const NO_REPLY_MADE: &str = "the app ended the request without a reply";

/// Why a call to the window has no result.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Failure {
    /// Nothing listens there.
    Closed,
    /// Refused before the window saw it: the token, or too many connections.
    AtTheDoor(String),
    /// The window did not begin it in time, and it was taken back.
    NotBegun,
    /// The window refused it unrun: more is waiting than it takes.
    Busy(String),
    /// The window began it, and its reply did not come in time.
    Late,
    /// The window closed with the call begun and no reply made.
    ClosedDuring,
    /// The connection was lost during the call.
    Lost,
    /// The window's own answer: a refusal, or a failed call.
    Answered(Refused),
}

impl Failure {
    /// The error for the agent: what happened to `method` at the window on `port`, and whether anything can have
    /// changed.
    fn say(&self, port: u16, method: &str) -> Refused {
        const SAFE: &str = "nothing was changed, so it is safe to send it again";
        let at = addr(port);
        let unsure = format!("`{method}` may or may not have been applied; check ecad_history");
        let said = match self {
            Failure::Closed => not_answering(port),
            Failure::AtTheDoor(e) => {
                format!("The ECAD window at {at} refused this server ({e}); {SAFE} once ECAD is restarted with agent access on.")
            }
            Failure::NotBegun => format!(
                "The ECAD window at {at} did not start the call within {} s (it may be stuck or closing); {SAFE}.",
                channel::REPLY_WAIT.as_secs()
            ),
            Failure::Busy(why) => format!("The ECAD window at {at} is busy ({why}); {SAFE}."),
            Failure::Late => {
                format!("The ECAD window at {at} started the call but did not answer within {} s: {unsure}", channel::REPLY_WAIT.as_secs())
            }
            Failure::ClosedDuring => format!("The ECAD window at {at} closed during the call: {unsure} once ECAD is open again"),
            Failure::Lost => format!("The ECAD window at {at} went away or stopped answering during the call: {unsure}"),
            Failure::Answered(e) => return e.clone(),
        };
        let kind = if matches!(self, Failure::Busy(_) | Failure::NotBegun) { ErrorKind::Busy } else { ErrorKind::Failed };
        Refused::new(kind, said)
    }

    /// The failure of a call that got no reply.
    fn unanswered(e: &CallError) -> Self {
        if matches!(e, CallError::NotRunning(_)) { Failure::Closed } else { Failure::Lost }
    }

    /// The window's reply `v` as a call's result.
    fn of_reply(v: &Value) -> Result<Value, Self> {
        if v["ok"] == json!(true) {
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }
        let e = refused_in(v);
        Err(match e.error.strip_prefix("busy: ") {
            Some(why) if v["state"] == json!("not-run") => Failure::Busy(why.to_string()),
            _ => Failure::Answered(e),
        })
    }
}

/// The refusal in the window's reply `v`. One without a kind is the transport's own.
fn refused_in(v: &Value) -> Refused {
    serde_json::from_value(v.clone()).unwrap_or_else(|_| Refused::new(ErrorKind::Failed, v["error"].as_str().unwrap_or("error")))
}

/// `method` at the window on `port`, once.
fn call(port: u16, method: &str, params: &Value) -> Result<Value, Failure> {
    let mut window = Connection::new(channel::app(), &addr(port), None);
    let ask = |window: &mut Connection| window.ask(method, params.clone()).map_err(|e| Failure::unanswered(&e));
    let asked = Instant::now();
    let mut v = ask(&mut window)?;
    if v.get("id").is_none() {
        window.disconnect();
        v = ask(&mut window)?;
        if v.get("id").is_none() {
            return Err(Failure::AtTheDoor(window.outcome(&v).err().map_or_else(String::new, String::from)));
        }
    }
    if v["running"] != json!(true) {
        return Failure::of_reply(&v);
    }
    // Nobody waits for its reply any more. Before the wait is over that is because the window let go of it as it closed,
    // which the window's end of the channel may not have heard of yet when it answers below.
    let let_go = asked.elapsed() < channel::REPLY_WAIT;
    // Take it back, unless the window has begun it.
    match window.cancel(json!({})) {
        Ok(r) if !r["cancelled"].is_null() => Err(Failure::NotBegun),
        Ok(r) if r["reply"]["error"] == json!(NO_REPLY_MADE) => Err(Failure::ClosedDuring),
        // It ended meanwhile, and its own reply is here.
        Ok(r) if r["reply"].is_object() => Failure::of_reply(&r["reply"]),
        _ if let_go => Err(Failure::ClosedDuring),
        _ => Err(Failure::Late),
    }
}

/// A fresh bridge session id: 16 hex digits.
pub fn new_session_id() -> String {
    format!("{:016x}", ecad_engine::session_seed())
}

/// One server's connection to the window.
pub struct Link {
    pub port: u16,
    /// Open the desktop app when nothing answers (`--launch`).
    pub launch: bool,
    pub mode: Mode,
    /// The session id sent with every `ecad.*` request.
    pub session: String,
    /// The window's last `ecad.hello` reply.
    pub hello: Option<Value>,
}

impl Link {
    /// A link to `port`, undecided.
    pub fn new(port: u16, launch: bool) -> Self {
        Link { port, launch, mode: Mode::Undecided, session: new_session_id(), hello: None }
    }

    /// Headless has recorded something: it never bridges from now on.
    pub fn stick_headless(&mut self) {
        if matches!(self.mode, Mode::Headless { .. } | Mode::Undecided) {
            self.mode = Mode::Headless { stuck: true };
        }
    }

    /// Decide where the next call goes: probe while undecided (or headless and not stuck), and
    /// bridge when the window answers. `Ok(true)` when bridged.
    ///
    /// # Errors
    /// The window answered but `ecad.hello` failed (the error in words); the mode is unchanged.
    pub fn decide(&mut self, name: &str, write: bool) -> Result<bool, Refused> {
        match self.mode {
            Mode::Bridged => return Ok(true),
            Mode::Headless { stuck: true } => return Ok(false),
            Mode::Undecided | Mode::Headless { stuck: false } => {}
        }
        if !probe(self.port) {
            if self.launch && self.mode == Mode::Undecided {
                crate::launch::launch_and_wait(self.port).map_err(|e| Refused::new(ErrorKind::Failed, e))?;
            } else {
                self.mode = Mode::Headless { stuck: false };
                return Ok(false);
            }
        }
        self.say_hello(name, write)?;
        self.mode = Mode::Bridged;
        Ok(true)
    }

    fn raw(&self, method: &str, params: &Value) -> Result<Value, Refused> {
        call(self.port, method, params).map_err(|e| e.say(self.port, method))
    }

    /// `ecad.hello`.
    ///
    /// # Errors
    /// The window's refusal or a transport error.
    pub fn say_hello(&mut self, name: &str, write: bool) -> Result<Value, Refused> {
        let p = json!({"session": self.session, "name": name, "write": write, "client_version": env!("CARGO_PKG_VERSION")});
        let v = self.raw("ecad.hello", &p)?;
        self.hello = Some(v.clone());
        Ok(v)
    }

    /// An `ecad.*` request with the session and name; a window that forgot the session (it
    /// restarted) gets a new hello and the request once more (it did not run).
    fn ecad(&mut self, method: &str, mut params: Value, name: &str, write: bool) -> Result<Value, Refused> {
        if let Some(o) = params.as_object_mut() {
            o.insert("session".into(), json!(self.session));
            o.insert("name".into(), json!(name));
        }
        match self.raw(method, &params) {
            Err(e) if e.error.contains(SAY_HELLO) => {
                self.say_hello(name, write)?;
                self.raw(method, &params)
            }
            r => r,
        }
    }

    /// A control method of the server, bridged: `engine.execute` becomes `ecad.execute`, the
    /// allowlisted reads go as they are, anything else is refused here.
    ///
    /// # Errors
    /// The refusal or the window's error, in words.
    pub fn call(&mut self, method: &str, params: Value, name: &str, write: bool, line: u64) -> Result<Value, Refused> {
        match method {
            "engine.execute" | "command" => {
                let command = params.get("command").cloned().unwrap_or(Value::Null);
                let p = params.get("params").cloned().unwrap_or_else(|| json!({}));
                let dry_run = params.get("dry_run").cloned().unwrap_or(Value::Null);
                self.ecad("ecad.execute", json!({"line": line, "command": command, "params": p, "dry_run": dry_run}), name, write)
            }
            m if ALLOWED_METHODS.contains(&m) => {
                if matches!(m, "ui.render" | "ui.screenshot") && params.get("path").is_some_and(|v| !v.is_null()) {
                    return Err(Refused::new(
                        ErrorKind::NotAllowed,
                        "Refused: the image comes back in the reply; agents cannot write files. Nothing was written.",
                    ));
                }
                self.raw(m, &params)
            }
            other => Err(Refused::new(ErrorKind::NotAllowed, not_offered(other))),
        }
    }

    /// An ECAD tool, bridged (`ecad.tool`). `Ok(Ok(result))` is the tool's MCP result,
    /// `Ok(Err(msg))` a protocol error (invalid arguments).
    ///
    /// # Errors
    /// The transport or the window refused the call (an `isError` result for the agent).
    pub fn tool(&mut self, tool: &str, arguments: Value, name: &str, write: bool, line: u64) -> Result<Result<Value, Refused>, Refused> {
        let v = self.ecad("ecad.tool", json!({"line": line, "tool": tool, "arguments": arguments}), name, write)?;
        if let Some(e) = v.get("protocolError") {
            return Ok(Err(refused_in(e)));
        }
        Ok(Ok(v))
    }

    /// `ecad.bye`, best effort within [`BYE_TIMEOUT`], so a hung window cannot hold the server's exit.
    pub fn bye(&mut self) {
        if self.mode != Mode::Bridged {
            return;
        }
        let mut window = Connection::new(channel::app(), &addr(self.port), None);
        let _ = window.quick("ecad.bye", json!({"session": self.session}), BYE_TIMEOUT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_says_whether_anything_can_have_changed() {
        let busy = Failure::of_reply(&channel::not_run("busy: too many queued requests", ErrorKind::Busy)).unwrap_err();
        assert_eq!(busy, Failure::Busy("too many queued requests".into()));
        for f in [busy, Failure::NotBegun, Failure::AtTheDoor("unauthorized".into())] {
            let Refused { error: r, kind } = f.say(47823, "ecad.execute");
            assert!(r.starts_with("The ECAD window at 127.0.0.1:47823 "), "{r}");
            assert!(r.contains("nothing was changed") && r.contains("safe to send it again"), "{r}");
            assert_eq!(kind, if matches!(f, Failure::AtTheDoor(_)) { ErrorKind::Failed } else { ErrorKind::Busy }, "{r}");
        }
        for f in [Failure::Late, Failure::Lost, Failure::ClosedDuring] {
            let Refused { error: r, kind } = f.say(47823, "ecad.execute");
            assert!(r.starts_with("The ECAD window at 127.0.0.1:47823 ") && r.contains("may or may not") && r.contains("check ecad_history"), "{r}");
            assert!(!r.contains("safe to send"), "{r}");
            assert_eq!(kind, ErrorKind::Failed, "{r}");
        }
        // The window's own refusals keep their sentence.
        let own = "Refused: paused by the designer; nothing was changed.";
        assert_eq!(
            Failure::of_reply(&channel::not_run(own, ErrorKind::Busy)).unwrap_err().say(1, "ecad.execute"),
            Refused::new(ErrorKind::Busy, own)
        );
        assert_eq!(new_session_id().len(), 16);
        assert!(not_offered("cmdline.input").contains("execute only"));
        assert!(not_offered("ui.click").contains("mouse and keyboard"));
    }

    /// A call in the first moment of a window is let in, on a port where a killed window left its token.
    #[test]
    fn a_call_in_the_first_moment_of_a_window_is_let_in() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let app = channel::app();
        app.write_token_file(&app.token_path(port).unwrap(), &"0".repeat(64)).unwrap();
        let window = channel::listen(port, || {});
        let caller = std::thread::spawn(move || call(port, "ecad.hello", &json!({})));
        let request = window.requests.recv_timeout(Duration::from_secs(240)).unwrap();
        assert!(request.begin());
        request.reply(json!({"ok": true, "result": "in"}));
        assert_eq!(caller.join().unwrap(), Ok(json!("in")));
        window.revoke();
    }

    /// A window that began a call and went away is said to have closed, not to have taken too long.
    #[test]
    fn a_window_that_closes_during_a_call_is_said_to_have_closed() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let window = channel::listen(port, || {});
        let caller = std::thread::spawn(move || call(port, "ecad.execute", &json!({})));
        let request = window.requests.recv_timeout(Duration::from_secs(240)).unwrap();
        assert!(request.begin());
        drop(request);
        assert_eq!(caller.join().unwrap(), Err(Failure::ClosedDuring));
        window.revoke();
    }

    /// The window lets go of a call it began, and its end of the channel still takes the call for running when it is asked
    /// to take it back: the wait was not over, so the window closed.
    #[test]
    fn a_call_let_go_before_its_wait_is_over_is_never_late() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let window = std::thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(conn.try_clone().unwrap()).lines();
            let mut methods = Vec::new();
            for answer in [json!({"ok": false, "running": true}), json!({"ok": false, "cancellable": false, "error": "cannot be cancelled"})] {
                let asked: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
                let mut answer = answer;
                answer["id"] = asked["id"].clone();
                writeln!(conn, "{answer}").unwrap();
                methods.push(asked["method"].clone());
            }
            methods
        });
        assert_eq!(call(port, "ecad.execute", &json!({})), Err(Failure::ClosedDuring));
        assert_eq!(window.join().unwrap(), [json!("ecad.execute"), json!("control.cancel")]);
    }

    /// A window that takes a call and closes without a reply gets it once: it may have run it.
    #[test]
    fn a_call_whose_reply_is_lost_is_not_sent_again() {
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let window = std::thread::spawn(move || {
            let (conn, _) = listener.accept().unwrap();
            BufReader::new(conn).read_line(&mut String::new()).unwrap();
            listener.set_nonblocking(true).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            listener.accept().is_ok()
        });
        assert_eq!(call(port, "ecad.execute", &json!({})), Err(Failure::Lost));
        assert!(!window.join().unwrap(), "sent again");
        assert_eq!(call(port, "ecad.execute", &json!({})), Err(Failure::Closed));
    }
}

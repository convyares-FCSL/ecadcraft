//! What a command costs the agent that gives it: the whole call through the real `ecad-mcp` program, from the request
//! written to its input until the answer is read from its output. The other rows time the edit itself; this one has
//! everything around it as well: the program, the gate, the checks the answer names, the file's write being started.
//!
//! # Semantics
//! - **first**: the first command of a session, a wire that works, right after the program opened the project. Each is a
//!   session of its own.
//! - **wire**, **undo**: a wire in open space, and `u` after it.
//! - **move**: the first symbol drawn on the page that takes it moved by 5 mm; moving it back is not timed.
//! - **refused**: a wire refused for its input.
//! - Each is given [`CALLS`] times on a copy of the project: the median and the worst. All but **first** are given once
//!   the program has worked its Checks list out.
//! - The program is the `ecad-mcp` beside this one, which `cargo xtask bench` builds first.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use serde_json::{Value, json};

use crate::measure::{copied, median, ms, path_text, remove};

/// How many times each command is given.
pub const CALLS: usize = 10;
/// The most wires drawn and undone while waiting for the Checks list.
const WAITS: usize = 1_000;

/// The median and the worst of the times taken, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Took {
    pub median: f64,
    pub worst: f64,
}

impl Took {
    pub(crate) fn of(mut times: Vec<f64>) -> Took {
        Took { median: median(&mut times), worst: times.last().copied().unwrap_or(0.0) }
    }
}

/// What [`measure`] measured.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MeasuredCalls {
    pub first: Took,
    pub wire: Took,
    pub undo: Took,
    pub moved: Took,
    pub refused: Took,
}

impl MeasuredCalls {
    /// Each command's name and times.
    pub fn named(&self) -> [(&'static str, Took); 5] {
        [("first", self.first), ("wire", self.wire), ("undo", self.undo), ("move", self.moved), ("refused", self.refused)]
    }
}

/// The parameters of wire number `run`: right of the sheet, clear of the generated pattern.
pub(crate) fn wire(run: usize) -> Value {
    let x = 600.0 + run as f64 * 5.0;
    json!({"points": [[x, 40.0], [x, 60.0]]})
}

/// The `ecad-mcp` program, serving one project.
struct Program {
    child: Child,
    /// `None` once it is told to end.
    ask: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
}

impl Drop for Program {
    fn drop(&mut self) {
        // It ends when its input does, and lets go of the file.
        self.ask = None;
        let _ = self.child.wait();
    }
}

impl Program {
    /// Start it on `project`, and wait until it has opened it.
    fn start(exe: &Path, project: &Path) -> Result<Program, String> {
        let folder = path_text(project.parent().ok_or("the project has no folder")?)?;
        let mut child = Command::new(exe)
            .args(["--automation-read-root", folder, "--automation-write-root", folder, "--write", "--agent", "bench"])
            .arg(project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}; build it first (cargo xtask bench does)", exe.display()))?;
        let (Some(ask), Some(answers)) = (child.stdin.take(), child.stdout.take()) else { return Err("ecad-mcp has no input or output".into()) };
        let mut p = Program { child, ask: Some(ask), answers: BufReader::new(answers) };
        let hello = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "ecad-bench", "version": "1"}});
        p.request("initialize", hello)?;
        Ok(p)
    }

    /// One request: its answer's line, and the time until it was read, in ms.
    fn request(&mut self, method: &str, params: Value) -> Result<(String, f64), String> {
        let line = format!("{}\n", json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}));
        let ask = self.ask.as_mut().ok_or("ecad-mcp has ended")?;
        let mut answer = String::new();
        let t = Instant::now();
        ask.write_all(line.as_bytes()).and_then(|()| ask.flush()).map_err(|e| format!("ecad-mcp: {e}"))?;
        let read = self.answers.read_line(&mut answer).map_err(|e| format!("ecad-mcp: {e}"))?;
        let took = ms(t);
        if read == 0 { Err(format!("ecad-mcp ended without an answer to {method}")) } else { Ok((answer, took)) }
    }

    /// What tool `name` answers, or the refusal, and the time it took.
    fn tool(&mut self, name: &str, arguments: &Value) -> Result<(Result<String, String>, f64), String> {
        let (line, took) = self.request("tools/call", json!({"name": name, "arguments": arguments}))?;
        let v: Value = serde_json::from_str(&line).map_err(|e| format!("{name}: {e}"))?;
        let text = v.pointer("/result/content/0/text").and_then(Value::as_str).unwrap_or(&line).to_string();
        let failed = v.get("error").is_some() || v.pointer("/result/isError") == Some(&Value::Bool(true));
        Ok((if failed { Err(text) } else { Ok(text) }, took))
    }

    /// A command that works: its answer and its time.
    fn command(&mut self, command: &str, params: Value) -> Result<(String, f64), String> {
        let (answer, took) = self.tool("execute", &json!({"command": command, "params": params}))?;
        Ok((answer.map_err(|e| format!("{command}: {e}"))?, took))
    }

    /// Draw a wire and undo it until its answer names the checks: the list is worked out beside the first commands.
    fn settle(&mut self) -> Result<(), String> {
        for _ in 0..WAITS {
            let (answer, _) = self.command("wire", wire(0))?;
            self.command("u", json!({}))?;
            if !answer.contains("checks_pending") {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Err("ecad-mcp did not finish its Checks list".into())
    }

    /// Move `handle` across by `x` mm; `None` when it is refused.
    fn shift(&mut self, handle: &Value, x: f64) -> Result<Option<f64>, String> {
        let params = json!({"handles": [handle], "from": [0, 0], "to": [x, 0]});
        let (answer, took) = self.tool("execute", &json!({"command": "move", "params": params}))?;
        Ok(answer.is_ok().then_some(took))
    }

    /// The first symbol drawn on the page that can be moved and moved back.
    fn movable(&mut self) -> Result<Value, String> {
        let (answer, _) = self.tool("query_entities", &json!({"type": "Insert"}))?;
        let found: Value = serde_json::from_str(&answer?).map_err(|e| format!("query_entities: {e}"))?;
        for e in found["entities"].as_array().into_iter().flatten() {
            let handle = &e["handle"];
            if self.shift(handle, SHIFT)?.is_some() {
                self.shift(handle, -SHIFT)?.ok_or("a symbol was moved and cannot be moved back")?;
                return Ok(handle.clone());
            }
        }
        Err("the page has no symbol that can be moved".into())
    }
}

/// How far a symbol is moved, in mm.
const SHIFT: f64 = 5.0;

/// The `ecad-mcp` program beside this one.
fn program() -> Result<PathBuf, String> {
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(here.with_file_name(format!("ecad-mcp{}", std::env::consts::EXE_SUFFIX)))
}

/// Measure on a copy of the project at `path`.
///
/// # Errors
/// The program is not there or cannot open the copy, or a command did not answer as it should.
pub fn measure(path: &Path, scratch: &Path) -> Result<MeasuredCalls, String> {
    let exe = program()?;
    let copy = copied(path, scratch, "calls.ecadproj")?;
    let r = timed(&exe, &copy);
    remove(&copy);
    r
}

fn timed(exe: &Path, project: &Path) -> Result<MeasuredCalls, String> {
    let mut first = Vec::new();
    for run in 0..CALLS {
        let mut p = Program::start(exe, project)?;
        first.push(p.command("wire", wire(run))?.1);
        p.command("u", json!({}))?;
    }
    let mut p = Program::start(exe, project)?;
    p.settle()?;
    let handle = p.movable()?;
    let [mut wires, mut undos, mut moves, mut refusals] = [const { Vec::new() }; 4];
    for run in 0..CALLS {
        wires.push(p.command("wire", wire(run))?.1);
        undos.push(p.command("u", json!({}))?.1);
        moves.push(p.shift(&handle, SHIFT)?.ok_or("the move was refused")?);
        p.shift(&handle, -SHIFT)?.ok_or("the move back was refused")?;
        let (answer, took) = p.tool("execute", &json!({"command": "wire", "params": {"points": []}}))?;
        if answer.is_ok() {
            return Err("a wire without points was not refused".into());
        }
        refusals.push(took);
    }
    let [first, wire, undo, moved, refused] = [first, wires, undos, moves, refusals].map(Took::of);
    Ok(MeasuredCalls { first, wire, undo, moved, refused })
}

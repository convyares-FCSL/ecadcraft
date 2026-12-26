//! The SolidCraft half of the panel link, run headless, and helpers for the round-trip test: where the programs
//! are, a small MCP client over a child's stdin and stdout, and [`draw_in_solidcraft`], which installs the plugin
//! with one folder granted, imports an exchange file from that folder and writes its drawing there. The tests are
//! `tests/all/round_trip.rs`; the program `ecad-solidcraft-draw` runs the same step for a person's try.
//!
//! Excludes: anything of ECAD's or SolidCraft's own; both are driven only through their MCP servers.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// SolidCraft's command-line program: `SOLIDCRAFT_CLI`, else where its installer puts it, else `None`.
pub fn solidcraft_cli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SOLIDCRAFT_CLI") {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let installed =
        if cfg!(windows) { PathBuf::from(r"C:\Program Files\SolidCraft\solidcraft-cli.exe") } else { PathBuf::from("/usr/bin/solidcraft-cli") };
    installed.is_file().then_some(installed)
}

/// ECAD's MCP server: `ECAD_MCP`, else `ecad-mcp` where ECAD is built ([`built`]).
pub fn ecad_mcp() -> Option<PathBuf> {
    built("ECAD_MCP", "ecad-mcp")
}

/// ECAD's reader of the panel drawing file: `ECAD_PANEL_DRAWING_READER`, else the example `check_panel_drawing` of
/// `ecad-electrical` where ECAD is built ([`built`]).
pub fn panel_drawing_reader() -> Option<PathBuf> {
    built("ECAD_PANEL_DRAWING_READER", "examples/check_panel_drawing")
}

/// A program of ECAD's: the file `variable` names, else `name` (debug, then release) in the build folder this test was built in or
/// in ECAD's own `target`, else `None`.
fn built(variable: &str, name: &str) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(variable) {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let mut dirs = Vec::new();
    if let Some(t) = std::env::var_os("CARGO_TARGET_DIR") {
        dirs.push(PathBuf::from(t));
    }
    dirs.push(ecad_dir().join("target"));
    dirs.into_iter().flat_map(|d| ["debug", "release"].map(|p| d.join(p).join(&exe))).find(|p| p.is_file())
}

/// The ECAD workspace folder.
pub fn ecad_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The plugin's workspace folder (`plugins/solidcraft/`).
pub fn plugin_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The one folder the test writes in and grants the plugin: `ECAD_PLUGIN_E2E_DIR`, else
/// `C:\dev\ecad-try\plugin-e2e` on Windows and a folder under the system's temporary folder elsewhere.
pub fn e2e_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("ECAD_PLUGIN_E2E_DIR") {
        return PathBuf::from(p);
    }
    if cfg!(windows) { PathBuf::from(r"C:\dev\ecad-try\plugin-e2e") } else { std::env::temp_dir().join("ecad-plugin-e2e") }
}

/// Longest wait for one reply before the server is taken to have stalled.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(120);

/// An MCP server running as a child process, spoken to one request at a time. Its output is read on a thread,
/// so a server that stalls fails the request after [`REPLY_TIMEOUT`] instead of hanging.
pub struct Mcp {
    child: Child,
    input: ChildStdin,
    output: Receiver<String>,
    next: u64,
    name: String,
    stderr: PathBuf,
}

impl Mcp {
    /// Start `program` with `args` and initialise the session.
    ///
    /// # Errors
    /// The program does not start or does not answer `initialize`.
    pub fn start(name: &str, program: &Path, args: &[&str], stderr: &Path) -> Result<Mcp, String> {
        let err = std::fs::File::create(stderr).map_err(|e| format!("{}: {e}", stderr.display()))?;
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(err)
            .spawn()
            .map_err(|e| format!("{name} did not start ({}): {e}", program.display()))?;
        let input = child.stdin.take().ok_or("no stdin")?;
        let stdout: ChildStdout = child.stdout.take().ok_or("no stdout")?;
        let (send, output) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut m = Mcp { child, input, output, next: 0, name: name.into(), stderr: stderr.to_path_buf() };
        m.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "ecad-plugin-e2e", "version": "0"}}),
        )?;
        m.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(m)
    }

    fn send(&mut self, v: &Value) -> Result<(), String> {
        writeln!(self.input, "{v}").and_then(|_| self.input.flush()).map_err(|e| format!("{}: {e}", self.name))
    }

    /// One JSON-RPC request and its result.
    ///
    /// # Errors
    /// The server closed, gave no reply within [`REPLY_TIMEOUT`], or answered with an error.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let deadline = Instant::now() + REPLY_TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = match self.output.recv_timeout(left) {
                Ok(line) => line,
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!(
                        "{} gave no reply to {method} within {} s (its log: {})",
                        self.name,
                        REPLY_TIMEOUT.as_secs(),
                        self.stderr.display()
                    ));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("{} closed its output during {method} (its log: {})", self.name, self.stderr.display()));
                }
            };
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            if v["id"] == json!(id) {
                if !v["error"].is_null() {
                    return Err(format!("{} {method}: {}", self.name, v["error"]));
                }
                return Ok(v["result"].clone());
            }
        }
    }

    /// Call tool `tool`; its text reply parsed as JSON (or as a string).
    ///
    /// # Errors
    /// The tool refused, with its words.
    pub fn tool(&mut self, tool: &str, args: Value) -> Result<Value, String> {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}))?;
        let text: String = r["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
        if r["isError"] == json!(true) {
            return Err(format!("{} {tool} {args}: {text}", self.name));
        }
        // While something is selected, SolidCraft adds a line about it after the JSON.
        let first = serde_json::Deserializer::from_str(&text).into_iter().next().and_then(Result::ok);
        Ok(first.unwrap_or(Value::String(text)))
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The texts a DXF writes on `layer`, from its `TEXT` entities: each one's value, the point it is placed by (its
/// alignment point when it has one, else its insertion point) and its height.
pub fn dxf_texts(dxf: &str, layer: &str) -> Vec<(String, [f64; 2], f64)> {
    let lines: Vec<&str> = dxf.lines().collect();
    let groups: Vec<(&str, &str)> = lines.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].trim(), c[1].trim())).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < groups.len() {
        if groups[i] != ("0", "TEXT") {
            i += 1;
            continue;
        }
        let (mut lay, mut value, mut insert, mut align, mut height) = ("", "", [0.0, 0.0], None::<[f64; 2]>, 0.0);
        let mut j = i + 1;
        while j < groups.len() && groups[j].0 != "0" {
            let v = groups[j].1;
            match groups[j].0 {
                "8" => lay = v,
                "1" => value = v,
                "10" => insert[0] = v.parse().unwrap_or(0.0),
                "20" => insert[1] = v.parse().unwrap_or(0.0),
                "11" => align.get_or_insert([0.0, 0.0])[0] = v.parse().unwrap_or(0.0),
                "21" => align.get_or_insert([0.0, 0.0])[1] = v.parse().unwrap_or(0.0),
                "40" => height = v.parse().unwrap_or(0.0),
                _ => {}
            }
            j += 1;
        }
        if lay == layer {
            out.push((value.to_string(), align.unwrap_or(insert), height));
        }
        i = j;
    }
    out
}

/// The straight segments a DXF draws on `layer`, from its `LINE` and `LWPOLYLINE` entities.
pub fn dxf_segments(dxf: &str, layer: &str) -> Vec<[[f64; 2]; 2]> {
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        if lines[i] == "0" && (lines[i + 1] == "LINE" || lines[i + 1] == "LWPOLYLINE") {
            let kind = lines[i + 1];
            let mut j = i + 2;
            let (mut lay, mut closed) = ("", false);
            let (mut pts, mut x, mut end) = (Vec::new(), 0.0, [0.0, 0.0]);
            while j + 1 < lines.len() && lines[j] != "0" {
                let v = lines[j + 1];
                match lines[j] {
                    "8" => lay = v,
                    "70" => closed = v.parse::<i32>().is_ok_and(|f| f & 1 == 1),
                    "10" => x = v.parse().unwrap_or(0.0),
                    "20" => pts.push([x, v.parse().unwrap_or(0.0)]),
                    "11" => end[0] = v.parse().unwrap_or(0.0),
                    "21" => end[1] = v.parse().unwrap_or(0.0),
                    _ => {}
                }
                j += 2;
            }
            if lay == layer {
                if kind == "LINE" {
                    if let Some(a) = pts.first() {
                        out.push([*a, end]);
                    }
                } else {
                    for w in pts.windows(2) {
                        out.push([w[0], w[1]]);
                    }
                    if closed && pts.len() > 2 {
                        out.push([pts[pts.len() - 1], pts[0]]);
                    }
                }
            }
            i = j;
        } else {
            i += 2;
        }
    }
    out
}

/// What [`draw_in_solidcraft`] did: the import's and the drawing's results, as the plugin returned them.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub imported: Value,
    pub drawing: Value,
}

/// SolidCraft running headless with the plugin installed.
pub struct SolidCraft {
    mcp: Mcp,
    package: PathBuf,
    approval: String,
}

impl SolidCraft {
    /// Copy the plugin's `.zip` (from anywhere) into `<folder>/plugins` and install it there with only `folder` granted (read
    /// and write) and SolidCraft's commands of `groups` (`file`), in a new design. The person's own SolidCraft (its plugins folder, approvals and settings) is not touched.
    ///
    /// # Errors
    /// SolidCraft does not start, or refuses the plugin.
    pub fn start(solidcraft: &Path, folder: &Path, zip: &Path, groups: &[&str]) -> Result<SolidCraft, String> {
        SolidCraft::begin(solidcraft, folder, zip, groups, None)
    }

    /// As [`SolidCraft::start`], in the saved design `design`, which lies in `folder`.
    ///
    /// # Errors
    /// SolidCraft does not start, cannot open the design, or refuses the plugin.
    pub fn open(solidcraft: &Path, folder: &Path, zip: &Path, groups: &[&str], design: &Path) -> Result<SolidCraft, String> {
        SolidCraft::begin(solidcraft, folder, zip, groups, Some(design))
    }

    fn begin(solidcraft: &Path, folder: &Path, zip: &Path, groups: &[&str], design: Option<&Path>) -> Result<SolidCraft, String> {
        let plugins = folder.join("plugins");
        // SolidCraft reads only inside the folders it is allowed, so the package is copied into this one first.
        std::fs::create_dir_all(&plugins).map_err(|e| format!("{}: {e}", plugins.display()))?;
        let local_zip = plugins.join("ecad-panel.zip");
        if std::fs::canonicalize(zip).ok() != std::fs::canonicalize(&local_zip).ok() {
            std::fs::copy(zip, &local_zip).map_err(|e| format!("{} to {}: {e}", zip.display(), local_zip.display()))?;
        }
        let d = folder.to_str().ok_or("the folder's path is not text")?;
        let plugins_arg = plugins.to_str().ok_or("the folder's path is not text")?;
        let mut args = vec!["--plugins-dir", plugins_arg, "mcp", "--headless"];
        if let Some(design) = design {
            args.extend(["--in", design.to_str().ok_or("the design's path is not text")?]);
        }
        args.extend(["--allow-path", d]);
        let mcp = Mcp::start("solidcraft-cli", solidcraft, &args, &folder.join("solidcraft.log"))?;
        let mut sc = SolidCraft { mcp, package: plugins.join("ecad-panel"), approval: String::new() };
        let grant = json!({"command_groups": groups, "folders": [{"name": "panel", "path": d, "read": true, "write": true}]});
        sc.command("plugin.install", json!({"path": local_zip, "replace": true, "approve": grant}))?;
        let inspected = sc.command("plugin.inspect", json!({"path": sc.package}))?;
        sc.approval = inspected["approval"].as_str().ok_or_else(|| format!("plugin.inspect gave no approval hash: {inspected}"))?.to_string();
        Ok(sc)
    }

    /// Run one of SolidCraft's own commands, as the person would.
    ///
    /// # Errors
    /// What SolidCraft refuses.
    pub fn command(&mut self, id: &str, params: Value) -> Result<Value, String> {
        self.mcp.tool("call_command", json!({"id": id, "params": params}))
    }

    /// Run the plugin's entry `entry` and return its result.
    ///
    /// # Errors
    /// What the plugin or SolidCraft refuses.
    pub fn plugin(&mut self, entry: &str, params: Value) -> Result<Value, String> {
        self.measured(entry, params).map(|(result, _)| result)
    }

    /// As [`SolidCraft::plugin`], with what the run took of SolidCraft's limits (`fuel_consumed`, `fuel_limit`, `host_calls`, …).
    ///
    /// # Errors
    /// What the plugin or SolidCraft refuses.
    pub fn measured(&mut self, entry: &str, params: Value) -> Result<(Value, Value), String> {
        let ran = self.command("plugin.run", json!({"path": self.package, "approval": self.approval, "entry": entry, "params": params}))?;
        Ok((ran["result"].clone(), ran["usage"].clone()))
    }
}

/// Run the SolidCraft step headless ([`SolidCraft::start`]): import `exchange_file` (a path from `folder`, with `/`) into a new
/// design and make its drawing, which writes the DXF and its map beside that file.
///
/// # Errors
/// SolidCraft does not start, or a step is refused; the error names the step and SolidCraft's words.
pub fn draw_in_solidcraft(solidcraft: &Path, folder: &Path, zip: &Path, exchange_file: &str) -> Result<Drawn, String> {
    let mut sc = SolidCraft::start(solidcraft, folder, zip, &[])?;
    let imported = sc.plugin("import", json!({"file": exchange_file}))?;
    let drawing = sc.plugin("drawing", json!({}))?;
    Ok(Drawn { imported, drawing })
}

/// Build the plugin's package with `cargo` into `out` (the build folder is `CARGO_TARGET_DIR`, else the
/// plugin workspace's `target`) and return its `.zip`.
///
/// # Errors
/// A build or the packing failed.
pub fn build_package(out: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| plugin_dir().join("target"));
    let build = Command::new(&cargo)
        .current_dir(plugin_dir())
        .args(["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "ecad-solidcraft-plugin"])
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !build.success() {
        return Err("building the plugin failed".into());
    }
    let module = target.join("wasm32-unknown-unknown/release/ecad_solidcraft_plugin.wasm");
    let pack = Command::new(&cargo)
        .current_dir(plugin_dir())
        .args(["run", "-q", "-p", "ecad-solidcraft-pack", "--"])
        .arg(&module)
        .arg(out)
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !pack.success() {
        return Err("packing the plugin failed".into());
    }
    Ok(out.join("ecad-panel.zip"))
}

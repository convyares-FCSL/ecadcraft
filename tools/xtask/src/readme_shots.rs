//! `cargo xtask readme-shots [--out <folder>]`: retake the main README's pictures from the demo project. It writes
//! the demo to a scratch folder (`ecad-demo`), opens it in `ecad-desktop` with agent access on a local port, and
//! takes each picture over the control channel: the control page as it prints (`ui.render` on paper) first,
//! then the main window on that page, the panel layout page and the Reports window (`ui.screenshot`). An agent cannot
//! run a circuit in the window, so the picture of Simulation is taken without one, by a test of `ecad-app`. The pictures
//! of the 3D panel come from SolidCraft and are not retaken.
//!
//! Developer tool only: it builds release binaries, opens a window and changes nothing in the project it writes.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{ecad_root, run};

/// The local port the window listens on while the pictures are taken.
const PORT: u16 = 47_917;
/// The bridge session the pictures are taken in (any 16 hex digits).
const SESSION: &str = "0000000000005eed";
/// The demo's pages the pictures show, by title.
const CONTROL: &str = "Control";
const PANEL: &str = "Panel layout +CP1";
/// The test that takes `simulation.png`.
const SIMULATION: &str = "child_takes_the_readmes_picture_of_simulation";

/// Run the subcommand with `args` (`--out <folder>`, default `docs/images`).
pub(crate) fn readme_shots(args: &[String]) -> Result<(), String> {
    let root = ecad_root()?;
    let out = match args {
        [] => root.join("docs").join("images"),
        [flag, folder] if flag == "--out" => PathBuf::from(folder),
        _ => return Err("usage: cargo xtask readme-shots [--out <folder>]".into()),
    };
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    // The test runs in its package's folder.
    let out = std::fs::canonicalize(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    run(Command::new(env!("CARGO"))
        .args(["build", "--release", "--package", "ecad-desktop", "--package", "ecad-mcp", "--bin", "ecad-desktop", "--bin", "ecad-demo"])
        .current_dir(&root))?;
    let bin = release_dir(&root);
    let scratch = std::env::temp_dir().join(format!("ecad-readme-shots-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let demo = scratch.join("demo.ecadproj");
    run(Command::new(bin.join(exe("ecad-demo"))).arg(&demo).arg("--force"))?;
    let token = token_path(PORT)?;
    let _ = std::fs::remove_file(&token);
    let mut window = Command::new(bin.join(exe("ecad-desktop")))
        .args(["--control", &PORT.to_string()])
        .arg(&demo)
        .spawn()
        .map_err(|e| format!("ecad-desktop: {e}"))?;
    let taken = take(&token, &out);
    let _ = window.kill();
    let _ = window.wait();
    let _ = std::fs::remove_dir_all(&scratch);
    let mut taken = taken?;
    run(Command::new(env!("CARGO"))
        .args(["test", "--package", "ecad-app", "--test", "all", SIMULATION, "--", "--ignored", "--nocapture"])
        .env("ECAD_README_PICTURES", &out)
        .current_dir(&root))?;
    taken.push(out.join("simulation.png"));
    for f in taken {
        println!("readme-shots: wrote {}", f.display());
    }
    Ok(())
}

/// Take every picture into `out`; the files written.
fn take(token: &Path, out: &Path) -> Result<Vec<PathBuf>, String> {
    let mut c = Channel::connect(token)?;
    c.call("ecad.hello", json!({"session": SESSION, "name": "readme-shots", "write": false, "client_version": "1"}))?;
    let project = c.execute("project", json!({}))?;
    let page = |title: &str| -> Result<String, String> {
        project["pages"]
            .as_array()
            .and_then(|pages| pages.iter().find(|p| p["title"] == title))
            .and_then(|p| p["page"].as_str())
            .map(str::to_string)
            .ok_or(format!("the demo has no page {title:?}"))
    };
    let (control, panel) = (page(CONTROL)?, page(PANEL)?);
    let mut written = Vec::new();
    let mut save = |name: &str, reply: &Value| -> Result<(), String> {
        let data = reply["pngBase64"].as_str().ok_or(format!("{name}: no picture in the reply"))?;
        let path = out.join(name);
        std::fs::write(&path, base64(data)?).map_err(|e| format!("{}: {e}", path.display()))?;
        written.push(path);
        Ok(())
    };
    // The drawing first: the control page on paper, as it prints.
    c.execute("openpage", json!({"page": control}))?;
    settle();
    save("schematic-page.png", &c.call("ui.render", json!({"width": 2000, "height": 1414, "background": "paper"}))?)?;
    save("main-window.png", &c.call("ui.screenshot", json!({}))?)?;
    c.execute("openpage", json!({"page": panel}))?;
    settle();
    save("panel-layout.png", &c.call("ui.screenshot", json!({}))?)?;
    c.execute("reports", json!({}))?;
    settle();
    save("reports.png", &c.call("ui.screenshot", json!({}))?)?;
    Ok(written)
}

/// Give the window a moment to draw what the last call changed.
fn settle() {
    std::thread::sleep(Duration::from_millis(1500));
}

/// The control channel of the window on [`PORT`]: one JSON request per line, with the token it wrote.
struct Channel {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    token: String,
    id: u64,
    line: u64,
}

impl Channel {
    /// Wait up to a minute for the window to write its token and take connections.
    fn connect(token: &Path) -> Result<Channel, String> {
        let start = Instant::now();
        loop {
            if let (Ok(t), Ok(s)) = (std::fs::read_to_string(token), TcpStream::connect(("127.0.0.1", PORT))) {
                s.set_read_timeout(Some(Duration::from_secs(60))).map_err(|e| e.to_string())?;
                let writer = s.try_clone().map_err(|e| e.to_string())?;
                // The window draws its first frames before it answers.
                std::thread::sleep(Duration::from_secs(3));
                return Ok(Channel { reader: BufReader::new(s), writer, token: t.trim().to_string(), id: 0, line: 0 });
            }
            if start.elapsed() > Duration::from_secs(60) {
                return Err(format!("the window did not open its control channel on port {PORT}"));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// One request; its result, or its error in words.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let request = json!({"id": self.id, "method": method, "params": params, "token": self.token});
        writeln!(self.writer, "{request}").map_err(|e| format!("{method}: {e}"))?;
        let mut reply = String::new();
        self.reader.read_line(&mut reply).map_err(|e| format!("{method}: {e}"))?;
        let v: Value = serde_json::from_str(&reply).map_err(|e| format!("{method}: {e}"))?;
        if v["ok"] == json!(true) { Ok(v["result"].clone()) } else { Err(format!("{method}: {}", v["error"])) }
    }

    /// One ECAD command through the bridge session.
    fn execute(&mut self, command: &str, params: Value) -> Result<Value, String> {
        self.line += 1;
        let line = self.line;
        self.call("ecad.execute", json!({"session": SESSION, "name": "readme-shots", "line": line, "command": command, "params": params}))
    }
}

/// Where the window writes the control token for `port` (`ecad_engine::agent::channel`): ECAD's folder in the
/// per-user local app data folder on Windows, else in the runtime folder or `~/.cache`.
fn token_path(port: u16) -> Result<PathBuf, String> {
    let dir = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("ECAD"))
    } else {
        let cache = || std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"));
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).or_else(cache).map(|d| d.join("ecad"))
    };
    dir.map(|d| d.join("control").join(format!("{port}.token")))
        .ok_or("no folder for the control token (LOCALAPPDATA, XDG_RUNTIME_DIR or HOME)".into())
}

/// The workspace's release binaries folder (`CARGO_TARGET_DIR` when set).
pub(crate) fn release_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from).join("release")
}

pub(crate) fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

/// Standard base64, as the control channel sends pictures.
fn base64(text: &str) -> Result<Vec<u8>, String> {
    let value = |c: u8| -> Result<u32, String> {
        Ok(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(format!("not base64: {:?}", char::from(c))),
        }))
    };
    let bytes: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let data: Vec<u8> = chunk.iter().copied().filter(|c| *c != b'=').collect();
        let mut n = 0u32;
        for (i, c) in data.iter().enumerate() {
            n |= value(*c)? << (18 - 6 * i);
        }
        let take = data.len().saturating_sub(1);
        out.extend(n.to_be_bytes().into_iter().skip(1).take(take));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_reads_padded_and_unpadded_text() {
        assert_eq!(base64("TWFu").unwrap(), b"Man");
        assert_eq!(base64("TWE=").unwrap(), b"Ma");
        assert_eq!(base64("TQ==").unwrap(), b"M");
        assert!(base64("T*==").is_err());
    }
}

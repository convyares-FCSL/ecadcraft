//! Projects made from a checked-in list of commands: the demo (`cargo xtask demo`, from
//! `examples/demo/commands.jsonl`) and each sample (`cargo xtask sample <name>`, from
//! `samples/<name>/commands.jsonl`). A list runs through the same `execute` tool an MCP client uses, so a project is made again
//! from source whenever the model or the file format changes and never goes stale.
//!
//! # Semantics
//! One JSON object per line: `{"command": name, "params": {…}, "as": name?}`. Blank lines and
//! lines starting with `//` are skipped. A string parameter `$name.path` is replaced by a value of
//! an earlier result kept with `"as": name` (`$coil.device`, `$x2.terminals.0.terminal`,
//! `$cont.routes.1.conductor`); `$page1` is the first page's ID. `$file:<path>` is a file, its path from the list's folder: what a
//! `.json` file holds, the text of a `.csv` file, any other file (a picture) in base64. In the demo's list, which is part of the program, `$logo` and
//! `$logo_black` are its two pictures. Any refused command stops the build with its line number and message.
//!
//! Excluded: anything a command cannot do (no direct edits of the model).

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::{EcadMcp, Options};

/// The checked-in command list.
pub const COMMANDS: &str = include_str!("../../../examples/demo/commands.jsonl");

/// The demo's logo, and the one for a print in Black.
const LOGOS: [(&str, &[u8]); 2] =
    [("logo", include_bytes!("../../../examples/demo/logo.png")), ("logo_black", include_bytes!("../../../examples/demo/logo-black.png"))];

/// The author the demo's transactions are recorded as.
pub const AUTHOR: &str = "ecad-demo";

/// The author a sample's transactions are recorded as.
pub const SAMPLE_AUTHOR: &str = "ecad-sample";

/// Run `script` through `mcp`'s `execute` tool, as an MCP client named [`AUTHOR`]. Returns how many
/// commands ran.
///
/// # Errors
/// A malformed line, an unknown `$name`, or a refused command, with its line number.
pub fn run(mcp: &mut EcadMcp, script: &str) -> Result<usize, String> {
    run_lines(mcp, script, AUTHOR, None)
}

/// Run the list in the file `list` as [`run`] does, as [`SAMPLE_AUTHOR`]; its `$file:` paths start in the list's own folder.
///
/// # Errors
/// The list or a file it names cannot be read, and as [`run`].
pub fn run_file(mcp: &mut EcadMcp, list: &Path) -> Result<usize, String> {
    let script = std::fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    run_lines(mcp, &script, SAMPLE_AUTHOR, Some(list.parent().unwrap_or_else(|| Path::new(""))))
}

/// Write a new project at `path`, filled by `fill`, which answers how many commands it ran. A file that is there is replaced only with
/// `force`. Answers the path written and that number.
///
/// # Errors
/// The path does not read, the file is there without `force`, it cannot be written, or `fill` failed.
pub fn write(path: &str, force: bool, author: &str, fill: impl FnOnce(&mut EcadMcp) -> Result<usize, String>) -> Result<(String, usize), String> {
    let path = ecad_file::binding::normalize_with(path, ecad_engine::home().as_deref()).map_err(|e| e.to_string())?;
    if Path::new(&path).exists() {
        if !force {
            return Err(format!("{path} exists; give --force to replace it (nothing was written)"));
        }
        std::fs::remove_file(&path).map_err(|e| format!("{path}: {e}"))?;
    }
    if let Some(dir) = Path::new(&path).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut mcp = EcadMcp::create(&path, Options { write: true, agent: Some(author.into()), ..Options::default() })?;
    let ran = fill(&mut mcp)?;
    let saved = mcp
        .handle(json!({"jsonrpc": "2.0", "id": 9999, "method": "tools/call", "params": {"name": "save", "arguments": {}}}))
        .ok_or("no answer to save")?;
    if saved["result"]["isError"] == json!(true) || saved.get("error").is_some() {
        return Err(format!("not saved: {saved}"));
    }
    Ok((path, ran))
}

/// Run the lines of `script` as `author`; `beside` is the folder its `$file:` paths start in.
fn run_lines(mcp: &mut EcadMcp, script: &str, author: &str, beside: Option<&Path>) -> Result<usize, String> {
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": author, "version": "1"}}});
    mcp.handle(init).ok_or("the server did not answer initialize")?;
    mcp.handle(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let page1 = mcp
        .with_session(|s, p| p.read(s, |p, _| p.ledger.document().page_order().first().map(|x| x.hex())))?
        .map_err(|e| e.to_string())?
        .ok_or("the project has no page")?;
    let mut vars: Map<String, Value> = Map::new();
    vars.insert("page1".into(), Value::String(page1));
    vars.extend(LOGOS.map(|(name, file)| (name.to_string(), Value::String(ecad_engine::export::printbook::base64(file)))));
    let mut ran = 0;
    for (n, line) in script.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let at = |e: String| format!("line {}: {e}", n + 1);
        let step: Value = serde_json::from_str(line).map_err(|e| at(e.to_string()))?;
        let command = step.get("command").and_then(Value::as_str).ok_or_else(|| at("no `command`".into()))?;
        let params = substitute(step.get("params").cloned().unwrap_or(json!({})), &vars, beside).map_err(at)?;
        let reply = mcp
            .handle(json!({"jsonrpc": "2.0", "id": n + 1, "method": "tools/call",
                "params": {"name": "execute", "arguments": {"command": command, "params": params}}}))
            .ok_or_else(|| at("no answer".into()))?;
        let result = &reply["result"];
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        if reply.get("error").is_some() || result["isError"] == json!(true) {
            return Err(at(format!("{command}: {}", if text.is_empty() { reply.to_string() } else { text.into() })));
        }
        if let Some(name) = step.get("as").and_then(Value::as_str) {
            let v: Value = serde_json::from_str(text).map_err(|e| at(format!("{command}'s result: {e}")))?;
            vars.insert(name.to_string(), v);
        }
        ran += 1;
    }
    Ok(ran)
}

/// Replace every `$name.path` string in `v` from `vars`, and every `$file:` one by what is in that file under `beside`.
fn substitute(v: Value, vars: &Map<String, Value>, beside: Option<&Path>) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) if s.starts_with("$file:") => file(s.trim_start_matches("$file:"), beside)?,
        Value::String(s) if s.starts_with('$') => lookup(&s, vars)?,
        Value::Array(a) => Value::Array(a.into_iter().map(|x| substitute(x, vars, beside)).collect::<Result<_, _>>()?),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| Ok((k, substitute(x, vars, beside)?))).collect::<Result<_, String>>()?),
        other => other,
    })
}

/// What the file `name` in the folder `beside` holds: a `.json` file's value, a `.csv` file's text, any other file in base64.
fn file(name: &str, beside: Option<&Path>) -> Result<Value, String> {
    let path = beside.ok_or("a list that is part of the program reads no files")?.join(name);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    match path.extension().and_then(|e| e.to_str()) {
        Some("json") => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display())),
        Some("csv") => String::from_utf8(bytes).map(Value::String).map_err(|e| format!("{}: {e}", path.display())),
        _ => Ok(Value::String(ecad_engine::export::printbook::base64(&bytes))),
    }
}

fn lookup(s: &str, vars: &Map<String, Value>) -> Result<Value, String> {
    let mut parts = s.trim_start_matches('$').split('.');
    let name = parts.next().unwrap_or_default();
    let mut v = vars.get(name).ok_or_else(|| format!("unknown {s}: no earlier result named {name}"))?;
    if name == "page1" {
        return Ok(v.clone());
    }
    for p in parts {
        v = match p.parse::<usize>() {
            Ok(i) => v.get(i),
            Err(_) => v.get(p),
        }
        .ok_or_else(|| format!("{s}: no `{p}` in that result"))?;
    }
    Ok(v.clone())
}

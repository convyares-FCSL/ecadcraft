//! Scripts (`--script`): a list of ECAD commands from a file or from stdin, run without an MCP client.
//!
//! One command a line, in the words of the command line in the app: its name, then its values as one JSON object
//! (`newpage {"title": "Pumps"}`; no values: the name alone). Empty lines and lines starting with `#` are skipped. Each command
//! is one `execute` call of the same server, so the gate, its refusals, the file's lock and the rule that one at a time has
//! control are the ones an agent meets.
//!
//! Each command answers one line of JSON ([`Answer`]). A script stops at its first refusal unless told to go on; [`Done`] and
//! the exit code say which it was.
//!
//! Excluded: answers typed one after another (`wire 0,0 60,0`), which only a window can ask for, and using one command's reply
//! in a later line: the program that writes the script reads the answers and does that.

use std::io::{BufRead, Write};

use ecad_engine::agent::{ErrorKind, MAX_REQUEST_BYTES, Refused, tools};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::EcadMcp;

/// The name a script's changes are recorded under, unless `--agent` gives another.
pub const AUTHOR: &str = "script";

/// The exit code when a command was refused.
pub const REFUSED: u8 = 3;

/// The answer to one line of a script.
#[derive(Debug, Serialize)]
struct Answer<'a> {
    /// The line of the script, from 1.
    line: usize,
    /// The command as written; empty when the line could not be read.
    command: &'a str,
    /// Whether the command ran.
    ok: bool,
    /// Its reply.
    #[serde(skip_serializing_if = "Option::is_none")]
    reply: Option<Value>,
    /// Why it was refused: the sentence, its kind, and what the kind holds.
    #[serde(flatten)]
    refused: Option<Value>,
    /// Said when the change could not be written to the disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    not_saved: Option<String>,
}

/// How a script ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Done {
    /// The commands that ran.
    pub ran: usize,
    /// The lines that were refused.
    pub refused: usize,
    /// The line it stopped at, when a refusal ended it.
    pub stopped_at: Option<usize>,
}

/// A line's command and its values.
fn parse(line: &str) -> Result<(&str, Value), Refused> {
    let (name, values) = line.split_once(char::is_whitespace).map_or((line, ""), |(n, v)| (n, v.trim()));
    if values.is_empty() {
        return Ok((name, Value::Object(Map::new())));
    }
    if !values.starts_with('{') {
        let said = format!("the values of `{name}` are given as one JSON object on the same line: {name} {{\"value\": 1}}");
        return Err(Refused::new(ErrorKind::NeedsValue, said));
    }
    serde_json::from_str(values)
        .map(|v| (name, v))
        .map_err(|e| Refused::new(ErrorKind::NeedsValue, format!("the values of `{name}` do not read as JSON: {e}")))
}

impl EcadMcp {
    /// Run the script read from `input` and write one line of JSON per command to `output`. Stops at the first refusal
    /// unless `keep_going`. At the end the project's file has every change that could be written, and control is given up.
    ///
    /// # Errors
    /// Reading `input` or writing `output` failed, or the project's file could not take the changes.
    pub fn run_script(&mut self, input: impl BufRead + Send + 'static, mut output: impl Write, keep_going: bool) -> std::io::Result<Done> {
        let ran = self.script_lines(input, &mut output, keep_going);
        // Also after a failure to read or write: what ran is kept.
        let left = self.leave().map_err(std::io::Error::other);
        let done = ran?;
        left.map(|()| done)
    }

    fn script_lines(&mut self, input: impl BufRead + Send + 'static, output: &mut impl Write, keep_going: bool) -> std::io::Result<Done> {
        let lines = crate::read_ahead(input)?;
        let mut done = Done::default();
        let mut line = 0;
        while let Some((bytes, over)) = self.next_line(&lines)? {
            line += 1;
            // A byte order mark, as some editors write one.
            let text = std::str::from_utf8(&bytes).map(|t| t.trim_start_matches('\u{feff}').trim());
            let parsed = match text {
                _ if over => Err(Refused::new(ErrorKind::NeedsValue, format!("the line is over {MAX_REQUEST_BYTES} bytes"))),
                Err(_) => Err(Refused::new(ErrorKind::NeedsValue, "the line is not UTF-8")),
                Ok(t) if t.is_empty() || t.starts_with('#') => continue,
                Ok(t) => parse(t),
            };
            let command = text.ok().and_then(|t| t.split_whitespace().next()).unwrap_or_default();
            let answer = match parsed {
                Ok((name, params)) => self.script_command(line, name, params),
                Err(e) => Answer { line, command, ok: false, reply: None, refused: Some(e.json()), not_saved: None },
            };
            let ok = answer.ok;
            serde_json::to_writer(&mut *output, &answer)?;
            output.write_all(b"\n")?;
            output.flush()?;
            if ok {
                done.ran += 1;
                continue;
            }
            done.refused += 1;
            if !keep_going {
                done.stopped_at = Some(line);
                break;
            }
        }
        Ok(done)
    }

    /// One command, as one call of `execute`.
    fn script_command<'a>(&mut self, line: usize, name: &'a str, params: Value) -> Answer<'a> {
        let id = ecad_canvas::session::resolve_alias(name);
        let call = json!({"jsonrpc": "2.0", "id": line, "method": "tools/call",
            "params": {"name": "execute", "arguments": {"command": id, "params": params}}});
        let said = self.handle(call).unwrap_or_default();
        let texts: Vec<&str> =
            said.pointer("/result/content").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
        let first = texts.first().copied().unwrap_or_default();
        let refused = if said.pointer("/result/isError") == Some(&json!(true)) {
            Some(said.pointer("/result/structuredContent").cloned().unwrap_or_else(|| Refused::new(ErrorKind::Failed, first).json()))
        } else {
            // Arguments that do not fit the tool are a protocol error.
            said.pointer("/error/message").and_then(Value::as_str).map(|m| Refused::new(ErrorKind::NeedsValue, m).json())
        };
        let ok = refused.is_none() && !texts.is_empty();
        let refused = refused.or_else(|| (!ok).then(|| Refused::new(ErrorKind::Failed, "the command gave no answer").json()));
        Answer {
            line,
            command: name,
            ok,
            reply: ok.then(|| serde_json::from_str(first).unwrap_or_else(|_| Value::String(first.into()))),
            refused,
            not_saved: texts.iter().skip(1).find(|t| t.starts_with(tools::NOT_SAVED)).map(|t| (*t).to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_a_name_and_one_object() {
        assert_eq!(parse("checks").ok(), Some(("checks", json!({}))));
        assert_eq!(parse("newpage  {\"title\": \"A b\"}").ok(), Some(("newpage", json!({"title": "A b"}))));
        assert!(parse("wire 0,0 60,0").is_err_and(|e| e.error.contains("one JSON object")));
        assert!(parse("wire {\"points\": ").is_err_and(|e| e.error.contains("do not read as JSON")));
    }
}

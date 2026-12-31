//! `printbook` with a `path`: the PDF goes to a file under the folder the agent may write to.
//!
//! The gate refuses every parameter that names a file, headless and in the window, so the command runs without its `path` and answers
//! the PDF as data, which this server then writes under its own write root ([`ecad_canvas::file_access`]). It is the same folder
//! whichever way the project is open.
//!
//! Excluded: reports, DXF and every other file, which stay data in the reply.

use ecad_canvas::file_access;
use ecad_engine::agent::folders::{self, Folders};
use ecad_engine::agent::{ErrorKind, Refused, policy};
use ecad_engine::reports::commands::PrintbookReply;
use serde_json::{Value, json};

use crate::State;

/// The command that may name a file.
const PRINTBOOK: &str = "printbook";

/// The file a `printbook` call names, and whether it may be written over.
pub(crate) struct File {
    path: Value,
    replace: Value,
}

/// The file `command` with `params` is to write: only `printbook`'s, and never of a dry run, which the gate answers.
pub(crate) fn asked(command: &Value, params: &Value, dry_run: &Value) -> Option<File> {
    let id = ecad_canvas::find_command(command.as_str()?)?.id;
    let path = params.get("path").filter(|p| !p.is_null())?;
    (id == PRINTBOOK && dry_run != &json!(true)).then(|| File { path: path.clone(), replace: params["replace"].clone() })
}

fn needs(said: &str) -> Refused {
    Refused::new(ErrorKind::NeedsValue, said.to_string())
}

impl State {
    /// Print as `params` say, into `file`.
    pub(crate) fn print_to(&mut self, file: File, mut params: Value) -> Result<Value, Refused> {
        let path = file.path.as_str().filter(|p| !p.trim().is_empty()).ok_or_else(|| needs("`path` is the PDF file to write, as text."))?;
        let replace = match &file.replace {
            Value::Null => false,
            r => r.as_bool().ok_or_else(|| needs("`replace` is true or false."))?,
        };
        // The ending keeps `replace` from writing a PDF over the project, or over anything else that is not one.
        if !std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            return Err(needs(&format!("`path` ends in .pdf; {path} does not. Nothing was written.")));
        }
        // The window's own setting counts too, as it is now: the person may have changed it since the last hello. A project that
        // opened read-only prints: the PDF is another file.
        let bridged = self.bridged()?;
        if let Some(l) = self.link.as_mut().filter(|_| bridged) {
            l.say_hello(&self.agent, self.write)?;
        }
        if !self.write || (bridged && !self.writes()) {
            return Err(Refused::new(ErrorKind::ReadOnly, policy::Refusal::WritesOff.to_string()));
        }
        // The folders this server was started with, and those the person set: a file lies in both.
        let (roots, set) = (self.roots.clone(), self.folders());
        let set: Vec<&Folders> = set.iter().collect();
        // Known before the book is drawn; checked again, with the names of any further files, when it is written.
        folders::confined(&set, roots.as_ref(), || file_access::check_write(path))
            .map_err(|e| Refused::new(ErrorKind::NotAllowed, format!("Refused: {e}. Nothing was written.")))?;
        if let Some(p) = params.as_object_mut() {
            p.remove("path");
            p.remove("replace");
        }
        let mut answer = self.call("engine.execute", json!({"command": PRINTBOOK, "params": params}))?;
        let unread = |e: serde_json::Error| Refused::new(ErrorKind::Failed, format!("The PDF could not be read back ({e}). Nothing was written."));
        let mut done: PrintbookReply = serde_json::from_value(answer.clone()).map_err(unread)?;
        folders::confined(&set, roots.as_ref(), || done.write_to(path, replace)).map_err(Refused::from)?;
        answer["files"] = json!(done.files);
        answer["message"] = json!(done.message);
        Ok(answer)
    }
}

//! What agents did lately on this computer: a short list in the settings folder, for the person to look back at.
//!
//! # Semantics
//! - `agent-lately.json`, format `ecad-agent-lately/1`: one row for each time an agent worked on a project, the newest first, at most
//!   [`KEPT`]. A row holds the agent's name, the project's name, how many changes it made and when.
//! - Nothing of what was drawn is in it, no path, no session and no token.
//! - The window and `ecad-mcp` both write it. Two writing at the same moment may lose one row: it is a reminder, and the project's own
//!   History is the record.
//! - A file that cannot be used reads as an empty list, and the next row starts it anew.
//! - Agents have no command that reads or changes it.

use serde::{Deserialize, Serialize};

use crate::ProjectError;
use crate::cables::views::Settings;

/// The list's name in the settings folder.
pub const FILE_NAME: &str = "agent-lately.json";
const FORMAT: &str = "ecad-agent-lately/1";
/// Rows kept.
pub const KEPT: usize = 20;
/// Longest name of a project kept, in characters.
const MAX_NAME: usize = 80;
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// One time an agent worked on a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visit {
    pub agent: String,
    /// The project's name, empty when none was open.
    pub project: String,
    /// The changes it made; none: it only read.
    pub changes: usize,
    /// When it connected and when it last called, ms since the epoch.
    pub began_ms: u64,
    pub last_ms: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    visits: Vec<Visit>,
}

/// The list in `settings`, the newest first.
#[must_use]
pub fn load(settings: &Settings) -> Vec<Visit> {
    let text = settings.read_text(FILE_NAME, MAX_FILE_BYTES).ok().flatten().unwrap_or_default();
    let mut visits = serde_json::from_str::<File>(&text).ok().filter(|f| f.format == FORMAT).map(|f| f.visits).unwrap_or_default();
    visits.truncate(KEPT);
    visits
}

/// Put `visit` at the top of the list in `settings`, in place of what was kept of the same one.
///
/// # Errors
/// There is no settings folder, or it cannot be written; in words.
pub fn note(settings: &Settings, visit: Visit) -> Result<(), ProjectError> {
    let project = ecad_model::naming::text::strip_hidden(&visit.project).chars().take(MAX_NAME).collect();
    let visit = Visit { agent: super::agent_name(&visit.agent), project, ..visit };
    let mut visits = load(settings);
    visits.retain(|v| (v.began_ms, &v.agent, &v.project) != (visit.began_ms, &visit.agent, &visit.project));
    visits.push(visit);
    visits.sort_by_key(|v| std::cmp::Reverse(v.last_ms));
    visits.truncate(KEPT);
    let text = serde_json::to_string_pretty(&File { format: FORMAT.into(), visits }).map_err(|e| ProjectError::refused(e.to_string()))?;
    settings.write_text(FILE_NAME, &format!("{text}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(agent: &str, project: &str, changes: usize, at: u64) -> Visit {
        Visit { agent: agent.into(), project: project.into(), changes, began_ms: at, last_ms: at }
    }

    #[test]
    fn the_list_is_short_and_one_visit_has_one_row() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Settings::at(tmp.path());
        assert!(load(&s).is_empty());
        for at in 0..30 {
            note(&s, visit("claude-code", "Pump", 0, at)).unwrap();
        }
        note(&s, Visit { changes: 3, last_ms: 99, ..visit("claude-code", "Pump", 0, 20) }).unwrap();
        let list = load(&s);
        assert_eq!(list.len(), KEPT);
        assert_eq!((list[0].changes, list[0].began_ms, list[1].began_ms), (3, 20, 29));
        assert_eq!(list.iter().filter(|v| v.began_ms == 20).count(), 1);
        note(&s, visit("a\u{202e}b", &"x".repeat(500), 0, 100)).unwrap();
        assert_eq!((load(&s)[0].agent.as_str(), load(&s)[0].project.len()), ("ab", MAX_NAME));
        std::fs::write(tmp.path().join(FILE_NAME), "{").unwrap();
        assert!(load(&s).is_empty());
        note(&s, visit("claude-code", "Pump", 0, 1)).unwrap();
        assert_eq!(load(&s).len(), 1);
        assert!(note(&Settings::none(), visit("a", "b", 0, 1)).is_err());
    }
}

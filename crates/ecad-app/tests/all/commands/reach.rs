//! Reach: every window action, in the action table and on the ribbon, is one an agent can do too, says why
//! only the window does it, or is a listed gap. Inside cards, panels, Settings pages and dialogs, every command
//! the window runs is one an agent can run too, with the same parameters, and nothing else changes the project.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ecad_app::commands::actions::{self, ACTIONS};
use ecad_app::commands::reach::{self, CONFIGURE, GAPS, Reach, WINDOW_COMMANDS, WINDOW_ONLY, WINDOW_PARAMS};
use ecad_app::commands::ribbon;

/// Whether agents are offered command `c`.
fn offered(c: &str) -> bool {
    ecad_engine::agent::policy::offered(c).is_some()
}

/// Why a reach fails, or `None` when an agent is offered its command, the window says why it alone does it,
/// or it is a listed gap.
fn fault(r: Reach) -> Option<String> {
    match r {
        Reach::Command("") => Some("names no command and is not in WINDOW_ONLY or GAPS".into()),
        Reach::Command(c) => (!offered(c)).then(|| format!("`{c}` is not offered to agents")),
        Reach::Window(why) | Reach::Gap(why) => why.trim().is_empty().then(|| "listed with no reason".into()),
    }
}

/// Every action and every ribbon button reaches a command an agent may run, or is listed with its reason. A new
/// action whose command agents cannot run fails here until it names one, or WINDOW_ONLY or GAPS says why.
#[test]
fn every_window_action_reaches_an_agent_command_or_says_why_not() {
    ecad_engine::install();
    let mut faults: Vec<String> = Vec::new();
    for a in ACTIONS {
        if let Some(f) = fault(reach::of_action(a)) {
            faults.push(format!("action {}: {f}", a.id));
        }
    }
    for b in ribbon::all().flat_map(|g| g.buttons) {
        for r in reach::of_run(b.run) {
            if let Some(f) = fault(r) {
                faults.push(format!("ribbon {}: {f}", b.label));
            }
        }
    }
    faults.sort();
    faults.dedup();
    assert!(faults.is_empty(), "{} unreached:\n{}", faults.len(), faults.join("\n"));
}

/// A WINDOW_ONLY or GAPS row names an action whose command agents still cannot run: once a command reaches
/// it, the row is stale and fails.
#[test]
fn listed_actions_are_still_out_of_reach() {
    ecad_engine::install();
    for (id, _) in WINDOW_ONLY.iter().chain(GAPS) {
        let a = actions::find(id).unwrap_or_else(|| panic!("`{id}` is listed but is no action"));
        assert!(!offered(a.command), "`{id}` is listed but agents run `{}`: drop its row", a.command);
    }
}

/// `ecad-app`'s sources, as (path under `src/` with `/` separators, code with comment lines dropped).
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&src, &mut files);
    files.sort();
    files
        .into_iter()
        .map(|f| {
            let name = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            let text = std::fs::read_to_string(&f).unwrap();
            let code: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            (name, code.join("\n"))
        })
        .collect()
}

/// The text of `s` up to its first `"` (a string literal's body, with no escapes in a command id).
fn quoted(s: &str) -> &str {
    s.split('"').next().unwrap_or("")
}

/// The top-level keys of the `json!({…})` that `s` starts with (after spaces), or none.
fn json_keys(s: &str) -> Vec<String> {
    let Some(body) = s.trim_start().strip_prefix("json!({").or_else(|| s.trim_start().strip_prefix("serde_json::json!({")) else {
        return Vec::new();
    };
    let (mut depth, mut keys, mut chars) = (0usize, Vec::new(), body.char_indices().peekable());
    let mut expect_key = true;
    while let Some((i, c)) = chars.next() {
        match c {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' if depth == 0 => break,
            '}' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => expect_key = true,
            '"' => {
                let lit = quoted(&body[i + 1..]);
                let after = body[i + 1 + lit.len() + 1..].trim_start();
                if depth == 0 && expect_key && after.starts_with(':') {
                    keys.push(lit.to_string());
                }
                expect_key = false;
                for _ in 0..=lit.len() {
                    chars.next();
                }
            }
            c if !c.is_whitespace() => expect_key = false,
            _ => {}
        }
    }
    keys
}

/// A command id: lower-case letters, digits and dots, starting with a letter.
fn is_id(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.')
}

/// Whether `rest`, after a command line's first word, is its JSON parameters as a format string writes them:
/// `{}`, `{name}` or an escaped `{{…`.
fn is_params(rest: &str) -> bool {
    rest.starts_with("{{")
        || rest.strip_prefix('{').and_then(|r| r.strip_suffix('}')).is_some_and(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// The commands `code` runs, each with the parameter keys its JSON form names where the call writes them out.
///
/// It reads the forms the window uses: a command's id given to `run_value`, `run_click`, `run`, `execute`,
/// `start`, a toggle's `Cad` or a card's `Some(("id", json!(…)))`; a command line's first word (`run_line`, or a
/// literal `"id {}"`, `"id {params}"`, `"id {{…"`); a typed request (`run_typed::<T>`, `call::<T>`, `click::<T>`, `T::ID`),
/// whose id is `T`'s name in lower case.
fn commands_in(code: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for marker in ["run_value(\"", "run_click(\"", ".run(\"", "execute(\"", ".start(\"", "Cad(\"", "Some((\""] {
        for (i, _) in code.match_indices(marker) {
            let rest = &code[i + marker.len()..];
            let id = quoted(rest);
            let after = rest[id.len() + 1..].trim_start().strip_prefix(',').unwrap_or("");
            // A pattern `Some(("type", m))` is no command: only a card's (id, json) pair is.
            if marker == "Some((\"" && !after.trim_start().starts_with("json!(") {
                continue;
            }
            if is_id(id) {
                out.push((id.to_string(), json_keys(after)));
            }
        }
    }
    for marker in ["run_line(\"", "run_line_refusal(\"", "\""] {
        for (i, _) in code.match_indices(marker) {
            let lit = quoted(&code[i + marker.len()..]);
            let Some((word, rest)) = lit.split_once(' ') else { continue };
            let line = marker.starts_with("run_line") || is_params(rest);
            if line && is_id(word) {
                out.push((word.to_string(), Vec::new()));
            }
        }
    }
    for marker in ["run_typed::<", "run_typed_refusal::<", "call::<", "click::<"] {
        for (i, _) in code.match_indices(marker) {
            let path = code[i + marker.len()..].split('>').next().unwrap_or("");
            let name = path.rsplit("::").next().unwrap_or("");
            if name.len() > 1 {
                out.push((name.to_ascii_lowercase(), Vec::new()));
            }
        }
    }
    for (i, _) in code.match_indices("::ID") {
        let name: String =
            code[..i].chars().rev().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
        if name.len() > 1 && name.starts_with(|c: char| c.is_ascii_uppercase()) && name != "Self" {
            out.push((name.to_ascii_lowercase(), Vec::new()));
        }
    }
    out
}

/// Every command a card, a panel, a Settings page or a dialog runs is offered to agents, with every parameter
/// the window gives it, or WINDOW_COMMANDS / WINDOW_PARAMS says why not. A new button whose command or
/// parameter an agent cannot use fails here until it can, or a row says why.
#[test]
fn every_command_the_window_runs_is_one_an_agent_runs_or_says_why_not() {
    ecad_engine::install();
    let mut used: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut found: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (file, code) in sources() {
        for (id, keys) in commands_in(&code) {
            used.entry(id.clone()).or_default().insert(file.clone());
            for k in keys {
                found.entry((id.clone(), k)).or_default().insert(file.clone());
            }
        }
    }
    let mut faults: Vec<String> = Vec::new();
    for (id, files) in &used {
        let listed = WINDOW_COMMANDS.iter().any(|(c, _)| c == id);
        if !offered(id) && !listed {
            faults.push(format!("command `{id}` is not offered to agents ({})", files.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
    }
    for ((id, key), files) in &found {
        let refused = offered(id) && agent_refuses(id, key);
        if refused && !WINDOW_PARAMS.iter().any(|(c, k, _)| c == id && k == key) {
            faults.push(format!("`{id}` `{key}` is refused to agents ({})", files.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
    }
    for (id, why) in WINDOW_COMMANDS {
        if why.trim().is_empty() {
            faults.push(format!("WINDOW_COMMANDS `{id}` gives no reason"));
        } else if !used.contains_key(*id) {
            faults.push(format!("WINDOW_COMMANDS `{id}`: the window no longer runs it: drop its row"));
        } else if offered(id) {
            faults.push(format!("WINDOW_COMMANDS `{id}`: agents run it now: drop its row"));
        }
    }
    for (id, key, why) in WINDOW_PARAMS {
        if why.trim().is_empty() {
            faults.push(format!("WINDOW_PARAMS `{id}` `{key}` gives no reason"));
        } else if !found.contains_key(&((*id).to_string(), (*key).to_string())) {
            faults.push(format!("WINDOW_PARAMS `{id}` `{key}`: the window no longer gives it: drop its row"));
        } else if !agent_refuses(id, key) {
            faults.push(format!("WINDOW_PARAMS `{id}` `{key}`: agents may give it now: drop its row"));
        }
    }
    assert!(faults.is_empty(), "{} unreached:\n{}", faults.len(), faults.join("\n"));
}

/// Only the files CONFIGURE lists change the open project's state outside a command, and each listed file
/// still does. A card that wrote the design through `configure` would be a change no agent can make.
#[test]
fn only_listed_files_change_the_project_outside_a_command() {
    let calling: BTreeSet<String> = sources().into_iter().filter(|(_, code)| code.contains(".configure(")).map(|(f, _)| f).collect();
    let listed: BTreeSet<String> = CONFIGURE.iter().map(|(f, _)| (*f).to_string()).collect();
    let mut faults: Vec<String> = calling.difference(&listed).map(|f| format!("{f} calls configure and is not in CONFIGURE")).collect();
    faults.extend(listed.difference(&calling).map(|f| format!("CONFIGURE lists {f}, which no longer calls configure: drop its row")));
    faults.extend(CONFIGURE.iter().filter(|(_, why)| why.trim().is_empty()).map(|(f, _)| format!("CONFIGURE {f} gives no reason")));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Whether an agent with writes on is refused command `id` given parameter `key`.
fn agent_refuses(id: &str, key: &str) -> bool {
    let mut one = serde_json::Map::new();
    one.insert(key.to_string(), serde_json::Value::String("x".into()));
    ecad_engine::agent::policy::check(id, &serde_json::Value::Object(one), true, None).is_err()
}

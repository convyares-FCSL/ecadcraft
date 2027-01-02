//! Helpers shared by this crate's tests: an in-memory MCP client with writes on, and the
//! "one transaction, by the agent" check that nearly every command test makes.
//!
//! [`Client`] and [`AGENT`] stay in `mcp_contracts` (re-exported here), where the other tests import them.

#![allow(dead_code)]

use ecad_mcp::{EcadMcp, Options, demo};
use ecad_model::{Author, Transaction};

pub(crate) use crate::mcp_contracts::{AGENT, Client};

/// A client on a fresh in-memory project made with `seed`, writes on.
pub(crate) fn writer(seed: u64) -> Client {
    Client::new(EcadMcp::in_memory("mcp", seed, Options { write: true, ..Options::default() }).unwrap())
}

/// The demo project, open with writes on from a file of its own, and the folder that holds it: keep both, the folder first,
/// so that the project is closed before its folder goes.
pub(crate) fn on_the_demo() -> (tempfile::TempDir, EcadMcp) {
    let folder = tempfile::Builder::new().prefix("ecad-mcp-demo-").tempdir().unwrap();
    let path = folder.path().join("demo.ecadproj");
    std::fs::write(&path, demo_bytes()).unwrap();
    let (mcp, _) = EcadMcp::open(&path.to_string_lossy(), Options { write: true, ..Options::default() }).unwrap();
    (folder, mcp)
}

/// The demo's file, built once: building it is most of what a test on it costs. The tests of one process share it in
/// memory; those that run in a process each (nextest) share it on disk, under the name of this very test program, so
/// that a program built anew never reads an old one. The first to come builds it while the others wait.
fn demo_bytes() -> &'static [u8] {
    static DEMO: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    DEMO.get_or_init(|| {
        let program = std::env::current_exe().and_then(|p| p.metadata()).unwrap();
        let built = program.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let kept = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
        let shared = kept.join(format!("mcp-demo-{built}-{}.ecadproj", program.len()));
        // Let go when it is dropped, also by a process that ends early.
        let one = std::fs::File::create(kept.join("mcp-demo.lock")).unwrap();
        one.lock().unwrap();
        if let Ok(bytes) = std::fs::read(&shared) {
            return bytes;
        }
        let tmp = tempfile::Builder::new().prefix("mcp-demo-built-").tempdir_in(kept).unwrap();
        let path = tmp.path().join("demo.ecadproj");
        // The same ids each time it is built: rows that tie are listed by id.
        let mut mcp = EcadMcp::in_memory("demo", 0xDE30, Options { write: true, ..Options::default() }).unwrap();
        demo::run(&mut mcp, demo::COMMANDS).unwrap_or_else(|e| panic!("{e}"));
        let save_as = serde_json::json!({"path": path.to_string_lossy()});
        mcp.with_session(|s, _| s.execute("saveas", &save_as).map(drop)).unwrap().unwrap();
        drop(mcp);
        let bytes = std::fs::read(&path).unwrap();
        // Moved into place whole: a build that is stopped leaves nothing half written under that name.
        std::fs::rename(&path, &shared).unwrap();
        bytes
    })
}

/// Exactly one transaction since the log had `before` entries, and it is by the agent. `what` names
/// the step in the failure message. Returns the transaction.
pub(crate) fn assert_one_by_agent(c: &mut Client, before: usize, what: &str) -> Transaction {
    let log = c.log();
    assert_eq!(log.len(), before + 1, "{what}: one transaction");
    let last = log.last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()), "{what}: {}", last.label);
    last
}

/// [`assert_one_by_agent`], and the command's words in its label are `label`; what it touched may follow them.
pub(crate) fn assert_one_labelled(c: &mut Client, before: usize, label: &str) {
    let t = assert_one_by_agent(c, before, label);
    assert_eq!(ecad_electrical::commands::step_words::words_of(&t.label), label);
}

/// A loopback port nothing listens on now, for a test's window or server to bind.
///
/// Ports come from 20000–31999, below the ranges Windows (49152–65535) and Linux (32768–60999)
/// give to outgoing connections and to binds on port 0, so another test's connection cannot take
/// the port between this check and the bind. A port is handed out once per test process, and the
/// first one is spread by process id, so test processes run side by side start apart.
pub(crate) fn free_port() -> u16 {
    use std::sync::atomic::{AtomicU32, Ordering};
    const LO: u32 = 20_000;
    const SPAN: u32 = 12_000;
    static NEXT: AtomicU32 = AtomicU32::new(u32::MAX);
    let first = std::process::id().wrapping_mul(613) % SPAN;
    let _ = NEXT.compare_exchange(u32::MAX, first, Ordering::Relaxed, Ordering::Relaxed);
    for _ in 0..SPAN {
        let port = u16::try_from(LO + NEXT.fetch_add(1, Ordering::Relaxed) % SPAN).unwrap();
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
    panic!("no free loopback port in 20000–31999");
}

/// `describe_command` (writes off) for each of `ids`: its parameters text, its params schema and its
/// reply schema.
pub(crate) fn assert_described(ids: &[&str]) {
    let mut c = crate::mcp_contracts::reader();
    for id in ids {
        let d = c.ok("describe_command", serde_json::json!({"id": id}));
        assert_eq!(d["id"], serde_json::json!(id));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
        assert!(!d["help"].as_str().unwrap_or_default().is_empty(), "{id}: {d}");
    }
}

/// `v` (a reply through `execute`) read as reply type `R`, which writes back exactly `v`: what an
/// agent gets is what the type says. The transactions and new Checks rows the agent gate adds to a write's reply
/// (`ecadTransactions`, `new_checks`, `checks_pending`) are the gate's, not the command's, so they are left out first.
pub(crate) fn as_reply<R: serde::Serialize + serde::de::DeserializeOwned>(mut v: serde_json::Value) -> R {
    if let Some(o) = v.as_object_mut() {
        o.remove("ecadTransactions");
        o.remove("new_checks");
        o.remove("checks_pending");
    }
    let r: R = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"));
    assert_eq!(serde_json::to_value(&r).unwrap(), v);
    r
}

/// The filter for the control whose stable id (AccessKit's author id) is `id`: the window's tests find a control by
/// it, while its accessible name is the translated words a screen reader says.
pub(crate) fn by_id<'a>(id: &str) -> egui_kittest::kittest::By<'a> {
    let id = id.to_string();
    egui_kittest::kittest::By::new().predicate(move |n| n.author_id() == Some(id.as_str()))
}

/// A strip's typed data as the short text the strip tests compare, by the name they give it: `acc.start`, `acc.end`,
/// `acc.after.<label>` (the gap's items), `acc.on.<label>` (`marker`), `jumper_bar.<n>` (its positions),
/// `block_label.<position>.<level>`, `jumper.bar` and `marker.per_card` (the sizes), `<item>.manufacturer_part_no` (an
/// accessory's part), `offer`.
pub(crate) fn strip_text(s: &ecad_model::objects::devices::TerminalStrip, key: &str) -> Option<String> {
    use ecad_electrical::terminal_strips::accessories::Spot;
    let labels: Vec<String> = s.blocks().map(|(_, b)| b.label.to_string()).collect();
    let at = |spot: Spot| Some(spot.items(s, &labels).iter().map(|a| a.to_string()).collect::<Vec<_>>().join(",")).filter(|t| !t.is_empty());
    match key {
        "acc.start" => return at(Spot::Start),
        "acc.end" => return at(Spot::End),
        "jumper.bar" => return s.bar_length.map(|n| n.to_string()),
        "marker.per_card" => return s.marker_card.map(|n| n.to_string()),
        "offer" => return ecad_electrical::terminal_strips::Offer::of_entries(&ecad_model::Document::default(), &s.offer).map(|o| o.text()),
        _ => {}
    }
    if let Some(l) = key.strip_prefix("acc.after.") {
        return at(Spot::After(l.to_string()));
    }
    if let Some(l) = key.strip_prefix("acc.on.") {
        return at(Spot::On(l.to_string()));
    }
    if let Some(rest) = key.strip_prefix("jumper_bar.") {
        let (n, part) = rest.split_once('.').map_or((rest, false), |(n, f)| (n, f == "manufacturer_part_no"));
        let j = s.jumper_bars.get(&n.parse::<u32>().ok()?)?;
        return if part { j.part.as_ref().and_then(|p| p.manufacturer_part_no()).map(str::to_string) } else { Some(s.positions_of(j).text()) };
    }
    if let Some((p, n)) = key.strip_prefix("block_label.").and_then(|r| r.rsplit_once('.')) {
        return s.level_label(p, n.parse().ok()?).map(|l| l.as_str().to_string());
    }
    if let Some(w) = key.strip_prefix("manufacturer_part_no.") {
        let t = ecad_electrical::terminal_strips::terminal_blocks::by_key_word(&ecad_model::Document::default(), w)?;
        return s
            .terminal_part(ecad_electrical::terminal_strips::terminal_blocks::type_ref(t))
            .and_then(|l| l.manufacturer_part_no())
            .map(str::to_string);
    }
    if let Some(item) = key.strip_suffix(".manufacturer_part_no") {
        let p = ecad_model::objects::devices::StripPart::parse(item)?;
        return s.parts.get(&p).and_then(|l| l.manufacturer_part_no()).map(str::to_string);
    }
    None
}

/// Whether `ops` change strip data `key` ([`strip_text`]) by a `ModifyDevice`.
pub(crate) fn changes_strip(ops: &[ecad_model::Op], key: &str) -> bool {
    ops.iter().any(|o| match o {
        ecad_model::Op::ModifyDevice { before, after, .. } => match (before.device_type.as_strip(), after.device_type.as_strip()) {
            (Some(b), Some(a)) => strip_text(b, key) != strip_text(a, key),
            _ => false,
        },
        _ => false,
    })
}

/// Whether `op` copies a terminal type that a strip comes to name.
pub(crate) fn copies_a_terminal_type(op: &ecad_model::Op) -> bool {
    matches!(op, ecad_model::Op::SetStyle { catalogue: ecad_model::StyleCatalogue::TerminalType, before: None, after: Some(_), .. })
}

/// Whether `ops` change the project's strip defaults.
pub(crate) fn changes_strip_defaults(ops: &[ecad_model::Op]) -> bool {
    ops.iter().any(|o| matches!(o, ecad_model::Op::SetProjectSettings { before, after } if before.strips != after.strips))
}

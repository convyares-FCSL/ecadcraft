//! The sample projects made from their lists in `samples/`, tried whole.

use std::path::Path;

use ecad_mcp::demo;
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

/// What `command` answers, run as an agent runs it.
fn ask(mcp: &mut EcadMcp, command: &str, params: &Value) -> Value {
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "execute", "arguments": {"command": command, "params": params}}});
    let answer = mcp.handle(call).unwrap();
    let text = answer["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{command}: {answer}"));
    assert_ne!(answer["result"]["isError"], json!(true), "{command}: {text}");
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{command}: {e}: {text}"))
}

#[test]
#[ignore = "slow: makes a whole sample and runs every test of its circuit"]
fn the_basic_sample_is_made_from_its_list_with_no_open_check_and_its_tests_pass() {
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/basic/commands.jsonl");
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("basic.ecadproj").display().to_string();
    let (path, ran) = demo::write(&to, false, demo::SAMPLE_AUTHOR, |mcp| demo::run_file(mcp, &list)).unwrap();
    assert!(ran > 0);

    let (mut mcp, said) = EcadMcp::open(&path, Options::default()).unwrap();
    let checks = ask(&mut mcp, "checks", &json!({}));
    assert_eq!(checks["total"], json!(0), "{said}: {checks}");
    for ignored in checks["ignored"].as_array().unwrap() {
        assert!(ignored["reason"].as_str().is_some_and(|r| !r.is_empty()), "ignored with no reason: {ignored}");
    }

    let kept = ask(&mut mcp, "tests", &json!({}));
    let kept = kept["tests"].as_array().unwrap();
    assert!(!kept.is_empty(), "the sample has tests of its circuit");
    for test in kept {
        let name = &test["name"];
        let whole = ask(&mut mcp, "tests", &json!({"read": name}));
        let outcome = ask(&mut mcp, "simulate", &json!({"test": whole["content"]}));
        assert_eq!((&outcome["tests"]["passed"], &outcome["tests"]["failed"]), (&json!(1), &json!(0)), "{name}: {}", outcome["tests"]);
    }
}

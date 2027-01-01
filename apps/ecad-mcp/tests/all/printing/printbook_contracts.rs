//! Over MCP, Print Book writes its PDF only under the folder the agent may write to, and never over a file unless the
//! command says so; without such a folder it and the reports write no file, in any spelling of the file parameter or mode, and
//! a book of more than 10 pages comes back as one base64 PDF; the location writes are refused with writes off.

use serde_json::{Value, json};

use ecad_mcp::{EcadMcp, Options};

use crate::common::writer;
use crate::mcp_contracts::{Client, reader};

const WRITER_SEED: u64 = 0x24_7701;

fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes() {
        let Some(v) = val(c) else { continue };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

#[test]
fn printbook_and_reports_refuse_every_file_parameter_in_every_mode() {
    let tmp = tempfile::Builder::new().prefix("ecad-t024-mcp-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let target = dir.join("x.pdf");
    for mut c in [writer(WRITER_SEED), reader()] {
        let before = c.log().len();
        for (cmd, params) in [
            ("printbook", json!({"path": target.to_string_lossy()})),
            ("printbook", json!({"path": ""})),
            ("printbook", json!({"path": "x.pdf", "scope": "all", "colour": "mono"})),
            ("printbook", json!({"scope": {"pages": "1"}, "path": "../x.pdf"})),
            ("printbook", json!({"file": "x.pdf"})),
            ("printbook", json!({"output": "x.pdf"})),
            ("bom", json!({"path": "x.csv", "group": "part"})),
            ("wirelist", json!({"path": "x.csv"})),
            ("cablelist", json!({"path": "x.csv"})),
        ] {
            let m = c.refused("execute", json!({"command": cmd, "params": params.clone()}));
            assert!(m.starts_with("Refused"), "{cmd} {params}: {m}");
        }
        assert_eq!(c.log().len(), before, "nothing recorded");
    }
    assert!(!target.exists(), "no file written");
}

#[test]
fn printbook_of_twelve_pages_returns_one_base64_pdf() {
    let mut c = writer(WRITER_SEED);
    c.exec("projectprops", json!({"title": "Twelve", "location": "+CP1"}));
    c.exec("newpage", json!({"generated": "cover"}));
    c.exec("newpage", json!({"generated": "contents"}));
    c.exec("newpage", json!({"report": "Parts list"}));
    for i in 0..9 {
        c.exec("newpage", json!({"title": format!("P{i}")}));
        let d = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
        // Bought, so each coil has its BOM row.
        c.exec("partset", json!({"device": d["device"], "manufacturer_part_no": format!("CT-{i}")}));
    }
    let before = c.log().len();
    let v = c.exec("printbook", json!({}));
    assert_eq!(v["sheets"], 13, "{}", v["message"]);
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert!(files[0]["path"].is_null(), "no file under MCP: {}", files[0]["path"]);
    let bytes = b64(files[0]["data"].as_str().unwrap());
    assert!(bytes.starts_with(b"%PDF"));
    assert_eq!(files[0]["bytes"].as_u64(), Some(bytes.len() as u64));
    assert!(bytes.windows(5).rev().take(64).any(|w| w == b"%%EOF"), "a whole PDF");
    assert_eq!(c.log().len(), before, "printing records nothing");
    // The reports page over MCP too.
    let v = c.exec("bom", json!({"limit": 3}));
    assert_eq!(v["rows"].as_array().unwrap().len(), 3, "{v}");
    assert!(v["next"].as_u64().is_some(), "{v}");
    let v: Value = c.exec("bom", json!({"limit": 3, "after": v["next"]}));
    assert!(!v["rows"].as_array().unwrap().is_empty(), "{v}");
}

/// A writer whose files go under `write`, and which may read `read`.
fn with_roots(write: &std::path::Path, read: &std::path::Path, writes: bool) -> Client {
    let mut mcp = EcadMcp::in_memory("mcp", WRITER_SEED, Options { write: writes, ..Options::default() }).unwrap();
    mcp.set_roots(ecad_canvas::file_access::AutomationRoots::new(Some(read), Some(write)).unwrap()).unwrap();
    Client::new(mcp)
}

#[test]
fn printbook_writes_its_pdf_only_in_the_write_folder() {
    let tmp = tempfile::Builder::new().prefix("ecad-print-file-").tempdir().unwrap();
    let (read, write) = (tmp.path().join("read"), tmp.path().join("write"));
    std::fs::create_dir_all(&read).unwrap();
    std::fs::create_dir_all(&write).unwrap();
    let mut c = with_roots(&write, &read, true);
    let before = c.log().len();
    let target = write.join("issue 1").join("book.pdf");
    let said = target.to_string_lossy().into_owned();
    let v = c.exec("printbook", json!({"path": said}));
    let bytes = std::fs::read(&target).expect("the PDF is there, its folder made");
    assert!(bytes.starts_with(b"%PDF"));
    assert_eq!(v["files"], json!([{"path": said, "sheets": 1, "bytes": bytes.len()}]), "the file, and no data");
    assert!(v["message"].as_str().unwrap().contains(&said), "{v}");
    assert_eq!(c.log().len(), before, "printing records nothing");
    // Outside the write folder, beside the readable files too, and by a way out of it.
    for out in [tmp.path().join("x.pdf"), read.join("x.pdf"), write.join("..").join("x.pdf")] {
        let m = c.refused("execute", json!({"command": "printbook", "params": {"path": out.to_string_lossy()}}));
        assert!(m.contains("write root") && m.ends_with("Nothing was written."), "{m}");
        assert!(!out.exists());
    }
    // Every other file parameter, and every other command, stays refused.
    for (cmd, params) in [("printbook", json!({"output": said})), ("bom", json!({"path": write.join("bom.csv").to_string_lossy()}))] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert!(m.starts_with("Refused: `"), "{cmd}: {m}");
    }
}

#[test]
fn printbook_never_writes_over_a_file_unless_the_command_says_so() {
    let tmp = tempfile::Builder::new().prefix("ecad-print-over-").tempdir().unwrap();
    let mut c = with_roots(tmp.path(), tmp.path(), true);
    let target = tmp.path().join("book.pdf");
    std::fs::write(&target, b"mine").unwrap();
    let path = target.to_string_lossy().into_owned();
    for params in [json!({"path": path}), json!({"path": path, "replace": false})] {
        let r = c.call("execute", json!({"command": "printbook", "params": params}));
        assert_eq!(r["isError"], json!(true), "{r}");
        assert_eq!(r["structuredContent"]["kind"], json!("in_use"), "{r}");
        assert!(r["structuredContent"]["error"].as_str().unwrap().contains("replace: true"), "{r}");
        assert_eq!(std::fs::read(&target).unwrap(), b"mine", "the file is as it was");
    }
    c.exec("printbook", json!({"path": path, "replace": true}));
    assert!(std::fs::read(&target).unwrap().starts_with(b"%PDF"));
    // `replace` is for a PDF: a file of another kind, such as the project itself, is never the target.
    let project = tmp.path().join("job.ecadproj");
    std::fs::write(&project, b"project").unwrap();
    let m = c.refused("execute", json!({"command": "printbook", "params": {"path": project.to_string_lossy(), "replace": true}}));
    assert!(m.contains(".pdf"), "{m}");
    assert_eq!(std::fs::read(&project).unwrap(), b"project");
}

#[test]
fn printbook_writes_no_file_with_writes_off() {
    let tmp = tempfile::Builder::new().prefix("ecad-print-off-").tempdir().unwrap();
    let mut c = with_roots(tmp.path(), tmp.path(), false);
    let target = tmp.path().join("book.pdf");
    let r = c.call("execute", json!({"command": "printbook", "params": {"path": target.to_string_lossy()}}));
    assert_eq!(r["structuredContent"]["kind"], json!("read_only"), "{r}");
    assert!(!target.exists());
    assert!(c.exec("printbook", json!({}))["files"][0]["data"].is_string(), "the PDF as data needs no writes");
}

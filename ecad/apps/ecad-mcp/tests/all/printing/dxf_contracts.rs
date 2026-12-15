//! Over MCP, `exportdxf` never writes a file for an agent, in any spelling of the file parameter
//! or mode; it runs with writes off, returns each page's DXF as base64 data and records nothing.

use serde_json::json;

use crate::common::writer;
use crate::mcp_contracts::reader;

const WRITER_SEED: u64 = 0x25_0D7F;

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
fn exportdxf_refuses_every_file_parameter_in_every_mode() {
    let tmp = tempfile::Builder::new().prefix("ecad-dxf-mcp-").tempdir().unwrap();
    let dir = tmp.path().join("dxf");
    for mut c in [writer(WRITER_SEED), reader()] {
        let before = c.log().len();
        for params in [
            json!({"folder": dir.to_string_lossy()}),
            json!({"folder": ""}),
            json!({"folder": "../out", "scope": "all", "version": "2000"}),
            json!({"path": "x.dxf"}),
            json!({"file": "x.dxf"}),
            json!({"output": "x"}),
        ] {
            let m = c.refused("execute", json!({"command": "exportdxf", "params": params.clone()}));
            assert!(m.starts_with("Refused"), "{params}: {m}");
        }
        assert_eq!(c.log().len(), before, "nothing recorded");
    }
    assert!(!dir.exists(), "no folder made");
}

#[test]
fn exportdxf_returns_each_page_as_data_with_writes_off() {
    // Two pages, made by a writer; the reader (writes off) exports its own project.
    let mut w = writer(WRITER_SEED);
    w.exec("newpage", json!({"title": "Second"}));
    w.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
    let before = w.log().len();
    let v = w.exec("exportdxf", json!({"version": "2013"}));
    assert_eq!(w.log().len(), before, "exporting records nothing");
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{}", v["message"]);
    for f in files {
        assert!(f["path"].is_null(), "no file under MCP: {f}");
        let bytes = b64(f["data"].as_str().unwrap());
        assert_eq!(f["bytes"].as_u64(), Some(bytes.len() as u64));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("AC1027"), "DXF 2013");
        assert!(text.trim_end().ends_with("EOF"), "a whole DXF");
    }
    let mut r = reader();
    let before = r.log().len();
    let v = r.exec("exportdxf", json!({}));
    assert_eq!(v["files"].as_array().map(Vec::len), Some(1), "{v}");
    assert_eq!(v["version"], "2018");
    assert_eq!(r.log().len(), before, "nothing recorded with writes off");
}

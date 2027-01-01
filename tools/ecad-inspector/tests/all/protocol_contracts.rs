//! The inspector protocol: every op's reply shape, counts and
//! paging on the rich fixture; every mismatch row gives its `what` and `way_out`; no input
//! panics; serving never writes the file.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, ObjectRef, Op};
use redb::ReadableTable;
use serde_json::{Value, json};

use crate::common::*;

fn src(f: &FileSource) -> Option<&dyn Source> {
    Some(f as &dyn Source)
}

fn ok(v: &Value) -> &Value {
    assert!(v.get("error").is_none(), "{v:#}");
    &v["ok"]
}

fn what(v: &Value) -> &str {
    v["error"]["what"].as_str().unwrap_or_else(|| panic!("not an error: {v:#}"))
}

/// The rich fixture, opened and verified.
fn opened(dir: &TempDir) -> FileSource {
    let f = FileSource::from_path(&rich(dir, "Main"));
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    f
}

#[test]
fn every_op_answers_in_shape_on_the_rich_fixture() {
    let dir = TempDir::new("ops");
    let f = opened(&dir);
    let s = src(&f);
    // (request, check of the `ok` value)
    type Check = fn(&Value);
    let rows: Vec<(Value, Check)> = vec![
        (json!({"v": 1, "id": "1", "op": "hello"}), |o| {
            assert_eq!(o["protocol"], 1);
            assert_eq!(o["source"]["kind"], "file");
            assert_eq!(o["capabilities"], json!(["store", "verify", "model"]));
            assert!(o["ops"].as_array().unwrap().len() >= 18);
        }),
        (json!({"op": "summary"}), |o| {
            assert_eq!(o["open"]["state"], "clean");
            assert_eq!(o["open"]["branch"], "main");
            assert_eq!(o["meta"]["container_version"], 2);
            assert_eq!(o["meta"]["codec"], "bin/1");
            assert_eq!(o["chain"]["ok"], true);
            assert_eq!(o["counts"]["devices"], 3);
            assert_eq!(o["counts"]["wires"], 2);
            // The wired net, and one net for each connection point no wire reaches.
            assert_eq!(o["counts"]["nets"], 3);
            assert_eq!(o["branches"], 2);
        }),
        (json!({"op": "project"}), |o| {
            // Raw: the typed record (a rev is a position in the scheme, a date is ISO, issued a flag).
            assert_eq!(o["revisions"]["1"]["rev"], json!({"stage": 0, "n": 1}));
            assert_eq!(o["revisions"]["1"]["date"], "2026-11-22");
            assert_eq!(o["revisions"]["1"]["issued"], true);
            // Readable: the named points, in words, beside their keys.
            let points = o["versions"].as_array().unwrap();
            assert!(points.iter().any(|p| p["kind"] == "Revision" && p["shown"] == "Rev 1" && p["name"] == "0:1"), "{points:#?}");
            assert_eq!(o["counts"]["pages"], 2);
            assert!(o["display"].get("rev.1.rev").is_none(), "revision rows are grouped");
            assert_eq!(o["display"]["note"], "issued", "the project's display bag is shown as `display`");
            assert!(o.get("properties").is_none());
        }),
        (json!({"op": "pages"}), |o| {
            assert_eq!(o["total"], 2);
            assert_eq!(o["rows"][0]["title"], "Main");
            assert_eq!(o["rows"][0]["items"], 20);
        }),
        (json!({"op": "devices"}), |o| {
            assert_eq!(o["total"], 3);
            let k1: Vec<&Value> = o["rows"].as_array().unwrap().iter().filter(|r| r["tag"] == "-K1").collect();
            assert_eq!(k1.len(), 2);
            assert!(k1.iter().all(|r| r["duplicate"] == true));
            let x1 = o["rows"].as_array().unwrap().iter().find(|r| r["tag"] == "-X1").unwrap();
            assert_eq!(x1["points"][0], json!({"name": "3", "wires": ["101", "101"], "accepts": 2}));
            assert!(x1.get("properties").is_none(), "properties only with detail");
        }),
        (json!({"op": "devices", "detail": true, "q": "-x1"}), |o| {
            assert_eq!(o["total"], 1);
            assert_eq!(o["rows"][0]["tag"], "-X1");
        }),
        (json!({"op": "nets"}), |o| {
            assert_eq!(o["total"], 3);
            assert_eq!(o["rows"][0]["number"], "101", "numbered nets first");
            assert_eq!(o["rows"][0]["wires"], 2);
            assert_eq!(o["rows"][0]["points"], json!(["-K1:A1", "-X1:3", "-X1:4"]));
        }),
        (json!({"op": "wires"}), |o| {
            assert_eq!(o["total"], 2);
            let w = o["rows"].as_array().unwrap().iter().find(|r| r["cable"] == "-W1").unwrap();
            assert_eq!(w["ends"], json!(["-K1:A1", "-X1:3"]));
            assert_eq!(w["core"], "1");
            assert_eq!(w["size"], "1.5");
        }),
        (json!({"op": "cables"}), |o| {
            assert_eq!(o["total"], 1);
            assert_eq!(o["rows"][0]["tag"], "-W1");
            assert_eq!((&o["rows"][0]["tag_state"], &o["rows"][0]["description"]), (&json!("automatic"), &json!(null)));
            assert_eq!(o["rows"][0]["members"], json!([{"wire": "101", "core": "1", "purpose": "in use", "colours": null}]));
        }),
        (json!({"op": "branches"}), |o| {
            assert_eq!(o["total"], 2);
            let b = o["rows"].as_array().unwrap().iter().find(|r| r["name"] == "Option B").unwrap();
            assert_eq!(b["fork"]["parent"], "main");
            assert_eq!(b["rows"], 5);
        }),
        (json!({"op": "log", "count": 3}), |o| {
            assert_eq!(o["branch"], "main");
            let rows = o["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 3);
            assert_eq!(rows[0]["seq"], o["total"], "newest first");
            assert_eq!(rows[0]["label"], "Issue A");
            assert!(rows[0].get("record").is_none());
        }),
        (json!({"op": "log", "branch": "Option B", "from": 4, "count": 10, "detail": true}), |o| {
            let rows = o["rows"].as_array().unwrap();
            assert_eq!((o["total"].as_u64(), rows.len()), (Some(5), 1));
            assert_eq!(rows[0]["seq"], 1);
            assert_eq!(rows[0]["record"]["type"], "tx");
        }),
        (json!({"op": "versions"}), |o| {
            let rows = o["rows"].as_array().unwrap();
            assert!(
                rows.iter().any(|r| r["kind"] == "Revision" && r["name"] == "0:1" && r["release"]["rev"] == json!({"stage": 0, "n": 1})),
                "{rows:#?}"
            );
            assert!(rows.iter().any(|r| r["kind"] == "Auto"));
        }),
        (json!({"op": "tables"}), |o| {
            let names: Vec<&str> = o["tables"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
            assert_eq!(names, ["meta", "branches", "names", "transactions", "versions", "chunks", "assets"]);
            assert_eq!(o["meta"]["format"], "ecad-project");
        }),
        (json!({"op": "sizes"}), |o| {
            assert!(o["state"] == "running" || o["state"] == "done", "{o}");
        }),
        (json!({"op": "rows", "table": "transactions", "count": 2}), |o| {
            assert!(o["total"].as_u64().unwrap() > 20);
            assert_eq!(o["rows"].as_array().unwrap().len(), 2);
            assert!(o["rows"][0]["compression"].is_string());
            assert!(o["rows"][0]["key_text"].as_str().unwrap().ends_with("#1"));
        }),
        (json!({"op": "check_chain"}), |o| {
            assert_eq!(o["ok"], true);
            assert_eq!(o["full_checks"], 0);
        }),
        (json!({"op": "invariants"}), |o| {
            assert_eq!(o["ok"], true);
            assert_eq!(o["mismatches"], 0);
        }),
        (json!({"op": "verify"}), |o| {
            assert_eq!(o["state"], "done");
            assert_eq!(o["report"]["ok"], true);
            assert!(o["elapsed_ms"].is_u64());
        }),
    ];
    for (i, (req, check)) in rows.iter().enumerate() {
        let mut req = req.clone();
        req["id"] = json!(format!("r{i}"));
        let reply = ask(s, req.clone());
        assert_eq!(reply["v"], 1, "{req}");
        assert_eq!(reply["id"], json!(format!("r{i}")), "replies echo the id: {req}");
        check(ok(&reply));
    }
}

#[test]
fn row_is_readable_or_raw_and_raw_is_the_stored_bytes() {
    let dir = TempDir::new("row");
    let f = opened(&dir);
    let s = src(&f);
    let first = ask(s, json!({"op": "rows", "table": "transactions", "count": 1}));
    let key = ok(&first)["rows"][0]["key"].as_str().unwrap().to_string();
    let readable = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    assert_eq!(ok(&readable)["decoded"]["record"]["seq"], 1);
    let raw = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    let r = f.store().unwrap().reader().unwrap();
    let mut bytes = None;
    r.raw_rows(|t, k, v| {
        if t == "transactions" && ecad_inspector::text::hex(k) == key {
            bytes = Some(v.to_vec());
        }
        Ok(())
    })
    .unwrap();
    let bytes = bytes.unwrap();
    assert_eq!(ok(&raw)["hex"], ecad_inspector::text::hex(&bytes));
    assert_eq!(ok(&raw)["size"], bytes.len());
    assert_eq!(ok(&raw)["truncated"], false);
    assert_eq!(what(&ask(s, json!({"op": "row", "table": "transactions", "key": "00"}))), "not-found");
    assert_eq!(what(&ask(s, json!({"op": "rows", "table": "nope"}))), "bad-request");
}

/// Steps packed in a block are each readable: in the row's decoded form, in its bytes unpacked, and in the log, where each
/// is said to be in it. A step not packed yet reads as before, and a damaged block says which steps are lost.
#[test]
fn a_block_shows_every_step_in_both_views() {
    let dir = TempDir::new("blocks");
    let mut l = history();
    while l.head() < 90 {
        let key = format!("note{}", l.head());
        l.commit(
            Author::User,
            "Note",
            vec![Op::SetProperty { object: ObjectRef::Project, key: key.as_str().into(), before: None, after: Some("x".into()) }],
        )
        .unwrap();
    }
    let path = written(&dir, &l);
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = src(&f);
    let rows = ask(s, json!({"op": "rows", "table": "transactions", "count": 100}));
    let rows = ok(&rows)["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1 + 90 - 64);
    let block = &rows[0];
    assert!(block["key_text"].as_str().unwrap().ends_with("#1 to #64") && rows[1]["key_text"].as_str().unwrap().ends_with("#65"), "{block}");
    assert_eq!(block["compression"], "block, zstd");
    let readable = ask(s, json!({"op": "row", "table": "transactions", "key": block["key"], "form": "readable"}));
    let decoded = &ok(&readable)["decoded"];
    let steps = decoded["steps"].as_array().unwrap();
    assert_eq!((steps.len(), &decoded["first"], &decoded["last"]), (64, &json!(1), &json!(64)));
    for (step, tx) in steps.iter().zip(l.log()) {
        assert_eq!(step["seq"], tx.seq);
        assert_eq!(ecad_file::record::decode_tx(&step["record"]).unwrap(), ecad_file::record::recorded(tx).unwrap());
    }
    assert_eq!(steps[63]["chain"], decoded["chain"]);
    let raw = ask(s, json!({"op": "row", "table": "transactions", "key": block["key"], "form": "raw"}));
    let bytes = unhex(ok(&raw)["hex"].as_str().unwrap());
    assert_eq!((ok(&raw)["truncated"].clone(), bytes.len()), (json!(false), block["size"].as_u64().unwrap() as usize));
    let key = unhex(block["key"].as_str().unwrap());
    assert_eq!(&unpack_step(&path, &key, &bytes).unwrap(), decoded);

    let log = ask(s, json!({"op": "log", "from": 20, "count": 20, "detail": true}));
    let log = ok(&log)["rows"].as_array().unwrap();
    let place = |r: &Value| (r["seq"].as_u64().unwrap(), r["block"].clone());
    let want: Vec<_> = (51..=70).rev().map(|n| (n, if n > 64 { Value::Null } else { json!({"first": 1, "last": 64}) })).collect();
    assert_eq!(log.iter().map(place).collect::<Vec<_>>(), want);
    assert_eq!(log[19]["record"], steps[50]["record"]);
    let text = run(&[path.to_str().unwrap(), "log", "main", "--last", "28"]).unwrap();
    assert!(text.contains("# 63: in the block of 1 to 64") && text.contains("# 65: ") && !text.contains("# 62:"), "{text}");
    let branches = ask(s, json!({"op": "branches"}));
    assert_eq!(ok(&branches)["rows"][0]["rows"], 90);
    drop(f);

    let db = redb::Database::open(&path).unwrap();
    let w = db.begin_write().unwrap();
    let mut damaged = bytes;
    *damaged.last_mut().unwrap() ^= 1;
    let key: [u8; 24] = key.try_into().unwrap();
    w.open_table(ecad_file::schema::TRANSACTIONS).unwrap().insert(key, damaged.as_slice()).unwrap();
    w.commit().unwrap();
    drop(db);
    let f = FileSource::from_path(&path);
    let s = src(&f);
    let readable = ask(s, json!({"op": "row", "table": "transactions", "key": block["key"], "form": "readable"}));
    assert!(ok(&readable)["decode_error"].is_string(), "{readable}");
    let log = ask(s, json!({"op": "log", "from": 20, "count": 20}));
    let log = ok(&log)["rows"].as_array().unwrap();
    assert!(log.len() == 20 && log[5]["decodes"] == true && log[6]["decodes"] == false, "{log:#?}");
    assert!(log[6]["label"].as_str().unwrap().contains("transactions 1 to 64 are packed together"), "{}", log[6]);
}

/// A cable's tag, fixed flag and description are record fields, seen in both views of the
/// transaction that created it (the Readable text and the stored bytes), never in its bag.
#[test]
fn a_cables_tag_fields_show_in_the_readable_and_raw_views() {
    let dir = TempDir::new("cablefields");
    let f = opened(&dir);
    let s = src(&f);
    let all = ask(s, json!({"op": "rows", "table": "transactions", "count": 100}));
    let keys: Vec<String> = ok(&all)["rows"].as_array().unwrap().iter().filter_map(|r| r["key"].as_str().map(str::to_string)).collect();
    let (key, readable) = keys
        .iter()
        .map(|k| (k.clone(), ask(s, json!({"op": "row", "table": "transactions", "key": k, "form": "readable"})).to_string()))
        .find(|(_, text)| text.contains("CreateCable"))
        .expect("the transaction that creates the cable");
    for want in ["\"tag\":{\"state\":\"automatic\",\"tag\":\"-W1\"}", "\"description\":null"] {
        assert!(readable.contains(want), "{want} in {readable}");
    }
    assert!(!readable.contains("\"properties\":{\"tag\""), "not in the bag: {readable}");
    let raw = ask(s, json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert_eq!(ok(&raw)["truncated"], false);
    assert!(ok(&raw)["size"].as_u64().is_some_and(|n| n > 0), "the stored bytes are shown");
}

#[test]
fn paging_counts_and_filters() {
    let dir = TempDir::new("paging");
    let f = opened(&dir);
    let s = src(&f);
    let all = ask(s, json!({"op": "devices"}));
    assert_eq!(ok(&all)["rows"].as_array().unwrap().len(), 3);
    for (from, count, rows) in [(0, 1, 1), (1, 1, 1), (2, 5, 1), (3, 5, 0), (99, 5, 0)] {
        let r = ask(s, json!({"op": "devices", "from": from, "count": count}));
        assert_eq!(ok(&r)["total"], 3);
        assert_eq!(ok(&r)["rows"].as_array().unwrap().len(), rows, "from {from} count {count}");
    }
    // A huge count is capped at 1 000; a negative or non-numeric one takes the default.
    for count in [json!(u64::MAX), json!(-5), json!("many")] {
        let r = ask(s, json!({"op": "log", "count": count}));
        assert!(ok(&r)["rows"].as_array().unwrap().len() <= 1_000);
    }
    let q = ask(s, json!({"op": "devices", "q": "-K1"}));
    assert_eq!(ok(&q)["total"], 2, "q is case-insensitive");
}

#[test]
fn envelope_errors_have_a_stable_what() {
    let dir = TempDir::new("envelope");
    let f = opened(&dir);
    let s = src(&f);
    let raw = |text: &str| -> Value { serde_json::from_str(&ecad_inspector::protocol::handle(s, text)).unwrap() };
    let rows: &[(&str, &str)] = &[
        ("not json", "bad-request"),
        ("[1, 2]", "bad-request"),
        ("{}", "bad-request"),
        (r#"{"op": 7}"#, "bad-request"),
        (r#"{"v": "one", "op": "hello"}"#, "bad-request"),
        (r#"{"v": 2, "op": "hello"}"#, "protocol"),
        (r#"{"op": "subscribe", "topic": "commits"}"#, "unknown-op"),
        (r#"{"op": "unsubscribe"}"#, "unknown-op"),
        (r#"{"op": "write_everything"}"#, "unknown-op"),
        (r#"{"op": "open"}"#, "bad-request"),
    ];
    for (text, want) in rows {
        let r = raw(text);
        assert_eq!(what(&r), *want, "{text}");
        assert!(r["error"]["why"].as_str().is_some_and(|w| !w.is_empty()) && r["error"]["way_out"].as_str().is_some_and(|w| !w.is_empty()), "{r}");
    }
    let long_id = "x".repeat(65);
    assert_eq!(what(&raw(&json!({"op": "hello", "id": long_id}).to_string())), "bad-request");
    let long_q = "q".repeat(257);
    assert_eq!(what(&raw(&json!({"op": "devices", "q": long_q}).to_string())), "bad-request");
    // Unknown fields are ignored.
    assert!(raw(r#"{"v": 1, "op": "hello", "later": {"x": 1}}"#).get("ok").is_some());
    // Nothing open: every op but hello says so.
    assert_eq!(what(&ask(None, json!({"op": "devices"}))), "not-open");
    assert!(ask(None, json!({"op": "hello"}))["ok"]["source"].is_null());
}

// ------------------------------------------------------------------ mismatches

/// Rewrite one `meta` row of the file at `path`.
fn set_meta(path: &std::path::Path, name: &str, value: Value) {
    let db = redb::Database::open(path).unwrap();
    let w = db.begin_write().unwrap();
    {
        let mut t = w.open_table(ecad_file::schema::META).unwrap();
        t.insert(name, serde_json::to_vec(&value).unwrap().as_slice()).unwrap();
    }
    w.commit().unwrap();
}

#[test]
fn every_mismatch_row_gives_its_what_and_a_way_out() {
    let dir = TempDir::new("mismatch");
    let good = std::fs::read(rich(&dir, "Main")).unwrap();
    let mut redb_junk = b"redb".to_vec();
    redb_junk.extend(std::iter::repeat_n(0xA5u8, 5_000));
    let with_meta = |name: &str, value: Value| {
        let p = dir.path(&format!("meta-{name}.ecadproj"));
        std::fs::write(&p, &good).unwrap();
        set_meta(&p, name, value);
        std::fs::read(&p).unwrap()
    };
    // (case, name, bytes, what, an op that still works, an op that does not)
    let rows: Vec<(&str, &str, Vec<u8>, &str, Option<&str>, &str)> = vec![
        ("1 empty", "x.ecadproj", Vec::new(), "empty", None, "tables"),
        ("1 lock file", "x.ecadproj.lock", b"pid 7".to_vec(), "empty", None, "tables"),
        ("2 JSON Lines", "lines.ecadproj", br#"{"crc":"00000000","rec":{"type":"header"}}"#.to_vec(), "not-ecad", None, "devices"),
        ("3 snapshot", "s.json", br#"{"format":"ecad-inspect/2","seq":1}"#.to_vec(), "snapshot", None, "devices"),
        ("4 not ecad", "z.ecadproj", b"PK\x03\x04 a zip".to_vec(), "not-ecad", None, "tables"),
        ("5 not a project", "lib.ecadproj", with_meta("format", json!("ecad-library")), "not-project", Some("tables"), "devices"),
        ("6 container version", "c3.ecadproj", with_meta("container_version", json!(3)), "container-version", Some("tables"), "devices"),
        (
            "7 schema version",
            "snext.ecadproj",
            with_meta("schema_version", json!(ecad_file::SCHEMA_VERSION + 1)),
            "schema-version",
            Some("rows"),
            "devices",
        ),
        ("8 unreadable", "r.ecadproj", redb_junk, "unreadable", None, "tables"),
    ];
    for (case, name, bytes, want, works, refused) in rows {
        let f = FileSource::from_bytes(name, bytes);
        let s = src(&f);
        let summary = ask(s, json!({"op": "summary"}));
        let p = &ok(&summary)["problem"];
        assert_eq!(p["what"], want, "{case}: {summary:#}");
        assert!(p["why"].as_str().is_some_and(|w| !w.is_empty()) && p["way_out"].as_str().is_some_and(|w| !w.is_empty()), "{case}: {p}");
        let r = ask(s, json!({"op": refused}));
        assert_eq!(what(&r), want, "{case}: {refused}");
        if let Some(op) = works {
            let r = ask(s, json!({"op": op, "table": "meta"}));
            assert!(r.get("ok").is_some(), "{case}: {op} still works: {r}");
        }
        f.wait_verified(Duration::from_secs(10));
    }
    // Row 4 shows the first bytes.
    let f = FileSource::from_bytes("z.ecadproj", b"PK\x03\x04 a zip".to_vec());
    assert_eq!(ok(&ask(src(&f), json!({"op": "summary"})))["head_hex"].as_str().unwrap().get(..8), Some("504b0304"));
}

/// A library file: its tables, and each row raw and readable. What only a project has is refused with its name.
#[test]
fn a_library_shows_its_tables_and_every_row_raw_and_readable() {
    struct Texts;
    impl ecad_library::source::Folder for Texts {
        fn list(&self, folder: &str) -> std::io::Result<Vec<ecad_library::source::Entry>> {
            let files: &[&str] = if folder.is_empty() { &["library.toml", "terminal_types.csv", "parts", "defaults.toml"] } else { &["a.csv"] };
            let is = |n: &str| if n.contains('.') { ecad_library::source::What::File(1) } else { ecad_library::source::What::Folder };
            Ok(files.iter().map(|n| ecad_library::source::Entry { name: n.to_string(), is: is(n) }).collect())
        }
        fn read(&self, file: &str, _: u64) -> std::io::Result<Vec<u8>> {
            let text = match file {
                "library.toml" => {
                    "format = 1\nid = \"7d1e4c0a9b3f42d68a5507c1e2f3a4b5\"\nshort = \"example\"\nname = \"Example Works\"\nversion = \"1\"\n"
                }
                "terminal_types.csv" => "key,name\nfeed,Feed-through terminal\n",
                "defaults.toml" => "[values]\n\"symbol.coil.prefix\" = \"K\"\n",
                _ => "manufacturer,manufacturer_part_no,width (in)\nExample Works,EX-1,0.5\n",
            };
            Ok(text.as_bytes().to_vec())
        }
    }
    let dir = TempDir::new("library");
    let path = dir.path("example.ecadlib");
    ecad_library::file::build(&Texts, &ecad_library::source::read(&Texts), &path, "a test").unwrap();
    let f = FileSource::from_path(&path);
    let s = src(&f);
    let summary = ask(s, json!({"op": "summary"}));
    assert_eq!(ok(&summary)["problem"]["what"], "library");
    assert_eq!(ok(&summary)["problem"]["why"], "A library, not a project: Example Works.");
    assert_eq!(ok(&summary)["capabilities"], json!(["tables"]));
    let tables = ask(s, json!({"op": "tables"}));
    let named: Vec<(&str, u64)> =
        ok(&tables)["tables"].as_array().unwrap().iter().map(|t| (t["name"].as_str().unwrap(), t["rows"].as_u64().unwrap())).collect();
    assert_eq!(named, [("meta", 6), ("list", 2), ("things", 1), ("values", 1), ("assets", 0)]);
    for op in ["devices", "branches", "log", "versions", "sizes"] {
        assert_eq!(what(&ask(s, json!({"op": op}))), "library", "{op}");
    }
    for (table, _) in named {
        for r in ok(&ask(s, json!({"op": "rows", "table": table})))["rows"].as_array().unwrap() {
            let one = |form: &str| ok(&ask(s, json!({"op": "row", "table": table, "key": r["key"], "form": form}))).clone();
            assert!(!one("raw")["hex"].as_str().unwrap().is_empty());
            let read = one("readable");
            assert!(read.get("decode_error").is_none() && !read["decoded"].is_null(), "{table}: {read}");
        }
    }
    let rows = ask(s, json!({"op": "rows", "table": "things"}));
    let row = &ok(&rows)["rows"][0];
    assert_eq!(row["key_text"], "part/example works/ex-1");
    let read = ask(s, json!({"op": "row", "table": "things", "key": row["key"], "form": "readable"}));
    assert_eq!(ok(&read)["decoded"], json!({"width": ["0.5", "in"]}));
    let mut text = Vec::new();
    ecad_inspector::cli::views(&[path.to_str().unwrap().into(), "tables".into()], &mut text).unwrap();
    assert!(String::from_utf8(text).unwrap().contains("\nthings "));
    assert!(ecad_inspector::cli::views(&[path.to_str().unwrap().into(), "branches".into()], &mut Vec::new()).is_err());
}

#[test]
fn a_damaged_history_opens_read_only_at_the_last_good_transaction() {
    // Row 11: the summary says which state it is in the app's words (here all of it: the snapshot at the head is
    // whole), the model views show it, and the Checks views (chain, Verify) name the damaged transaction.
    let dir = TempDir::new("damage");
    let path = rich(&dir, "Main");
    let main = ecad_file::schema::BranchId::main_of(PROJECT.0);
    let last = ecad_file::Store::open(&path, false).unwrap().reader().unwrap().last_seq(main).unwrap().unwrap();
    {
        let db = redb::Database::open(&path).unwrap();
        let w = db.begin_write().unwrap();
        {
            let mut t = w.open_table(ecad_file::schema::TRANSACTIONS).unwrap();
            let k = ecad_file::schema::tx_key(main, last);
            let mut v = t.get(k).unwrap().unwrap().value().to_vec();
            let end = v.len() - 1;
            v[end] ^= 1;
            t.insert(k, v.as_slice()).unwrap();
        }
        w.commit().unwrap();
    }
    let f = FileSource::from_path(&path);
    let s = ask(src(&f), json!({"op": "summary"}));
    assert_eq!(ok(&s)["open"]["state"], "damaged", "{s:#}");
    let said = ok(&s)["open"]["said"].as_str().unwrap();
    assert!(said.starts_with("Opened read-only: the file is damaged") && said.contains("with every change that was saved"), "{said}");
    assert_eq!(ok(&s)["chain"]["ok"], false);
    assert!(ask(src(&f), json!({"op": "devices"})).get("ok").is_some(), "the model views still answer");
    match f.wait_verified(Duration::from_secs(60)) {
        VerifyState::Done { report, .. } => assert!(!report.ok && report.failures.iter().any(|l| l.contains(&format!("transaction {last}")))),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_changed_on_disk_is_refused_until_reloaded() {
    // Row 9: the identity (size and modified time) is checked on each request.
    let dir = TempDir::new("changed");
    let path = rich(&dir, "Main");
    let f = FileSource::from_path(&path);
    f.wait_verified(Duration::from_secs(60));
    assert!(ask(src(&f), json!({"op": "summary"})).get("ok").is_some());
    // The file grows, as a save in the app makes it.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(&[0u8; 4096]);
    std::fs::write(&path, &bytes).unwrap();
    let r = ask(src(&f), json!({"op": "devices"}));
    assert_eq!(what(&r), "changed", "{r}");
    assert!(ask(src(&f), json!({"op": "hello"})).get("ok").is_some(), "hello still answers");
}

// ------------------------------------------------------------------ hostile input

/// A small deterministic generator (fixed seed).
fn noise(seed: u64, n: usize) -> Vec<u8> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// Every op on `f`: a reply, never a panic.
fn every_op(f: &FileSource) {
    for op in ecad_inspector::protocol::OPS {
        for extra in [json!({}), json!({"table": "transactions", "key": "00", "detail": true, "branch": "main"})] {
            let mut req = json!({"v": 1, "id": "h", "op": op});
            for (k, v) in extra.as_object().unwrap() {
                req[k] = v.clone();
            }
            let reply = ask(src(f), req);
            assert!(reply.get("ok").is_some() || reply.get("error").is_some());
        }
    }
}

#[test]
fn hostile_files_get_a_reply_never_a_panic() {
    let dir = TempDir::new("hostile");
    let path = rich(&dir, "Main");
    let good = std::fs::read(&path).unwrap();
    // Truncations, at a stride (every byte is in the slow set below).
    let stride = (good.len() / 97).max(1);
    for cut in (0..good.len()).step_by(stride) {
        let f = FileSource::from_bytes("cut.ecadproj", good.get(..cut).unwrap().to_vec());
        every_op(&f);
        f.wait_verified(Duration::from_secs(30));
    }
    // Random bytes, with and without the database magic.
    for seed in 1..=4u64 {
        let mut b = noise(seed, 70_000);
        if seed % 2 == 0 {
            b.splice(0..4, *b"redb");
        }
        every_op(&FileSource::from_bytes("noise.ecadproj", b));
    }
    // A flipped byte in one row of each table.
    for table in ecad_file::store::TABLES {
        let p = dir.path(&format!("flip-{table}.ecadproj"));
        std::fs::write(&p, &good).unwrap();
        let db = redb::Database::open(&p).unwrap();
        let w = db.begin_write().unwrap();
        let flip = |mut v: Vec<u8>| {
            if let Some(b) = v.last_mut() {
                *b ^= 0x5A;
            }
            v
        };
        let mut flipped = true;
        {
            use ecad_file::schema::{BRANCHES, CHUNKS, META, NAMES, TRANSACTIONS, VERSIONS};
            match table {
                "meta" => {
                    let mut t = w.open_table(META).unwrap();
                    let v = flip(t.get("format").unwrap().unwrap().value().to_vec());
                    t.insert("format", v.as_slice()).unwrap();
                }
                "branches" => {
                    let mut t = w.open_table(BRANCHES).unwrap();
                    let (k, v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value(), v.value().to_vec())).unwrap();
                    t.insert(k, flip(v).as_slice()).unwrap();
                }
                "names" => {
                    let mut t = w.open_table(NAMES).unwrap();
                    let (k, v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value(), v.value().to_vec())).unwrap();
                    t.insert(k, flip(v).as_slice()).unwrap();
                }
                "transactions" => {
                    let mut t = w.open_table(TRANSACTIONS).unwrap();
                    let (k, v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value(), v.value().to_vec())).unwrap();
                    t.insert(k, flip(v).as_slice()).unwrap();
                }
                "versions" => {
                    let mut t = w.open_table(VERSIONS).unwrap();
                    let (k, v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value().to_vec(), v.value().to_vec())).unwrap();
                    t.insert(k.as_slice(), flip(v).as_slice()).unwrap();
                }
                "chunks" => {
                    let mut t = w.open_table(CHUNKS).unwrap();
                    let (k, v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value(), v.value().to_vec())).unwrap();
                    t.insert(k, flip(v).as_slice()).unwrap();
                }
                _ => flipped = false,
            }
        }
        w.commit().unwrap();
        drop(db);
        let f = FileSource::from_path(&p);
        every_op(&f);
        if flipped {
            let v = f.wait_verified(Duration::from_secs(60));
            assert!(!matches!(v, VerifyState::Running { .. }));
        }
    }
}

#[test]
#[ignore = "slow: every truncation of the rich fixture"]
fn every_truncation_gets_a_reply() {
    let dir = TempDir::new("hostile-all");
    let good = std::fs::read(rich(&dir, "Main")).unwrap();
    for cut in 0..good.len() {
        every_op(&FileSource::from_bytes("cut.ecadproj", good.get(..cut).unwrap().to_vec()));
    }
}

#[test]
fn serving_never_writes_the_file() {
    let dir = TempDir::new("never-writes");
    let path = rich(&dir, "Main");
    let before = (std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
    let f = FileSource::from_path(&path);
    f.wait_verified(Duration::from_secs(60));
    every_op(&f);
    drop(f);
    let after = (std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
    assert!(before == after, "the bytes and modified time are unchanged");
}

#[test]
fn markup_in_values_is_sent_as_plain_text() {
    // The protocol never sends HTML; the page escapes every value (checked in a
    // browser).
    let dir = TempDir::new("escape");
    let evil = "<img src=x onerror=alert(1)>";
    let f = FileSource::from_path(&rich(&dir, evil));
    let pages = ask(src(&f), json!({"op": "pages"}));
    assert_eq!(ok(&pages)["rows"][0]["title"], evil);
    let devices = ask(src(&f), json!({"op": "devices", "detail": true}));
    assert_eq!(ok(&devices)["rows"][0]["properties"]["note"], evil);
}

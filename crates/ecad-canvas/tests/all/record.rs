//! What the canvas did when it was last looked at, kept in `tests/recorded/`: the same work must give the same again.
//!
//! A test makes lines of text and [`same_as_recorded`] holds them against its file: words to the letter, numbers to six
//! places. After a change that is meant, `ECAD_RECORD=1 cargo test -p ecad-canvas` writes the files again; the difference
//! is then read in review like any other.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ecad_canvas::doc::{Common, Drawing};
use ecad_canvas::geom::Vec2;
use ecad_canvas::session::{Input, Session, Snapshot, from_degrees, parse_point};
use ecad_canvas::snap::tracking::Taken;
use serde_json::{Value, json};

/// A line as words and numbers in turn; a number that is no number is a word.
fn parts(line: &str) -> Vec<(String, Option<f64>)> {
    let mut out = Vec::new();
    let (mut word, mut rest) = (String::new(), line);
    while let Some(c) = rest.chars().next() {
        let starts = c.is_ascii_digit() || (c == '-' && rest[1..].starts_with(|c: char| c.is_ascii_digit()));
        if starts && !word.ends_with(|c: char| c.is_alphanumeric() || c == '.') {
            let mut end = 1;
            let bytes = rest.as_bytes();
            while bytes.get(end).is_some_and(|b| b.is_ascii_digit() || (*b == b'.' && bytes.get(end + 1).is_some_and(u8::is_ascii_digit))) {
                end += 1;
            }
            if let Some(power) = rest[end..].strip_prefix('e') {
                let digits = power.trim_start_matches('-').bytes().take_while(u8::is_ascii_digit).count();
                end += if digits > 0 { 1 + usize::from(power.starts_with('-')) + digits } else { 0 };
            }
            out.push((std::mem::take(&mut word), rest[..end].parse().ok()));
            rest = &rest[end..];
        } else {
            word.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push((word, None));
    out
}

fn alike(a: &str, b: &str) -> bool {
    let (a, b) = (parts(a), parts(b));
    let near = |a: f64, b: f64| a == b || (a - b).abs() <= 2e-6 + 1e-9 * a.abs().max(b.abs());
    a.len() == b.len()
        && a.iter().zip(&b).all(|((w, x), (v, y))| {
            w == v
                && match (x, y) {
                    (Some(x), Some(y)) => near(*x, *y),
                    (x, y) => x.is_none() && y.is_none(),
                }
        })
}

/// Holds `lines` against the file `name`, or writes it when `ECAD_RECORD` is set.
pub(crate) fn same_as_recorded(name: &str, lines: &[String]) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/recorded").join(format!("{name}.txt"));
    if std::env::var_os("ECAD_RECORD").is_some() {
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        return;
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let recorded: Vec<&str> = text.lines().collect();
    let (mut step, mut other) = ("", Vec::new());
    for i in 0..recorded.len().max(lines.len()) {
        let (was, is) = (recorded.get(i).copied().unwrap_or("nothing"), lines.get(i).map_or("nothing", |l| l.as_str()));
        if !alike(was, is) {
            other.push(format!("line {}, after `{step}`:\n  was {was}\n  is  {is}", i + 1));
        }
        if was.starts_with("> ") {
            step = was;
        }
    }
    let first = other.iter().take(40).map(String::as_str).collect::<Vec<_>>().join("\n");
    assert!(other.is_empty(), "{name}: {} lines differ\n{first}", other.len());
}

/// `x` to six places, and no -0.
fn rounded(x: f64) -> f64 {
    if x.abs() < 1e9 { (x * 1e6).round() / 1e6 + 0.0 } else { x }
}

/// Much text in a few signs: how long its words are with a sum of their letters, and a sum of its numbers,
/// each by its logarithm so a large one does not hide the others. In both sums a place counts by where it is, so two that
/// change places are told apart.
pub(crate) fn sign(text: &str) -> String {
    let (mut letters, mut sum, mut numbers) = (0_u32, 0.0, 0_u32);
    for (word, number) in parts(text) {
        letters = word.bytes().fold(letters, |s, b| s.wrapping_mul(31).wrapping_add(b.into()));
        if let Some(x) = number {
            numbers += 1;
            sum += x.signum() * x.abs().ln_1p() * f64::from(1 + numbers % 97);
        }
    }
    format!("{numbers} numbers {}, words {letters:08X}h", rounded(sum))
}

/// `v` in few words: a point as `x,y`, a shape as its kind, its handle and what of it is not as usual. What is 0, false or
/// nothing is left out of a shape.
fn words(v: &Value) -> String {
    let nothing = |v: &Value| matches!(v, Value::Null | Value::Bool(false)) || v.as_f64() == Some(0.0);
    let named = |o: &serde_json::Map<String, Value>, leave: &dyn Fn(&str, &Value) -> bool| {
        o.iter().filter(|(k, v)| !leave(k, v)).map(|(k, v)| format!("{k} {}", words(v))).collect::<Vec<_>>().join(" ")
    };
    match v {
        Value::Number(n) if n.is_f64() => rounded(n.as_f64().unwrap_or(f64::NAN)).to_string(),
        Value::Array(a) => format!("[{}]", a.iter().map(words).collect::<Vec<_>>().join("; ")),
        Value::Object(o) => match (o.get("x"), o.get("y"), o.get("kind"), o.get("common")) {
            (Some(x), Some(y), ..) => {
                let z = o.get("z").filter(|z| !nothing(z)).map(|z| format!(",{}", words(z)));
                format!("{},{}{}", words(x), words(y), z.unwrap_or_default())
            }
            (_, _, Some(Value::Object(kind)), Some(Value::Object(common))) => {
                let usual = json!(Common::default());
                let what = kind.get("type").and_then(Value::as_str).unwrap_or("?");
                let all = [
                    format!("{what} #{}", o.get("handle").map(words).unwrap_or_default()),
                    named(common, &|k, v| usual.get(k) == Some(v)),
                    named(kind, &|k, v| k == "type" || nothing(v)),
                ];
                all.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
            }
            _ => format!("{{{}}}", named(o, &|_, v| nothing(v))),
        },
        _ => v.to_string(),
    }
}

/// What can be seen of the session, but for what it said and answered.
fn seen(s: &Session) -> Vec<(&'static str, Value)> {
    let names = |steps: &[Snapshot]| json!(steps.iter().map(|u| &u.label).collect::<Vec<_>>());
    let mut out = vec![
        ("prompt", json!(s.current_prompt().map(|p| p.display()))),
        ("selection", json!(s.selection())),
        ("window", json!(s.pending_window.map(|w| w.corner))),
        ("band", json!(s.preview(s.cursor))),
        ("measured line", json!(s.measured_line(s.cursor))),
        ("value", json!(s.live_value(s.cursor))),
        ("last point", json!(s.last_point)),
    ];
    if let Ok(st) = s.state() {
        let (d, view) = (&st.doc, st.view());
        out.push(("view", json!([view.center, view.height, st.view_history.len()])));
        out.push(("shapes", json!(d.model.iter().collect::<Vec<_>>())));
        out.push(("groups", json!(d.groups)));
        out.push(("layers", json!(d.layers.iter().map(|l| &l.name).collect::<Vec<_>>())));
        out.push(("line types", json!(d.linetypes.iter().map(|l| &l.name).collect::<Vec<_>>())));
        out.push(("styles", json!(d.text_styles.iter().map(|t| &t.name).collect::<Vec<_>>())));
        out.push(("blocks", d.blocks.iter().map(|(name, b)| json!([name, b.entities.iter().collect::<Vec<_>>()])).collect()));
        out.push(("undo", names(&st.undo)));
        out.push(("redo", names(&st.redo)));
        out.push(("previous", json!(st.previous_selection)));
    }
    out
}

/// Most of a list that is written out; of a longer one its sign is.
const MOST: usize = 12;

/// `v` as it is written; much of it as its sign.
fn told(v: &Value) -> String {
    let text = words(v);
    match v {
        Value::Array(a) if a.len() > MOST => format!("{} of them, {}", a.len(), sign(&text)),
        _ if text.len() > 2000 => sign(&text),
        _ => text,
    }
}

/// How `now` differs from `before`: of two lists, what came or changed, and what went.
fn change(what: &str, before: &Value, now: &Value) -> Vec<String> {
    let (Value::Array(a), Value::Array(b)) = (before, now) else { return vec![format!("  {what}: {}", told(now))] };
    if matches!(what, "band" | "measured line") {
        return vec![format!("  {what}: {}", told(now))];
    }
    let count = |of: &[Value]| {
        let mut all = BTreeMap::<String, usize>::new();
        of.iter().for_each(|v| *all.entry(v.to_string()).or_default() += 1);
        all
    };
    let (had, has) = (count(a), count(b));
    let only =
        |of: &[Value], other: &BTreeMap<String, usize>| Value::Array(of.iter().filter(|v| !other.contains_key(&v.to_string())).cloned().collect());
    let (gone, new) = (only(a, &has), only(b, &had));
    let some = |v: &Value| v.as_array().is_some_and(|v| !v.is_empty());
    if !some(&gone) && !some(&new) {
        return vec![format!("  {what}, in another order: {}", told(now))];
    }
    // A shape that went is told by its handle; one that is still there only changed.
    let handle = |v: &Value| v.get("handle").cloned();
    let stays = |v: &Value| handle(v).is_some_and(|h| b.iter().any(|w| handle(w).as_ref() == Some(&h)));
    let gone: Value = gone.as_array().into_iter().flatten().filter(|v| !stays(v)).map(|v| handle(v).unwrap_or_else(|| v.clone())).collect();
    let mut out = Vec::new();
    if some(&gone) {
        out.push(format!("  {what} - {}", told(&gone)));
    }
    if some(&new) {
        out.push(format!("  {what} + {}", told(&new)));
    }
    out
}

fn answer(r: ecad_canvas::Result<Value>) -> Value {
    r.unwrap_or_else(|e| json!({ "error": e.to_string() }))
}

/// The cursor moved to `p`, `seconds` after the last move: where it snapped, the paths it follows and the points it rests on.
fn hover(s: &mut Session, p: Vec2, clock: &mut f64, seconds: f64) -> Value {
    *clock += seconds;
    let own = s.move_cursor(p, *clock, false);
    let track = own.track.as_ref().map(|t| {
        let paths: Vec<_> = t.paths.iter().map(|p| json!([format!("{:?}", p.kind), p.name, p.from])).collect();
        json!([paths, t.crossing])
    });
    json!([own.point, own.snap.map(|h| h.name), track, own.wait, s.tracker.taken.iter().map(Taken::at).collect::<Vec<_>>()])
}

fn step(s: &mut Session, line: &str, clock: &mut f64) -> Value {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let p = parse_point(rest, Vec2::ZERO).unwrap_or(Vec2::ZERO);
    let done = match verb {
        ":click" | ":shift" => {
            s.cursor = p;
            if s.running.is_some() { s.input(Input::Point(p)) } else { s.idle_click(p, verb == ":shift") }
        }
        ":at" => {
            s.cursor = p;
            Ok(())
        }
        ":over" => return hover(s, p, clock, 0.1),
        ":rest" => {
            hover(s, p, clock, 0.1);
            return hover(s, p, clock, 1.0);
        }
        ":pick" => {
            hover(s, p, clock, 0.1);
            s.input(s.cursor_deferred.map_or(Input::Point(s.cursor), Input::Deferred))
        }
        ":set" => {
            let (what, value) = rest.split_once(' ').unwrap();
            let value: u32 = value.parse().unwrap();
            match what {
                "osmode" => s.settings.osmode = value,
                "otrack" => s.settings.otrack = value > 0,
                "snap" => s.settings.snapmode = value > 0,
                "polar" => (s.settings.polarmode, s.settings.polarang) = (value > 0, from_degrees(f64::from(value))),
                _ => panic!("no such setting: {what}"),
            }
            Ok(())
        }
        ":drag" => return json!(s.begin_window(p)),
        ":esc" => {
            s.cancel();
            Ok(())
        }
        ":new" => {
            s.open_drawing(Drawing::new_metric(), "new", None);
            Ok(())
        }
        ":ortho" => {
            s.settings.orthomode = rest == "on";
            Ok(())
        }
        ":run" => {
            let (id, params) = rest.split_once(' ').unwrap_or((rest, "{}"));
            return answer(s.execute(id, &serde_json::from_str(params).unwrap()));
        }
        _ => s.cmdline(line),
    };
    answer(done.map(|()| Value::Null))
}

/// Does `work` on `d` and holds what is seen after every step against the file `name`. A line of the work is typed, but for
/// these: `:click x,y`, `:shift x,y` (a click with Shift), `:at x,y` (the cursor goes there), `:over x,y` (it moves there
/// and snaps), `:rest x,y` (and stays), `:pick x,y` (and a click there), `:set osmode 33` (a setting: `osmode`, `polar` in
/// degrees, `otrack` or `snap`), `:drag x,y` (press and drag), `:esc`, `:ortho on` or `off`, `:new` (another drawing in
/// front) and `:run command {json}`. A step that is refused says so with ` # fails` after it.
pub(crate) fn work(name: &str, d: &Drawing, work: &str) {
    let mut s = Session::empty();
    s.open_drawing(d.clone(), "page", None);
    let (mut out, mut clock) = (Vec::new(), 0.0);
    let mut before = seen(&s);
    for line in work.lines().map(str::trim_start) {
        let (line, meant) = line.split_once(" # ").unwrap_or((line, ""));
        let since = s.log_mark();
        let answer = step(&mut s, line, &mut clock);
        assert_eq!(answer.get("error").is_some(), meant.contains("fails"), "{name}, `{line}` answered {answer}");
        out.push(format!("> {line}"));
        if !answer.is_null() {
            out.push(format!("  answer: {}", told(&answer)));
        }
        out.extend(s.log_since(since).iter().map(|said| format!("  said: {}", said.replace('\n', " | "))));
        let now = seen(&s);
        for (what, v) in &now {
            let was = before.iter().find(|(w, _)| w == what).map_or(&Value::Null, |(_, v)| v);
            if was != v {
                out.extend(change(what, was, v));
            }
        }
        before = now;
    }
    same_as_recorded(name, &out);
}

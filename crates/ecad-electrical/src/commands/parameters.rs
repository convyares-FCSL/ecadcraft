//! A command's parameters by the schema of their struct: reading them, the words of a refusal, and the help.

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::CmdError;
use crate::commands::input::{FIELD, resolve, schema};

/// The refusal of parameters that are not an object (strict input: parse or fail).
pub const NOT_AN_OBJECT: &str = "The parameters must be an object: {name: value, …}.";

/// Read `params` as `P`. `null` (or absent) reads as no parameters; anything else that is not
/// an object is refused.
///
/// # Errors
/// [`CmdError::Input`] naming the parameter and the kind it must be, or [`NOT_AN_OBJECT`].
pub fn parse<P: DeserializeOwned + JsonSchema>(params: &Value) -> Result<P, CmdError> {
    let empty = Map::new();
    let obj = match params {
        Value::Object(o) => o,
        Value::Null => &empty,
        _ => return Err(CmdError::input(NOT_AN_OBJECT)),
    };
    P::deserialize(&Value::Object(obj.clone())).map_err(|e| CmdError::input(explain::<P>(obj, &e.to_string())))
}

/// Most characters of an unknown parameter's name a refusal echoes.
const MAX_NAME_SHOWN: usize = 64;

/// Most levels of nested objects a refusal looks into.
const MAX_DEPTH: usize = 8;

/// The uniform wording of serde's refusal `text` of `obj` as `P`.
fn explain<P: DeserializeOwned + JsonSchema>(obj: &Map<String, Value>, text: &str) -> String {
    let root = schema::<P>();
    // Whether removing `key` from the object at `path` changes the refusal.
    let at_fault = |path: &[String], key: &str| {
        let mut whole = obj.clone();
        let mut here = &mut whole;
        for p in path {
            match here.get_mut(p) {
                Some(Value::Object(o)) => here = o,
                _ => return false,
            }
        }
        here.remove(key);
        match P::deserialize(&Value::Object(whole)) {
            Ok(_) => true,
            Err(e) => e.to_string() != text,
        }
    };
    explain_at(&root, &root, obj, &mut Vec::new(), text, &at_fault).unwrap_or_else(|| text.to_string())
}

/// The refusal `text` worded for the object `obj` at `path`, whose schema is `node`; `None` when
/// nothing there is at fault.
fn explain_at(
    root: &Value, node: &Value, obj: &Map<String, Value>, path: &mut Vec<String>, text: &str, at_fault: &dyn Fn(&[String], &str) -> bool,
) -> Option<String> {
    let props = node["properties"].as_object();
    let known = |f: &str| props.is_some_and(|p| p.contains_key(f));
    if let Some(f) = quoted_after(text, "missing field `").filter(|f| known(f) && !obj.contains_key(*f)) {
        return Some(format!("{} ({}) is required", named(path, f), kind(root, node, f).0));
    }
    if let Some(f) = quoted_after(text, "unknown field `").filter(|f| obj.contains_key(*f) && !known(f)) {
        // The name is echoed, so a very long one is cut (it may be any length).
        let f = match f.char_indices().nth(MAX_NAME_SHOWN) {
            Some((i, _)) => format!("{}\u{2026}", &f[..i]),
            None => f.to_string(),
        };
        let takes: Vec<String> = props.into_iter().flatten().map(|(k, _)| format!("`{k}`")).collect();
        let takes = if takes.is_empty() { "none".into() } else { takes.join(", ") };
        return Some(match path.is_empty() {
            true => format!("`{f}` is not a parameter of this command; it takes {takes}"),
            false => format!("{} is not a field of `{}`; it takes {takes}", named(path, &f), path.join(".")),
        });
    }
    // The entry at fault: the first whose removal changes the refusal (serde stops at the first
    // bad entry, before it looks for missing ones, so removing any other leaves the same text).
    let k = obj.keys().find(|k| at_fault(path, k))?;
    if text.contains(FIELD) {
        return Some(text.replace(FIELD, &named(path, k)));
    }
    // An object whose schema has fields: the fault is one of them.
    if let (Some(Value::Object(inner)), Some(sub)) = (obj.get(k), fields_of(root, &node["properties"][k.as_str()]))
        && path.len() < MAX_DEPTH
    {
        path.push(k.clone());
        let nested = explain_at(root, sub, inner, path, text, at_fault);
        path.pop();
        if nested.is_some() {
            return nested;
        }
    }
    Some(format!("{} must be {}", named(path, k), kind(root, node, k).1))
}

/// Field `f` of the object at `path`, in backquotes: `` `set.shield` ``.
fn named(path: &[String], f: &str) -> String {
    match path.is_empty() {
        true => format!("`{f}`"),
        false => format!("`{}.{f}`", path.join(".")),
    }
}

/// The object schema with fields that sub-schema `s` is (or one of its alternatives is).
fn fields_of<'a>(root: &'a Value, s: &'a Value) -> Option<&'a Value> {
    let s = resolve(root, s);
    if s["properties"].is_object() {
        return Some(s);
    }
    ["anyOf", "oneOf"].iter().filter_map(|k| s[*k].as_array()).flatten().map(|a| resolve(root, a)).find(|a| a["properties"].is_object())
}

/// The name in backquotes right after `prefix` in `text`.
fn quoted_after<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.strip_prefix(prefix)?.split('`').next()
}

/// What field `name` of the object schema `node` is, as (a noun, a phrase): ("hex id", "a hex id").
fn kind(root: &Value, node: &Value, name: &str) -> (String, String) {
    let field = resolve(root, &node["properties"][name]);
    let (k, nullable) = describe(root, field);
    match nullable {
        true => (format!("{}, or null", k.0), format!("{}, or null", k.1)),
        false => k,
    }
}

/// The kind of sub-schema `s`, and whether it may be `null`.
fn describe(root: &Value, s: &Value) -> ((String, String), bool) {
    let types: Vec<&str> = match &s["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let mut nullable = types.contains(&"null");
    for key in ["anyOf", "oneOf"] {
        if let Some(alts) = s[key].as_array() {
            nullable |= alts.iter().any(|a| a["type"] == "null");
            let words: Vec<&Value> = alts.iter().filter(|a| a["type"] != "null").map(|a| resolve(root, a)).collect();
            let consts: Option<Vec<String>> = words.iter().map(|a| a.get("const").map(Value::to_string)).collect();
            if let Some(consts) = consts.filter(|c| !c.is_empty()) {
                let one = format!("one of {}", consts.join(", "));
                return ((one.clone(), one), nullable);
            }
            if let Some(a) = alts.iter().find(|a| a["type"] != "null") {
                return (describe(root, resolve(root, a)).0, nullable);
            }
        }
    }
    let pair = |n: &str, p: &str| (n.to_string(), p.to_string());
    // The words of a set that also takes a name of the person's own are its examples ([`Words::OPEN`]).
    let k = if let Some(words) = s["enum"].as_array().or_else(|| s["examples"].as_array()) {
        let words: Vec<String> = words.iter().filter(|w| !w.is_null()).map(Value::to_string).collect();
        (format!("one of {}", words.join(", ")), format!("one of {}", words.join(", ")))
    } else if let Some(named) = Named::of(s) {
        match named {
            Named::Device | Named::DeviceOrHalf | Named::Cable => pair("tag or hex id", "a tag or a hex id"),
            Named::Point => pair("pin name or hex id", "a pin name (-K01:A1) or a hex id"),
            Named::Image => pair("image name or hex id", "an image's name or a hex id"),
            Named::Attachment => pair("test name or hex id", "the name of a test in the project or a hex id"),
            Named::Wire => pair("wire number or hex id", "a wire number or a hex id"),
        }
    } else if s["format"] == "hex-id" {
        pair("hex id", "a hex id")
    } else if s["format"] == "point" {
        pair("point [x, y]", "a point [x, y]")
    } else if types.contains(&"array") {
        let (item, _) = describe(root, resolve(root, &s["items"]));
        (format!("list of {}s", item.0), format!("a list of {}s", item.0))
    } else if types.contains(&"boolean") {
        pair("true or false", "true or false")
    } else if types.contains(&"integer") {
        pair("whole number", "a whole number")
    } else if types.contains(&"number") {
        pair("number", "a number")
    } else if types.contains(&"string") {
        pair("text", "text")
    } else if types.contains(&"object") {
        pair("object", "an object")
    } else {
        pair("value", "a value")
    };
    (k, nullable)
}

/// The JSON Schema of the parameters `P` as a caller may give them: [`schema`], where a device, connection
/// point, cable or wire may also be its printed name ([`crate::commands::names`]), so its text need not be an ID.
pub fn params_schema<P: JsonSchema>() -> Value {
    fn open(s: &mut Value) {
        let named = Named::of(s).is_some();
        match s {
            Value::Object(o) => {
                if named {
                    o.remove("pattern");
                    o.remove("format");
                }
                o.values_mut().for_each(open);
            }
            Value::Array(a) => a.iter_mut().for_each(open),
            _ => {}
        }
    }
    let mut s = schema::<P>();
    open(&mut s);
    s
}

/// A command's parameters in one line, read from the JSON Schema of its params struct: the fields
/// (required ones first; `?` marks an optional one) with their kinds and the words of a closed set,
/// then the struct's description (the summary and its notes), then each field's description.
///
/// For example: ``{cable: hex id, view?: "traditional"|"fan"} How a cable is drawn. `cable`: The cable.``
pub fn help(schema: &Value) -> String {
    let props = schema["properties"].as_object();
    let required: Vec<&str> = schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut names: Vec<&str> = required.iter().copied().filter(|n| props.is_some_and(|p| p.contains_key(*n))).collect();
    names.extend(props.into_iter().flatten().map(|(k, _)| k.as_str()).filter(|k| !required.contains(k)));
    let fields: Vec<String> = names
        .iter()
        .map(|n| {
            let field = &schema["properties"][*n];
            match required.contains(n) {
                true if describe(schema, resolve(schema, field)).1 => format!("{n}: {} | null", shape(schema, field, true)),
                true => format!("{n}: {}", shape(schema, field, true)),
                false => format!("{n}?: {}", shape(schema, field, true)),
            }
        })
        .collect();
    let mut out = format!("{{{}}}", fields.join(", "));
    if let Some(d) = schema["description"].as_str().map(flat).filter(|d| !d.is_empty()) {
        out.push(' ');
        out.push_str(&d);
    }
    for n in &names {
        if let Some(d) = schema["properties"][*n]["description"].as_str().map(flat).filter(|d| !d.is_empty()) {
            out.push_str(&format!(" `{n}`: {d}"));
        }
    }
    out
}

/// Sub-schema `s` in the words of [`help`]: a closed set's words, an object's fields (one level
/// down, when `open`) or a map's values, a list of what it holds, or the kind's noun, with its
/// bounds.
fn shape(root: &Value, s: &Value, open: bool) -> String {
    let s = resolve(root, s);
    let words = |alts: &[Value]| -> Option<String> {
        let w: Option<Vec<String>> = alts.iter().filter(|a| !a.is_null()).map(|a| a.get("const").map(Value::to_string)).collect();
        w.filter(|w| !w.is_empty()).map(|w| w.join("|"))
    };
    if let Some(e) = s["enum"]
        .as_array()
        .or_else(|| s["examples"].as_array())
        .and_then(|e| words(&e.iter().map(|w| serde_json::json!({"const": w})).collect::<Vec<_>>()))
    {
        return e;
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(alts) = s[key].as_array() {
            let alts: Vec<Value> = alts.iter().map(|a| resolve(root, a).clone()).filter(|a| a["type"] != "null").collect();
            if let Some(w) = words(&alts) {
                return w;
            }
            let mut kinds: Vec<String> = Vec::new();
            for a in &alts {
                let k = shape(root, a, open);
                if !kinds.contains(&k) {
                    kinds.push(k);
                }
            }
            return kinds.join(" | ");
        }
    }
    let types: Vec<&str> = match &s["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(a) => a.iter().filter_map(Value::as_str).filter(|t| *t != "null").collect(),
        _ => Vec::new(),
    };
    if s.get("format").is_none() && types == ["object"] {
        if let Some(p) = s["properties"].as_object().filter(|_| open) {
            let req: Vec<&str> = s["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let f: Vec<String> = p.keys().map(|k| format!("{k}{}", if req.contains(&k.as_str()) { "" } else { "?" })).collect();
            return format!("{{{}}}", f.join(", "));
        }
        if s["additionalProperties"].is_object() {
            return format!("{{key: {}}}", shape(root, &s["additionalProperties"], false));
        }
    }
    if s.get("format").is_none() && types == ["array"] {
        let item = shape(root, &s["items"], open);
        // A noun is said in the plural; words, objects and alternatives as they are.
        let item = match item.strip_suffix(" [x, y]") {
            Some(noun) if !noun.contains(['{', '|', '"', '(']) => format!("{noun}s [x, y]"),
            _ if !item.contains(['{', '|', '"', '(', '[']) && !item.contains(" or ") => format!("{item}s"),
            _ => item,
        };
        let (lo, hi) = (s["minItems"].as_u64().unwrap_or(0), s["maxItems"].as_u64());
        return match hi {
            Some(hi) if hi == lo => format!("list of {hi} {item}"),
            Some(hi) if lo == 0 => format!("list of {item} (at most {hi})"),
            Some(hi) => format!("list of {item} ({lo}\u{2013}{hi})"),
            None if lo > 0 => format!("list of {item} (at least {lo})"),
            None => format!("list of {item}"),
        };
    }
    let noun = describe(root, s).0.0;
    // An unsigned whole number's minimum 0 says nothing.
    let lo = s["minimum"].as_f64().filter(|lo| *lo != 0.0 || types != ["integer"]);
    match (types.as_slice(), lo, s["maximum"].as_f64()) {
        (["integer"] | ["number"], Some(a), Some(b)) => format!("{noun} {a}\u{2013}{b}"),
        (["integer"] | ["number"], Some(a), None) => format!("{noun} \u{2265} {a}"),
        (["integer"] | ["number"], None, Some(b)) => format!("{noun} \u{2264} {b}"),
        _ => noun,
    }
}

/// `doc` on one line: runs of white space as one space, rustdoc links as plain code.
fn flat(doc: &str) -> String {
    doc.split_whitespace().collect::<Vec<_>>().join(" ").replace("[`", "`").replace("`]", "`")
}

/// What an ID parameter may be named by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Named {
    Device,
    DeviceOrHalf,
    Point,
    Image,
    Attachment,
    Cable,
    Wire,
}

impl Named {
    /// What schema `s` is the ID of, when that has a printed name.
    pub(crate) fn of(s: &Value) -> Option<Named> {
        match s[ecad_model::naming::id::OBJECT].as_str()? {
            "DeviceId" => Some(Named::Device),
            "DeviceOrHalf" => Some(Named::DeviceOrHalf),
            "ConnectionPointId" => Some(Named::Point),
            "ImageId" => Some(Named::Image),
            "AttachmentId" => Some(Named::Attachment),
            "CableId" => Some(Named::Cable),
            "WireId" => Some(Named::Wire),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::input::{Bounded, Point, TextOrNumber, nullable};
    use ecad_model::WireId;
    use serde::Deserialize;
    use serde_json::json;

    #[derive(Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct P {
        wire: WireId,
        #[serde(default)]
        at: Option<Point>,
        #[serde(default)]
        many: Option<Bounded<WireId, 0, 2>>,
        #[serde(default)]
        on: Option<bool>,
        #[serde(default, deserialize_with = "nullable")]
        value: Option<Option<String>>,
        #[serde(default)]
        set: Option<Set>,
    }

    #[derive(Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct Set {
        name: String,
        #[serde(default)]
        on: Option<bool>,
    }

    fn says(v: Value) -> Option<String> {
        parse::<P>(&v).err().map(|e| e.to_string())
    }

    #[test]
    fn input_refusals_are_uniform() {
        let rows = [
            (json!({}), "`wire` (wire number or hex id) is required"),
            (Value::Null, "`wire` (wire number or hex id) is required"),
            (json!([1, 2, 3]), NOT_AN_OBJECT),
            (json!("x"), NOT_AN_OBJECT),
            (json!(5), NOT_AN_OBJECT),
            (json!({"wire": 5}), "`wire` must be a wire number or a hex id"),
            (json!({"wire": "zz"}), "`wire` must be a wire number or a hex id"),
            (json!({"wire": "00000000000000000000000000000001", "at": "here"}), "`at` must be a point [x, y], or null"),
            (json!({"wire": "00000000000000000000000000000001", "on": 1}), "`on` must be true or false, or null"),
            (json!({"wire": "00000000000000000000000000000001", "value": 1}), "`value` must be text, or null"),
            (
                json!({"wire": "00000000000000000000000000000001", "many": ["00000000000000000000000000000001", "00000000000000000000000000000002", "00000000000000000000000000000003"]}),
                "`many` takes at most 2 entries",
            ),
            (json!({"wire": "00000000000000000000000000000001", "many": ["x"]}), "`many` must be a list of wire number or hex ids, or null"),
            (
                json!({"wire": "00000000000000000000000000000001", "colour": 1}),
                "`colour` is not a parameter of this command; it takes `at`, `many`, `on`, `set`, `value`, `wire`",
            ),
            (json!({"wire": "00000000000000000000000000000001", "set": 1}), "`set` must be an object, or null"),
            (json!({"wire": "00000000000000000000000000000001", "set": {}}), "`set.name` (text) is required"),
            (json!({"wire": "00000000000000000000000000000001", "set": {"name": "a", "on": "yes"}}), "`set.on` must be true or false, or null"),
            (
                json!({"wire": "00000000000000000000000000000001", "set": {"name": "a", "colour": 1}}),
                "`set.colour` is not a field of `set`; it takes `name`, `on`",
            ),
        ];
        for (v, want) in rows {
            assert_eq!(says(v.clone()).as_deref(), Some(want), "{v}");
        }
    }

    #[test]
    fn a_long_unknown_name_is_cut() {
        let mut o = Map::new();
        o.insert("wire".into(), json!("00000000000000000000000000000001"));
        o.insert("y".repeat(10_000), json!(1));
        let e = says(Value::Object(o)).unwrap_or_default();
        assert!(e.starts_with(&format!("`{}\u{2026}` is not a parameter", "y".repeat(MAX_NAME_SHOWN))), "{e}");
        assert!(e.chars().count() < 200, "{e}");
    }

    #[test]
    fn text_or_number_reads_both_as_text() {
        #[derive(Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        struct Q {
            #[serde(default)]
            slot: Option<TextOrNumber>,
        }
        let read = |v: Value| parse::<Q>(&v).map(|q| q.slot.map(|s| s.text())).map_err(|e| e.to_string());
        assert_eq!(read(json!({"slot": 3})), Ok(Some("3".into())));
        assert_eq!(read(json!({"slot": "03"})), Ok(Some("03".into())));
        assert_eq!(read(json!({"slot": 2.5})), Ok(Some("2.5".into())));
        assert_eq!(read(json!({"slot": null})), Ok(None));
        assert_eq!(read(json!({"slot": true})), Err("`slot` must be text, or null".into()));
    }

    #[test]
    fn null_and_absent_differ() {
        let p = parse::<P>(&json!({"wire": "00000000000000000000000000000001", "value": null})).ok().map(|p| p.value);
        assert_eq!(p, Some(Some(None)));
        let p = parse::<P>(&json!({"wire": "00000000000000000000000000000001"})).ok().map(|p| p.value);
        assert_eq!(p, Some(None));
    }
}

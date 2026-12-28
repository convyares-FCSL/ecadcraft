//! ecad-text-macros: `tr!`, a message read by its id, checked while the calling crate compiles, and `en!`, a
//! message's English kept as data (a table's column title) and translated where it is shown.
//!
//! `tr!("devices.panel.title")` is the message's text in the language shown;
//! `tr!("pages.count", n = pages.len())` fills its placeholders. The id must be in the calling crate's
//! English catalog (`locales/en.json`, or the `"en"` part of a file in `locales/pending/`), and the names
//! given must be exactly the message's `{placeholders}`. A plural message (`{"one": …, "other": …}`) takes
//! `n`, which also picks the form. Anything else stops the build at the call, naming the nearest id.
//!
//! The expansion calls the calling crate's `text` module (`crate::text::by_id`, `format_id`,
//! `plural_id` and `count_of`), so the macro serves the crate that holds the catalog. Only English is
//! read here: a translation that lacks a message falls back to English and is reported by
//! `cargo xtask i18n`.
//!
//! A proc macro is not told when a file it read changes, so the calling crate tracks the catalog itself:
//! `ecad-app` embeds `en.json` with `include_str!` and its `build.rs` names `locales/` with
//! `rerun-if-changed`, so editing the catalog or a pending file rebuilds it and checks every `tr!` again.
//!
//! This crate knows nothing of ECAD: no ECAD crate, no UI toolkit; only the catalog files. Its own
//! `locales/en.json` is a small example catalog for the examples below, which run as doctests.
//!
//! ```
//! use ecad_text_macros::tr;
//! # mod text {
//! #     pub fn by_id(id: &str) -> &str { id }
//! #     pub fn format_id(id: &str, _: &[(&str, String)]) -> String { id.to_string() }
//! #     pub fn plural_id(id: &str, _: u64, _: &[(&str, String)]) -> String { id.to_string() }
//! #     pub fn count_of<T: Copy + TryInto<u64>>(n: &T) -> u64 { (*n).try_into().unwrap_or(0) }
//! # }
//! # fn main() {
//! let _ = tr!("example.title");
//! let _ = tr!("example.greeting", name = "Ada");
//! let _ = tr!("example.files", n = 3usize);
//! # }
//! ```
//!
//! An id the catalog lacks stops the build:
//!
//! ```compile_fail
//! use ecad_text_macros::tr;
//! # mod text {
//! #     pub fn by_id(id: &str) -> &str { id }
//! #     pub fn format_id(id: &str, _: &[(&str, String)]) -> String { id.to_string() }
//! #     pub fn plural_id(id: &str, _: u64, _: &[(&str, String)]) -> String { id.to_string() }
//! #     pub fn count_of<T: Copy + TryInto<u64>>(n: &T) -> u64 { (*n).try_into().unwrap_or(0) }
//! # }
//! # fn main() {
//! let _ = tr!("example.titel");
//! # }
//! ```
//!
//! So does a placeholder name the message does not have:
//!
//! ```compile_fail
//! use ecad_text_macros::tr;
//! # mod text {
//! #     pub fn by_id(id: &str) -> &str { id }
//! #     pub fn format_id(id: &str, _: &[(&str, String)]) -> String { id.to_string() }
//! #     pub fn plural_id(id: &str, _: u64, _: &[(&str, String)]) -> String { id.to_string() }
//! #     pub fn count_of<T: Copy + TryInto<u64>>(n: &T) -> u64 { (*n).try_into().unwrap_or(0) }
//! # }
//! # fn main() {
//! let _ = tr!("example.greeting", who = "Ada");
//! # }
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

use proc_macro::{Delimiter, Group, Literal, Punct, Spacing, Span, TokenStream, TokenTree};
use serde_json::Value;

/// An English message: the `{placeholders}` it takes, whether it is a plural (it then takes `n`), and its text
/// when it is not one.
struct Message {
    names: BTreeSet<String>,
    plural: bool,
    text: Option<String>,
}

/// The `{name}` placeholders in `text`.
fn placeholders(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(n, _)| n.to_string()))
}

fn message(v: &Value) -> Option<Message> {
    match v {
        Value::String(s) => Some(Message { names: placeholders(s).collect(), plural: false, text: Some(s.clone()) }),
        Value::Object(forms) => {
            let mut names: BTreeSet<String> = forms.values().filter_map(Value::as_str).flat_map(placeholders).collect();
            names.insert("n".to_string());
            Some(Message { names, plural: true, text: None })
        }
        _ => None,
    }
}

/// Why the English catalog could not be read.
#[derive(Debug)]
enum CatalogError {
    NoManifestDir(std::env::VarError),
    Read { path: String, source: std::io::Error },
    Parse { path: String, source: serde_json::Error },
    NotAnObject { path: String },
    BadMessage { path: String, id: String },
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::NoManifestDir(e) => write!(f, "CARGO_MANIFEST_DIR: {e}"),
            CatalogError::Read { path, source } => write!(f, "{path}: {source}"),
            CatalogError::Parse { path, source } => write!(f, "{path}: {source}"),
            CatalogError::NotAnObject { path } => write!(f, "{path}: not an object of id → text"),
            CatalogError::BadMessage { path, id } => write!(f, "{path}: {id} is neither a text nor {{one, other}}"),
        }
    }
}

/// The calling crate's English messages: `locales/en.json` and the `"en"` part of each pending file.
fn read_catalog(dir: &Path) -> Result<BTreeMap<String, Message>, CatalogError> {
    let mut out = BTreeMap::new();
    let shown = |path: &Path| path.display().to_string();
    let mut add = |path: &Path, v: &Value| -> Result<(), CatalogError> {
        let map = v.as_object().ok_or_else(|| CatalogError::NotAnObject { path: shown(path) })?;
        for (id, m) in map {
            let m = message(m).ok_or_else(|| CatalogError::BadMessage { path: shown(path), id: id.clone() })?;
            out.insert(id.clone(), m);
        }
        Ok(())
    };
    let read = |path: &Path| -> Result<Value, CatalogError> {
        let text = std::fs::read_to_string(path).map_err(|source| CatalogError::Read { path: shown(path), source })?;
        serde_json::from_str(&text).map_err(|source| CatalogError::Parse { path: shown(path), source })
    };
    let en = dir.join("en.json");
    add(&en, &read(&en)?)?;
    if let Ok(entries) = std::fs::read_dir(dir.join("pending")) {
        let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        files.sort();
        for f in files {
            if let Some(en) = read(&f)?.get("en") {
                add(&f, en)?;
            }
        }
    }
    Ok(out)
}

fn catalog() -> &'static Result<BTreeMap<String, Message>, CatalogError> {
    static CATALOG: OnceLock<Result<BTreeMap<String, Message>, CatalogError>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let dir = std::env::var("CARGO_MANIFEST_DIR").map_err(CatalogError::NoManifestDir)?;
        read_catalog(&Path::new(&dir).join("locales"))
    })
}

/// The edit distance between `a` and `b`, for the nearest id.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// A build error at `span`.
struct Fail(String, Span);

/// One `name = expression` argument.
struct Arg {
    name: String,
    span: Span,
    expr: TokenStream,
}

/// The id (a plain string literal) and the arguments of a `tr!` call.
fn parse(input: TokenStream) -> Result<(String, Span, Vec<Arg>), Fail> {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let mut parts = tokens.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ','));
    let first = parts.next().unwrap_or_default();
    let (id, span) = match first {
        [TokenTree::Literal(l)] => {
            let s = l.to_string();
            match s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                Some(id) if !id.contains('\\') => (id.to_string(), l.span()),
                _ => return Err(Fail("tr! takes the message id as a plain string literal".to_string(), l.span())),
            }
        }
        _ => return Err(Fail("tr! takes the message id first: tr!(\"area.name\", name = value, …)".to_string(), Span::call_site())),
    };
    let mut args = Vec::new();
    for part in parts {
        match part {
            [] => {}
            [TokenTree::Ident(name), TokenTree::Punct(eq), expr @ ..] if eq.as_char() == '=' && !expr.is_empty() => {
                args.push(Arg { name: name.to_string(), span: name.span(), expr: expr.iter().cloned().collect() })
            }
            other => {
                let span = other.first().map_or(span, TokenTree::span);
                return Err(Fail("each value is given as name = expression".to_string(), span));
            }
        }
    }
    Ok((id, span, args))
}

fn path(text: &str) -> TokenStream {
    text.parse().unwrap_or_default()
}

fn punct(c: char) -> TokenTree {
    TokenTree::Punct(Punct::new(c, Spacing::Alone))
}

fn group(d: Delimiter, inner: TokenStream) -> TokenTree {
    TokenTree::Group(Group::new(d, inner))
}

/// `&[("name", ToString::to_string(&(value))), …]`, with `n` read from `n_var` when given.
fn values(args: &[Arg], n_var: Option<&str>) -> TokenStream {
    let mut list = TokenStream::new();
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            list.extend([punct(',')]);
        }
        let value: TokenStream = match n_var.filter(|_| a.name == "n") {
            Some(var) => path(var),
            None => [punct('&'), group(Delimiter::Parenthesis, a.expr.clone())].into_iter().collect(),
        };
        let mut tuple = TokenStream::from(TokenTree::Literal(Literal::string(&a.name)));
        tuple.extend([punct(',')]);
        tuple.extend(path("::std::string::ToString::to_string"));
        tuple.extend([group(Delimiter::Parenthesis, value)]);
        list.extend([group(Delimiter::Parenthesis, tuple)]);
    }
    [punct('&'), group(Delimiter::Bracket, list)].into_iter().collect()
}

fn expand(input: TokenStream) -> Result<TokenStream, Fail> {
    let (id, span, args) = parse(input)?;
    let catalog = catalog().as_ref().map_err(|e| Fail(format!("tr!: the English catalog: {e}"), span))?;
    let Some(m) = catalog.get(&id) else {
        let near = catalog.keys().min_by_key(|k| distance(k, &id)).map_or(String::new(), |k| format!("; nearest: \"{k}\""));
        return Err(Fail(format!("no message \"{id}\" in locales/en.json or locales/pending{near}"), span));
    };
    let mut given = BTreeSet::new();
    for a in &args {
        if !m.names.contains(&a.name) {
            return Err(Fail(format!("\"{id}\" has no placeholder {{{}}}", a.name), a.span));
        }
        if !given.insert(a.name.clone()) {
            return Err(Fail(format!("{} is given twice", a.name), a.span));
        }
    }
    if let Some(missing) = m.names.iter().find(|n| !given.contains(*n)) {
        return Err(Fail(format!("\"{id}\" needs a value for {{{missing}}}"), span));
    }
    let id_lit = TokenTree::Literal(Literal::string(&id));
    let out = if m.plural {
        // `n` is read once: it picks the form and fills `{n}`.
        let n = args.iter().find(|a| a.name == "n").map(|a| a.expr.clone()).unwrap_or_default();
        let mut body = path("let __ecad_tr_n =");
        body.extend([punct('&'), group(Delimiter::Parenthesis, n), punct(';')]);
        body.extend(path("crate::text::plural_id"));
        let mut call = TokenStream::from(id_lit);
        call.extend([punct(',')]);
        call.extend(path("crate::text::count_of(__ecad_tr_n)"));
        call.extend([punct(',')]);
        call.extend(values(&args, Some("__ecad_tr_n")));
        body.extend([group(Delimiter::Parenthesis, call)]);
        TokenStream::from(group(Delimiter::Brace, body))
    } else if args.is_empty() {
        let mut out = path("crate::text::by_id");
        out.extend([group(Delimiter::Parenthesis, TokenStream::from(id_lit))]);
        out
    } else {
        let mut out = path("crate::text::format_id");
        let mut call = TokenStream::from(id_lit);
        call.extend([punct(',')]);
        call.extend(values(&args, None));
        out.extend([group(Delimiter::Parenthesis, call)]);
        out
    };
    Ok(out)
}

/// The message `id` in the language shown, its `{placeholders}` filled from `name = value` pairs; see
/// the crate docs.
#[proc_macro]
pub fn tr(input: TokenStream) -> TokenStream {
    match expand(input) {
        Ok(out) => out,
        Err(Fail(msg, span)) => {
            let mut lit = Literal::string(&msg);
            lit.set_span(span);
            let mut out = path("::core::compile_error!");
            out.extend([group(Delimiter::Parenthesis, TokenStream::from(TokenTree::Literal(lit)))]);
            out.into_iter()
                .map(|mut t| {
                    t.set_span(span);
                    t
                })
                .collect()
        }
    }
}

/// The English of message `id` as a string literal, checked as `tr!` checks its id: for English kept as data and
/// translated where it is shown (a table's column title, which the table reads in the language shown each
/// time it is drawn). A message with placeholders or plural forms is refused: it has no one English text.
///
/// ```
/// use ecad_text_macros::en;
/// assert_eq!(en!("example.title"), "Example");
/// ```
///
/// ```compile_fail
/// use ecad_text_macros::en;
/// let _ = en!("example.titel");
/// ```
#[proc_macro]
pub fn en(input: TokenStream) -> TokenStream {
    let english = parse(input).and_then(|(id, span, args)| {
        if let Some(a) = args.first() {
            return Err(Fail("en! takes the message id alone".to_string(), a.span));
        }
        let catalog = catalog().as_ref().map_err(|e| Fail(format!("en!: the English catalog: {e}"), span))?;
        let Some(m) = catalog.get(&id) else {
            let near = catalog.keys().min_by_key(|k| distance(k, &id)).map_or(String::new(), |k| format!("; nearest: \"{k}\""));
            return Err(Fail(format!("no message \"{id}\" in locales/en.json or locales/pending{near}"), span));
        };
        match &m.text {
            Some(t) if m.names.is_empty() => Ok((t.clone(), span)),
            _ => Err(Fail(format!("\"{id}\" has placeholders or plural forms: use tr!"), span)),
        }
    });
    match english {
        Ok((text, span)) => {
            let mut lit = Literal::string(&text);
            lit.set_span(span);
            TokenStream::from(TokenTree::Literal(lit))
        }
        Err(Fail(msg, span)) => {
            let mut lit = Literal::string(&msg);
            lit.set_span(span);
            let mut out = path("::core::compile_error!");
            out.extend([group(Delimiter::Parenthesis, TokenStream::from(TokenTree::Literal(lit)))]);
            out.into_iter()
                .map(|mut t| {
                    t.set_span(span);
                    t
                })
                .collect()
        }
    }
}

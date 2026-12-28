//! On-screen text in the language the app shows. The English text is its own key: a widget passes
//! `t(ctx, "Search")`, and the app's translator, installed once in the egui context ([`install`]),
//! looks it up. With none installed (tests, the gallery) the English is shown as written.
//!
//! The translator lives in the context, not in the process, so two contexts (two test harnesses) never
//! share one. This crate holds no catalog and no language: the app passes the page view's display-time
//! lookup and its plural rule, which own both.

/// A display-time lookup: the English text in, the text to show out.
pub type Lookup = for<'a> fn(&'a str) -> &'a str;

/// A count in words: `n`, the English for one and for more, with `{n}` in each; the text to show out.
pub type Count = fn(u64, &str, &str) -> String;

#[derive(Clone, Copy)]
struct Translator {
    lookup: Lookup,
    count: Count,
}

fn id() -> egui::Id {
    egui::Id::unique("ecad_widgets::i18n")
}

fn translator(ctx: &egui::Context) -> Option<Translator> {
    ctx.data(|d| d.get_temp::<Translator>(id()))
}

/// Install `lookup` and `count` as this context's translator. The app does it once, before the first frame.
pub fn install(ctx: &egui::Context, lookup: Lookup, count: Count) {
    ctx.data_mut(|d| d.insert_temp(id(), Translator { lookup, count }));
}

/// `source` in the language shown; `source` itself when no translator is installed or it has none.
pub fn t<'a>(ctx: &egui::Context, source: &'a str) -> &'a str {
    match translator(ctx) {
        Some(tr) => (tr.lookup)(source),
        None => source,
    }
}

/// `source` translated, then each `{name}` replaced by its value. A value is inserted as it is, never
/// looked up or replaced again; a `{name}` without a value is left as written.
pub fn format(ctx: &egui::Context, source: &str, values: &[(&str, String)]) -> String {
    fill(t(ctx, source), values)
}

/// `n` in words, in the plural form the language shown needs: `count(ctx, 3, "{n} row", "{n} rows")`.
/// With no translator installed, `one` for 1 and `other` for any other number.
pub fn count(ctx: &egui::Context, n: u64, one: &str, other: &str) -> String {
    match translator(ctx) {
        Some(tr) => (tr.count)(n, one, other),
        None => fill(if n == 1 { one } else { other }, &[("n", n.to_string())]),
    }
}

/// `text` with each `{name}` replaced by its value once; an unknown `{name}` and an unclosed `{` stay.
fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, tail)) = rest.split_once('{') {
        out.push_str(before);
        match tail.split_once('}') {
            Some((name, after)) => {
                match values.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = after;
            }
            None => {
                out.push('{');
                rest = tail;
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

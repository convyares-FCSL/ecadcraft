//! The notes and texts drawn on the pages: one changed (`modifytext`), and words found and replaced in all of them
//! (`findtext`, `replacetext`).
//!
//! # Semantics
//! - A text drawn on a page belongs to no device, wire or cable. Tags, wire numbers and every other text ECAD writes are left
//!   out: they follow from the project.
//! - Upper and lower case count as the same unless asked for. A replacement that leaves a text empty takes the text away.
//! - A replacement is one step, on however many pages.

use std::collections::BTreeSet;
use std::ops::Range;

use ecad_model::document::book::page_number;
use ecad_model::look::{TextKind, TextStyle};
use ecad_model::registry::Scope;
use ecad_model::{Document, Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, TextHAlign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::CmdError;
use crate::commands::input::Point;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};

/// The most characters a text holds.
const MOST: usize = 100_000;

/// The text of `item`, when it is one drawn on a page.
fn words_of<'a>(doc: &Document, id: ItemId, item: &'a Item) -> Option<&'a str> {
    match &item.kind {
        ItemKind::Primitive(Primitive::Text { value, .. }) if doc.representation_of_item(id).is_none() => Some(value),
        _ => None,
    }
}

fn with_words(item: &Item, words: String) -> Item {
    let mut after = item.clone();
    if let ItemKind::Primitive(Primitive::Text { value, .. }) = &mut after.kind {
        *value = words;
    }
    after
}

/// `item` changed to `after`, or taken away when it says nothing any more.
fn change(id: ItemId, before: &Item, after: Item) -> Op {
    match &after.kind {
        ItemKind::Primitive(Primitive::Text { value, .. }) if value.trim().is_empty() => Op::RemoveItem { id, item: before.clone() },
        _ => Op::ModifyItem { id, before: before.clone(), after },
    }
}

// ---------------------------------------------------------------------------------------------
// modifytext

/// Changes a note or a text drawn on a page: what it says, its height, where it is, its width and its alignment.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModifytextParams {
    /// The text (`findtext` gives its id).
    pub text: ItemId,
    /// What it says; `\n` starts a new line. Empty: the text is taken away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    /// Its place in mm: the start, the middle or the end of its lines, as they are aligned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// The height of its letters in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// The width in mm at which its lines wrap; 0: they do not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// How its lines are aligned. The text stays in its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub align: Option<TextHAlign>,
}

/// The text as it is now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ModifytextReply {
    pub text: ItemId,
    /// Whether anything changed.
    pub changed: bool,
}
impl Reply for ModifytextReply {}

/// `modifytext`: one text changed.
pub enum Modifytext {}
impl Request for Modifytext {
    const ID: &'static str = "modifytext";
    type Params = ModifytextParams;
    type Reply = ModifytextReply;
}

impl Generic for Modifytext {
    const TITLE: &'static str = "Change Text";
    const PAGES: Pages = Pages::Any;

    fn run(p: ModifytextParams, cx: &mut Cx<'_>) -> Result<Outcome<ModifytextReply>, CmdError> {
        let not_one = || CmdError::refused("That is not a text drawn on a page. A tag or a wire number is changed on its device or wire.");
        let before = cx.doc.items().get(&p.text).ok_or_else(not_one)?;
        words_of(cx.doc, p.text, before).ok_or_else(not_one)?;
        let mut after = before.clone();
        let ItemKind::Primitive(Primitive::Text { at, height, rotation, value, halign, width, .. }) = &mut after.kind else {
            return Err(not_one());
        };
        if let Some(says) = p.says {
            if says.chars().count() > MOST {
                return Err(CmdError::refused(format!("A text holds at most {MOST} characters.")));
            }
            *value = says.replace("\r\n", "\n").replace('\r', "\n");
        }
        let length = |v: f64, what: &str| match v {
            v if v.is_finite() && v > 0.0 => Ok(v),
            _ => Err(CmdError::refused(format!("The {what} is a length in mm, more than 0."))),
        };
        if let Some(h) = p.height {
            *height = length(h, "height")?;
        }
        if let Some(w) = p.width {
            *width = if w == 0.0 { None } else { Some(length(w, "width")?) };
        }
        if let Some(Point(to)) = p.at {
            *at = to;
        }
        if let Some(to) = p.align.filter(|to| to != halign) {
            let style = TextStyle { height: *height, ..cx.look.style(cx.doc, TextKind::Free, Scope::project()) };
            let widest = || value.lines().map(|l| cx.look.width(cx.doc, TextKind::Free, style, l)).fold(0.0, f64::max);
            let wide = width.unwrap_or_else(widest);
            let share = |a: TextHAlign| match a {
                TextHAlign::Left => 0.0,
                TextHAlign::Center => 0.5,
                TextHAlign::Right => 1.0,
            };
            let by = (share(to) - share(*halign)) * wide;
            *at = Pt::new(at.x + by * rotation.0.cos(), at.y + by * rotation.0.sin());
            *halign = to;
        }
        let changed = after != *before;
        let ops = if changed { vec![change(p.text, before, after)] } else { Vec::new() };
        Ok(Outcome::edit_if_any("Change text", ops, ModifytextReply { text: p.text, changed }))
    }
}

// ---------------------------------------------------------------------------------------------
// findtext, replacetext

/// Finds words in the notes and texts drawn on the pages, page by page. With `replace` it also says what each text would
/// read then; nothing is changed (see `replacetext`).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FindtextParams {
    /// The words looked for.
    pub find: String,
    /// The words that would take their place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<String>,
    /// Upper and lower case differ (default: they do not).
    #[serde(default)]
    pub match_case: bool,
    /// Only whole words (default: also parts of words).
    #[serde(default)]
    pub whole_word: bool,
    /// One page (default: every page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// A text with the words in it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FoundText {
    pub text: ItemId,
    pub page: PageId,
    /// The page's number.
    pub number: String,
    /// The field of the sheet it is in, such as `B3`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub at: Point,
    pub says: String,
    /// What it would say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// How many times the words are in it.
    pub count: usize,
}

/// The texts found, in page order.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
pub struct FindtextReply {
    pub texts: Vec<FoundText>,
    /// How many times the words were found.
    pub total: usize,
}
impl Reply for FindtextReply {}

/// `findtext`: words in the texts on the pages.
pub enum Findtext {}
impl Request for Findtext {
    const ID: &'static str = "findtext";
    type Params = FindtextParams;
    type Reply = FindtextReply;
}

impl Generic for Findtext {
    const TITLE: &'static str = "Find Text";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: FindtextParams, cx: &mut Cx<'_>) -> Result<Outcome<FindtextReply>, CmdError> {
        found(cx.doc, &p).map(Outcome::answer)
    }
}

/// Replaces words in the notes and texts drawn on the pages, in one step. `findtext` with the same words shows beforehand
/// what changes.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct ReplacetextParams {
    /// The words looked for.
    pub find: String,
    /// The words that take their place; empty takes them out.
    pub replace: String,
    /// Upper and lower case differ (default: they do not).
    #[serde(default)]
    pub match_case: bool,
    /// Only whole words (default: also parts of words).
    #[serde(default)]
    pub whole_word: bool,
    /// One page (default: every page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Only these texts (default: every text with the words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texts: Option<BTreeSet<ItemId>>,
}

/// What was replaced.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ReplacetextReply {
    /// The texts changed, as they were and as they are.
    pub texts: Vec<FoundText>,
    /// How many times the words were replaced.
    pub total: usize,
    pub message: String,
}
impl Reply for ReplacetextReply {}

/// `replacetext`: words replaced in the texts on the pages.
pub enum Replacetext {}
impl Request for Replacetext {
    const ID: &'static str = "replacetext";
    type Params = ReplacetextParams;
    type Reply = ReplacetextReply;
}

impl Generic for Replacetext {
    const TITLE: &'static str = "Replace Text";
    const PAGES: Pages = Pages::Any;

    fn run(p: ReplacetextParams, cx: &mut Cx<'_>) -> Result<Outcome<ReplacetextReply>, CmdError> {
        let ReplacetextParams { find, replace, match_case, whole_word, page, texts: only } = p;
        let label = format!("Replace {find} with {replace}");
        let mut found = found(cx.doc, &FindtextParams { find, replace: Some(replace), match_case, whole_word, page })?.texts;
        found.retain(|t| only.as_ref().is_none_or(|o| o.contains(&t.text)) && t.after.as_ref() != Some(&t.says));
        let mut ops = Vec::with_capacity(found.len());
        for t in &found {
            if let (Some(item), Some(after)) = (cx.doc.items().get(&t.text), &t.after) {
                ops.push(change(t.text, item, with_words(item, after.clone())));
            }
        }
        let total = found.iter().map(|t| t.count).sum();
        let message = match (total, found.len()) {
            (0, _) => "Nothing to replace.".to_string(),
            (1, _) => "Replaced once, in 1 text.".to_string(),
            (n, texts) => format!("Replaced {n} times, in {texts} {}.", if texts == 1 { "text" } else { "texts" }),
        };
        Ok(Outcome::edit_if_any(label, ops, ReplacetextReply { texts: found, total, message }).echo_message())
    }
}

fn found(doc: &Document, p: &FindtextParams) -> Result<FindtextReply, CmdError> {
    if p.find.is_empty() {
        return Err(CmdError::refused("Type the words to look for."));
    }
    if let Some(page) = p.page
        && !doc.pages().contains_key(&page)
    {
        return Err(CmdError::NotFound(ecad_model::Noun::Page));
    }
    let words = Words { find: &p.find, case: p.match_case, whole: p.whole_word };
    let order: std::collections::HashMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, page)| (*page, i)).collect();
    let mut hits: Vec<(ItemId, &Item, &str, Vec<Range<usize>>)> = doc
        .items()
        .iter()
        .filter(|(_, item)| p.page.is_none_or(|page| item.page == page) && order.contains_key(&item.page))
        .filter_map(|(id, item)| {
            let says = words_of(doc, *id, item)?;
            let at = words.all(says);
            (!at.is_empty()).then_some((*id, item, says, at))
        })
        .collect();
    let place = |item: &Item| match item.kind {
        ItemKind::Primitive(Primitive::Text { at, .. }) => at,
        _ => Pt::default(),
    };
    // As a page is read: from the top, then from the left.
    hits.sort_by(|a, b| {
        let (p, q) = (place(a.1), place(b.1));
        order.get(&a.1.page).cmp(&order.get(&b.1.page)).then(q.y.total_cmp(&p.y)).then(p.x.total_cmp(&q.x)).then(a.0.cmp(&b.0))
    });
    let mut out = FindtextReply::default();
    let mut numbers: std::collections::HashMap<PageId, String> = std::collections::HashMap::new();
    for (text, item, says, hit) in hits {
        let at = place(item);
        let field = ecad_model::connectivity::wiring::place(doc, item.page, at);
        out.total += hit.len();
        out.texts.push(FoundText {
            text,
            page: item.page,
            number: numbers.entry(item.page).or_insert_with(|| page_number(doc, item.page)).clone(),
            field: field.map(|f| ecad_model::connectivity::derive::zone_text(&f.column_label, &f.row_label)),
            at: Point(at),
            says: says.to_string(),
            after: p.replace.as_ref().map(|with| replaced(says, &hit, with)),
            count: hit.len(),
        });
    }
    Ok(out)
}

struct Words<'a> {
    find: &'a str,
    case: bool,
    whole: bool,
}

impl Words<'_> {
    /// Where the words end when they start at `at`.
    fn end_at(&self, text: &str, at: usize) -> Option<usize> {
        let mut rest = text.get(at..)?.chars();
        let mut end = at;
        for wanted in self.find.chars() {
            let c = rest.next()?;
            if c != wanted && (self.case || !c.to_lowercase().eq(wanted.to_lowercase())) {
                return None;
            }
            end += c.len_utf8();
        }
        let part_of_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let cut = part_of_word(text.get(..at)?.chars().next_back()) || part_of_word(rest.next());
        (!(self.whole && cut)).then_some(end)
    }

    fn all(&self, text: &str) -> Vec<Range<usize>> {
        let mut found: Vec<Range<usize>> = Vec::new();
        for (at, _) in text.char_indices() {
            if found.last().is_none_or(|last| at >= last.end) {
                found.extend(self.end_at(text, at).map(|end| at..end));
            }
        }
        found
    }
}

fn replaced(text: &str, found: &[Range<usize>], with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for r in found {
        out.push_str(text.get(done..r.start).unwrap_or_default());
        out.push_str(with);
        done = r.end;
    }
    out + text.get(done..).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_whole_or_not_and_in_either_case() {
        let all = |find: &str, case: bool, whole: bool| Words { find, case, whole }.all("Pump pumps, PUMP").len();
        assert_eq!((all("pump", false, false), all("pump", true, false), all("pump", false, true)), (3, 1, 2));
        let w = Words { find: "aa", case: true, whole: false };
        assert_eq!(replaced("aaaa b", &w.all("aaaa b"), "a"), "aa b", "each letter is used once");
        let umlaut = Words { find: "gerät", case: false, whole: true };
        assert_eq!(replaced("GERÄT 1", &umlaut.all("GERÄT 1"), "Gerätetyp"), "Gerätetyp 1");
    }
}

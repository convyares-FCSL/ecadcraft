//! What a step of the history says it touched: the command's words, then the tag of the one device or cable changed, else
//! the number of the one page it was made on (`Set tag: -K1`, `Wire on page 101`).
//!
//! It comes from the ops, as they are recorded. A command that names what it touched keeps its words, and a change over
//! several devices and pages adds nothing.

use std::collections::BTreeSet;

use ecad_model::document::book::page_number;
use ecad_model::document::op::ObjectRef;
use ecad_model::{CableId, DeviceId, Document, MAX_TX_LABEL, Op, Page, PageId, Representation, Subject};

/// Between a command's words and the tag, or the page's own number.
pub const TAGGED: &str = ": ";
/// Between a command's words and the page it was made on.
pub const ON_PAGE: &str = " on page ";

/// What the ops touch, as far as it matters: one tag, one page.
struct Touched<'a> {
    doc: &'a Document,
    tags: BTreeSet<String>,
    /// Pages drawn on.
    on: BTreeSet<PageId>,
    /// Pages added, removed or changed themselves, as they are numbered.
    pages: BTreeSet<String>,
}

impl Touched<'_> {
    fn tag(&mut self, tag: Option<String>) {
        self.tags.extend(tag);
    }
    fn device(&mut self, id: DeviceId) {
        self.tag(self.doc.devices().get(&id).and_then(ecad_model::Device::tag_shown));
    }
    fn cable(&mut self, id: CableId) {
        self.tag(self.doc.cables().get(&id).and_then(ecad_model::Cable::tag_shown));
    }
    fn page(&mut self, id: PageId, page: &Page) {
        let number = page.number.as_ref().map(|n| n.as_str().to_string());
        self.pages.extend(number.or_else(|| self.doc.pages().contains_key(&id).then(|| page_number(self.doc, id))));
    }
    fn drawn(&mut self, rep: &Representation) {
        self.on.insert(rep.page);
        match rep.subject {
            Subject::Device(id) => self.device(id),
            Subject::Cable(id) => self.cable(id),
            Subject::Wire(_) | Subject::Route(_) | Subject::Aid(_) => {}
        }
    }
}

/// The command's own words in `label`: what it says before the tag or the page.
pub fn words_of(label: &str) -> &str {
    let split = |by: &str| label.split_once(by).map(|(words, _)| words);
    split(ON_PAGE).or_else(|| split(TAGGED)).unwrap_or(label)
}

/// The words of a drawing command that names its step by its id (`move`, `grip.stretch`).
pub fn drawing(command: &str) -> String {
    let id = command.trim_start_matches("grip.");
    let words = match id {
        "breakatpoint" => "Break at point",
        "copyclip" | "copybase" => "Copy",
        "cutclip" => "Cut",
        "lineup" => "Line up",
        "matchprop" | "matchproperties" => "Match properties",
        "mirrormove" => "Mirror",
        "oops" => "Bring back erased",
        "pasteclip" => "Paste",
        "pedit" => "Edit polyline",
        "pline" => "Polyline",
        "rectang" => "Rectangle",
        "revcloud" => "Revision cloud",
        _ => {
            let mut letters = id.chars();
            return letters.next().map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect());
        }
    };
    words.to_string()
}

/// `words` with what `ops` touch, on `doc` as it is before them. O(ops).
pub fn with_what(doc: &Document, words: &str, ops: &[Op]) -> String {
    // It names what it touched already (`Rev B: For approval`).
    if words.contains(TAGGED) {
        return words.to_string();
    }
    // A style changed is the subject, not the devices that follow it.
    if ops.iter().any(|op| matches!(op, Op::SetStyle { .. })) {
        return words.to_string();
    }
    let mut t = Touched { doc, tags: BTreeSet::new(), on: BTreeSet::new(), pages: BTreeSet::new() };
    for op in ops {
        match op {
            Op::CreateDevice { device, .. } | Op::DeleteDevice { device, .. } | Op::ModifyDevice { after: device, .. } => t.tag(device.tag_shown()),
            Op::SetDeviceDefinition { id, .. } => t.device(*id),
            Op::CreateCable { cable, .. } | Op::DeleteCable { cable, .. } | Op::ModifyCable { after: cable, .. } => t.tag(cable.tag_shown()),
            Op::AddPage { id, page, .. } | Op::RemovePage { id, page, .. } | Op::ModifyPage { id, after: page, .. } => t.page(*id, page),
            Op::AddItem { item, .. } | Op::RemoveItem { item, .. } | Op::ModifyItem { after: item, .. } => {
                t.on.insert(item.page);
            }
            Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } | Op::ModifyRepresentation { after: rep, .. } => t.drawn(rep),
            Op::SetProperty { object, .. } => match object {
                ObjectRef::Device(id) => t.device(*id),
                ObjectRef::Cable(id) => t.cable(*id),
                ObjectRef::Page(id) => t.pages.extend(doc.pages().contains_key(id).then(|| page_number(doc, *id))),
                ObjectRef::Wire(_) | ObjectRef::Project | ObjectRef::Standard => {}
            },
            _ => {}
        }
    }
    if t.tags.iter().any(|tag| words.contains(tag.as_str())) {
        return words.to_string();
    }
    let one = |s: &BTreeSet<String>| s.first().filter(|_| s.len() == 1).cloned();
    let (by, what) = if let Some(tag) = one(&t.tags) {
        (TAGGED, tag)
    } else if let Some(page) = one(&t.pages) {
        // `Page properties: 12`, but `Default Tag shown on page 12`: the number alone would read as a value.
        (if words.to_lowercase().contains("page") { TAGGED } else { ON_PAGE }, page)
    } else if let Some(page) = t.on.first().filter(|p| t.on.len() == 1 && doc.pages().contains_key(p)) {
        (ON_PAGE, page_number(doc, *page))
    } else {
        return words.to_string();
    };
    let label = format!("{words}{by}{what}");
    if words.contains(&what) || label.chars().count() > MAX_TX_LABEL { words.to_string() } else { label }
}

//! `panellabel` sets how a panel layout page's labels look, where one stands and which are shown; `panelautoplace` says
//! which labels the whole page shows. [`labels_follow`] takes the labels and looks of what is gone off their pages.
//!
//! # Semantics
//! - With devices or panel items named, a change is theirs alone; with none it is the page's rule, for everything on it.
//!   A label changed by itself keeps its change when the rule changes, and one like the rule again is not kept.
//! - A label given a place by hand outside its device has a line to it: one that was inline becomes a leader. Inline
//!   again, it goes back into its device.
//! - A rail, trunking run or enclosure is named on the page already: only its BOM ref is a label.
//! - Each command is one transaction.

use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, PanelLabels};
use ecad_model::{Document, Form, Noun, Op, PageId, PanelItemId, PanelItemKind, Pt};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::footprints::{device_of, tag};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::panel::labels::Box2;
use crate::panel::{busbar_span, footprint_area, footprint_at, footprint_of, page_of};

/// The refusal of a label on a page that is not a panel layout.
pub const LABELS_ON_PANEL: &str = "Panel labels go on a panel layout page.";

ecad_model::word_enum! {
    /// How a label is to look, or not to be shown.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LookOrNone {
        /// In what it labels.
        Inline,
        /// Outside, with a line to it.
        Leader,
        /// Outside, in a circle with a line to it.
        Balloon,
        /// Not shown.
        None,
    }
}

impl LookOrNone {
    /// The look; `None` for a label not shown.
    pub fn look(self) -> Option<LabelLook> {
        match self {
            LookOrNone::Inline => Some(LabelLook::Inline),
            LookOrNone::Leader => Some(LabelLook::Leader),
            LookOrNone::Balloon => Some(LabelLook::Balloon),
            LookOrNone::None => None,
        }
    }
}

impl From<Option<LabelLook>> for LookOrNone {
    fn from(l: Option<LabelLook>) -> LookOrNone {
        match l {
            Some(LabelLook::Inline) => LookOrNone::Inline,
            Some(LabelLook::Leader) => LookOrNone::Leader,
            Some(LabelLook::Balloon) => LookOrNone::Balloon,
            None => LookOrNone::None,
        }
    }
}

ecad_model::word_enum! {
    /// The labels `panelautoplace` shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LabelSet {
        Tags,
        #[strum(serialize = "bom-refs")]
        BomRefs,
        Both,
    }
}

/// Sets the labels of a panel layout page (`{devices?, items?, enclosure?, shows, look?, place?, page?}`). One
/// transaction.
///
/// `shows` is `tag` or `bom-ref` (the Item number of the row that lists it on the BOM). `look` is `inline`, `leader`,
/// `balloon` or `none` (not shown). `place` is `"auto"` or `{"by_hand": {"x", "y"}}`, paper millimetres from the middle
/// of what is labelled. With no `devices`, `items` or `enclosure` it sets the whole page: `look` for every label not
/// changed by itself, `"auto"` for every label placed by hand.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PanellabelParams {
    /// The panel layout page (the page shown unless given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The devices whose label it is: tags or IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<String>,
    /// The busbars, rails and trunking runs whose BOM ref it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<PanelItemId>,
    /// The enclosure's own BOM ref.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enclosure: bool,
    /// What the label says.
    pub shows: LabelShows,
    /// How it looks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<LookOrNone>,
    /// Where it stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<LabelPlace>,
}

/// What the label commands answer: what the page shows now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PanelLabelsReply {
    pub page: PageId,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
    /// How the page's tags look.
    pub tag: LookOrNone,
    /// How its BOM refs look.
    pub bom_ref: LookOrNone,
    /// How many labels differ from that.
    pub own: usize,
}

impl Reply for PanelLabelsReply {}

/// `panellabel`: the labels of a panel layout page.
pub enum Panellabel {}
impl Request for Panellabel {
    const ID: &'static str = "panellabel";
    type Params = PanellabelParams;
    type Reply = PanelLabelsReply;
}

/// The panel layout page meant and its labels.
fn labels_of(doc: &Document, given: Option<PageId>, shown: Option<PageId>) -> Result<(PageId, &PanelLabels), CmdError> {
    let id = given.or(shown).ok_or_else(|| CmdError::input("`page` (hex id) is required: no page is shown"))?;
    let page = doc.pages().get(&id).ok_or(CmdError::NotFound(Noun::Page))?;
    if page.kind.enclosure().is_none() {
        return Err(CmdError::refused(LABELS_ON_PANEL));
    }
    Ok((id, &page.panel_labels))
}

/// The transaction that gives `page` the labels `after`, called `label`; an answer when nothing changes.
fn set(doc: &Document, page: PageId, after: PanelLabels, label: String) -> Result<Outcome<PanelLabelsReply>, CmdError> {
    let before = doc.pages().get(&page).cloned().ok_or(CmdError::NotFound(Noun::Page))?;
    if let Some(why) = after.problem() {
        return Err(CmdError::refused(format!("That is not a place for a label: {why}.")));
    }
    let changed = before.panel_labels != after;
    let reply = PanelLabelsReply {
        page,
        changed,
        message: if changed { format!("{label}.") } else { "The labels are already so.".to_string() },
        tag: after.tag.into(),
        bom_ref: after.bom_ref.into(),
        own: after.own.len(),
    };
    if !changed {
        return Ok(Outcome::answer(reply).echo_message());
    }
    let after = ecad_model::Page { panel_labels: after, ..before.clone() };
    Ok(Outcome::edit(label, vec![Op::ModifyPage { id: page, before, after }], reply).echo_message())
}

/// What `shows` is called.
fn called(shows: LabelShows) -> &'static str {
    match shows {
        LabelShows::Tag => "tag",
        LabelShows::BomRef => "BOM ref",
    }
}

/// Where what `of` names is drawn on panel layout page `page`, page units; `None` when the page does not draw it.
pub fn labelled_box(doc: &Document, page: PageId, of: Labelled) -> Option<Box2> {
    let e = doc.pages().get(&page)?.kind.enclosure()?;
    let enc = doc.enclosures().get(&e)?;
    let l = crate::panel::layout::layout(doc, page, enc)?;
    match of {
        Labelled::Footprint(rep) => footprint_at(doc, rep).and_then(|f| l.box_on_page(f.place.face, &footprint_area(doc, &f))),
        Labelled::Item(i) => {
            let it = doc.panel_items().get(&i).filter(|it| it.enclosure == e)?;
            let r = crate::panel::geometry::item_rect(&it.kind).or_else(|| busbar_span(doc, it).map(|s| s.bar))?;
            l.box_on_page(it.face, &r)
        }
        Labelled::Enclosure => {
            let face = l.main_face()?;
            let s = enc.face(face)?;
            l.box_on_page(face, &crate::panel::geometry::Rect { x0: 0.0, y0: 0.0, x1: s.width.0, y1: s.height.0 })
        }
    }
}

/// `look` for a label standing at `place` from the middle of `on`: an inline one placed outside its device, or by itself at
/// anything else, gets a line to it.
fn look_there(doc: &Document, page: PageId, on: Option<Box2>, of: Labelled, look: LabelLook, place: LabelPlace) -> LabelLook {
    let (LabelLook::Inline, LabelPlace::ByHand(o), Some((lo, hi))) = (look, place, on) else { return look };
    let mm =
        doc.pages().get(&page).and_then(|p| doc.enclosures().get(&p.kind.enclosure()?)).and_then(|enc| crate::panel::layout::layout(doc, page, enc));
    let unit = mm.map_or(1.0, |l| l.paper(1.0));
    let out = 2.0 * o.x.0.abs() * unit > hi.x - lo.x || 2.0 * o.y.0.abs() * unit > hi.y - lo.y;
    if out || !matches!(of, Labelled::Footprint(_)) { LabelLook::Leader } else { look }
}

/// The place of a label whose middle is at page point `at`: from the middle of what it labels.
fn place_at(doc: &Document, page: PageId, of: Labelled, at: Pt) -> Option<LabelPlace> {
    let (lo, hi) = labelled_box(doc, page, of)?;
    let enc = doc.enclosures().get(&doc.pages().get(&page)?.kind.enclosure()?)?;
    let unit = crate::panel::layout::layout(doc, page, enc)?.paper(1.0);
    let mm = |v: f64| ecad_model::geometry::units::Mm((v / unit * 100.0).round() / 100.0);
    Some(LabelPlace::ByHand(ecad_model::objects::panel_labels::Offset { x: mm(at.x - (lo.x + hi.x) / 2.0), y: mm(at.y - (lo.y + hi.y) / 2.0) }))
}

/// `labels` of panel layout page `page` with label `key` dragged until its middle is at page point `at`.
pub fn drag_label(doc: &Document, page: PageId, labels: &mut PanelLabels, key: LabelKey, at: Pt) -> Option<()> {
    let place = place_at(doc, page, key.of, at)?;
    let (look, _) = labels.shown(key)?;
    labels.set(key, Some((look_there(doc, page, labelled_box(doc, page, key.of), key.of, look, place), place)));
    Some(())
}

/// What the labels asked for are about, each with its name.
fn named(doc: &Document, p: &PanellabelParams, page: PageId) -> Result<Vec<(Labelled, String)>, CmdError> {
    let e = doc.pages().get(&page).and_then(|x| x.kind.enclosure()).ok_or(CmdError::refused(LABELS_ON_PANEL))?;
    let mut out = Vec::new();
    for text in &p.devices {
        let d = device_of(doc, text)?;
        // A busbar's label is at the place it lies.
        if let Some((id, _)) = crate::panel::busbar_place(doc, d).filter(|(_, it)| it.enclosure == e) {
            out.push((Labelled::Item(id), tag(doc, d)));
            continue;
        }
        let on_page = |rep| doc.representations().get(&rep).is_some_and(|r| Some(r.page) == page_of(doc, e));
        let f = footprint_of(doc, d).filter(|f| on_page(f.rep));
        let t = tag(doc, d);
        out.push((Labelled::Footprint(f.ok_or_else(|| CmdError::refused(format!("{t} is not on that panel.")))?.rep), t));
    }
    for i in &p.items {
        let it = doc.panel_items().get(i).filter(|it| it.enclosure == e).ok_or(CmdError::NotFound(Noun::Object))?;
        let name = super::items::item_name(doc, *i, it);
        if matches!(it.kind, PanelItemKind::CutOut { .. } | PanelItemKind::Dimension { .. }) {
            return Err(CmdError::refused(format!("A {name} is not on the BOM: it has no label.")));
        }
        out.push((Labelled::Item(*i), format!("the {name}")));
    }
    if p.enclosure {
        out.push((Labelled::Enclosure, "the enclosure".to_string()));
    }
    if p.shows == LabelShows::Tag && out.iter().any(|(of, _)| !matches!(of, Labelled::Footprint(_))) {
        return Err(CmdError::refused("Only a device has a tag to show. Use bom-ref for a rail, trunking run, comb busbar or enclosure."));
    }
    Ok(out)
}

/// What a change does to a label, in words.
fn done(look: Option<LookOrNone>, place: Option<LabelPlace>) -> &'static str {
    match (look, place) {
        (Some(LookOrNone::None), _) => "not shown",
        (_, Some(LabelPlace::ByHand(_))) => "moved",
        (Some(LookOrNone::Inline), _) => "inline",
        (Some(LookOrNone::Leader), _) => "with a leader",
        (Some(LookOrNone::Balloon), _) => "in a balloon",
        (None, _) => "placed automatically",
    }
}

impl Generic for Panellabel {
    const TITLE: &'static str = "Panel Label";

    fn run(p: PanellabelParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelLabelsReply>, CmdError> {
        let doc = cx.doc;
        if p.look.is_none() && p.place.is_none() {
            return Err(CmdError::input("give `look` (inline, leader, balloon or none) or `place` (auto or by_hand)"));
        }
        let (page, labels) = labels_of(doc, p.page, cx.page)?;
        let mut after = labels.clone();
        let of = named(doc, &p, page)?;
        let what = called(p.shows);
        if of.is_empty() {
            if matches!(p.place, Some(LabelPlace::ByHand(_))) {
                return Err(CmdError::input("a place by hand is one label's: name it in `devices` or `items`"));
            }
            if p.place.is_some() {
                let by_hand: Vec<LabelKey> = after.own.keys().copied().filter(|k| k.shows == p.shows).collect();
                for k in by_hand {
                    let shown = after.shown(k);
                    after.set(k, shown.map(|(look, _)| (look, LabelPlace::Auto)));
                }
            }
            if let Some(look) = p.look {
                after.set_rule(p.shows, look.look());
                // One that is like the rule now is no longer kept.
                for (k, shown) in after.own.keys().map(|k| (*k, after.shown(*k))).collect::<Vec<_>>() {
                    after.set(k, shown);
                }
            }
            return set(doc, page, after, format!("Every {what} {}", done(p.look, p.place)));
        }
        for (labelled, _) in &of {
            let key = LabelKey { of: *labelled, shows: p.shows };
            let now = after.shown(key);
            let look = p.look.map_or_else(|| now.map(|n| n.0).or(after.rule(p.shows)).or(Some(first_look(p.shows))), LookOrNone::look);
            // Another look outside stays where it was dragged; one inline goes back into its device.
            let kept = || now.map(|n| n.1).filter(|_| look != Some(LabelLook::Inline)).unwrap_or_default();
            let place = p.place.unwrap_or_else(kept);
            let on = labelled_box(doc, page, *labelled);
            after.set(key, look.map(|l| (look_there(doc, page, on, *labelled, l, place), place)));
        }
        let whose = of.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
        set(doc, page, after, format!("The {what} of {whose} {}", done(p.look, p.place)))
    }
}

/// How a label looks when nobody said: a tag in its device, a BOM ref in a balloon.
fn first_look(shows: LabelShows) -> LabelLook {
    match shows {
        LabelShows::Tag => LabelLook::Inline,
        LabelShows::BomRef => LabelLook::Balloon,
    }
}

/// Labels everything on a panel layout page and spreads the labels so that none overlaps (`{labels, page?}`). One
/// transaction.
///
/// `labels` is `tags`, `bom-refs` or `both`: the page then shows these and no others, in the look it has for them (tags
/// inline and BOM refs in balloons on a page that did not show them). Labels placed by hand, given another look or
/// deleted stay so. What is added to the panel later is labelled too.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelautoplaceParams {
    /// The panel layout page (the page shown unless given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Which labels the page shows.
    pub labels: LabelSet,
}

/// `panelautoplace`: labels everything on a panel layout page.
pub enum Panelautoplace {}
impl Request for Panelautoplace {
    const ID: &'static str = "panelautoplace";
    type Params = PanelautoplaceParams;
    type Reply = PanelLabelsReply;
}

impl Generic for Panelautoplace {
    const TITLE: &'static str = "Auto Place Labels";

    fn run(p: PanelautoplaceParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelLabelsReply>, CmdError> {
        let (page, labels) = labels_of(cx.doc, p.page, cx.page)?;
        let mut after = labels.clone();
        let (tags, refs, words) = match p.labels {
            LabelSet::Tags => (true, false, "tags"),
            LabelSet::BomRefs => (false, true, "BOM refs"),
            LabelSet::Both => (true, true, "tags and BOM refs"),
        };
        for (shows, wanted) in [(LabelShows::Tag, tags), (LabelShows::BomRef, refs)] {
            let look = wanted.then(|| after.rule(shows).unwrap_or(first_look(shows)));
            after.set_rule(shows, look);
        }
        for (k, shown) in after.own.keys().map(|k| (*k, after.shown(*k))).collect::<Vec<_>>() {
            after.set(k, shown);
        }
        set(cx.doc, page, after, format!("Placed the {words}"))
    }
}

/// The ops that take the labels and looks of footprints and panel items `ops` left the project without off their pages, on the
/// document after `ops`: a pass of every edit and every merge ([`ecad_model::Passes`]).
pub fn labels_follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let may_leave_one =
        |op: &Op| matches!(op, Op::UnlinkRepresentation { .. } | Op::DeletePanelItem { .. } | Op::ModifyPage { .. } | Op::AddPage { .. });
    if !ops.iter().any(may_leave_one) {
        return Vec::new();
    }
    let there = |of: Labelled| match of {
        Labelled::Footprint(r) => doc.representations().get(&r).is_some_and(|r| matches!(r.form, Form::Footprint(_))),
        Labelled::Item(i) => doc.panel_items().contains_key(&i),
        Labelled::Enclosure => true,
    };
    doc.pages()
        .iter()
        .filter(|(_, p)| p.panel_labels.own.keys().any(|k| !there(k.of)) || p.panel_looks.keys().any(|i| !there(Labelled::Item(*i))))
        .map(|(id, p)| {
            let mut after = p.clone();
            after.panel_labels.own.retain(|k, _| there(k.of));
            after.panel_looks.retain(|i, _| there(Labelled::Item(*i)));
            Op::ModifyPage { id: *id, before: p.clone(), after }
        })
        .collect()
}

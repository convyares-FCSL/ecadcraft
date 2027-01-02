//! Placing and hiding a symbol's own texts (`textplace`): its tag, or one of its connection point labels, at an
//! anchor around the symbol or its point, at a point with a justification, back at its default place, shown or
//! hidden. The place is stored on the symbol representation (its `texts`) in the symbol's own frame, written by one
//! `ModifyRepresentation`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::look::Look;
use ecad_model::{Compass8, ConnectionPointId, DeviceId, Document, Form, Justify, Op, Place, PointKey, RepresentationId, Subject, TextPlace};

use crate::commands::input::Point;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::devices::texts::{PageText, TextOf};
use crate::error::CmdError;
use crate::wires::labels::Which;

/// Refusals.
pub const BAD_POINT: &str = "A text position must be a finite point.";
pub const NO_SUCH_LEG: &str = "That line has no such leg (legs count from 0, the first segment).";
pub(crate) const NOT_A_SYMBOL_TEXT: &str = "A wire label is placed on its line, not on a symbol.";
pub(crate) const NEEDS_CONNECTION_POINT: &str = "point_label needs the connection point.";
pub(crate) const NO_KEY: &str = "That connection point has no key in its symbol, so its label cannot be placed.";
pub(crate) const ANCHOR_OR_AT: &str = "Give an anchor or a point (at), not both.";
pub(crate) const JUSTIFY_WITH_AT: &str = "justify goes with at.";
pub(crate) const RESET_ALONE: &str = "reset puts the text back at its default place: give no anchor or at with it.";
pub(crate) const NO_RATING: &str = "That symbol shows no rating: a fuse terminal, a motor and an indicator do.";
pub(crate) const RATING_UPRIGHT: &str = "A rating reads upright: give it an anchor, a point (at), shown or reset.";
pub(crate) const NO_REFERENCE: &str = "That symbol shows no reference: a contact of a device whose coil is drawn does, and a reference arrow.";
pub(crate) const REFERENCE_UPRIGHT: &str = "A contact's reference reads upright: give it an anchor, a point (at), shown or reset.";
pub(crate) const NOTHING_TO_DO: &str = "Give an anchor, a point (at), a rotation, shown or reset.";

pub(crate) const BOX_LABEL_PLACE: &str = "A location box's label takes an anchor, outside, a rotation, or reset: not at, justify or shown.";
pub(crate) const NOT_A_BOX: &str = "box_label needs the representation of a location box or a device's outline.";

ecad_model::word_enum! {
    /// Which text a call places: a symbol's tag (with its description and part number lines), one of its connection
    /// point labels, its rating (a fuse terminal's position rating, a motor's or an indicator's line), the reference under a
    /// contact or at a continuation arrow, or a location box's label; or the length of a cable drawn as text.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
    pub enum PlacedText {
        #[default]
        Tag,
        PointLabel,
        WireLabel,
        Rating,
        Reference,
        BoxLabel,
        CableLength,
    }
}

/// A symbol's text that a call names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    /// The symbol's device.
    pub component: DeviceId,
    /// Which text of the symbol it is.
    pub of: TextOf,
    /// A label's point key in the symbol definition.
    pub key: Option<PointKey>,
}

/// The text of symbol `rep` that `kind` (and `connection_point`, for a label) names.
///
/// # Errors
/// No such representation, not a device's symbol, no such connection point on it, or a point without a key.
pub(crate) fn target(
    doc: &Document, rep: RepresentationId, kind: PlacedText, connection_point: Option<ConnectionPointId>,
) -> Result<Target, CmdError> {
    let r = doc.representations().get(&rep).ok_or_else(|| CmdError::not_found("representation", format!("No representation {}.", rep.hex())))?;
    let c = match r.subject {
        Subject::Device(c) if r.form == Form::Symbol => c,
        _ => return Err(CmdError::refused(crate::styles::commands::text::NOT_A_SYMBOL)),
    };
    match kind {
        PlacedText::WireLabel | PlacedText::CableLength => Err(CmdError::refused(NOT_A_SYMBOL_TEXT)),
        PlacedText::Tag => Ok(Target { component: c, of: TextOf::Tag, key: None }),
        PlacedText::BoxLabel => Err(CmdError::refused(NOT_A_BOX)),
        PlacedText::Reference => Err(CmdError::refused(NO_REFERENCE)),
        PlacedText::Rating => {
            if crate::devices::texts::rating_place(doc, r).place.is_none() {
                return Err(CmdError::refused(NO_RATING));
            }
            Ok(Target { component: c, of: TextOf::Rating, key: None })
        }
        PlacedText::PointLabel => {
            let t = connection_point.ok_or(CmdError::refused(NEEDS_CONNECTION_POINT))?;
            if doc.connection_points().get(&t).is_none_or(|x| x.device() != Some(c)) {
                return Err(CmdError::not_found("connection point", format!("No connection point {} on that symbol.", t.hex())));
            }
            let key = crate::devices::texts::point_key(doc, t).ok_or(CmdError::refused(NO_KEY))?;
            // A terminal's sides share one label, its first side's; a strip level's clamps, its last clamp's.
            let (t, key) = if key.edge().is_some() {
                first_side(doc, c, t).unwrap_or((t, key))
            } else if key.level().is_some() {
                last_clamp(doc, c, t).unwrap_or((t, key))
            } else {
                (t, key)
            };
            Ok(Target { component: c, of: TextOf::ConnectionPoint(t), key: Some(key) })
        }
    }
}

/// What a call asks for, checked: a new place (`Some(None)`: back to the default), and whether the text is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Asked {
    pub place: Option<Option<AskedPlace>>,
    pub shown: Option<bool>,
    pub rotation: Option<ecad_model::TextTurn>,
}

/// A place a call gives: an anchor, or a page point with a justification (`None`: as the text is drawn now).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AskedPlace {
    Anchor(Compass8),
    At(ecad_model::Pt, Option<Justify>),
}

/// The parameters of a call, checked against each other.
///
/// # Errors
/// An anchor and a point together, a justification without a point, `reset` with a place, or nothing asked.
pub(crate) fn asked(p: &TextplaceParams) -> Result<Asked, CmdError> {
    let reset = p.reset == Some(true);
    if p.anchor.is_some() && p.at.is_some() {
        return Err(CmdError::refused(ANCHOR_OR_AT));
    }
    if p.justify.is_some() && p.at.is_none() {
        return Err(CmdError::refused(JUSTIFY_WITH_AT));
    }
    if reset && (p.anchor.is_some() || p.at.is_some()) {
        return Err(CmdError::refused(RESET_ALONE));
    }
    let place = match (p.anchor, p.at) {
        _ if reset => Some(None),
        (Some(c), _) => Some(Some(AskedPlace::Anchor(c))),
        (None, Some(at)) => Some(Some(AskedPlace::At(at.0, p.justify))),
        (None, None) => None,
    };
    if place.is_none() && p.shown.is_none() && p.rotation.is_none() && p.outside.is_none() {
        return Err(CmdError::refused(NOTHING_TO_DO));
    }
    Ok(Asked { place, shown: p.shown, rotation: p.rotation })
}

/// What a call records.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlacePlan {
    /// The op, or `None` when the text is already so.
    pub op: Option<Op>,
    /// "Place tag -K01", "Hide label A1".
    pub label: String,
}

/// Plan `asked` for text `t` of symbol `rep`; a point without a justification keeps the text's current one
/// (`current`), else left top.
///
/// # Errors
/// The symbol cannot be drawn, or the point has no place in the symbol's frame.
pub(crate) fn plan(doc: &Document, rep: RepresentationId, t: &Target, asked: Asked, current: Option<Justify>) -> Result<PlacePlan, CmdError> {
    let r = doc.representations().get(&rep).ok_or(CmdError::NotFound(ecad_model::Noun::Representation))?;
    let (_, pl) = crate::devices::tags::rep_definition(doc, r).ok_or(CmdError::refused("That symbol cannot be drawn."))?;
    let before = stored_place(r, t).unwrap_or_default();
    let place = match asked.place {
        None => before.place,
        Some(None) => None,
        Some(Some(AskedPlace::Anchor(c))) => Some(Place::Anchor(c)),
        Some(Some(AskedPlace::At(to, justify))) => {
            let at = crate::devices::text_place::to_local(&pl, to).ok_or(CmdError::refused(BAD_POINT))?;
            Some(Place::At { at, justify: justify.or(current).unwrap_or(Justify::LeftTop) })
        }
    };
    if matches!(t.of, TextOf::Rating) && asked.rotation.is_some_and(|r| !r.is_upright()) {
        return Err(CmdError::refused(RATING_UPRIGHT));
    }
    let after = TextPlace { place, shown: asked.shown.unwrap_or(before.shown), rotation: asked.rotation.unwrap_or(before.rotation) };
    let mut new = r.clone();
    match (&t.of, &t.key) {
        (TextOf::Rating, _) => new.texts.set_rating(Some(after)),
        (_, None) => new.texts.set_tag(Some(after)),
        (_, Some(k)) => new.texts.set_label(k.clone(), Some(after)),
    }
    let what = match &t.of {
        TextOf::ConnectionPoint(p) => {
            format!("label {}", doc.connection_points().get(p).and_then(|x| x.label.as_ref()).map(ToString::to_string).unwrap_or_default())
        }
        TextOf::Rating => format!("rating of {}", crate::devices::tags::tag_words(doc, t.component)),
        _ => format!("tag {}", crate::devices::tags::tag_words(doc, t.component)),
    };
    let verb = verb(asked);
    let op = (new != *r).then(|| Op::ModifyRepresentation { id: rep, before: r.clone(), after: new });
    Ok(PlacePlan { op, label: format!("{verb} {}", what.trim_end()) })
}

/// Places a symbol's tag, one of its connection point labels or its rating (a fuse terminal's, a motor's), the
/// reference under a contact (`kind: reference`, `100/C2`), hides or shows it, or puts it
/// back at its default
/// place. The place is stored on the symbol in its own frame, so it turns and mirrors with the symbol; the text
/// itself reads upright, or upwards with `rotation: 90` (a tag turns with its description and part number lines), never
/// upside down. With `kind: box_label` and a location box's representation it places the box's label instead: `anchor`
/// is the side or corner of the box it sits at (default top left), and `outside` whether it stands outside the box there or
/// inside it; both are stored on the box. With `kind: cable_length` and a
/// `cable` drawn as text it places the cable's length on the open page: `at` puts it beside the core line nearest that
/// point, `reset` back beside the first core.
///
/// Give `anchor` (beside the symbol, or beside the point for a label, on that side), or `at` (a page point, with
/// `justify`), or `reset: true` (the default place); `shown` and `rotation` may come with any of them or alone; `reset`
/// keeps the turn. A hidden text is
/// not drawn or printed and is still listed by reports, the wire list, search and `pagetexts`. Refused: `anchor`
/// with `at`, `justify` without `at`, `reset` with a place, nothing asked, a representation that is not a device's
/// symbol, and a point label without its connection point.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextplaceParams {
    /// The symbol (a location box, for box_label; the wire's line, for wire_label, which also takes `wire` or `route`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub representation: Option<RepresentationId>,
    /// For wire_label: the wire whose label it is, when it is drawn as one line (on one page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<ecad_model::WireId>,
    /// For wire_label: the line (route) whose wire's label it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<ecad_model::RouteId>,
    /// For cable_length: the cable, drawn as text on the open page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<ecad_model::CableId>,
    /// For wire_label: which leg of the line (0 is the first segment) the label is on. A text cable prints on each long leg, and
    /// each is placed or reset by its own number; without it the line has one label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leg: Option<usize>,
    /// For wire_label: which of the places its number is shown at on that line, when there are several: 0 is the number
    /// itself, then its copies in the order they were made; without it `at` moves the nearest, and `reset` clears them all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<usize>,
    /// For wire_label, with `at`: show the number there too, and leave it where it is shown now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub another: Option<bool>,
    /// Which text: the tag (default), a connection point's label, the rating (a fuse terminal's, a motor's or an
    /// indicator's), the reference under a contact or at a continuation arrow, a location box's label, a wire's label or
    /// a cable's length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<PlacedText>,
    /// The connection point whose label it is (point_label).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The side of the symbol (a label: of its point) the text goes on, before the symbol is turned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Compass8>,
    /// The page point the text goes to (stored in the symbol's own frame).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// The text's justification at `at` (default: as it is drawn now).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify: Option<Justify>,
    /// Whether the text is shown (false: hidden on the page and in print).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<bool>,
    /// Back to the default place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<bool>,
    /// The text's turn on the page: 0 (upright) or 90 (reading upwards).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<ecad_model::TextTurn>,
    /// For box_label: outside the box, along its edge (true), or inside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside: Option<bool>,
}

impl TextplaceParams {
    /// A call naming text `of` of symbol `rep` and nothing else.
    pub fn of(rep: RepresentationId, of: TextOf) -> TextplaceParams {
        let (kind, connection_point) = placed_text(of);
        TextplaceParams {
            representation: Some(rep),
            wire: None,
            route: None,
            cable: None,
            leg: None,
            place: None,
            another: None,
            kind: Some(kind),
            connection_point,
            anchor: None,
            at: None,
            justify: None,
            shown: None,
            reset: None,
            rotation: None,
            outside: None,
        }
    }
}

/// What `textplace` answers: the text's stored place and where it is drawn now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TextplaceReply {
    /// The symbol.
    pub representation: RepresentationId,
    /// Which text.
    pub kind: PlacedText,
    /// Its stored anchor (null: none).
    pub anchor: Option<Compass8>,
    /// Where it sits on the page (null: the symbol has no such text on its page).
    pub at: Option<Point>,
    /// Its justification there (`LT`, `CB`…; null: as `at`).
    pub justify: Option<String>,
    /// Whether it is shown.
    pub shown: bool,
    /// Whether its place is stored on the symbol.
    pub stored: bool,
    /// Its turn on the page: 0 or 90.
    pub rotation: ecad_model::TextTurn,
    /// Whether anything changed.
    pub changed: bool,
}

impl Reply for TextplaceReply {}

/// `textplace`: a symbol's tag or connection point label placed, hidden or shown.
pub enum Textplace {}
impl Request for Textplace {
    const ID: &'static str = "textplace";
    type Params = TextplaceParams;
    type Reply = TextplaceReply;
}

impl Generic for Textplace {
    const TITLE: &'static str = "Place Text";

    fn run(p: TextplaceParams, cx: &mut Cx<'_>) -> Result<Outcome<TextplaceReply>, CmdError> {
        if p.outside.is_some() && p.kind != Some(PlacedText::BoxLabel) {
            return Err(CmdError::refused("outside is for box_label only."));
        }
        if p.kind == Some(PlacedText::WireLabel) {
            return place_wire_label(&p, cx);
        }
        if p.kind == Some(PlacedText::CableLength) {
            return place_cable_length(&p, cx);
        }
        if p.cable.is_some() {
            return Err(CmdError::refused("cable is for cable_length only."));
        }
        if p.another.is_some() || p.place.is_some() {
            return Err(CmdError::refused("another and place are for wire_label only."));
        }
        let rep = p.representation.ok_or(CmdError::refused(NEEDS_REPRESENTATION))?;
        let kind = p.kind.unwrap_or_default();
        let connection_point = p.connection_point;
        let asked = asked(&p)?;
        let look = cx.look;
        let doc = cx.doc;
        if kind == PlacedText::BoxLabel {
            if p.at.is_some() || p.justify.is_some() || p.shown.is_some() {
                return Err(CmdError::refused(BOX_LABEL_PLACE));
            }
            return box_label(doc, rep, asked, p.outside);
        }
        if kind == PlacedText::Reference || kind == PlacedText::Tag && is_arrow(doc, rep) {
            return place_reference(doc, rep, kind, asked, look);
        }
        let t = target(doc, rep, kind, connection_point)?;
        let current = drawn(doc, rep, &t, look).map(|x| Justify::of(x.text.halign, x.text.valign));
        let plan = plan(doc, rep, &t, asked, current)?;
        let changed = plan.op.is_some();
        Ok(Outcome::edit_then(plan.label, plan.op.into_iter().collect(), move |doc| {
            let now = target(doc, rep, kind, connection_point).ok().map(|t| (drawn(doc, rep, &t, look), t));
            let stored = doc.representations().get(&rep).zip(now.as_ref()).and_then(|(r, (_, t))| stored_place(r, t));
            let text = now.and_then(|(x, _)| x);
            TextplaceReply {
                representation: rep,
                kind,
                anchor: stored.and_then(|s| match s.place {
                    Some(Place::Anchor(c)) => Some(c),
                    _ => None,
                }),
                at: text.as_ref().map(|x| Point(x.text.at)),
                justify: text.as_ref().map(|x| Justify::of(x.text.halign, x.text.valign).code()),
                shown: text.as_ref().is_some_and(|x| x.shown),
                stored: stored.is_some_and(|s| s.place.is_some()),
                rotation: text.as_ref().map(|x| x.text.rotation).unwrap_or_default(),
                changed,
            }
        }))
    }
}

/// Whether `rep` is a continuation arrow's symbol.
fn is_arrow(doc: &Document, rep: RepresentationId) -> bool {
    doc.representations()
        .get(&rep)
        .is_some_and(|r| r.form == Form::Symbol && matches!(r.subject, Subject::Aid(a) if crate::continuations::continuation(doc, a).is_some()))
}

/// Where the reference text of `rep` has a place stored: on a continuation arrow, where a device's tag has its own; on a
/// contact, its `reference`.
fn reference_stored(doc: &Document, rep: RepresentationId) -> Option<TextPlace> {
    let r = doc.representations().get(&rep)?;
    if is_arrow(doc, rep) { r.texts.tag } else { r.texts.reference }
}

/// What placing the reference text of `rep` records: a continuation arrow's, past its free end until it is placed; or the
/// text under a contact that says where its coil is, which reads upright.
///
/// # Errors
/// A symbol that shows no reference, a contact's reference turned, or a point with no place in the symbol's frame.
fn plan_reference(doc: &Document, rep: RepresentationId, asked: Asked, look: &dyn Look) -> Result<PlacePlan, CmdError> {
    let r = doc.representations().get(&rep).ok_or(CmdError::NotFound(ecad_model::Noun::Representation))?;
    let arrow = is_arrow(doc, rep);
    let now = crate::references::devices::table::own_reference(doc, rep, look);
    let stored = reference_stored(doc, rep);
    if !arrow && now.is_none() && stored.is_none() {
        return Err(CmdError::refused(NO_REFERENCE));
    }
    if !arrow && asked.rotation.is_some_and(|r| !r.is_upright()) {
        return Err(CmdError::refused(REFERENCE_UPRIGHT));
    }
    let (_, pl) = crate::devices::tags::rep_definition(doc, r).ok_or(CmdError::refused("That symbol cannot be drawn."))?;
    let before = stored.unwrap_or_default();
    let place = match asked.place {
        None => before.place,
        Some(None) => None,
        Some(Some(AskedPlace::Anchor(c))) => Some(Place::Anchor(c)),
        Some(Some(AskedPlace::At(to, justify))) => {
            let at = crate::devices::text_place::to_local(&pl, to).ok_or(CmdError::refused(BAD_POINT))?;
            let as_now = || now.as_ref().and_then(crate::references::devices::table::justified).map(|(_, j, _)| j);
            let justify = justify.or_else(|| as_now().filter(|_| !arrow)).unwrap_or(Justify::LeftMiddle);
            Some(Place::At { at, justify })
        }
    };
    let after = TextPlace { place, shown: asked.shown.unwrap_or(before.shown), rotation: asked.rotation.unwrap_or(before.rotation) };
    let mut new = r.clone();
    if arrow {
        new.texts.set_tag(Some(after));
    } else {
        new.texts.set_reference(Some(after));
    }
    let op = (new != *r).then(|| Op::ModifyRepresentation { id: rep, before: r.clone(), after: new });
    Ok(PlacePlan { op, label: format!("{} {}", verb(asked), if arrow { "arrow reference" } else { "contact reference" }) })
}

/// What a call does, for its Undo label.
fn verb(asked: Asked) -> &'static str {
    match (asked.place, asked.shown) {
        (Some(None), _) => "Reset",
        (Some(Some(_)), _) => "Place",
        (None, Some(false)) => "Hide",
        (None, Some(true)) => "Show",
        (None, None) => "Turn",
    }
}

/// `textplace` for the reference text of an arrow or a contact: an anchor around the symbol, or a page point; whether it
/// is shown; `reset` gives the automatic place back. An arrow's group caption is not placed this way: it follows its run.
fn place_reference(
    doc: &Document, rep: RepresentationId, kind: PlacedText, asked: Asked, look: &'static dyn Look,
) -> Result<Outcome<TextplaceReply>, CmdError> {
    let plan = plan_reference(doc, rep, asked, look)?;
    let changed = plan.op.is_some();
    Ok(Outcome::edit_then(plan.label, plan.op.into_iter().collect(), move |doc| {
        let stored = reference_stored(doc, rep);
        let now = crate::references::devices::table::own_reference(doc, rep, look);
        let drawn = now.as_ref().and_then(crate::references::devices::table::justified);
        TextplaceReply {
            representation: rep,
            kind,
            anchor: stored.and_then(|s| match s.place {
                Some(Place::Anchor(c)) => Some(c),
                _ => None,
            }),
            at: drawn.map(|(at, _, _)| Point(at)),
            justify: drawn.map(|(_, j, _)| j.code()),
            shown: stored.is_none_or(|s| s.shown),
            stored: stored.is_some_and(|s| s.place.is_some()),
            rotation: drawn.map(|(_, _, t)| t).unwrap_or_default(),
            changed,
        }
    }))
}

/// What dragging the reference text of `rep` by `by` (page millimetres) records; it stays where it is dropped and reads the
/// way it did. `None` when nothing changes.
///
/// # Errors
/// As `textplace`.
pub fn reference_dragged(doc: &Document, rep: RepresentationId, by: ecad_model::Pt, look: &dyn Look) -> Result<Option<(Op, String)>, CmdError> {
    let (at, justify, turn) = crate::references::devices::table::own_reference(doc, rep, look)
        .as_ref()
        .and_then(crate::references::devices::table::justified)
        .ok_or(CmdError::refused(NO_REFERENCE))?;
    let place = AskedPlace::At(ecad_model::Pt::new(at.x + by.x, at.y + by.y), Some(justify));
    let plan = plan_reference(doc, rep, Asked { place: Some(Some(place)), shown: None, rotation: Some(turn) }, look)?;
    Ok(plan.op.map(|op| (op, plan.label)))
}

/// `textplace {kind: box_label}`: the label of location box `rep` placed at an anchor, inside or outside the box, turned, or put
/// back inside its top-left corner (`reset`), stored on the box by one `ModifyAid`.
fn box_label(doc: &Document, rep: RepresentationId, asked: Asked, outside: Option<bool>) -> Result<Outcome<TextplaceReply>, CmdError> {
    let r = doc.representations().get(&rep).ok_or(CmdError::NotFound(ecad_model::Noun::Representation))?;
    let page = r.page;
    let Subject::Aid(aid) = r.subject else { return Err(CmdError::refused(NOT_A_BOX)) };
    let before = doc.aids().get(&aid).cloned().ok_or(CmdError::refused(NOT_A_BOX))?;
    let now = match (&before, r.role) {
        (ecad_model::Aid::Box(x), ecad_model::Role::LocationBox) => x.label,
        (ecad_model::Aid::Outline(x), ecad_model::Role::DeviceOutline) => x.label,
        _ => return Err(CmdError::refused(NOT_A_BOX)),
    };
    let now = now.unwrap_or_default();
    // Put back, it keeps its turn alone.
    let from = if asked.place == Some(None) { ecad_model::BoxLabel { rotation: now.rotation, ..Default::default() } } else { now };
    let anchor = match asked.place {
        Some(Some(AskedPlace::Anchor(c))) => c,
        _ => from.anchor,
    };
    let label = ecad_model::BoxLabel { anchor, rotation: asked.rotation.unwrap_or(from.rotation), outside: outside.unwrap_or(from.outside) }.stored();
    let mut after = before.clone();
    match &mut after {
        ecad_model::Aid::Box(x) => x.label = label,
        ecad_model::Aid::Outline(x) => x.label = label,
        ecad_model::Aid::Continuation { .. } | ecad_model::Aid::Cloud(_) | ecad_model::Aid::Overview(_) | ecad_model::Aid::SingleLine(_) => {}
    }
    let changed = after != before;
    let op = changed.then_some(Op::ModifyAid { id: aid, before, after });
    let drawn = move |doc: &Document| crate::locations::labels_on_page(doc, page).into_iter().find(|l| l.rep == rep);
    let words = match crate::locations::box_of_rep(doc, rep, r) {
        Some(b) => format!("location box {}", crate::locations::label_of(&b).0),
        None => format!("the outline of {}", drawn(doc).map(|l| l.text).unwrap_or_default()),
    };
    let verb = if asked.place == Some(None) { "Reset" } else { "Place" };
    Ok(Outcome::edit_then(format!("{verb} label of {words}"), op.into_iter().collect(), move |doc| {
        let drawn = drawn(doc);
        TextplaceReply {
            representation: rep,
            kind: PlacedText::BoxLabel,
            anchor: label.map(|l| l.anchor),
            at: drawn.as_ref().map(|l| Point(l.at)),
            justify: drawn.as_ref().map(|l| Justify::of(l.halign, l.valign).code()),
            shown: true,
            stored: label.is_some(),
            rotation: drawn.map(|l| l.rotation).unwrap_or_default(),
            changed,
        }
    }))
}

/// What dragging text `of` of symbol `rep` by `by` (page millimetres) records: the text snaps to an anchor when
/// dropped near one ([`crate::devices::text_place::snap_anchor`]), else stays where it was dropped with its
/// justification. `None` when nothing changes.
///
/// # Errors
/// As `textplace`: not a device's symbol, a point without a key, or a point with no place in the symbol's frame.
pub fn dragged(doc: &Document, rep: RepresentationId, of: TextOf, by: ecad_model::Pt, look: &dyn Look) -> Result<Option<(Op, String)>, CmdError> {
    let (kind, point) = placed_text(of);
    let t = target(doc, rep, kind, point)?;
    let text_kind = match (&t.of, &t.key) {
        (TextOf::Rating, _) => ecad_model::look::TextKind::Description,
        (_, Some(_)) => ecad_model::look::TextKind::PointLabel,
        (_, None) => ecad_model::look::TextKind::Tag,
    };
    let now = drawn(doc, rep, &t, look);
    let current = now.as_ref().map(|x| Justify::of(x.text.halign, x.text.valign));
    // A turned text keeps its turn, and its place is its box's top left corner on the page.
    let turn = now.as_ref().map(|x| x.text.rotation).filter(|r| !r.is_upright());
    let turned = turn.and_then(|_| crate::devices::text_place::box_now(doc, rep, text_kind, t.key.as_ref(), look));
    let place = match (crate::devices::text_place::snap_anchor(doc, rep, text_kind, t.key.as_ref(), by, look), turned) {
        (Some(c), _) => AskedPlace::Anchor(c),
        (None, Some((lo, hi))) => AskedPlace::At(ecad_model::Pt::new(lo.x + by.x, hi.y + by.y), Some(Justify::LeftTop)),
        (None, None) => {
            let at = now.map(|x| x.text.at).ok_or(CmdError::refused(BAD_POINT))?;
            AskedPlace::At(ecad_model::Pt::new(at.x + by.x, at.y + by.y), current)
        }
    };
    let plan = plan(doc, rep, &t, Asked { place: Some(Some(place)), shown: None, rotation: turn }, current)?;
    Ok(plan.op.map(|op| (op, plan.label)))
}

/// Which placed text a drawn text is, and its connection point for a label.
fn placed_text(of: TextOf) -> (PlacedText, Option<ConnectionPointId>) {
    match of {
        TextOf::ConnectionPoint(t) => (PlacedText::PointLabel, Some(t)),
        TextOf::Rating => (PlacedText::Rating, None),
        TextOf::Reference => (PlacedText::Reference, None),
        _ => (PlacedText::Tag, None),
    }
}

/// The place symbol `r` stores for text `t`.
fn stored_place(r: &ecad_model::Representation, t: &Target) -> Option<TextPlace> {
    match (&t.of, &t.key) {
        (TextOf::Rating, _) => r.texts.rating,
        (_, None) => r.texts.tag,
        (_, Some(k)) => r.texts.label(k).copied(),
    }
}

/// The text `t` names as the page has it now.
fn drawn(doc: &Document, rep: RepresentationId, t: &Target, look: &dyn Look) -> Option<PageText> {
    let page = doc.representations().get(&rep)?.page;
    crate::devices::texts::all_texts_measured(doc, page, None, look).into_iter().find(|x| x.text.rep == rep && x.text.of == t.of)
}

/// The clamp of a strip level that shows the number its clamps share: of device `c`'s points with the label and level
/// of clamp `t`, the one with the last clamp.
fn last_clamp(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Option<(ConnectionPointId, PointKey)> {
    let x = doc.connection_points().get(&t)?;
    let (level, _) = x.key.as_ref()?.level()?;
    doc.connection_points_of(c)
        .filter(|(_, p)| p.label == x.label)
        .filter_map(|(id, p)| p.key.clone().filter(|k| k.level().is_some_and(|(l, _)| l == level)).map(|k| (id, k)))
        .max_by_key(|(_, k)| k.level().map_or(0, |(_, clamp)| clamp))
}

/// The side of a terminal's circle that shows the label its sides share: of device `c`'s points with the label of
/// side `t`, the one with the first key.
fn first_side(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Option<(ConnectionPointId, PointKey)> {
    let label = doc.connection_points().get(&t)?.label.clone();
    doc.connection_points_of(c)
        .filter(|(_, x)| x.label == label)
        .filter_map(|(id, x)| x.key.clone().filter(|k| k.edge().is_some()).map(|k| (id, k)))
        .min_by(|a, b| a.1.cmp(&b.1))
}

/// The refusal of a wire label asked for anything but `at` or `reset`.
pub(crate) const WIRE_LABEL_ONLY_AT: &str = "A wire label is placed along its wire with at (a page point; it goes to the nearest place on the wire) or put back with reset; anchor, justify, shown and rotation are for a symbol's texts.";
/// The refusal of a `place` the line's number is not shown at.
pub(crate) const NO_SUCH_PLACE: &str =
    "The number is not shown at that many places on the line (place 0 is the number itself, then its copies in the order made).";
/// The refusal of `leg` and `place` together.
pub(crate) const LEG_OR_PLACE: &str = "Give leg (a cable drawn as text) or place (a number shown at several places), not both.";
/// The refusal of `another` without a point of its own.
pub(crate) const ANOTHER_AT: &str = "another shows the number at one more place: give it with at alone.";
/// The refusal of `another` on a cable drawn as text.
pub(crate) const CABLE_TEXT_ONCE: &str = "A cable drawn as text shows its core line on each long run of the line already. Nothing was changed.";
/// Most places one line shows its number at.
pub const MAX_PLACES: usize = 20;

/// A destination dragged.
pub const END_STAYS: &str = "Where a wire goes is shown at the end of the wire, and stays there.";
/// Two places nearer than this are one.
const SAME_PLACE_MM: f64 = 1.0;
/// The refusal of a representation that is not a wire's line.
pub(crate) const NOT_A_LINE: &str = "A wire label belongs to a wire's line: give the representation of the line.";

/// The refusal of a call that names no representation for a text that needs one.
pub(crate) const NEEDS_REPRESENTATION: &str = "`representation` (hex id) is required";
/// The refusal of a wire label call that names none or more than one of `representation`, `wire` and `route`.
pub(crate) const ONE_LINE_ONLY: &str = "A wire label is named by one of `representation` (the line's), `route` or `wire`.";

/// The representation of the line whose wire label a `textplace` call names: `representation` as given, the one
/// representation of `route`, or the one line that draws `wire`.
///
/// # Errors
/// None or more than one of the three given; no such route or wire; a wire drawn as no line, or as several (on other
/// pages, or in parts), which the refusal says in words.
fn resolve_line(doc: &Document, p: &TextplaceParams) -> Result<RepresentationId, CmdError> {
    let lines_of = |r: ecad_model::RouteId| doc.representations_of(Subject::Route(r)).map(|(id, _)| id).collect::<Vec<_>>();
    match (p.representation, p.route, p.wire) {
        (Some(rep), None, None) => Ok(rep),
        (None, Some(r), None) => {
            if !doc.routes().contains_key(&r) {
                return Err(CmdError::not_found("line", "No such line."));
            }
            lines_of(r).first().copied().ok_or(CmdError::refused(NOT_A_LINE))
        }
        (None, None, Some(w)) => {
            if !doc.wires().contains_key(&w) {
                return Err(CmdError::NotFound(ecad_model::Noun::Wire));
            }
            // Its own lines: another wire on one of its connection points has a line there too.
            let on = crate::wires::routes::LineWires::new(doc);
            let own = |r: &ecad_model::RouteId| on.drawn(*r).contains(&w);
            let lines: Vec<RepresentationId> = crate::wires::routes::routes_of_wire(doc, w).into_iter().filter(own).flat_map(lines_of).collect();
            match lines.as_slice() {
                [one] => Ok(*one),
                [] => Err(CmdError::refused("That wire is drawn as no line, so it has no label to place.")),
                many => Err(CmdError::refused(format!(
                    "That wire is drawn as {} lines (on several pages or in parts); name the one with its `route`.",
                    many.len()
                ))),
            }
        }
        _ => Err(CmdError::refused(ONE_LINE_ONLY)),
    }
}

/// `textplace` for a wire label: the label of line `rep` goes to the place on the line nearest page point `at`
/// (stored as millimetres along the line), or back to the automatic place with `reset`.
///
/// # Errors
/// The representation is not a line, `anchor`, `justify` or `shown` given, nothing asked, or the label cannot be shown
/// there (its wire's label is hidden, or it has none).
fn place_wire_label(p: &TextplaceParams, cx: &mut Cx<'_>) -> Result<Outcome<TextplaceReply>, CmdError> {
    let doc = cx.doc;
    let rep = resolve_line(doc, p)?;
    if p.anchor.is_some() || p.justify.is_some() || p.shown.is_some() || p.rotation.is_some() {
        return Err(CmdError::refused(WIRE_LABEL_ONLY_AT));
    }
    let reset = p.reset == Some(true);
    if reset == p.at.is_some() {
        return Err(CmdError::refused(if reset { RESET_ALONE } else { NOTHING_TO_DO }));
    }
    let Some(Subject::Route(r)) = doc.representations().get(&rep).map(|x| x.subject) else { return Err(CmdError::refused(NOT_A_LINE)) };
    let which = match (p.leg, p.place) {
        (None, None) => Which::Only,
        (Some(l), None) => Which::Leg(l),
        (None, Some(n)) => Which::Place(n),
        (Some(_), Some(_)) => return Err(CmdError::refused(LEG_OR_PLACE)),
    };
    let another = p.another == Some(true);
    if another && (which != Which::Only || reset) {
        return Err(CmdError::refused(ANOTHER_AT));
    }
    // Where it lands on its line, so a place it cannot be shown at is refused, not stored.
    let to = p.at.and_then(|a| {
        let route = doc.routes().get(&r)?;
        p.leg.map_or_else(|| route.along(a.0).map(|x| x.0), |l| route.along_leg(l, a.0))
    });
    if let Some(why) = to.and_then(|s| crate::wires::labels::not_shown_at(doc, r, s, cx.look)) {
        return Err(CmdError::refused(format!("{why}. Nothing was changed.")));
    }
    // On a line several wires have a stretch of: the label named by its number, else the one of the stretch it goes to.
    let on = crate::wires::labels::on_stretches(doc, r, cx.look);
    let named = on.iter().find(|x| match (p.place, to) {
        (Some(n), _) => x.n == n,
        (None, Some(s)) => x.from <= s && s <= x.to,
        (None, None) => false,
    });
    let which = named.map_or(which, |x| Which::Stretch(*x));
    let op = match (another, to) {
        (true, Some(to)) => another_place_op(doc, rep, r, to, cx.look)?,
        _ => wire_label_op(doc, rep, which, p.at.map(|a| a.0))?,
    };
    let changed = op.is_some();
    let label = if reset { "Reset wire label place" } else { "Place wire label" };
    let leg = p.leg;
    Ok(Outcome::edit_then(label.to_string(), op.into_iter().collect(), move |doc| {
        let route = doc.routes().get(&r);
        let s = route.and_then(|x| match leg {
            Some(l) => x.label_on_leg(l),
            None => {
                let places = x.label_places();
                to.map_or(places.first().copied(), |to| places.into_iter().min_by(|a, b| (a - to).abs().total_cmp(&(b - to).abs())))
            }
        });
        TextplaceReply {
            representation: rep,
            kind: PlacedText::WireLabel,
            anchor: None,
            at: route.zip(s).and_then(|(x, s)| x.point_at(s)).map(|(_, _, pt)| Point(pt)),
            justify: None,
            shown: true,
            stored: s.is_some(),
            changed,
            rotation: ecad_model::TextTurn::Upright,
        }
    }))
}

/// The op showing the number of line `rep` (route `r`) at `to` millimetres along it too. The places it has stay; where the
/// program put the line's one label, that place is stored with it, so it stays as well. `None` when it is shown there
/// already.
///
/// # Errors
/// The line's text is a text cable's, on each long leg by itself, or it has [`MAX_PLACES`] places.
fn another_place_op(
    doc: &Document, rep: RepresentationId, r: ecad_model::RouteId, to: f64, look: &dyn ecad_model::look::Look,
) -> Result<Option<Op>, CmdError> {
    let route = doc.routes().get(&r).ok_or(CmdError::refused(NOT_A_LINE))?;
    if crate::wires::labels::shows_cable_text(doc, r, look) {
        return Err(CmdError::refused(CABLE_TEXT_ONCE));
    }
    let mut places = route.label_places();
    if places.is_empty() {
        let draws = crate::styles::wire::WireDraws::new(doc);
        let shown = crate::wires::labels::labels_measured(
            doc,
            &crate::wires::routes::LineWires::new(doc),
            route.page,
            &std::collections::BTreeSet::new(),
            look,
            &draws,
        );
        places.extend(shown.iter().find(|l| l.rep == rep && !matches!(l.which, Which::End(_))).and_then(|l| route.along(l.at)).map(|(s, _)| s));
    }
    if places.iter().all(|s| (s - to).abs() > SAME_PLACE_MM) {
        places.push(to);
    }
    if places.len() > MAX_PLACES {
        return Err(CmdError::refused(format!("A line shows its number at {MAX_PLACES} places at most. Nothing was changed.")));
    }
    let after = ecad_model::Route { label_at: places, ..route.clone() };
    Ok((after != *route).then(|| Op::ModifyRoute { id: r, before: route.clone(), after }))
}

/// `textplace` for a cable's length: beside the core line nearest page point `at` on the open page, or back beside the
/// first core with `reset`.
///
/// # Errors
/// No page open or no such cable, anything but `at` or `reset` asked, or no length shown there.
fn place_cable_length(p: &TextplaceParams, cx: &mut Cx<'_>) -> Result<Outcome<TextplaceReply>, CmdError> {
    let (doc, look) = (cx.doc, cx.look);
    let page = cx.page.ok_or(CmdError::refused("Open a page first."))?;
    let cable = p.cable.ok_or(CmdError::refused("cable_length needs the cable."))?;
    let reset = p.reset == Some(true);
    let named = p.representation.is_some() || p.wire.is_some() || p.route.is_some() || p.leg.is_some() || p.place.is_some();
    if named || p.anchor.is_some() || p.justify.is_some() || p.shown.is_some() || p.rotation.is_some() || p.another.is_some() {
        return Err(CmdError::refused("A cable's length takes at or reset; showtext hides it."));
    }
    if reset == p.at.is_some() {
        return Err(CmdError::refused(if reset { RESET_ALONE } else { NOTHING_TO_DO }));
    }
    let ops = cable_length_ops(doc, page, cable, p.at.map(|a| a.0), look)?;
    let (changed, label) = (!ops.is_empty(), if reset { "Reset cable length place" } else { MOVE_CABLE_LENGTH });
    let line = crate::cables::layout::length_place(doc, page, cable, look)
        .and_then(|(_, lines)| doc.representations_of(Subject::Route(*lines.first()?)).next())
        .map(|(id, _)| id)
        .ok_or(CmdError::refused(NOT_A_LINE))?;
    Ok(Outcome::edit_then(label.to_string(), ops, move |doc| {
        let now = crate::cables::layout::length_place(doc, page, cable, look);
        let stored = |r: &ecad_model::RouteId| doc.routes().get(r).is_some_and(|x| x.length_at.is_some());
        TextplaceReply {
            representation: line,
            kind: PlacedText::CableLength,
            anchor: None,
            justify: None,
            shown: now.is_some(),
            stored: now.as_ref().is_some_and(|(_, lines)| lines.iter().any(stored)),
            at: now.map(|(p, _)| Point(p)),
            rotation: ecad_model::TextTurn::Upright,
            changed,
        }
    }))
}

/// The History label of a cable's length moved along its cores.
pub const MOVE_CABLE_LENGTH: &str = "Move cable length";

/// The ops that put the length of `cable`, drawn as text on `page`, beside its core line nearest `at` (none: back to the
/// automatic place). Nothing when it is there already.
///
/// # Errors
/// The cable shows no length on that page, or the point is not a finite place.
pub fn cable_length_ops(
    doc: &Document, page: ecad_model::PageId, cable: ecad_model::CableId, at: Option<ecad_model::Pt>, look: &dyn Look,
) -> Result<Vec<Op>, CmdError> {
    let (_, lines) = crate::cables::layout::length_place(doc, page, cable, look)
        .ok_or(CmdError::refused("That cable shows no length on this page: it is drawn as text and has a length typed when it does."))?;
    let on = match at {
        None => None,
        Some(p) if !p.is_finite() => return Err(CmdError::refused(BAD_POINT)),
        Some(p) => lines
            .iter()
            .filter_map(|r| {
                let route = doc.routes().get(r)?;
                let (s, _) = route.along(p)?;
                Some((route.point_at(s)?.2.dist(p), *r, s))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, r, s)| (r, s)),
    };
    let mut ops = Vec::new();
    for id in lines.into_iter().collect::<std::collections::BTreeSet<_>>() {
        let Some(route) = doc.routes().get(&id) else { continue };
        let length_at = on.filter(|(r, _)| *r == id).map(|(_, s)| s);
        if route.length_at != length_at {
            ops.push(Op::ModifyRoute { id, before: route.clone(), after: ecad_model::Route { length_at, ..route.clone() } });
        }
    }
    Ok(ops)
}

/// The op placing wire label `which` of line `rep` at the place on the line nearest page point `at` (`None`: back to the
/// automatic place; of several, that one goes); `None` when it is already so.
///
/// # Errors
/// The representation is not a line, the point is not a finite place, or the line has no such leg or place.
pub fn wire_label_op(doc: &Document, rep: RepresentationId, which: Which, at: Option<ecad_model::Pt>) -> Result<Option<Op>, CmdError> {
    let Some(Subject::Route(r)) = doc.representations().get(&rep).map(|x| x.subject) else { return Err(CmdError::refused(NOT_A_LINE)) };
    let route = doc.routes().get(&r).ok_or(CmdError::refused(NOT_A_LINE))?;
    let label_at = label_places(route, which, at)?;
    let after = ecad_model::Route { label_at, ..route.clone() };
    Ok((after != *route).then(|| Op::ModifyRoute { id: r, before: route.clone(), after }))
}

/// Where `route` keeps its labels once label `which` is at `at` (`None`: placed by the program again).
///
/// # Errors
/// The point is not a finite place, or the line has no such leg or place.
pub(crate) fn label_places(route: &ecad_model::Route, which: Which, at: Option<ecad_model::Pt>) -> Result<Vec<f64>, CmdError> {
    let along = |p: ecad_model::Pt| route.along(p).map(|x| x.0).ok_or(CmdError::refused(BAD_POINT));
    let others = |l: usize| route.label_at.iter().copied().filter(move |x| route.leg_of(*x) != Some(l)).collect::<Vec<f64>>();
    Ok(match (which, at) {
        (Which::Only, None) => Vec::new(),
        (Which::Only, Some(p)) => {
            // Of several, the nearest goes there.
            let (to, mut places) = (along(p)?, route.label_places());
            match places.iter_mut().min_by(|a, b| (**a - to).abs().total_cmp(&(**b - to).abs())) {
                Some(near) => *near = to,
                None => places.push(to),
            }
            places
        }
        (Which::Leg(l), Some(p)) => {
            let mut v = others(l);
            v.push(route.along_leg(l, p).ok_or(CmdError::refused(NO_SUCH_LEG))?);
            v
        }
        (Which::Leg(l), None) => others(l),
        (Which::Stretch(x), at) => {
            let mut places = route.label_places();
            let to = at.map(along).transpose()?;
            match (x.stored.and_then(|s| places.iter().position(|p| *p == s)), to) {
                (Some(i), Some(to)) => places.splice(i..=i, [to]).for_each(drop),
                (Some(i), None) => _ = places.remove(i),
                (None, to) => places.extend(to),
            }
            places
        }
        (Which::End(_), _) => return Err(CmdError::refused(END_STAYS)),
        (Which::Place(n), at) => {
            let mut places = route.label_places();
            let place = places.get_mut(n).ok_or(CmdError::refused(NO_SUCH_PLACE))?;
            match at {
                Some(p) => *place = along(p)?,
                None => _ = places.remove(n),
            }
            places
        }
    })
}

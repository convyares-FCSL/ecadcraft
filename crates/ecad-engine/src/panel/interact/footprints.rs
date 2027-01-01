//! Placing footprints from the list of devices still to place, and moving, turning, removing and deleting what
//! is on a panel layout page.
//!
//! # Semantics
//! - Placing takes the devices still to place in tag order; the outline at real size follows the cursor, a rail
//!   device over a rail sits on its centre line butted against its neighbours, and a problem (off the face,
//!   overlapping, past the rail's end) turns it the warning colour and says why in the intent line. Nothing is
//!   refused for it.
//! - A device in another enclosure, or at a location in none, asks before it moves (`[Move/Leave] <Leave>`); one with no location is
//!   proposed the enclosure's.
//! - Moving and copying are a base point and a second point; over another view it goes there. Copying a device makes a new one, so its
//!   form first asks, naming the tag it is to have.
//! - Moving takes a pick of several things too, given by their handles: they go as far as the first of them. What a second point does
//!   is worked out from the things moved alone; what they carry is found once, when they are picked.

use ecad_canvas::doc::{Entity, Handle};
use ecad_canvas::geom::Vec2;
use ecad_canvas::session::HELD;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::panel::geometry::{Rect, footprint_rect, item_rect};
use ecad_electrical::panel::pick::{PanelHit, object_at, on_rail, problem, rail_under};
use ecad_electrical::panel::{footprint_area, footprint_size, to_place};
use ecad_model::Word;
use ecad_model::objects::panel::{Face, FacePt, Mounting, PanelItemKind, PanelPlacement, QuarterTurn, Size2};
use ecad_model::{DeviceId, Document, PanelItemId, Subject};
use serde_json::{Value, json};

use super::{PanelPage, WARNING_ACI, face_keyword, mm};
use crate::panel::draw::PanelObject;
use crate::pointer::pick::{can_start, read};
use crate::pointer::preview::ATTACHED_ACI;
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, commit, other, safely};

/// Refusal of `placefootprint`'s form on another kind of page.
pub(crate) const FOOTPRINTS_ON_PANEL: &str = "Panel footprints go on a panel layout page.";

/// Refusal of a pick with nothing of the panel under it.
const NOTHING_THERE: &str = "Nothing on the panel there.";

/// The devices still to place on `page`'s enclosure, in tag order.
fn queue(doc: &Document, page: &PanelPage) -> Vec<DeviceId> {
    let mut v: Vec<(String, DeviceId)> = to_place(doc, page.id).into_iter().map(|d| (ecad_electrical::devices::tags::tag_words(doc, d), d)).collect();
    v.sort();
    v.into_iter().map(|(_, d)| d).collect()
}

/// `placefootprint`: the click-based form.
pub(crate) fn placefootprint(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, FOOTPRINTS_ON_PANEL)?;
    let typed = page.first_face();
    Ok(Box::new(Safe(PlaceForm { page, current: None, skip: 0, turn: QuarterTurn::R0, typed, asking: None })))
}

/// A question the place form is asking.
#[derive(Clone)]
enum Ask {
    /// A device by its tag.
    Tag,
    /// Whether a device at another location moves: the placement waiting for the answer.
    Location(PanelPlacement),
}

struct PlaceForm {
    page: PanelPage,
    /// A device chosen by its tag, before the list's.
    current: Option<DeviceId>,
    /// How many rows of the list **Next** skipped.
    skip: usize,
    turn: QuarterTurn,
    typed: Face,
    asking: Option<Ask>,
}

/// What the form knows of the device being placed.
struct Placing {
    device: DeviceId,
    tag: String,
    size: Size2,
    rail_device: bool,
}

impl PlaceForm {
    fn placing(&self, doc: &Document) -> Option<Placing> {
        let device = self.current.or_else(|| {
            let q = queue(doc, &self.page);
            q.get(self.skip % q.len().max(1)).copied()
        })?;
        let size = footprint_size(doc, device).size;
        let size = if self.turn.is_sideways() { Size2::new(size.height.0, size.width.0) } else { size };
        let rail_device = doc.sheet_of(device).is_some_and(|s| s.mounting == Some(Mounting::Rail));
        Some(Placing { device, tag: ecad_electrical::devices::tags::tag_words(doc, device), size, rail_device })
    }

    /// Where a footprint goes for a point on a face: on a rail's centre line, butted, for a rail device over one.
    fn place_at(&self, doc: &Document, p: &Placing, face: Face, at: FacePt) -> PanelPlacement {
        let rail = p.rail_device.then(|| rail_under(doc, self.page.id, face, at)).flatten();
        let at = rail.map_or(at, |r| on_rail(doc, r, Some(p.device), p.size, at));
        // A device on a rail is where its rail is.
        let plate = if rail.is_none() { ecad_electrical::panel::commands::plate_under(doc, self.page.id, face, at) } else { None };
        let place = PanelPlacement { face, at, turn: self.turn, rail, plate, in_3d: None };
        PanelPlacement { at: doc.middle_of(p.device, &place), ..place }
    }

    fn read<T>(&self, s: &Session, f: impl FnOnce(&Document) -> T) -> R<T> {
        read(s, |p, _| Ok(f(p.ledger.document()))).map_err(other)
    }

    /// A device named by its tag, refused when it cannot be placed.
    fn choose(&mut self, s: &Session, text: &str) -> R<Step> {
        let found = self.read(s, |doc| {
            let d = ecad_electrical::connectors::commands::device(doc, Some(text.trim())).ok().flatten()?;
            let why = if let Some(f) = ecad_electrical::panel::footprint_of(doc, d) {
                let rail = f.place.rail.and_then(|r| {
                    ecad_electrical::panel::checks::run_numbers(doc, self.page.id).into_iter().find(|(id, _)| *id == r).map(|(_, n)| n.to_lowercase())
                });
                let at = rail.map_or_else(|| f.place.face.name().to_string(), |r| format!("{}, {r}", f.place.face.name()));
                Some(format!("{} is already on the panel ({at}); use Move.", ecad_electrical::devices::tags::tag_words(doc, d)))
            } else if doc.sheet_of(d).is_some_and(|s| s.mounting == Some(Mounting::Elsewhere)) {
                Some(format!("{} mounts elsewhere; change its mounting to place it.", ecad_electrical::devices::tags::tag_words(doc, d)))
            } else {
                None
            };
            Some((d, why))
        })?;
        match found {
            None => Err(other(format!("No device {}.", text.trim()))),
            Some((_, Some(why))) => Err(other(why)),
            Some((d, None)) => {
                self.current = Some(d);
                self.asking = None;
                Ok(Step::Continue)
            }
        }
    }

    fn commit_place(&mut self, s: &mut Session, device: DeviceId, place: PanelPlacement, location: &str) -> R<Step> {
        let mut params: Value = json!({
            "device": device.hex(),
            "page": self.page.page.hex(),
            "face": place.face.word(),
            "at": [place.at.x.0, place.at.y.0],
            "turn": place.turn.word(),
            "location": location,
        });
        if let Some(r) = place.rail {
            params["rail"] = json!(r.hex());
        }
        if let Some(plate) = place.plate {
            params["plate"] = json!(plate.hex());
        }
        self.asking = None;
        if let Err(e) = commit(s, "placefootprint", &params) {
            s.echo(e.to_string());
            return Ok(Step::Continue);
        }
        self.current = None;
        self.turn = QuarterTurn::R0;
        self.finished(s)
    }

    /// Done, with its echo, when nothing is left to place.
    fn finished(&mut self, s: &mut Session) -> R<Step> {
        let left = self.read(s, |doc| queue(doc, &self.page).len())?;
        if left == 0 && self.current.is_none() {
            let words = self.read(s, |doc| ecad_electrical::panel::nothing_to_place(doc, self.page.id))?;
            s.echo(words);
            return Ok(Step::Done);
        }
        self.skip = self.skip.min(left.saturating_sub(1));
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (self.asking.clone(), i) {
            (_, Input::Cancel) => Ok(Step::Cancel),
            (Some(Ask::Tag), Input::Enter) => {
                self.asking = None;
                Ok(Step::Continue)
            }
            (Some(Ask::Tag), Input::Text(t) | Input::Keyword(t)) => self.choose(s, &t),
            (Some(Ask::Location(place)), i) => {
                let answer = match i {
                    Input::Keyword(k) | Input::Text(k) => k.trim().to_ascii_lowercase(),
                    _ => String::new(),
                };
                let mode = if answer.starts_with('m') { "move" } else { "propose" };
                let device = self.read(s, |doc| self.placing(doc).map(|p| p.device))?.ok_or_else(|| other("Nothing to place."))?;
                self.commit_place(s, device, place, mode)
            }
            (None, Input::Enter) => Ok(Step::Done),
            (None, Input::Keyword(k) | Input::Text(k)) => {
                if let Some(face) = face_keyword(&k) {
                    self.typed = self.page.has(face)?;
                    return Ok(Step::Continue);
                }
                // A keyword, or any start of one (`r`, `ro`, `rotate`).
                let word = k.trim().to_ascii_lowercase();
                let is = |kw: &str| !word.is_empty() && kw.starts_with(word.as_str());
                if is("rotate") {
                    self.turn = self.turn.next();
                } else if is("next") {
                    self.current = None;
                    self.skip += 1;
                } else if is("list") {
                    s.echo("The Devices panel lists them under Not in panel yet.");
                } else if is("tag") {
                    self.asking = Some(Ask::Tag);
                } else {
                    return Err(other(format!("\"{word}\" is not an option here.")));
                }
                Ok(Step::Continue)
            }
            (None, Input::Point(p)) => {
                let (face, at) = self.page.point(s, p, self.typed).ok_or_else(|| other(super::OFF_FACES))?;
                let home = self.page.id;
                let planned = self.read(s, |doc| {
                    let placing = self.placing(doc)?;
                    let place = self.place_at(doc, &placing, face, at);
                    let elsewhere = ecad_electrical::locations::location_id(doc, placing.device)
                        .filter(|_| ecad_electrical::panel::enclosure_of(doc, placing.device) != Some(home))
                        .map(|l| doc.project().location_designation(l).unwrap_or_else(|| l.short()));
                    Some((placing.device, place, elsewhere))
                })?;
                let Some((device, place, elsewhere)) = planned else {
                    let words = self.read(s, |doc| ecad_electrical::panel::nothing_to_place(doc, self.page.id))?;
                    return Err(other(words));
                };
                if elsewhere.is_some() {
                    self.asking = Some(Ask::Location(place));
                    return Ok(Step::Continue);
                }
                self.commit_place(s, device, place, "propose")
            }
            _ => Ok(Step::Continue),
        }
    }

    /// The outline under the cursor: where it would go, and its problem, if any.
    fn under(&self, s: &Session, cursor: Vec2) -> Option<(Placing, PanelPlacement, Option<String>)> {
        let (face, at) = self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(cursor))?;
        self.read(s, |doc| {
            let p = self.placing(doc)?;
            let place = self.place_at(doc, &p, face, at);
            let why = problem(doc, self.page.id, p.device, footprint_size(doc, p.device).size, &place);
            Some((p, place, why))
        })
        .ok()
        .flatten()
    }
}

impl Interactive for PlaceForm {
    fn name(&self) -> &'static str {
        "PLACEFOOTPRINT"
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        safely(s, "placefootprint", |s| self.finished(s))
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let doc_read = |f: &dyn Fn(&Document) -> Option<String>| read(s, |p, _| Ok(f(p.ledger.document()))).ok().flatten();
        match self.asking {
            Some(Ask::Tag) => return Prompt::new("Device tag to place", Accept::TEXT),
            Some(Ask::Location(_)) => {
                let text = doc_read(&|doc| {
                    let p = self.placing(doc)?;
                    let l = ecad_electrical::locations::location_id(doc, p.device)?;
                    let code = doc.project().location_designation(l).unwrap_or_else(|| l.short());
                    Some(format!("Location: {} is {code}. Move it to {}? [Move/Leave] <Leave>", p.tag, self.page.code))
                });
                return Prompt::new(text.unwrap_or_else(|| "Move it? [Move/Leave] <Leave>".into()), Accept::TEXT).kw(&["Move", "Leave"]);
            }
            None => {}
        }
        let head = doc_read(&|doc| {
            let p = self.placing(doc)?;
            Some(format!("Place {} ({} \u{d7} {})", p.tag, mm(p.size.width.0).trim_end_matches(" mm"), mm(p.size.height.0)))
        });
        let Some(head) = head else {
            let words = doc_read(&|doc| Some(ecad_electrical::panel::nothing_to_place(doc, self.page.id))).unwrap_or_default();
            return Prompt::new(words, Accept::POINT);
        };
        let under = self.under(s, s.cursor);
        let on = under.as_ref().filter(|(_, p, _)| p.plate.is_some()).map_or_else(String::new, |(_, p, _)| self.page.on_words(s, p.face, p.at));
        let why = under.and_then(|(_, _, w)| w).map(|w| format!(" {w}")).unwrap_or_default();
        Prompt::new(format!("{head}{on}: click on a view.{why} [Rotate/Next/List/Tag] <{}>", self.typed.name()), Accept::POINT)
            .kw(&["Rotate", "Next", "List", "Tag", "Door", "Plate"])
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "placefootprint", |s| self.step(s, i))
    }
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if self.asking.is_some() {
            return Vec::new();
        }
        let Some((p, place, why)) = self.under(s, cursor) else { return Vec::new() };
        let aci = if why.is_some() { WARNING_ACI } else { ATTACHED_ACI };
        let r = footprint_rect(footprint_size_unturned(&p, self.turn), (place.at, place.turn));
        let mut out: Vec<Entity> = PanelPage::coloured(s, self.page.outline(place.face, &r), aci).into_iter().collect();
        if let (Some(px), Some(c)) = (crate::pointer::pick::pixel(s), self.page.page_pt(place.face, place.at)) {
            out.push(crate::pointer::preview::preview_text(s, c, px, p.tag.clone(), aci));
        }
        // The rail it sits on, ringed; the hole of a device that goes through a door or wall under it.
        let extra = self.read(s, |doc| {
            let rail = place
                .rail
                .and_then(|r| doc.panel_items().get(&r))
                .and_then(|it| item_rect(&it.kind))
                .and_then(|rr| self.page.outline(place.face, &rr));
            let cut = doc.sheet_of(p.device).and_then(|s| ecad_electrical::panel::hole_on(&s, place.face)).and_then(|c| match c {
                ecad_model::objects::panel::CutOutShape::Round { diameter } => self.page.circle(place.face, place.at, diameter.0),
                rect => self.page.outline(place.face, &Rect::centred(place.at, rect.extent())),
            });
            (rail, cut)
        });
        if let Ok((rail, cut)) = extra {
            out.extend(PanelPage::coloured(s, rail, ATTACHED_ACI));
            out.extend(PanelPage::coloured(s, cut, aci));
        }
        out
    }
}

/// The device's front size before its turn (the placement turns it again).
fn footprint_size_unturned(p: &Placing, turn: QuarterTurn) -> Size2 {
    if turn.is_sideways() { Size2::new(p.size.height.0, p.size.width.0) } else { p.size }
}

/// What a pick form acts on.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Picked {
    Footprint(DeviceId, Face),
    Item(PanelItemId, Face, Option<Rect>),
}

impl Picked {
    fn face(&self) -> Face {
        match self {
            Picked::Footprint(_, f) | Picked::Item(_, f, _) => *f,
        }
    }

    /// The JSON key and value naming it.
    fn param(&self) -> (&'static str, String) {
        match self {
            Picked::Footprint(d, ..) => ("device", d.hex()),
            Picked::Item(i, ..) => ("item", i.hex()),
        }
    }
}

/// What shapes `handles` of the open page are parts of, each once and in their order; the first is what a pick means.
fn picked_of(s: &Session, handles: &[Handle]) -> R<Vec<Picked>> {
    let found = read(s, |pr, page| {
        let doc = pr.ledger.document();
        let Some(map) = pr.pages.get(&page).map(|v| &v.map) else { return Ok(Vec::new()) };
        let mut seen = std::collections::HashSet::new();
        let things = handles.iter().filter_map(|h| match map.get(*h)? {
            Mapped::Panel(of @ (PanelObject::Footprint(_) | PanelObject::Item(_))) => seen.insert(of).then_some(of),
            _ => None,
        });
        let picked = things.filter_map(|of| match of {
            PanelObject::Footprint(rep) => {
                let r = doc.representations().get(&rep)?;
                let Subject::Device(d) = r.subject else { return None };
                Some(Picked::Footprint(d, r.form.footprint()?.face))
            }
            PanelObject::Item(i) => doc.panel_items().get(&i).map(|it| Picked::Item(i, it.face, item_rect(&it.kind))),
            _ => None,
        });
        Ok(picked.collect())
    });
    found.map_err(other)
}

/// What is under input point `p`.
pub(super) fn pick_at(s: &Session, page: &PanelPage, p: Vec2) -> R<Picked> {
    let (face, at) = page.point(s, p, page.first_face()).ok_or_else(|| other(super::OFF_FACES))?;
    let tol = page.tolerance(s);
    let hit = read(s, |pr, _| {
        let doc = pr.ledger.document();
        Ok(object_at(doc, page.id, face, at, tol).map(|h| match h {
            PanelHit::Footprint(f) => Picked::Footprint(f.device, f.place.face),
            PanelHit::Item(i) => Picked::Item(i, face, doc.panel_items().get(&i).and_then(|it| item_rect(&it.kind))),
        }))
    })
    .map_err(other)?;
    hit.ok_or_else(|| other(NOTHING_THERE))
}

/// `panelmove`: the click-based form.
pub(crate) fn panelmove(s: &Session) -> R<Box<dyn Interactive>> {
    carry(s, false)
}

/// `panelcopy`: the click-based form.
pub(crate) fn panelcopy(s: &Session) -> R<Box<dyn Interactive>> {
    carry(s, true)
}

fn carry(s: &Session, copies: bool) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    Ok(Box::new(Safe(MoveForm { page, copies, picked: None, with: Vec::new(), carried: Vec::new(), held: false, asks: None, base: None })))
}

struct MoveForm {
    page: PanelPage,
    /// It leaves the picked one where it is and puts a copy.
    copies: bool,
    /// What it asks before a device is copied: the copy is a new device.
    asks: Option<String>,
    picked: Option<Picked>,
    /// What else is moved as far.
    with: Vec<Picked>,
    /// What the rails and fitted plates among these carry covers now, on its face.
    carried: Vec<(Face, Rect)>,
    /// It is dragged with the button down.
    /// The things are held with the button down ([`HELD`]): the pointer is anywhere on them, so no object snap pulls it.
    held: bool,
    base: Option<FacePt>,
}

/// Where a move puts a thing.
struct Landing {
    covers: Rect,
    /// What the rail it is then on covers.
    rail: Option<Rect>,
}

impl MoveForm {
    /// Takes `picked`, and `others` with it.
    fn take(&mut self, s: &Session, picked: Picked, others: Vec<Picked>) -> R<()> {
        if self.copies {
            self.asks = Self::question(s, picked)?;
        }
        self.picked = Some(picked);
        self.with = if self.copies { Vec::new() } else { others };
        if self.copies {
            return Ok(());
        }
        let enclosure = self.page.id;
        let things: Vec<Picked> = std::iter::once(picked).chain(self.with.iter().copied()).collect();
        let carriers: Vec<PanelItemId> = things.iter().filter_map(|t| if let Picked::Item(i, ..) = t { Some(*i) } else { None }).collect();
        let found = read(s, |p, _| {
            let doc = p.ledger.document();
            let items = doc.panel_items();
            let carries = |id: &PanelItemId| carriers.contains(id) && items.get(id).is_some_and(|it| it.is_rail() || it.is_fitted_plate());
            let rides = |on: Option<PanelItemId>| on.is_some_and(|id| carries(&id));
            let device_rides = |place: &PanelPlacement| {
                rides(place.rail) || rides(place.plate) || rides(place.rail.and_then(|r| items.get(&r)).and_then(|it| it.plate))
            };
            // What follows another thing is no thing to move beside it.
            let with = self.with.iter().copied().filter(|t| match t {
                Picked::Footprint(d, _) => !ecad_electrical::panel::footprint_of(doc, *d).is_some_and(|f| device_rides(&f.place)),
                Picked::Item(i, ..) => items
                    .get(i)
                    .is_some_and(|it| !rides(it.plate) && !matches!(it.kind, PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. })),
            });
            let with: Vec<Picked> = with.collect();
            let mut carried = Vec::new();
            if carriers.iter().any(carries) {
                let devices = ecad_electrical::panel::footprints(doc, enclosure).into_iter().filter(|f| device_rides(&f.place));
                carried.extend(devices.map(|f| (f.place.face, footprint_area(doc, &f))));
                let on_plates = items.values().filter(|it| rides(it.plate));
                carried.extend(on_plates.filter_map(|it| Some((it.face, item_rect(&it.kind)?))));
            }
            Ok((with, carried))
        });
        (self.with, self.carried) = found.map_err(other)?;
        Ok(())
    }

    /// The side `own` ends on when what is picked goes to `face`.
    fn side(&self, own: Face, face: Face) -> Face {
        if self.picked.is_some_and(|p| p.face() == face) { own } else { face }
    }

    /// The face and move a second point gives: the face under a click (the object's own when off both, and for a typed
    /// distance), and how far. `None` for a click in a depth view.
    fn target(&self, s: &Session, p: Vec2, clicked: bool) -> Option<(Face, [f64; 2])> {
        let (picked, base) = (self.picked?, self.base?);
        if clicked && self.page.layout.is_over_depth(&self.page.enclosure, crate::pointer::pick::pt(p)) {
            return None;
        }
        let face = if clicked { self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(p)).map(|(f, _)| f) } else { None };
        let face = face.unwrap_or(picked.face());
        let at = self.page.cursor_on(p, face)?;
        let at = if clicked && s.settings.snapmode { ecad_electrical::panel::pick::snapped(at, self.page.snap) } else { at };
        // A distance typed comes back from the page's scale as it was typed.
        let whole = |mm: f64| (mm * 1e6).round() / 1e6;
        Some((face, [whole(at.x.0 - base.x.0), whole(at.y.0 - base.y.0)]))
    }

    /// Where `thing` lands on `face`: a device keeps to its rail, or takes one, where the pointer is not on its line.
    fn landing(&self, s: &Session, thing: Picked, face: Face, by: [f64; 2]) -> Option<Landing> {
        let d = match thing {
            Picked::Item(.., r) => return r.map(|r| Landing { covers: r.shifted(by), rail: None }),
            Picked::Footprint(d, _) => d,
        };
        let found = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(ecad_electrical::panel::footprint_of(doc, d).map(|f| {
                let place = ecad_electrical::panel::commands::landing(doc, self.page.id, &f, by, Some(face));
                let rail = place.rail.and_then(|r| doc.panel_items().get(&r)).and_then(|it| item_rect(&it.kind));
                Landing { covers: footprint_area(doc, &ecad_electrical::panel::Footprint { place, ..f }), rail }
            }))
        });
        found.ok().flatten()
    }

    /// The fitted plate the second point puts the picked thing on, `by` further on `face`: the one its middle comes to stand over.
    /// None for one it is on already, for one it stood over and was not on, and for several things.
    fn plate(&self, s: &Session, face: Face, by: [f64; 2]) -> Option<PanelItemId> {
        let picked = self.picked.filter(|_| self.with.is_empty())?;
        let found = read(s, |p, _| {
            let doc = p.ledger.document();
            let under = |face: Face, at: FacePt| ecad_electrical::panel::commands::plate_under(doc, self.page.id, face, at);
            Ok(match picked {
                Picked::Footprint(d, _) => ecad_electrical::panel::footprint_of(doc, d).and_then(|f| {
                    let to = ecad_electrical::panel::commands::landing(doc, self.page.id, &f, by, Some(face));
                    let over = under(to.face, to.at).filter(|_| to.rail.is_none())?;
                    (to.plate != Some(over) && (f.place.rail.is_some() || under(f.place.face, f.place.at) != Some(over))).then_some(over)
                }),
                Picked::Item(i, from, _) => doc.panel_items().get(&i).filter(|it| it.stands_on_plates()).and_then(|it| {
                    let was = item_rect(&it.kind)?.centre();
                    let over = under(face, FacePt::new(was.x.0 + by[0], was.y.0 + by[1]))?;
                    (it.plate != Some(over) && under(from, was) != Some(over)).then_some(over)
                }),
            })
        });
        found.ok().flatten()
    }

    fn command(&self) -> &'static str {
        if self.copies { "panelcopy" } else { "panelmove" }
    }

    /// ` on gland plate 1`, for the picked thing `by` further on `face`.
    fn on_words(&self, s: &Session, face: Face, by: [f64; 2]) -> String {
        let name = |id| read(s, |p, _| Ok(ecad_electrical::panel::commands::plate_name(p.ledger.document(), id))).ok();
        self.plate(s, face, by).and_then(name).map_or_else(String::new, |n| format!(" on {n}"))
    }

    /// What to ask before a copy of `picked`: nothing for a rail, trunking run or cut-out. Refused for what is not copied.
    fn question(s: &Session, picked: Picked) -> R<Option<String>> {
        let asked = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(match picked {
                Picked::Footprint(d, _) => ecad_electrical::devices::commands::duplicate::next_tag(doc, &p.indexes.tag_high, d)
                    .map(|new| Some(format!("Make {new}, a copy of {}?", ecad_electrical::devices::tags::tag_words(doc, d))))
                    .map_err(|e| e.to_string()),
                Picked::Item(i, ..) => match doc.panel_items().get(&i).and_then(|it| ecad_electrical::panel::commands::not_copied(&it.kind)) {
                    Some(why) => Err(why.to_string()),
                    None => Ok(None),
                },
            })
        });
        asked.map_err(other)?.map_err(other)
    }

    /// The base point on the page.
    fn base_on_page(&self) -> Option<Vec2> {
        self.page.page_pt(self.picked?.face(), self.base?).map(crate::pointer::pick::v2)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Enter | Input::Keyword(_) | Input::Text(_) if self.asks.is_some() => {
                let no = matches!(&i, Input::Keyword(k) | Input::Text(k) if k.trim().to_ascii_lowercase().starts_with('n'));
                self.asks = None;
                if no {
                    self.picked = None;
                }
                Ok(Step::Continue)
            }
            Input::Enter => Ok(Step::Done),
            Input::Keyword(k) if k == HELD && !self.copies => {
                self.held = true;
                Ok(Step::Continue)
            }
            Input::Point(_) if self.asks.is_some() => Ok(Step::Continue),
            Input::Pick(handles) if self.picked.is_none() => {
                let mut things = picked_of(s, &handles)?.into_iter();
                let first = things.next().ok_or_else(|| other(NOTHING_THERE))?;
                self.take(s, first, things.collect())?;
                Ok(Step::Continue)
            }
            Input::Point(p) => match (self.picked, self.base) {
                (None, _) => {
                    let picked = pick_at(s, &self.page, p)?;
                    self.take(s, picked, Vec::new())?;
                    Ok(Step::Continue)
                }
                (Some(picked), None) => {
                    self.base = Some(self.page.on(s, p, picked.face()).ok_or_else(|| other(super::OFF_FACES))?);
                    Ok(Step::Continue)
                }
                (Some(picked), Some(_)) => {
                    let clicked = crate::pointer::pick::from_cursor(s, p);
                    let (face, by) = self.target(s, p, clicked).ok_or_else(|| other(super::OFF_FACES))?;
                    let (key, id) = picked.param();
                    let mut params = json!({ key: id, "by": by });
                    if face != picked.face() {
                        params["face"] = json!(face.word());
                    }
                    if let Some(plate) = self.plate(s, face, by) {
                        params["plate"] = json!(plate.hex());
                    }
                    for (key, id) in self.with.iter().map(Picked::param) {
                        let more = params[format!("{key}s")].take();
                        let mut more = if let Value::Array(v) = more { v } else { Vec::new() };
                        more.push(json!(id));
                        params[format!("{key}s")] = Value::Array(more);
                    }
                    let why = match commit(s, self.command(), &params) {
                        Ok(r) if r["changed"] == false => r["message"].as_str().unwrap_or_default().to_string(),
                        Ok(_) => return Ok(Step::Done),
                        Err(e) => e.to_string(),
                    };
                    // Refused, or there already: it says so and asks for the second point again.
                    s.echo(why);
                    Ok(Step::Continue)
                }
            },
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for MoveForm {
    fn name(&self) -> &'static str {
        if self.copies { "PANELCOPY" } else { "PANELMOVE" }
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if let Some(asks) = &self.asks {
            return Prompt::new(format!("{asks} [Yes/No] <Yes>"), Accept::TEXT).kw(&["Yes", "No"]);
        }
        match (self.picked, self.base) {
            (None, _) if self.copies => Prompt::new("Pick a rail, trunking run, cut-out, fitted plate or device to copy", Accept::POINT),
            (None, _) => Prompt::new("Pick a footprint, rail, trunking run, cut-out or fitted plate to move", Accept::POINT),
            (Some(_), None) => Prompt::new("Base point", Accept::POINT).held(self.held),
            (Some(_), Some(_)) => {
                let to = self.target(s, s.cursor, true);
                let on = to.map_or_else(String::new, |(face, by)| self.on_words(s, face, by));
                let asks = if self.held { "Let go where it goes" } else { "Second point" };
                let p = Prompt::new(format!("{asks}{on}, or type how far"), Accept::POINT).held(self.held).dragged(self.held);
                // Typed in millimetres of the panel, whatever the page's scale.
                match self.base_on_page() {
                    Some(base) => p.measured(base, self.page.layout.face(1.0)),
                    None => p,
                }
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, self.command(), |s| self.step(s, i))
    }
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let (Some(picked), Some((face, by))) = (self.picked, self.target(s, cursor, true)) else { return Vec::new() };
        let mut rails: Vec<(Face, Rect)> = Vec::new();
        let mut covered: Vec<(Face, Rect)> = Vec::new();
        for thing in std::iter::once(picked).chain(self.with.iter().copied()) {
            let side = self.side(thing.face(), face);
            let Some(to) = self.landing(s, thing, side, by) else { continue };
            covered.push((side, to.covers));
            rails.extend(to.rail.map(|r| (side, r)).filter(|r| !rails.contains(r)));
        }
        covered.extend(self.carried.iter().map(|(own, r)| (self.side(*own, face), r.shifted(by))));
        // Where each will stand, and round it the rail it will be on.
        covered.into_iter().chain(rails).filter_map(|(side, r)| PanelPage::coloured(s, self.page.outline(side, &r), ATTACHED_ACI)).collect()
    }
}

/// What a one-pick form does with what it picked.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Rotate,
    Remove,
    Delete,
}

/// `panelrotate`: the click-based form (pick, it turns; repeats).
pub(crate) fn panelrotate(s: &Session) -> R<Box<dyn Interactive>> {
    pick_form(s, Act::Rotate)
}

/// `removefootprint`: the click-based form.
pub(crate) fn removefootprint(s: &Session) -> R<Box<dyn Interactive>> {
    pick_form(s, Act::Remove)
}

/// `deletepanelitem`: the click-based form.
pub(crate) fn deletepanelitem(s: &Session) -> R<Box<dyn Interactive>> {
    pick_form(s, Act::Delete)
}

fn pick_form(s: &Session, act: Act) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    Ok(Box::new(Safe(PickForm { page, act })))
}

struct PickForm {
    page: PanelPage,
    act: Act,
}

impl PickForm {
    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Enter => Ok(Step::Done),
            Input::Point(p) => {
                let picked = pick_at(s, &self.page, p)?;
                let (cmd, params) = match (self.act, picked) {
                    (Act::Rotate, Picked::Footprint(d, ..)) => ("panelrotate", json!({"device": d.hex()})),
                    (Act::Rotate, Picked::Item(i, ..)) => ("panelrotate", json!({"item": i.hex()})),
                    (Act::Remove, Picked::Footprint(d, ..)) => ("removefootprint", json!({"device": d.hex()})),
                    (Act::Remove, Picked::Item(..)) => return Err(other("That is not a footprint; use Delete.")),
                    (Act::Delete, Picked::Item(i, ..)) => ("deletepanelitem", json!({"item": i.hex()})),
                    (Act::Delete, Picked::Footprint(..)) => return Err(other("That is a footprint; use Remove from panel.")),
                };
                if let Err(e) = commit(s, cmd, &params) {
                    s.echo(e.to_string());
                }
                Ok(if self.act == Act::Rotate { Step::Continue } else { Step::Done })
            }
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for PickForm {
    fn name(&self) -> &'static str {
        match self.act {
            Act::Rotate => "PANELROTATE",
            Act::Remove => "REMOVEFOOTPRINT",
            Act::Delete => "DELETEPANELITEM",
        }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let what = match self.act {
            Act::Rotate => "Pick a footprint, rail, trunking run or cut-out to turn 90\u{b0}",
            Act::Remove => "Pick a footprint to remove from the panel",
            Act::Delete => "Pick a rail, trunking run, cut-out, fitted plate or dimension to delete",
        };
        Prompt::new(what, Accept::POINT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, self.name(), |s| self.step(s, i))
    }
}

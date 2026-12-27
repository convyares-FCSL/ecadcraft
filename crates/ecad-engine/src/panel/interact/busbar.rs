//! `panelbusbar` and `panelnote` by clicks: a busbar laid across the devices on a rail, and the note of what is on a panel.
//!
//! # Semantics
//! - The busbars offered are those of this enclosure not in the panel yet, and those with no location; any other is typed by its tag. With
//!   none to offer the form starts with a new one, and **Tag** offers those laid already, to lie elsewhere.
//! - The rail is clicked, on the rail itself or on a device on it. Enter then lays the busbar with Auto ends; a click on a device starts
//!   from there, and the next click ends it. What Auto chooses now is said before it is taken.
//! - A note is typed for the thing clicked. Enter with nothing typed leaves it as it was.

use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::panel::geometry::item_rect;
use ecad_electrical::panel::pick::{PanelHit, object_at, rail_under};
use ecad_electrical::panel::{busbar_ends, busbar_span, is_to_place};
use ecad_model::document::book::Place;
use ecad_model::objects::panel::{BusbarEdge, BusbarEnds, FacePt};
use ecad_model::{DeviceId, DeviceType, Document, PanelItem, PanelItemId, PanelItemKind};
use serde_json::{Value, json};

use super::PanelPage;
use crate::ProjectError;
use crate::pointer::pick::{can_start, read};
use crate::pointer::preview::ATTACHED_ACI;
use crate::properties::forms::{R, Safe, commit, other, safely};

/// `panelbusbar`: the click-based form.
pub(crate) fn panelbusbar(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    let (waiting, laid, new) = read(s, |p, _| {
        let doc = p.ledger.document();
        let new = p.indexes.tag_high.peek_auto(doc, &ecad_electrical::devices::tags::busbar_prefix(doc))?;
        let mut laid: Vec<_> =
            doc.panel_items().values().filter(|it| it.enclosure == page.id).filter_map(PanelItem::busbar).map(|d| (tag_words(doc, d), d)).collect();
        laid.sort();
        Ok((waiting(doc, &page), laid, new))
    })
    .map_err(other)?;
    let stage = if waiting.is_empty() { Stage::Rail(Bar::New) } else { Stage::Which };
    Ok(Box::new(Safe(BusbarForm { page, waiting, laid, new, stage })))
}

/// The busbars to offer on `page`, in tag order: those of its enclosure not in the panel yet, and those with no location.
fn waiting(doc: &Document, page: &PanelPage) -> Vec<(String, DeviceId)> {
    let nowhere =
        |d: DeviceId| doc.devices().get(&d).is_some_and(|x| matches!(x.location, Place::Unset)) && !ecad_electrical::panel::is_placed(doc, d);
    let here = |d: DeviceId| is_to_place(doc, d) && ecad_electrical::panel::enclosure_of(doc, d) == Some(page.id);
    let bars = doc.devices().iter().filter(|(_, x)| matches!(x.device_type, DeviceType::Busbar(_))).map(|(d, _)| *d);
    let mut out: Vec<_> = bars.filter(|d| here(*d) || nowhere(*d)).map(|d| (tag_words(doc, d), d)).collect();
    out.sort();
    out
}

/// The busbar being laid.
#[derive(Clone, Copy, PartialEq)]
enum Bar {
    New,
    Device(DeviceId),
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// Which busbar.
    Which,
    /// Which rail.
    Rail(Bar),
    /// From which device, or Auto.
    From(Bar, PanelItemId),
    /// To which device.
    To(Bar, PanelItemId, DeviceId),
}

struct BusbarForm {
    page: PanelPage,
    waiting: Vec<(String, DeviceId)>,
    /// Those laid in this enclosure already, in tag order.
    laid: Vec<(String, DeviceId)>,
    /// The tag a new one gets.
    new: String,
    stage: Stage,
}

impl BusbarForm {
    fn read<T>(&self, s: &Session, f: impl FnOnce(&Document) -> T) -> R<T> {
        read(s, |p, _| Ok(f(p.ledger.document()))).map_err(other)
    }

    /// The busbars to pick from: those that wait for a place, else those that have one.
    fn offered(&self) -> &[(String, DeviceId)] {
        if self.waiting.is_empty() { &self.laid } else { &self.waiting }
    }

    fn name_of(&self, s: &Session, bar: Bar) -> String {
        match bar {
            Bar::New => format!("New comb busbar {}", self.new),
            Bar::Device(d) => self.read(s, |doc| format!("Comb busbar {}", tag_words(doc, d))).unwrap_or_default(),
        }
    }

    /// The busbar as it would lie on `rail` with `ends`.
    fn laid(&self, doc: &Document, bar: Bar, rail: PanelItemId, ends: BusbarEnds) -> Option<PanelItem> {
        // One not made yet has no runs and no size.
        let device = if let Bar::Device(d) = bar { d } else { DeviceId(0) };
        let on = doc.panel_items().get(&rail)?;
        let kind = PanelItemKind::Busbar { device, rail, ends, edge: BusbarEdge::default() };
        Some(PanelItem { enclosure: on.enclosure, face: on.face, kind, note: None, plate: None, in_3d: None })
    }

    /// The device on `rail` under `at`.
    fn device_on(&self, s: &Session, rail: PanelItemId, p: Vec2) -> R<DeviceId> {
        let (face, at) = self.under(p)?;
        let tol = self.page.tolerance(s);
        let hit = self.read(s, |doc| object_at(doc, self.page.id, face, at, tol))?;
        match hit {
            Some(PanelHit::Footprint(f)) if f.place.rail == Some(rail) => Ok(f.device),
            Some(PanelHit::Footprint(f)) => {
                let tag = self.read(s, |doc| tag_words(doc, f.device))?;
                Err(other(format!("{tag} is not on that rail; a comb busbar lies across devices on one rail.")))
            }
            _ => Err(other("Click a device on the rail.")),
        }
    }

    fn under(&self, p: Vec2) -> R<(ecad_model::Face, FacePt)> {
        self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(p)).ok_or_else(|| other(super::OFF_FACES))
    }

    /// The rail under `p`, or that of the device under it.
    fn rail_at(&self, s: &Session, p: Vec2) -> R<PanelItemId> {
        let (face, at) = self.under(p)?;
        let tol = self.page.tolerance(s);
        let rail = self.read(s, |doc| match object_at(doc, self.page.id, face, at, tol) {
            Some(PanelHit::Footprint(f)) => f.place.rail,
            _ => rail_under(doc, self.page.id, face, at),
        })?;
        rail.ok_or_else(|| other("Click a rail, or a device on one: a comb busbar lies across devices on a rail."))
    }

    fn lay(&self, s: &mut Session, bar: Bar, rail: PanelItemId, ends: BusbarEnds) -> R<Step> {
        let mut params: Value = json!({"rail": rail.hex()});
        if let Bar::Device(d) = bar {
            params["device"] = json!(d.hex());
        }
        if let BusbarEnds::Between { from, to } = ends {
            params["from"] = json!(from.hex());
            params["to"] = json!(to.hex());
        }
        commit(s, "panelbusbar", &params)?;
        Ok(Step::Done)
    }

    fn which(&mut self, s: &Session, text: &str) -> R<Step> {
        let t = text.trim();
        let bar = if t.is_empty() {
            self.offered().first().map_or(Bar::New, |w| Bar::Device(w.1))
        } else if ["n", "new", &self.new.to_ascii_lowercase()].contains(&t.to_ascii_lowercase().as_str()) {
            Bar::New
        } else {
            let found = self.read(s, |doc| {
                let d = ecad_electrical::connectors::commands::device(doc, Some(t)).ok().flatten()?;
                let is_bar = doc.devices().get(&d).is_some_and(|x| matches!(x.device_type, DeviceType::Busbar(_)));
                Some((d, is_bar))
            })?;
            match found {
                Some((d, true)) => Bar::Device(d),
                Some((_, false)) => return Err(other(format!("{t} is not a comb busbar."))),
                None => return Err(other(format!("No device {t}."))),
            }
        };
        self.stage = Stage::Rail(bar);
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (self.stage, i) {
            (_, Input::Cancel) => Ok(Step::Cancel),
            (Stage::Which, Input::Enter) => self.which(s, ""),
            (Stage::Which, Input::Text(t) | Input::Keyword(t)) => self.which(s, &t),
            (Stage::Rail(_), Input::Enter) => Ok(Step::Done),
            (Stage::Rail(_), Input::Text(t) | Input::Keyword(t)) => {
                if !["t", "tag"].contains(&t.trim().to_ascii_lowercase().as_str()) {
                    return Err(other(format!("\"{t}\" is not an option here.")));
                }
                self.stage = Stage::Which;
                Ok(Step::Continue)
            }
            (Stage::Rail(bar), Input::Point(p)) => {
                self.stage = Stage::From(bar, self.rail_at(s, p)?);
                Ok(Step::Continue)
            }
            (Stage::From(bar, rail), Input::Enter) => self.lay(s, bar, rail, BusbarEnds::Auto),
            (Stage::From(bar, rail), Input::Text(t) | Input::Keyword(t)) => {
                if !["a", "auto"].contains(&t.trim().to_ascii_lowercase().as_str()) {
                    return Err(other(format!("\"{t}\" is not an option here.")));
                }
                self.lay(s, bar, rail, BusbarEnds::Auto)
            }
            (Stage::From(bar, rail), Input::Point(p)) => {
                self.stage = Stage::To(bar, rail, self.device_on(s, rail, p)?);
                Ok(Step::Continue)
            }
            (Stage::To(bar, rail, _), Input::Enter) => {
                self.stage = Stage::From(bar, rail);
                Ok(Step::Continue)
            }
            (Stage::To(bar, rail, from), Input::Point(p)) => {
                let to = self.device_on(s, rail, p)?;
                self.lay(s, bar, rail, BusbarEnds::Between { from, to })
            }
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for BusbarForm {
    fn name(&self) -> &'static str {
        "PANELBUSBAR"
    }

    fn prompt(&self, s: &Session) -> Prompt {
        match self.stage {
            Stage::Which => {
                let tags: Vec<String> = self.offered().iter().map(|w| w.0.clone()).collect();
                let first = tags.first().cloned().unwrap_or_default();
                let which = if self.waiting.is_empty() { "pick one to lie elsewhere" } else { "pick one not in the panel yet" };
                let words = format!("Comb busbar to lay: {which}, or [New] for {} <{first}>", self.new);
                Prompt::new(words, Accept::TEXT).kw(&["New"]).offer(tags).default(first)
            }
            Stage::Rail(bar) => {
                let words = format!("{}: click the rail it lies on", self.name_of(s, bar));
                if self.offered().is_empty() {
                    return Prompt::new(words, Accept::POINT);
                }
                Prompt::new(format!("{words}, or [Tag] for another comb busbar"), Accept::POINT).kw(&["Tag"])
            }
            Stage::From(bar, rail) => {
                let auto = self.read(s, |doc| {
                    let (from, to) = busbar_ends(doc, &self.laid(doc, bar, rail, BusbarEnds::Auto)?)?;
                    Some(format!("{} to {}", tag_words(doc, from), tag_words(doc, to)))
                });
                let auto = auto.ok().flatten().unwrap_or_else(|| "none of its runs is on this rail yet".to_string());
                let words = format!("{}: click the first device it lies across, or [Auto] ({auto}) <Auto>", self.name_of(s, bar));
                Prompt::new(words, Accept::POINT).kw(&["Auto"]).default("Auto")
            }
            Stage::To(bar, _, from) => {
                let from = self.read(s, |doc| tag_words(doc, from)).unwrap_or_default();
                Prompt::new(format!("{} from {from}: click the last device", self.name_of(s, bar)), Accept::POINT)
            }
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "panelbusbar", |s| self.step(s, i))
    }

    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let rail_box =
            |rail: PanelItemId| self.read(s, |doc| doc.panel_items().get(&rail).and_then(|it| Some((it.face, item_rect(&it.kind)?)))).ok().flatten();
        let bar_box = |bar: Bar, rail: PanelItemId, ends: BusbarEnds| {
            self.read(s, |doc| self.laid(doc, bar, rail, ends).and_then(|it| Some((it.face, busbar_span(doc, &it)?.bar)))).ok().flatten()
        };
        let shown: Vec<_> = match self.stage {
            Stage::Which => Vec::new(),
            Stage::Rail(_) => self.rail_at(s, cursor).ok().and_then(rail_box).into_iter().collect(),
            Stage::From(bar, rail) => match self.device_on(s, rail, cursor) {
                Ok(d) => bar_box(bar, rail, BusbarEnds::Between { from: d, to: d }).into_iter().collect(),
                Err(_) => rail_box(rail).into_iter().chain(bar_box(bar, rail, BusbarEnds::Auto)).collect(),
            },
            Stage::To(bar, rail, from) => {
                let to = self.device_on(s, rail, cursor).unwrap_or(from);
                bar_box(bar, rail, BusbarEnds::Between { from, to }).into_iter().collect()
            }
        };
        shown.into_iter().filter_map(|(face, r)| PanelPage::coloured(s, self.page.outline(face, &r), ATTACHED_ACI)).collect()
    }
}

/// `panelnote`: the click-based form.
pub(crate) fn panelnote(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    Ok(Box::new(Safe(NoteForm { page, on: None })))
}

struct NoteForm {
    page: PanelPage,
    /// What the note being typed is for, its name and the note it has.
    on: Option<(PanelItemId, String, String)>,
}

impl NoteForm {
    fn item_at(&self, s: &Session, p: Vec2) -> R<(PanelItemId, String, String)> {
        let (face, at) = self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(p)).ok_or_else(|| other(super::OFF_FACES))?;
        let tol = self.page.tolerance(s);
        let found = read(s, |project, _| {
            let doc = project.ledger.document();
            match object_at(doc, self.page.id, face, at, tol) {
                Some(PanelHit::Item(id)) => Ok(doc.panel_items().get(&id).map(|it| {
                    let name = ecad_electrical::panel::commands::item_name(doc, id, it);
                    (id, name, it.note.as_ref().map(ToString::to_string).unwrap_or_default())
                })),
                Some(PanelHit::Footprint(f)) => Err(ProjectError::refused(format!(
                    "{} is a device: type its description in Properties. A note is for what stands beside the devices.",
                    tag_words(doc, f.device)
                ))),
                None => Ok(None),
            }
        });
        found.map_err(other)?.ok_or_else(|| other("Click a rail, trunking run, cut-out, fitted plate, comb busbar or dimension."))
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (self.on.clone(), i) {
            (_, Input::Cancel) => Ok(Step::Cancel),
            (None, Input::Enter) => Ok(Step::Done),
            (None, Input::Point(p)) => {
                self.on = Some(self.item_at(s, p)?);
                Ok(Step::Continue)
            }
            (Some(_), Input::Enter) => {
                self.on = None;
                Ok(Step::Continue)
            }
            (Some((item, _, now)), Input::Text(t) | Input::Keyword(t)) => {
                let note = if !now.is_empty() && t.trim().eq_ignore_ascii_case("clear") { "" } else { t.trim() };
                commit(s, "panelnote", &json!({"item": item.hex(), "note": note}))?;
                self.on = None;
                Ok(Step::Continue)
            }
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for NoteForm {
    fn name(&self) -> &'static str {
        "PANELNOTE"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.on {
            None => Prompt::new("Note: click the rail, trunking run, cut-out, fitted plate or comb busbar it is for", Accept::POINT),
            Some((_, name, now)) if now.is_empty() => Prompt::new(format!("Note for the {name}, one line"), Accept::TEXT),
            Some((_, name, now)) => {
                Prompt::new(format!("Note for the {name}, one line, or [Clear] <{now}>"), Accept::TEXT).kw(&["Clear"]).default(now.clone())
            }
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "panelnote", |s| self.step(s, i))
    }

    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        // What a click would give the note to, outlined before the click; then what it is typed for.
        let id = self.on.as_ref().map(|o| o.0).or_else(|| self.item_at(s, cursor).ok().map(|o| o.0));
        let there = id.and_then(|id| {
            let of = |doc: &Document| {
                let it = doc.panel_items().get(&id)?;
                Some((it.face, item_rect(&it.kind).or_else(|| busbar_span(doc, it).map(|b| b.bar))?))
            };
            read(s, |p, _| Ok(of(p.ledger.document()))).ok().flatten()
        });
        there.and_then(|(face, r)| self.page.outline(face, &r)).into_iter().collect()
    }
}

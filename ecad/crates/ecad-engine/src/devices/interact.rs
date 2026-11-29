//! The interactive forms: Place Symbol with starter
//! symbols and devices, Device Properties and Delete Device. Each commits through its JSON form.
//!
//! A duplicate tag is never a dead end: a tag that exists offers to add the
//! symbol to that device (placing) or to make the device part of it (renaming), with "Choose
//! another" as the other answer.

use crate::ProjectError;
use cadcraft_engine::doc::{Entity, EntityKind};
use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{DeviceId, Placement, Subject};

use crate::devices::commands::PlaceParams;
use crate::pointer::pick::{can_start, in_range, pick, pixel, pt, read};
use crate::pointer::preview::{CONNECTION_POINT_ACI, CONNECTION_POINT_RING_PX, preview_entity, ring_kind};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, other, paper_guard, safely};
use ecad_electrical::commands::input::{OUT_OF_RANGE, TextOrNumber};
use ecad_electrical::devices::commands::place::{PlaceReply, PlacedPoint};
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::symbols::{self, Starter};

/// A prompt that takes a typed text or a click.
const TEXT_OR_POINT: Accept = Accept { point: true, number: false, text: true, select: false, enter: true };

fn prompt(message: impl Into<String>, accept: Accept, keywords: &[&str], default: Option<String>) -> Prompt {
    let mut p = Prompt::new(message, accept).kw(keywords);
    p.default = default;
    p
}

fn yes(i: &Input) -> Option<bool> {
    match i {
        Input::Keyword(k) | Input::Text(k) => {
            let k = k.trim().to_ascii_lowercase();
            if k.starts_with('y') {
                Some(true)
            } else if k.starts_with('c') || k.starts_with('n') {
                Some(false)
            } else {
                None
            }
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- Place Symbol

/// `place`: choose a symbol (typed search, or a click for the default), then click it onto the
/// page as a new device or as another symbol of one; repeat until Enter.
pub(crate) fn place(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let default = read(s, |p, _| Ok(p.defaults.last_placed.and_then(|l| l.starter))).ok().flatten();
    let default = default
        .map(symbols::catalogue::starter)
        .or_else(|| symbols::catalogue::STARTERS.first())
        .ok_or_else(|| other("no starter symbols are built in"))?;
    Ok(Box::new(Safe(Place {
        stage: Stage::Symbol,
        default,
        symbol: None,
        rotation: 0,
        mirror: false,
        join: None,
        tag: None,
        last: None,
        rack: None,
        slot: None,
        project: None,
    })))
}

#[derive(Debug, Clone, PartialEq)]
enum Stage {
    /// Step 1: which symbol.
    Symbol,
    /// Which symbol to add to this device.
    DeviceSymbol(DeviceId),
    /// Step 2: where.
    Point,
    /// Step 2d: which device to join.
    Device,
    /// The tag of the next new device.
    Tag,
    /// The typed tag exists: add the symbol to that device?
    ConfirmJoin(DeviceId, String),
    /// The typed device does not exist: make it a new device with that tag?
    ConfirmNew(String),
    /// Which rack a new card goes in.
    Rack,
    /// Which slot of that rack.
    Slot,
}

struct Place {
    stage: Stage,
    default: &'static Starter,
    symbol: Option<&'static Starter>,
    /// Degrees counter-clockwise: 0, 90, 180 or 270.
    rotation: u16,
    mirror: bool,
    /// The device the next symbol joins.
    join: Option<DeviceId>,
    /// The typed tag of the next new device.
    tag: Option<String>,
    /// The device of the most recent placement in this command.
    last: Option<DeviceId>,
    /// The rack the next card goes in, once answered (`Some(None)`: no rack).
    rack: Option<Option<DeviceId>>,
    /// The slot answered for it (`None`: the next free one).
    slot: Option<u32>,
    /// A project symbol typed by its key (its newest version), placed instead of a
    /// starter: `place {symbol: key}` resolves it the same way.
    project: Option<ProjectPick>,
}

/// Why a project symbol is not added to a device by hand (its `join` default says how it joins).
const PROJECT_JOINS: &str = "A project symbol joins devices as its own Join setting says; place it as a new device.";

/// A project symbol chosen at Place Symbol's first prompt.
#[derive(Debug, Clone)]
struct ProjectPick {
    key: String,
    name: String,
    def: ecad_model::Definition,
}

impl Place {
    fn symbol(&self) -> &'static Starter {
        self.symbol.unwrap_or(self.default)
    }

    /// Take the default (starter) symbol, leaving any project symbol chosen before.
    fn take_default(&mut self) {
        self.symbol = Some(self.default);
        self.project = None;
    }

    /// The definition the next click places: the project symbol's, else the starter's.
    fn definition(&self) -> Option<&ecad_model::Definition> {
        match &self.project {
            Some(p) => Some(&p.def),
            None => self.symbol().definition().ok(),
        }
    }

    /// Whether the next placement is a new card that still needs its
    /// rack answered (the project has a rack).
    fn needs_rack(&self, s: &Session) -> bool {
        let card = ecad_electrical::plc::rack::CardType::of_symbol(self.symbol()).is_some_and(|t| !t.is_rack());
        card && self.join.is_none()
            && self.tag.is_none()
            && self.rack.is_none()
            && read(s, |p, _| Ok(!ecad_electrical::plc::rack::racks(p.ledger.document()).is_empty())).unwrap_or(false)
    }

    /// Whether the next placement is a new card (a card body, not a rack, joining no device).
    fn is_card(&self) -> bool {
        ecad_electrical::plc::rack::CardType::of_symbol(self.symbol()).is_some_and(|t| !t.is_rack()) && self.join.is_none()
    }

    /// ` in -A01 slot 2` (or ` in no rack`) for a new card whose rack was answered.
    fn slot_words(&self, s: &Session) -> String {
        if !self.is_card() {
            return String::new();
        }
        match self.rack {
            Some(Some(r)) => read(s, |p, _| {
                let doc = p.ledger.document();
                let slot = self.slot.or_else(|| ecad_electrical::plc::rack::next_free_slot(doc, r, None));
                Ok(match slot {
                    Some(n) => format!(" in {} slot {n}", ecad_electrical::devices::tags::tag_words(doc, r)),
                    None => format!(" in {}", ecad_electrical::devices::tags::tag_words(doc, r)),
                })
            })
            .unwrap_or_default(),
            Some(None) => " in no rack".into(),
            None => String::new(),
        }
    }

    /// Go on to the insertion point, asking Rack and Slot first for a new card.
    fn go_to_point(&mut self, s: &Session) {
        self.stage = if self.needs_rack(s) { Stage::Rack } else { Stage::Point };
    }

    /// The rack offered by default: the rack of the last card placed, else the only rack.
    fn default_rack(&self, s: &Session) -> Option<DeviceId> {
        read(s, |p, _| {
            let doc = p.ledger.document();
            let last = self.last.or_else(|| p.defaults.last_placed.map(|l| l.device));
            let of_last = last.and_then(|c| match ecad_electrical::plc::rack::rack_ref(doc, c) {
                ecad_electrical::plc::rack::RackRef::Rack(r) => Some(r),
                _ => None,
            });
            Ok(of_last.or_else(|| ecad_electrical::plc::rack::default_rack(doc, None).ok()))
        })
        .ok()
        .flatten()
    }

    fn placement(&self, at: Vec2) -> Placement {
        Placement { origin: pt(at), rotation: Radians::from(Degrees(f64::from(self.rotation))), mirror: self.mirror, scale: 1.0 }
    }

    /// What the next click makes: `new device -K03` or `joins -K01 as 13/14`, with the tag and
    /// labels it will draw.
    fn outcome(&self, s: &Session) -> Option<(String, String, Vec<String>)> {
        if self.project.is_some() {
            return None;
        }
        let sym = self.symbol();
        read(s, |p, _| {
            let doc = p.ledger.document();
            match self.join {
                Some(c) => {
                    let labels = ecad_electrical::devices::placing::join_labels(doc, c, sym, &Default::default())?;
                    let t = ecad_electrical::devices::tags::tag_words(doc, c);
                    Ok((format!("joins {t} as {}", labels.join("/")), t, labels))
                }
                None => {
                    let t = match &self.tag {
                        Some(t) => t.clone(),
                        None => p.indexes.tag_high.peek(doc, &ecad_electrical::devices::prefix_for(doc, sym))?,
                    };
                    Ok((format!("new device {t}"), t, sym.labels()))
                }
            }
        })
        .ok()
    }

    /// Resolve a typed symbol: one match is taken; a device tag goes to the step that adds a symbol to that device.
    fn choose(&mut self, s: &mut Session, text: &str) -> R<Step> {
        let t = text.trim();
        // A typed point that could not be used (not finite, out of range) is no symbol name.
        if t.contains(',') || t.contains('<') {
            return Err(crate::properties::forms::not_a_point(t));
        }
        let device = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(ecad_model::naming::tag::enter_given(t, ecad_electrical::defaults::print::tag_style(doc))
                .ok()
                .and_then(|g| ecad_electrical::devices::tags::holder_of(doc, &g.key(), None)))
        })
        .ok()
        .flatten();
        if t.starts_with('-')
            && let Some(c) = device
        {
            self.stage = Stage::DeviceSymbol(c);
            return Ok(Step::Continue);
        }
        self.project = None;
        // A project symbol's key (its newest version), before the starters'.
        let project = read(s, |p, _| {
            Ok(symbols::project::project_by_key(p.ledger.document(), t)
                .and_then(|v| Some(ProjectPick { key: v.key()?.to_string(), name: v.def.name.to_string(), def: v.def.clone() })))
        })
        .ok()
        .flatten();
        if let Some(pick) = project {
            self.symbol = Some(self.default);
            self.project = Some(pick);
            return Ok(Step::Continue);
        }
        let found = match symbols::catalogue::by_key(t) {
            Some(exact) => vec![exact],
            None => symbols::project::search(t),
        };
        match found.as_slice() {
            [one] => {
                self.symbol = Some(one);
                Ok(Step::Continue)
            }
            [] => match device {
                Some(c) => {
                    self.stage = Stage::DeviceSymbol(c);
                    Ok(Step::Continue)
                }
                None => Err(other(format!("No symbol \"{t}\". Type List to see them."))),
            },
            many => {
                let keys: Vec<&str> = many.iter().map(|s| ecad_model::Word::word(s.key)).collect();
                s.echo(format!("\"{t}\" matches {} symbols: {}.", many.len(), keys.join(", ")));
                Ok(Step::Continue)
            }
        }
    }

    fn list(s: &mut Session) {
        for x in symbols::catalogue::STARTERS {
            s.echo(format!("{:<9} {:<28} -{}  {}", x.key, x.name, x.prefix(), x.labels().join("/")));
        }
    }

    fn place_at(&mut self, s: &mut Session, at: Vec2) -> R<Step> {
        if !in_range(at) {
            return Err(other(OUT_OF_RANGE));
        }
        let sym = self.symbol();
        let key = self.project.as_ref().map_or(ecad_model::Word::word(sym.key), |p| p.key.as_str());
        let name = self.project.as_ref().map_or(sym.name, |p| p.name.as_str()).to_string();
        let rack = match self.rack {
            Some(Some(r)) => Some(Some(r.hex())),
            Some(None) => Some(None),
            None => None,
        };
        let slot = match self.rack {
            Some(Some(_)) => self.slot.map(|n| TextOrNumber::Number(n.into())),
            _ => None,
        };
        let params = PlaceParams {
            symbol: Some(key.to_string()),
            rotation: Some(Degrees(f64::from(self.rotation))),
            mirror: Some(self.mirror),
            device: self.join.map(|c| c.hex()),
            tag: if self.join.is_none() { self.tag.clone() } else { None },
            rack,
            slot,
            ..PlaceParams::at(pt(at))
        };
        let r = crate::commands::call::<crate::devices::commands::Place>(s, params).map_err(|e| other(e.to_string()))?;
        let labels_of = |points: &[PlacedPoint]| points.iter().filter_map(|t| t.label.clone()).collect::<Vec<_>>();
        // What the form says after each place; a terminal or pin that landed on a wire, and a
        // connector half, have said so themselves.
        let (tag, labels, landed, joined, pages, card_placed) = match &r {
            PlaceReply::Symbol(x) => (x.tag.clone(), labels_of(&x.connection_points), x.split.is_some(), x.joined, x.pages.clone(), x.rack.is_some()),
            PlaceReply::Level(x) => (x.tag.clone(), labels_of(&x.connection_points), x.split.is_some(), x.joined, Vec::new(), false),
            PlaceReply::Channel(x) => {
                (x.tag.clone(), x.connection_points.iter().map(|t| t.label.clone()).collect(), false, x.joined, Vec::new(), false)
            }
            PlaceReply::Half(x) => (x.tag.clone(), x.connection_points.iter().map(|t| t.pin.clone()).collect(), true, x.joined, Vec::new(), false),
            PlaceReply::ProjectSymbol(x) => (x.tag.clone(), labels_of(&x.connection_points), false, x.joined, Vec::new(), false),
            PlaceReply::Continuation(_) | PlaceReply::Definition(_) => (String::new(), Vec::new(), false, false, Vec::new(), false),
        };
        let component = r.component();
        if landed {
            if joined {
                self.join = component;
            }
        } else if joined {
            let pages: Vec<String> = pages.iter().map(usize::to_string).collect();
            let pages = if pages.len() == 1 { format!("page {}", pages.join(", ")) } else { format!("pages {}", pages.join(", ")) };
            s.echo(format!("Added {name} {} to {tag} (now on {pages}).", labels.join("/")));
            self.join = component;
        } else if !card_placed {
            s.echo(format!("Placed {tag} ({name}) with connection points {}.", labels.join(", ")));
        }
        // A typed tag names one device; the next click makes a new one with the next number.
        self.tag = None;
        self.last = component;
        // The next card goes in the same rack's next free slot (the Rack keyword changes
        // it), so Enter at the insertion point still ends the command.
        self.slot = None;
        Ok(Step::Continue)
    }

    /// The default answer at "Enter device to join": this command's last device, else the last
    /// device placed with this prefix, else New.
    fn default_device(&self, s: &Session) -> Option<DeviceId> {
        if self.last.is_some() {
            return self.last;
        }
        let prefix = self.symbol().prefix();
        read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(p.defaults.last_placed.map(|l| l.device).filter(|c| {
                ecad_electrical::devices::tags::tag_of(doc, *c).and_then(ecad_model::naming::tag::parse).is_some_and(|(px, _)| px == prefix)
            }))
        })
        .ok()
        .flatten()
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match self.stage.clone() {
            Stage::Symbol | Stage::DeviceSymbol(_) => {
                let device = match &self.stage {
                    Stage::DeviceSymbol(c) => Some(*c),
                    _ => None,
                };
                match i {
                    Input::Keyword(k) if k == "List" => {
                        Self::list(s);
                        Ok(Step::Continue)
                    }
                    // Rotate and Mirror take the default symbol and turn it (Place Symbol, R, as
                    // it always did).
                    Input::Keyword(k) if device.is_none() && (k == "Rotate" || k == "Mirror") => {
                        if k == "Rotate" {
                            self.rotation = (self.rotation + 90) % 360;
                        } else {
                            self.mirror = !self.mirror;
                        }
                        self.take_default();
                        self.go_to_point(s);
                        Ok(Step::Continue)
                    }
                    Input::Enter => {
                        self.take_default();
                        self.join = device;
                        self.go_to_point(s);
                        Ok(Step::Continue)
                    }
                    Input::Text(t) => {
                        self.choose(s, &t)?;
                        if self.symbol.is_some() && matches!(self.stage, Stage::Symbol | Stage::DeviceSymbol(_)) {
                            if let Some(c) = device {
                                if self.project.is_some() {
                                    return Err(other(PROJECT_JOINS));
                                }
                                read(s, |p, _| {
                                    ecad_electrical::devices::placing::join_labels(p.ledger.document(), c, self.symbol(), &Default::default())
                                        .map_err(ProjectError::from)
                                })
                                .map_err(other)?;
                                self.join = Some(c);
                            }
                            self.go_to_point(s);
                        }
                        Ok(Step::Continue)
                    }
                    // A click takes the default symbol and places it there (click-first).
                    Input::Point(p) if device.is_none() => {
                        self.take_default();
                        self.go_to_point(s);
                        self.place_at(s, p)
                    }
                    _ => Ok(Step::Continue),
                }
            }
            Stage::Point => match i {
                Input::Keyword(k) if k == "Rotate" => {
                    self.rotation = (self.rotation + 90) % 360;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == "Mirror" => {
                    self.mirror = !self.mirror;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == "Device" => {
                    if self.project.is_some() {
                        return Err(other(PROJECT_JOINS));
                    }
                    self.stage = Stage::Device;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == "Rack" && self.is_card() => {
                    self.stage = Stage::Rack;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == "Tag" => {
                    self.stage = Stage::Tag;
                    Ok(Step::Continue)
                }
                Input::Point(p) => self.place_at(s, p),
                Input::Enter => Ok(Step::Done),
                Input::Text(t) => Err(crate::properties::forms::not_a_point(&t)),
                _ => Ok(Step::Continue),
            },
            Stage::Device => match i {
                Input::Keyword(k) if k == "New" => {
                    self.join = None;
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                // The default device's keyword, clicked or typed: the same as typing its tag.
                Input::Keyword(k) => self.step(s, Input::Text(k)),
                Input::Enter => {
                    self.join = self.default_device(s);
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                Input::Text(t) => {
                    let sym = self.symbol();
                    let (holder, normal) = read(s, |p, _| {
                        let doc = p.ledger.document();
                        let given = ecad_model::naming::tag::enter_given(&t, ecad_electrical::defaults::print::tag_style(doc))?;
                        let holder = ecad_electrical::devices::tags::holder_of(doc, &given.key(), None);
                        let normal = given.shown();
                        if let Some(c) = holder {
                            ecad_electrical::devices::placing::join_labels(doc, c, sym, &Default::default())?;
                        }
                        Ok((holder, normal))
                    })
                    .map_err(other)?;
                    match holder {
                        Some(c) => {
                            self.join = Some(c);
                            self.go_to_point(s);
                        }
                        None => self.stage = Stage::ConfirmNew(normal),
                    }
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            },
            Stage::Tag => match i {
                Input::Enter => {
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                Input::Text(t) => {
                    let (holder, normal) = read(s, |p, _| {
                        let doc = p.ledger.document();
                        let given = ecad_model::naming::tag::enter_given(&t, ecad_electrical::defaults::print::tag_style(doc))?;
                        Ok((ecad_electrical::devices::tags::holder_of(doc, &given.key(), None), given.shown()))
                    })
                    .map_err(other)?;
                    match holder {
                        Some(c) => self.stage = Stage::ConfirmJoin(c, normal),
                        None => {
                            self.tag = Some(normal);
                            self.join = None;
                            self.go_to_point(s);
                        }
                    }
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            },
            Stage::ConfirmJoin(c, _) => match (yes(&i), &i) {
                (Some(true), _) | (None, Input::Enter) => {
                    read(s, |p, _| {
                        ecad_electrical::devices::placing::join_labels(p.ledger.document(), c, self.symbol(), &Default::default())
                            .map_err(ProjectError::from)
                    })
                    .map_err(|e| {
                        self.stage = Stage::Tag;
                        other(e)
                    })?;
                    self.join = Some(c);
                    self.tag = None;
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                (Some(false), _) => {
                    self.stage = Stage::Tag;
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            },
            Stage::ConfirmNew(t) => match (yes(&i), &i) {
                (Some(true), _) | (None, Input::Enter) => {
                    self.tag = Some(t);
                    self.join = None;
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                (Some(false), _) => {
                    self.stage = Stage::Device;
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            },
            Stage::Rack => {
                let answer = match i {
                    Input::Enter => Some(self.default_rack(s)),
                    Input::Keyword(k) | Input::Text(k) if k.trim().eq_ignore_ascii_case("none") => Some(None),
                    Input::Keyword(k) | Input::Text(k) => {
                        let r = read(s, |p, _| ecad_electrical::plc::rack::rack_named(p.ledger.document(), &k).map_err(ProjectError::from))
                            .map_err(other)?;
                        Some(Some(r))
                    }
                    _ => None,
                };
                if let Some(a) = answer {
                    self.rack = Some(a);
                    self.slot = None;
                    self.stage = if a.is_some() { Stage::Slot } else { Stage::Point };
                }
                Ok(Step::Continue)
            }
            Stage::Slot => {
                let typed = match i {
                    Input::Enter => None,
                    Input::Text(t) | Input::Keyword(t) => Some(t),
                    _ => return Ok(Step::Continue),
                };
                let Some(Some(r)) = self.rack else {
                    self.stage = Stage::Point;
                    return Ok(Step::Continue);
                };
                let rack = r.hex();
                let slot = typed.as_deref().map(str::trim);
                let at = read(s, |p, _| {
                    ecad_electrical::plc::rack::place_target(p.ledger.document(), Some(Some(&rack)), slot, None).map_err(ProjectError::from)
                })
                .map_err(other)?;
                self.slot = at.map(|(_, n)| n);
                self.stage = Stage::Point;
                Ok(Step::Continue)
            }
        }
    }
}

impl Interactive for Place {
    fn name(&self) -> &'static str {
        "PLACE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match &self.stage {
            Stage::Symbol => prompt("Enter symbol", TEXT_OR_POINT, &["List", "Rotate", "Mirror"], Some(self.default.key.to_string())),
            Stage::DeviceSymbol(c) => {
                let t = read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), *c))).unwrap_or_default();
                prompt(format!("Enter symbol to add to {t}"), Accept::TEXT, &["List"], Some(self.default.key.to_string()))
            }
            Stage::Point => {
                let rot = format!("rotation {}{}", self.rotation, if self.mirror { ", mirrored" } else { "" });
                let what = match self.outcome(s) {
                    Some((w, _, _)) => format!("{w}{}, {rot}", self.slot_words(s)),
                    None => rot,
                };
                let keywords: &[&str] =
                    if self.is_card() { &["Rotate", "Mirror", "Device", "Tag", "Rack"] } else { &["Rotate", "Mirror", "Device", "Tag"] };
                prompt(format!("Specify insertion point ({what})"), Accept::POINT, keywords, None)
            }
            Stage::Device => {
                let default = self
                    .default_device(s)
                    .and_then(|c| read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).ok())
                    .unwrap_or_else(|| "New".into());
                // The default device is a keyword too, so a click on it answers
                // (no Enter needed after a click).
                let keywords: Vec<&str> = if default == "New" { vec!["New"] } else { vec![default.as_str(), "New"] };
                prompt("Enter device to join", Accept::TEXT, &keywords, Some(default.clone()))
            }
            Stage::Tag => {
                let auto = self.outcome(s).map(|(_, t, _)| t).filter(|_| self.join.is_none());
                prompt("Enter tag for the new device", Accept::TEXT, &[], auto)
            }
            Stage::ConfirmJoin(c, t) => {
                let holder = read(s, |p, _| Ok(ecad_electrical::devices::tags::holder_words(p.ledger.document(), *c))).unwrap_or_default();
                let name = self.symbol().name;
                prompt(format!("{t} exists: {holder}. Add this {name} to it?"), Accept::TEXT, &["Yes", "Choose another"], Some("Yes".into()))
            }
            Stage::ConfirmNew(t) => {
                prompt(format!("No device {t}. Make it a new device with that tag?"), Accept::TEXT, &["Yes", "Choose another"], Some("Yes".into()))
            }
            Stage::Rack => {
                let tags: Vec<String> = read(s, |p, _| {
                    let doc = p.ledger.document();
                    Ok(ecad_electrical::plc::rack::racks(doc)
                        .into_iter()
                        .take(8)
                        .map(|c| ecad_electrical::devices::tags::tag_words(doc, c))
                        .collect())
                })
                .unwrap_or_default();
                let default = self
                    .default_rack(s)
                    .and_then(|c| read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).ok())
                    .unwrap_or_else(|| "None".into());
                let mut keywords: Vec<&str> = tags.iter().map(String::as_str).collect();
                keywords.push("None");
                prompt("Rack", Accept::TEXT, &keywords, Some(default))
            }
            Stage::Slot => {
                let next = match self.rack {
                    Some(Some(r)) => read(s, |p, _| Ok(ecad_electrical::plc::rack::next_free_slot(p.ledger.document(), r, None))).ok().flatten(),
                    _ => None,
                };
                prompt("Slot", Accept::TEXT, &[], next.map(|n| n.to_string()))
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        paper_guard(s, &i)?;
        safely(s, "place", |s| self.step(s, i))
    }
    /// The symbol at the cursor, as it would be placed.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        if !matches!(self.stage, Stage::Point | Stage::Symbol) || !crate::pointer::pick::model_space(s) || !in_range(cursor) {
            return Vec::new();
        }
        let pl = self.placement(cursor);
        let Some(def) = self.definition() else { return Vec::new() };
        def.graphics.iter().filter_map(|g| ecad_model::geometry::geom::placed(g, &pl)).map(|g| crate::convert::kind_for_primitive(&g)).collect()
    }
    /// Its terminal rings, tag and terminal labels at their would-be positions.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if !matches!(self.stage, Stage::Point | Stage::Symbol) {
            return Vec::new();
        }
        let Some(px) = pixel(s).filter(|_| in_range(cursor)) else { return Vec::new() };
        let pl = self.placement(cursor);
        let Some(def) = self.definition() else { return Vec::new() };
        let mut out: Vec<Entity> = def
            .connection_points
            .iter()
            .map(|t| preview_entity(s, ring_kind(pl.apply(t.at), CONNECTION_POINT_RING_PX, px), CONNECTION_POINT_ACI))
            .collect();
        if let Some((_, tag, labels)) = self.outcome(s) {
            let at: Vec<(TextOf, String, ecad_model::Pt)> =
                def.connection_points.iter().zip(labels).map(|(t, l)| (TextOf::Tag, l, pl.apply(t.at))).collect();
            // The project's sizes, as the page will draw them.
            let Ok(sizes) = read(s, |p, _| Ok(ecad_electrical::devices::texts::TagSizes::of(p.ledger.document(), &crate::styles::draw::LOOK))) else {
                return out;
            };
            for (_, value, p, h, ha, va) in ecad_electrical::devices::texts::texts_for(def, &pl, Some(&tag), &at, sizes) {
                let (ha, va) = (crate::convert::engine_halign(ha), crate::convert::engine_valign(va));
                let e = crate::devices::draw::text_entity_with(&value, p, h, ha, va, cadcraft_engine::doc::Handle(0), "0");
                out.push(preview_entity(s, e.kind, CONNECTION_POINT_ACI));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- picking a device

const NOT_A_DEVICE: &str = "That is not a device.";
const NOTHING_THERE: &str = "Nothing there. Click a device.";

/// The device an object names: any item, tag text, terminal label or marker of a component.
fn device_of(s: &Session, h: cadcraft_engine::doc::Handle) -> Result<DeviceId, ProjectError> {
    read(s, |p, page| {
        let map = &p.pages.get(&page).ok_or(ProjectError::refused(NOTHING_THERE))?.map;
        let doc = p.ledger.document();
        let rep = match map.get(h) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).map(|(_, r)| r),
            Some(Mapped::Tag(r) | Mapped::Marker(r, _)) => doc.representations().get(&r),
            _ => None,
        };
        match rep.map(|r| r.subject) {
            Some(Subject::Device(c)) => Ok(c),
            _ => Err(ProjectError::refused(NOT_A_DEVICE)),
        }
    })
}

fn picked(s: &Session, i: &Input) -> Option<Result<DeviceId, ProjectError>> {
    match i {
        Input::Point(p) => Some(match pick(s, *p) {
            Some(h) => device_of(s, h),
            None => Err(ProjectError::refused(NOTHING_THERE)),
        }),
        Input::Pick(hs) => Some(hs.first().map_or_else(|| Err(ProjectError::refused(NOTHING_THERE)), |h| device_of(s, *h))),
        _ => None,
    }
}

fn from_selection(s: &Session) -> Option<DeviceId> {
    let sel = s.selection();
    let first = sel.first()?;
    device_of(s, *first).ok()
}

// ---------------------------------------------------------------- Device Properties

/// `deviceprops`: pick a device, then change its tag, description, maker, part number, location
/// or function at the command line.
pub(crate) fn deviceprops(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Props { device: None, key: None, merge: None })))
}

struct Props {
    device: Option<DeviceId>,
    /// The property being changed.
    key: Option<&'static str>,
    /// A typed tag another device holds: (that device, the tag), waiting for Yes / Choose another.
    merge: Option<(DeviceId, String)>,
}

const KEYWORDS: [(&str, &str); 6] =
    [("Tag", "tag"), ("Description", "description"), ("Maker", "maker"), ("Part", "part_number"), ("Location", "location"), ("Function", "function")];

impl Props {
    fn show(s: &mut Session, c: DeviceId) {
        let lines = read(s, |p, _| {
            let doc = p.ledger.document();
            let d = doc.devices().get(&c).cloned().unwrap_or_default();
            Ok(ecad_electrical::devices::PROPERTIES
                .iter()
                .map(|(k, label)| format!("{label}: {}", d.value(k).unwrap_or_else(|| "?".into())))
                .collect::<Vec<_>>())
        })
        .unwrap_or_default();
        for l in lines {
            s.echo(l);
        }
    }

    fn select(&mut self, s: &mut Session, c: DeviceId) {
        self.device = Some(c);
        Self::show(s, c);
    }

    fn set(&mut self, s: &mut Session, c: DeviceId, key: &str, value: &str, merge: bool) -> R<Step> {
        let before = read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).unwrap_or_default();
        let params = ecad_electrical::properties::commands::SetpropParams {
            merge: merge.then_some(true),
            ..ecad_electrical::properties::commands::SetpropParams::device(c, key, Some(value.to_string()))
        };
        let r = crate::properties::forms::commit_of::<ecad_electrical::properties::commands::Setprop>(s, &params)?;
        if let Some(m) = r.message() {
            s.echo(m.to_string());
        }
        if let Some(into) = r.component() {
            self.device = Some(into);
        }
        let device = self.device.unwrap_or(c);
        let words = read(s, |p, _| {
            let doc = p.ledger.document();
            let n = doc.representations_of(Subject::Device(device)).count();
            Ok((ecad_electrical::devices::tags::tag_words(doc, device), n, ecad_electrical::devices::tags::pages_words(doc, device)))
        });
        if !merge && let Ok((tag, n, pages)) = words {
            if key == "tag" {
                s.echo(format!("{before} is now {tag} ({n} symbol{} on {pages}).", if n == 1 { "" } else { "s" }));
            } else {
                let label = ecad_electrical::devices::PROPERTIES.iter().find(|(k, _)| *k == key).map_or(key, |(_, l)| *l);
                let shown = r.value().unwrap_or("");
                s.echo(format!("{label} of {tag} set to \"{shown}\"."));
            }
        }
        self.key = None;
        self.merge = None;
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let Some(c) = self.device else {
            return match picked(s, &i) {
                Some(Ok(c)) => {
                    self.select(s, c);
                    Ok(Step::Continue)
                }
                Some(Err(m)) => {
                    s.echo(m.to_string());
                    Ok(Step::Continue)
                }
                None if i == Input::Enter => Ok(Step::Done),
                None => Ok(Step::Continue),
            };
        };
        if let Some((holder, t)) = self.merge.clone() {
            return match (yes(&i), &i) {
                (Some(true), _) => self.set(s, c, "tag", &t, true),
                (Some(false), _) | (None, Input::Enter) => {
                    self.merge = None;
                    Ok(Step::Continue)
                }
                _ => {
                    let _ = holder;
                    Ok(Step::Continue)
                }
            };
        }
        match self.key {
            None => match i {
                Input::Keyword(k) => {
                    self.key = KEYWORDS.iter().find(|(kw, _)| *kw == k).map(|(_, key)| *key);
                    Ok(Step::Continue)
                }
                Input::Enter => Ok(Step::Done),
                _ => Ok(Step::Continue),
            },
            Some(key) => match i {
                Input::Enter => {
                    self.key = None;
                    Ok(Step::Continue)
                }
                Input::Text(t) | Input::Keyword(t) => {
                    if key == "tag" {
                        let holder = read(s, |p, _| {
                            let doc = p.ledger.document();
                            let given = ecad_model::naming::tag::enter_given(&t, ecad_electrical::defaults::print::tag_style(doc))?;
                            Ok(ecad_electrical::devices::tags::holder_of(doc, &given.key(), Some(c)).map(|h| (h, given.shown())))
                        })
                        .map_err(other)?;
                        if let Some(found) = holder {
                            self.merge = Some(found);
                            return Ok(Step::Continue);
                        }
                    }
                    self.set(s, c, key, &t, false)
                }
                _ => Ok(Step::Continue),
            },
        }
    }
}

impl Interactive for Props {
    fn name(&self) -> &'static str {
        "DEVICEPROPS"
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        safely(s, "deviceprops", |s| {
            if let Some(c) = from_selection(s) {
                self.select(s, c);
            }
            Ok(Step::Continue)
        })
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let Some(c) = self.device else { return Prompt::new("Select a device", Accept::SELECT) };
        if let Some((holder, t)) = &self.merge {
            let words = read(s, |p, _| Ok(ecad_electrical::devices::tags::holder_words(p.ledger.document(), *holder))).unwrap_or_default();
            return prompt(
                format!("{t} exists: {words}. Make this the same device?"),
                Accept::TEXT,
                &["Yes", "Choose another"],
                Some("Choose another".into()),
            );
        }
        match self.key {
            None => prompt("Enter property to change", Accept::TEXT, &KEYWORDS.iter().map(|(k, _)| *k).collect::<Vec<_>>(), None),
            Some(key) => {
                let current = read(s, |p, _| Ok(p.ledger.document().devices().get(&c).and_then(|x| x.value(key)))).ok().flatten();
                let label = ecad_electrical::devices::PROPERTIES.iter().find(|(k, _)| *k == key).map_or(key, |(_, l)| *l);
                prompt(format!("New {}", label.to_lowercase()), Accept::TEXT, &[], current)
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        paper_guard(s, &i)?;
        safely(s, "deviceprops", |s| self.step(s, i))
    }
}

// ---------------------------------------------------------------- Delete Device

/// `devicedelete`: pick a device, confirm, and it goes with every symbol on every page.
pub(crate) fn devicedelete(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Delete { device: None })))
}

struct Delete {
    device: Option<DeviceId>,
}

impl Interactive for Delete {
    fn name(&self) -> &'static str {
        "DEVICEDELETE"
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        self.device = from_selection(s);
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let Some(c) = self.device else { return Prompt::new("Select a device", Accept::SELECT) };
        let (tag, n, pages) = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok((
                ecad_electrical::devices::tags::tag_words(doc, c),
                doc.representations_of(Subject::Device(c)).count(),
                ecad_electrical::devices::tags::pages_words(doc, c),
            ))
        })
        .unwrap_or_default();
        prompt(
            format!("Delete {tag} and its {n} symbol{} on {pages}?", if n == 1 { "" } else { "s" }),
            Accept::TEXT,
            &["Yes", "No"],
            Some("No".into()),
        )
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        paper_guard(s, &i)?;
        safely(s, "devicedelete", |s| {
            let Some(c) = self.device else {
                return match picked(s, &i) {
                    Some(Ok(c)) => {
                        self.device = Some(c);
                        Ok(Step::Continue)
                    }
                    Some(Err(m)) => {
                        s.echo(m.to_string());
                        Ok(Step::Continue)
                    }
                    None if i == Input::Enter => Ok(Step::Done),
                    None => Ok(Step::Continue),
                };
            };
            if yes(&i) == Some(true) {
                let params = ecad_electrical::devices::commands::devices::DevicedeleteParams { component: c };
                let r = crate::commands::call::<ecad_electrical::devices::commands::devices::Devicedelete>(s, params)
                    .map_err(|e| other(e.to_string()))?;
                s.echo(r.message);
            } else {
                s.echo("Nothing deleted.");
            }
            Ok(Step::Done)
        })
    }
}

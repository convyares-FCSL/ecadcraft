//! The interactive forms: Place Symbol with starter
//! symbols and devices, Device Properties and Delete Device. Each commits through its JSON form.
//! A new PLC slot's Node and Slot questions are `crate::plc::interact`'s.
//!
//! A duplicate tag is never a dead end: a tag that exists offers to add the
//! symbol to that device (placing) or to make the device part of it (renaming), with "Choose
//! another" as the other answer.

use crate::ProjectError;
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{DeviceId, Placement, Subject};

use crate::devices::commands::PlaceParams;
use crate::plc::interact::SlotPlace;
use crate::pointer::pick::{can_start, in_range, pick, pixel, pt, read};
use crate::pointer::preview::{CONNECTION_POINT_ACI, CONNECTION_POINT_RING_PX, preview_entity, ring_kind};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, other, safely};
use crate::wires::in_line::Meets;
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::devices::commands::place::{PlaceReply, PlacedPoint};
use ecad_electrical::devices::next_symbol::labels_joining;
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::symbols::{self, Starter};
use ecad_electrical::wires::facing::Facing;
use ecad_electrical::wires::in_line::{Body, stands_in_earth};

/// The answer of a symbol search that found nothing: Place Symbol goes back to asking for a symbol and offers none, so
/// nothing follows the cursor and a click places nothing until a symbol is chosen.
pub const NO_SYMBOL: &str = "No symbol";
/// Said first, before the device's ID and the symbol's key: the tool places that one symbol and ends, as a row of the
/// Devices list does. Without it Place Symbol goes on with the same symbol.
pub const ONE_SYMBOL: &str = "One symbol";
/// The keyword that asks for a new device's tag.
pub const GIVE_TAG: &str = "Tag";
/// The keyword that asks for a new device's contacts.
pub const CONTACTS: &str = "Contacts";
/// The keyword before the part that new devices have: a Manufacturer Part No of a library, with ` by ` and who makes it where more than one
/// has that number.
pub const PART: &str = "Part";
/// What the prompt says before the contacts a new device is given (`new device -K02 with contacts 1NO+1NC`).
pub const WITH_CONTACTS: &str = " with contacts ";
/// The refusal of a click or Enter while no symbol is offered.
const CHOOSE_FIRST: &str = "No symbol is chosen. Type its name, or List to see them.";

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
        offered: true,
        once: false,
        symbol: None,
        rotation: 0,
        mirror: false,
        join: None,
        contact: None,
        tag: None,
        contacts: None,
        part: None,
        last: None,
        slot: SlotPlace::default(),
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
    /// The contacts the next new device offers, or those of the device it joins.
    Contacts,
    /// The part that new devices have.
    Part,
    /// The typed tag exists: add the symbol to that device?
    ConfirmJoin(DeviceId, String),
    /// The typed device does not exist: make it a new device with that tag?
    ConfirmNew(String),
    /// Which node a new slot goes in.
    Node,
    /// Which slot of that node.
    Slot,
}

struct Place {
    stage: Stage,
    default: &'static Starter,
    /// Whether `default` is offered: not after a search that found nothing.
    offered: bool,
    /// End after one placement ([`ONE_SYMBOL`]).
    once: bool,
    symbol: Option<&'static Starter>,
    /// Degrees counter-clockwise: 0, 90, 180 or 270.
    rotation: u16,
    mirror: bool,
    /// The device the next symbol joins.
    join: Option<DeviceId>,
    /// The contact picked from a device's list (`21/22`), drawn while the next symbol joins that device.
    contact: Option<(DeviceId, String)>,
    /// The typed tag of the next new device.
    tag: Option<String>,
    /// The contacts the next new device offers (Contacts), as `setprop contacts` takes them.
    contacts: Option<String>,
    /// The part that each new device of this command gets ([`PART`]).
    part: Option<String>,
    /// The device of the most recent placement in this command.
    last: Option<DeviceId>,
    /// A new slot's node and slot number ([`crate::plc::interact`]).
    slot: SlotPlace,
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
    def: std::sync::Arc<ecad_model::Definition>,
}

impl Place {
    fn symbol(&self) -> &'static Starter {
        self.symbol.unwrap_or(self.default)
    }

    /// Take the default (starter) symbol, leaving any project symbol chosen before.
    ///
    /// # Errors
    /// It is not offered: a search found nothing.
    fn take_default(&mut self) -> R<()> {
        if !self.offered {
            return Err(other(CHOOSE_FIRST));
        }
        self.symbol = Some(self.default);
        self.project = None;
        Ok(())
    }

    /// Ask for a symbol again, offering none ([`NO_SYMBOL`]).
    fn offer_none(&mut self) {
        self.stage = Stage::Symbol;
        self.offered = false;
        self.symbol = None;
        self.project = None;
        self.join = None;
    }

    /// The symbol Enter takes at the symbol prompts.
    fn offer(&self) -> Option<String> {
        self.offered.then(|| self.default.key.to_string())
    }

    /// The contact the next click draws, picked from the list of the device it joins.
    fn picked(&self) -> Option<&str> {
        self.contact.as_ref().filter(|(c, _)| self.join == Some(*c)).map(|(_, pin)| pin.as_str())
    }

    /// The definition the next click places: the project symbol's, else what the project draws for the starter's key; none while no symbol is
    /// chosen and none is offered.
    fn definition(&self, s: &Session) -> Option<std::sync::Arc<ecad_model::Definition>> {
        if self.stage == Stage::Symbol && !self.offered {
            return None;
        }
        match &self.project {
            Some(p) => Some(p.def.clone()),
            None => read(s, |p, _| Ok(symbols::drawn::drawn(p.ledger.document(), self.symbol())?.shared())).ok(),
        }
    }

    /// Whether the next placement is a new slot (a slot body, not a node, joining no device).
    /// Whether the next click makes a new device that may be given its contacts (Contacts): a built-in coil,
    /// contact, switch or other device symbol, not a terminal, PLC part, connector part, continuation or project
    /// symbol.
    fn takes_offer(&self) -> bool {
        use ecad_electrical::symbols::Kind;
        let sym = self.symbol();
        self.join.is_none()
            && self.project.is_none()
            && !self.is_slot()
            && matches!(sym.kind, Kind::Contact { .. } | Kind::ChangeOver | Kind::Fixed { .. })
            && ecad_electrical::plc::channels::cell_type(sym).is_none()
            && ecad_electrical::devices::placing::takes_offer(sym)
    }

    /// The contacts the device the next symbol joins lists; `None` when it joins none, or one of a kind without contacts.
    fn joined_contacts(&self, s: &Session) -> Option<String> {
        use ecad_electrical::devices::traits::DeviceKind;
        let c = self.join?;
        read(s, |p, _| Ok(p.ledger.document().devices().get(&c).and_then(|d| Some(d.device_type.as_contacts()?.contacts().to_string()))))
            .ok()
            .flatten()
    }

    /// Set the contacts of the device the next symbol joins, as `setprop contacts` does.
    fn set_joined(&mut self, s: &mut Session, c: DeviceId, text: &str) -> R<Step> {
        self.go_to_point(s);
        let value = Some(text.trim().to_string()).filter(|t| !t.is_empty());
        let key = ecad_electrical::references::devices::parse::CONTACTS_KEY;
        let params = ecad_electrical::properties::commands::SetpropParams::device(c, key, value);
        crate::properties::forms::commit_of::<ecad_electrical::properties::commands::Setprop>(s, &params)?;
        Ok(Step::Continue)
    }

    fn is_slot(&self) -> bool {
        ecad_electrical::plc::node::SlotKind::new_slot(self.symbol(), self.join.is_some())
    }

    /// Where device `c`'s coil is drawn, when the symbol chosen is a coil too: its next click would draw a second one.
    fn second_coil(&self, s: &Session, c: DeviceId) -> Option<String> {
        let def = self.definition(s)?;
        read(s, |p, _| Ok(ecad_electrical::checks::coils::drawn_already(p.ledger.document(), c, &def))).ok().flatten()
    }

    /// The next symbol joins device `c`: a second coil is asked about first.
    fn join_or_ask(&mut self, s: &Session, c: DeviceId) {
        if self.second_coil(s, c).is_some() {
            let tag = read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).unwrap_or_default();
            self.stage = Stage::ConfirmJoin(c, tag);
        } else {
            self.join = Some(c);
            self.go_to_point(s);
        }
    }

    /// Go on to the insertion point, asking Node and Slot first for a new slot.
    fn go_to_point(&mut self, s: &Session) {
        let needs = self.slot.needs_node(s, self.symbol(), self.join.is_some(), self.tag.is_some());
        self.stage = if needs { Stage::Node } else { Stage::Point };
    }

    fn placement(&self, s: &Session, at: Vec2) -> Placement {
        let scale = read(s, |p, _| Ok(ecad_electrical::symbols::drawn_scale(p.ledger.document()))).unwrap_or(1.0);
        Placement { origin: pt(at), rotation: Radians::from(Degrees(f64::from(self.rotation))), mirror: self.mirror, scale }
    }

    /// [`Self::placement`] at the cursor, as the click will place it: a terminal or a connector pin over a wire lies along
    /// it, and a PLC channel or a slot's own symbol goes onto the line of its slot's cells.
    fn shown_placement(&self, s: &Session, cursor: Vec2) -> Placement {
        let pl = self.placement(s, cursor);
        let sym = self.symbol();
        let cell = ecad_electrical::plc::channels::cell_type(sym).is_some();
        let of_slot = ecad_electrical::plc::node::SlotKind::of_symbol(sym).is_some() || sym.kind == ecad_electrical::symbols::Kind::SlotTerminal;
        if self.project.is_none() && (cell || (of_slot && self.join.is_some())) {
            return read(s, |p, page| {
                let doc = p.ledger.document();
                if cell {
                    return Ok(ecad_electrical::plc::channels::cell_placement(doc, page, self.join, sym, pl, false).0);
                }
                let mut on = pl;
                if let Some(slot) = self.join {
                    ecad_electrical::plc::channels::snap_to_slot_line(doc, slot, page, sym, &mut on, false);
                }
                Ok(on)
            })
            .unwrap_or(pl);
        }
        let pin = ecad_electrical::connectors::is_pin_starter(sym);
        if self.project.is_some() || !(pin || self.symbol().kind == ecad_electrical::symbols::Kind::TerminalBlock) {
            return pl;
        }
        read(s, |p, page| {
            let doc = p.ledger.document();
            Ok(ecad_electrical::wires::placing::landing_point(doc, page, pl.origin).map(|on| match pin {
                true => {
                    let turned = Degrees(f64::from(self.rotation));
                    Placement { origin: on.at, rotation: ecad_electrical::connectors::commands::turned_along_wire(doc, &on, turned), ..pl }
                }
                false => ecad_electrical::terminal_strips::commands::terminal_strips::on_the_wire(doc, self.symbol(), &on, pl).0,
            }))
        })
        .ok()
        .flatten()
        .unwrap_or(pl)
    }

    /// What the next click wires in line: the wire a terminal or a pin lands on, or those the symbol stands on, and the
    /// points it faces.
    fn meets(&self, s: &Session, cursor: Vec2) -> Option<Meets> {
        use ecad_electrical::symbols::Kind;
        let sym = self.symbol();
        let lands = self.project.is_none() && (sym.kind == Kind::TerminalBlock || ecad_electrical::connectors::is_pin_starter(sym));
        // A channel and a connector half find their wires by rules of their own.
        let in_line = self.project.is_some() || matches!(sym.kind, Kind::Contact { .. } | Kind::ChangeOver | Kind::Fixed { .. } | Kind::SlotTerminal);
        if !matches!(self.stage, Stage::Point | Stage::Symbol) || !in_range(cursor) {
            return None;
        }
        let (pl, shown) = (self.placement(s, cursor), self.shown_placement(s, cursor));
        let def = self.definition(s)?;
        read(s, |p, page| {
            let doc = p.ledger.document();
            let of = self.join.and_then(|c| doc.devices().get(&c)).map_or(&def.device_type, |d| &d.device_type);
            let meets = if lands {
                Meets::landing(doc, page, pl.origin)
            } else if in_line {
                Meets::on_page(doc, page, &[Body::of_definition(&def, &pl, stands_in_earth(of))], |_| false)
            } else {
                Meets::default()
            };
            Ok(meets.and_across(p, page, &Facing::of_definition(&def, of, &shown)))
        })
        .ok()
    }

    /// What the next click makes: `new device -K03` or `joins -K01 as 13/14`, with the tag and
    /// labels it will draw.
    fn outcome(&self, s: &Session) -> Option<(String, String, Vec<String>)> {
        if let Some(pick) = &self.project {
            // A device of its own symbol keeps its tag; a new one is tagged where it is placed.
            let c = self.join?;
            return read(s, |p, _| {
                let t = ecad_electrical::devices::tags::tag_words(p.ledger.document(), c);
                let labels = pick.def.connection_points.iter().map(|d| d.label.as_ref().map(ToString::to_string).unwrap_or_default()).collect();
                Ok((format!("joins {t}"), t, labels))
            })
            .ok();
        }
        let sym = self.symbol();
        read(s, |p, _| {
            let doc = p.ledger.document();
            let own_labels = || Ok::<_, ecad_electrical::CmdError>(symbols::drawn::drawn(doc, sym)?.labels());
            match self.join {
                Some(c) => {
                    let labels = match self.picked() {
                        Some(pin) => ecad_electrical::devices::next_symbol::contact_as(doc, c, pin, sym.key)?.labels,
                        None => labels_joining(doc, c, sym)?,
                    };
                    let t = ecad_electrical::devices::tags::tag_words(doc, c);
                    if ecad_electrical::devices::placing::draws_again(doc, c, sym) {
                        return Ok((format!("joins {t} as an additional main symbol"), t, labels));
                    }
                    Ok((format!("joins {t} as {}", labels.join("/")), t, labels))
                }
                None => {
                    let t = match &self.tag {
                        Some(t) => t.clone(),
                        None if self.is_slot()
                            && let Some(t) = self.slot.slot_tag(doc) =>
                        {
                            t
                        }
                        // A CPU or a coupler starts a node, which takes the tag.
                        None if ecad_electrical::plc::node::SlotKind::of_symbol(sym)
                            .is_some_and(ecad_electrical::plc::node::SlotKind::starts_node) =>
                        {
                            p.indexes.tag_high.peek(doc, &ecad_electrical::plc::node::prefix(doc))?
                        }
                        None => p.indexes.tag_high.peek(doc, &ecad_electrical::devices::prefix_for(doc, sym))?,
                    };
                    // The contacts it is given, and the first contact's numbers from them.
                    let Some(contacts) = self.contacts.as_deref().filter(|_| self.takes_offer()) else {
                        return Ok((format!("new device {t}"), t, own_labels()?));
                    };
                    let own = own_labels()?;
                    let labels = ecad_electrical::devices::placing::first_labels(sym, contacts)?.filter(|l| l.len() == own.len());
                    Ok((format!("new device {t}{WITH_CONTACTS}{contacts}"), t, labels.unwrap_or(own)))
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
            if let Some(c) = DeviceId::parse(t).filter(|c| doc.devices().contains_key(c)) {
                return Ok(Some(c));
            }
            Ok(ecad_electrical::devices::tags::device_named(doc, t).ok())
        })
        .ok()
        .flatten();
        if (t.starts_with('-') || DeviceId::parse(t).is_some())
            && let Some(c) = device
        {
            self.stage = Stage::DeviceSymbol(c);
            return Ok(Step::Continue);
        }
        self.project = None;
        let named = read(s, |p, _| Ok(crate::symbols::commands::key_of(p, t))).unwrap_or_else(|_| t.to_string());
        let t = named.as_str();
        // A project symbol's key (its newest version), or a library's (`library:key`), before the starters'.
        let named = read(s, |p, _| Ok(crate::symbols::commands::project_symbol(p, t)));
        let project = match named {
            Ok(Ok(found)) => found.map(|(_, def)| ProjectPick { key: t.to_string(), name: def.name.to_string(), def: def.into() }),
            Ok(Err(e)) => return Err(other(e.to_string())),
            Err(_) => None,
        };
        if let Some(pick) = project {
            self.symbol = Some(self.default);
            self.project = Some(pick);
            return Ok(Step::Continue);
        }
        let found = match symbols::catalogue::by_key(t) {
            Some(exact) => {
                // What the project has no symbol for is said here, and not at the click.
                let why = read(s, |p, _| Ok(symbols::drawn::drawn(p.ledger.document(), exact).err().map(|e| e.to_string())));
                if let Ok(Some(why)) = why {
                    self.offered = false;
                    return Err(other(why));
                }
                vec![exact]
            }
            None => read(s, |p, _| {
                let doc = p.ledger.document();
                Ok(symbols::project::search(doc, t).into_iter().filter(|s| symbols::drawn::is_drawn(doc, s)).collect())
            })
            .unwrap_or_default(),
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
                None => {
                    self.offered = false;
                    Err(other(format!("No symbol \"{t}\". Type List to see them.")))
                }
            },
            many => {
                // By their names, as the library shows them.
                let keys: Vec<&str> = many.iter().map(|s| s.name).collect();
                s.echo(format!("\"{t}\" matches {} symbols: {}.", many.len(), keys.join(", ")));
                Ok(Step::Continue)
            }
        }
    }

    fn list(s: &mut Session) {
        let lines: Vec<String> = read(s, |p, _| {
            let doc = p.ledger.document();
            let letters = symbols::project::Letters::of(doc);
            let line = |x: &Starter| {
                let drawn = symbols::drawn::drawn(doc, x).ok()?;
                let (letter, points, key) = (letters.of_symbol(x.key), drawn.labels().join("/"), ecad_model::Word::word(x.key));
                Some(format!("{:<28} -{letter}  {points}  (typed: {key})", drawn.name))
            };
            Ok(symbols::catalogue::STARTERS.iter().filter(|x| x.is_offered()).filter_map(line).collect())
        })
        .unwrap_or_default();
        if lines.is_empty() {
            return s.echo("The project's standard has no symbols of its own. Turn ISO's on in Library ▸ Libraries to list them.");
        }
        lines.into_iter().for_each(|l| s.echo(l));
    }

    fn place_at(&mut self, s: &mut Session, at: Vec2) -> R<Step> {
        if !in_range(at) {
            return Err(other(OUT_OF_RANGE));
        }
        let sym = self.symbol();
        let second_coil = self.join.is_some_and(|c| self.second_coil(s, c).is_some());
        let key = self.project.as_ref().map_or(ecad_model::Word::word(sym.key), |p| p.key.as_str());
        let name = self.project.as_ref().map_or(sym.name, |p| p.name.as_str()).to_string();
        let (node, slot_number) = self.slot.params();
        let params = PlaceParams {
            symbol: Some(key.to_string()),
            rotation: Some(Degrees(f64::from(self.rotation))),
            mirror: Some(self.mirror),
            device: self.join.map(|c| c.hex()),
            tag: if self.join.is_none() { self.tag.clone() } else { None },
            contacts: if self.join.is_none() { self.contacts.clone() } else { None },
            part: if self.join.is_none() { self.part.clone() } else { None },
            pin: self.picked().map(str::to_string),
            node,
            slot_number,
            join_in_line: read(s, |p, _| Ok(p.display.join_in_line)).ok().flatten(),
            ..PlaceParams::at(pt(at))
        };
        let r = crate::commands::call::<crate::devices::commands::Place>(s, params).map_err(|e| other(e.to_string()))?;
        let labels_of = |points: &[PlacedPoint]| points.iter().filter_map(|t| t.label.clone()).collect::<Vec<_>>();
        // What the form says after each place; a terminal or pin that landed on a wire, and a
        // connector half, have said so themselves.
        let (tag, labels, landed, joined, pages, slot_placed) = match &r {
            PlaceReply::Symbol(x) => (x.tag.clone(), labels_of(&x.connection_points), x.split.is_some(), x.joined, x.pages.clone(), x.node.is_some()),
            PlaceReply::Level(x) => (x.tag.clone(), labels_of(&x.connection_points), x.split.is_some(), x.joined, Vec::new(), false),
            PlaceReply::Channel(x) => {
                (x.tag.clone(), x.connection_points.iter().map(|t| t.label.clone()).collect(), false, x.joined, Vec::new(), false)
            }
            PlaceReply::Half(x) => (x.tag.clone(), x.connection_points.iter().map(|t| t.pin.clone()).collect(), true, x.joined, Vec::new(), false),
            PlaceReply::ProjectSymbol(x) => (x.tag.clone(), labels_of(&x.connection_points), false, x.joined, Vec::new(), false),
            PlaceReply::Continuation(_) | PlaceReply::Definition(_) => (String::new(), Vec::new(), false, false, Vec::new(), false),
        };
        let component = r.component();
        // The wires drawn to the points it faces are counted in the same line, the last one said being the one shown.
        let across = ecad_electrical::wires::cut_words::in_line_said(r.joined_in_line().len());
        let and = across.as_deref().map(|w| format!(" {w}")).unwrap_or_default();
        if landed {
            if joined {
                self.join = component;
            }
        } else if joined {
            let pages: Vec<String> = pages.iter().map(usize::to_string).collect();
            let pages = if pages.len() == 1 { format!("page {}", pages.join(", ")) } else { format!("pages {}", pages.join(", ")) };
            s.echo(format!("Added {name} {} to {tag} (now on {pages}).{and}", labels.join("/")));
            self.join = component;
        } else if !slot_placed {
            s.echo(format!("Placed {tag} ({name}) with connection points {}.{and}", labels.join(", ")));
        }
        if let Some(words) = across.filter(|_| landed || (slot_placed && !joined)) {
            s.echo(words);
        }
        // A typed tag and offer name one device; the next click makes a new one with the next number.
        self.tag = None;
        self.contacts = None;
        self.contact = None;
        self.last = component;
        // The device has its coils: the next click makes another.
        if second_coil {
            self.join = None;
        }
        // The next slot goes in the same node's next free slot (the Node keyword changes
        // it), so Enter at the insertion point still ends the command.
        self.slot.slot_number = None;
        Ok(if self.once { Step::Done } else { Step::Continue })
    }

    /// The default answer at "Enter device to join": this command's last device, else the last
    /// device placed with this prefix, else New.
    fn default_device(&self, s: &Session) -> Option<DeviceId> {
        if self.last.is_some() {
            return self.last;
        }
        read(s, |p, _| {
            let doc = p.ledger.document();
            let prefix = ecad_electrical::devices::prefix_for(doc, self.symbol());
            Ok(p.defaults.last_placed.map(|l| l.device).filter(|c| {
                ecad_electrical::devices::tags::tag_of(doc, *c).and_then(ecad_model::naming::tag::parse).is_some_and(|(px, _)| px == prefix)
            }))
        })
        .ok()
        .flatten()
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if matches!(&i, Input::Keyword(k) if k == ONE_SYMBOL) {
            self.once = true;
            return Ok(Step::Continue);
        }
        if matches!(&i, Input::Keyword(k) if k == NO_SYMBOL) {
            self.offer_none();
            return Ok(Step::Continue);
        }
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
                        self.take_default()?;
                        if k == "Rotate" {
                            self.rotation = (self.rotation + 90) % 360;
                        } else {
                            self.mirror = !self.mirror;
                        }
                        self.go_to_point(s);
                        Ok(Step::Continue)
                    }
                    Input::Enter => {
                        self.take_default()?;
                        match device {
                            Some(c) => self.join_or_ask(s, c),
                            None => {
                                self.join = None;
                                self.go_to_point(s);
                            }
                        }
                        Ok(Step::Continue)
                    }
                    Input::Text(t) => {
                        // A contact of the device's list, by its numbers (`21/22`).
                        if let Some(c) = device
                            && let Some(pin) =
                                read(s, |p, _| Ok(ecad_electrical::devices::next_symbol::listed(p.ledger.document(), c, &t))).ok().flatten()
                        {
                            let n = read(s, |p, _| {
                                ecad_electrical::devices::next_symbol::contact(p.ledger.document(), c, &pin).map_err(ProjectError::from)
                            })
                            .map_err(other)?;
                            if let ecad_electrical::devices::next_symbol::What::Starter(key) = n.what {
                                self.symbol = Some(symbols::catalogue::starter(key));
                                self.project = None;
                                self.join = Some(c);
                                self.contact = Some((c, pin));
                                self.go_to_point(s);
                                return Ok(Step::Continue);
                            }
                        }
                        // With the symbol to draw it as, where more than one could (`17/18 no_on_delay`).
                        if let (Some(c), Some((pin, key))) = (device, t.trim().rsplit_once(' '))
                            && let Some(symbol) = symbols::catalogue::by_key(key)
                            && let Some(pin) =
                                read(s, |p, _| Ok(ecad_electrical::devices::next_symbol::listed(p.ledger.document(), c, pin))).ok().flatten()
                        {
                            let n = read(s, |p, _| {
                                ecad_electrical::devices::next_symbol::contact_as(p.ledger.document(), c, &pin, symbol.key)
                                    .map_err(ProjectError::from)
                            })
                            .map_err(other)?;
                            if n.what == ecad_electrical::devices::next_symbol::What::Starter(symbol.key) {
                                self.symbol = Some(symbol);
                                self.project = None;
                                self.join = Some(c);
                                self.contact = Some((c, pin));
                                self.go_to_point(s);
                                return Ok(Step::Continue);
                            }
                        }
                        self.choose(s, &t)?;
                        if self.symbol.is_some() && matches!(self.stage, Stage::Symbol | Stage::DeviceSymbol(_)) {
                            if let Some(c) = device {
                                match &self.project {
                                    // A device made of this symbol and on no page yet takes it.
                                    Some(pick) => {
                                        let own = read(s, |p, _| {
                                            let next = ecad_electrical::devices::next_symbol::next(p.ledger.document(), c);
                                            Ok(next.symbols().iter().any(|n| n.key() == pick.key))
                                        });
                                        if !own.unwrap_or(false) {
                                            return Err(other(PROJECT_JOINS));
                                        }
                                    }
                                    None => {
                                        read(s, |p, _| labels_joining(p.ledger.document(), c, self.symbol()).map_err(ProjectError::from))
                                            .map_err(other)?;
                                    }
                                }
                                self.join_or_ask(s, c);
                            } else {
                                self.go_to_point(s);
                            }
                        }
                        Ok(Step::Continue)
                    }
                    // A click takes the default symbol and places it there (click-first).
                    Input::Point(p) if device.is_none() => {
                        self.take_default()?;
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
                Input::Keyword(k) if k == "Node" && self.is_slot() => {
                    self.stage = Stage::Node;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == GIVE_TAG => {
                    self.stage = Stage::Tag;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == CONTACTS && (self.takes_offer() || self.joined_contacts(s).is_some()) => {
                    self.stage = Stage::Contacts;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == PART => {
                    self.stage = Stage::Part;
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
                    match self.default_device(s) {
                        Some(c) => self.join_or_ask(s, c),
                        None => {
                            self.join = None;
                            self.go_to_point(s);
                        }
                    }
                    Ok(Step::Continue)
                }
                Input::Text(t) => {
                    let sym = self.symbol();
                    let (holder, normal) = read(s, |p, _| {
                        let doc = p.ledger.document();
                        if let Some(c) = ecad_electrical::devices::tags::printed_named(doc, &t) {
                            ecad_electrical::devices::placing::join_labels(doc, c, sym, &Default::default())?;
                            return Ok((Some(c), ecad_electrical::devices::tags::tag_words(doc, c)));
                        }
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
                        Some(c) => self.join_or_ask(s, c),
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
                // Emptied: the next free one.
                Input::Text(t) if t.trim().is_empty() => {
                    self.tag = None;
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                Input::Text(t) => {
                    let (holder, normal) = read(s, |p, _| {
                        let doc = p.ledger.document();
                        if let Some(c) = ecad_electrical::devices::tags::printed_named(doc, &t) {
                            return Ok((Some(c), ecad_electrical::devices::tags::tag_words(doc, c)));
                        }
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
            Stage::Part => {
                if let Input::Text(t) = i {
                    self.part = Some(t.trim().to_string()).filter(|t| !t.is_empty());
                }
                self.go_to_point(s);
                Ok(Step::Continue)
            }
            Stage::Contacts => match i {
                Input::Enter => {
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                Input::Text(t) if self.join.is_some() => match self.join {
                    Some(c) => self.set_joined(s, c, &t),
                    None => Ok(Step::Continue),
                },
                // Emptied: the device lists none.
                Input::Text(t) if t.trim().is_empty() => {
                    self.contacts = None;
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                Input::Text(t) => {
                    // Read now, so a typing slip is said here and not at the click.
                    ecad_electrical::references::devices::parse::parse_offer(&t).map_err(|e| other(e.to_string()))?;
                    self.contacts = Some(t.trim().to_string());
                    self.go_to_point(s);
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            },
            Stage::ConfirmJoin(c, _) => match (yes(&i), &i) {
                // A second coil is not taken by Enter.
                (None, Input::Enter) if self.second_coil(s, c).is_some() => {
                    self.stage = Stage::Tag;
                    Ok(Step::Continue)
                }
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
            Stage::Node => {
                if let Some(slot_next) = self.slot.answer_node(s, i, self.last)? {
                    self.stage = if slot_next { Stage::Slot } else { Stage::Point };
                }
                Ok(Step::Continue)
            }
            Stage::Slot => {
                if self.slot.answer_slot(s, i)? {
                    self.stage = Stage::Point;
                }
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
            Stage::Symbol => prompt("Enter symbol", TEXT_OR_POINT, &["List", "Rotate", "Mirror"], self.offer()).on_grid(),
            Stage::DeviceSymbol(c) => {
                let t = read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), *c))).unwrap_or_default();
                prompt(format!("Enter symbol to add to {t}"), Accept::TEXT, &["List"], self.offer())
            }
            Stage::Point => {
                let rot = format!("rotation {}{}", self.rotation, if self.mirror { ", mirrored" } else { "" });
                let what = match self.outcome(s) {
                    Some((w, _, _)) => format!("{w}{}, {rot}", self.slot.slot_number_words(s, self.is_slot())),
                    None => rot,
                };
                let mut keywords = vec!["Rotate", "Mirror", "Device", GIVE_TAG];
                if self.is_slot() {
                    keywords.push("Node");
                }
                if self.takes_offer() || self.joined_contacts(s).is_some() {
                    keywords.push(CONTACTS);
                }
                prompt(format!("Specify insertion point ({what})"), Accept::POINT, &keywords, None).on_grid()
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
            Stage::Part => prompt("Enter the part the new device has (its Manufacturer Part No)", Accept::TEXT, &[], self.part.clone()),
            Stage::Contacts if self.join.is_some() => {
                let own = self.joined_contacts(s).filter(|t| !t.is_empty());
                prompt("Enter contacts the device offers (3P+1NO, 13/14 NO, 1/2 NC)", Accept::TEXT, &[], own)
            }
            Stage::Contacts => prompt("Enter contacts the new device offers (3P+1NO, 13/14 NO, 1/2 NC)", Accept::TEXT, &[], self.contacts.clone()),
            Stage::ConfirmJoin(c, t) if let Some(at) = self.second_coil(s, *c) => prompt(
                format!("{t} has a coil already, at {at}. Is this a second coil of {t}?"),
                Accept::TEXT,
                &["Yes", "Choose another"],
                Some("Choose another".into()),
            ),
            Stage::ConfirmJoin(c, t) => {
                let holder = read(s, |p, _| Ok(ecad_electrical::devices::tags::holder_words(p.ledger.document(), *c))).unwrap_or_default();
                let name = self.symbol().name;
                prompt(format!("{t} exists: {holder}. Add this {name} to it?"), Accept::TEXT, &["Yes", "Choose another"], Some("Yes".into()))
            }
            Stage::ConfirmNew(t) => {
                prompt(format!("No device {t}. Make it a new device with that tag?"), Accept::TEXT, &["Yes", "Choose another"], Some("Yes".into()))
            }
            Stage::Node => self.slot.node_prompt(s, self.last),
            Stage::Slot => self.slot.slot_prompt(s),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "place", |s| self.step(s, i))
    }
    /// The symbol at the cursor, as it would be placed.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        if !matches!(self.stage, Stage::Point | Stage::Symbol) || !in_range(cursor) {
            return Vec::new();
        }
        let pl = self.shown_placement(s, cursor);
        let Some(def) = self.definition(s) else { return Vec::new() };
        def.graphics.iter().filter_map(|g| ecad_model::geometry::geom::placed(g, &pl)).map(|g| crate::convert::kind_for_primitive(&g)).collect()
    }
    /// The wires it would be wired into, or why it would not be.
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        self.meets(s, cursor)?.says()
    }
    /// The wires it would cut, its terminal rings, tag and terminal labels at their would-be positions.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if !matches!(self.stage, Stage::Point | Stage::Symbol) {
            return Vec::new();
        }
        let Some(px) = pixel(s).filter(|_| in_range(cursor)) else { return Vec::new() };
        let pl = self.shown_placement(s, cursor);
        let Some(def) = self.definition(s) else { return Vec::new() };
        let mut out: Vec<Entity> = self.meets(s, cursor).map(|m| m.shown(s)).unwrap_or_default();
        let rings =
            def.connection_points.iter().map(|t| preview_entity(s, ring_kind(pl.apply(t.at), CONNECTION_POINT_RING_PX, px), CONNECTION_POINT_ACI));
        out.extend(rings);
        if let Some((_, tag, labels)) = self.outcome(s) {
            let at: Vec<(TextOf, String, ecad_model::Pt)> =
                def.connection_points.iter().zip(labels).map(|(t, l)| (TextOf::Tag, l, pl.apply(t.at))).collect();
            // The project's sizes, as the page will draw them.
            let Ok(texts) = read(s, |p, _| {
                use ecad_model::look::{Look as _, TextKind};
                let (doc, look) = (p.ledger.document(), &crate::styles::draw::LOOK);
                let width = |v: &str| look.text_width(doc, TextKind::PointLabel, v);
                let sizes = ecad_electrical::devices::texts::TagSizes::of(doc, look);
                Ok(ecad_electrical::devices::texts::texts_for(&def, &pl, Some(&tag), &at, sizes, &width, &|_| false))
            }) else {
                return out;
            };
            for (_, value, p, h, ha, va) in texts {
                let (ha, va) = (crate::convert::engine_halign(ha), crate::convert::engine_valign(va));
                let e = crate::devices::draw::text_entity_with(&value, p, h, ha, va, ecad_canvas::doc::Handle(0), "0");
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
fn device_of(s: &Session, h: ecad_canvas::doc::Handle) -> Result<DeviceId, ProjectError> {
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

/// `deviceprops`: pick a device, then change its tag, description, manufacturer, part number, location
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

const KEYWORDS: [(&str, &str); 7] = [
    ("Tag", "tag"),
    ("Description", "description"),
    ("Manufacturer", "manufacturer"),
    ("Part", "manufacturer_part_no"),
    ("Location", "location"),
    ("Function", "function"),
    ("Contacts", ecad_electrical::references::devices::parse::CONTACTS_KEY),
];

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
                let params = ecad_electrical::devices::commands::devices::DevicedeleteParams { device: c };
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

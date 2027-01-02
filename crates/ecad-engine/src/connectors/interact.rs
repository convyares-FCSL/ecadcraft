//! The interactive form of `connector`: Place ▸ Connector. Its
//! five questions run as prompts with keywords (the intent line shows them as chips); like every
//! ECAD form it only collects answers, and each commit runs the JSON form.

use crate::ProjectError;
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_model::objects::parts::Accessory;
use ecad_model::objects::styles::ConnectorLayout;
use ecad_model::{DeviceId, Pt, StyleRef};

use crate::connectors::commands::{Connector, ConnectorParams, Connectortype, ConnectortypeParams, NamesParam, PiecesParam};
use crate::pointer::pick::{can_start, in_range, pixel, pt, read, v2};
use crate::pointer::preview::{ATTACHED_ACI, RING_PX, line_kind, preview_entity, preview_text, ring_kind};
use crate::project::{ConnectorChoice, SAVE_TYPE, SavedPiece, SavedType};
use crate::properties::forms::{R, Safe, commit_of, not_a_point, other, safely};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{Bounded, OUT_OF_RANGE, Point, Said};
use ecad_electrical::connectors::saved::Chosen;
use ecad_electrical::connectors::{self as cn, FamilyRules, Names};
use ecad_electrical::defaults::connectors::ConnectorSide;
use ecad_electrical::defaults::{self};
use ecad_electrical::symbols::Side;
use ecad_model::geometry::units::Degrees;
use ecad_model::objects::devices::ConnectorFamily;
use ecad_model::registry::Scope;

/// `connector`: which connector, halves, type, pins, pin names, then how to draw it.
pub(crate) fn connector(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let first = read(s, |p, _| {
        let doc = p.ledger.document();
        let dc = &defaults::connectors::BUILDER_HALVES;
        let halves = match ecad_model::registry::resolve(doc, dc, Scope::project()).word() {
            "socket" => Side::Socket,
            "plug" => Side::Plug,
            _ => Side::Both,
        };
        let (family, saved) = match cn::saved::first(doc)? {
            Chosen::Family(f) => (f, None),
            Chosen::Saved(id) => (ConnectorFamily::Plain, Some((cn::saved::name(doc, &id), id))),
        };
        let pins = cn::commands::first_pins(doc, &family);
        let names = ecad_model::registry::resolve(doc, &defaults::connectors::BUILDER_NAMES, Scope::project()).word().to_string();
        let pins_layout =
            ecad_model::registry::resolve(doc, &defaults::connectors::BUILDER_LAYOUT, Scope::project()).choice() == Some(ConnectorLayout::Pins);
        let next = p
            .indexes
            .tag_high
            .peek_auto(doc, &ecad_electrical::devices::prefix_for(doc, ecad_electrical::devices::json::starter("socket4")?))
            .unwrap_or_else(|_| "-X?".into());
        Ok((halves, family, saved, pins, names, pins_layout, next))
    })
    .map_err(other)?;
    let (halves, family, saved, pins, names, pins_layout, next) = first;
    Ok(Box::new(Safe(PlaceConnector {
        stage: Stage::Device,
        device: None,
        next,
        halves,
        family,
        saved,
        pins,
        names,
        list: None,
        pins_layout,
        swap: false,
        rotation: 0.0,
        first: None,
        drawn: 0,
    })))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Device,
    Halves,
    Type,
    /// The name of a family of one's own.
    Custom,
    Pins,
    Names,
    List,
    Draw,
    Point,
}

const HALF_WORDS: &[&str] = &["Socket", "Plug", "Both"];
/// The type prompt's words: some of the families, as every listed one can be typed or picked in the builder.
const TYPE_WORDS: &[&str] = &["Plain", "M8", "M12", "D-sub", "RJ45", CUSTOM_WORD];
/// The type prompt's word for a family of one's own.
const CUSTOM_WORD: &str = "Custom";
const NAME_WORDS: &[&str] = &["Usual", "Numbers", "Letters", "List"];
const DRAW_WORDS: &[&str] = &["Row", "Pins"];

/// How far right of its wire a half's name stands while the line is drawn, in pixels.
const MARK_PX: f64 = 6.0;

struct PlaceConnector {
    stage: Stage,
    /// The connector added to (`None`: a new one) and its tag.
    device: Option<(DeviceId, String)>,
    /// The tag a new connector gets.
    next: String,
    halves: Side,
    family: ConnectorFamily,
    /// The saved type chosen, or first offered: its name and its id. `family` is then what it is of.
    saved: Option<(String, StyleRef)>,
    pins: usize,
    names: String,
    list: Option<Vec<String>>,
    pins_layout: bool,
    swap: bool,
    rotation: f64,
    first: Option<Pt>,
    /// Pin lines committed so far (the tool repeats).
    drawn: usize,
}

impl PlaceConnector {
    fn bulkhead(&self) -> bool {
        self.family.bulkhead().is_some()
    }

    /// Whether pins go on wires (else a row or a bulkhead at a point).
    fn pins_on_wires(&self) -> bool {
        self.pins_layout && !self.bulkhead()
    }

    /// Which half each pin has at which end of it, drawn at the crossings while the line is drawn: the names of the halves
    /// (`S`, `P`), as R and X leave them.
    fn half_marks(&self, doc: &ecad_model::Document, found: &ecad_electrical::cables::slash::Crossings) -> Vec<(Pt, String)> {
        let (_, socket, plug) = cn::side_names(doc, self.device.as_ref().map(|(c, _)| *c));
        let reversed = (self.rotation != 0.0) != self.swap;
        let mut out = Vec::new();
        for m in found.members.iter().take(cn::MAX_PINS) {
            let Some(on) = ecad_electrical::wires::placing::on_route_of(doc, m.route, m.at) else { continue };
            let (sin, cos) = ecad_electrical::connectors::commands::along_wire(doc, &on).sin_cos();
            for (side, name, end) in [(Side::Socket, &socket, 1.0), (Side::Plug, &plug, -1.0)] {
                if self.halves != Side::Both && self.halves != side {
                    continue;
                }
                let d = ecad_electrical::symbols::drawn_scale(doc) * cn::PIN_REACH * if reversed { -end } else { end };
                out.push((Pt::new(m.at.x - sin * d, m.at.y + cos * d), name.clone()));
            }
        }
        out
    }

    fn params(&self) -> ConnectorParams {
        let halves = match self.halves {
            Side::Socket => ConnectorSide::Socket,
            Side::Plug => ConnectorSide::Plug,
            Side::Both => ConnectorSide::Both,
        };
        let names = match (&self.list, self.names.as_str()) {
            (Some(l), _) => NamesParam::List(l.clone()),
            (None, "letters") => NamesParam::Word("letters".into()),
            (None, "usual") => NamesParam::Word("usual".into()),
            _ => NamesParam::Word("numbers".into()),
        };
        // Joining a connector keeps its family and pin count.
        let joining = self.device.as_ref().map(|(c, _)| c.hex());
        let layout = Some(if self.pins_on_wires() { ConnectorLayout::Pins } else { ConnectorLayout::Row });
        // A saved type says its pins itself.
        if let (Some((_, id)), None) = (&self.saved, &joining) {
            return ConnectorParams { halves: Some(Said(halves)), family: Some(id.text()), layout, ..ConnectorParams::default() };
        }
        ConnectorParams {
            halves: Some(Said(halves)),
            family: joining.is_none().then(|| cn::families::typed(&self.family)),
            pins: joining.is_none().then(|| u64::try_from(self.pins).unwrap_or(u64::MAX)),
            layout,
            names: Some(names),
            device: joining,
            ..ConnectorParams::default()
        }
    }

    /// [`PlaceConnector::params`] with what the builder's table and ticks say, for the first placement: the pins and the
    /// halves it names.
    fn built(&self, s: &Session) -> R<ConnectorParams> {
        let mut params = self.params();
        if self.drawn == 0 && !self.bulkhead() {
            let choice = read(s, |p, _| Ok(p.defaults.connector.clone())).map_err(other)?;
            let halves = params.halves.as_ref().map_or(ConnectorSide::Both, |h| h.0);
            params.parts = PiecesParam::of(&choice.parts, halves);
            // Said even when blank for a saved type: what was cleared stays cleared.
            params.descriptions = (choice.from.is_some() || !choice.descriptions.is_empty()).then_some(choice.descriptions);
            params.leave_out = choice.leave_out;
        }
        Ok(params)
    }

    fn choose_device(&mut self, s: &Session, text: &str) -> R<Step> {
        let t = text.trim();
        if t.eq_ignore_ascii_case("new") || t.is_empty() {
            self.device = None;
            self.stage = Stage::Halves;
            return Ok(Step::Continue);
        }
        let found = read(s, |p, _| {
            let doc = p.ledger.document();
            let named = ecad_electrical::devices::tags::device_or_half_named(doc, t)
                .map_err(|e| ProjectError::refused(format!("{e} Type a connector's tag, or Enter for a new one.")))?;
            let c = named.device;
            if !cn::connector_of(doc, c).is_some_and(|x| x.mating) {
                return Err(ProjectError::refused(cn::not_a_connector(doc, c)));
            }
            let d = cn::drawn(doc, c);
            Ok((
                c,
                ecad_electrical::devices::tags::tag_words(doc, c),
                cn::half_family(doc, c, Side::Socket),
                cn::pin_count(doc, c, &d),
                d,
                named.half,
            ))
        })
        .map_err(other)?;
        let (c, tag, family, pins, d, half) = found;
        self.device = Some((c, tag));
        self.family = family;
        self.pins = pins;
        // The half named, else only the sides it lacks, or Both for pins.
        self.halves = match (half, d.socket.is_empty(), d.plug.is_empty()) {
            (Some(h), ..) => h.into(),
            (None, true, false) => Side::Socket,
            (None, false, true) => Side::Plug,
            _ => Side::Both,
        };
        self.stage = Stage::Halves;
        Ok(Step::Continue)
    }

    fn choose_halves(&mut self, text: &str) -> R<Step> {
        self.halves = match text.trim().to_ascii_lowercase().as_str() {
            "socket" | "s" => Side::Socket,
            "plug" | "p" => Side::Plug,
            "both" | "b" => Side::Both,
            _ => return Err(other("Type Socket, Plug or Both.")),
        };
        self.stage = if self.device.is_some() { Stage::Draw } else { Stage::Type };
        Ok(Step::Continue)
    }

    fn choose_type(&mut self, s: &mut Session, text: &str) -> R<Step> {
        if text.trim().eq_ignore_ascii_case(CUSTOM_WORD) {
            self.stage = Stage::Custom;
            return Ok(Step::Continue);
        }
        match read(s, |p, _| Ok(cn::saved::read(p.ledger.document(), text)?)).map_err(other)? {
            Chosen::Family(f) => self.chosen_type(s, f),
            Chosen::Saved(id) => self.chosen_saved(s, id),
        }
    }

    /// Take saved type `id`: its pins, what they carry, its pieces and how it is drawn are answered, and shown in the builder to
    /// change before the connector is placed.
    fn chosen_saved(&mut self, s: &mut Session, id: StyleRef) -> R<Step> {
        let (family, pins, name, layout) = crate::commands::in_project(s, |p, _, _| {
            let doc = p.ledger.document();
            let from = cn::saved::get(doc, &id).ok_or(CmdError::refused("That connector type is not in the project."))?;
            let name = cn::saved::name(doc, &id);
            let pins = from.pins();
            let taken = (from.connector.family.clone(), pins.clone(), name.clone(), from.layout);
            let piece = |a: &Accessory| SavedPiece { half: a.half, name: a.line.named(), piece: cn::commands::piece_of(doc, a) };
            p.defaults.connector = ConnectorChoice {
                descriptions: from.connector.pin_descriptions.iter().map(|(pin, text)| (pin.to_string(), text.to_string())).collect(),
                from: Some(SavedType { id: id.clone(), name, pins, pieces: from.accessories.iter().map(piece).collect() }),
                ..ConnectorChoice::default()
            };
            Ok(taken)
        })
        .map_err(other)?;
        // Its names go on to the next line's pins, as a list typed here does.
        (self.names, self.list) = match cn::saved::names_of(pins.clone()) {
            Names::List(v) => (self.names.clone(), Some(v)),
            Names::Letters => ("letters".into(), None),
            Names::Numbers | Names::Usual => ("numbers".into(), None),
        };
        (self.family, self.pins, self.saved) = (family, pins.len(), Some((name, id)));
        self.pins_layout = layout.map_or(self.pins_layout, |l| l == ConnectorLayout::Pins);
        self.stage = Stage::Draw;
        Ok(Step::Continue)
    }

    fn choose_custom(&mut self, s: &mut Session, name: &str) -> R<Step> {
        self.chosen_type(s, cn::families::read(&format!("{}{name}", cn::families::CUSTOM)).map_err(other)?)
    }

    fn chosen_type(&mut self, s: &mut Session, family: ConnectorFamily) -> R<Step> {
        // Nothing stays of a saved type chosen for a connector that was not placed.
        crate::commands::in_project(s, |p, _, _| {
            p.defaults.connector = ConnectorChoice::default();
            Ok(())
        })
        .map_err(other)?;
        self.family = family;
        self.saved = None;
        if self.bulkhead() {
            self.pins_layout = false;
            self.stage = Stage::Point;
        } else {
            let sizes = self.family.sizes();
            if !sizes.contains(&self.pins)
                && let Some(n) = sizes.first()
            {
                self.pins = *n;
            }
            self.stage = Stage::Pins;
        }
        Ok(Step::Continue)
    }

    fn choose_pins(&mut self, text: &str) -> R<Step> {
        let n: usize = text.trim().parse().map_err(|_| other(format!("Type a pin count from 1 to {}.", cn::MAX_PINS)))?;
        if !(1..=cn::MAX_PINS).contains(&n) {
            return Err(other(format!("A connector has 1 to {} pins.", cn::MAX_PINS)));
        }
        self.pins = n;
        self.stage = Stage::Names;
        Ok(Step::Continue)
    }

    /// The names prompt's words: `Usual` only for a type that has names of its own for this pin count.
    fn name_words(&self) -> &'static [&'static str] {
        if self.family.usual_names(self.pins).is_some() { NAME_WORDS } else { NAME_WORDS.get(1..).unwrap_or(NAME_WORDS) }
    }

    fn choose_names(&mut self, text: &str) -> R<Step> {
        let w = text.trim().to_ascii_lowercase();
        match w.as_str() {
            "usual" | "numbers" | "letters" => {
                if w == "letters" && self.pins > 26 {
                    return Err(other("Letters name at most 26 pins. Use Numbers or a list."));
                }
                self.names = w;
                self.list = None;
                self.stage = Stage::Draw;
            }
            "list" => self.stage = Stage::List,
            _ => return Err(other("Type Usual, Numbers, Letters or List.")),
        }
        Ok(Step::Continue)
    }

    fn choose_list(&mut self, text: &str) -> R<Step> {
        let v = cn::parse_list(text).map_err(other)?;
        if v.len() != self.pins {
            return Err(other(format!("Give {} pin names; got {}.", self.pins, v.len())));
        }
        self.list = Some(v);
        self.stage = Stage::Draw;
        Ok(Step::Continue)
    }

    /// Save the connector as it is built so far as a type, under the name the builder gives, and go on asking.
    fn save_type(&mut self, s: &mut Session) -> R<Step> {
        let asked = crate::commands::in_project(s, |p, _, _| Ok(p.defaults.connector.save.take())).map_err(other)?;
        let Some((name, replace)) = asked else { return Ok(Step::Continue) };
        let built = self.built(s)?;
        let ConnectorParams { family, pins, names, descriptions, parts, leave_out, layout, .. } = built;
        let params = ConnectortypeParams { name, replace, device: None, family, pins, names, descriptions, parts, leave_out, layout };
        commit_of::<Connectortype>(s, &params)?;
        Ok(Step::Continue)
    }

    fn choose_draw(&mut self, text: &str) -> R<Step> {
        self.pins_layout = match text.trim().to_ascii_lowercase().as_str() {
            "row" | "r" => false,
            "pins" | "p" => true,
            _ => return Err(other("Type Row or Pins.")),
        };
        self.stage = Stage::Point;
        Ok(Step::Continue)
    }

    fn row(&mut self, s: &mut Session, at: Pt) -> R<Step> {
        let params = ConnectorParams { at: Some(Point(at)), rotation: Some(Degrees(self.rotation)), swap: Some(self.swap), ..self.built(s)? };
        commit_of::<Connector>(s, &params)?;
        Ok(Step::Done)
    }

    fn line(&mut self, s: &mut Session, a: Pt, b: Pt) -> R<Step> {
        let mut params = ConnectorParams { rotation: Some(Degrees(self.rotation)), swap: Some(self.swap), ..self.built(s)? };
        if a.near(b, 1e-9) {
            let w = read(s, |p, page| {
                let doc = p.ledger.document();
                Ok(ecad_electrical::wires::placing::route_at(doc, page, a, ecad_electrical::wires::on_wire(doc), None)
                    .and_then(|o| ecad_electrical::wires::routes::wire_of_route(doc, o.route)))
            })
            .map_err(other)?
            .ok_or_else(|| other("Click on a wire, or draw a line across the wires."))?;
            params.wire = Some(w);
            params.line = Some(Bounded(vec![Point(a), Point(a)]));
        } else {
            params.line = Some(Bounded(vec![Point(a), Point(b)]));
        }
        let made = commit_of::<Connector>(s, &params)?;
        // The tool repeats on the connector it made (one transaction per line).
        if self.device.is_none() {
            self.device = Some((made.device, made.tag));
        }
        self.drawn += 1;
        self.first = None;
        Ok(Step::Continue)
    }

    fn intent(&self, s: &Session, cursor: Pt) -> Option<(String, bool)> {
        let (tag, new) = match &self.device {
            Some((_, t)) => (t.clone(), false),
            None => (self.next.clone(), true),
        };
        if !self.pins_on_wires() {
            let what = match (self.bulkhead(), self.halves) {
                (true, _) => format!("places {tag} ({} bulkhead)", self.family.name()),
                (false, Side::Both) => format!("places {tag}.S:1\u{2013}{n} and {tag}.P:1\u{2013}{n}", n = self.pins),
                (false, side) => format!("places the {} half of {tag}", side.word()),
            };
            return Some((what, false));
        }
        let a = self.first?;
        read(s, |p, page| {
            let doc = p.ledger.document();
            let found = ecad_electrical::cables::slash::crossings(doc, page, a, cursor, p.tolerance);
            let n = found.members.len();
            if n == 0 {
                return Ok(Some(("-> no wires".to_string(), true)));
            }
            if n > cn::MAX_PINS {
                return Ok(Some((format!("-> refused: {n} wires, at most {}", cn::MAX_PINS), true)));
            }
            let number = |m: &ecad_electrical::cables::slash::Crossing| ecad_electrical::wires::words::number_known(doc, m.position.wire()?);
            let names: Vec<String> = found.members.iter().filter_map(number).take(6).collect();
            let named = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
            let who = if new { tag.clone() } else { format!("{tag} (next free pins)") };
            Ok(Some((format!("cuts {n} wire{}{named}; {who}", if n == 1 { "" } else { "s" }), false)))
        })
        .ok()
        .flatten()
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (self.stage, i) {
            (Stage::Device, Input::Enter) => {
                self.stage = Stage::Halves;
                Ok(Step::Continue)
            }
            (Stage::Device, Input::Keyword(k) | Input::Text(k)) => self.choose_device(s, &k),
            (Stage::Halves, Input::Enter) => self.choose_halves(ecad_electrical::symbols::graphics::side_word(self.halves)),
            (Stage::Halves, Input::Keyword(k) | Input::Text(k)) => self.choose_halves(&k),
            (Stage::Type, Input::Enter) => match self.saved.clone() {
                Some((_, id)) => self.chosen_saved(s, id),
                None => self.chosen_type(s, self.family.clone()),
            },
            (Stage::Custom, Input::Keyword(k) | Input::Text(k)) => self.choose_custom(s, &k),
            (Stage::Custom, Input::Enter) => Err(other("Type the connector type's name.")),
            (Stage::Type, Input::Keyword(k) | Input::Text(k)) => self.choose_type(s, &k),
            (Stage::Pins, Input::Enter) => self.choose_pins(&self.pins.to_string()),
            (Stage::Pins, Input::Keyword(k) | Input::Text(k)) => self.choose_pins(&k),
            (Stage::Names, Input::Enter) => self.choose_names(&self.names.clone()),
            (Stage::Names, Input::Keyword(k) | Input::Text(k)) => self.choose_names(&k),
            (Stage::List, Input::Keyword(k) | Input::Text(k)) => self.choose_list(&k),
            (Stage::List, Input::Enter) => Err(other(format!("Type {} pin names, comma-separated (L,N,PE).", self.pins))),
            (Stage::Draw | Stage::Point, Input::Keyword(k)) if k == SAVE_TYPE && self.drawn == 0 => self.save_type(s),
            (Stage::Draw, Input::Enter) => self.choose_draw(if self.pins_layout { "pins" } else { "row" }),
            (Stage::Draw, Input::Keyword(k) | Input::Text(k)) => self.choose_draw(&k),
            (Stage::Point, Input::Keyword(k) | Input::Text(k)) if k.trim().eq_ignore_ascii_case("r") => {
                // Pins lie along their wire, so they turn end for end.
                self.rotation = (self.rotation + if self.pins_on_wires() { 180.0 } else { 90.0 }) % 360.0;
                Ok(Step::Continue)
            }
            (Stage::Point, Input::Keyword(k) | Input::Text(k)) if k.trim().eq_ignore_ascii_case("x") => {
                self.swap = !self.swap;
                Ok(Step::Continue)
            }
            (Stage::Point, Input::Point(p)) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let q = pt(p);
                if !self.pins_on_wires() {
                    return self.row(s, q);
                }
                match self.first {
                    None => {
                        self.first = Some(q);
                        Ok(Step::Continue)
                    }
                    Some(a) => self.line(s, a, q),
                }
            }
            (Stage::Point, Input::Enter) => {
                // A single click on a wire places one pin.
                match self.first {
                    Some(a) => self.line(s, a, a),
                    None => Ok(Step::Done),
                }
            }
            (Stage::Point, Input::Text(t)) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

/// What the keys at the point prompts do.
const TURNS: [(&str, &str); 2] = [("R", "Rotate"), ("X", "Swap the halves")];

impl Interactive for PlaceConnector {
    fn name(&self) -> &'static str {
        "CONNECTOR"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let text = Accept { point: false, number: false, text: true, select: false, enter: true };
        let with = |label: &str, words: &[&str], default: String| {
            let mut p = Prompt::new(label, text).kw(words);
            p.default = Some(default);
            p
        };
        match self.stage {
            Stage::Device => with("Connector", &["New"], self.next.clone()),
            Stage::Halves => with("Halves", HALF_WORDS, ecad_electrical::symbols::graphics::side_word(self.halves).to_string()),
            Stage::Type => with("Type", TYPE_WORDS, self.saved.as_ref().map_or_else(|| self.family.name().to_string(), |(name, _)| name.clone())),
            Stage::Custom => Prompt::new("Type name", text),
            Stage::Pins => {
                let sizes: Vec<String> = self.family.sizes().iter().map(ToString::to_string).collect();
                let references: Vec<&str> = sizes.iter().map(String::as_str).collect();
                with("Pins", &references, self.pins.to_string())
            }
            Stage::Names => with("Pin names", self.name_words(), {
                // A type without names of its own numbers its pins.
                let mut w = if self.names == "usual" && self.name_words().len() < NAME_WORDS.len() { "numbers".into() } else { self.names.clone() };
                if let Some(c) = w.get_mut(..1) {
                    c.make_ascii_uppercase();
                }
                w
            }),
            Stage::List => Prompt::new("Pin names, comma-separated", text),
            Stage::Draw => with("Draw", DRAW_WORDS, if self.pins_layout { "Pins".into() } else { "Row".into() }),
            Stage::Point if !self.pins_on_wires() => {
                Prompt::new("Insertion point (R rotates, X swaps the halves)", Accept::POINT).kw(&["R", "X"]).named(&TURNS).on_grid()
            }
            Stage::Point => match self.first {
                None if self.drawn > 0 => {
                    Prompt::new("Next line across the wires, first point (R turns, X swaps the halves, Enter ends)", Accept::POINT)
                        .kw(&["R", "X"])
                        .named(&TURNS)
                }
                None => Prompt::new("Line across the wires, first point, or click one wire (R turns, X swaps the halves)", Accept::POINT)
                    .kw(&["R", "X"])
                    .named(&TURNS),
                Some(a) => Prompt::new("Second point (R turns, X swaps the halves, Enter: just this wire)", Accept::POINT)
                    .kw(&["R", "X"])
                    .named(&TURNS)
                    .base(v2(a)),
            },
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "connector", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.first {
            Some(a) if in_range(cursor) => vec![line_kind(a, pt(cursor))],
            _ => Vec::new(),
        }
    }
    /// What a click would place.
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        (self.stage == Stage::Point && in_range(cursor) && pixel(s).is_some())
            .then(|| self.intent(s, pt(cursor)))?
            .map(|(text, refused)| Says { text, refused })
    }
    /// A ring at each crossing, and the names of the halves.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if self.stage != Stage::Point || !in_range(cursor) {
            return Vec::new();
        }
        let Some(px) = pixel(s) else { return Vec::new() };
        let mut out = Vec::new();
        if let Some(a) = self.first
            && let Ok(found) = read(s, |p, page| Ok(ecad_electrical::cables::slash::crossings(p.ledger.document(), page, a, pt(cursor), p.tolerance)))
        {
            for m in found.members.iter().take(cn::MAX_PINS) {
                out.push(preview_entity(s, ring_kind(m.at, RING_PX, px), ATTACHED_ACI));
            }
            for (at, name) in read(s, |p, _| Ok(self.half_marks(p.ledger.document(), &found))).unwrap_or_default() {
                out.push(preview_text(s, Pt::new(at.x + MARK_PX * px, at.y), px, name, ATTACHED_ACI));
            }
        }
        out
    }
}

//! Cable Slash.

use crate::cables::CABLE;
use crate::cables::commands::{Cableslash, CableslashParams};
use crate::pointer::pick::{can_start, in_range, pixel, pt, read, v2};
use crate::pointer::preview::{ATTACHED_ACI, REFUSE_ACI, RING_PX, line_kind, preview_entity, ring_kind};
use crate::properties::forms::{R, Safe, commit, commit_of, hex_of, not_a_point, other, safely};
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::cables::commands::draw as rules;
use ecad_electrical::cables::{asked, slash};
use ecad_electrical::commands::input::{OUT_OF_RANGE, Point, TextOrNumber};
use ecad_model::{CableId, Pt, WireId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// `cableslash`: two clicks across wires make one cable of the wires crossed.
pub(crate) fn cableslash(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(CableSlash::default())))
}

#[derive(Default)]
struct CableSlash {
    first: Option<Pt>,
    /// The cable picked (`Cable` keyword, or the options' picker);
    /// `None` is New cable.
    cable: Option<CableId>,
    /// Asking `Cable tag or [New] <New>`.
    asking: bool,
    /// The line of a new cable, drawn: what the cable is is asked now ([`crate::cables::next`]).
    drawn: Option<Drawn>,
}

/// A line drawn across wires, and what it crosses.
struct Drawn {
    from: Pt,
    to: Pt,
    found: slash::Crossings,
    /// The numbers of the wires crossed that go once they are cores: the project numbers no cores.
    numbers: Vec<ecad_canvas::doc::Handle>,
}

/// Asked once the line is drawn.
const TAG_PROMPT: &str = "Name of the cable";

/// The `Cable` keyword's prompt.
pub(crate) const CABLE_PROMPT: &str = "Cable tag or [New] <New>";

/// Rings drawn by the crossing preview at most (the text still counts every crossing).
const MAX_PREVIEW_RINGS: usize = 200;

/// What the crossing preview shows for a slash: ring positions (will join, blocks) and the text
/// line, with whether the slash would be refused.
struct SlashPreview {
    join: Vec<Pt>,
    block: Vec<Pt>,
    text: String,
    refused: bool,
}

impl CableSlash {
    fn tolerance(s: &Session) -> f64 {
        read(s, |p, _| Ok(p.tolerance)).unwrap_or(1e-6)
    }

    /// The preview for `from → to`, from the same crossing function the JSON form uses. `None`
    /// when the project cannot be read now (busy) or the slash has no length.
    fn draw(s: &Session, from: Pt, to: Pt, cable: Option<CableId>) -> Option<SlashPreview> {
        read(s, |p, page| {
            if from.near(to, p.tolerance) {
                return Ok(None);
            }
            let doc = p.ledger.document();
            let found = slash::crossings(doc, page, from, to, p.tolerance);
            // A drawn cable's own cores are shown again, never blocked.
            let blocked: Vec<_> = slash::blocked(doc, &found.members).into_iter().filter(|(_, k)| Some(*k) != cable).collect();
            let blocking: BTreeSet<ecad_model::CorePosition> = blocked.iter().map(|(m, _)| m.position).collect();
            let (n, others) = (found.members.len(), found.ignored.len());
            let (text, refused) = if n > slash::MAX_CABLE_MEMBERS {
                (format!("-> refused: more than {} wires", slash::MAX_CABLE_MEMBERS), true)
            } else if !blocked.is_empty() {
                (format!("-> refused: {} already in a cable", slash::wires(blocked.len())), true)
            } else if n == 0 {
                // Refused too (red whenever the slash would be refused).
                ("-> no wires".to_string(), true)
            } else if others > 0 {
                let objects = if others == 1 { "1 other object".to_string() } else { format!("{others} other objects") };
                (format!("-> {}, {objects} ignored", slash::wires(n)), false)
            } else {
                (format!("-> {}", slash::wires(n)), false)
            };
            // Onto a cable not drawn, the cores the wires get, in
            // order, so the order is seen before the commit; more wires than free cores is refused.
            let (text, refused) = match cable {
                Some(k) if !refused && doc.cables().contains_key(&k) && !ecad_electrical::cables::is_drawn(doc, k) => {
                    let tag = ecad_electrical::cables::cable_title(doc, k);
                    match ecad_electrical::cables::commands::cables::assign_cores(doc, k, n) {
                        Ok(cores) => {
                            let labels: Vec<String> = cores.into_iter().flatten().collect();
                            (format!("{text} onto {tag} ({})", labels.join(", ")), false)
                        }
                        Err(e) => (format!("-> refused: {e}"), true),
                    }
                }
                Some(k) if !refused && doc.cables().contains_key(&k) => {
                    match ecad_electrical::references::cables::plan_slash_continue(doc, k, &found.members) {
                        Ok(_) => (format!("{text}, continuing {}", ecad_electrical::cables::cable_title(doc, k)), false),
                        Err(e) => (format!("-> refused: {e}"), true),
                    }
                }
                _ => (text, refused),
            };
            let (mut join, mut block) = (Vec::new(), Vec::new());
            for m in found.members.iter().take(MAX_PREVIEW_RINGS) {
                if blocking.contains(&m.position) {
                    block.push(m.at);
                } else {
                    join.push(m.at);
                }
            }
            Ok(Some(SlashPreview { join, block, text, refused }))
        })
        .ok()
        .flatten()
    }

    fn finish(s: &mut Session, from: Pt, to: Pt, cable: Option<CableId>) -> R<Step> {
        let mut params = json!({"from": [from.x, from.y], "to": [to.x, to.y]});
        if let Some(k) = cable {
            params["cable"] = json!(k.hex());
        }
        let r = commit(s, "cableslash", &params)?;
        let ids = |key: &str| -> Vec<u128> {
            r.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().and_then(ecad_model::hex_id)).collect()
        };
        let (members, loose) = (ids("wires"), ids("lines"));
        let (ignored, touched) = (ids("ignored").len(), ids("touched").len());
        let cable = ecad_model::hex_id(&hex_of(&r, "cable")).unwrap_or_default();
        let lines = read(s, |p, _| {
            let doc = p.ledger.document();
            let members: Vec<ecad_model::CorePosition> = members
                .iter()
                .map(|c| ecad_model::CorePosition::Wire(WireId::from(*c)))
                .chain(loose.iter().map(|r| ecad_model::connectivity::wire_order::core_position(doc, (*r).into())))
                .collect();
            Ok(slash::created_lines(doc, cable.into(), &members, ignored, touched))
        })
        .unwrap_or_else(|_| vec!["Cable created.".to_string()]);
        for l in lines {
            s.echo(l);
        }
        Ok(Step::Done)
    }

    /// The line `from → to` is drawn: ask what the new cable is, where the person has it so, else make it.
    fn drawn(&mut self, s: &mut Session, from: Pt, to: Pt) -> R<Step> {
        if self.cable.is_some() || !read(s, |p, _| Ok(p.defaults.cable.ask)).unwrap_or(false) {
            return Self::finish(s, from, to, self.cable);
        }
        let found = crate::commands::on_project(s, |p, _, page| {
            let doc = p.ledger.document();
            let found = rules::crossed(doc, page, from, to, p.tolerance)?;
            rules::none_in_a_cable(doc, &found)?;
            let wires = found.members.iter().map(|m| asked::wire_words(doc, m)).collect();
            let next = p.indexes.tag_high.peek_auto(doc, &ecad_electrical::devices::tags::cable_prefix(doc))?;
            p.defaults.cable.begin(next, wires);
            Ok(found)
        })?;
        let numbers = Self::numbers_that_go(s, &found);
        self.drawn = Some(Drawn { from, to, found, numbers });
        Ok(Step::Continue)
    }

    /// The wire numbers on the page that are left out once `found` are cores of a cable.
    fn numbers_that_go(s: &Session, found: &slash::Crossings) -> Vec<ecad_canvas::doc::Handle> {
        let cores: std::collections::BTreeSet<WireId> = found.members.iter().filter_map(|m| m.position.wire()).collect();
        let Ok(d) = s.doc() else { return Vec::new() };
        read(s, |p, page| {
            let (entry, project) = (&ecad_electrical::defaults::wires::WIRING_NUMBER_CORES, ecad_model::registry::Scope::project());
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(Vec::new()) };
            if ecad_model::registry::resolve(p.ledger.document(), entry, project).flag() {
                return Ok(Vec::new());
            }
            let goes = |h| matches!(map.get(h), Some(crate::Mapped::Label(w)) if cores.contains(&w));
            Ok(d.model.iter().map(|e| e.handle).filter(|h| goes(*h)).collect())
        })
        .unwrap_or_default()
    }

    /// What the cable drawn is: Enter takes what is chosen, a text typed is its tag. Refused, it goes on asking.
    fn answer(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let typed = match i {
            Input::Cancel => return Ok(Step::Cancel),
            Input::Enter => None,
            Input::Text(t) | Input::Keyword(t) => Some(t.trim().to_string()),
            _ => return Ok(Step::Continue),
        };
        let Some(line) = &self.drawn else { return Ok(Step::Continue) };
        let said = crate::commands::on_any_page(s, |p, _| {
            if let Some(tag) = typed {
                p.defaults.cable.tag = tag;
            }
            p.defaults.cable.refused = None;
            let (doc, choice) = (p.ledger.document(), &p.defaults.cable);
            Ok(match choice.wrong(doc).first() {
                Some(why) => Err(why.to_string()),
                None => Ok(choice.said(doc)),
            })
        })
        .map_err(other)?;
        let params = CableslashParams {
            from: Point(line.from),
            to: Point(line.to),
            tag: None,
            cable: None,
            cable_type: None,
            length: None,
            cores: None,
            core_colours: None,
        };
        let made = said.map_err(other).and_then(|said| {
            let text = |v: Option<String>| v.map(TextOrNumber::Text);
            let colours: std::collections::BTreeMap<_, _> = said.colours.iter().map(|(core, c)| (core.clone(), c.to_string())).collect();
            let params = CableslashParams {
                tag: said.tag,
                cable_type: text(said.cable_type),
                length: text(said.length),
                cores: said.cores,
                core_colours: (!colours.is_empty()).then_some(colours),
                ..params
            };
            commit_of::<Cableslash>(s, &params)
        });
        match made {
            Ok(_) => Ok(Step::Done),
            Err(e) => {
                let why = e.to_string();
                s.echo(why.clone());
                let _ = crate::commands::on_any_page(s, |p, _| {
                    let shown = p.defaults.cable.wrong(p.ledger.document()).first().is_some();
                    p.defaults.cable.refused = (!shown).then_some(why);
                    Ok(())
                });
                Ok(Step::Continue)
            }
        }
    }

    /// The cable as it will be drawn: its line, a dot on each wire it takes, and its texts.
    fn before_it_is_made(s: &Session, line: &Drawn) -> Vec<Entity> {
        let px = pixel(s).unwrap_or(1.0);
        read(s, |p, _| {
            let (doc, choice) = (p.ledger.document(), &p.defaults.cable);
            let draw = crate::styles::draw::DrawStyles::new(doc, p.display.sheet);
            let mut e = preview_entity(s, line_kind(line.from, line.to), ATTACHED_ACI);
            e.common.color = ecad_canvas::doc::color::Color::ByLayer;
            e.common.linetype = draw.cable_linetype.into();
            let mut out = vec![e];
            let cable = crate::cables::draw::rgb(p.display.sheet.color(ecad_model::palette::Meaning::Cable));
            // A dot is rings from its middle out.
            for m in line.found.members.iter().take(MAX_PREVIEW_RINGS) {
                out.extend([1.0, 2.0, 3.0, 4.0, 5.0].map(|d| {
                    let mut e = preview_entity(s, ring_kind(m.at, d, px), ATTACHED_ACI);
                    e.common.color = ecad_canvas::doc::color::Color::True(cable);
                    e
                }));
            }
            let (measure, look) = (&crate::cables::draw::font_width, &crate::styles::draw::LOOK);
            let said = choice.said(doc);
            let texts = asked::texts(doc, line.from, line.to, &line.found.members, choice.tag.trim(), &said, p.tolerance, measure, look);
            out.extend(texts.iter().map(|t| crate::project::part_entity(&draw, t, ecad_canvas::doc::Handle(0))));
            Ok(out)
        })
        .unwrap_or_default()
    }

    /// The cable `text` names for the picker: a tag (or ID) of any cable; a drawn one may be
    /// slashed again, on this page too.
    fn pick(s: &Session, text: &str) -> R<CableId> {
        read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(ecad_electrical::cables::commands::cables::cable_named(doc, text)?)
        })
        .map_err(other)
    }

    /// The status line after a pick: `Slash the wires of -W03 (4 cores).`
    fn picked_words(s: &Session, k: CableId) -> String {
        read(s, |p, _| {
            let doc = p.ledger.document();
            let tag = ecad_electrical::cables::cable_title(doc, k);
            Ok(match ecad_electrical::cables::cores::cable_cores(doc, k).and_then(|c| c.offer) {
                Some(o) if !ecad_electrical::cables::is_drawn(doc, k) => format!("Slash the wires of {tag} ({} cores).", o.len()),
                _ if !ecad_electrical::cables::is_drawn(doc, k) => format!("Slash the wires of {tag}."),
                _ => format!("Slash {tag}'s wires here, or free wires that join it."),
            })
        })
        .unwrap_or_default()
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if self.drawn.is_some() {
            return self.answer(s, i);
        }
        // `Cable` picks a cable by tag, `New` (or Enter) a new one.
        if self.asking {
            return match i {
                Input::Keyword(k) if k.eq_ignore_ascii_case("New") => {
                    self.cable = None;
                    self.asking = false;
                    s.echo("New cable: the next free tag.".to_string());
                    Ok(Step::Continue)
                }
                Input::Enter => {
                    self.cable = None;
                    self.asking = false;
                    Ok(Step::Continue)
                }
                Input::Text(t) | Input::Keyword(t) => {
                    let k = Self::pick(s, &t)?;
                    self.cable = Some(k);
                    self.asking = false;
                    s.echo(Self::picked_words(s, k));
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            };
        }
        match i {
            Input::Keyword(k) if k.eq_ignore_ascii_case(CABLE) => {
                self.asking = true;
                Ok(Step::Continue)
            }
            Input::Point(p) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let q = pt(p);
                match self.first {
                    None => {
                        self.first = Some(q);
                        Ok(Step::Continue)
                    }
                    // The same point again is ignored (as Wire ignores a repeated point).
                    Some(a) if a.near(q, Self::tolerance(s)) => Ok(Step::Continue),
                    // A refusal keeps the first point: the prompt of step 2 repeats.
                    Some(a) => self.drawn(s, a, q),
                }
            }
            Input::Keyword(k) if k == "Undo" => {
                self.first = None;
                Ok(Step::Continue)
            }
            // A slash needs two clicks: Enter never commits.
            Input::Enter => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for CableSlash {
    fn name(&self) -> &'static str {
        "CABLESLASH"
    }
    fn leaves(&self, _s: &Session) -> Vec<ecad_canvas::doc::Handle> {
        self.drawn.as_ref().map(|d| d.numbers.clone()).unwrap_or_default()
    }

    fn prompt(&self, s: &Session) -> Prompt {
        if self.drawn.is_some() {
            let tag = read(s, |p, _| Ok(p.defaults.cable.tag.clone())).unwrap_or_default();
            return Prompt::new(TAG_PROMPT, Accept::TEXT).default(tag);
        }
        if self.asking {
            return Prompt::new(CABLE_PROMPT, Accept::TEXT).kw(&["New"]).default("New");
        }
        match self.first {
            None => Prompt::new("Specify first point of cable line", Accept::POINT).kw(&[CABLE]),
            Some(a) => Prompt::new("Specify second point of cable line", Accept::POINT).kw(&["Undo", CABLE]).base(v2(a)),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "cableslash", |s| self.step(s, i))
    }
    /// The rubber band from the first point to the cursor.
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        match self.first.filter(|_| self.drawn.is_none()) {
            Some(a) if in_range(cursor) => vec![line_kind(a, pt(cursor))],
            _ => Vec::new(),
        }
    }
    /// What the slash would take: `-> 3 wires`.
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        let a = self.first.filter(|_| in_range(cursor) && self.drawn.is_none())?;
        Self::draw(s, a, pt(cursor), self.cable).map(|draw| Says { text: draw.text, refused: draw.refused })
    }
    /// The crossing preview: a green ring on each wire that will join, a red one
    /// on each wire that blocks the slash.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if let Some(line) = &self.drawn {
            return Self::before_it_is_made(s, line);
        }
        let (Some(a), Some(px)) = (self.first, pixel(s)) else { return Vec::new() };
        if !in_range(cursor) {
            return Vec::new();
        }
        let Some(draw) = Self::draw(s, a, pt(cursor), self.cable) else { return Vec::new() };
        let ring = |at: &Pt, aci: u8| [RING_PX - 1.0, RING_PX, RING_PX + 1.0].map(|d| preview_entity(s, ring_kind(*at, d, px), aci));
        let mut out: Vec<Entity> = draw.join.iter().flat_map(|at| ring(at, ATTACHED_ACI)).collect();
        out.extend(draw.block.iter().flat_map(|at| ring(at, REFUSE_ACI)));
        out
    }
}

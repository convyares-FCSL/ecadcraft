//! The Rating section of Project ▸ Wires and Cables: the basis, the factors with where each came from, what the
//! conductor carries
//! against its protective device, and its volt drop with what that rests on or what is missing for one. It reads one kept result
//! ([`ecad_electrical::circuits::circuit::Rating`], copied by the tab's view) and writes through `rating`.
//!
//! **Update map.** Nothing of its own: it shows the result the view holds this frame.

use crate::AppError;
use ecad_electrical::circuits::circuit::{NoDrop, Rating, RestsOn, VoltDrop};
use ecad_electrical::circuits::commands::{RatingParams, RatingtableParams};
use ecad_electrical::circuits::{self, RatedSubject};
use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::devices::ratings::dataset;
use ecad_electrical::styles::commands::defaults::{Setdefault, SetdefaultParams};
use ecad_model::Word;
use ecad_model::objects::wire::{Basis, SupplySystem};
use ecad_model::registry::Level;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{line, space, ui_type};
use eframe::egui::{self, Stroke, pos2, vec2};

/// The stable id (author id) its rows' and fields' ids start with.
pub(crate) const SECTION: &str = "ecad.project.detail.rating";

/// The entry of a wire's length: its row's own name is `length`, so the two ids differ.
const RUN_LENGTH: &str = "run_length";
/// A cable's typed voltage: a name of its own beside its row's, **Voltage**.
const TYPED_VOLTAGE: &str = "typed_voltage";

/// What the section shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    pub rating: Rating,
    /// The methods the project's rating table has rows for (all IEC names when none).
    pub methods: Vec<&'static str>,
    pub from_supply: Option<FromSupply>,
    /// What the temperature worked out inside its enclosure rests on: said where the wire is rated at it.
    pub heat: Option<String>,
    pub writable: bool,
}

/// The volt drop added up from the supply, with the cables named that are missing from it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FromSupply {
    dropped: ecad_electrical::circuits::from_supply::Dropped,
    cables: String,
}

impl FromSupply {
    pub(crate) fn of(doc: &ecad_model::Document, dropped: ecad_electrical::circuits::from_supply::Dropped) -> Self {
        let cables = dropped.missing.cables.iter().map(|k| RatedSubject::Cable(*k).words(doc)).collect::<Vec<_>>().join(", ");
        Self { dropped, cables }
    }

    fn row(&self) -> Row {
        let percent = circuits::circuit::fmt_percent(self.dropped.percent);
        let value = if self.dropped.at_least() { tr!("wires.rating.at_least", percent = percent) } else { format!("{percent} %") };
        let m = &self.dropped.missing;
        let mut why: Vec<String> = Vec::new();
        if !self.cables.is_empty() {
            why.push(tr!("wires.rating.no_drop_of", cables = self.cables.clone()));
        }
        // What it holds, so that a cable left out is told from panel wiring.
        if self.dropped.at_least() && self.dropped.cables > 0 {
            why.push(tr!("wires.rating.cables_counted", n = self.dropped.cables as u64));
        }
        if m.no_length > 0 {
            why.push(tr!("wires.rating.wires_no_length", n = m.no_length as u64));
        }
        for (missing, words) in [
            (m.wires, tr!("wires.rating.no_drop_of_a_wire")),
            (m.loads, tr!("wires.rating.only_known_loads")),
            (m.way, tr!("wires.rating.way_not_known")),
        ] {
            if missing {
                why.push(words.to_string());
            }
        }
        let note = why.join(", ");
        let mut x = row(tr!("wires.rating.from_supply"), value, note.clone());
        x.tip = tr!("wires.rating.from_supply_how").to_string();
        if !note.is_empty() {
            x.tip = format!("{note}. {}", x.tip);
        }
        x
    }
}

/// One row: label, value, note, the note's tone, a tooltip, and the `rating` key it edits.
struct Row {
    label: &'static str,
    value: String,
    note: String,
    tone: Option<Tone>,
    tip: String,
    edit: Option<&'static str>,
    strong: bool,
    /// The location a panel temperature is written to.
    loc: Option<String>,
}

fn row(label: &'static str, value: impl Into<String>, note: impl Into<String>) -> Row {
    Row { label, value: value.into(), note: note.into(), tone: None, tip: String::new(), edit: None, strong: false, loc: None }
}

/// A write the Rating section asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RatingWrite {
    /// A `rating` call.
    Rating(Box<RatingParams>),
    /// A wire's length (none clears it).
    Length(ecad_model::WireId, Option<String>),
    /// The project's panel temperature, when the wire has no location.
    Default(Box<SetdefaultParams>),
}

/// A typed value as a rating key's value: text, or null when cleared.
fn value_of(t: &str, clear: bool) -> Option<TextOrNumber> {
    (!clear).then(|| TextOrNumber::Text(t.to_string()))
}

fn factor<'a>(r: &'a Rating, name: &str) -> Option<&'a circuits::circuit::Factor> {
    r.factors.iter().find(|f| f.name == name)
}

fn rows(r: &Rating) -> Vec<Row> {
    let cable = matches!(r.subject, RatedSubject::Cable(_));
    let mut v = Vec::new();
    let temp_row = |v: &mut Vec<Row>, name: &'static str, label: &'static str| {
        if let Some(f) = factor(r, name) {
            let mut x = row(label, format!("\u{d7} {}", circuits::circuit::fmt_factor(f.factor)), f.input.clone());
            x.tip = format!("{} \u{b7} {}", f.input, f.from.words());
            if cable {
                x.edit = Some("ambient");
            } else {
                // The panel temperature is set here, on the wire's location (else the
                // project default).
                x.edit = Some("panel");
                x.loc = match &f.from {
                    circuits::circuit::FactorSource::Location(l) | circuits::circuit::FactorSource::Heat(l) => Some(l.clone()),
                    _ => r.locations.first().cloned(),
                };
            }
            if f.from.is_computed() {
                x.note = tr!("wires.rating.input_computed", input = f.input.to_string());
            }
            v.push(x);
        }
    };
    let group_row = |v: &mut Vec<Row>| {
        let (name, label, key) =
            if cable { ("grouping", tr!("wires.rating.grouping"), "grouped") } else { ("bundling", tr!("wires.rating.bundled"), "bundling") };
        if let Some(f) = factor(r, name) {
            let mut x = row(label, format!("\u{d7} {}", circuits::circuit::fmt_factor(f.factor)), f.input.clone());
            match &f.from {
                circuits::circuit::FactorSource::NotSet => {
                    x.note = f.from.words();
                    x.tone = Some(Tone::Warning);
                }
                circuits::circuit::FactorSource::SetHere => {
                    if f.is_plain_number() {
                        x.note = f.from.words();
                    }
                }
                from => x.note = format!("{} \u{b7} {}", f.input, from.words()),
            }
            x.tip = f.from.words();
            x.edit = Some(key);
            v.push(x);
        } else if cable {
            let mut x = row(label, "\u{d7} 1.00", tr!("wires.rating.n1_circuit"));
            x.edit = Some(key);
            v.push(x);
        }
    };
    match r.basis {
        Basis::Datasheet => {
            if let Some((a, at)) = r.rated {
                v.push(row(
                    tr!("wires.rating.rated"),
                    dataset::amps_text(a),
                    tr!("wires.rating.at_at", at = (dataset::celsius_text(at)).to_string()),
                ));
                temp_row(
                    &mut v,
                    if cable { "ambient" } else { "panel" },
                    if cable { tr!("wires.rating.ambient") } else { tr!("wires.rating.panel") },
                );
                group_row(&mut v);
            }
        }
        Basis::Table => {
            if let Some((a, size, method)) = r.table_value {
                let name = r.table.as_ref().map(|(n, _)| n.clone()).unwrap_or_default();
                let mut x = row(
                    tr!("title_blocks.inspector.table"),
                    dataset::amps_text(a),
                    format!("{} \u{b7} {method} \u{b7} {name}", dataset::area_text(size)),
                );
                x.tip = r
                    .table
                    .as_ref()
                    .map(|(n, src)| {
                        tr!(
                            "wires.rating.rating_table_n_source_src",
                            n = n.to_string(),
                            src = (if src.is_empty() { tr!("wires.rating.not_given") } else { src }).to_string()
                        )
                    })
                    .unwrap_or_default();
                if !cable {
                    x.tip.push_str(tr!("wires.rating.iec_b1_a_panel_datasheet_usually"));
                }
                v.push(x);
                temp_row(
                    &mut v,
                    if cable { "ambient" } else { "panel" },
                    if cable { tr!("wires.rating.ambient") } else { tr!("wires.rating.panel") },
                );
                group_row(&mut v);
            }
        }
        Basis::Manual => {
            let mut x =
                row(tr!("wires.rating.carries"), r.iz.map(dataset::amps_text).unwrap_or_else(|| "\u{2014}".into()), tr!("wires.rating.set_by_hand"));
            x.edit = Some("manual");
            v.push(x);
        }
    }
    v
}

fn carries(r: &Rating) -> Row {
    let iz = r.iz.map(|x| format!("{} A", circuits::circuit::fmt_amps(x, r.sized_for()))).unwrap_or_else(|| "\u{2014}".into());
    let mut x = row(tr!("wires.rating.carries"), iz, tr!("wires.rating.no_protective_device"));
    x.strong = true;
    let back = r.limit.as_ref().and_then(|l| Some((l, l.back.as_ref()?)));
    if let Some((limit, back)) = back {
        let amps = circuits::circuit::fmt_amps(limit.amps, None);
        let ok = r.iz.map(|iz| iz >= limit.amps);
        let mark = ok.map_or("", |ok| if ok { " \u{2713}" } else { " \u{d7}" });
        x.note = format!("{}{mark}", tr!("wires.rating.return_amps", amps = amps));
        x.tone = ok.map(|ok| if ok { Tone::Ok } else { Tone::Error });
        x.tip = tr!("wires.rating.return_of_circuits", circuits = back.words(), amps = circuits::circuit::fmt_amps(limit.whole, None));
    } else if let Some(d) = &r.device {
        // A device's tag, or the supply on no page in the language shown.
        let tag = if d.of == circuits::upstream::Upstream::Incoming { crate::text::label(&d.tag).to_string() } else { d.tag.to_string() };
        // What it is sized for, when that is less than all of the device upstream.
        let counted = r.sized_for().filter(|a| Some(*a) != d.amps);
        let of = |a: f64| match counted {
            Some(counted) => tr!(
                "wires.rating.tag_amps_counted_of_it",
                tag = tag.clone(),
                amps = dataset::fmt_num(a),
                counted = circuits::circuit::fmt_amps(counted, None)
            ),
            None => format!("{} {} A", tag, dataset::fmt_num(a)),
        };
        match (d.amps, r.iz) {
            (Some(a), Some(iz)) => {
                let ok = iz >= counted.unwrap_or(a);
                x.note = format!("{} {}", of(a), if ok { "\u{2713}" } else { "\u{d7}" });
                x.tone = Some(if ok { Tone::Ok } else { Tone::Error });
                x.tip = tr!("wires.rating.tag_how_ib_in_iz_for", tag = tag.clone(), how = d.how.word().to_string());
            }
            (None, _) => x.note = tr!("wires.rating.tag_rating_has_no_current", tag = tag.clone()),
            (Some(a), None) => x.note = of(a),
        }
    }
    if let Some(l) = &r.limit {
        let mut why = Vec::new();
        if let Some(b) = &l.breakers {
            why.push(tr!("wires.rating.sized_for_breakers", amps = circuits::circuit::fmt_amps(b.amps, None), breakers = b.words()));
        }
        if let Some(s) = &l.share {
            let n = s.among.to_string();
            why.push(if s.taken_as_equal { tr!("wires.rating.shared_equally", n = n) } else { tr!("wires.rating.shared_by_size_and_length", n = n) });
        }
        for w in why {
            x.tip.push_str(if x.tip.is_empty() { "" } else { "\n" });
            x.tip.push_str(&w);
        }
    }
    x
}

/// What stands in the way of a volt drop, in words.
fn no_drop_words(why: NoDrop, cable: bool) -> &'static str {
    match why {
        NoDrop::Size if cable => tr!("wires.rating.no_drop.core_size"),
        NoDrop::Length => tr!("wires.rating.no_drop.length"),
        NoDrop::Current => tr!("wires.rating.no_drop.current"),
        NoDrop::Size => tr!("wires.rating.no_drop.size"),
        NoDrop::Table => tr!("wires.rating.no_drop.table"),
        NoDrop::Resistance if cable => tr!("wires.rating.no_drop.resistance"),
        NoDrop::Resistance => tr!("wires.rating.no_drop.wire_resistance"),
        NoDrop::Temperature => tr!("wires.rating.no_drop.temperature"),
        NoDrop::Reactance => tr!("wires.rating.no_drop.reactance"),
        NoDrop::Potential => tr!("wires.rating.no_drop.potential"),
        NoDrop::Supply => tr!("wires.rating.no_drop.supply"),
        NoDrop::NeutralVoltage => tr!("wires.rating.no_drop.neutral_voltage"),
        NoDrop::LineVoltage => tr!("wires.rating.no_drop.line_voltage"),
        NoDrop::Phases => tr!("wires.rating.no_drop.phases"),
        NoDrop::Voltage => tr!("wires.rating.no_drop.voltage"),
        NoDrop::Mixed => tr!("wires.rating.no_drop.mixed"),
        NoDrop::Return => tr!("wires.rating.no_drop.return"),
        NoDrop::Earth => "",
    }
}

/// A volt drop's figure, and the words its current is told in.
fn drop_words(vd: &VoltDrop) -> (String, String) {
    let percent = circuits::circuit::fmt_percent(vd.percent);
    match &vd.rests_on {
        RestsOn::Load(_) => (format!("{percent} %"), vd.rests_on.words()),
        RestsOn::KnownLoads => (tr!("wires.rating.at_least", percent = percent), tr!("wires.rating.known_loads_only").to_string()),
        RestsOn::Device(tag) => (format!("{percent} %"), tr!("wires.rating.device_stands_for_current", tag = tag.clone())),
    }
}

/// The volt drop's rows: what it rests on (a wire's length, the supply, the load) and the figure, or a dash and what is
/// missing for one.
fn after(r: &Rating, from_supply: Option<&FromSupply>) -> Vec<Row> {
    let mut v = Vec::new();
    let cable = matches!(r.subject, RatedSubject::Cable(_));
    let own = match &r.voltdrop {
        Ok(_) => true,
        Err(why) => why.iter().all(|w| w.is_missing()),
    };
    if !cable && own {
        let (value, note) = match r.metres {
            Some(m) => (format!("{} m", dataset::fmt_num(m)), tr!("cables.editor.set_here")),
            None => ("\u{2014}".to_string(), tr!("wires.rating.not_set")),
        };
        let mut x = row(tr!("cables.editor.length"), value, note);
        x.edit = Some(RUN_LENGTH);
        v.push(x);
    }
    match &r.voltdrop {
        Ok(vd) => {
            let mut x = row(tr!("settings.potentials.supply"), vd.supply.clone(), vd.supply_from.words());
            x.tip = (if cable { tr!("wires.rating.the_cable_s_own_voltage_and") } else { tr!("wires.rating.wire_supply") }).to_string();
            v.push(x);
            let ok = vd.percent <= vd.limit;
            let (value, why) = drop_words(vd);
            let against =
                format!("{} {} % {}", if ok { "\u{2264}" } else { ">" }, dataset::fmt_num(vd.limit), if ok { "\u{2713}" } else { "\u{d7}" });
            let mut x = row(tr!("wires.rating.volt_drop"), value, against);
            x.tone = Some(if ok { Tone::Ok } else { Tone::Warning });
            let amps = dataset::fmt_num(vd.amps);
            if cable {
                x.tip = tr!("wires.rating.at_amps_a_why_this_cable", amps = amps, why = why);
                x.edit = Some("vd_limit");
            } else {
                x.tip = tr!("wires.rating.at_amps_a_why_this_wire", amps = amps, why = why, metres = dataset::fmt_num(vd.metres));
            }
            let tip = x.tip.clone();
            v.push(x);
            // Of a cable, or a panel wire, on three lines: the line whose drop it is, and what comes back in its neutral.
            if vd.line.is_some() || vd.neutral.is_some() {
                let shown = |a: f64| dataset::amps_text(circuits::circuit::half_up(a, 2));
                let line = vd.line.clone().unwrap_or_else(|| tr!("wires.rating.not_known").to_string());
                let note = match vd.neutral {
                    Some(n) => tr!("wires.rating.line_and_neutral", amps = shown(vd.amps), neutral = shown(n)),
                    None => shown(vd.amps),
                };
                let (label, how) = if cable {
                    (tr!("wires.rating.worst_line"), tr!("wires.rating.worst_line_how"))
                } else {
                    (tr!("wires.rating.own_line"), tr!("wires.rating.own_line_how"))
                };
                let mut x = row(label, line, note);
                x.tip = how.to_string();
                v.push(x);
            }
            // Not the load's own current: said beside the figure.
            let stands = match &vd.rests_on {
                RestsOn::Load(_) => None,
                RestsOn::KnownLoads => Some(tr!("wires.rating.only_known_loads").to_string()),
                RestsOn::Device(tag) => Some(tr!("wires.rating.at_device_rating", tag = tag.clone())),
            };
            if let Some(note) = stands {
                let mut x = row(tr!("wires.rating.worked_out_at"), dataset::amps_text(vd.amps), note);
                x.tip = tip;
                v.push(x);
            }
        }
        // An earth carries no load current: no row.
        Err(why) if why.contains(&NoDrop::Earth) => {}
        Err(why) => {
            let words = why.iter().map(|w| no_drop_words(*w, cable)).collect::<Vec<_>>().join(", ");
            let mut x = row(tr!("wires.rating.volt_drop"), "\u{2014}", words.clone());
            x.tip = words;
            v.push(x);
        }
    }
    v.extend(from_supply.map(FromSupply::row));
    if let Some(l) = r.load {
        let (amps, load) = (dataset::amps_text(l.amps), tr!("devices.list.current_drawn"));
        let mut x = match RestsOn::of_loads(l.from, l.whole) {
            RestsOn::KnownLoads => {
                let mut x = row(load, tr!("power.list.at_least", value = amps), tr!("wires.rating.only_known_loads"));
                x.tip = tr!("wires.rating.known_loads_only").to_string();
                x
            }
            RestsOn::Load(circuits::load::LoadFrom::Typed) => row(load, amps, "typed"),
            _ => row(load, amps, tr!("wires.rating.from_power")),
        };
        // Its own part is not known: whose current it counts.
        if let Some(net) = &r.all_of {
            let net = if net.is_empty() { tr!("wires.rating.its_net").to_string() } else { net.clone() };
            x.note = match RestsOn::of_loads(l.from, l.whole) {
                RestsOn::KnownLoads => tr!("wires.rating.known_loads_all_of", net = net.clone()).to_string(),
                _ => tr!("wires.rating.all_of", net = net.clone()).to_string(),
            };
            x.tip = tr!("wires.rating.all_of_how", net = net).to_string();
        }
        x.edit = Some("current_drawn");
        v.push(x);
        // Contacts beside it: the most that can come its way.
        if let Some(b) = r.beside {
            let most = dataset::amps_text(b.amps);
            let most = if b.whole { tr!("wires.rating.up_to", amps = most) } else { tr!("wires.rating.or_more", amps = most) };
            let mut x = row(tr!("wires.rating.beside"), most, tr!("wires.rating.beside_note"));
            x.tip = tr!("wires.rating.beside_how").to_string();
            v.push(x);
        }
    } else if !matches!(&r.voltdrop, Err(why) if why.contains(&NoDrop::Earth)) {
        // In words: a dash would read as no current.
        let back = matches!(&r.voltdrop, Err(why) if why.contains(&NoDrop::Return));
        let note = if back { tr!("wires.rating.no_drop.return") } else { tr!("wires.rating.no_known_load") };
        let mut x = row(tr!("devices.list.current_drawn"), tr!("wires.rating.not_known"), note);
        x.tip = if back { note } else { tr!("wires.rating.current_not_known_how") }.to_string();
        x.edit = Some("current_drawn");
        v.push(x);
    }
    v
}

/// The row a cable's own voltage is typed in: what is typed, or an empty box.
fn typed_voltage(r: &Rating) -> Row {
    let mut x = row(tr!("settings.potentials.voltage"), "", r.typed_supply.0.map(|v| format!("{} V", dataset::fmt_num(v))).unwrap_or_default());
    x.tip = tr!("wires.rating.typed_supply_how").to_string();
    x.edit = Some(TYPED_VOLTAGE);
    x
}

/// The list a cable's own system is picked from; the first choice clears it.
fn typed_system(ui: &mut egui::Ui, r: &Rating, writable: bool) -> Option<RatingWrite> {
    let systems = [None, Some(SupplySystem::Ac1), Some(SupplySystem::Ac3), Some(SupplySystem::Dc)];
    let options =
        [tr!("wires.rating.from_the_potentials"), tr!("wires.rating.system_ac1"), tr!("wires.rating.system_ac3"), tr!("wires.rating.system_dc")];
    let mut chosen = systems.iter().position(|s| *s == r.typed_supply.1).unwrap_or(0);
    let picked = ecad_widgets::control::row(ui, tr!("wires.rating.system"), |ui| {
        let resp = ecad_widgets::control::Select::new(&mut chosen, &options, tr!("wires.rating.system"))
            .author_id("ecad.project.detail.rating.system")
            .read_only(!writable)
            .show(ui);
        let changed = resp.changed();
        resp.on_hover_text(tr!("wires.rating.typed_supply_how"));
        changed
    });
    let system = *systems.get(chosen).filter(|s| picked && **s != r.typed_supply.1)?;
    let mut call = RatingParams::of(r.subject);
    call.system = Some(system.map(|s| TextOrNumber::Text(s.word().to_string())));
    Some(RatingWrite::Rating(Box::new(call)))
}

/// The basis words of the segment ("Table" on cables too).
const BASIS_WORDS: [&str; 3] = ["Datasheet", "Table", "Manual"];

/// Draw the section's body. Returns the `rating` calls asked for.
pub(crate) fn show(ui: &mut egui::Ui, p: &Panel) -> Vec<RatingWrite> {
    let s = ecad_widgets::SHELL;
    let r = &p.rating;
    let cable = matches!(r.subject, RatedSubject::Cable(_));
    let id = r.subject;
    let mut out = Vec::new();
    // Basis.
    let mut basis = match r.basis {
        Basis::Datasheet => 0,
        Basis::Table => 1,
        Basis::Manual => 2,
    };
    let was = basis;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        label_w(ui, tr!("wires.rating.basis"), BASIS_LABEL_W);
        prim::Segmented::new(&mut basis, &BASIS_WORDS.map(crate::text::label))
            .read_only(!p.writable)
            .name("ecad.project.detail.rating.basis")
            .hover_text(if p.writable { "" } else { tr!("wires.rating.this_project_is_read_only_here") })
            .show(ui);
    });
    if basis != was {
        let word = [Basis::Datasheet, Basis::Table, Basis::Manual].get(basis).map_or("datasheet", |b| b.word());
        let mut call = RatingParams::of(id);
        call.basis = Some(Some(TextOrNumber::Text(word.to_string())));
        out.push(RatingWrite::Rating(Box::new(call)));
    }
    // Method (cables).
    if cable && r.basis == Basis::Table {
        let current = r.table_value.map(|t| t.2).unwrap_or("E");
        let words: Vec<String> = p.methods.iter().map(|m| format!("{m} \u{b7} {}", crate::text::label(dataset::method_words(m)))).collect();
        let options: Vec<&str> = words.iter().map(String::as_str).collect();
        let mut chosen = p.methods.iter().position(|m| *m == current).unwrap_or(usize::MAX);
        ecad_widgets::control::row(ui, tr!("wires.rating.method"), |ui| {
            if ecad_widgets::control::Select::new(&mut chosen, &options, tr!("wires.rating.method"))
                .author_id("ecad.project.detail.rating.method")
                .read_only(!p.writable)
                .show(ui)
                .changed()
                && let Some(m) = p.methods.get(chosen).filter(|m| **m != current)
            {
                let mut call = RatingParams::of(id);
                call.method = Some(Some(TextOrNumber::Text(m.to_string())));
                out.push(RatingWrite::Rating(Box::new(call)));
            }
        });
    }
    let body = rows(r);
    if body.is_empty() {
        let msg = match r.basis {
            Basis::Table if r.table.is_none() => {
                tr!("wires.rating.no_rating_table_chosen_choose_one")
            }
            _ if cable => tr!("wires.rating.no_rating_data_set_rated_in"),
            _ => tr!("wires.rating.no_rating_data_set_rated_in_2"),
        };
        ui.add(egui::Label::new(egui::RichText::new(msg).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_3))).wrap());
    }
    for x in &body {
        if let Some(call) = value_row(ui, x, id, p.writable) {
            out.push(call);
        }
    }
    // Rated at the temperature Heat works out: what that rests on, and why it is that one.
    let by_heat = factor(r, "panel").is_some_and(|f| matches!(f.from, circuits::circuit::FactorSource::Heat(_)));
    if let Some(rests) = p.heat.as_ref().filter(|_| by_heat) {
        let words = tr!("heat.wire_rated_at", rests = rests.clone());
        ui.add(egui::Label::new(egui::RichText::new(words).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_2))).wrap());
    }
    // A rule, then what it carries against its device.
    let (rr, _) = ui.allocate_exact_size(vec2(ui.available_width(), space::S), egui::Sense::hover());
    ui.painter().hline(rr.x_range(), rr.center().y, Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    let _ = value_row(ui, &carries(r), id, p.writable);
    if cable {
        out.extend(value_row(ui, &typed_voltage(r), id, p.writable));
        out.extend(typed_system(ui, r, p.writable));
    }
    for x in after(r, p.from_supply.as_ref()) {
        if let Some(call) = value_row(ui, &x, id, p.writable) {
            out.push(call);
        }
    }
    out
}

impl crate::shell::app::App {
    /// Run a write the Rating section asked for; a refusal is said on the command line.
    pub(crate) fn rating_write(&mut self, w: RatingWrite) {
        let _ = match w {
            RatingWrite::Rating(p) => self.call::<ecad_electrical::circuits::commands::Rating>(*p).map(|_| ()),
            RatingWrite::Length(w, value) => self
                .call::<ecad_electrical::properties::commands::Setprop>(ecad_electrical::properties::commands::SetpropParams::wire(
                    w, "length", value,
                ))
                .map(|_| ()),
            RatingWrite::Default(p) => self.call::<Setdefault>(*p).map(|_| ()),
        };
    }

    /// Act on a rating row's fix.
    pub(crate) fn rating_fix(&mut self, f: ecad_electrical::checks::Fix) {
        use ecad_electrical::checks::Fix;
        match f {
            Fix::ShowRating(s) => self.show_rating(s),
            Fix::UseSize(c, size) => {
                let _ = self.call::<ecad_electrical::properties::commands::Setprop>(ecad_electrical::properties::commands::SetpropParams::wire(
                    c,
                    "size",
                    Some(size.to_string()),
                ));
            }
            Fix::PickCableType(..) => self.open_standards_at(ecad_model::StyleCatalogue::Cable),
            Fix::SetBasis(s, b) => {
                let mut call = RatingParams::of(s);
                call.basis = Some(Some(TextOrNumber::Text(b.word().to_string())));
                self.rating_write(RatingWrite::Rating(Box::new(call)));
            }
            Fix::ClearProtectedBy(s) => {
                let mut call = RatingParams::of(s);
                call.protected_by = Some(None);
                self.rating_write(RatingWrite::Rating(Box::new(call)));
            }
            Fix::ChooseRatingTable => {
                self.open_settings(crate::settings::Section::Standards);
                self.settings.standards.focus_key("rating.table");
            }
            Fix::ShowRatedWires => self.show_list(crate::shell::ListsView::Wires),
            _ => {}
        }
    }

    /// Select subject `s` in Project ▸ Wires or Cables (its Rating section is open by default).
    pub(crate) fn show_rating(&mut self, s: RatedSubject) {
        self.show_list(match s {
            RatedSubject::Wire(_) => crate::shell::ListsView::Wires,
            RatedSubject::Cable(_) => crate::shell::ListsView::Cables,
        });
        if let Some(r) = &mut self.dialogs.reports {
            match s {
                RatedSubject::Wire(c) => {
                    if let Some(k) = r.wires.source.ids.iter().position(|x| *x == c) {
                        r.wires.table.go_to(&r.wires.source, &[k]);
                    }
                }
                RatedSubject::Cable(c) => {
                    if let Some(k) = r.cables.ids.iter().position(|x| *x == c) {
                        r.cables.table.go_to(&r.cables.source, &[k]);
                    }
                }
            }
        }
    }
}

/// Standards ▸ Rating tables: the licensing line, then the focused table's
/// source and rows (editable), Import CSV… and Export CSV; with no table focused, New. Standards ▸
/// Cable types and Gland types with nothing focused: New. Returns whether it drew the detail (else the shared
/// style detail is drawn).
pub(crate) fn catalogue_ui(
    t: &mut crate::shell::app::App, ui: &mut egui::Ui, writable: bool, word: ecad_model::StyleCatalogue, focus: Option<ecad_model::StyleRef>,
) -> bool {
    use ecad_electrical::styles::ratingtable;
    let s = ecad_widgets::SHELL;
    if matches!(word, ecad_model::StyleCatalogue::RatingTable | ecad_model::StyleCatalogue::HeatTransfer) {
        ui.add(
            egui::Label::new(
                egui::RichText::new(tr!("wires.rating.enter_only_values_you_are_licensed"))
                    .size(ui_type::SMALL.size)
                    .color(ecad_widgets::color(s.text_3)),
            )
            .wrap(),
        );
        ui.add_space(space::S);
    }
    let new_id = egui::Id::unique(("ecad.standards.new", word));
    let msg_id = egui::Id::unique(("ecad.standards.message", word));
    let mut msg: Option<String> = ui.data(|d| d.get_temp(msg_id));
    let Some(id) = focus else {
        let mut name: String = ui.data(|d| d.get_temp(new_id)).unwrap_or_default();
        let one = match word {
            ecad_model::StyleCatalogue::RatingTable => tr!("wires.rating.rating_table"),
            ecad_model::StyleCatalogue::HeatTransfer => tr!("wires.rating.heat_transfer_entry"),
            ecad_model::StyleCatalogue::Gland => tr!("wires.rating.gland_type"),
            _ => tr!("wires.rating.cable_type"),
        };
        ui.label(
            egui::RichText::new(tr!("wires.rating.choose_a_one_or_make_one", one = one.to_string()))
                .size(ui_type::SMALL.size)
                .color(ecad_widgets::color(s.text_2)),
        );
        ui.horizontal(|ui| {
            ecad_widgets::control::TextEntry::new(&mut name, tr!("history.panel.name"))
                .placeholder(tr!("history.panel.name"))
                .read_only(!writable)
                .width(180.0)
                .show(ui);
            let new = tr!("wires.rating.new_one", one = one.to_string());
            let button = if writable && !name.trim().is_empty() {
                prim::Button::new(&new).small()
            } else {
                prim::Button::new(&new).small().disabled(tr!("wires.rating.give_it_a_name"))
            };
            if ui.add(button).clicked() {
                let r = if word == ecad_model::StyleCatalogue::RatingTable {
                    table_write(
                        t,
                        RatingtableParams {
                            name: Some(name.trim().to_string()),
                            csv: Some(tr!("wires.rating.rows_kind_method_insulation").into()),
                            ..RatingtableParams::default()
                        },
                    )
                } else {
                    let p = ecad_electrical::styles::commands::styles::SetstyleParams {
                        catalogue: word,
                        id: None,
                        name: Some(name.trim().to_string()),
                        new: Some(true),
                        copy_of: None,
                        rename: None,
                        fields: None,
                        layer: None,
                    };
                    t.call::<ecad_electrical::styles::commands::styles::Setstyle>(p).map(|_| ()).map_err(AppError::from)
                };
                msg = r.err().map(|e| e.to_string());
                name.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(new_id, name));
        show_msg(ui, msg_id, msg);
        return true;
    };
    if word != ecad_model::StyleCatalogue::RatingTable {
        return false;
    }
    // The rows are user data of up to 256 KiB: read and parsed once per change, not per frame.
    let cache_id = egui::Id::unique(("ecad.standards.ratingtable.read", id.text()));
    let count = t.project.clone().and_then(|p| p.read(&mut t.cad.session, |p, _| p.change_count()).ok()).unwrap_or(0);
    let cached: Option<(u64, std::sync::Arc<ratingtable::Table>)> = ui.data(|d| d.get_temp(cache_id));
    let table = match cached.filter(|(n, _)| *n == count) {
        Some((_, t)) => t,
        None => {
            let read = t.project.clone().and_then(|p| p.read(&mut t.cad.session, |p, _| ratingtable::read(p.ledger.document(), &id)).ok());
            let Some(table) = read else { return true };
            let table = std::sync::Arc::new(table);
            ui.data_mut(|d| d.insert_temp(cache_id, (count, table.clone())));
            table
        }
    };
    ui.label(egui::RichText::new(&table.name).size(ui_type::BODY_EMPHASIS.size).color(ecad_widgets::color(s.text)));
    ui.label(
        egui::RichText::new(tr!(
            "wires.rating.count_source_source",
            count = tr!("wires.rating.n_row", n = table.data.rows.len() as u64),
            source = (if table.source.is_empty() { tr!("wires.rating.not_given") } else { table.source.as_str() }).to_string()
        ))
        .size(ui_type::SMALL.size)
        .color(ecad_widgets::color(s.text_2)),
    );
    if let Some(odd) = table.data.odd() {
        ui.label(egui::RichText::new(odd).size(ui_type::SMALL.size).color(ecad_widgets::color(s.warning)));
    }
    ui.add_space(space::S);
    // The rows, as CSV, editable (Apply writes them; a bad row refuses the whole text).
    let rows_id = egui::Id::unique(("ecad.standards.ratingtable.rows", id.text()));
    // Shared, not copied each frame: the text may be 256 KiB.
    type Buf = std::sync::Arc<std::sync::Mutex<String>>;
    let buf: Buf = match ui.data(|d| d.get_temp::<Buf>(rows_id)) {
        Some(b) => b,
        None => {
            let b: Buf = std::sync::Arc::new(std::sync::Mutex::new(dataset::to_csv(&table.data)));
            ui.data_mut(|d| d.insert_temp(rows_id, b.clone()));
            b
        }
    };
    if let Ok(mut g) = buf.lock() {
        ui.add_enabled_ui(writable, |ui| {
            ecad_widgets::control::TextArea::new(&mut g, &table.name).author_id("ecad.standards.ratingtable.rows").rows(12).show(ui)
        });
    }
    let path_id = egui::Id::unique(("ecad.standards.ratingtable.path", id.text()));
    let mut path: String = ui.data(|d| d.get_temp(path_id)).unwrap_or_default();
    ui.horizontal(|ui| {
        let apply = if writable {
            prim::Button::new(tr!("wires.rating.apply_rows")).small()
        } else {
            prim::Button::new(tr!("wires.rating.apply_rows")).small().disabled(tr!("wires.rating.this_project_is_read_only_here"))
        };
        if ui.add(apply).clicked() {
            let text = buf.lock().map(|g| g.clone()).unwrap_or_default();
            msg = (table_write(t, RatingtableParams { name: Some(table.name.clone()), csv: Some(text), ..RatingtableParams::default() }).err())
                .map(|e| e.to_string());
            ui.data_mut(|d| d.remove::<Buf>(rows_id));
        }
    });
    ui.horizontal(|ui| {
        crate::shell::pick::path_field(ui, &mut path, tr!("wires.rating.csv_file_path"), crate::shell::pick::CSV_FILE, Some(200.0));
        let has = !path.trim().is_empty();
        let import = if writable && has {
            prim::Button::new(tr!("wires.rating.import_csv")).small()
        } else {
            prim::Button::new(tr!("wires.rating.import_csv")).small().disabled(tr!("wires.rating.give_a_csv_file_path"))
        };
        if ui.add(import).clicked() {
            msg = (table_write(
                t,
                RatingtableParams { import: Some(path.trim().to_string()), name: Some(table.name.clone()), ..RatingtableParams::default() },
            )
            .err())
            .map(|e| e.to_string());
            ui.data_mut(|d| d.remove::<Buf>(rows_id));
        }
        let export = if has {
            prim::Button::new(tr!("wires.rating.export_csv")).small()
        } else {
            prim::Button::new(tr!("wires.rating.export_csv")).small().disabled(tr!("wires.rating.give_a_csv_file_path"))
        };
        if ui.add(export).clicked() {
            msg = (table_write(
                t,
                RatingtableParams { export: Some(path.trim().to_string()), name: Some(table.name.clone()), ..RatingtableParams::default() },
            )
            .err())
            .map(|e| e.to_string());
        }
    });
    ui.data_mut(|d| d.insert_temp(path_id, path));
    show_msg(ui, msg_id, msg);
    true
}

/// Run `ratingtable`; a refusal comes back in words.
fn table_write(t: &mut crate::shell::app::App, p: RatingtableParams) -> Result<(), AppError> {
    t.call::<ecad_electrical::circuits::commands::Ratingtable>(p).map(|_| ()).map_err(AppError::from)
}

fn show_msg(ui: &mut egui::Ui, id: egui::Id, msg: Option<String>) {
    match msg {
        Some(m) => {
            ui.add(egui::Label::new(egui::RichText::new(&m).size(ui_type::SMALL.size).color(ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
            ui.data_mut(|d| d.insert_temp(id, m));
        }
        None => ui.data_mut(|d| d.remove::<String>(id)),
    }
}

const LABEL_W: f32 = 96.0;
const VALUE_W: f32 = 84.0;

/// The Basis row's label is narrower, so the three-word segment fits the panel.
const BASIS_LABEL_W: f32 = 64.0;

fn label_w(ui: &mut egui::Ui, text: &str, w: f32) {
    let s = ecad_widgets::SHELL;
    let (rect, _) = ui.allocate_exact_size(vec2(w, ecad_widgets::tokens::size::CONTROL), egui::Sense::hover());
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL),
        ecad_widgets::color(s.text_2),
    );
}

fn tone_colour(t: Tone) -> ecad_model::palette::Color {
    let s = ecad_widgets::SHELL;
    match t {
        Tone::Ok => s.ok,
        Tone::Error => s.error,
        Tone::Warning => s.warning,
        _ => s.text_3,
    }
}

/// One value row; an editable row's note is an input (Enter applies). Returns a `rating` call.
fn value_row(ui: &mut egui::Ui, x: &Row, id: RatedSubject, writable: bool) -> Option<RatingWrite> {
    let s = ecad_widgets::SHELL;
    let h = ecad_widgets::tokens::size::CONTROL;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::hover());
    let body = ecad_widgets::fonts::font(ui.ctx(), if x.strong { ui_type::BODY_EMPHASIS } else { ui_type::BODY });
    let p = ui.painter();
    let label_ink = ecad_widgets::color(if x.strong { s.text } else { s.text_2 });
    let label_style = if x.strong { ui_type::BODY_EMPHASIS } else { ui_type::SMALL };
    // A longer word in another language wraps onto a second line, and a single word wider than the column is set smaller
    // (never past the value that follows it).
    let room = LABEL_W - space::S;
    let one = |style: ui_type::TypeStyle| p.layout_no_wrap(x.label.to_string(), ecad_widgets::fonts::font(ui.ctx(), style), label_ink).size().x;
    let widest = x
        .label
        .split_whitespace()
        .map(|w| p.layout_no_wrap(w.to_string(), ecad_widgets::fonts::font(ui.ctx(), label_style), label_ink).size().x)
        .fold(0.0, f32::max);
    let style = if widest > room { ui_type::TypeStyle { size: (label_style.size * room / widest).max(8.0), ..label_style } } else { label_style };
    let g = if one(style) <= room {
        p.layout_no_wrap(x.label.to_string(), ecad_widgets::fonts::font(ui.ctx(), style), label_ink)
    } else {
        p.layout(x.label.to_string(), ecad_widgets::fonts::font(ui.ctx(), style), label_ink, room)
    };
    p.galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, label_ink);
    p.text(pos2(rect.left() + LABEL_W, rect.center().y), egui::Align2::LEFT_CENTER, &x.value, body, ecad_widgets::color(s.text));
    let note_x = rect.left() + LABEL_W + VALUE_W;
    let name = format!("{SECTION}.{}", x.label.to_ascii_lowercase().replace(' ', "_"));
    let info = format!("{}: {} {}", x.label, x.value, x.note);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &info));
    ecad_widgets::prim::author_id(&resp, &name);
    let mut call = None;
    match x.edit.filter(|_| writable) {
        Some(key) => {
            // An editable value: the shared entry box.
            let note_rect = egui::Rect::from_min_max(pos2(note_x, rect.top()), rect.max);
            let buf_id = egui::Id::unique(("ecad.rating.edit", id, key));
            let mut text = ui.data(|d| d.get_temp::<String>(buf_id)).unwrap_or_else(|| x.note.clone());
            let edit_name = format!("{SECTION}.{key}");
            let edit = ui
                .scope_builder(egui::UiBuilder::new().max_rect(note_rect), |ui| {
                    ecad_widgets::control::TextEntry::new(&mut text, x.label)
                        .author_id(&edit_name)
                        .id(buf_id.with("entry"))
                        .width(note_rect.width())
                        .show(ui)
                })
                .inner;
            if edit.changed() {
                ui.data_mut(|d| d.insert_temp(buf_id, text.clone()));
            }
            if edit.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) && text.trim() != x.note.trim() {
                    let t = text.trim();
                    let clear = t.is_empty() || t == "\u{2014}" || t == "not set";
                    let v = value_of(t, clear);
                    let ambient = ecad_electrical::devices::ratings::parse::ambient(t);
                    let panel = |value: Option<TextOrNumber>, reset: Option<bool>| SetdefaultParams {
                        key: "rating.panel_temperature".into(),
                        level: Some(Said(Level::Project)),
                        value,
                        reset,
                        ..SetdefaultParams::default()
                    };
                    call = match (key, &x.loc) {
                        (RUN_LENGTH, _) => match id {
                            RatedSubject::Wire(w) => Some(RatingWrite::Length(w, (!clear).then(|| t.to_string()))),
                            RatedSubject::Cable(_) => None,
                        },
                        (TYPED_VOLTAGE, _) => {
                            let mut c = RatingParams::of(id);
                            c.set("voltage", v).then_some(RatingWrite::Rating(Box::new(c)))
                        }
                        // A typed °C goes to the location, or to the project when the wire has none.
                        ("panel", Some(loc)) => {
                            let n = ambient.and_then(serde_json::Number::from_f64).map(TextOrNumber::Number);
                            Some(RatingWrite::Rating(Box::new(RatingParams::temperature(loc, n.or(v)))))
                        }
                        ("panel", None) if clear => Some(RatingWrite::Default(Box::new(panel(None, Some(true))))),
                        ("panel", None) => {
                            Some(RatingWrite::Default(Box::new(panel(ambient.map(|n| TextOrNumber::Text(n.to_string())).or(v), None))))
                        }
                        _ => {
                            let mut c = RatingParams::of(id);
                            c.set(key, v).then_some(RatingWrite::Rating(Box::new(c)))
                        }
                    };
                }
                ui.data_mut(|d| d.remove::<String>(buf_id));
            }
            if !x.tip.is_empty() {
                edit.on_hover_text(&x.tip);
            }
        }
        None => {
            let colour = ecad_widgets::color(x.tone.map_or(s.text_3, tone_colour));
            let g = ecad_widgets::table::cells::fitted(ui, &x.note, ui_type::SMALL, colour, (rect.right() - note_x).max(0.0));
            ui.painter().galley(pos2(note_x, rect.center().y - g.size().y / 2.0), g, colour);
            if !x.tip.is_empty() {
                resp.on_hover_text(&x.tip);
            }
        }
    }
    call
}

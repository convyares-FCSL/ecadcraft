//! Wiring ▸ Potentials: the project's potentials as one table. Each cell writes at once, one undo step each: a
//! name by `renamepotential` (the table row, its wires and the wire type that names it, in one transaction),
//! every other cell by `wiresettings` with the whole table. The ribbon's **Add potential** adds a row
//! at once, its name ready to type; its **Remove** drops the selected one. A refusal shows under its cell. Kind is picked from
//! its words. Over the table is the project's incoming supply, picked from the usual ones or typed (`setdefault`): the
//! rows that follow it change with it, in one undo step. **Supply from** says which do, and is where one is put back to
//! following; a supply typed in a row is the row's own. A new row's name fills in the kind and the
//! voltage it says, which is told over the table; a kind left blank counts as a line, and the table says so. Properties sets
//! the same values of the row picked. **Check** cleared leaves the potential out of the checks on
//! supplies and joins. When the project cannot be changed the table is read-only and the ribbon says why.
//!
//! **Update map:** none. The copy is `wiresettings {}`'s reply, read again after each commit while the
//! table is shown.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use std::collections::BTreeMap;
use std::rc::Rc;

use ecad_electrical::circuits::power_command::SourceRow;
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::styles::commands::defaults::{Setdefault, SetdefaultParams};
use ecad_electrical::styles::wire::{CATALOGUE, LineShown};
use ecad_electrical::wires::commands::nets::{PotentialRowParam, PotentialSetting, SupplyInput, Wiresettings, WiresettingsParams};
use ecad_electrical::wires::commands::potentials::{Renamepotential, RenamepotentialParams};
use ecad_electrical::wires::incoming::IncomingSetting;
use ecad_model::PotentialId;
use ecad_model::connectivity::potential_names::said_by;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_text_macros::{en, tr};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::space;
use eframe::egui;

use super::potential_wire::{self, LABEL_FORM, LABELS, LINE_COLOUR, Offers, Panel, Pulses, TEST_PULSE, THICKNESS};
use crate::error::AppError;
use crate::shell::app::App;

pub const NAME: ColumnId = ColumnId(0);
pub const PREFIX: ColumnId = ColumnId(1);
pub const NUMBERED: ColumnId = ColumnId(2);
pub const SUPPLY: ColumnId = ColumnId(3);
pub const KIND: ColumnId = ColumnId(4);
pub const FED_BY: ColumnId = ColumnId(5);
/// The wire type and the colour its wires take.
pub const WIRE_TYPE: ColumnId = ColumnId(6);
pub const COLOUR: ColumnId = ColumnId(7);
/// How many wires are on it, read from the wire list.
pub(crate) const WIRES: ColumnId = ColumnId(9);
/// How its wires are drawn, its own or its wire type's: continuous, dashed.
pub const LINE: ColumnId = ColumnId(10);
/// Whether its supply is the incoming supply's or its own.
pub const FROM: ColumnId = ColumnId(11);
/// Whether the checks on supplies and joins count it.
pub const CHECK: ColumnId = ColumnId(12);

/// What a person says of it.
pub const DESCRIPTION: ColumnId = ColumnId(13);

/// What it carries against what its source may give, read from Power.
pub const LOAD: ColumnId = ColumnId(14);
/// Whether its name is drawn past each open end of its lines.
pub const END_NAMES: ColumnId = ColumnId(15);

/// What its supply is protected at.
pub const PROTECTED_AT: ColumnId = ColumnId(16);
/// The size its wires take, and the smallest they should have.
pub const SMALLEST_SIZE: ColumnId = ColumnId(17);

/// What the wire list says of one potential's wires.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnIt {
    /// The potential, as Checks knows it.
    pub id: Option<ecad_model::naming::id::PotentialId>,
    pub wires: usize,
    /// The sources that give it and are not themselves fed from it, as Power shows them.
    pub sources: Vec<SourceRow>,
}

impl OnIt {
    /// Its load against each source, and the worst of their checks. A source of whose loads none is known has no figure.
    fn load(&self) -> Option<(String, ecad_widgets::prim::Tone)> {
        use ecad_widgets::prim::Tone;
        let all: Vec<String> = self.sources.iter().filter(|s| !(s.at_least && s.current_drawn == 0.0)).map(crate::power::list::load_words).collect();
        let tones: Vec<Tone> = self.sources.iter().map(|s| crate::power::list::tone_of(&s.check)).collect();
        let worst = [Tone::Error, Tone::Warning].into_iter().find(|t| tones.contains(t)).unwrap_or(Tone::Neutral);
        (!all.is_empty()).then(|| (all.join(" \u{b7} "), worst))
    }
}

/// The words of a line type, as [`ecad_electrical::styles::wire::WireDraw::line_type`] gives it.
pub(crate) fn line_words(word: &str) -> &'static str {
    match word {
        "dashed" => tr!("settings.potentials.line_dashed"),
        "dashdot" => tr!("settings.potentials.line_dash_dot"),
        "continuous" => tr!("settings.potentials.line_continuous"),
        _ => "",
    }
}

/// The table's id salt, and the stable ids (author ids) tests and the control channel find controls by.
pub const TABLE: &str = "ecad.projectsettings.potentials";
pub const MERGE: &str = "ecad.projectsettings.potentials.merge";
/// The incoming supply's entry, over the table.
pub const INCOMING: &str = "ecad.projectsettings.potentials.incoming";
/// What the incoming supply is protected at, beside it.
pub const INCOMING_PROTECTED_AT: &str = "ecad.projectsettings.potentials.incoming.protected_at";
/// Takes the mark of the neutral and earth bond away.
pub const CLEAR_BOND: &str = "ecad.potentials.bond.clear";
pub const EMPTY: &str = "No potentials. Add one, or set one on a wire.";

/// The potentials table as a table source.
#[derive(Debug, Default)]
pub struct PotentialsSource {
    cols: Vec<Column>,
    pub rows: Vec<PotentialSetting>,
    /// The project's incoming supply, which rows follow it, and the usual ones to pick from.
    pub incoming: IncomingSetting,
    /// The connection point marked as the neutral and earth bond.
    bond: Option<String>,
    keys: Vec<usize>,
    /// The project can be changed here: cells are fields, else read text.
    pub writable: bool,
    /// Each row's wires, read from the wire list.
    pub on_it: Vec<OnIt>,
    /// The wire types and colours there are to pick from.
    pub(crate) offers: Rc<Offers>,
    /// How each row's lines are drawn.
    pub(crate) lines: Vec<LineShown>,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for PotentialsSource {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.on_it.get(key).and_then(|o| o.id).map(About::Potential).into_iter().collect()
    }
}

/// Each kind with its name (an English key), in the order they are offered.
const KINDS: [(PotentialKind, &str); 11] = [
    (PotentialKind::Phase, en!("settings.potentials.phase")),
    (PotentialKind::Neutral, en!("printed.neutral")),
    (PotentialKind::DcPlus, en!("settings.potentials.dc_plus")),
    (PotentialKind::DcMinus, en!("settings.potentials.dc_minus")),
    (PotentialKind::Dc0V, en!("settings.potentials.dc_0v")),
    (PotentialKind::Earth, en!("settings.potentials.earth")),
    (PotentialKind::Pen, en!("settings.potentials.pen")),
    (PotentialKind::Control, en!("inspector.rating.control")),
    (PotentialKind::Signal, en!("plc.detail.signal")),
    (PotentialKind::Safety, en!("plc.list.safety")),
    (PotentialKind::Custom, en!("settings.potentials.custom")),
];

/// Kind's choices, the empty one for none.
const KIND_NAMES: &[&str] =
    &["", KINDS[0].1, KINDS[1].1, KINDS[2].1, KINDS[3].1, KINDS[4].1, KINDS[5].1, KINDS[6].1, KINDS[7].1, KINDS[8].1, KINDS[9].1, KINDS[10].1];

/// Kind as Properties picks it: what is written, and its name.
const KIND_CHOICES: &[(&str, &str)] = &{
    let mut all = [("", KIND_BLANK); KINDS.len() + 1];
    let mut n = 0;
    while n < KINDS.len() {
        all[n + 1] = (KINDS[n].1, KINDS[n].1);
        n += 1;
    }
    all
};

/// The stable word of each value Properties sets, after its field's id.
const FIELD_KEYS: &[(ColumnId, &str)] = &[
    (NAME, "name"),
    (DESCRIPTION, "description"),
    (KIND, "kind"),
    (SUPPLY, "supply"),
    (FROM, "supply_from"),
    (PROTECTED_AT, "protected_at"),
    (FED_BY, "fed_by"),
    (PREFIX, "prefix"),
    (NUMBERED, "numbered"),
    (CHECK, "check"),
    (END_NAMES, "name_at_ends"),
];

const YES_NO: &[(&str, &str)] = &[("yes", en!("widgets.table.yes")), ("no", en!("widgets.table.no"))];

/// What Kind says when none is typed.
pub const KIND_BLANK: &str = en!("settings.potentials.kind_not_set");

/// Supply from's words: none, the incoming supply, its own.
const FROMS: &[&str] = &["", FOLLOWS, OWN];
const FOLLOWS: &str = en!("settings.potentials.incoming_supply");
const OWN: &str = en!("settings.potentials.own");
const FROM_CHOICES: &[(&str, &str)] = &[("", crate::reports::report::DASH), (FOLLOWS, FOLLOWS), (OWN, OWN)];

/// A kind's name (an English key).
pub fn kind_name(k: PotentialKind) -> &'static str {
    KINDS.iter().find(|(x, _)| *x == k).map_or("", |(_, name)| name)
}

/// What Kind shows of a row.
fn kind_shown(r: &PotentialSetting) -> String {
    r.kind.map_or(KIND_BLANK, kind_name).into()
}

/// Where a row's supply comes from: one of [`FROMS`], none for a row with no supply that does not follow.
fn voltage_from(r: &PotentialSetting) -> &'static str {
    match (r.follows_incoming, r.supply) {
        (true, _) => FOLLOWS,
        (false, Some(_)) => OWN,
        (false, None) => "",
    }
}

fn said(r: &PotentialSetting) -> String {
    r.description.as_ref().map(ToString::to_string).unwrap_or_default()
}

/// `32 A`; empty when it is not typed.
fn amps_text(a: Option<ecad_model::geometry::units::Amps>) -> String {
    a.map(|a| ecad_electrical::devices::ratings::dataset::amps_text(a.0)).unwrap_or_default()
}

/// `0.75 mm²`, `18 AWG`: its smallest size; empty for none.
pub(crate) fn size_text(r: &PotentialSetting) -> String {
    r.smallest_size.map(|s| s.shown()).unwrap_or_default()
}

fn yes_no(yes: bool) -> &'static str {
    if yes { tr!("widgets.table.yes") } else { tr!("widgets.table.no") }
}

impl TableSource for PotentialsSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(k) else { return Cell::Empty };
        // What the wire list says of its wires is read, whoever may write.
        let on = self.on_it.get(k);
        let dash = || Cell::Read { text: crate::reports::report::DASH.into(), go: false };
        match col {
            crate::checks::column::CHECKS => return self.checks_cell(k),
            WIRES => return Cell::Number(on.map_or(0.0, |o| o.wires as f64), ""),
            LOAD => {
                return match on.and_then(OnIt::load) {
                    Some((text, ecad_widgets::prim::Tone::Neutral)) => Cell::Read { text, go: false },
                    Some((text, tone)) => Cell::Badge(text, tone),
                    None => dash(),
                };
            }
            // An earth is at 0 V: it follows nothing.
            // Only a supply of its own has its own; one that follows the incoming supply shows that one's.
            PROTECTED_AT if !r.follows_incoming && r.supply.is_none() => return Cell::NotApplicable,
            PROTECTED_AT if r.follows_incoming => {
                let text = amps_text(self.incoming.protected_at);
                return if text.is_empty() { dash() } else { Cell::Read { text, go: false } };
            }
            FROM if r.supply.is_none() && r.kind == Some(PotentialKind::Earth) => return Cell::NotApplicable,
            _ => {}
        }
        let line = || self.lines.get(k).map(|l| self.offers.pattern(r, l)).unwrap_or_default();
        if col == COLOUR && r.colour.is_some() {
            let text = self.offers.colour(r);
            let bars = crate::wires::colour::swatch(&text);
            return Cell::Colour(bars.into_iter().flat_map(|c| c.list()).collect(), text);
        }
        if !self.writable {
            let text = match col {
                WIRE_TYPE if r.wire_type.is_none() => return dash(),
                COLOUR => return dash(),
                WIRE_TYPE => self.offers.type_name(r),
                LINE => line(),
                NAME => r.name.to_string(),
                PREFIX => r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
                NUMBERED => yes_no(r.numbered).to_string(),
                CHECK => yes_no(r.checked).to_string(),
                END_NAMES => yes_no(r.name_at_ends).to_string(),
                FROM if voltage_from(r).is_empty() => return dash(),
                FROM => crate::text::label(voltage_from(r)).to_string(),
                SUPPLY => r.supply.map(|s| s.to_string()).unwrap_or_default(),
                KIND => crate::text::label(&kind_shown(r)).to_string(),
                FED_BY => r.fed_by.clone().unwrap_or_default(),
                PROTECTED_AT => amps_text(r.protected_at),
                SMALLEST_SIZE => size_text(r),
                DESCRIPTION => said(r),
                _ => return Cell::Empty,
            };
            return Cell::Read { text, go: false };
        }
        match col {
            crate::checks::column::CHECKS => self.checks_cell(k),
            NAME => Cell::Input(r.name.to_string()),
            WIRE_TYPE => Cell::Input(self.offers.type_name(r)),
            COLOUR => Cell::Input(String::new()),
            LINE => Cell::Input(line()),
            PREFIX => Cell::Input(r.prefix.as_ref().map(ToString::to_string).unwrap_or_default()),
            NUMBERED => Cell::Toggle(r.numbered),
            CHECK => Cell::Check(r.checked),
            END_NAMES => Cell::Toggle(r.name_at_ends),
            FROM => Cell::Input(voltage_from(r).into()),
            SUPPLY => Cell::Input(r.supply.map(|s| s.to_string()).unwrap_or_default()),
            KIND => Cell::Input(kind_shown(r)),
            FED_BY => Cell::Input(r.fed_by.clone().unwrap_or_default()),
            PROTECTED_AT => Cell::Input(amps_text(r.protected_at)),
            SMALLEST_SIZE => Cell::Input(size_text(r)),
            DESCRIPTION => Cell::Input(said(r)),
            _ => Cell::Empty,
        }
    }
    fn is_picked_here(&self, _: usize, _: ColumnId) -> bool {
        self.writable
    }
    fn picks(&self, k: usize, col: ColumnId) -> ecad_widgets::pick::PickList {
        self.rows.get(k).map(|r| self.offers.picks(r, col)).unwrap_or_default()
    }
}

/// The table's state and its copy.
#[derive(Debug)]
pub struct Potentials {
    pub source: PotentialsSource,
    pub table: Table<usize>,
    /// The incoming supply being typed.
    typing: Option<String>,
    /// What it is protected at being typed.
    typing_amps: Option<String>,
    /// A refused incoming supply, or what it is protected at, shown under them.
    pub incoming_refusal: Option<String>,
    /// The row just added, by the name it was given, until its own is typed or it is left as it is.
    fresh: Option<String>,
    /// The new row's name is to be typed once it is read.
    to_name: bool,
    /// The potential that was just named, while what its name filled in is told.
    named: Option<String>,
    /// A refused add or remove, shown above the table.
    pub refusal: Option<String>,
    /// A rename refused because the new name is a potential already: from, to.
    pub merge: Option<(String, String)>,
    /// The potential to pick once the rows are read.
    pub(crate) pending: Option<String>,
    /// What feeds the one that is picked then is to be typed.
    pub(crate) to_fed_by: bool,
    seen: Option<u64>,
    /// The pulses of the safety potential picked, with the project's change count they were read at.
    pulses: Option<((u64, PotentialId), Pulses)>,
    /// The project, its lists and its Power figures as [`PotentialsSource::on_it`] was read from them.
    read_from: Option<(u64, Option<u64>, u64)>,
    /// Add and Remove, asked for by the ribbon.
    pub(crate) ask_add: bool,
    pub(crate) ask_remove: bool,
    /// The workspace panel's head.
    pub(crate) stack: crate::workspace::panels::Stack,
}

impl Default for Potentials {
    fn default() -> Self {
        let mut table = Table::new(TABLE, "potentials");
        table.toolbar = false;
        table.empty = EMPTY;
        let cols = columns();
        Self {
            source: PotentialsSource { cols, ..PotentialsSource::default() },
            table,
            typing: None,
            typing_amps: None,
            incoming_refusal: None,
            fresh: None,
            to_name: false,
            named: None,
            refusal: None,
            merge: None,
            pending: None,
            to_fed_by: false,
            seen: None,
            pulses: None,
            read_from: None,
            ask_add: false,
            ask_remove: false,
            stack: crate::workspace::panels::Stack::new(1),
        }
    }
}

/// The columns, their titles in English (the table shows them in the language shown).
fn columns() -> Vec<Column> {
    vec![
        Column::set(NAME.0, en!("wires.detail.potential"), Width::Initial(110.0)).holds(Holds::Item),
        Column::set(DESCRIPTION.0, en!("cables.editor.description"), Width::Initial(130.0)).holds(Holds::Description),
        Column::choice(KIND.0, en!("settings.text_styles.kind"), Width::Initial(110.0), KIND_NAMES),
        Column::set(SUPPLY.0, en!("settings.potentials.supply"), Width::Initial(150.0)).retyped(),
        Column::choice(FROM.0, en!("settings.potentials.supply_from"), Width::Initial(120.0), FROMS).words(FROMS),
        Column::set(PROTECTED_AT.0, en!("settings.potentials.protected_at"), Width::Initial(90.0)).retyped(),
        Column::read(CHECK.0, en!("settings.checks.check"), Width::Initial(60.0)),
        Column::read(LOAD.0, en!("devices.list.current_drawn"), Width::Initial(140.0)),
        Column::pick(WIRE_TYPE.0, en!("settings.potentials.wire_type"), Width::Initial(120.0)).words(&[en!("printed.panel_wire")]),
        Column::pick(COLOUR.0, en!("cables.list.colour"), Width::Initial(110.0)),
        Column::set(SMALLEST_SIZE.0, en!("settings.potentials.smallest_size"), Width::Initial(100.0)).retyped(),
        Column::pick(LINE.0, en!("settings.potentials.line_drawn"), Width::Initial(205.0)),
        Column::read(END_NAMES.0, en!("settings.potentials.name_at_open_ends"), Width::Initial(130.0)),
        Column::set(FED_BY.0, en!("settings.potentials.fed_by"), Width::Initial(120.0)),
        Column::read(WIRES.0, en!("devices.renumber_dialog.wires"), Width::Initial(70.0)),
        Column::set(PREFIX.0, en!("devices.renumber_dialog.prefix"), Width::Initial(80.0)),
        Column::read(NUMBERED.0, en!("settings.potentials.numbered"), Width::Initial(90.0)),
        crate::checks::column::column(),
    ]
}

/// A row as `wiresettings` takes it: one that follows the incoming supply says so and names no supply.
fn param(r: &PotentialSetting) -> PotentialRowParam {
    PotentialRowParam {
        name: r.name.to_string(),
        prefix: r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
        numbered: Some(r.numbered),
        supply: r.supply.filter(|_| !r.follows_incoming).map(SupplyInput::Fields),
        follows_incoming: r.follows_incoming.then_some(true),
        checked: (!r.checked).then_some(false),
        name_at_ends: r.name_at_ends.then_some(true),
        kind: r.kind,
        fed_by: r.fed_by.clone(),
        protected_at: r.protected_at.map(|a| TextOrNumber::Text(amps_text(Some(a)))),
        wire_type: r.wire_type.clone(),
        colour: r.colour.as_ref().map(ToString::to_string),
        smallest_size: r.smallest_size.map(|x| TextOrNumber::Text(x.to_string())),
        look: r.look.clone(),
        test_pulse: r.test_pulse.clone(),
        description: r.description.as_ref().map(ToString::to_string),
    }
}

/// What the table asks the app to run, and where a refusal goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// A `wiresettings` or `renamepotential` line from cell (`key`, `col`).
    Cell(usize, ColumnId, String),
    /// The `setdefault` line of the incoming supply: a refusal shows under it.
    Incoming(String),
    /// Add or Remove, or Merge: a refusal shows above the table.
    Table(String),
}

impl Potentials {
    /// The row picked.
    fn picked(&self) -> Option<usize> {
        self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())
    }

    /// The `wiresettings` line of the table with `edit` applied to its rows.
    fn table_line(&self, edit: impl FnOnce(&mut Vec<PotentialRowParam>) -> Result<(), AppError>) -> Result<String, AppError> {
        let mut rows: Vec<PotentialRowParam> = self.source.rows.iter().map(param).collect();
        edit(&mut rows)?;
        let p = WiresettingsParams { potentials: Some(rows), ..WiresettingsParams::default() };
        ecad_engine::commands::line::<Wiresettings>(&p).map_err(AppError::from)
    }

    /// The line a committed cell runs.
    pub(crate) fn commit(&self, k: usize, col: ColumnId, value: String) -> Result<String, AppError> {
        let Some(r) = self.source.rows.get(k) else { return Err(AppError::refused("")) };
        if col == NAME {
            let p = RenamepotentialParams { from: r.name.to_string(), to: value, merge: None };
            return ecad_engine::commands::line::<Renamepotential>(&p).map_err(AppError::from);
        }
        self.table_line(|rows| {
            let Some(row) = rows.get_mut(k) else { return Ok(()) };
            let v = value.trim();
            match col {
                PREFIX => row.prefix = v.to_string(),
                NUMBERED => row.numbered = Some(!r.numbered),
                CHECK => row.checked = r.checked.then_some(false),
                END_NAMES => row.name_at_ends = (!r.name_at_ends).then_some(true),
                // Typed is its own, the same as the incoming supply or not.
                SUPPLY => {
                    row.supply = (!v.is_empty()).then(|| SupplyInput::Text(v.to_string()));
                    row.follows_incoming = None;
                    if v.is_empty() {
                        row.protected_at = None;
                    }
                }
                PROTECTED_AT => row.protected_at = (!v.is_empty()).then(|| TextOrNumber::Text(v.to_string())),
                WIRE_TYPE | COLOUR | LINE | THICKNESS | LINE_COLOUR | LABELS | LABEL_FORM | TEST_PULSE => potential_wire::set(row, col, v)?,
                SMALLEST_SIZE => row.smallest_size = (!v.is_empty()).then(|| TextOrNumber::Text(v.to_string())),
                FROM => {
                    let own = v == OWN;
                    if own && r.supply.is_none() {
                        return Err(AppError::refused(tr!("settings.potentials.type_its_supply")));
                    }
                    // A typed supply goes only when its own cell is cleared, or for the incoming supply there is.
                    if !own && !r.follows_incoming && r.supply.is_some() {
                        if v != FOLLOWS {
                            return Err(AppError::refused(tr!("settings.potentials.clear_it_under_supply")));
                        }
                        if self.source.incoming.supply.is_none() {
                            return Err(AppError::refused(tr!("settings.potentials.choose_the_incoming_supply_first")));
                        }
                    }
                    row.supply = r.supply.filter(|_| own).map(SupplyInput::Fields);
                    row.follows_incoming = (v == FOLLOWS).then_some(true);
                    row.protected_at = row.protected_at.take().filter(|_| own);
                }
                KIND if v.is_empty() || v == KIND_BLANK => (row.kind, row.test_pulse) = (None, None),
                KIND => {
                    let k = KINDS.iter().find(|(_, name)| name.eq_ignore_ascii_case(v)).map(|(k, _)| *k);
                    row.kind = Some(k.ok_or_else(|| AppError::refused(tr!("settings.potentials.pick_a_kind")))?);
                    // Only a safety potential has a test pulse.
                    row.test_pulse = row.test_pulse.take().filter(|_| row.kind == Some(PotentialKind::Safety));
                    // An earth is at 0 V: it does not follow the supply.
                    if row.kind == Some(PotentialKind::Earth) {
                        row.follows_incoming = None;
                    }
                }
                FED_BY => row.fed_by = (!v.is_empty()).then(|| v.to_string()),
                DESCRIPTION => row.description = (!v.is_empty()).then(|| v.to_string()),
                _ => {}
            }
            Ok(())
        })
    }

    /// The incoming supply: typed, or picked from the usual ones. Returns the line to run.
    fn show_incoming(&mut self, ui: &mut egui::Ui, writable: bool) -> Option<Ask> {
        const WIDE: f32 = 300.0;
        let label = tr!("settings.potentials.incoming_supply");
        let stored = self.source.incoming.supply.map(|s| s.to_string()).unwrap_or_default();
        let mut text = self.typing.clone().unwrap_or_else(|| stored.clone());
        let mut set = None;
        ui.horizontal(|ui| {
            // As high as its field, so the two are on one line.
            ui.set_min_height(ecad_widgets::tokens::size::CONTROL);
            ecad_widgets::prim::note(ui, label, ecad_widgets::prim::Tone::Neutral);
            let entry = ecad_widgets::control::TextEntry::new(&mut text, label)
                .author_id(INCOMING)
                .placeholder(tr!("settings.potentials.not_chosen"))
                .hint(if self.source.incoming.from_standard { tr!("settings.potentials.from_the_standard") } else { "" })
                .invalid(self.incoming_refusal.as_ref().map(|_| ""))
                .width(WIDE);
            if !writable {
                entry.read_only(true).show(ui);
                return;
            }
            let (r, choose) = entry.show_choice(ui, tr!("settings.potentials.usual_supplies"));
            if r.changed() {
                self.typing = Some(text.clone());
                self.incoming_refusal = None;
            }
            if r.lost_focus() {
                // Enter sets it; Esc, or a click elsewhere, leaves it as it was.
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if let Some(typed) = self.typing.take().filter(|_| enter) {
                    set = Some(typed.trim().to_string());
                }
            }
            egui::Popup::menu(&choose).style(egui::containers::menu::menu_style).show(|ui| {
                for u in &self.source.incoming.usual {
                    if ui.button(&u.supply).on_hover_text(&u.source).clicked() {
                        set = Some(u.supply.clone());
                    }
                }
                ui.separator();
                if ui.button(tr!("settings.potentials.not_chosen")).clicked() {
                    set = Some(String::new());
                }
            });
        });
        let set = set.filter(|v| *v != stored)?;
        self.typing = None;
        self.set_incoming(&ecad_electrical::defaults::wires::INCOMING_SUPPLY, set)
    }

    /// What the incoming supply is protected at, typed. Returns the line to run.
    fn show_protected_at(&mut self, ui: &mut egui::Ui, writable: bool) -> Option<Ask> {
        const WIDE: f32 = 90.0;
        let label = tr!("settings.potentials.protected_at");
        let stored = amps_text(self.source.incoming.protected_at);
        let mut text = self.typing_amps.clone().unwrap_or_else(|| stored.clone());
        ecad_widgets::prim::note(ui, label, ecad_widgets::prim::Tone::Neutral);
        let entry = ecad_widgets::control::TextEntry::new(&mut text, tr!("settings.potentials.incoming_protected_at"))
            .author_id(INCOMING_PROTECTED_AT)
            .hint(if self.source.incoming.protected_at_from_standard { tr!("settings.potentials.from_the_standard") } else { "" })
            .width(WIDE)
            .read_only(!writable);
        let r = entry.show(ui).on_hover_text(tr!("settings.potentials.protected_at_tip"));
        if r.changed() {
            self.typing_amps = Some(text);
            self.incoming_refusal = None;
        }
        if !r.lost_focus() {
            return None;
        }
        // Enter sets it; Esc, or a click elsewhere, leaves it as it was.
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let set = self.typing_amps.take().filter(|_| enter).map(|t| t.trim().to_string()).filter(|t| *t != stored)?;
        self.set_incoming(&ecad_electrical::defaults::wires::INCOMING_PROTECTED_AT, set)
    }

    /// Where neutral and earth are joined on purpose, marked from its row in Checks, and **Clear**. Returns the line to run.
    fn show_bond(&mut self, ui: &mut egui::Ui, writable: bool) -> Option<Ask> {
        let mut clear = false;
        ui.horizontal(|ui| {
            ui.set_min_height(ecad_widgets::tokens::size::CONTROL);
            ecad_widgets::prim::note(ui, tr!("settings.potentials.neutral_and_earth_bond"), ecad_widgets::prim::Tone::Neutral);
            let Some(at) = &self.source.bond else {
                ecad_widgets::prim::note(ui, tr!("settings.potentials.no_bond_marked"), ecad_widgets::prim::Tone::Neutral);
                return;
            };
            ui.label(at);
            if writable {
                let r = ui.add(ecad_widgets::prim::Button::new(tr!("pages.project_panel.clear")).small());
                ecad_widgets::prim::author_id(&r, CLEAR_BOND);
                clear = r.clicked();
            }
        });
        let p = WiresettingsParams { neutral_earth_bond: Some(String::new()), ..WiresettingsParams::default() };
        ecad_engine::commands::line::<Wiresettings>(&p).ok().filter(|_| clear).map(Ask::Table)
    }

    /// The line that sets `entry` of the incoming supply to `set`, empty for not known.
    fn set_incoming(&mut self, entry: &ecad_model::registry::Entry, set: String) -> Option<Ask> {
        let value = if set.is_empty() { ecad_electrical::wires::incoming::NONE.to_string() } else { set };
        let key = entry.key.to_string();
        let p = SetdefaultParams { key, value: Some(TextOrNumber::Text(value)), ..SetdefaultParams::default() };
        match ecad_engine::commands::line::<Setdefault>(&p) {
            Ok(l) => Some(Ask::Incoming(l)),
            Err(e) => {
                self.incoming_refusal = Some(e.to_string());
                None
            }
        }
    }

    /// The line that adds a row, with a name no other has and nothing else said of it. Its name is typed next.
    fn add_row(&mut self) -> Option<Ask> {
        let base = tr!("settings.potentials.new_name");
        let is_free = |name: &String| !self.source.rows.iter().any(|r| r.name.as_str().eq_ignore_ascii_case(name));
        let name = std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base} {n}"))).find(is_free)?;
        (self.refusal, self.merge, self.named) = (None, None, None);
        let row = PotentialRowParam { name: name.clone(), numbered: Some(true), ..PotentialRowParam::default() };
        match self.table_line(|rows| {
            rows.push(row);
            Ok(())
        }) {
            Ok(line) => {
                (self.fresh, self.pending, self.to_name) = (Some(name.clone()), Some(name), true);
                Some(Ask::Table(line))
            }
            Err(e) => {
                self.refusal = Some(e.to_string());
                None
            }
        }
    }

    /// The row that was to be added is not there.
    fn not_added(&mut self) {
        (self.fresh, self.pending, self.to_name) = (None, None, false);
    }

    /// Whether row `k` is the one just added, with nothing said of it yet.
    fn is_fresh(&self, k: usize) -> bool {
        let row = self.source.rows.get(k).filter(|r| self.fresh.as_deref() == Some(r.name.as_str()));
        row.is_some_and(|r| r.kind.is_none() && r.supply.is_none() && r.fed_by.is_none())
    }

    /// The line that names the new row `k`, and fills in what the name says: its kind, its supply and the prefix of its numbers.
    fn name_row(&self, k: usize, name: &str) -> Result<String, AppError> {
        if self.source.rows.iter().enumerate().any(|(i, r)| i != k && r.name.as_str().eq_ignore_ascii_case(name)) {
            return Err(AppError::refused(tr!("settings.potentials.name_is_already_a_potential", name = name.to_string())));
        }
        let said = said_by(&self.source.offers.known, name);
        self.table_line(|rows| {
            if let Some(row) = rows.get_mut(k) {
                row.name = name.to_string();
                row.kind = said.kind;
                row.supply = said.supply.map(SupplyInput::Fields);
                row.follows_incoming = (said.kind == Some(PotentialKind::Pen)).then_some(true);
                row.prefix = format!("{name}-");
            }
            Ok(())
        })
    }

    /// What the name of the potential just named filled in, while that is the row picked and what it says stands.
    fn filled_in(&self, picked: Option<usize>) -> Option<String> {
        let row = picked.and_then(|k| self.source.rows.get(k)).filter(|r| self.named.as_deref() == Some(r.name.as_str()))?;
        let name = row.name.to_string();
        let Some(kind) = said_by(&self.source.offers.known, &name).kind else {
            return row.kind.is_none().then(|| tr!("settings.potentials.name_says_nothing", name = name));
        };
        let supply = row.supply.filter(|_| !row.follows_incoming).map(|s| s.to_string());
        let what: Vec<String> = std::iter::once(crate::text::label(kind_name(kind)).to_string()).chain(supply).collect();
        (row.kind == Some(kind)).then(|| tr!("settings.potentials.filled_in", name = name, what = what.join(", ")))
    }

    /// The table: the merge question, what a new name filled in, the rows. Returns the lines to run.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Ask> {
        let mut out = Vec::new();
        ui.horizontal(|ui| {
            out.extend(self.show_incoming(ui, writable));
            out.extend(self.show_protected_at(ui, writable));
        });
        out.extend(self.show_bond(ui, writable));
        if let Some(e) = &self.incoming_refusal {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.potentials.incoming", e);
            ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
        }
        self.table.empty = crate::text::label(EMPTY);
        if self.source.writable != writable {
            self.source.writable = writable;
            self.table.update(&self.source, Changed::All);
        }
        let selected = self.picked();
        // Add and Remove are the ribbon's.
        let (add, remove) = (std::mem::take(&mut self.ask_add) && writable, std::mem::take(&mut self.ask_remove) && writable);
        if add {
            out.extend(self.add_row());
        }
        if let Some(k) = selected.filter(|_| remove) {
            self.table.selection.set([]);
            match self.table_line(|rows| {
                if k < rows.len() {
                    rows.remove(k);
                }
                Ok(())
            }) {
                Ok(line) => out.push(Ask::Table(line)),
                Err(e) => self.refusal = Some(e.to_string()),
            }
        }
        if let Some((from, to)) = self.merge.clone() {
            ui.horizontal(|ui| {
                let q = tr!("settings.potentials.to_is_a_potential_already_merge", to = to.clone(), from = from.clone());
                let q = format!("{q} {}", tr!("settings.potentials.merge_joins_arrows"));
                ecad_widgets::prim::note(ui, &q, ecad_widgets::prim::Tone::Warning);
                let r = ui.add(ecad_widgets::prim::Button::new(tr!("agent.busy.merge")).small());
                ecad_widgets::prim::author_id(&r, MERGE);
                if r.clicked() {
                    let p = RenamepotentialParams { from: from.clone(), to: to.clone(), merge: Some(true) };
                    if let Ok(l) = ecad_engine::commands::line::<Renamepotential>(&p) {
                        out.push(Ask::Table(l));
                    }
                    self.merge = None;
                }
                if ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked() {
                    self.merge = None;
                }
            });
        }
        if let Some(e) = &self.refusal {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.potentials", e);
            ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
        }
        if let Some(told) = self.filled_in(selected) {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.potentials.named", &told);
            ecad_widgets::prim::note(ui, &told, ecad_widgets::prim::Tone::Neutral);
        }
        ui.add_space(space::XS);
        if self.pending.is_none()
            && let Some(k) = selected
            && std::mem::take(&mut self.to_name)
        {
            self.table.start_edit(&self.source, k, NAME);
        }
        if std::mem::take(&mut self.to_fed_by)
            && let Some(k) = selected
        {
            self.table.start_edit(&self.source, k, FED_BY);
        }
        // The table takes the panel's room, and at least its rows'.
        let rows_h = (self.source.rows.len().max(1) as f32 + 2.0) * ecad_widgets::tokens::size::ROW_TABLE;
        let h = ui.available_height().max(rows_h);
        let events = ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| self.table.show(ui, &self.source)).inner;
        for e in events {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::Commit { key, col: NAME, value } if writable && self.is_fresh(key) => match self.name_row(key, value.trim()) {
                    Ok(line) => {
                        (self.fresh, self.named) = (None, Some(value.trim().to_string()));
                        out.push(Ask::Cell(key, NAME, line));
                    }
                    Err(e) => self.table.refuse(key, NAME, e.to_string()),
                },
                TableEvent::Commit { key, col, value } if writable => match self.commit(key, col, value.clone()) {
                    Ok(line) => {
                        if col == NAME {
                            let to = value.trim().to_string();
                            if self.source.rows.iter().enumerate().any(|(i, r)| i != key && r.name.as_str().eq_ignore_ascii_case(&to)) {
                                let from = self.source.rows.get(key).map(|r| r.name.to_string()).unwrap_or_default();
                                self.merge = Some((from, to));
                                continue;
                            }
                        }
                        out.push(Ask::Cell(key, col, line));
                    }
                    Err(e) => self.table.refuse(key, col, e.to_string()),
                },
                TableEvent::Button { key, col: col @ (NUMBERED | CHECK | END_NAMES), .. } if writable => {
                    if let Ok(line) = self.commit(key, col, String::new()) {
                        out.push(Ask::Cell(key, col, line));
                    }
                }
                _ => {}
            }
        }
        // Left as it is, it is a potential like another: a name typed later only names it.
        if self.pending.is_none() && !self.to_name && self.table.edit.is_none() && self.table.refusal.is_none() {
            self.fresh = None;
        }
        out
    }

    /// Bring the copy up to date (after each commit) from `wiresettings {}`.
    pub fn refresh(&mut self, count: u64, rows: impl FnOnce() -> Option<Vec<PotentialSetting>>) {
        self.read(count, rows);
        let wanted = self.pending.take();
        if let Some(k) = wanted.and_then(|name| self.source.rows.iter().position(|r| r.name.as_str().eq_ignore_ascii_case(&name))) {
            self.table.go_to(&self.source, &[k]);
        }
    }

    fn read(&mut self, count: u64, rows: impl FnOnce() -> Option<Vec<PotentialSetting>>) {
        if self.seen == Some(count) {
            return;
        }
        let Some(rows) = rows() else { return };
        self.seen = Some(count);
        self.source.keys = (0..rows.len()).collect();
        self.source.rows = rows;
        self.table.update(&self.source, Changed::All);
    }
}

/// What the wire list and Power say of each of `rows`: one pass over the wires and one over the sources.
fn on_potentials(doc: &ecad_model::Document, r: &crate::reports::panel::Reports, rows: &[PotentialSetting]) -> Vec<OnIt> {
    use ecad_electrical::reports::kept::WireColumn;
    use std::collections::BTreeSet;
    let wires = &r.wires.source;
    let text = |k: usize, c: WireColumn| wires.rows.text(k, c.header());
    let mut mine: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for k in wires.rows.keys.iter().copied() {
        mine.entry(text(k, WireColumn::Potential).to_string()).or_default().push(k);
    }
    // The sources that give each potential.
    let mut given: BTreeMap<&str, Vec<&crate::power::list::SourceLine>> = BTreeMap::new();
    for l in &r.power.current.lines {
        for name in r.power.budget.sources.get(&l.key).map(|b| b.potentials.as_slice()).unwrap_or_default() {
            given.entry(name.as_str()).or_default().push(l);
        }
    }
    let of = |p: &PotentialSetting| {
        let mine = mine.get(p.name.as_str()).map(Vec::as_slice).unwrap_or_default();
        let sources = given.get(p.name.as_str()).map(Vec::as_slice).unwrap_or_default();
        // A source fed by another of the same potential is part of that one's load.
        let under: BTreeSet<_> =
            sources.iter().filter_map(|l| r.power.budget.sources.get(&l.key)).flat_map(|b| b.branches.iter().map(|x| &x.key)).collect();
        OnIt {
            id: doc.settings().wiring.potential(p.name.as_str()).map(|x| x.id),
            wires: mine.len(),
            sources: sources.iter().filter(|l| !under.contains(&l.key)).map(|l| l.row.clone()).collect(),
        }
    };
    rows.iter().map(of).collect()
}

impl App {
    /// Wiring ▸ Potentials: the same table as one panel on the backdrop, with the workspaces' panel head;
    /// Add and Remove are in the ribbon.
    pub(crate) fn potentials_view(&mut self, ui: &mut egui::Ui, main: egui::Rect) {
        use crate::workspace::panels::Stack;
        if !self.project_open() {
            return;
        }
        // The wire list is read for each potential's wires, and Power for its load.
        self.open_reports();
        if let Some(r) = self.dialogs.reports.as_mut() {
            (r.io_shown, r.wires_shown, r.cables_shown, r.power_shown) = (false, true, false, true);
        }
        crate::shell::in_rect(ui, main, "ecad.wiring.potentials", |ui| {
            let inside = Stack::inside(ui);
            let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
            Stack::frame().show(ui, |ui| {
                ui.set_width(inside);
                ui.set_min_height(room);
                let n = self.settings.potentials.source.rows.len();
                let summary = tr!("settings.potentials.n_potential", n = n as u64);
                let mut stack = self.settings.potentials.stack.clone();
                let open = stack.head(ui, 0, tr!("settings.potentials.potentials"), "", &summary);
                self.settings.potentials.stack = stack;
                if open {
                    self.potentials_table(ui);
                }
            });
        });
    }

    /// Whether Wiring ▸ Potentials is shown.
    pub fn potentials_shown(&self) -> bool {
        self.project_open()
            && self.shell.state.workspace == crate::shell::Workspace::Wiring
            && self.shell.state.tab() == crate::shell::Tab::Potentials
    }

    /// The potential picked in Wiring ▸ Potentials, as Properties shows it: a grouping, its Identity and what
    /// it holds, and its wire. Each value is set there as in the table.
    pub(crate) fn potential_detail(&self) -> Option<crate::workspace::detail::Detail> {
        use crate::workspace::detail::{Detail, Section, kind_line, nonempty, read};
        let p = &self.settings.potentials;
        let k = p.picked()?;
        let r = p.source.rows.get(k)?;
        let on = p.source.on_it.get(k).cloned().unwrap_or_default();
        let voltage = r.supply.map(|s| s.to_string()).unwrap_or_default();
        Some(Detail {
            title: r.name.to_string(),
            subtitle: kind_line(
                tr!("wires.detail.potential"),
                &[r.kind.map_or("", |k| crate::text::label(kind_name(k))), &voltage, &tr!("shell.wheel.n_wire", n = on.wires as u64)],
            ),
            about: on.id.map(ecad_electrical::checks::About::Potential).into_iter().collect(),
            group: true,
            sections: vec![
                Section {
                    title: tr!("settings.potential_wire.its_wire"),
                    potential: p.source.lines.get(k).map(|line| {
                        let pulses = p.pulses.as_ref().filter(|((_, id), _)| Some(*id) == on.id).map(|(_, pulses)| pulses.clone());
                        Panel { row: k, is: r.clone(), offers: p.source.offers.clone(), line: line.clone(), pulses: pulses.unwrap_or_default() }
                    }),
                    ..Section::default()
                },
                Section { title: tr!("cables.editor.identity"), fields: self.potential_fields(k, r, on.id), ..Section::default() },
                Section {
                    title: tr!("terminal_strips.strips.holds"),
                    hint: tr!("devices.detail.read_from_the_drawing").into(),
                    props: vec![
                        read(tr!("devices.renumber_dialog.wires"), on.wires.to_string()),
                        read(tr!("devices.list.current_drawn"), nonempty(&on.load().map(|(t, _)| t).unwrap_or_default())),
                    ],
                    ..Section::default()
                },
            ],
            ..Detail::default()
        })
    }

    /// The values of the potential of row `k`, `r`, as Properties sets them.
    fn potential_fields(&self, k: usize, r: &PotentialSetting, id: Option<PotentialId>) -> Vec<crate::workspace::detail::FieldEdit> {
        use crate::workspace::detail::{FieldEdit, FieldOn};
        let field = |label: &str, col: ColumnId, value: String| FieldEdit {
            label: label.into(),
            on: FieldOn::Potential { row: k, col, id },
            key: FIELD_KEYS.iter().find(|(c, _)| *c == col).map_or("", |(_, key)| key),
            value,
            choices: &[],
            placeholder: String::new(),
        };
        let pick = |label: &str, col: ColumnId, value: String, choices| FieldEdit { choices, ..field(label, col, value) };
        let yes = |is: bool| if is { "yes" } else { "no" }.to_string();
        let supply = r.supply.map(|s| s.to_string()).unwrap_or_default();
        // That of the incoming supply is not its own: it is shown faint.
        let (own, follows) = if r.follows_incoming { (String::new(), supply) } else { (supply, String::new()) };
        vec![
            field(tr!("history.panel.name"), NAME, r.name.to_string()),
            field(tr!("cables.editor.description"), DESCRIPTION, said(r)),
            pick(tr!("settings.text_styles.kind"), KIND, r.kind.map_or("", kind_name).into(), KIND_CHOICES),
            FieldEdit { placeholder: follows, ..field(tr!("settings.potentials.supply"), SUPPLY, own) },
            pick(tr!("settings.potentials.supply_from"), FROM, voltage_from(r).into(), FROM_CHOICES),
            field(tr!("settings.potentials.protected_at"), PROTECTED_AT, amps_text(r.protected_at)),
            field(tr!("settings.potentials.fed_by"), FED_BY, r.fed_by.clone().unwrap_or_default()),
            field(tr!("devices.renumber_dialog.prefix"), PREFIX, r.prefix.as_ref().map(ToString::to_string).unwrap_or_default()),
            pick(tr!("settings.potentials.numbered"), NUMBERED, yes(r.numbered), YES_NO),
            pick(tr!("settings.checks.check"), CHECK, yes(r.checked), YES_NO),
            pick(tr!("settings.potentials.name_at_open_ends"), END_NAMES, yes(r.name_at_ends), YES_NO),
        ]
    }

    /// The potentials table, its copy brought up to date and its asks run.
    fn potentials_table(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.project.clone() else { return };
        let Ok(count) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let mut view = std::mem::take(&mut self.settings.potentials);
        let mut incoming = None;
        view.refresh(count, || {
            let w = self.call::<Wiresettings>(WiresettingsParams::default()).ok()?;
            incoming = Some((w.incoming, w.neutral_earth_bond));
            Some(w.potentials)
        });
        if let Some((i, bond)) = incoming {
            (view.source.incoming, view.source.bond) = (i, bond);
            let read = p.read(&mut self.cad.session, |p, _| {
                let doc = p.ledger.document();
                let line = |p: &PotentialSetting| {
                    let id = p.wire_type.as_deref().and_then(ecad_model::StyleRef::parse);
                    LineShown::of(doc, id.filter(|id| ecad_model::registry::styles::exists(doc, &CATALOGUE, id)).as_ref(), &p.look)
                };
                (Rc::new(Offers::read(doc)), view.source.rows.iter().map(line).collect())
            });
            (view.source.offers, view.source.lines) = read.unwrap_or_default();
            view.table.update(&view.source, Changed::All);
        }
        // What the wire list and Power say of each potential, read again when they change.
        let from = self.dialogs.reports.as_ref().map(|r| (count, r.models_counted(), r.power.copies));
        if from.is_some() && from != view.read_from {
            view.read_from = from;
            view.source.on_it = match self.dialogs.reports.as_ref() {
                Some(r) => p.read(&mut self.cad.session, |p, _| on_potentials(p.ledger.document(), r, &view.source.rows)).unwrap_or_default(),
                None => Vec::new(),
            };
            view.source.checks.copied();
            view.table.update(&view.source, Changed::All);
        }
        let picked = view.picked().and_then(|k| view.source.rows.get(k)).filter(|r| r.kind == Some(PotentialKind::Safety));
        if let Some(name) = picked.map(|r| r.name.clone()) {
            let kept = view.pulses.take();
            view.pulses = p
                .read(&mut self.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    let of = (count, doc.settings().wiring.potential(name.as_str())?.id);
                    Some(kept.filter(|(was, _)| *was == of).unwrap_or_else(|| (of, Pulses::read(doc, of.1))))
                })
                .ok()
                .flatten();
        }
        let marks = self.panel.checks.marks(self.seen.project_serial);
        let mut follow = |doc: &ecad_model::Document| crate::checks::column::follow(&mut view.table, &mut view.source, doc, marks);
        let asked = p.read(&mut self.cad.session, |p, _| follow(p.ledger.document())).ok().flatten();
        if let Some((about, name)) = asked {
            self.show_checks_of(about, name);
        }
        let writable = self.project_writable();
        let asks = view.show(ui, writable);
        for a in asks {
            match a {
                Ask::Cell(k, col, line) => {
                    if let Some(e) = self.run_line(&line) {
                        view.table.refuse(k, col, e);
                    }
                }
                Ask::Incoming(line) => {
                    view.incoming_refusal = self.run_line(&line);
                }
                Ask::Table(line) => {
                    view.refusal = self.run_line(&line);
                    if view.refusal.is_some() {
                        view.not_added();
                    }
                }
            }
        }
        self.settings.potentials = view;
    }
}

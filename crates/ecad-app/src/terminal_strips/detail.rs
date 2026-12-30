//! Project ▸ Terminal blocks: the workspace's right panel for the selected connection point.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use ecad_electrical::symbols::StarterKey;
use ecad_electrical::terminal_strips::commands::accessories::WordsParam;
use ecad_electrical::terminal_strips::commands::edit::{PositionEdit, Stripposition, StrippositionParams};
use ecad_electrical::terminal_strips::commands::levels::{Terminalblocklabel, TerminalblocklabelParams};
use ecad_electrical::terminal_strips::strip_model::BlockRow;
use ecad_electrical::terminal_strips::terminal_blocks as tt;
use ecad_model::DeviceId;
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use super::plan::{BlockKey, PlanRow, TerminalStripPlanSource, level_word, number_line, own_label, type_line};
use crate::commands::ribbon::TerminalsRun;
use crate::shell::app::App;
use crate::workspace::detail::*;

/// The terminal types, each by its word and its English name.
static TYPES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| tt::TYPES.iter().map(|t| (t.key_word(), t.name)).collect());

/// The levels a terminal can have, as they are written.
const LEVELS: [&str; 6] = ["1", "2", "3", "4", "5", "6"];

/// What each level can be made: itself, or what a [`TerminalsRun`] makes of it.
static LEVEL_CHOICES: LazyLock<Vec<[(&'static str, &'static str); 2]>> = LazyLock::new(|| {
    let to = [
        (level_word(TerminalsRun::Demote), "terminal_strips.plan.make_it_a_level"),
        (level_word(TerminalsRun::Promote), "terminal_strips.plan.make_it_a_terminal"),
    ];
    LEVELS.iter().flat_map(|n| to.map(|to| [(*n, *n), to])).collect()
});

/// The choices of level `n`, which `run` makes something else.
fn level_choices(n: u32, run: TerminalsRun) -> &'static [(&'static str, &'static str)] {
    let is = |c: &&[(&str, &str); 2]| c[0].0.parse() == Ok(n) && c[1].0 == level_word(run);
    LEVEL_CHOICES.iter().find(is).map_or(&[], |c| c.as_slice())
}

/// The line that sets `key` of the terminals `at` of strip `strip`, on level `level`, to `value`.
pub(crate) fn line(strip: DeviceId, at: &[String], level: u32, key: &str, value: &str) -> String {
    let params = |edit| StrippositionParams { strip, edit, at: Some(WordsParam::List(at.to_vec())), to: None, level: None, ty: None };
    let of = |p: StrippositionParams| ecad_engine::commands::line::<Stripposition>(&p).ok();
    let first = at.first().cloned().unwrap_or_default();
    let line = match key {
        POSITION => number_line(strip, at.to_vec(), value),
        TYPE => type_line(strip, at.to_vec(), value),
        LEVEL if value == level_word(TerminalsRun::Demote) => of(params(PositionEdit::Demote)),
        LEVEL => of(StrippositionParams { level: Some(level), ..params(PositionEdit::Promote) }),
        LABEL => ecad_engine::commands::line::<Terminalblocklabel>(&TerminalblocklabelParams {
            strip: Some(strip),
            at: Some(WordsParam::Text(first)),
            level: Some(u64::from(level)),
            text: Some((!value.is_empty()).then(|| value.to_string())),
            ..TerminalblocklabelParams::default()
        })
        .ok(),
        _ => return FieldOn::Device(strip).line(&format!("{}{first}", ecad_model::objects::devices::RATING_OF_PREFIX), value),
    };
    line.unwrap_or_default()
}

/// The keys of its fields.
const POSITION: &str = "position";
const LEVEL: &str = "level";
const TYPE: &str = "type";
const LABEL: &str = "label";
const RATING: &str = "rating";

/// What the terminals `rows` are: where they are on their strip, which level of them this is and what kind of terminal, each
/// set here for all of them; then what is one terminal's alone. What they do not share is blank.
fn identity(source: &TerminalStripPlanSource, k: BlockKey, rows: &[(BlockKey, &BlockRow)]) -> Section {
    let mut at: Vec<String> = Vec::new();
    for (_, r) in rows {
        if !at.contains(&r.label) {
            at.push(r.label.clone());
        }
    }
    let levels: BTreeSet<u32> = rows.iter().map(|(_, r)| r.level).collect();
    let types: BTreeSet<&str> = rows.iter().map(|(_, r)| r.ty.key_word()).collect();
    let shared = |of: &BTreeSet<&str>| if of.len() == 1 { of.first().map(ToString::to_string).unwrap_or_default() } else { String::new() };
    let one = if at.len() == 1 { rows.first().filter(|_| rows.len() == 1).map(|(_, r)| *r) } else { None };
    let on = FieldOn::Terminals { row: k, at: at.clone(), level: rows.first().map_or(1, |(_, r)| r.level) };
    let field =
        |label: &str, key, value, choices, placeholder: String| FieldEdit { label: label.into(), on: on.clone(), key, value, choices, placeholder };
    let position = match at.as_slice() {
        [one] => field(tr!("inspector.layout_tab.position"), POSITION, one.clone(), &[], String::new()),
        _ => field(tr!("inspector.layout_tab.position"), POSITION, String::new(), &[], tr!("terminal_strips.detail.count_on_from").into()),
    };
    let keys: Vec<BlockKey> = rows.iter().map(|(k, _)| *k).collect();
    let level = levels.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    let to = source.level_to(&keys).filter(|_| levels.len() == 1).and_then(|(_, run)| Some(level_choices(*levels.first()?, run)));
    let (mut first, mut props) = (vec![position], Vec::new());
    match to.filter(|c| !c.is_empty()) {
        Some(choices) => first.push(field(tr!("terminal_strips.detail.level"), LEVEL, level, choices, String::new())),
        None => props.push(read(tr!("terminal_strips.detail.level"), level)),
    }
    let mut fields = vec![field(tr!("terminal_strips.detail.terminal_type"), TYPE, shared(&types), TYPES.as_slice(), String::new())];
    if let Some(r) = one {
        let shown = if r.label_overridden { String::new() } else { r.shown.clone() };
        fields.push(field(tr!("terminal_strips.plan.label"), LABEL, own_label(r), &[], shown));
        if r.ty.key == StarterKey::TerminalBlockFuse && r.connection_point.is_some() {
            fields.push(field(tr!("devices.rating"), RATING, r.rating.clone().unwrap_or_default(), &[], String::new()));
        }
    }
    let note = Some(tr!("terminal_strips.detail.what_they_are"));
    Section { title: tr!("cables.editor.identity"), first, props, fields, note, ..Section::default() }
}

/// The panel of several terminals: what is set for all of them at once.
fn several(tag: &str, strip: &str, identity: Section, n: usize) -> Detail {
    Detail {
        group: false,
        title: tr!("terminal_strips.detail.terminals_of", tag = tag.to_string(), n = n as u64),
        provisional: false,
        subtitle: kind_line(tr!("reports.panel.terminals"), &[strip]),
        go: None,
        about: Vec::new(),
        says: Vec::new(),
        editor: false,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        page_first: false,
        sections: vec![identity],
    }
}

pub(crate) fn connection_point(t: &App, k: BlockKey) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let row = r.connection_points.source.row(k)?;
    let PlanRow::Block { tag, row, place, part, .. } = row else {
        return None;
    };
    let strip = r.strips.iter().find(|(c, _)| *c == k.0).map_or_else(|| tag.clone(), |(_, t)| t.clone());
    let picked = r.connection_points.picked_keys();
    let keys = if picked.contains(&k) { picked } else { vec![k] };
    let of = |k: &BlockKey| match r.connection_points.source.row(*k)? {
        PlanRow::Block { row, .. } => Some((*k, &**row)),
        PlanRow::Gap { .. } => None,
    };
    let rows: Vec<(BlockKey, &BlockRow)> = keys.iter().filter(|x| x.0 == k.0).filter_map(of).collect();
    let identity = identity(&r.connection_points.source, k, &rows);
    if rows.len() > 1 {
        let terminals: BTreeSet<&str> = rows.iter().map(|(_, r)| r.label.as_str()).collect();
        return Some(several(tag, &strip, identity, terminals.len()));
    }
    let mut says = Vec::new();
    if !row.open.is_empty() || row.clamps.iter().flatten().any(|c| c.target.is_none()) {
        says.push((tr!("terminal_strips.detail.an_end_is_open").to_string(), Tone::Error));
    }
    let go = row.go.map(|(pg, at)| Go::Place(pg, at));
    // The same as a device: Identity, Parts (BOM), Symbol; plus a Terminal section only a terminal has.
    Some(Detail {
        group: false,
        title: format!("{tag}:{}", row.shown),
        provisional: false,
        subtitle: kind_line(tr!("commands.actions.terminal"), &[row.ty.name, &strip]),
        go: go.clone().map(|g| (place.clone(), g)),
        about: row.points.iter().copied().map(About::ConnectionPoint).collect(),
        says,
        editor: false,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        page_first: false,
        sections: vec![
            // Its state, link and ends are read from the drawing: they are columns of the table, not Properties.
            identity,
            // What it is bought as: its type's part, until one is typed here for this terminal alone.
            parts_section(Parts { owner: PartsOwner::Terminal(k, row.label.clone()), lines: vec![terminal_part(part, row.ty.name)] }),
            symbol_section(vec![(
                row.ty.name.to_string(),
                place.clone(),
                // Its part pill only: the plan row does not carry its page's type yet.
                symbol_pills(ecad_electrical::devices::device_list::SymbolPage::Schematic, ecad_model::PartRole::TerminalBlock),
                go,
            )]),
        ],
    })
}

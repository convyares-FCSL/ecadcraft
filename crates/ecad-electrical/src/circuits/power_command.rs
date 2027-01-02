//! `power`: Power ▸ Current as a command. Every source in tree order, or one source with its loads, each
//! load's current and where it came from, its diversity groups, inrush and capacity. Reads only.

use std::collections::BTreeSet;

use ecad_model::Document;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::budget::{Budget, Options, SourceBudget};
use super::load_tree::{LoadTree, SourceKey, Unreached, tree};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;

/// Most rows one answer holds.
const PAGE: usize = 200;

/// The project's power budget: every source with what it gives and what its loads draw, in tree order
/// (a source under the source that feeds it), a page of 200 at a time, and the loads no source reaches; or one source with its loads.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PowerParams {
    /// One source: a tag (`-G01`), a fuse-bank output or strip fuse position (`-F11:3`), or a device ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Apply diversity groups (default true). False counts every group all on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diversity: Option<bool>,
    /// Answer the inrush (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inrush: Option<bool>,
    /// Skip this many rows (from the last answer's `next`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<usize>,
}

/// One source row.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SourceRow {
    /// `-Q01`, `-F11:3`.
    pub source: String,
    /// How deep it is under the sources that feed it (0: fed by none).
    pub depth: usize,
    /// `MCB`, `Power supply`…
    pub r#type: String,
    /// The line potential it gives (the first of its outputs' in the potentials table), if any.
    pub potential: Option<String>,
    /// What it may deliver, amperes (derated where typed).
    pub capacity: Option<f64>,
    /// `capacity` is at most this and `load` at least: the inside temperature it is derated by rests on the loads whose
    /// current is known only.
    pub capacity_at_most: bool,
    /// Its rated current, amperes, when derated.
    pub rated: Option<f64>,
    /// The current drawn from it, amperes: of a protective device or a three-phase transformer, its most loaded line; of any other source, all its loads together.
    pub current_drawn: f64,
    /// The line `current_drawn` is of, when another line carries less.
    pub line: Option<String>,
    /// A load past it has no known current: `current_drawn`, `inrush` and `load` are at least this.
    pub at_least: bool,
    /// Its inrush, amperes: the current drawn while the largest load switches on (absent with `inrush: false`).
    pub inrush: Option<f64>,
    /// Its boost, amperes, when typed: what it gives for a short time.
    pub boost: Option<f64>,
    /// Its load: the current drawn over the capacity, percent.
    pub load: Option<f64>,
    /// `ok`, `above <n> %`, `over`, `inrush over`, `no capacity`, `no load data`.
    pub check: String,
}

/// One load under a source.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct LoadRow {
    pub device: String,
    /// The current it draws, amperes.
    pub current_drawn: f64,
    /// Its inrush, amperes.
    pub inrush: f64,
    /// Where the current came from (`typed`, `from 2 W at 24 V`, `no data`).
    pub from: String,
    pub group: Option<String>,
    /// Reached through this potential, not by a wire from the source.
    pub through: Option<String>,
    /// A source it feeds (a branch), drawing `current_drawn`.
    pub branch: bool,
    /// The volt drop added up from the incoming supply to it; from the last power supply or transformer on the way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_supply: Option<super::commands::FromSupplyRow>,
}

/// One diversity group under a source.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct GroupRow {
    pub name: String,
    /// `4` or `70 %`; none when the project has no such group (it counts all on).
    pub on_at_once: Option<String>,
    pub members: usize,
    /// What diversity saves, amperes.
    pub saves: f64,
}

/// A load no source reaches, or a breaker or supply on a potential that is no source as something drawn leads to it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnreachedRow {
    pub device: String,
    /// `past -T01, which is not followed`, `on 24V, which no one supply gives`; absent when nothing drawn leads to it from a source.
    pub why: Option<String>,
}

/// What `power` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PowerReply {
    pub sources: Vec<SourceRow>,
    /// With `source`: its loads and branches.
    pub loads: Vec<LoadRow>,
    /// With `source`: its diversity groups.
    pub groups: Vec<GroupRow>,
    /// The loads no source reaches, which count nowhere: with the first page of every source only.
    pub unreached: Vec<UnreachedRow>,
    /// The project's warn level, percent.
    pub warn_level: f64,
    /// Every source.
    pub total: usize,
    /// Pass as `after` for the next page.
    pub next: Option<usize>,
}
impl Reply for PowerReply {}

/// `power`: the power budget.
pub enum Power {}
impl Request for Power {
    const ID: &'static str = "power";
    type Params = PowerParams;
    type Reply = PowerReply;
}

/// The sources in tree order with their depth: those fed by none first, each followed by what it feeds,
/// in tag order within a level.
pub fn ordered(doc: &Document, t: &LoadTree) -> Vec<(SourceKey, usize)> {
    let words = |k: &SourceKey| super::trace::device_words(doc, k.device, k.output.as_deref());
    let fed: BTreeSet<&SourceKey> = t.sources.values().flat_map(|(_, w)| w.branches.iter()).collect();
    let mut roots: Vec<&SourceKey> = t.sources.keys().filter(|k| !fed.contains(k)).collect();
    roots.sort_by_key(|k| words(k));
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<(SourceKey, usize)> = roots.into_iter().rev().map(|k| (k.clone(), 0)).collect();
    while let Some((k, depth)) = stack.pop() {
        if !seen.insert(k.clone()) {
            continue;
        }
        if let Some((_, w)) = t.sources.get(&k) {
            let mut kids: Vec<&SourceKey> = w.branches.iter().collect();
            kids.sort_by_key(|k| words(k));
            stack.extend(kids.into_iter().rev().map(|c| (c.clone(), depth + 1)));
        }
        out.push((k, depth));
    }
    // A loop of branches has no root: its sources follow, flat.
    let mut rest: Vec<&SourceKey> = t.sources.keys().filter(|k| !seen.contains(*k)).collect();
    rest.sort_by_key(|k| words(k));
    out.extend(rest.into_iter().map(|k| (k.clone(), 0)));
    out
}

/// The Check column's word for a source.
pub fn check_word(b: &SourceBudget, warn: f64, inrush: bool) -> String {
    match (b.capacity, b.load()) {
        (None, _) if b.current_drawn > 0.0 || !b.loads.is_empty() => "no capacity".into(),
        (Some(c), _) if c <= 0.0 && b.current_drawn > 0.0 => "over".into(),
        (Some(_), Some(u)) if u > 1.0 => "over".into(),
        (Some(_), Some(u)) if u > b.warn_at(warn) => {
            format!("above {} %", ecad_model::geometry::units::decimal_text(warn * 100.0, 1))
        }
        _ if inrush && b.boost.is_some_and(|l| b.inrush > l) => "inrush over".into(),
        _ if b.partial || b.at_most => "no load data".into(),
        _ => "ok".into(),
    }
}

/// The project's tree and budget, with `opts`.
pub fn current(doc: &Document, opts: Options) -> (LoadTree, Budget) {
    let t = tree(doc);
    let (b, _) = super::budget::derated(doc, &t, opts);
    (t, b)
}

/// Every source of `t` with its row, in tree order ([`ordered`]): what the `power` command answers
/// and Project ▸ Power shows. `warn` is the warn level as a share.
pub fn source_rows(doc: &Document, t: &LoadTree, b: &Budget, warn: f64, inrush: bool) -> Vec<(SourceKey, SourceRow)> {
    ordered(doc, t).into_iter().filter_map(|(k, d)| b.sources.get(&k).map(|s| (k.clone(), row(doc, &k, d, s, warn, inrush)))).collect()
}

fn row(doc: &Document, k: &SourceKey, depth: usize, b: &SourceBudget, warn: f64, inrush: bool) -> SourceRow {
    SourceRow {
        source: super::trace::device_words(doc, k.device, k.output.as_deref()),
        depth,
        r#type: b.ty.label().into(),
        potential: b.potential().map(str::to_string),
        capacity: b.capacity,
        capacity_at_most: b.at_most,
        rated: b.derate.and(b.rated),
        current_drawn: b.current_drawn,
        line: b.line.clone(),
        at_least: b.partial,
        inrush: inrush.then_some(b.inrush),
        boost: b.boost,
        load: b.load().map(|u| u * 100.0),
        check: check_word(b, warn, inrush),
    }
}

/// The loads of `t` that no source reaches, and the breakers and supplies that are on no supply though something leads to
/// them, in tag order.
pub fn unreached_rows(doc: &Document, t: &LoadTree) -> Vec<UnreachedRow> {
    let tag = |d| crate::devices::tags::tag_words(doc, d);
    let why = |w: &Unreached| match w {
        Unreached::NothingLeads => None,
        Unreached::Past(d) => Some(format!("past {}, which is not followed", tag(*d))),
        Unreached::Potential(p) => Some(format!("on {p}, which no one supply gives")),
    };
    let mut out: Vec<UnreachedRow> = t.unreached.iter().map(|(d, w)| UnreachedRow { device: tag(*d), why: why(w) }).collect();
    let not_fed: std::collections::BTreeSet<_> = t.sources_not_fed().map(|(k, w)| (k.device, why(w))).collect();
    out.extend(not_fed.into_iter().map(|(d, why)| UnreachedRow { device: tag(d), why }));
    out.sort_by(|a, b| a.device.cmp(&b.device));
    out
}

/// The source `text` names.
fn named(doc: &Document, t: &LoadTree, text: &str) -> Result<SourceKey, CmdError> {
    let (device, output) = match text.trim().rsplit_once(':') {
        Some((a, b)) if !b.is_empty() => (a, Some(b.to_string())),
        _ => (text.trim(), None),
    };
    let c = crate::devices::tags::device_named(doc, device)?;
    let key = SourceKey { device: c, output };
    if t.sources.contains_key(&key) {
        return Ok(key);
    }
    t.sources
        .keys()
        .find(|k| k.device == c && key.output.is_none())
        .cloned()
        .ok_or_else(|| CmdError::refused(format!("{} is not a source.", text.trim())))
}

impl Generic for Power {
    const TITLE: &'static str = "Power";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: PowerParams, cx: &mut Cx<'_>) -> Result<Outcome<PowerReply>, CmdError> {
        let doc = cx.doc;
        let opts = Options { diversity: p.diversity.unwrap_or(true), all_start: crate::defaults::power::all_start(doc) };
        let inrush = p.inrush.unwrap_or(true);
        let warn = crate::defaults::power::warn_level(doc);
        let (t, b) = current(doc, opts);
        let order = ordered(doc, &t);
        let total = order.len();
        let rows_of = |list: &[(SourceKey, usize)]| -> Vec<SourceRow> {
            list.iter().filter_map(|(k, d)| b.sources.get(k).map(|s| row(doc, k, *d, s, warn, inrush))).collect()
        };
        let Some(text) = p.source else {
            let after = p.after.unwrap_or(0);
            let page: Vec<(SourceKey, usize)> = order.iter().skip(after).take(PAGE).cloned().collect();
            let next = (total > after + PAGE).then_some(after + PAGE);
            return Ok(Outcome::answer(PowerReply {
                sources: rows_of(&page),
                loads: Vec::new(),
                groups: Vec::new(),
                unreached: if after == 0 { unreached_rows(doc, &t) } else { Vec::new() },
                warn_level: warn * 100.0,
                total,
                next,
            }));
        };
        let key = named(doc, &t, &text)?;
        let depth = order.iter().find(|(k, _)| *k == key).map_or(0, |(_, d)| *d);
        let Some(s) = b.sources.get(&key) else { return Err(CmdError::refused(format!("{} is not a source.", text.trim()))) };
        let nets = t.sources.get(&key).map(|(_, w)| w.nets.clone()).unwrap_or_default();
        let mut ctx = super::circuit::Context::new_without_power(doc);
        ctx.set_power(std::sync::Arc::new(super::load::NetLoads::of(doc, &t)));
        let sums = super::commands::from_supply(doc, &mut ctx, &t, &nets);
        let drop_to = |d| sums.of_load(doc, d, &nets).map(|d| super::commands::FromSupplyRow::of(doc, &d));
        let mut loads: Vec<LoadRow> = s
            .loads
            .iter()
            .map(|l| LoadRow {
                device: crate::devices::tags::tag_words(doc, l.device),
                current_drawn: l.amps,
                inrush: l.inrush,
                from: l.from.words(),
                group: l.group.clone(),
                through: l.through.clone(),
                branch: false,
                from_supply: drop_to(l.device),
            })
            .collect();
        loads.extend(s.branches.iter().map(|d| LoadRow {
            device: super::trace::device_words(doc, d.key.device, d.key.output.as_deref()),
            current_drawn: d.amps,
            inrush: d.inrush,
            from: d.from.words(),
            group: None,
            through: None,
            branch: true,
            from_supply: drop_to(d.key.device),
        }));
        let groups = s
            .groups
            .iter()
            .map(|g| GroupRow { name: g.name.clone(), on_at_once: g.on.map(|o| o.shown()), members: g.members, saves: g.all_on - g.current_drawn })
            .collect();
        Ok(Outcome::answer(PowerReply {
            sources: vec![row(doc, &key, depth, s, warn, inrush)],
            loads,
            groups,
            unreached: Vec::new(),
            warn_level: warn * 100.0,
            total,
            next: None,
        }))
    }
}

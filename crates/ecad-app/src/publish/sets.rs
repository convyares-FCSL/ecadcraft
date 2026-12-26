//! Publish's output sets: which one is shown, and keeping it and what Publish shows the same.
//!
//! - **Full booklet** is the whole book as the project prints: its ticks and settings are Publish's own and are not stored.
//! - A set is the project's. While one is shown, what is ticked or switched is written to it with `outputset`, so each
//!   change is one undo step; a set changed elsewhere (an undo, an agent) is shown as it now is.
//! - The set shown last is remembered for each project on this computer, and Publish starts with it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::commands::input::Said;
use ecad_electrical::defaults::print::{self, PrintColour};
use ecad_electrical::releases::output_sets::{self, LeftOutParam, Outputset, OutputsetParams, Outputsetremove, OutputsetremoveParams};
use ecad_model::objects::output_set::{DxfVersion, LeftOut, OutputFormat, OutputSet, OutputSettings, PrintLayer};
use ecad_model::{OutputSetId, PageId};
use ecad_text_macros::tr;

use super::Leaf;
use crate::reports::panel::PrintBook;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;

/// What Publish shows of the output sets, between frames.
#[derive(Debug, Default)]
pub struct Sets {
    /// The set shown; none: Full booklet.
    pub shown: Option<OutputSetId>,
    /// The project whose last set was looked up.
    of: Option<u64>,
    /// The project's sets by name, each with how many pages of the book it has.
    pub(super) list: Vec<(OutputSetId, String, usize)>,
    /// The change count and book `list` was made at.
    list_at: Option<(u64, u64, u64)>,
    /// The shown set as the project had it when Publish last showed it, and the book and ticks then.
    pub(super) loaded: Option<(OutputSet, u64, u64)>,
    /// Full booklet's choices while a set is shown.
    full: Option<Kept>,
    /// The name typed, and whether its field takes the keys next frame.
    pub(super) name: String,
    pub(super) rename: bool,
    /// The shown set's choices that Full booklet does not have.
    pub(super) marks: print::Marks,
    pub(super) release: bool,
    pub(super) without: BTreeSet<PrintLayer>,
}

impl Sets {
    /// Put the keys in the name's field.
    pub(crate) fn start_rename(&mut self) {
        self.rename = true;
    }
}

/// Full booklet's choices.
#[derive(Debug)]
struct Kept {
    excluded: BTreeSet<Leaf>,
    mono: bool,
    lineweights: bool,
    regular_text: bool,
    path: String,
    dxf: bool,
    version: DxfVersion,
    explode: bool,
}

/// The pages `was` leaves out, made to be what is ticked: only a page whose sheets are ticked otherwise differs.
fn left_out(order: &[Leaf], excluded: &BTreeSet<Leaf>, was: &OutputSet) -> BTreeMap<PageId, LeftOut> {
    let mut sheets: BTreeMap<PageId, usize> = BTreeMap::new();
    for (page, sheet) in order {
        let n = sheets.entry(*page).or_default();
        *n = (*n).max(sheet + 1);
    }
    let mut out = was.left_out.clone();
    for (page, n) in sheets {
        let ticked = |k: &usize| !excluded.contains(&(page, *k));
        if (0..n).all(|k| ticked(&k) == was.has(page, k)) {
            continue;
        }
        let off: BTreeSet<u32> = (0..n).filter(|k| !ticked(k)).filter_map(|k| u32::try_from(k).ok()).collect();
        if off.is_empty() {
            out.remove(&page);
        } else {
            out.insert(page, if off.len() == n { LeftOut::Page } else { LeftOut::Sheets(off) });
        }
    }
    out
}

/// `path` with its file named `name`.
fn renamed(path: &str, name: &str) -> String {
    let at = path.rfind(['/', '\\']).map_or(0, |i| i + 1);
    format!("{}{name}.pdf", path.get(..at).unwrap_or_default())
}

/// The name of `path`'s file without its extension.
fn stem_of(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

impl App {
    /// The shown set's settings as Publish shows them, named as in the project.
    pub(super) fn publish_settings(&self) -> Option<OutputSettings> {
        let (set, ..) = self.publish.sets.loaded.as_ref()?;
        let d = self.dialogs.print_book.as_ref()?;
        Some(OutputSettings {
            name: set.settings.name.clone(),
            format: if self.publish.dxf { OutputFormat::Dxf } else { OutputFormat::Pdf },
            dxf_version: self.publish.dxf_version,
            explode: self.publish.dxf_explode,
            black: d.mono,
            line_weights: d.lineweights,
            regular_text: d.regular_text,
            watermark: self.publish.sets.marks.watermark,
            print_date: self.publish.sets.marks.print_date,
            without: self.publish.sets.without.clone(),
            release: self.publish.sets.release,
        })
    }

    /// Keep the shown set and what Publish shows the same: what was ticked or switched since is written to the set; a set
    /// changed in the project is shown as it is, and one that is gone gives way to Full booklet.
    pub(crate) fn publish_sets_sync(&mut self) {
        if self.dialogs.print_book.is_none() {
            return;
        }
        let serial = self.seen.project_serial;
        if self.publish.sets.of != Some(serial) {
            let last = self.project_key().and_then(|k| self.shell.views.projects.get(&k)?.output_set.as_deref().and_then(OutputSetId::parse));
            self.publish.sets = Sets { of: Some(serial), shown: last, ..Sets::default() };
        }
        let rebuilds = self.panel.rebuilds;
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else { return };
        let (shown, list_at) = (self.publish.sets.shown, self.publish.sets.list_at);
        let order = &self.publish.book.order;
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let at = (serial, p.change_count(), rebuilds);
            let list = (list_at != Some(at)).then(|| {
                let pages = |s: &OutputSet| order.iter().filter(|(page, sheet)| s.has(*page, *sheet)).count();
                output_sets::in_order(doc).into_iter().map(|(id, s)| (id, s.settings.name.to_string(), pages(s))).collect::<Vec<_>>()
            });
            (at, list, shown.and_then(|id| doc.output_sets().get(&id).cloned()))
        });
        let Ok((at, list, now)) = read else { return };
        if let Some(list) = list {
            self.publish.sets.list = list;
            self.publish.sets.list_at = Some(at);
        }
        let Some(now) = now else {
            if shown.is_some() {
                self.publish_show_set(None);
            }
            return;
        };
        let as_loaded = self.publish.sets.loaded.as_ref().is_some_and(|(set, book, _)| *set == now && *book == rebuilds);
        if !as_loaded {
            return self.publish_load(now);
        }
        let ticks = self.publish.excluded_rev;
        let ticked = self.publish.sets.loaded.as_ref().is_some_and(|(.., rev)| *rev != ticks);
        let settings = self.publish_settings().unwrap_or_else(|| now.settings.clone());
        let pages = if ticked { left_out(&self.publish.book.order, &self.publish.excluded, &now) } else { now.left_out.clone() };
        if settings == now.settings && pages == now.left_out {
            return;
        }
        let params = OutputsetParams { set: shown.map(|id| id.hex()), ..said(&settings, (pages != now.left_out).then_some(&pages)) };
        // Shown again as the project has it, whether it was written or refused.
        self.publish.sets.loaded = None;
        self.publish_set_run(params);
        self.publish_sets_sync();
    }

    /// Show `set` as the project has it.
    fn publish_load(&mut self, set: OutputSet) {
        let s = &set.settings;
        let excluded: BTreeSet<Leaf> = self.publish.book.order.iter().copied().filter(|(page, sheet)| !set.has(*page, *sheet)).collect();
        if excluded != self.publish.excluded {
            self.publish.excluded = excluded;
            self.publish.excluded_rev += 1;
        }
        let renames = self.publish.sets.loaded.as_ref().is_none_or(|(was, ..)| was.settings.name != s.name);
        if renames {
            self.publish.sets.name = s.name.to_string();
            let full = self.publish.sets.full.as_ref().map(|k| k.path.clone());
            if let (Some(full), Some(d)) = (full, &mut self.dialogs.print_book) {
                let name = ecad_electrical::releases::release::clean_stem(s.name.as_str());
                d.path = renamed(&full, &format!("{} {name}", stem_of(&full)));
            }
        }
        if let Some(d) = &mut self.dialogs.print_book {
            (d.mono, d.lineweights, d.regular_text) = (s.black, s.line_weights, s.regular_text);
        }
        self.publish.dxf = s.format == OutputFormat::Dxf;
        (self.publish.dxf_version, self.publish.dxf_explode) = (s.dxf_version, s.explode);
        let sets = &mut self.publish.sets;
        (sets.marks, sets.release, sets.without) = (print::Marks::of_set(s), s.release, s.without.clone());
        sets.loaded = Some((set, self.panel.rebuilds, self.publish.excluded_rev));
    }

    /// Show output set `set`, or Full booklet, and remember it as the project's last.
    pub(crate) fn publish_show_set(&mut self, set: Option<OutputSetId>) {
        if self.publish.sets.shown.is_none() || self.publish.sets.full.is_none() {
            self.publish.sets.full = self.dialogs.print_book.as_ref().map(|d| Kept {
                excluded: self.publish.excluded.clone(),
                mono: d.mono,
                lineweights: d.lineweights,
                regular_text: d.regular_text,
                path: d.path.clone(),
                dxf: self.publish.dxf,
                version: self.publish.dxf_version,
                explode: self.publish.dxf_explode,
            });
        }
        self.publish.sets.shown = set;
        self.publish.sets.loaded = None;
        self.publish.note = None;
        if let Some(d) = &mut self.dialogs.print_book {
            d.error = None;
        }
        if set.is_none()
            && let Some(k) = self.publish.sets.full.take()
        {
            self.publish.excluded = k.excluded;
            self.publish.excluded_rev += 1;
            (self.publish.dxf, self.publish.dxf_version, self.publish.dxf_explode) = (k.dxf, k.version, k.explode);
            if let Some(d) = &mut self.dialogs.print_book {
                (d.mono, d.lineweights, d.regular_text, d.path) = (k.mono, k.lineweights, k.regular_text, k.path);
            }
        }
        if let Some(key) = self.project_key() {
            self.shell.views.projects.entry(key).or_default().output_set = set.map(|id| id.hex());
        }
    }

    /// Run `outputset`; its refusal shows at the foot of the right column.
    fn publish_set_run(&mut self, params: OutputsetParams) -> Option<OutputSetId> {
        let r = self.call::<Outputset>(params);
        if let Some(d) = &mut self.dialogs.print_book {
            d.error = r.as_ref().err().map(ToString::to_string);
        }
        r.ok().map(|r| r.set)
    }

    /// Make a set and show it, its name ready to type: every page as the project prints or, with `copy`, what is shown.
    pub(crate) fn publish_new_set(&mut self, copy: bool) {
        self.publish_sets_sync();
        let params = match self.publish.sets.shown {
            _ if !copy => OutputsetParams::default(),
            Some(id) => OutputsetParams { copy: Some(id.hex()), ..OutputsetParams::default() },
            None => self.publish_shown_as_new(),
        };
        if let Some(id) = self.publish_set_run(params) {
            self.publish_show_set(Some(id));
            self.publish.sets.rename = true;
        }
    }

    /// Full booklet's ticks and settings, for a new set.
    fn publish_shown_as_new(&self) -> OutputsetParams {
        let Some(d) = &self.dialogs.print_book else { return OutputsetParams::default() };
        let mut pages: BTreeMap<PageId, LeftOut> = BTreeMap::new();
        for (page, _) in &self.publish.excluded {
            let of = |l: &&Leaf| l.0 == *page;
            let off: BTreeSet<u32> = self.publish.excluded.iter().filter(of).filter_map(|l| u32::try_from(l.1).ok()).collect();
            let whole = off.len() == self.publish.book.order.iter().filter(of).count();
            pages.entry(*page).or_insert(if whole { LeftOut::Page } else { LeftOut::Sheets(off) });
        }
        OutputsetParams {
            left_out: Some(listed(&pages)),
            format: Some(if self.publish.dxf { OutputFormat::Dxf } else { OutputFormat::Pdf }),
            dxf_version: Some(self.publish.dxf_version),
            explode: Some(self.publish.dxf_explode),
            colour: Some(Said(if d.mono { PrintColour::Mono } else { PrintColour::Colour })),
            lineweights: Some(d.lineweights),
            regular_text: Some(d.regular_text),
            ..OutputsetParams::default()
        }
    }

    /// Name the shown set as typed; an empty name leaves it as it was.
    pub(super) fn publish_name_set(&mut self) {
        let Some((set, ..)) = &self.publish.sets.loaded else { return };
        let (was, typed) = (set.settings.name.to_string(), self.publish.sets.name.trim().to_string());
        if typed.is_empty() || typed == was {
            self.publish.sets.name = was;
            return;
        }
        let params = OutputsetParams { set: self.publish.sets.shown.map(|id| id.hex()), name: Some(typed), ..OutputsetParams::default() };
        if self.publish_set_run(params).is_none() {
            self.publish.sets.name = was;
        }
    }

    /// Delete the shown set (one undo step) and show Full booklet.
    pub(crate) fn publish_delete_set(&mut self) {
        let Some(id) = self.publish.sets.shown else { return };
        let r = self.call::<Outputsetremove>(OutputsetremoveParams { set: id.hex() });
        match r {
            Ok(_) => self.publish_show_set(None),
            Err(e) => {
                if let Some(d) = &mut self.dialogs.print_book {
                    d.error = Some(e.to_string());
                }
            }
        }
    }

    /// Whether a set can be made (`shown` false), or the shown one renamed or deleted, and if not, why.
    pub(crate) fn publish_can_edit_set(&mut self, shown: bool) -> Result<(), Greyed> {
        if !self.writable() {
            return Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()));
        }
        if shown && self.publish.sets.shown.is_none() {
            return Err(Greyed::from(tr!("publish.pick_an_output_set").to_string()));
        }
        Ok(())
    }

    /// Print Book's pages and settings: those ticked, or the shown set's own.
    pub(crate) fn publish_print_params(&self, d: &PrintBook) -> ecad_engine::reports::commands::PrintbookParams {
        match self.publish.sets.shown.filter(|_| d.hidden) {
            Some(id) => ecad_engine::reports::commands::PrintbookParams { set: Some(id.hex()), path: Some(d.path.clone()), ..Default::default() },
            None => d.params(),
        }
    }
}

/// `pages` as `outputset` takes them.
fn listed(pages: &BTreeMap<PageId, LeftOut>) -> Vec<LeftOutParam> {
    let sheets = |l: &LeftOut| match l {
        LeftOut::Page => None,
        LeftOut::Sheets(s) => Some(s.clone()),
    };
    pages.iter().map(|(page, l)| LeftOutParam { page: *page, sheets: sheets(l) }).collect()
}

/// `s` and `pages` as `outputset` takes them, but for the set and its name.
fn said(s: &OutputSettings, pages: Option<&BTreeMap<PageId, LeftOut>>) -> OutputsetParams {
    OutputsetParams {
        set: None,
        copy: None,
        name: None,
        left_out: pages.map(listed),
        format: Some(s.format),
        dxf_version: Some(s.dxf_version),
        explode: Some(s.explode),
        colour: Some(Said(if s.black { PrintColour::Mono } else { PrintColour::Colour })),
        lineweights: Some(s.line_weights),
        regular_text: Some(s.regular_text),
        watermark: Some(s.watermark),
        print_date: Some(s.print_date),
        without: Some(s.without.clone()),
        release: Some(s.release),
    }
}

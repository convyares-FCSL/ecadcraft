//! The **Checks** column of a list: the worst mark of the row, how many checks it has on hover, and a click that lists them.
//!
//! **Update map.** The checks are those the Checks screen follows ([`crate::checks::panel::ChecksPanel::marks`]), so showing the
//! column works out nothing. A list's marks follow when it is drawn ([`App::follow_marks`]): after an edit the rows it reached,
//! and every row when the list was first opened. A list that copies its rows says so ([`RowChecks::copied`]).

use std::collections::BTreeSet;

use ecad_electrical::checks::marks::{Mark, Marks, Row, RowMarks};
use ecad_electrical::checks::shown::Place;
use ecad_electrical::checks::{About, Severity};
use ecad_model::Document;
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};

use crate::shell::app::App;

/// The column, in every list.
pub const CHECKS: ColumnId = ColumnId(900);

pub(crate) fn column() -> Column {
    Column::read(CHECKS.0, en!("cables.list.checks"), Width::Initial(84.0)).holds(Holds::Checks)
}

/// A row whose checks were asked for: what it is, and its name.
pub type Asked = (Row, String);

/// The marks of a list's rows.
#[derive(Debug, Default)]
pub struct RowChecks {
    marks: RowMarks,
    /// The change of the checks the marks are of; `None`: the rows were copied since, or nothing is read yet.
    seen: Option<u64>,
    /// The checks were read at least once.
    known: bool,
    /// How many of the list's rows have a check, and the worst of them.
    with: (usize, Option<Severity>),
    asked: Option<Asked>,
}

impl RowChecks {
    /// The list's rows were copied again.
    pub(crate) fn copied(&mut self) {
        self.seen = None;
    }

    /// The mark of the row that is `of`; blank while the checks are being read, a tick where they were read and found nothing, and
    /// `- - -` for a row no check looks at.
    pub(crate) fn cell(&self, of: &[Place]) -> Cell {
        if of.is_empty() {
            return Cell::NotApplicable;
        }
        match self.marks.of(of) {
            _ if !self.known => Cell::Empty,
            None if !self.marks.looked_at(of) => Cell::NotApplicable,
            None => Cell::Badge("\u{2713}".into(), Tone::Ok),
            Some(m) => {
                let (text, tone) = match m.worst {
                    Severity::Error => (tr!("checks.list.error"), Tone::Error),
                    Severity::Warning => (tr!("checks.list.warning"), Tone::Warning),
                    Severity::Note => (tr!("checks.list.note"), Tone::Neutral),
                };
                Cell::Mark { text: text.into(), tone, tip: count_words(&m) }
            }
        }
    }

    /// The mark of the row that is `of`.
    pub fn mark(&self, of: &[Place]) -> Option<Mark> {
        self.marks.of(of)
    }

    /// `5 with a check`, in the tone of the worst; `None` when no row has one.
    pub(crate) fn count_words(&self) -> Option<(String, Tone)> {
        let (n, worst) = self.with;
        Some((tr!("workspace.frame.flagged_with_a_check", flagged = n.to_string()), crate::checks::tone(worst?)))
    }

    /// How many of the list's rows have a check.
    pub fn with_a_check(&self) -> usize {
        self.with.0
    }

    /// How many rows had their checks read, since the list was opened (tests: only those an edit reaches).
    pub fn read(&self) -> u64 {
        self.marks.read()
    }
}

/// `1 error, 2 warnings`.
fn count_words(m: &Mark) -> String {
    let of = [(Severity::Error, m.errors), (Severity::Warning, m.warnings), (Severity::Note, m.notes)];
    let words = of.into_iter().filter(|(_, n)| *n > 0).map(|(s, n)| crate::inspector::check_card::severity_count(s, n));
    words.collect::<Vec<_>>().join(", ")
}

/// The two of [`Checked`] that say where a list keeps them: in its field `checks`.
macro_rules! kept {
    () => {
        fn checks(&self) -> &crate::checks::column::RowChecks {
            &self.checks
        }
        fn checks_mut(&mut self) -> &mut crate::checks::column::RowChecks {
            &mut self.checks
        }
    };
}
pub(crate) use kept;

/// A list with the column.
pub trait Checked: TableSource {
    /// The objects row `key` stands for; none for a row no check can name, and in a list that says its rows itself ([`Self::row_of`]).
    fn about(&self, _key: Self::Key) -> Vec<About> {
        Vec::new()
    }
    /// What row `key` is, as its checks are looked for: its objects, or a PLC channel.
    fn row_of(&self, key: Self::Key) -> Row {
        self.about(key).into_iter().map(Place::from).collect()
    }
    fn checks(&self) -> &RowChecks;
    fn checks_mut(&mut self) -> &mut RowChecks;

    /// What the row is called where its checks are listed: its first column's words.
    fn called(&self, key: Self::Key) -> String {
        self.columns().iter().min_by_key(|c| c.holds).map(|c| self.cell(key, c.id).text(&Default::default()).into_owned()).unwrap_or_default()
    }

    fn checks_cell(&self, key: Self::Key) -> Cell {
        self.checks().cell(&self.row_of(key))
    }

    /// Whether `e` is a click on a row's mark: its checks are then listed ([`App::follow_marks`]).
    fn asks_checks(&mut self, e: &TableEvent<Self::Key>) -> bool {
        let TableEvent::GoTo { key, col: CHECKS } = e else { return false };
        self.checks_mut().asked = Some((self.row_of(*key), self.called(*key)));
        true
    }
}

/// Bring the marks of `src` up to date with `marks` (`None`: the checks are being read); `table` draws again the rows with
/// another mark. The row whose checks were asked for since, if any.
pub(crate) fn follow<S: Checked>(table: &mut Table<S::Key>, src: &mut S, doc: &Document, marks: Option<&Marks>) -> Option<Asked> {
    let asked = src.checks_mut().asked.take();
    let Some(marks) = marks else {
        src.checks_mut().with = (0, None);
        if std::mem::take(&mut src.checks_mut().known) {
            src.checks_mut().copied();
            table.update(src, Changed::All);
        }
        return asked;
    };
    let now = Some(marks.revision());
    if src.checks().seen != now {
        let rows: Vec<(S::Key, Row)> = src.keys().iter().map(|k| (*k, src.row_of(*k))).filter(|(_, of)| !of.is_empty()).collect();
        let first = !std::mem::replace(&mut src.checks_mut().known, true);
        let other: BTreeSet<Row> = src.checks_mut().marks.follow(doc, marks, rows.iter().map(|(_, of)| of.clone()));
        src.checks_mut().seen = now;
        let on: Vec<Severity> = rows.iter().filter_map(|(_, of)| src.checks().mark(of)).map(|m| m.worst).collect();
        src.checks_mut().with = (on.len(), on.into_iter().min());
        if first {
            table.update(src, Changed::All);
        } else if !other.is_empty() {
            table.update(src, Changed::Keys(rows.into_iter().filter(|(_, of)| other.contains(of)).map(|(k, _)| k).collect()));
        }
    }
    asked
}

impl App {
    /// Bring the marks of the list shown up to date, before it is drawn; a mark clicked opens the Checks screen on its row's
    /// checks.
    pub(crate) fn follow_marks(&mut self) {
        use crate::reports::panel::Tab as ReportTab;
        use crate::shell::{ListsView, Tab, Workspace};
        let Some(p) = self.project.clone() else { return };
        let serial = self.seen.project_serial;
        let (workspace, tab, lists) = (self.shell.state.workspace, self.shell.state.tab(), self.shell.lists);
        let App { panel, dialogs, shell, cad, simulation, plc_link, .. } = self;
        let marks = panel.checks.marks(serial);
        let devices = &mut panel.devices;
        let asked = p.read(&mut cad.session, |p, _| {
            let doc = p.ledger.document();
            match (workspace, tab) {
                (Workspace::Panels, Tab::PanelsManager) => {
                    let v = &mut shell.panels;
                    let of = follow(&mut v.table, &mut v.enclosures, doc, marks);
                    return of.or(follow(&mut v.contents_table, &mut v.contents, doc, marks));
                }
                (Workspace::Simulation, _) => return simulation.follow_marks(plc_link, doc, marks),
                (Workspace::Devices, Tab::Structure) => return shell.structure.follow_marks(doc, marks),
                _ => {}
            }
            let mut asked = follow(&mut devices.table, &mut devices.source, doc, marks);
            let Some(r) = dialogs.reports.as_mut() else { return asked };
            let of = match lists {
                ListsView::TerminalBlocks => {
                    let strips = follow(&mut r.strip_list.table, &mut r.strip_list.source, doc, marks);
                    strips.or(follow(&mut r.connection_points.table, &mut r.connection_points.source, doc, marks))
                }
                ListsView::Plc if tab == Tab::Network => follow(&mut r.io.net_table, &mut r.io.net, doc, marks),
                ListsView::Plc => {
                    r.io.follow_tiles(doc, marks);
                    follow(&mut r.io.table, &mut r.io.source, doc, marks)
                }
                ListsView::Connectors | ListsView::TerminalList | ListsView::IoList => r.plain_mut(lists).and_then(|l| l.follow_marks(doc, marks)),
                ListsView::Wires => follow(&mut r.wires.table, &mut r.wires.source, doc, marks),
                ListsView::Cables => {
                    let cables = follow(&mut r.cables.table, &mut r.cables.source, doc, marks);
                    cables.or(follow(&mut r.cables.core_table, &mut r.cables.cores, doc, marks))
                }
                ListsView::Power if tab == Tab::Heat => follow(&mut r.power.heat_table, &mut r.power.heat, doc, marks),
                ListsView::Power => follow(&mut r.power.table, &mut r.power.current, doc, marks),
                ListsView::Reports | ListsView::PurchaseList if r.tab == ReportTab::Bom => {
                    follow(&mut r.list.parts.table, &mut r.list.parts.source, doc, marks)
                }
                _ => None,
            };
            asked = asked.or(of);
            asked
        });
        if let Some((about, name)) = asked.ok().flatten() {
            self.show_checks_of(about, name);
        }
    }
}

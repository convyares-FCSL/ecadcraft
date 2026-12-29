//! **Are you sure?**: the one question before a command that changes a lot at once. It says what will change, and
//! **Yes** or Enter runs the command, **No**, Esc or the cross changes nothing.
//!
//! Only what a person presses asks: a command runs at once when an agent or the command line runs it, also while the
//! question is open.

use ecad_electrical::commands::input::Bounded;
use ecad_electrical::pages::commands::page_types::{Renumberpages, RenumberpagesParams};
use ecad_engine::pages::commands::page_types::{Deletepage, DeletepageParams};
use ecad_model::{FolderId, PageId, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind};
use eframe::egui;
use std::path::PathBuf;

use crate::shell::app::App;

/// The question's stable id, and those of its answers.
pub const DIALOG: &str = "ecad.sure";
pub const YES: &str = "ecad.sure.yes";
pub const NO: &str = "ecad.sure.no";

/// How many pages the question names before it counts the rest.
const NAMED: usize = 5;

/// What Yes does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Act {
    /// Number the pages again: those of one folder, or all.
    RenumberPages(Option<FolderId>),
    DeletePages(Vec<PageId>),
    /// Change a page to a type that leaves what is drawn on it out of the checks and the numbering.
    PageType(PageId, StyleRef),
    /// Delete the title block of this id; what uses it gets the built-in one.
    DeleteTitleBlock(String),
    /// Offer the kept work of a project that never had a file no more.
    LetGo {
        journal: PathBuf,
        name: String,
    },
}

/// The question asked.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Question {
    /// What will change, a sentence each.
    lines: Vec<String>,
    act: Act,
    /// Drawn before: the keyboard is on an answer.
    shown: bool,
}

impl App {
    /// Ask before `act` is done.
    pub(crate) fn ask_sure(&mut self, act: Act) {
        let what = match &act {
            Act::DeleteTitleBlock(id) => {
                let words = StyleRef::parse(id).and_then(|id| self.read_doc(|doc| crate::title_blocks::delete_words(doc, &id)));
                let Some(mut lines) = words else { return };
                lines.push(tr!("panels.delete.undo").to_string());
                self.dialogs.sure = Some(Question { lines, act, shown: false });
                return;
            }
            Act::RenumberPages(None) => Some(tr!("sure.renumber_all").to_string()),
            Act::RenumberPages(Some(f)) => {
                self.read_doc(|doc| doc.folders().get(f).map(|f| f.name.to_string())).flatten().map(|name| tr!("sure.renumber_folder", name = name))
            }
            Act::DeletePages(pages) => {
                let names = self.read_doc(|doc| {
                    let known = pages.iter().filter(|p| doc.pages().contains_key(p));
                    known.take(NAMED).map(|p| crate::checks::panel::page_name(doc, *p)).collect::<Vec<_>>()
                });
                names.filter(|n| !n.is_empty()).map(|names| delete_words(pages.len(), &names))
            }
            Act::PageType(page, to) => self.read_doc(|doc| {
                let to = ecad_model::registry::styles::name(doc, &ecad_electrical::styles::page::CATALOGUE, to);
                tr!("sure.page_type", page = crate::checks::panel::page_name(doc, *page), page_type = crate::text::label(&to).to_string())
            }),
            Act::LetGo { name, .. } => Some(tr!("sure.let_go", name = name.clone())),
        };
        let after = if matches!(act, Act::LetGo { .. }) { tr!("sure.work_stays") } else { tr!("panels.delete.undo") };
        let Some(what) = what else { return };
        self.dialogs.sure = Some(Question { lines: vec![what, after.to_string()], act, shown: false });
    }

    /// The question, while it is open.
    pub(crate) fn sure_window(&mut self, ctx: &egui::Context) {
        let Some(q) = &mut self.dialogs.sure else { return };
        let first = !std::mem::replace(&mut q.shown, true);
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("sure.title"), DIALOG).small().show(
            ctx,
            |ui| {
                for l in &q.lines {
                    prim::body(ui, l, false);
                }
            },
            |ui| {
                // Laid right to left: the answer first.
                let kind =
                    if matches!(q.act, Act::DeletePages(_) | Act::DeleteTitleBlock(_) | Act::LetGo { .. }) { Kind::Danger } else { Kind::Primary };
                let yes = action(ui, tr!("sure.yes"), kind, YES, None);
                if first {
                    yes.request_focus();
                }
                let no = action(ui, tr!("sure.no"), Kind::Secondary, NO, None).clicked();
                (yes.clicked(), no)
            },
        );
        let (yes, no) = shown.footer;
        if (yes || no || shown.closed)
            && let Some(q) = self.dialogs.sure.take()
            && yes
        {
            self.do_sure(q.act);
        }
    }

    fn do_sure(&mut self, act: Act) {
        let refused = match act {
            Act::RenumberPages(folder) => self.run_typed::<Renumberpages>(&RenumberpagesParams { folder }),
            Act::PageType(page, to) => return self.set_page_type(page, &to),
            Act::DeleteTitleBlock(id) => return self.tb_run(crate::title_blocks::TbWrite::Delete(id)),
            Act::LetGo { journal, .. } => return self.let_go_unfiled(&journal),
            Act::DeletePages(pages) => {
                self.panel.picked.clear();
                self.run_typed::<Deletepage>(&DeletepageParams { page: None, pages: Some(Bounded(pages)) })
            }
        };
        if refused.is_some() {
            self.panel.note = refused;
        }
    }
}

/// What goes with `n` pages, the first of them named.
fn delete_words(n: usize, names: &[String]) -> String {
    let more = n.saturating_sub(names.len());
    let named = names.join(", ");
    let pages = if more == 0 { named } else { tr!("sure.and_more", names = named, n = more as u64) };
    tr!("sure.delete_pages", n = n as u64, pages = pages)
}

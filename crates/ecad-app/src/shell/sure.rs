//! **Are you sure?**: the one question before a command that changes a lot at once. It says what will change, and
//! **Yes** or Enter runs the command, **No**, Esc or the cross changes nothing.
//!
//! Only what a person presses asks: a command runs at once when an agent or the command line runs it, also while the
//! question is open.

use ecad_electrical::commands::input::Bounded;
use ecad_electrical::commands::request::Request as _;
use ecad_electrical::pages::commands::page_types::{Renumberpages, RenumberpagesParams};
use ecad_electrical::styles::commands::restore::{Restoredefaults, RestoredefaultsParams};
use ecad_electrical::wires::commands::nets::{NetFollowed, Potential, PotentialReply};
use ecad_electrical::wires::followed::{self, PartChange, PotentialRewired, WirePart};
use ecad_engine::pages::commands::page_types::{Deletepage, DeletepageParams};
use ecad_model::objects::fields::FieldId;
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

/// The room of the lines between the first and the last.
const LINES_H: f32 = 280.0;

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
    /// Run this command line, which changes more wires than those it names. The project was at this change when it was asked.
    Rewire {
        line: String,
        at: u64,
    },
    /// Offer the kept work of a project that never had a file no more.
    LetGo {
        journal: PathBuf,
        name: String,
    },
    /// Take the project's own values of a page of Settings off.
    Restore(Box<RestoredefaultsParams>),
    /// Take off what this tag letter, one of the project's own, stands for.
    RemoveLetter(String),
    /// Take off the name of a user field that values are typed in.
    UnnameField {
        field: FieldId,
        at_standard: bool,
    },
    /// Take the projects in these files off Home's list: their files are not there.
    TidyList(Vec<String>),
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
    /// Ask before `act` is done, in the words `lines`.
    pub(crate) fn ask_with(&mut self, lines: Vec<String>, act: Act) {
        self.dialogs.sure = Some(Question { lines, act, shown: false });
    }

    /// Ask before `act` is done.
    pub(crate) fn ask_sure(&mut self, act: Act) {
        let what = match &act {
            // Asked with words of their own ([`App::asks_rewiring`], [`App::ask_with`]).
            Act::Rewire { .. } | Act::Restore(_) | Act::RemoveLetter(_) | Act::UnnameField { .. } => return,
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
            Act::TidyList(files) => Some(tidy_words(files)),
        };
        let after = match act {
            Act::LetGo { .. } => tr!("sure.work_stays"),
            Act::TidyList(_) => tr!("sure.tidy_after"),
            _ => tr!("panels.delete.undo"),
        };
        let Some(what) = what else { return };
        self.dialogs.sure = Some(Question { lines: vec![what, after.to_string()], act, shown: false });
    }

    /// Ask before `line` when it gives a potential another wire, or a wire another potential, and other wires change with it;
    /// whether it is asked. Every screen that sets a potential comes here, by [`App::run_line`]. The
    /// numbers are those the command answers with. A line the command refuses is not asked about: it is
    /// run, and says why.
    pub(crate) fn asks_rewiring(&mut self, line: &str) -> bool {
        let Some((id, params)) = line.trim().split_once(' ').filter(|(id, _)| *id == Potential::ID || followed::COMMANDS.contains(id)) else {
            return false;
        };
        let (Some(p), Ok(params)) = (self.project.clone(), serde_json::from_str(params)) else { return false };
        let session = &mut self.cad.session;
        let Ok(at) = p.read(session, |p, _| p.change_count()) else { return false };
        let Ok(mut reply) = ecad_engine::commands::would_answer(session, &p, id, &params) else { return false };
        let undo = tr!("panels.delete.undo").to_string();
        let lines = if id == Potential::ID {
            let follow = serde_json::from_value::<PotentialReply>(reply).ok().and_then(|r| r.follow);
            let Some(follow) = follow else { return false };
            vec![followed_words(&follow), undo]
        } else {
            let rewired = reply.get_mut("rewired").map(serde_json::Value::take).and_then(|v| serde_json::from_value::<Vec<PotentialRewired>>(v).ok());
            let Some(rewired) = rewired.filter(|r| !r.is_empty()) else { return false };
            rewired.iter().map(rewired_words).chain([undo]).collect()
        };
        self.dialogs.sure = Some(Question { lines, act: Act::Rewire { line: line.to_string(), at }, shown: false });
        true
    }

    /// The question, while it is open.
    pub(crate) fn sure_window(&mut self, ctx: &egui::Context) {
        let Some(q) = &mut self.dialogs.sure else { return };
        let first = !std::mem::replace(&mut q.shown, true);
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("sure.title"), DIALOG).small().show(
            ctx,
            |ui| {
                // More lines than the window has room for scroll, between the first and the last.
                let (first, rest) = q.lines.split_at(1.min(q.lines.len()));
                let (changes, last) = rest.split_at(rest.len().saturating_sub(1));
                let line = |ui: &mut egui::Ui, l: &String| {
                    prim::body(ui, l, false);
                };
                first.iter().for_each(|l| line(ui, l));
                egui::ScrollArea::vertical().id_salt(DIALOG).max_height(LINES_H).show(ui, |ui| changes.iter().for_each(|l| line(ui, l)));
                last.iter().for_each(|l| line(ui, l));
            },
            |ui| {
                // Laid right to left: the answer first.
                let kind = if matches!(
                    q.act,
                    Act::DeletePages(_) | Act::DeleteTitleBlock(_) | Act::RemoveLetter(_) | Act::UnnameField { .. } | Act::LetGo { .. }
                ) {
                    Kind::Danger
                } else {
                    Kind::Primary
                };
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
            Act::Restore(params) => {
                self.dialogs.notice = self.run_typed::<Restoredefaults>(&params);
                return;
            }
            Act::RemoveLetter(letter) => {
                self.set_letter_words(&letter, None);
                return;
            }
            Act::UnnameField { field, at_standard } => return self.unname_user_field(field, at_standard),
            Act::DeleteTitleBlock(id) => return self.tb_run(crate::title_blocks::TbWrite::Delete(id)),
            Act::Rewire { line, at } => {
                // The line holds the whole table as it was: run later, it would take back what an agent changed meanwhile.
                let now = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.change_count()).ok());
                self.dialogs.notice = if now == Some(at) { self.run_command_line(&line) } else { Some(tr!("sure.project_changed").to_string()) };
                return;
            }
            Act::LetGo { journal, .. } => return self.let_go_unfiled(&journal),
            Act::TidyList(files) => return files.iter().for_each(|f| self.take_off_list(f)),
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

/// The projects whose files are not there, the first of them named.
fn tidy_words(files: &[String]) -> String {
    let named = files.iter().take(NAMED).map(|f| crate::shell::status_bar::name_of(f)).collect::<Vec<_>>().join(", ");
    let more = files.len().saturating_sub(NAMED);
    let names = if more == 0 { named } else { tr!("sure.and_more", names = named, n = more as u64) };
    tr!("sure.tidy_list", n = files.len() as u64, names = names)
}

/// What another wire for a potential does: `24V: 40 wires on 6 pages change from 0.5 to 0.75 mm². 3 set by hand stay.`
fn rewired_words(r: &PotentialRewired) -> String {
    let (n, by_hand) = (r.wires as u64, r.by_hand as u64);
    let pages = tr!("sure.n_pages", n = r.pages as u64);
    let potential = r.potential.clone();
    let one = if let [c] = r.changes.as_slice() { from_to(c) } else { None };
    let alone = one.is_some();
    let said = match one {
        Some((from, to)) => tr!("sure.wires_change_from_to", n = n, potential = potential, pages = pages, from = from, to = to),
        None => {
            let parts: Vec<String> = r.changes.iter().map(part_words).collect();
            tr!("sure.wires_change", n = n, potential = potential, pages = pages, parts = parts.join(", "))
        }
    };
    match by_hand {
        0 => said,
        _ if alone => format!("{said} {}", tr!("sure.by_hand_stay", n = by_hand)),
        _ => format!("{said} {}", tr!("sure.by_hand_keep", n = by_hand)),
    }
}

/// The wires that change potential with the ones it is set on: `2 more wires on 1 page change potential too, since they are of
/// the same net: …. 1 keeps what is set by hand.`
fn followed_words(f: &NetFollowed) -> String {
    let more = f.wires.saturating_sub(f.named.len());
    let named = f.named.join(", ");
    let named = if more == 0 { named } else { tr!("sure.and_more", names = named, n = more as u64) };
    let said = tr!("sure.potential_follows", n = f.wires as u64, pages = tr!("sure.n_pages", n = f.pages as u64), wires = named);
    if f.by_hand == 0 { said } else { format!("{said} {}", tr!("sure.by_hand_keep", n = f.by_hand as u64)) }
}

/// What a part was and is, the unit said once; none for the look of the line.
fn from_to(c: &PartChange) -> Option<(String, String)> {
    const MM2: &str = " mm\u{b2}";
    if c.part == WirePart::Look {
        return None;
    }
    let shown =
        |t: &Option<String>| t.as_deref().map_or_else(|| tr!("title_blocks.picture.blank").to_string(), |t| crate::text::label(t).to_string());
    let (from, to) = (shown(&c.from), shown(&c.to));
    let from = from.strip_suffix(MM2).filter(|_| to.ends_with(MM2)).map(str::to_string).unwrap_or(from);
    Some((from, to))
}

/// One part among several: `size from 0.5 to 0.75 mm²`.
fn part_words(c: &PartChange) -> String {
    let Some((from, to)) = from_to(c) else { return tr!("sure.part_look").to_string() };
    match c.part {
        WirePart::WireType => tr!("sure.part_type", from = from, to = to),
        WirePart::Colour => tr!("sure.part_colour", from = from, to = to),
        WirePart::Size | WirePart::Look => tr!("sure.part_size", from = from, to = to),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words for one part, for several, for a blank and for the look.
    #[test]
    fn what_follows_is_said_in_one_sentence() {
        let part = |part, from: Option<&str>, to: Option<&str>| PartChange { part, from: from.map(Into::into), to: to.map(Into::into) };
        let said = |changes: Vec<PartChange>, wires, by_hand| {
            rewired_words(&PotentialRewired { potential: "24V".into(), changes, wires, pages: wires.min(6), by_hand })
        };
        let size = || part(WirePart::Size, Some("0.5 mm\u{b2}"), Some("0.75 mm\u{b2}"));
        assert_eq!(said(vec![size()], 40, 3), "24V: 40 wires on 6 pages change from 0.5 to 0.75 mm\u{b2}. 3 set by hand stay.");
        assert_eq!(said(vec![size()], 1, 0), "24V: 1 wire on 1 page changes from 0.5 to 0.75 mm\u{b2}.");
        let gauge = part(WirePart::Size, Some("0.5 mm\u{b2}"), Some("18 AWG"));
        assert_eq!(said(vec![gauge], 2, 0), "24V: 2 wires on 2 pages change from 0.5 mm\u{b2} to 18 AWG.");
        assert_eq!(said(vec![part(WirePart::Colour, None, Some("BU"))], 2, 0), "24V: 2 wires on 2 pages change from blank to BU.");
        let all = vec![part(WirePart::WireType, Some("Panel wire"), Some("H07V-K")), size(), part(WirePart::Look, None, None)];
        assert_eq!(
            said(all, 40, 3),
            "24V: 40 wires on 6 pages change: wire type from Panel wire to H07V-K, size from 0.5 to 0.75 mm\u{b2}, how the line is drawn. \
             3 keep what is set by hand."
        );
    }
}

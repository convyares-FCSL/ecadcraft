//! What is done to the rows picked in Panels ▸ Manage: the ribbon's **Enclosure**, **Detail** and **Contents** groups, the keys
//! Del and Ctrl+D, and the menus of a location and of a thing in its enclosure. Each acts on its own list; a key is for the list
//! clicked last.
//!
//! An edit is one of the panel's own commands, so one step to undo. Delete on a device takes it off the panel: the device stays in
//! the project. Where a place is needed (Place, Duplicate, Gland plate), the layout page opens with the tool running.

use ecad_electrical::checks::Object;
use ecad_model::PageId;
use ecad_text_macros::tr;
use ecad_widgets::table::MenuItem;
use serde_json::json;

use super::{Item, Row, Thing};
use crate::commands::actions::{self, READ_ONLY};
use crate::commands::ribbon::{ManageRun, PanelsRun, Run, ShellRun};
use crate::error::AppError;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{Tab, keymap};

/// The lists of Panels ▸ Manage a key can be for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ManageList {
    #[default]
    Enclosures,
    Contents,
}

/// A location's menu, in order.
pub(super) const ENCLOSURE_MENU: [ShellRun; 5] = [
    ShellRun::Panels(PanelsRun::Enclosure),
    ShellRun::Panels(PanelsRun::Page),
    ShellRun::Panels(PanelsRun::OnItsPage),
    ShellRun::Manage(ManageRun::Properties),
    ShellRun::DeleteEnclosure,
];

/// The menu of a thing in an enclosure, in order.
pub(super) const CONTENTS_MENU: [ShellRun; 4] = [
    ShellRun::Manage(ManageRun::Place),
    ShellRun::Manage(ManageRun::OnPanel),
    ShellRun::Manage(ManageRun::Duplicate),
    ShellRun::Manage(ManageRun::Delete),
];

fn item(label: &str, why: Option<&str>, key: Option<&str>) -> MenuItem {
    MenuItem { label: label.to_string(), greyed: why.map(str::to_string), key: key.and_then(keymap::first_words) }
}

fn read_only(writable: bool) -> Option<&'static str> {
    (!writable).then(|| crate::text::label(READ_ONLY))
}

/// The menu of location `r`.
pub(super) fn enclosure_menu(r: &Row, writable: bool) -> Vec<MenuItem> {
    let locked = read_only(writable);
    let none = r.enclosure.is_none().then(|| tr!("panels.three_d.pick_a_location_with_an_enclosure"));
    let given = r.enclosure.is_some().then(|| tr!("panels.three_d.this_location_has_an_enclosure_already"));
    let paged = r.page.is_some().then(|| tr!("panels.three_d.this_enclosure_has_its_layout_page"));
    let unpaged = r.page.is_none().then(|| tr!("panels.three_d.pick_an_enclosure_with_a_layout"));
    vec![
        item(tr!("panels.manage.give_an_enclosure"), locked.or(given), None),
        item(tr!("panels.manage.make_its_page"), locked.or(paged), None),
        item(tr!("cables.list.go_to_its_page"), unpaged, None),
        item(tr!("commands.actions.properties"), none, None),
        item(tr!("commands.ribbon.delete_enclosure"), locked.or(none), Some("action.delete")),
    ]
}

/// The menu of `i`, with `several` rows picked.
pub(super) fn contents_menu(i: &Item, several: bool, writable: bool) -> Vec<MenuItem> {
    let can = |run| why_not(i, run, writable).or(several.then(|| tr!("workspace.rows.pick_one_row")));
    let delete = if matches!(i.thing, Some(Thing::Device(_))) { tr!("panels.manage.take_off") } else { tr!("commands.actions.delete") };
    vec![
        item(tr!("panels.manage.place_on_panel"), can(ManageRun::Place), None),
        item(tr!("terminal_strips.menu.go_to_its_panel"), can(ManageRun::OnPanel), None),
        item(tr!("commands.actions.duplicate"), can(ManageRun::Duplicate), Some("action.duplicate")),
        item(delete, can(ManageRun::Delete), Some("action.delete")),
    ]
}

/// Why `run` cannot be done to `i`.
fn why_not(i: &Item, run: ManageRun, writable: bool) -> Option<&'static str> {
    let placed = i.on_face();
    match run {
        ManageRun::OnPanel if !placed => Some(tr!("workspace.rows.not_on_a_panel")),
        ManageRun::OnPanel if i.page.is_none() => Some(tr!("panels.manage.no_page_shows_it")),
        ManageRun::OnPanel => None,
        _ if !writable => read_only(writable),
        ManageRun::Place if placed => Some(tr!("panels.manage.on_the_panel_already")),
        ManageRun::Duplicate | ManageRun::Delete if !placed => Some(tr!("workspace.rows.not_on_a_panel")),
        ManageRun::Duplicate if i.page.is_none() => Some(tr!("panels.manage.no_page_shows_it")),
        _ => None,
    }
}

impl App {
    /// The thing picked in Contents, or what to do first.
    fn content_picked(&self) -> Result<(Thing, &Item), &'static str> {
        let v = &self.shell.panels;
        let mut picked = v.contents_table.selection.keys().iter().filter_map(|k| Some((*k, v.contents.rows.get(k)?)));
        match (picked.next(), picked.next()) {
            (None, _) => Err(tr!("panels.manage.pick_in_contents_first")),
            (Some(one), None) => Ok(one),
            _ => Err(tr!("workspace.rows.pick_one_row")),
        }
    }

    /// Whether a button of Panels ▸ Manage can run now, and why not.
    pub(crate) fn manage_enabled(&mut self, run: ManageRun) -> Result<(), Greyed> {
        self.manage_allowed(run).map_err(Greyed::from)
    }

    fn manage_allowed(&mut self, run: ManageRun) -> Result<(), &'static str> {
        if !self.project_open() {
            return Err(tr!("shell.ribbon.open_a_project"));
        }
        let writable = self.writable();
        let picked = self.shell.panels.picked();
        match run {
            ManageRun::Columns => Ok(()),
            ManageRun::Show(_) | ManageRun::Properties => match picked {
                Some(r) if r.enclosure.is_some() => Ok(()),
                _ => Err(tr!("panels.three_d.pick_a_location_with_an_enclosure")),
            },
            ManageRun::GlandPlate => match picked {
                _ if !writable => Err(crate::text::label(READ_ONLY)),
                Some(r) if r.page.is_some() => Ok(()),
                _ => Err(tr!("panels.three_d.pick_an_enclosure_with_a_layout")),
            },
            ManageRun::Place if picked.is_none_or(|r| r.page.is_none()) => Err(tr!("panels.three_d.pick_an_enclosure_with_a_layout")),
            ManageRun::Place | ManageRun::OnPanel | ManageRun::Duplicate | ManageRun::Delete => {
                let (_, i) = self.content_picked()?;
                why_not(i, run, writable).map_or(Ok(()), Err)
            }
        }
    }

    /// Whether the key of button `run` is for the list clicked last: `None` when it is another list's, else whether it can run.
    pub(crate) fn manage_key(&self, run: Run) -> Option<Result<(), Greyed>> {
        let on = self.shell.panels.focus;
        match run {
            Run::Shell(ShellRun::DeleteEnclosure) => (on == ManageList::Enclosures).then_some(Ok(())),
            Run::Shell(ShellRun::Manage(ManageRun::Duplicate)) if on == ManageList::Enclosures => {
                Some(Err(Greyed::from(tr!("panels.manage.an_enclosure_is_not_duplicated"))))
            }
            Run::Shell(ShellRun::Manage(ManageRun::Duplicate | ManageRun::Delete)) => (on == ManageList::Contents).then_some(Ok(())),
            _ => None,
        }
    }

    /// Run a button of Panels ▸ Manage.
    pub(crate) fn manage_run(&mut self, run: ManageRun) {
        if let Err(why) = self.manage_try(run) {
            self.ribbon.said = Some(why.to_string());
        }
    }

    fn manage_try(&mut self, run: ManageRun) -> Result<(), AppError> {
        let page = self.shell.panels.picked().and_then(|r| r.page.as_ref()).map(|p| p.0);
        match run {
            ManageRun::Show(part) => {
                let shown = &mut self.shell.panels.shown;
                shown.flip(part);
            }
            ManageRun::Columns => self.shell.panels.contents_table.columns_open = true,
            ManageRun::Properties => self.open_card(crate::shell::cards::Card::Device),
            ManageRun::GlandPlate => {
                self.show_in_layout(page)?;
                self.start_command("fittedplate")?;
                let gland = ecad_canvas::Input::Keyword(ecad_engine::panel::GLAND.into());
                self.cad.session.input(gland).map_err(|e| AppError::refused(e.to_string()))?;
            }
            ManageRun::Place | ManageRun::OnPanel | ManageRun::Duplicate | ManageRun::Delete => {
                let (thing, on) = self.content_picked().map(|(k, i)| (k, i.page)).map_err(AppError::refused)?;
                match run {
                    ManageRun::Place => {
                        if let Thing::Device(d) = thing {
                            self.show_in_layout(page)?;
                            self.panel_action(crate::pages::project_panel::Action::PlaceFootprint(d));
                        }
                    }
                    ManageRun::Delete => return self.take_away(thing),
                    _ => {
                        self.show_thing(thing, on)?;
                        if run == ManageRun::Duplicate
                            && let Some(copy) = actions::find("panel.copy")
                        {
                            self.start_tool(copy);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Open layout page `page` in Panels ▸ 2D Layout.
    pub(super) fn show_in_layout(&mut self, page: Option<PageId>) -> Result<(), AppError> {
        let page = page.ok_or_else(|| AppError::refused(tr!("panels.three_d.pick_an_enclosure_with_a_layout")))?;
        self.shell.state.set_tab(Tab::Layout);
        self.show_page(page)
    }

    /// Open `page` with `thing` selected on it.
    fn show_thing(&mut self, thing: Thing, page: Option<PageId>) -> Result<(), AppError> {
        self.show_in_layout(page)?;
        let (Some(p), Some(page)) = (self.project.clone(), page) else { return Ok(()) };
        let of = match thing {
            Thing::Item(i) => Object::PanelItem(i),
            Thing::Device(d) => {
                let rep = self.read_doc(|doc| ecad_electrical::panel::footprint_of(doc, d).map(|f| f.rep)).flatten();
                return rep.map_or(Ok(()), |rep| self.goto_symbol(rep));
            }
        };
        let handles = p.read(&mut self.cad.session, |p, _| ecad_engine::checks::handles_of(p, page, of))?;
        self.cad.session.set_selection(handles);
        Ok(())
    }

    /// Delete a rail, a trunking run, a fitted plate or a cut-out, or take a device off the panel.
    fn take_away(&mut self, thing: Thing) -> Result<(), AppError> {
        let done = match thing {
            Thing::Item(i) => self.run_value("deletepanelitem", json!({"item": i.hex()})),
            Thing::Device(d) => self.run_value("removefootprint", json!({"device": d.hex()})),
        }?;
        self.ribbon.said = done.get("message").and_then(serde_json::Value::as_str).map(str::to_string);
        Ok(())
    }
}

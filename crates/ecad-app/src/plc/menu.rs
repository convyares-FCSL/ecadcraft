//! What can be done to a PLC node or slot as a whole: the same few things in its right-click menu (on its tile in PLC, in the
//! Device browser and in Devices) and in its group on the ribbon, each with the reason why it does not apply now.
//!
//! Update map: a menu asks for the reasons of the device it is open on, and the app reads them after the frame
//! ([`App::tell_plc_menus`]); nothing is read while no menu is open. The ribbon reads what [`super::list::IoView`] keeps.

use std::cell::Cell;

use ecad_electrical::plc::commands::page as rules;
use ecad_electrical::plc::kept::Plc;
use ecad_electrical::plc::node::NodeRef;
use ecad_electrical::plc::{drawn_overview, overview};
use ecad_model::{DeviceId, Document, GenKind, PageId};
use ecad_text_macros::tr;
use ecad_widgets::prim;
use eframe::egui;

use crate::commands::ribbon::RowRun;
use crate::devices::panel::DeviceDo;
use crate::shell::ListsView;
use crate::shell::app::App;
use crate::workspace::rows::Row;

/// The start of the menu items' stable ids (author ids).
pub const MENU: &str = "ecad.plc.menu";

/// What is done to a node or a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlcDo {
    /// Go to the page it is drawn on.
    GoTo,
    Properties,
    /// A slot: ask which slots go on pages. A node: ask for a page of the PLC nodes.
    AddToProject,
    Duplicate,
    Delete,
}

impl PlcDo {
    pub const ALL: [PlcDo; 5] = [PlcDo::GoTo, PlcDo::Properties, PlcDo::AddToProject, PlcDo::Duplicate, PlcDo::Delete];

    pub fn label(self) -> &'static str {
        match self {
            PlcDo::GoTo => tr!("cables.manager.go_to"),
            PlcDo::Properties => tr!("commands.actions.properties"),
            PlcDo::AddToProject => tr!("pages.add_page.add_to_project"),
            PlcDo::Duplicate => tr!("commands.actions.duplicate"),
            PlcDo::Delete => tr!("commands.actions.delete"),
        }
    }

    fn word(self) -> &'static str {
        match self {
            PlcDo::GoTo => "goto",
            PlcDo::Properties => "properties",
            PlcDo::AddToProject => "toproject",
            PlcDo::Duplicate => "duplicate",
            PlcDo::Delete => "delete",
        }
    }
}

/// Whether something can be done now, or why not.
pub type Can = Result<(), &'static str>;

/// What the menus of a view offer: the device one is open on, and what is known of it.
#[derive(Debug, Default)]
pub struct Offered {
    asked: Cell<Option<DeviceId>>,
    known: Option<(DeviceId, [Can; PlcDo::ALL.len()])>,
}

impl Offered {
    /// Whether `what` can be done to `d`, whose menu is open. In the menu's first frame nothing is known yet, and all is offered.
    pub(crate) fn can(&self, d: DeviceId, what: PlcDo) -> Can {
        self.asked.set(Some(d));
        let at = PlcDo::ALL.iter().position(|x| *x == what);
        self.known.filter(|(of, _)| *of == d).zip(at).and_then(|((_, cans), i)| cans.get(i).copied()).unwrap_or(Ok(()))
    }

    /// The right-click menu of `resp`, the tile of `d`; what was chosen.
    pub(crate) fn menu(&self, resp: &egui::Response, d: DeviceId) -> Option<PlcDo> {
        let mut chosen = None;
        crate::pages::project_panel::menu_of(resp, |ui| {
            for what in PlcDo::ALL {
                if matches!(what, PlcDo::AddToProject | PlcDo::Duplicate) {
                    ui.separator();
                }
                if item(ui, what, self.can(d, what)) {
                    chosen = Some(what);
                }
            }
        });
        chosen
    }
}

/// One line of a menu, greyed with its reason; whether it was chosen, which closes the menu.
pub(crate) fn item(ui: &mut egui::Ui, what: PlcDo, can: Can) -> bool {
    let r = ui.add_enabled(can.is_ok(), egui::Button::new(what.label()));
    prim::author_id(&r, &format!("{MENU}.{}", what.word()));
    let r = if let Err(why) = can { r.on_disabled_hover_text(why) } else { r };
    if r.clicked() {
        ui.close();
    }
    r.clicked()
}

/// The first page of the PLC nodes in the book.
pub(crate) fn nodes_page(doc: &Document) -> Option<PageId> {
    doc.page_order().iter().copied().find(|p| ecad_electrical::pages::generated::kind_of(doc, *p) == Some(GenKind::PlcNodes))
}

/// The page to go to for node `n`: that of its overview, else that of the PLC nodes, else its first drawn slot's.
pub(crate) fn node_page(doc: &Document, n: DeviceId) -> Option<PageId> {
    let of_slot = || doc.plc_slots(n).find_map(|s| overview::pages_of(doc, s).first().copied());
    drawn_overview::pages_of(doc, n).first().copied().or_else(|| nodes_page(doc)).or_else(of_slot)
}

/// Whether a slot of `slots` has something left to draw.
pub(crate) fn any_left(doc: &Document, slots: &[DeviceId]) -> bool {
    slots.iter().any(|c| rules::left_of(doc, *c).is_some())
}

/// The slots listed with slot `c`: those of its node, or those in no node.
pub(crate) fn beside(plc: &Plc, c: DeviceId) -> Vec<DeviceId> {
    let Some(of) = plc.slots.get(&c) else { return Vec::new() };
    let chip = match of.node {
        NodeRef::Node(r) => overview::Chip::Node(r, String::new()),
        _ => overview::Chip::NoNode(0),
    };
    overview::chip_slots(plc, &chip)
}

impl App {
    /// The nodes or slots an action on `d` takes: those picked in the list shown when `d` is one of them, else `d`.
    pub(crate) fn picked_with(&self, d: DeviceId) -> Vec<DeviceId> {
        let picked: Vec<DeviceId> = match self.table_shown() {
            Some(ListsView::Plc) => self.dialogs.reports.as_ref().map(|r| r.io.picked_slots()).unwrap_or_default(),
            Some(ListsView::Devices) => {
                let t = &self.panel.devices.table;
                t.selection.in_order(&t.view.visible_keys())
            }
            _ => Vec::new(),
        };
        if picked.contains(&d) { picked } else { vec![d] }
    }

    /// The rows Duplicate and Delete of `d` act on.
    pub(crate) fn plc_rows(&self, d: DeviceId) -> Vec<Row> {
        self.picked_with(d).into_iter().map(Row::Device).collect()
    }

    /// Whether `what` can be done to node or slot `d`, or why not.
    fn plc_can(&mut self, d: DeviceId, what: PlcDo) -> Can {
        match what {
            PlcDo::Properties => return Ok(()),
            PlcDo::GoTo => {
                let (node, page) = self.read_doc(|doc| (is_node(doc, d), page_of(doc, d))).unwrap_or_default();
                return page.map(|_| ()).ok_or(not_drawn(node));
            }
            _ if !self.writable() => return Err(crate::text::label(crate::commands::actions::READ_ONLY)),
            PlcDo::AddToProject => {}
            PlcDo::Duplicate => return self.rows_edit_allowed(RowRun::Duplicate, &self.plc_rows(d)),
            PlcDo::Delete => return self.rows_edit_allowed(RowRun::Delete, &self.plc_rows(d)),
        }
        let Some(p) = self.project.clone() else { return Err(tr!("shell.ribbon.open_a_project")) };
        let left = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            is_node(doc, d) || any_left(doc, &beside(p.derived().plc(doc), d))
        });
        if left.unwrap_or(false) { Ok(()) } else { Err(tr!("plc.add_slots.nothing_left")) }
    }

    /// Read what the menus open now asked for.
    pub(crate) fn tell_plc_menus(&mut self) {
        let asked = self.dialogs.reports.as_ref().and_then(|r| r.io.offered.asked.take());
        if let Some(d) = asked {
            let known = Some((d, PlcDo::ALL.map(|what| self.plc_can(d, what))));
            if let Some(r) = self.dialogs.reports.as_mut() {
                r.io.offered.known = known;
            }
        }
        if let Some(d) = self.panel.devices.source.offered.asked.take() {
            self.panel.devices.source.offered.known = Some((d, PlcDo::ALL.map(|what| self.plc_can(d, what))));
        }
    }

    /// Whether the ribbon's `what` of the node in view (`node`), or of the slots picked, can run now.
    pub(crate) fn plc_ribbon_can(&mut self, node: bool, what: PlcDo) -> Can {
        // The page of the PLC nodes is of them all: none need be in view.
        if node && what == PlcDo::AddToProject {
            return if self.writable() { Ok(()) } else { Err(crate::text::label(crate::commands::actions::READ_ONLY)) };
        }
        let io = self.dialogs.reports.as_ref().map(|r| &r.io);
        let of = io.and_then(|io| if node { io.node() } else { io.selected_slot() });
        let Some(d) = of else {
            return Err(if node { tr!("plc.addresses.pick_a_node_first") } else { tr!("shell.ribbon.pick_a_slot_first") });
        };
        let page = io.is_some_and(|io| if node { io.node_page.is_some() } else { io.slot_page().is_some() });
        let left = io.is_some_and(|io| io.any_left);
        match what {
            PlcDo::GoTo if !page => Err(not_drawn(node)),
            PlcDo::GoTo => Ok(()),
            PlcDo::AddToProject if self.writable() && !left => Err(tr!("plc.add_slots.nothing_left")),
            PlcDo::AddToProject if self.writable() => Ok(()),
            _ => self.plc_can(d, what),
        }
    }

    /// The ribbon's `what`, of the node in view (`node`) or of the slots picked.
    pub(crate) fn plc_ribbon_do(&mut self, node: bool, what: PlcDo) {
        if node && what == PlcDo::AddToProject {
            return self.add_nodes_page();
        }
        let io = self.dialogs.reports.as_ref().map(|r| &r.io);
        if let Some(d) = io.and_then(|io| if node { io.node() } else { io.selected_slot() }) {
            self.plc_do(d, what);
        }
    }

    /// Do `what` to node or slot `d`, or to those picked with it.
    pub(crate) fn plc_do(&mut self, d: DeviceId, what: PlcDo) {
        match what {
            PlcDo::GoTo => {
                let (node, page) = self.read_doc(|doc| (is_node(doc, d), page_of(doc, d))).unwrap_or_default();
                if let Some(page) = page {
                    self.go_to_plc(page, (!node).then_some(d));
                }
            }
            PlcDo::Properties => match self.table_shown() {
                Some(ListsView::Plc) => self.open_inspector(),
                Some(ListsView::Devices) => {
                    self.panel.devices.selected = Some(d);
                    self.open_inspector();
                }
                _ => self.device_do(d, DeviceDo::Properties),
            },
            PlcDo::AddToProject => {
                if self.read_doc(|doc| is_node(doc, d)).unwrap_or(false) {
                    self.add_nodes_page();
                } else {
                    self.ask_add_slots(d);
                }
            }
            PlcDo::Duplicate => self.duplicate_rows(&self.plc_rows(d)),
            PlcDo::Delete => self.delete_rows(&self.plc_rows(d)),
        }
    }

    /// Ask for a page of the PLC nodes, which is shown once it is made.
    fn add_nodes_page(&mut self) {
        self.open_add_page(ListsView::Plc);
        if let Some(asked) = self.dialogs.add_page.as_mut() {
            asked.then_go = true;
        }
    }

    /// Show `page`, at the drawing of `slot` on it, and leave the list.
    pub(crate) fn go_to_plc(&mut self, page: PageId, slot: Option<DeviceId>) {
        self.plc_action(crate::workspace::ListAction::GoToSlot(page, slot));
        self.leave_list();
    }
}

fn is_node(doc: &Document, d: DeviceId) -> bool {
    doc.devices().get(&d).is_some_and(|x| x.device_type.is_collection())
}

/// The page to go to for node or slot `d`.
fn page_of(doc: &Document, d: DeviceId) -> Option<PageId> {
    if is_node(doc, d) { node_page(doc, d) } else { overview::pages_of(doc, d).first().copied() }
}

fn not_drawn(node: bool) -> &'static str {
    if node { tr!("plc.menu.node_on_no_page") } else { tr!("workspace.rows.device_not_drawn") }
}

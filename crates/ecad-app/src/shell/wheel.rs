//! The wheel in the window: a right-click on the page while no tool runs
//! classifies what is under the cursor (`ecad_engine::pointer::kind`) and opens that kind's
//! wheel there; a right-click on a page row in the Pages tab opens the page row's wheel. Choosing
//! a slot runs its action ([`crate::shell::app::App::run_action`]), the same path the tool strip, the keys and
//! Ctrl+Space use.
//!
//! While a tool runs, a right-click is Enter (it finishes the step) and opens
//! no wheel. Over Lists, Library and Publish the page is hidden and does not answer.
//!
//! Update map: the wheel reads the object's kind and each slot's `enabled` once, when it opens;
//! nothing while it is closed.

use crate::AppError;
use crate::commands::actions::{self, Action, App, Choices, Context, Enabled, IdOf, Params};
use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_electrical::panel::run_part;
use ecad_electrical::symbols::lock::{Locksymbols, LocksymbolsParams};
use ecad_electrical::wires::commands::nets::{Net, NetParams, Wiresettings, WiresettingsParams};
use ecad_engine::cables::commands::{CableviewParams, ViewParam};
use ecad_engine::pointer::kind::{self, Target};
use ecad_model::connectivity::wiring::LabelForm;
use ecad_model::objects::devices::TerminalNumbering;
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::objects::panel_labels::{LabelKey, LabelShows, Labelled};
use ecad_model::{PageId, Subject};
use ecad_text_macros::tr;
use ecad_widgets::wheel::{Event, Row, SlotSpec, Wheel};
use eframe::egui;
use serde_json::{Value, json};

use crate::shell::{LeftTab, ListsView, Workspace};

/// What the wheel of a wire in a cable has where one in none has **Add to cable**.
const TAKE_OFF: &str = "wire.takeoffcable";

/// The open wheel: its widget state, the object and its eight slots.
#[derive(Debug, Clone)]
pub struct Open {
    pub widget: Wheel,
    pub target: Target,
    pub slots: [Option<&'static Action>; 8],
    pub specs: [Option<SlotSpec>; 8],
    /// Each slot's list.
    pub lists: [Listed; 8],
    /// The actions of each slot's list, where its rows are actions of their own ([`actions::ALSO`]).
    pub also: [Vec<&'static Action>; 8],
    /// How many times the project was read to open it (once; the update map).
    pub reads: u64,
}

/// A slot's short list: its rows and what they pass.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    rows: Vec<Row>,
    /// What each row passes.
    pub values: Vec<Value>,
    /// What each of a row's own rows passes ([`Row::more`]).
    more: Vec<Vec<Value>>,
}

/// A refusal: what was refused, why, and where (for **Show it**).
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub what: String,
    pub why: String,
    pub page: Option<PageId>,
    pub at: Option<[f64; 2]>,
    /// Refused by the window or a command run from it; a running tool's echoed line is not marked.
    pub refused: bool,
}

/// Whether `t` is a device or an item of a panel layout page, drawn from its record.
fn is_on_panel(t: &Target) -> bool {
    matches!(t.kind, ObjectKind::Footprint | ObjectKind::PanelItem)
}

/// What `a` is for something a panel layout draws from its records (`drawn`): its own Move or Rotate; any other edit of the
/// drawing is refused. Every other object, and every other action, keeps `a`.
fn of_the_panel(a: &'static Action, drawn: bool) -> Result<&'static Action, AppError> {
    let own = match a.id {
        "edit.move" if drawn => "panel.move",
        "edit.rotate" if drawn => "panel.rotate",
        "edit.mirror" | "edit.mirror_y" | "edit.delete" | "edit.duplicate" if drawn => {
            return Err(AppError::refused(ecad_electrical::panel::PANEL_DERIVED));
        }
        _ => return Ok(a),
    };
    Ok(actions::find(own).unwrap_or(a))
}

impl crate::shell::app::App {
    /// The project takes writes now (open, not read only, no revision shown).
    /// A drawing with no ECAD project always takes writes.
    pub fn writable(&mut self) -> bool {
        if self.project.is_none() {
            return true;
        }
        let h = self.header();
        h.name.is_some() && !h.read_only && self.panel.revision.is_none()
    }

    /// Whether the wheel is open, and on what (tests).
    pub fn wheel_target(&self) -> Option<&Target> {
        self.shell.tools.wheel.as_ref().map(|w| &w.target)
    }

    /// The wheel's and intent line's part of the main view, each frame after the page: open the wheel on a right
    /// press over the page while no tool runs, draw it and act on it; then the tool card and the intent line.
    pub(crate) fn wheel_frame(&mut self, ui: &mut egui::Ui) {
        // The page view reports an idle right-click too; the press below is what opens the wheel.
        let _ = self.cad.take_secondary_click();
        let ctx = ui.ctx().clone();
        self.search_ran();
        let idle = self.cad.session.running.is_none() && !self.shell.tools.was_running;
        let press = ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary).then(|| i.pointer.interact_pos()).flatten());
        if let Some(at) = press
            && idle
            && !self.simulation_shown()
            && self.shell.tools.wheel.is_none()
            && self.over_shown_page(&ctx, at)
        {
            let cursor = self.cad.canvas.xf.map_or(self.cad.session.cursor, |xf| xf.to_world(at));
            self.pick_line(at);
            match kind::under_cursor(&self.cad.session, cursor) {
                Ok(target) => self.open_wheel(at, target, true),
                Err(why) => self.refuse("Wheel", why.to_string(), None),
            }
        }
        self.show_wheel(&ctx);
        self.tool_card_frame(ui);
        self.intent_frame(ui);
        self.shell.tools.was_running = self.cad.session.running.is_some();
    }

    /// A page or action Ctrl+Space picked: show the page, or run the action on the selection (or
    /// start its tool).
    fn search_ran(&mut self) {
        let Some(pick) = self.search.ran.take() else { return };
        // A tool works on the page shown; with none shown, or where nothing is drawn, on the one Draw goes to.
        let is_page = matches!(pick, crate::library::search::Pick::Page(_));
        // One of Simulation's own goes there itself.
        let is_simulation = matches!(pick, crate::library::search::Pick::Action(id) if actions::find(id).is_some_and(|a| matches!(a.params, Params::App(App::Simulation(_)))));
        if !is_simulation && (!self.page_in_main() || (self.simulation_shown() && !is_page)) {
            self.set_workspace(Workspace::Draw);
        }
        match pick {
            crate::library::search::Pick::Page(pg) => {
                self.shell.restore_view = true;
                let _ = self.show_page(pg);
            }
            crate::library::search::Pick::Action(id) => {
                let Some(a) = actions::find(id) else { return };
                let target = self.target_from_selection();
                if let Err(why) = self.run_action(a, target.as_ref(), None) {
                    self.refuse(crate::text::label(a.label), why.to_string(), target.as_ref());
                }
            }
            crate::library::search::Pick::Project(key) => self.place_project_symbol(&key),
            crate::library::search::Pick::Symbol(_)
            | crate::library::search::Pick::Device(_)
            | crate::library::search::Pick::Next(_)
            | crate::library::search::Pick::Contact(..) => {}
        }
    }

    /// Open the wheel at screen point `at` for `target` (`held`: a right press opened it).
    pub fn open_wheel(&mut self, at: egui::Pos2, target: Target, held: bool) {
        let mut slots = actions::wheel_for(&target);
        // A wire in a cable has the way off it where one in none has **Add to cable**.
        let in_cable = self.in_a_cable(&target);
        let to_cable = |a: &&'static Action| a.command == "cableadd";
        if in_cable.is_some()
            && let Some(slot) = slots.iter_mut().find(|s| s.as_ref().is_some_and(to_cable))
        {
            *slot = actions::find(TAKE_OFF);
        }
        // Only a line of a report page has a row to go to.
        if self.page_lines.picked().is_none() {
            slots.iter_mut().filter(|s| s.is_some_and(|a| a.id == "page.linerow")).for_each(|s| *s = None);
        }
        // A number is offered what it is not, and a hidden text to be shown.
        let form = slots.iter().flatten().any(|a| a.id == "wire.inline").then(|| self.number_form(Some(&target)));
        if form.flatten() == Some(LabelForm::Inline) {
            for slot in slots.iter_mut().filter(|s| s.is_some_and(|a| a.id == "wire.inline")) {
                *slot = actions::find("wire.above");
            }
        }
        // A terminal is offered what it does not do now; a pin of a connector has no numbering of its own.
        if let Some(slot) = slots.iter_mut().find(|s| s.is_some_and(|a| a.id == "terminal_block.newnumber")) {
            *slot = match self.numbering_at(&target) {
                Some((_, _, TerminalNumbering::PassThrough)) => *slot,
                Some((_, _, TerminalNumbering::NewNumber)) => actions::find("terminal_block.onenumber"),
                None => None,
            };
        }
        // What a panel item has of a length, a size and a part.
        if let Some(kind) = self.panel_item(&target) {
            for slot in &mut slots {
                *slot = match (slot.map(|a| a.id), &kind) {
                    (Some("panelitem.editlength"), PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. }) => {
                        actions::find("panelitem.editsize")
                    }
                    // A busbar is a device, where the devices it lies across are.
                    (Some("panelitem.editlength"), PanelItemKind::Busbar { .. }) => actions::find("footprint.edittag"),
                    (Some("panelitem.drilling"), PanelItemKind::Busbar { .. }) => actions::find("footprint.goto"),
                    (Some("panelitem.row"), PanelItemKind::Busbar { .. }) => actions::find("device.row"),
                    (Some("panel.move" | "panel.rotate"), PanelItemKind::Busbar { .. }) => None,
                    (Some("panelitem.editlength"), PanelItemKind::Dimension { .. }) => None,
                    // These two are not copied: a busbar goes with its devices, a dimension with what it measures.
                    (Some("panel.copy"), PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. }) => None,
                    (Some("panelitem.row"), k) if run_part(k).is_none() => None,
                    (Some("panelitem.drilling"), k) if !matches!(k, PanelItemKind::FittedPlate { .. }) => None,
                    _ => *slot,
                };
            }
        }
        if self.is_text_switched_off(&target) {
            for slot in slots.iter_mut().filter(|s| s.is_some_and(|a| a.id == "text.hide")) {
                *slot = actions::find("text.show");
            }
        }
        let writable = self.writable();
        let cx = Context { target: Some(&target), writable };
        let mut specs: [Option<SlotSpec>; 8] = Default::default();
        let mut lists: [Listed; 8] = Default::default();
        let mut also: [Vec<&'static Action>; 8] = Default::default();
        for (i, a) in slots.iter().enumerate() {
            let Some(a) = a else { continue };
            let mut spec = SlotSpec::new(crate::text::label(a.label), a.icon);
            if let Enabled::Greyed { why, next } = (a.enabled)(&cx) {
                spec.greyed = Some(why);
                spec.next = next.and_then(actions::find).map(|n| crate::text::label(n.label).to_string());
            } else if a.id == TAKE_OFF {
                spec.greyed = in_cable.clone().flatten();
            } else if a.id == "footprint.closeup" && self.rail_under(&target).is_none() {
                spec.greyed = Some(tr!("shell.wheel.on_no_rail", name = target.name.to_string()));
            } else if a.id == "wire.inline" && form == Some(None) {
                spec.greyed = Some(tr!("wires.numbers.no_number_here").to_string());
            } else if let Params::Choose(c) | Params::IdOrChoose(_, c) = a.params {
                let list = self.choices(c, &target);
                spec.quick = matches!(a.params, Params::IdOrChoose(..));
                spec.list = (!list.rows.is_empty()).then(|| list.rows.clone());
                if let Some(l) = lists.get_mut(i) {
                    *l = list;
                }
            } else if let Some((_, ids)) = actions::ALSO.iter().find(|(id, _)| *id == a.id) {
                let rows = self.apply_to(ids, &target);
                spec.quick = true;
                spec.list = (!rows.is_empty()).then(|| rows.iter().map(|a| Row::from(crate::text::label(a.label).to_string())).collect());
                if let Some(x) = also.get_mut(i) {
                    *x = rows;
                }
            }
            if let Some(s) = specs.get_mut(i) {
                *s = Some(spec);
            }
        }
        self.shell.tools.flyout = None;
        let pressed = held.then_some(at);
        // Kept inside the window, so every slot can be reached (a page row's wheel opens near the
        // window's left edge).
        let at = match self.shell.slots {
            Some(sl) => {
                let m = ecad_widgets::tokens::wheel::OUTER_RADIUS + ecad_widgets::tokens::space::XXL;
                let (x0, x1) = (sl.ribbon.left() + m, (sl.ribbon.right() - m).max(sl.ribbon.left() + m));
                let (y0, y1) = (
                    // Two lines stand over the ring: the object's name and the top slot's.
                    sl.ribbon.bottom() + m + ecad_widgets::tokens::space::XXL + ecad_widgets::tokens::space::M,
                    (sl.status.top() - m - 2.0 * ecad_widgets::tokens::space::XXL).max(sl.ribbon.bottom() + m),
                );
                egui::pos2(at.x.clamp(x0, x1), at.y.clamp(y0.min(y1), y1))
            }
            None => at,
        };
        self.shell.tools.wheel = Some(Open { widget: Wheel::new(at, pressed), target, slots, specs, lists, also, reads: 1 });
    }

    /// Those of the actions `ids` that can be done to `target`: a main symbol only from an additional one, a pin's name only
    /// on a connector pin, a strip position only from a fuse terminal of its own.
    fn apply_to(&mut self, ids: &[&str], target: &Target) -> Vec<&'static Action> {
        let writable = self.writable();
        let open = ids.iter().filter_map(|id| actions::find(id)).filter(|a| (a.enabled)(&Context { target: Some(target), writable }) == Enabled::Ok);
        let locked: Vec<bool> = if ids.contains(&"symbol.lock") { self.symbols_of(target).into_values().collect() } else { Vec::new() };
        let own_form = ids.contains(&"wire.formassetting") && self.numbers_have_their_own_form(target);
        let Some(p) = self.project.clone() else { return Vec::new() };
        p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let rep = target.representation.and_then(|r| doc.representations().get(&r));
            let labelled = |shows| {
                let of = target.representation.map(Labelled::Footprint).zip(target.page.and_then(|page| doc.pages().get(&page)));
                of.is_some_and(|(of, page)| page.panel_labels.shown(LabelKey { of, shows }).is_some())
            };
            open.filter(|a| match a.id {
                "device.mainsymbol" => rep.is_some_and(|r| r.role.part() == Some(ecad_model::PartRole::Additional)),
                "component.addpoint" => target.drawn,
                "device.linksymbols" => rep.is_some_and(|r| r.form == ecad_model::Form::Symbol),
                "connector.renamepin" => pin_of(doc, target).is_some(),
                // Whichever its number is not.
                "wire.fix" | "wire.free" => target.conductor.is_some_and(|w| {
                    let n = ecad_electrical::wires::commands::wires::numbers(doc, Some(&[w].into()));
                    if a.id == "wire.fix" { n.fixed == 0 && ecad_model::connectivity::wiring::wire_number(doc, w).is_some() } else { n.fixed > 0 }
                }),
                "wire.formassetting" => own_form,
                // Only what would change: a symbol locked already is unlocked.
                "symbol.lock" => locked.contains(&false),
                "symbol.unlock" => locked.contains(&true),
                // Whichever is not so now.
                "footprint.showtag" => !labelled(LabelShows::Tag),
                "footprint.hidetag" => labelled(LabelShows::Tag),
                "footprint.showbomref" => !labelled(LabelShows::BomRef),
                "footprint.hidebomref" => labelled(LabelShows::BomRef),
                // Several objects have it on a slot of its own.
                "edit.duplicate" => target.kind == ObjectKind::Device,
                // A wire's number has it on a slot of its own.
                "text.align" => target.kind == ObjectKind::Wire,
                // One wire's number has it on its own wheel.
                "text.aligntool" => target.wires,
                "text.reset" => matches!(target.kind, ObjectKind::Text | ObjectKind::Reference) && !target.free_text,
                "wire.numberagain" => target.kind == ObjectKind::Text,
                "edit.move" | "edit.grab" => target.kind != ObjectKind::Text,
                "wire.copynumberhere" => target.kind == ObjectKind::Wire,
                "edit.scoot" => !target.free_text && target.kind != ObjectKind::Aid && rep.is_none_or(ecad_electrical::wires::scoot::stands_on_wires),
                "terminal_block.toposition" => {
                    target.component.is_some_and(|c| ecad_electrical::terminal_strips::fuse_terminal_block_of(doc, c).is_some())
                }
                _ => true,
            })
            .collect()
        })
        .unwrap_or_default()
    }

    /// The panel item of `target`.
    fn panel_item(&mut self, target: &Target) -> Option<PanelItemKind> {
        let (item, p) = target.panel_item.zip(self.project.clone())?;
        p.read(&mut self.cad.session, |p, _| p.ledger.document().panel_items().get(&item).map(|i| i.kind.clone())).ok().flatten()
    }

    /// The rail the device of `target` stands on.
    fn rail_under(&mut self, target: &Target) -> Option<ecad_model::PanelItemId> {
        let (rep, p) = target.representation.zip(self.project.clone())?;
        let rail = p.read(&mut self.cad.session, |p, _| match &p.ledger.document().representations().get(&rep)?.form {
            ecad_model::Form::Footprint(place) => place.rail,
            _ => None,
        });
        rail.ok().flatten()
    }

    /// The strip and the label of the terminal of `target`, and how it numbers the wires through it.
    fn numbering_at(&mut self, target: &Target) -> Option<(ecad_model::DeviceId, String, TerminalNumbering)> {
        let p = self.project.clone()?;
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let (strip, point) = terminal_clicked(doc, target)?;
            let label = ecad_electrical::terminal_strips::terminal_blocks::position_label(doc, point);
            let plan =
                ecad_electrical::terminal_strips::strip_of(doc, strip).filter(|_| ecad_electrical::connectors::connector_of(doc, strip).is_none())?;
            Some((strip, label.clone(), plan.numbering_of(&label)))
        });
        read.ok().flatten()
    }

    /// Whether `target` is a hidden text, drawn while hidden texts are shown.
    fn is_text_switched_off(&self, target: &Target) -> bool {
        let layer = |h| self.cad.session.doc().ok().and_then(|d| d.entity(h)).map(|e| e.common.layer.as_str());
        target.kind == ObjectKind::Text && target.handles.first().and_then(|h| layer(*h)) == Some(ecad_engine::styles::draw::HIDDEN_LAYER)
    }

    /// Show `page` (else the page open) with nothing selected, and its properties.
    pub(crate) fn show_page_properties(&mut self, page: Option<PageId>) -> Result<(), AppError> {
        if let Some(pg) = page
            && (self.panel.active != Some(pg) || self.shell.no_page)
        {
            self.pick_page(pg)?;
        }
        self.cad.session.set_selection(Vec::new());
        self.open_properties();
        Ok(())
    }

    /// The wheel of a page's button in the bottom bar.
    pub fn open_page_wheel(&mut self, page: PageId, at: egui::Pos2) {
        let name = self
            .panel
            .rows()
            .iter()
            .find(|r| r.id == page)
            .map_or_else(|| "page".to_string(), |r| tr!("shell.wheel.page_number", number = r.number.to_string()));
        let mut t = Target::new(ObjectKind::PageRow, [0.0, 0.0], name);
        t.page = Some(page);
        self.open_wheel(at, t, false);
    }

    /// The wire of `target` is in a cable; and why it can't come off it, if it can't.
    fn in_a_cable(&mut self, target: &Target) -> Option<Option<String>> {
        let w = target.conductor?;
        let p = self.project.clone()?;
        let state = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            (!doc.cables_of(w).is_empty()).then(|| ecad_electrical::cables::commands::take_off::kept_by(doc, w))
        });
        state.ok().flatten()
    }

    /// The project's cables as rows (tag, type, spare cores), those planned at this page's location first; one with
    /// no core to take is greyed.
    /// Each opens its spare cores.
    fn cable_rows(&mut self, target: &Target) -> Listed {
        let (Some(p), Some(page)) = (self.project.clone(), target.page.or(self.panel.active)) else { return Default::default() };
        let items =
            p.read(&mut self.cad.session, |p, _| ecad_electrical::cables::commands::cables::picker(p.ledger.document(), page)).unwrap_or_default();
        // Each core as `core 3  BN`; a core named by its colour once.
        let core = |(label, colour): &(String, Option<String>)| {
            let name = tr!("shell.wheel.core", core = label.clone());
            match colour.as_ref().filter(|c| !c.eq_ignore_ascii_case(label)) {
                Some(c) => format!("{name}  {c}"),
                None => name,
            }
        };
        let row = |i: &ecad_electrical::cables::commands::cables::PickItem| {
            let cable = i.kind.as_ref().map_or_else(|| i.tag.clone(), |k| format!("{}  {k}", i.tag));
            let spare = match i.spare {
                Some(n) => tr!("shell.wheel.n_spare", count = n.to_string()),
                None => tr!("shell.wheel.cores_not_set").to_string(),
            };
            Row {
                label: tr!("shell.wheel.cable_and_spare", cable = cable, spare = spare),
                greyed: match i.spare {
                    Some(0) => Some(tr!("shell.wheel.no_spare_core", tag = i.tag.clone())),
                    Some(_) if i.cores.is_empty() => Some(tr!("shell.wheel.only_marked_spare", tag = i.tag.clone())),
                    _ => None,
                },
                more: i.cores.iter().map(core).collect(),
            }
        };
        Listed {
            rows: items.iter().map(row).collect(),
            values: items.iter().map(|i| json!({"cable": i.cable.hex()})).collect(),
            more: items.iter().map(|i| i.cores.iter().map(|(c, _)| json!({"cable": i.cable.hex(), "cores": [c]})).collect()).collect(),
        }
    }

    /// The list of a slot on `target`: its rows and the values they pass.
    fn choices(&mut self, c: Choices, target: &Target) -> Listed {
        let (names, values): (Vec<String>, Vec<Value>) = match c {
            Choices::Cables => return self.cable_rows(target),
            Choices::Potentials => {
                let mut names: Vec<String> = self
                    .call::<Wiresettings>(WiresettingsParams::default())
                    .map(|w| w.potentials.into_iter().map(|p| p.name.to_string()).collect())
                    .unwrap_or_default();
                names.truncate(ecad_widgets::wheel::MAX_LIST - 1);
                let mut vals: Vec<Value> = names.iter().map(|n| Value::String(n.clone())).collect();
                names.push(tr!("cables.editor.none").into());
                vals.push(Value::Null);
                (names, vals)
            }
            Choices::Anchors => {
                let anchors = <ecad_model::Compass8 as ecad_model::Word>::ALL;
                let names = anchors.iter().map(|c| ecad_model::Word::word(*c).to_ascii_uppercase()).collect();
                let vals = anchors.iter().map(|c| Value::String(ecad_model::Word::word(*c).to_string())).collect();
                (names, vals)
            }
            Choices::ArrowHeads => {
                let p = self.project.clone();
                let all =
                    p.and_then(|p| p.read(&mut self.cad.session, |p, _| ecad_electrical::continuations::arrow_symbols(p.ledger.document())).ok());
                let all = all.unwrap_or_default().into_iter().take(ecad_widgets::wheel::MAX_LIST);
                all.map(|(name, key)| (crate::text::label(&name).to_string(), Value::String(key))).unzip()
            }
            Choices::CableViews => {
                let views = [ViewParam::Traditional, ViewParam::Fan, ViewParam::Text];
                let names = views.iter().map(|v| view_label(*v)).collect();
                let vals = views.iter().map(|v| serde_json::to_value(v).unwrap_or(Value::Null)).collect();
                (names, vals)
            }
        };
        Listed { rows: names.into_iter().map(Row::from).collect(), values, more: Vec::new() }
    }

    /// Esc closes an open wheel before any panel, the shell's keys or the command line reads
    /// it, so it ends nothing else.
    pub(crate) fn wheel_escape(&mut self, ctx: &egui::Context) {
        if self.shell.tools.wheel.is_some() && crate::shell::keys::take_escape(ctx) {
            self.shell.tools.wheel = None;
        }
    }

    fn show_wheel(&mut self, ctx: &egui::Context) {
        let Some(open) = self.shell.tools.wheel.as_mut() else { return };
        let ev = ecad_widgets::wheel::show(ctx, &mut open.widget, &open.target.name, &open.specs);
        let (slots, target, lists, also) = (open.slots, open.target.clone(), open.lists.clone(), open.also.clone());
        let run = |t: &mut crate::shell::app::App, a: Option<&'static Action>, choice: Option<Value>| {
            t.shell.tools.wheel = None;
            if let Some(a) = a
                && let Err(why) = t.run_action(a, Some(&target), choice)
            {
                t.refuse(crate::text::label(a.label), why.to_string(), Some(&target));
            }
        };
        match ev {
            Event::None => {}
            Event::Cancel => self.shell.tools.wheel = None,
            Event::Run(i) => run(self, slots.get(i).copied().flatten(), None),
            Event::Choose(i, j) if also.get(i).is_some_and(|l| !l.is_empty()) => run(self, also.get(i).and_then(|l| l.get(j)).copied(), None),
            Event::Choose(i, j) => {
                let v = lists.get(i).and_then(|l| l.values.get(j)).cloned();
                run(self, slots.get(i).copied().flatten(), v);
            }
            Event::ChooseMore(i, j, k) => {
                let v = lists.get(i).and_then(|l| l.more.get(j)?.get(k)).cloned();
                run(self, slots.get(i).copied().flatten(), v);
            }
            Event::Next(i) => {
                let cx = Context { target: Some(&target), writable: true };
                let next = slots.get(i).copied().flatten().and_then(|a| match (a.enabled)(&cx) {
                    Enabled::Greyed { next, .. } => next.and_then(actions::find),
                    Enabled::Ok => None,
                });
                run(self, next, None);
            }
        }
    }

    /// Note a refusal for the intent line (and the command history).
    pub fn refuse(&mut self, what: &str, why: String, target: Option<&Target>) {
        self.cad.session.echo(format!("{what}: {why}"));
        self.note_error(None, &why);
        self.shell.tools.intent.refusal =
            Some(Refusal { what: what.to_string(), why, page: target.and_then(|t| t.page), at: target.map(|t| t.at), refused: true });
    }

    /// The object the selection names, for an action run from a key or Ctrl+Space: classified at
    /// its first handle (as if the wheel opened there).
    pub fn target_from_selection(&mut self) -> Option<Target> {
        let sel = self.cad.session.selection();
        let first = *sel.first()?;
        let uid = self.cad.session.state().ok()?.uid;
        let cursor = self.cad.session.cursor;
        let on = self.cad.session.doc().ok().and_then(|d| d.entity(first).and_then(|e| e.kind.grips().first().copied())).unwrap_or(cursor);
        let p = self.project.clone()?;
        let mut t = p.read(&mut self.cad.session, |p, _| kind::classify(p, uid, cursor, 0.0, Some(first), &sel, false)).ok()?;
        // A point on the object, for a form that asks for a click on it.
        t.at = [on.x, on.y];
        Some(t)
    }

    /// The cable `t` names: its own (a slash, a fan, a reference), else the cable a wire of it is a core of (a cable
    /// drawn as text has no slash: its cores stand for it).
    fn cable_of(&mut self, t: &Target) -> Option<ecad_model::CableId> {
        if let Some(k) = t.cable {
            return Some(k);
        }
        let w = t.conductor?;
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| p.ledger.document().cables_of(w).first().copied()).ok().flatten()
    }

    /// The symbol whose tag or label is `t`'s first object, if it is one.
    fn symbol_of_text(&mut self, t: &Target) -> Option<ecad_model::RepresentationId> {
        self.symbol_of_tag(*t.handles.first()?)
    }

    /// The symbol whose tag is drawn as `h` on the page shown.
    pub(crate) fn symbol_of_tag(&mut self, h: ecad_canvas::doc::Handle) -> Option<ecad_model::RepresentationId> {
        let uid = self.cad.session.state().ok()?.uid;
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| p.page_of(uid).and_then(|pg| p.pages.get(&pg)).and_then(|v| v.map.tag_text_of(h)).map(|(r, _)| r))
            .ok()
            .flatten()
    }

    /// The device symbols `target`'s shapes draw on the page shown, and whether each is locked in place.
    fn symbols_of(&mut self, target: &Target) -> std::collections::BTreeMap<ecad_model::RepresentationId, bool> {
        let Some(p) = self.project.clone() else { return Default::default() };
        let handles = &target.handles;
        p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let map = &p.active_page().and_then(|page| p.pages.get(&page))?.map;
            let of = |h: &ecad_canvas::doc::Handle| match map.get(*h)? {
                ecad_engine::project::Mapped::Item(i) => doc.representation_of_item(i),
                _ => None,
            };
            let all = handles.iter().filter_map(of).filter(|(_, r)| ecad_electrical::symbols::lock::can_lock(r));
            Some(all.map(|(id, r)| (id, r.locked)).collect())
        })
        .ok()
        .flatten()
        .unwrap_or_default()
    }

    /// Lock the symbols under `target` in place, or unlock them.
    fn lock_in_place(&mut self, target: &Target, locked: bool) -> Result<(), AppError> {
        let symbols = self.symbols_of(target).into_keys().collect();
        self.call::<Locksymbols>(LocksymbolsParams { symbols, locked }).map(|_| ()).map_err(|e| AppError::refused(e.to_string()))
    }

    /// Select symbol `rep` on the page shown, the view as it is.
    pub(crate) fn select_symbol(&mut self, rep: ecad_model::RepresentationId) {
        let Some(p) = self.project.clone() else { return };
        let handles = p.read(&mut self.cad.session, |p, _| ecad_engine::reports::device_list::symbol_target(p, rep).map(|(_, _, h)| h));
        if let Ok(Some(h)) = handles {
            self.cad.session.set_selection(h);
        }
    }

    /// Whether only labels of a panel layout page are selected, which a person may move and delete.
    pub(crate) fn labels_are_selected(&self) -> bool {
        let selected = self.cad.session.selection();
        let label = |h: &ecad_canvas::doc::Handle| {
            self.cad.session.doc().ok().and_then(|d| d.entity(*h)).is_some_and(|e| e.common.layer == ecad_electrical::panel::LABEL_LAYER)
        };
        !selected.is_empty() && selected.iter().all(label)
    }

    /// Run action `a` on `target` (the wheel's object; `None` for a tool, or the selection for a
    /// key or Ctrl+Space). `choice` is a short list's value. What a panel layout draws from its records has a Move and a
    /// Rotate of its own, which run instead of the drawing's.
    ///
    /// # Errors
    /// The action is greyed (its reason), it needs an object and has none, or its command refused.
    pub fn run_action(&mut self, a: &'static Action, target: Option<&Target>, choice: Option<Value>) -> Result<(), AppError> {
        // Delete on an enclosure's outline asks about the enclosure.
        let outline = a.id == "edit.delete" && target.is_some_and(|t| t.kind == ObjectKind::Enclosure) && !self.labels_are_selected();
        let a = actions::find("enclosure.delete").filter(|_| outline).unwrap_or(a);
        let a = of_the_panel(a, target.is_some_and(is_on_panel) && !self.labels_are_selected())?;
        let writable = self.writable();
        if let Enabled::Greyed { why, .. } = (a.enabled)(&Context { target, writable }) {
            return Err(AppError::refused(why));
        }
        self.shell.tools.intent.refusal = None;
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        let need = || tr!("shell.wheel.label_needs_an_object_select_one", label = crate::text::label(a.label).to_string());
        // A wire's number has one way of moving, by its wheel, by a key and by the ribbon: along its wire.
        if matches!(a.command, "textplace" | "move") && matches!(a.params, Params::StartAt | Params::Selected) {
            let handles = target.map(|t| t.handles.clone()).filter(|h| !h.is_empty()).unwrap_or_else(|| self.cad.session.selection());
            if self.is_wire_number(&handles) {
                self.cad.session.set_selection(handles);
                return self.start_command("textplace");
            }
        }
        let r = match a.params {
            Params::Start => self.start_command(a.command).inspect(|()| {
                self.terminal_started(a.id);
                self.box_started(a.id);
            }),
            Params::StartWith(answers) => {
                self.start_command(a.command)?;
                answers.iter().try_for_each(|x| self.cad.session.cmdline(x).map_err(|e| AppError::refused(e.to_string())))?;
                // A copy of a number goes at another place than the number clicked.
                let elsewhere = |t: &&Target| a.id == "wire.numberagain" && t.kind == ObjectKind::Text;
                match target.filter(|t| t.pointed && !elsewhere(t)) {
                    Some(t) => self.give_object(t).unwrap_or(Ok(())),
                    None => Ok(()),
                }
            }
            Params::StartAt => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                // The wire itself is given, as its number stands beside its line.
                if a.command == "wirenumber" && t.conductor.is_some() {
                    self.cad.session.set_selection(t.handles.clone());
                    return self.start_command(a.command);
                }
                // Show or hide on a tag or label: the symbol it belongs to stays selected after it (the text may go).
                let symbol = if a.command == "showtext" { self.symbol_of_text(t) } else { None };
                self.start_command(a.command)?;
                let r = self.give_panel_things(a, t).or_else(|| self.give_object(t)).ok_or_else(need).map_err(AppError::refused)?;
                if let Some(rep) = symbol.filter(|_| r.is_ok()) {
                    self.cad.session.cancel();
                    self.select_symbol(rep);
                }
                r
            }
            Params::Selected | Params::SelectedWith(_) => {
                // A label's target is what it names: the edit is of the label itself.
                let label = target.is_some_and(is_on_panel) && self.labels_are_selected();
                if let Some(t) = target.filter(|t| !t.handles.is_empty() && !label) {
                    self.cad.session.set_selection(t.handles.clone());
                }
                self.start_command(a.command)?;
                // With wires selected it is done at once: no tool is left running whose line would say what it did.
                if a.command == "tidywires" && self.cad.session.running.is_none() {
                    self.say_in_passing(self.cad.session.log.last().cloned().unwrap_or_default());
                }
                match a.params {
                    Params::SelectedWith(word) => {
                        self.cad.session.input(ecad_canvas::Input::Keyword(word.into())).map(drop).map_err(|e| AppError::refused(e.to_string()))
                    }
                    _ => Ok(()),
                }
            }
            Params::Id(of) => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                let params = id_params(of, t).ok_or_else(need).map_err(AppError::refused)?;
                (self.cad.run(a.command, params).map(|_| ())).map_err(AppError::from)
            }
            Params::IdOrChoose(of, _) => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                let mut params = id_params(of, t).ok_or_else(need).map_err(AppError::refused)?;
                if let (Some(Value::Object(v)), Some(o)) = (choice, params.as_object_mut()) {
                    o.extend(v);
                }
                (self.cad.run(a.command, params).map(|_| ())).map_err(AppError::from)
            }
            Params::At => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                (self.cad.run(a.command, json!({"at": t.at})).map(|_| ())).map_err(AppError::from)
            }
            Params::Choose(Choices::Potentials) => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                let w = t.conductor.ok_or_else(need).map_err(AppError::refused)?;
                // As the list and Properties do: the wires of its net that follow are asked about first.
                let line = format!("{} {}", a.command, json!({"wire": w.hex(), "value": choice.unwrap_or(Value::Null)}));
                self.run_line_refusal(&line).map_or(Ok(()), Err)
            }
            Params::Choose(Choices::Anchors) => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                let h = *t.handles.first().ok_or_else(need).map_err(AppError::refused)?;
                let anchor = choice
                    .as_ref()
                    .and_then(Value::as_str)
                    .and_then(<ecad_model::Compass8 as ecad_model::Word>::parse)
                    .ok_or_else(need)
                    .map_err(AppError::refused)?;
                let p = self.project.clone().ok_or_else(need).map_err(AppError::refused)?;
                let text = p
                    .read(&mut self.cad.session, |p, _| {
                        let map = &p.active_page().and_then(|pg| p.pages.get(&pg))?.map;
                        // A reference's target names its symbol, not its text.
                        let reference = t.representation.filter(|_| t.kind == ObjectKind::Reference);
                        reference.map(|r| (r, ecad_electrical::devices::texts::TextOf::Reference)).or_else(|| map.tag_text_of(h))
                    })
                    .ok()
                    .flatten()
                    .ok_or_else(need)
                    .map_err(AppError::refused)?;
                let params = ecad_electrical::styles::commands::text_places::TextplaceParams {
                    anchor: Some(anchor),
                    ..ecad_electrical::styles::commands::text_places::TextplaceParams::of(text.0, text.1)
                };
                self.call::<ecad_electrical::styles::commands::text_places::Textplace>(params)
                    .map(|_| ())
                    .map_err(|e| AppError::refused(e.to_string()))
            }
            Params::Choose(Choices::ArrowHeads) => {
                let arrow = target.and_then(|t| t.arrow).ok_or_else(need).map_err(AppError::refused)?;
                let head = choice.ok_or_else(need).map_err(AppError::refused)?;
                let params = json!({"aids": [arrow.hex()], "key": ecad_electrical::continuations::SYMBOL_KEY, "value": head});
                self.cad.run(a.command, params).map(|_| ()).map_err(AppError::from)
            }
            Params::Choose(Choices::CableViews | Choices::Cables) | Params::CableView(_) => {
                let t = target.ok_or_else(need).map_err(AppError::refused)?;
                let cable = self.cable_of(t).ok_or_else(need).map_err(AppError::refused)?;
                // The wheel's list gives the view chosen; a Ctrl+Space item names its own.
                let view = match a.params {
                    Params::CableView(v) => Some(v),
                    _ => choice.and_then(|v| serde_json::from_value::<ViewParam>(v).ok()),
                };
                let params = serde_json::to_value(CableviewParams { cable: Some(cable), view }).map_err(|e| AppError::refused(e.to_string()))?;
                (self.cad.run(a.command, params).map(|_| ())).map_err(AppError::from)
            }
            Params::App(app) => self.app_action(a, app, target),
        };
        self.after_logic();
        r
    }

    /// Move on a panel layout takes the object, and all that is selected when it is one of them.
    fn give_panel_things(&mut self, a: &Action, t: &Target) -> Option<Result<(), AppError>> {
        let selected = self.cad.session.selection();
        if a.command != "panelmove" || !t.handles.iter().any(|h| selected.contains(h)) {
            return None;
        }
        let others = selected.into_iter().filter(|h| !t.handles.contains(h));
        let things = t.handles.iter().copied().chain(others).collect();
        Some(self.cad.session.input(Input::Pick(things)).map_err(|e| AppError::refused(e.to_string())))
    }

    /// Answer the running form's first prompt with the object: the point the person right-clicked
    /// (as the click the form asks for), or its handle when it came from the selection. `None`
    /// when there is neither.
    fn give_object(&mut self, t: &Target) -> Option<Result<(), AppError>> {
        let at = Vec2::new(t.at[0], t.at[1]);
        self.cad.session.cursor = at;
        let prompt = self.cad.session.current_prompt();
        let r = if t.pointed {
            self.cad.session.input(Input::Point(at))
        } else if prompt.as_ref().is_some_and(|p| p.accept.select) {
            self.cad.session.input(Input::Pick(t.handles.clone()))
        } else if prompt.as_ref().is_some_and(|p| p.picks_objects()) {
            self.cad.session.input_object(*t.handles.first()?, Some(at))
        } else {
            // A click prompt: a point on the object (its first grip).
            self.cad.session.input(Input::Point(at))
        };
        Some(r.map_err(|e| AppError::refused(e.to_string())))
    }

    /// Whether `handles` are one wire's number on the page shown.
    pub(crate) fn is_wire_number(&mut self, handles: &[ecad_canvas::doc::Handle]) -> bool {
        let (Some(&first), Some(p)) = (handles.first(), self.project.clone()) else { return false };
        p.read(&mut self.cad.session, |p, _| {
            let parts = p.active_page().and_then(|page| p.pages.get(&page)).map(|v| v.map.label_parts(first)).unwrap_or_default();
            !parts.is_empty() && handles.iter().all(|h| parts.contains(h))
        })
        .unwrap_or(false)
    }

    pub(crate) fn start_command(&mut self, command: &str) -> Result<(), AppError> {
        self.command.focus_drawing = true;
        let r = self.cad.session.start(command).map_err(|e| e.to_string());
        if let Err(e) = &r {
            self.cad.session.echo(e.clone());
        }
        r.map_err(AppError::refused)
    }

    /// What the window does itself for an [`Params::App`] action.
    fn app_action(&mut self, a: &'static Action, app: App, target: Option<&Target>) -> Result<(), AppError> {
        let page = target.and_then(|t| t.page).or(self.panel.active);
        let select = |t: &mut crate::shell::app::App| {
            if let Some(h) = target.map(|t| t.handles.clone()).filter(|h| !h.is_empty()) {
                t.cad.session.set_selection(h);
            }
        };
        match app {
            App::Select => {}
            App::Structure(run) => match self.structure_run_enabled(run) {
                Ok(()) => self.structure_run(run),
                Err(why) => return Err(AppError::refused(why.0)),
            },
            App::Properties => {
                self.select_what_it_is_of(target);
                self.open_properties();
            }
            App::Lock(locked) => {
                let t = target.ok_or_else(|| AppError::refused(tr!("shell.wheel.pick_symbols_to_lock")))?;
                self.lock_in_place(t, locked)?;
            }
            App::EditBox(of) => self.open_box_of(of, target)?,
            App::WireRow => {
                let w = target.and_then(|t| t.conductor).ok_or_else(|| AppError::refused(tr!("shell.wheel.no_wire_there")))?;
                self.show_wire_row(w);
            }
            App::GotoOther => {
                let t = target.ok_or(AppError::refused("no device"))?;
                let c = t.component.ok_or(AppError::refused("no device"))?;
                let here = t.page;
                let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
                // The device's symbols on the first other page it is drawn on, all selected there.
                let there = p.read(&mut self.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    let page = doc.representations_of(Subject::Device(c)).find(|(_, r)| Some(r.page) != here).map(|(_, r)| r.page);
                    // With no symbol on another page of the schematic, its single-line symbol.
                    let single_line = || ecad_electrical::single_line::drawn_symbols(doc, c).into_iter().find(|s| Some(s.page) != here);
                    page.map(|pg| doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page == pg).map(|(id, _)| id).collect::<Vec<_>>())
                        .or_else(|| single_line().map(|s| vec![s.rep]))
                })?;
                self.goto_symbols(&there.ok_or_else(|| AppError::refused(format!("{} has no symbol on another page.", t.name)))?)?;
            }
            App::OtherPicture => {
                let t = target.ok_or_else(|| AppError::refused(tr!("single_line.pick_one")))?;
                let other = self.read_doc(|doc| {
                    use ecad_electrical::single_line as sl;
                    let of_cable = || sl::line_of(doc, t.cable?);
                    t.representation.and_then(|rep| sl::other_picture(doc, rep)).or_else(of_cable)
                });
                let rep = other.flatten().ok_or_else(|| AppError::refused(tr!("single_line.no_other_picture", name = t.name.to_string())))?;
                self.goto_symbol(rep)?;
            }
            App::DeviceRow => match target.and_then(|t| t.component) {
                Some(device) => self.show_device_row(device),
                None => self.show_list(ListsView::Devices),
            },
            App::CableRow => match target.and_then(|t| t.cable) {
                Some(cable) => self.show_cores(cable),
                None => self.show_list(ListsView::Cables),
            },
            App::TerminalStripPlan | App::TerminalStripRow => {
                let found = target.and_then(|t| self.numbering_at(t)).map(|(strip, label, _)| (strip, label));
                self.show_plan(found.as_ref().map(|(strip, _)| *strip).or(target.and_then(|t| t.component)));
                if let Some(r) = self.dialogs.reports.as_mut().filter(|_| app == App::TerminalStripRow) {
                    r.connection_points.pick = found;
                }
            }
            App::NewNumberAfter(new) => {
                let at = target.and_then(|t| self.numbering_at(t));
                let (strip, label, _) = at.ok_or_else(|| AppError::refused(tr!("commands.actions.select_a_terminal_first")))?;
                let value =
                    <TerminalNumbering as ecad_model::Word>::word(if new { TerminalNumbering::NewNumber } else { TerminalNumbering::PassThrough });
                let key = format!("{}{label}", ecad_electrical::terminal_strips::numbering::NUMBERING_PREFIX);
                self.cad.run("setprop", json!({"device": strip.hex(), "key": key, "value": value})).map_err(AppError::from)?;
            }
            App::CloseUp => {
                let none = || AppError::refused(tr!("shell.wheel.pick_a_device_on_a_rail"));
                let rail = target.and_then(|t| t.panel_item.filter(|_| t.kind == ObjectKind::PanelItem).or_else(|| self.rail_under(t)));
                self.cad.run(a.command, json!({"item": rail.ok_or_else(none)?.hex()})).map_err(AppError::from)?;
            }
            App::DrillingDrawing => {
                let ask = target.and_then(|t| t.panel_item).and_then(|plate| {
                    self.read_doc(|doc| {
                        let enc = doc.enclosures().get(&doc.panel_items().get(&plate)?.enclosure)?;
                        Some(crate::panels::views::PlateDrawing::of(doc, &ecad_electrical::panel::checks::code(doc, enc), plate).ask())
                    })
                });
                let (command, params) = ask.flatten().ok_or_else(|| AppError::refused(tr!("shell.name_box.pick_the_object_first")))?;
                self.run_value(command, params)?;
            }
            App::PartRow => {
                let item = target.and_then(|t| self.panel_item(t));
                let number = |p: &ecad_model::objects::parts::PartLine| {
                    Some((p.manufacturer_part_no()?.to_string(), p.manufacturer().unwrap_or_default().to_string()))
                };
                let part = item.as_ref().and_then(run_part).and_then(number).ok_or_else(|| AppError::refused(tr!("shell.wheel.no_part_on_it")))?;
                self.show_part_row(part);
            }
            App::PanelLabel(run) => {
                select(self);
                self.panel_label(run);
            }
            App::ReferenceRow => {
                let t = target.ok_or_else(|| AppError::refused(tr!("shell.name_box.pick_the_object_first")))?;
                if let Some(cable) = t.cable {
                    self.show_cores(cable);
                } else if let Some(device) = t.component {
                    self.show_device_row(device);
                } else {
                    let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
                    let name = p.read(&mut self.cad.session, |p, _| potential_of(p.ledger.document(), t))?;
                    let name = name.ok_or_else(|| AppError::refused(tr!("shell.wheel.no_potential_on_it", name = t.name.to_string())))?;
                    self.open_potentials();
                    self.settings.potentials.pending = Some(name);
                }
            }
            App::PlcNodes => self.show_list(ListsView::Plc),
            App::SwapTerminal => {
                let found = target
                    .zip(self.project.clone())
                    .and_then(|(t, p)| p.read(&mut self.cad.session, |p, _| terminal_clicked(p.ledger.document(), t)).ok().flatten());
                let (strip, point) = found.ok_or_else(|| AppError::refused(tr!("commands.actions.select_a_terminal_first")))?;
                self.swap_terminal(strip, point)?;
            }
            App::AgentPanel => self.set_agent_panel(true),
            App::Simulation(run) => {
                if !self.project_open() {
                    return Err(AppError::refused(tr!("shell.ribbon.open_a_project")));
                }
                self.simulation_run_enabled(run).map_err(|why| AppError::refused(why.to_string()))?;
                self.simulation_run(run);
            }
            App::MakeBusbar => {
                // Every selected line's wire, as the wheel classifies each.
                let sel = self.cad.session.selection();
                let uid = self.cad.session.state().map_err(|e| AppError::refused(e.to_string()))?.uid;
                let cursor = self.cad.session.cursor;
                let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
                let wires = p.read(&mut self.cad.session, |p, _| {
                    sel.iter()
                        .filter_map(|h| kind::classify(p, uid, cursor, 0.0, Some(*h), &[*h], false).conductor)
                        .collect::<std::collections::BTreeSet<_>>()
                })?;
                if wires.is_empty() {
                    return Err(AppError::refused(tr!("shell.wheel.select_busbar_lines")));
                }
                let ids: Vec<String> = wires.iter().map(|w| w.hex()).collect();
                self.cad.run("busbar", json!({"wires": ids})).map_err(AppError::from)?;
            }
            App::ShowNet => {
                let t = target.ok_or(AppError::refused("no wire"))?;
                let w = t.conductor.ok_or(AppError::refused("no wire"))?;
                let net = self.call::<Net>(NetParams { wire: Some(w), ..NetParams::default() }).map_err(AppError::from)?;
                let wires = net.wires;
                if let (Some(pg), Some(p)) = (page, self.project.clone()) {
                    let handles = p.read(&mut self.cad.session, |p, _| {
                        wires
                            .iter()
                            .flat_map(|w| ecad_engine::checks::handles_of(p, pg, ecad_electrical::checks::Object::Wire(*w)))
                            .collect::<Vec<_>>()
                    })?;
                    self.cad.session.set_selection(handles);
                }
                let number = net.number.as_deref().unwrap_or("unnumbered");
                self.shell.tools.intent.note =
                    Some(tr!("shell.wheel.net_number_count", number = number.to_string(), count = tr!("shell.wheel.n_wire", n = wires.len() as u64)));
            }
            App::CableReference => {
                let t = target.ok_or(AppError::refused("no cable"))?;
                let k = t.cable.ok_or(AppError::refused("no cable"))?;
                let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
                let here = t.page;
                let references = p.read(&mut self.cad.session, |p, _| {
                    p.ledger
                        .document()
                        .representations_of(Subject::Cable(k))
                        .filter(|(_, r)| ecad_electrical::references::cables::is_reference(r))
                        .map(|(id, r)| (id, r.page))
                        .collect::<Vec<_>>()
                })?;
                match references.iter().find(|(_, pg)| Some(*pg) == here) {
                    Some((r, _)) => {
                        self.cad.run("cablegoto", json!({"reference": r.hex()})).map_err(AppError::from)?;
                    }
                    None => {
                        let (_, pg) = references.first().ok_or_else(|| AppError::refused(format!("{} has no reference to another page.", t.name)))?;
                        self.show_page(*pg)?;
                    }
                }
            }
            App::PreviewReference => {
                select(self);
                self.preview_reference()?;
            }
            App::EditText => {
                let t = target.ok_or(AppError::refused("no text"))?;
                if t.component.is_none() {
                    select(self);
                    self.start_command(if t.conductor.is_some() { "wirenumber" } else { "textedit" })?;
                } else {
                    self.start_command("deviceprops")?;
                    self.give_object(t).ok_or(AppError::refused("no text"))??;
                }
            }
            App::PageProperties => self.show_page_properties(page)?,
            App::PageRow => {
                self.set_left_tab(LeftTab::Pages);
                if let Some(pg) = page {
                    self.panel.reveal(pg);
                }
            }
            App::LineRow if self.page_lines.picked().is_none() => return Err(AppError::refused(tr!("reports.page.click_a_line_first"))),
            App::LineRow => self.show_picked_row(),
            App::Print => self.open_print_here(),
            App::OpenPage => {
                self.pick_page(page.ok_or(AppError::refused("no page"))?)?;
            }
            App::NewPage => {
                // From a page row: a new page in that page's folder.
                let row = target.filter(|t| t.kind == ObjectKind::PageRow).and_then(|t| t.page);
                let row = row.and_then(|pg| self.panel.rows().iter().find(|r| r.id == pg));
                let folder = row.map_or_else(|| self.panel.target_folder(), |r| r.folder);
                self.panel_action(crate::pages::project_panel::Action::NewPage(folder));
            }
            App::DuplicatePage => {
                self.panel_action(crate::pages::project_panel::Action::DuplicatePage(page.ok_or(AppError::refused("no page"))?));
            }
            App::RenamePage => self.panel_action(crate::pages::project_panel::Action::RenameInBox(page.ok_or(AppError::refused("no page"))?)),
            App::PreviewPage => self.panel_action(crate::pages::project_panel::Action::Preview(page.ok_or(AppError::refused("no page"))?)),
            App::NewFolder => {
                let folder = page.and_then(|pg| self.panel.rows().iter().find(|r| r.id == pg).and_then(|r| r.folder));
                self.panel_action(crate::pages::project_panel::Action::NewFolder(folder));
            }
            App::FindSymbol => {
                self.search.open = true;
                self.search.focus = true;
            }
            App::FindText => self.open_find_text(),
            App::Renumber => self.open_renumber(false, false, None),
            App::RenumberWires => self.open_renumber(false, true, None),
            App::NumberWires(run) => self.number_wires(run)?,
            App::FixWires(fixed) => self.fix_wires(fixed, target)?,
            App::NumberForm(form) => self.form_numbers(form, target)?,
            App::TakeNumbersOff => self.ask_take_off()?,
            App::Finalise => self.open_renumber(true, false, None),
            // New symbol.
            App::NewSymbol => self.new_symbol(),
            App::EditSymbol => {
                let rep = target.and_then(|t| t.representation).ok_or(AppError::refused("Edit symbol needs a placed symbol: right-click one."))?;
                self.edit_placed(rep)?;
            }
            App::MakeSymbol => self.make_symbol(target)?,
            App::UpdateSymbol => {
                let rep = target.and_then(|t| t.representation).ok_or(AppError::refused("Update symbol needs a placed symbol: select one."))?;
                self.update_symbol(rep)?;
            }
            App::UpdateStarters => {
                let _ = self.run_line("starterupdate {}");
            }
            App::RenamePin => {
                let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
                let pin = match target {
                    Some(t) => p.read(&mut self.cad.session, |p, _| pin_of(p.ledger.document(), t))?,
                    None => None,
                };
                let (point, name) = pin.ok_or_else(|| AppError::refused(tr!("shell.wheel.pick_a_connector_pin")))?;
                self.open_name_box(crate::shell::app::NameBoxKind::Pin(point), name);
            }
            App::Panels(run) => {
                self.panels_run_enabled(run).map_err(|why| AppError::refused(why.to_string()))?;
                self.panels_run(run);
            }
            App::DeleteEnclosure => {
                self.can_delete_enclosure().map_err(|why| AppError::refused(why.to_string()))?;
                if let Some(e) = self.enclosure_meant() {
                    self.ask_delete_enclosure(e);
                }
            }
            App::Background => {
                if !self.choose_background()? {
                    self.type_template(a);
                }
            }
            App::Template => self.type_template(a),
        }
        Ok(())
    }

    /// Open the Device card on what is picked, turned on when it is off.
    fn open_properties(&mut self) {
        self.open_card(crate::shell::cards::Card::Device);
    }

    /// Pick what `target`'s Properties are of: a tag's symbol, a wire number's wire, else the object itself.
    fn select_what_it_is_of(&mut self, target: Option<&Target>) {
        let Some(t) = target else { return };
        let text = t.kind == ObjectKind::Text;
        if let Some(rep) = t.representation.filter(|_| (text && t.component.is_some()) || t.handles.is_empty()) {
            return self.select_symbol(rep);
        }
        let of_wire = t.conductor.filter(|_| text).zip(t.page).zip(self.project.clone());
        let line = of_wire.and_then(|((w, page), p)| {
            let object = ecad_electrical::checks::Object::Wire(w);
            p.read(&mut self.cad.session, |p, _| ecad_engine::checks::handles_of(p, page, object)).ok()
        });
        let handles = line.unwrap_or_else(|| t.handles.clone());
        if !handles.is_empty() {
            self.cad.session.set_selection(handles);
        }
    }

    /// The command field with `a`'s command typed, for the person to fill in.
    fn type_template(&mut self, a: &Action) {
        let line = template(a, &self.picked());
        self.command.text = line;
        self.command.hint = Some(tr!("shell.wheel.fill_in_the_placeholders_then_press"));
        self.command.focus = true;
        self.developer.open = true;
    }
}

/// A cable view's row in the wheel's Cable view list.
fn view_label(v: ViewParam) -> String {
    match v {
        ViewParam::Traditional => tr!("shell.wheel.cable_view_traditional").to_string(),
        ViewParam::Fan => tr!("shell.wheel.cable_view_fan").to_string(),
        ViewParam::Text => tr!("shell.wheel.cable_view_text").to_string(),
    }
}

/// The JSON form's parameters for an [`Params::Id`] action on `t`.
fn id_params(of: IdOf, t: &Target) -> Option<Value> {
    Some(match of {
        IdOf::Device => json!({"device": t.component?.hex()}),
        IdOf::Slot => json!({"slot": t.component?.hex()}),
        IdOf::Wire => json!({"wire": t.conductor?.hex()}),
        IdOf::Cable => json!({"cable": t.cable?.hex()}),
        IdOf::Source => json!({"source": t.representation?.hex()}),
        IdOf::Representation => json!({"representation": t.representation?.hex()}),
        IdOf::Conductors => json!({"wires": [t.conductor?.hex()]}),
        IdOf::End => json!({"route": t.route?.hex(), "end": match t.end? { ecad_model::End::A => "A", ecad_model::End::B => "B" }}),
        IdOf::CopyNumber => json!({"kind": "wire_label", "route": t.route?.hex(), "at": t.at, "another": true}),
        IdOf::HideJumperBar => json!({"jumper_bar": {"strip": t.component?.hex(), "n": t.jumper_bar?}, "shown": false}),
        IdOf::Electrical => match (t.cable, t.conductor, t.component) {
            (Some(k), _, _) if t.kind == ObjectKind::Cable => json!({"cable": k.hex()}),
            (_, Some(w), _) => json!({"wire": w.hex()}),
            (_, _, Some(c)) => json!({"device": c.hex()}),
            (Some(k), _, _) => json!({"cable": k.hex()}),
            _ => return None,
        },
    })
}

/// The Text panel's line for a template action (no form exists yet): the picked objects' IDs filled in,
/// the rest as `<placeholders>`.
fn template(a: &Action, picked: &crate::commands::tools::Picked) -> String {
    let tool = match a.command {
        "setprop" => "ecad.setprop",
        "cableadd" => "ecad.cableadd",
        "ecaddelete" => "ecad.delete",
        _ => "",
    };
    if let Some((line, _)) = crate::commands::tools::template(tool, picked) {
        return line;
    }
    // The commands that name a file.
    match (a.command, picked.page) {
        ("panelexport", _) => return r#"panelexport {"location":"<location code>","path":"<file>.panel.json"}"#.to_string(),
        ("underlay", _) => return r#"underlay {"path":"<drawing>.dxf"}"#.to_string(),
        _ => {}
    }
    format!("{} {{}}", a.command)
}

/// The connector pin whose symbol is `t` (of a half drawn as one symbol, the pin nearest the point clicked), and its name.
fn pin_of(doc: &ecad_model::Document, t: &Target) -> Option<(ecad_model::ConnectionPointId, String)> {
    use ecad_model::PartRole;
    ecad_electrical::connectors::connector_of(doc, t.component?).filter(|c| c.mating)?;
    let r = doc.representations().get(&t.representation?)?;
    let point = match ecad_electrical::symbols::reps::rep_type(doc, r) {
        PartRole::Pin => *r.connection_points.keys().next()?,
        PartRole::Half => {
            let at = ecad_model::Pt::new(t.at[0], t.at[1]);
            let drawn = ecad_model::connectivity::derive::connection_point_positions(doc, r.page);
            let own = drawn.into_iter().filter(|(p, _, _)| r.connection_points.contains_key(p));
            own.min_by(|a, b| a.2.dist(at).total_cmp(&b.2.dist(at)))?.0
        }
        _ => return None,
    };
    Some((point, doc.connection_points().get(&point)?.label.as_ref()?.to_string()))
}

/// The potential the reference clicked carries: that of the wire on it, else the one of its name.
fn potential_of(doc: &ecad_model::Document, t: &Target) -> Option<String> {
    let on_wire = || {
        let point = doc.representations().get(&t.representation?)?.connection_points.keys().next().copied()?;
        let conn = doc.connectivity();
        ecad_model::connectivity::wiring::net_potential(doc, conn.net(conn.net_of_connection_point(point)?)?).name
    };
    let named = || {
        let name = ecad_electrical::continuations::name_of(doc, t.arrow?)?;
        let rows = &doc.settings().wiring.potentials;
        rows.iter().any(|p| p.name.as_str().eq_ignore_ascii_case(&name)).then_some(name)
    };
    on_wire().or_else(named)
}

/// The strip and connection point of the terminal clicked: the point itself, any point its symbol shows, or the one the
/// clicked end of a wire is on.
pub(crate) fn terminal_clicked(doc: &ecad_model::Document, t: &Target) -> Option<(ecad_model::DeviceId, ecad_model::ConnectionPointId)> {
    let on_symbol = || doc.representations().get(&t.representation?)?.connection_points.keys().next().copied();
    let on_end = || match doc.routes().get(&t.route?)?.ends[usize::from(t.end? == ecad_model::End::B)] {
        ecad_model::RouteEnd::Point(p) => Some(p),
        _ => None,
    };
    let point = t.connection_point.or_else(on_symbol).or_else(on_end)?;
    Some((ecad_electrical::terminal_strips::strip_of_connection_point(doc, point)?, point))
}

//! The name box: New Page, Rename Page, and the one text the wheel's Top edits on an object (a pin's name, a cable's
//! tag, a terminal's label, a reference's name, a
//! rail's length).

use crate::AppError;
use crate::commands::actions::BoxOf;
use crate::inspector::panel_page::{cut_out_size, millimetres};
use crate::shell::app::*;
use ecad_electrical::cables::commands::cables::{Cableedit, CableeditParams, CablenewParams};
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::pages::commands::page_edits::{Renamepage, RenamepageParams};
use ecad_engine::connectors::commands::{Pinlabel, PinlabelParams};
use ecad_engine::pages::commands::pages::{Newpage, NewpageParams};
use ecad_engine::pointer::kind::Target;
use ecad_model::PageId;
use ecad_model::objects::panel::PanelItemKind;
use ecad_text_macros::tr;
use eframe::egui::{self};
use serde_json::json;

impl App {
    pub fn open_new_page_box(&mut self) {
        self.dialogs.new_page_folder = None;
        let n = self.project_page_count() + 1;
        self.open_name_box(NameBoxKind::New, n.to_string());
    }

    /// Open the name box for `kind`, with `text` in it and picked, ready to be typed over.
    pub(crate) fn open_name_box(&mut self, kind: NameBoxKind, text: String) {
        self.dialogs.name_box = Some(NameBox { kind, text, error: None, focused: false });
    }

    /// Open the page name box to rename `page` (the active page when `None`), prefilled with its
    /// title (the Rename Page tool). Nothing opens when there is no such page.
    pub fn open_rename_box(&mut self, page: Option<PageId>) {
        let Some(p) = self.project.clone() else { return };
        let found = p.read(&mut self.cad.session, |p, _| {
            let page = page.or_else(|| p.active_page())?;
            Some((page, p.ledger.document().pages().get(&page)?.title.to_string()))
        });
        match found {
            Ok(Some((page, title))) => self.open_name_box(NameBoxKind::Rename(page), title),
            _ => self.cad.session.echo(tr!("shell.name_box.rename_page_show_the_page_to")),
        }
    }

    /// Open the box for the text `of` the object `target`, with what it is now in it.
    ///
    /// # Errors
    /// The object has no such text.
    pub(crate) fn open_box_of(&mut self, of: BoxOf, target: Option<&Target>) -> Result<(), AppError> {
        let none = || AppError::refused(tr!("shell.name_box.pick_the_object_first"));
        if of == BoxOf::IntoCable {
            if self.picked_wires().is_empty() {
                return Err(AppError::refused(tr!("wires.numbers.pick_wires_first")));
            }
            self.open_name_box(NameBoxKind::IntoCable, String::new());
            return Ok(());
        }
        let t = target.ok_or_else(none)?;
        let p = self.project.clone().ok_or_else(none)?;
        let found = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            match of {
                BoxOf::IntoCable => None,
                BoxOf::CableTag => {
                    let cable = t.cable?;
                    let tag = doc.cables().get(&cable)?.tag().unwrap_or_default().to_string();
                    Some((NameBoxKind::CableTag(cable), tag))
                }
                BoxOf::TerminalLabel => {
                    let (_, point) = crate::shell::wheel::terminal_clicked(doc, t)?;
                    Some((NameBoxKind::TerminalLabel(point), ecad_electrical::terminal_strips::terminal_blocks::position_label(doc, point)))
                }
                BoxOf::DeviceTag => {
                    let device = t.component?;
                    Some((NameBoxKind::DeviceTag(device), ecad_electrical::devices::tags::tag_of(doc, device).unwrap_or_default().to_string()))
                }
                BoxOf::PanelLength | BoxOf::PanelSize => {
                    let item = t.panel_item?;
                    Some(match &doc.panel_items().get(&item)?.kind {
                        PanelItemKind::Rail { length, .. } => (NameBoxKind::PanelLength(item, "rail"), millimetres(length.0)),
                        PanelItemKind::Trunking { length, .. } => (NameBoxKind::PanelLength(item, "trunking"), millimetres(length.0)),
                        PanelItemKind::CutOut { shape, .. } => (NameBoxKind::PanelSize(item, "cutout"), cut_out_size(shape)),
                        PanelItemKind::FittedPlate { size, .. } => {
                            let text = format!("{}x{}", millimetres(size.width.0), millimetres(size.height.0));
                            (NameBoxKind::PanelSize(item, "fittedplate"), text)
                        }
                        PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => return None,
                    })
                }
                BoxOf::ReferenceName => {
                    let arrow = t.arrow?;
                    Some((NameBoxKind::ReferenceName(arrow), ecad_electrical::continuations::name_of(doc, arrow).unwrap_or_default()))
                }
            }
        })?;
        let (kind, text) = found.ok_or_else(none)?;
        self.open_name_box(kind, text);
        Ok(())
    }

    fn project_page_count(&mut self) -> usize {
        let Some(p) = self.project.clone() else { return 0 };
        p.read(&mut self.cad.session, |p, _| p.ledger.document().page_order().len()).unwrap_or(0)
    }

    /// OK in the name box: one command, one undo step (a new page is shown at once). A
    /// refusal keeps the box open with the message.
    pub fn confirm_name_box(&mut self) {
        let Some(b) = self.dialogs.name_box.clone() else { return };
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        let refused = match b.kind {
            NameBoxKind::New => {
                let p = NewpageParams { title: Some(b.text.clone()), folder: self.dialogs.new_page_folder, ..Default::default() };
                self.run_typed::<Newpage>(&p)
            }
            NameBoxKind::Rename(page) => self.run_typed::<Renamepage>(&RenamepageParams { page, title: b.text.clone() }),
            NameBoxKind::Pin(point) => {
                self.run_typed::<Pinlabel>(&PinlabelParams { connection_point: Some(point), to: b.text.clone(), ..Default::default() })
            }
            NameBoxKind::CableTag(cable) => {
                let set = CablenewParams { tag: Some(Some(TextOrNumber::Text(b.text.clone()))), ..Default::default() };
                self.run_typed::<Cableedit>(&CableeditParams { cable: cable.hex(), set: Some(set), swap_ends: false })
            }
            NameBoxKind::IntoCable => self.put_in_cable(b.text.trim()),
            NameBoxKind::TerminalLabel(point) => {
                self.run_line(&format!("terminalblocklabel {}", json!({"connection_point": point.hex(), "position": b.text})))
            }
            NameBoxKind::DeviceTag(device) => self.run_line(&format!("setprop {}", json!({"device": device.hex(), "key": "tag", "value": b.text}))),
            NameBoxKind::PanelLength(item, command) => match b.text.trim().trim_end_matches("mm").trim().replace(',', ".").parse::<f64>() {
                Ok(length) => self.run_line(&format!("{command} {}", json!({"item": item.hex(), "length": length}))),
                Err(_) => Some(tr!("shell.name_box.type_a_length").to_string()),
            },
            NameBoxKind::PanelSize(item, command) => self.run_line(&format!("{command} {}", json!({"item": item.hex(), "size": b.text}))),
            NameBoxKind::ReferenceName(arrow) => {
                self.run_line(&format!("setprop {}", json!({"aids": [arrow.hex()], "key": "name", "value": b.text})))
            }
        };
        match refused {
            None => {
                self.dialogs.name_box = None;
                self.refresh_panel();
                if let Some(page) = self.panel.active.filter(|_| matches!(b.kind, NameBoxKind::New | NameBoxKind::Rename(_))) {
                    self.panel.reveal(page);
                }
            }
            Some(e) => {
                if let Some(nb) = &mut self.dialogs.name_box {
                    nb.error = Some(e);
                    nb.focused = false;
                }
            }
        }
    }

    /// Put the picked wires in the cable tagged `tag`, or in a new one of that tag: the refusal, if any.
    fn put_in_cable(&mut self, tag: &str) -> Option<String> {
        if tag.is_empty() {
            return Some(tr!("shell.name_box.type_its_tag").to_string());
        }
        let wires: Vec<String> = self.picked_wires().iter().map(|w| w.hex()).collect();
        let p = self.project.clone()?;
        let found = p.read(&mut self.cad.session, |p, _| p.ledger.document().cables_tagged(tag).first().copied()).ok().flatten();
        let params = match found {
            Some(cable) => json!({"wires": wires, "cable": cable.hex()}),
            None => json!({"wires": wires, "tag": tag}),
        };
        self.run_line(&format!("cableadd {params}"))
    }

    /// Cancel in the name box: nothing is written.
    pub fn cancel_name_box(&mut self) {
        self.dialogs.name_box = None;
    }

    pub(crate) fn name_box_dialog(&mut self, ctx: &egui::Context) {
        let Some(b) = &mut self.dialogs.name_box else { return };
        let (heading, label) = match b.kind {
            NameBoxKind::New => (tr!("commands.actions.new_page"), crate::text::label(NAME_BOX_FIELD)),
            NameBoxKind::Rename(_) => (tr!("shell.name_box.rename_page"), crate::text::label(NAME_BOX_FIELD)),
            NameBoxKind::Pin(_) => (tr!("commands.actions.rename_pin"), tr!("shell.name_box.pin_name")),
            NameBoxKind::CableTag(_) => (tr!("commands.actions.edit_tag"), tr!("cables.editor.tag")),
            NameBoxKind::IntoCable => (tr!("commands.actions.add_to_cable"), tr!("shell.name_box.cable_or_a_new_tag")),
            NameBoxKind::TerminalLabel(_) => (tr!("commands.actions.edit_label"), tr!("terminal_strips.plan.label")),
            NameBoxKind::DeviceTag(_) => (tr!("commands.actions.edit_tag"), tr!("cables.editor.tag")),
            NameBoxKind::PanelLength(..) => (tr!("commands.actions.edit_length"), tr!("shell.name_box.length_mm")),
            NameBoxKind::PanelSize(_, "fittedplate") => (tr!("commands.actions.edit_size"), tr!("shell.name_box.plate_size_mm")),
            NameBoxKind::PanelSize(..) => (tr!("commands.actions.edit_size"), tr!("shell.name_box.cut_out_size_mm")),
            NameBoxKind::ReferenceName(_) => (tr!("commands.actions.edit_name"), tr!("history.panel.name")),
        };
        let mut enter = false;
        let shown = ecad_widgets::dialog::Dialog::new(egui::Id::unique("ecad.page_name_box"), heading, "ecad.page_name_box").small().show(
            ctx,
            |ui| {
                let id = egui::Id::unique("ecad.page_name_box.field");
                let field = ecad_widgets::control::TextEntry::new(&mut b.text, label).id(id).show(ui);
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    enter = true;
                } else if !b.focused {
                    field.request_focus();
                    if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
                        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(b.text.chars().count()));
                        state.cursor.set_char_range(Some(all));
                        state.store(ui.ctx(), id);
                        b.focused = true;
                    }
                }
                if let Some(e) = &b.error {
                    ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
                }
            },
            |ui| {
                use ecad_widgets::prim::Kind;
                let ok = ecad_widgets::dialog::action(ui, "OK", Kind::Primary, "OK", None).clicked();
                let cancel = ecad_widgets::dialog::action(ui, "Cancel", Kind::Secondary, "Cancel", None).clicked();
                (ok, cancel)
            },
        );
        let ok = enter || shown.footer.0;
        let cancel = shown.footer.1 || shown.closed;
        // The key that closed the box is the box's: the command line must not take it too.
        if ok || cancel {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            crate::shell::keys::take_escape(ctx);
        }
        if cancel {
            self.cancel_name_box();
        } else if ok {
            self.confirm_name_box();
        }
    }
}

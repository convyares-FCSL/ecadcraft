//! Settings ▸ Project info and Settings ▸ Text styles: the Project info copy laid out as cards, and the text
//! styles table. Their copy is the app's `project_props`, filled from `projectprops {}` when the
//! section is shown; Save (OK) writes the changed fields as before (one transaction per line) and
//! closes Settings, Cancel writes nothing.
//!
//! Project info shows a picture of the title block with the project's fields lit where they print
//! ([`crate::title_blocks::picture`]), a box for each of them, the default function and location, and the free properties.
//! The logo is chosen from the project's images and set at once (`projectlogo`).

use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::space;
use eframe::egui::{self, Rect, pos2};

use crate::settings::sheets::{Out, Popout};
use crate::settings::{card, row};
use crate::shell::app::App;
use crate::title_blocks::picture::Prints;
use ecad_electrical::images::commands::{Projectlogo, ProjectlogoParams};
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_electrical::wires::commands::nets::{Wiresettings, WiresettingsParams};
use ecad_model::ImageId;

/// Other properties: the key entry's width, the value's least width, and the room for the remove cross.
/// The narrowest an own property's name box is, and what it has around the name.
const OTHER_KEY_WIDTH: f32 = 110.0;
const OTHER_KEY_ROOM: f32 = 24.0;
const OTHER_VALUE_MIN: f32 = 60.0;
const REMOVE_WIDTH: f32 = 30.0;

/// Said where a project is needed.
pub(crate) const NO_PROJECT: &str = "No project is open.";
/// Save and Cancel (the popouts' stable ids, their author ids).
pub(crate) const OK: &str = "ecad.projectprops.ok";
pub(crate) const CANCEL: &str = "ecad.projectprops.cancel";
/// The logo's stable id.
pub(crate) const LOGO: &str = "ecad.project.logo";

/// Opens the pictured title block in Library ▸ Title blocks.
pub(crate) const EDIT_BLOCK: &str = "settings.project.edit_title_block";

fn small(text: &str) -> egui::RichText {
    egui::RichText::new(text).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3))
}

fn grey(text: &str) -> egui::RichText {
    egui::RichText::new(text).color(ecad_widgets::color(ecad_widgets::SHELL.text_2))
}

/// Settings ▸ Project info.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(NO_PROJECT));
        return;
    }
    if t.dialogs.project_props.as_ref().is_none_or(|d| d.popout != Popout::Info) {
        t.fill_project_props(Popout::Info);
    }
    let name = t.header().name.unwrap_or_default();
    // The project's list, read again only after a commit that could change it.
    // A new location or function is typed in Devices \u{25b8} Structure, where the lists are.
    if let Some(a) = t.settings.adding.take() {
        t.open_structure(Some(a));
        return;
    }
    let mut to_structure = false;
    let sheet = match t.shell.state.sheet {
        crate::canvas::Sheet::Paper => tr!("publish.paper"),
        crate::canvas::Sheet::Follow => tr!("settings.display.follow_the_theme"),
        crate::canvas::Sheet::Dark => tr!("settings.display.dark"),
    };
    // The project's images by name, none first, and which is its logo.
    let (images, was) = t
        .read_doc(|d| {
            let ids = ecad_electrical::images::by_name(d);
            let named = |id: &ImageId| d.images().get(id).map(|i| i.name.to_string()).unwrap_or_default();
            (ids.iter().map(|id| (*id, named(id))).collect::<Vec<_>>(), d.settings().logo)
        })
        .unwrap_or_default();
    let mut logo_names = vec![tr!("settings.project.no_logo")];
    logo_names.extend(images.iter().map(|(_, n)| n.as_str()));
    let logo_was = was.and_then(|l| images.iter().position(|(id, _)| *id == l)).map_or(0, |i| i + 1);
    let mut logo = logo_was;
    t.title_block_picture(ui.ctx());
    let picture = &mut t.settings.title_block;
    let Some(d) = &mut t.dialogs.project_props else { return };
    let ro = d.read_only;
    let mut edit_block = false;
    let mut out = None;
    let full = ui.max_rect();
    let foot_h = 44.0;
    let body = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - foot_h));
    let gap = space::XL;
    crate::settings::in_rect(ui, body, "settings.project.body", |ui| {
        egui::ScrollArea::vertical().id_salt("settings.project.scroll").auto_shrink([false, false]).show(ui, |ui| {
            let caption = picture.caption();
            card(
                ui,
                tr!("inspector.page.title_block"),
                |ui| {
                    // It leaves Settings: what is typed is saved or cancelled first.
                    let clean = matches!(d.line(), Ok(None));
                    let b = ui
                        .add_enabled(clean, ecad_widgets::prim::Button::new(tr!("settings.project.edit_title_block")).small())
                        .on_disabled_hover_text(tr!("settings.project.save_first"));
                    ecad_widgets::prim::author_id(&b, EDIT_BLOCK);
                    edit_block = b.clicked();
                    if let Some(caption) = &caption {
                        ui.label(grey(caption));
                    }
                },
                |ui| {
                    picture.show(ui, &d.fields);
                    ui.add_space(space::XS);
                    ui.label(small(tr!("settings.project.lit_where_it_prints")));
                    ui.add_space(space::S);
                    let label = tr!("title_blocks.canvas.logo");
                    row(ui, label, |ui| {
                        ui.add_enabled_ui(!ro, |ui| Select::new(&mut logo, &logo_names, label).author_id(LOGO).show(ui));
                    });
                    ui.add(egui::Label::new(small(tr!("settings.project.logo_note"))).wrap());
                },
            );
            ui.add_space(space::L);
            ui.spacing_mut().item_spacing.x = gap;
            ui.columns(2, |sides| {
                let [left, right] = sides else { return };
                for ui in [&mut *left, &mut *right] {
                    ui.spacing_mut().item_spacing.x = space::S;
                }
                let ui = left;
                card(
                    ui,
                    tr!("inspector.checks_tab.project"),
                    |_| {},
                    |ui| {
                        row(ui, tr!("history.panel.name"), |ui| ui.label(grey(&name)));
                        let mut typing = None;
                        for (k, label) in [
                            ("title", tr!("settings.project.project_title")),
                            ("project_number", tr!("settings.project.project_number")),
                            ("drawing_number", tr!("title_blocks.list.drawing_number")),
                            ("customer", tr!("settings.project.customer")),
                            ("site", tr!("settings.project.site")),
                            ("company", tr!("settings.project.company")),
                            ("status", tr!("cables.list.status")),
                        ] {
                            let v = d.fields.entry(k.to_string()).or_default();
                            row(ui, label, |ui| {
                                let id = format!("ecad.projectprops.{k}");
                                let r = ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, label).author_id(&id).show(ui)).inner;
                                if picture.go.as_deref() == Some(k) {
                                    r.request_focus();
                                    r.scroll_to_me(None);
                                    picture.go = None;
                                }
                                if r.has_focus() {
                                    typing = Some(k);
                                }
                            });
                            let note = match picture.prints(k) {
                                Prints::Here => continue,
                                Prints::Elsewhere => tr!("settings.project.printed_elsewhere"),
                                Prints::Nowhere => tr!("settings.project.printed_nowhere"),
                            };
                            row(ui, "", |ui| ui.label(small(note)));
                        }
                        picture.typing = typing;
                        if !d.others.is_empty() || !ro {
                            ui.add_space(space::S);
                            ecad_widgets::prim::read_value(ui, tr!("settings.project.other_properties"));
                            let mut remove = None;
                            // As wide as the longest name, all alike.
                            let widest = d
                                .others
                                .iter()
                                .map(|(k, _)| crate::shell::bar::text_width(ui, k, ecad_widgets::tokens::ui_type::BODY) + OTHER_KEY_ROOM)
                                .fold(OTHER_KEY_WIDTH, f32::max);
                            let key_w = widest.min(ui.available_width() - REMOVE_WIDTH - 2.0 * space::S - OTHER_VALUE_MIN);
                            for (i, (k, v)) in d.others.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    let (key_name, value_name) =
                                        (format!("ecad.projectprops.other.{i}.key"), format!("ecad.projectprops.other.{i}.value"));
                                    ui.add_enabled_ui(!ro, |ui| {
                                        TextEntry::new(k, tr!("history.panel.name")).author_id(&key_name).width(key_w).show(ui)
                                    });
                                    let w = (ui.available_width() - REMOVE_WIDTH).max(OTHER_VALUE_MIN);
                                    ui.add_enabled_ui(!ro, |ui| {
                                        TextEntry::new(v, tr!("settings.sheets.value")).author_id(&value_name).width(w).show(ui)
                                    });
                                    if !ro && ui.small_button("×").on_hover_text(tr!("cables.editor.remove")).clicked() {
                                        remove = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = remove {
                                d.others.remove(i);
                            }
                            if !ro && ui.add(ecad_widgets::prim::Button::new(tr!("settings.project.property")).small()).clicked() {
                                d.others.push((String::new(), String::new()));
                            }
                        }
                    },
                );
                let ui = right;
                card(
                    ui,
                    tr!("settings.project.functions_and_locations"),
                    |_| {},
                    |ui| {
                        for (k, label) in [("function", tr!("settings.project.function")), ("location", tr!("settings.project.location"))] {
                            let v = d.fields.entry(k.to_string()).or_default();
                            row(ui, label, |ui| {
                                let id = format!("ecad.projectprops.{k}");
                                ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, label).author_id(&id).show(ui));
                            });
                        }
                        ui.label(
                            egui::RichText::new(tr!("settings.project.the_defaults_for_new_pages"))
                                .small()
                                .color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
                        );
                        ui.add_space(space::S);
                        // The lists themselves are in Devices \u{25b8} Structure: one place to edit them.
                        if ui.add(ecad_widgets::prim::Button::new(tr!("settings.project.open_devices_structure")).small()).clicked() {
                            to_structure = true;
                        }
                    },
                );
                ui.add_space(space::L);
                card(
                    ui,
                    tr!("settings.project.defaults_for_this_project"),
                    |_| {},
                    |ui| {
                        row(ui, tr!("inspector.page.sheet"), |ui| ui.label(grey(tr!("settings.project.set_in_sheet_and_frame"))));
                        row(ui, tr!("settings.display.sheet_colour"), |ui| ui.label(grey(sheet)));
                    },
                );
            });
        });
    });
    if to_structure {
        t.open_structure(None);
        return;
    }
    if edit_block {
        t.open_pictured_title_block();
        return;
    }
    // The foot: Save and Cancel, as the popout's OK and Cancel.
    let foot = Rect::from_min_max(pos2(full.left(), full.bottom() - foot_h), full.max);
    crate::settings::in_rect(ui, foot, "settings.project.foot", |ui| {
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            if let Some(e) = &d.error {
                ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let c = ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small());
                ecad_widgets::prim::author_id(&c, CANCEL);
                if c.clicked() {
                    out = Some(Out::Close);
                }
                if !ro {
                    let line = d.line();
                    let ok = ui.add_enabled(
                        line.is_ok(),
                        ecad_widgets::prim::Button::new(tr!("reports.panel.save")).kind(ecad_widgets::prim::Kind::Primary).small(),
                    );
                    ecad_widgets::prim::author_id(&ok, OK);
                    if ok.clicked() {
                        out = Some(match line {
                            Ok(Some(l)) => Out::Run(l),
                            _ => Out::Close,
                        });
                    }
                }
            });
        });
    });
    if logo != logo_was {
        let image = logo.checked_sub(1).and_then(|i| images.get(i)).map(|(id, _)| *id);
        if let Err(e) = t.call::<Projectlogo>(ProjectlogoParams { image })
            && let Some(d) = &mut t.dialogs.project_props
        {
            d.error = Some(e.to_string());
        }
    }
    if let Some(o) = out {
        t.project_props_out(o);
    }
}

impl App {
    /// Fill the Project info or Project settings copy from `projectprops {}` (reads only).
    pub fn fill_project_props(&mut self, popout: Popout) {
        let read_only = self.header().read_only;
        match self.call::<Projectprops>(ProjectpropsParams::default()) {
            Ok(v) => {
                let mut d = crate::settings::sheets::ProjectProps::from_reply(&v, read_only, popout);
                if popout == Popout::Settings {
                    // The Text section reads `textstyle {}`; the wire
                    // label rows read `wiresettings {}` (reads only).
                    d.text = self
                        .call::<ecad_drawing_style::text::commands::Textstyle>(Default::default())
                        .ok()
                        .map(|t| crate::settings::text_styles::TextSection::from_reply(&t));
                    d.labels =
                        self.call::<Wiresettings>(WiresettingsParams::default()).ok().map(|w| crate::settings::sheets::WireLabels::from_reply(&w));
                }
                self.dialogs.project_props = Some(d);
            }
            Err(e) => self.cad.session.echo(e.to_string()),
        }
    }

    /// What the Project or Text styles section asked for: OK runs its lines (`projectprops`,
    /// then `textstyle` and `wiresettings`; the first refusal stops and is shown) and closes
    /// Settings; Cancel closes it.
    pub fn project_props_out(&mut self, out: Out) {
        match out {
            Out::Run(lines) => match lines.lines().find_map(|l| self.run_line(l)) {
                None => self.close_settings(),
                Some(e) => {
                    if let Some(d) = &mut self.dialogs.project_props {
                        d.error = Some(e);
                    }
                }
            },
            Out::Close => self.close_settings(),
            Out::OpenRevisions => self.open_revisions(),
            Out::Open(_) | Out::SwitchToMain | Out::MergeIntoMain | Out::Release(_) | Out::OpenFolder(_) => {}
        }
    }
}

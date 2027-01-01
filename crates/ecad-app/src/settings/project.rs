//! Settings ▸ Project: the project's details, its functions and locations, and its logo. Each box is written when it is left
//! ([`crate::settings::leave`]).
//!
//! The details come first: a box for each, the default function and location, and the free properties. Below them is a
//! picture of the title block with those fields lit where they print ([`crate::title_blocks::picture`]).
//! The logo is chosen from the project's images and set at once (`projectlogo`).

use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::settings::sheets::{Part, Popout, ProjectProps};
use crate::settings::{card, row};
use crate::shell::app::App;
use crate::title_blocks::picture::Prints;
use ecad_electrical::images::commands::{Projectlogo, ProjectlogoParams};
use ecad_model::{ImageId, StyleLayer};

/// Other properties: the key entry's width, the value's least width, and the room for the remove cross.
/// The narrowest an own property's name box is, and what it has around the name.
const OTHER_KEY_WIDTH: f32 = 110.0;
const OTHER_KEY_ROOM: f32 = 24.0;
const OTHER_VALUE_MIN: f32 = 60.0;
const REMOVE_WIDTH: f32 = 30.0;

/// Said where a project is needed.
pub(crate) const NO_PROJECT: &str = "No project is open.";
/// The logo's stable id.
pub(crate) const LOGO: &str = "ecad.project.logo";
/// That of the logo for Black printing, and of the company's two.
pub(crate) const LOGO_BLACK: &str = "ecad.project.logo.black";
pub(crate) const COMPANY_LOGO: &str = "ecad.project.logo.company";
pub(crate) const COMPANY_LOGO_BLACK: &str = "ecad.project.logo.company.black";

/// The logo and the one for Black of one level, as they are or as they are being chosen.
type Chosen = (Option<ImageId>, Option<ImageId>);

/// Opens the pictured title block in Library ▸ Title blocks.
pub(crate) const EDIT_BLOCK: &str = "settings.project.edit_title_block";

/// The project's details, in display order.
pub(crate) const DETAILS: [&str; 8] = ["title", "project_number", "drawing_number", "customer", "site", "company", "notice", "status"];

/// The words of the detail `key`.
pub(crate) fn detail_label(key: &str) -> &'static str {
    match key {
        "title" => tr!("settings.project.project_title"),
        "project_number" => tr!("settings.project.project_number"),
        "drawing_number" => tr!("title_blocks.list.drawing_number"),
        "customer" => tr!("settings.project.customer"),
        "site" => tr!("settings.project.site"),
        "company" => tr!("settings.project.company"),
        "notice" => tr!("settings.project.company_notice"),
        _ => tr!("cables.list.status"),
    }
}

fn small(text: &str) -> egui::RichText {
    egui::RichText::new(text).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3))
}

fn grey(text: &str) -> egui::RichText {
    egui::RichText::new(text).color(ecad_widgets::color(ecad_widgets::SHELL.text_2))
}

/// Why `part` was not written, under its field.
fn refusal(ui: &mut egui::Ui, d: &ProjectProps, part: &Part) {
    if let Some(why) = d.why(part) {
        row(ui, "", |ui| ecad_widgets::prim::note(ui, why, ecad_widgets::prim::Tone::Error));
    }
}

/// The choice of a logo from `images`, and under it of the one for Black while there is a logo. `blank` is the word of none.
fn logo_rows(
    ui: &mut egui::Ui, images: &[(ImageId, String)], of: &mut Chosen, blank: &'static str, words: [&'static str; 2], ids: [&'static str; 2],
) {
    let choose = |ui: &mut egui::Ui, of: &mut Option<ImageId>, blank: &str, label: &'static str, id: &'static str| {
        let names: Vec<&str> = std::iter::once(blank).chain(images.iter().map(|(_, n)| n.as_str())).collect();
        let mut at = of.and_then(|l| images.iter().position(|(id, _)| *id == l)).map_or(0, |i| i + 1);
        let was = at;
        row(ui, label, |ui| {
            Select::new(&mut at, &names, label).author_id(id).show(ui);
        });
        if at != was {
            *of = at.checked_sub(1).and_then(|i| images.get(i)).map(|(id, _)| *id);
        }
    };
    choose(ui, &mut of.0, blank, words[0], ids[0]);
    if of.0.is_some() {
        choose(ui, &mut of.1, tr!("settings.project.logo_in_grey"), words[1], ids[1]);
    } else {
        of.1 = None;
    }
}

/// Settings ▸ Project.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(NO_PROJECT));
        return;
    }
    t.follow_project_props(Popout::Info);
    let name = t.header().name.unwrap_or_default();
    // The project's list, read again only after a commit that could change it.
    // A new location or function is typed in Devices \u{25b8} Structure, where the lists are.
    let mut to_structure = false;
    // The project's images by name, and which are its logos and the company's.
    let (images, project_was, company_was) = t
        .read_doc(|d| {
            let ids = ecad_electrical::images::by_name(d);
            let named = |id: &ImageId| d.images().get(id).map(|i| i.name.to_string()).unwrap_or_default();
            (
                ids.iter().map(|id| (*id, named(id))).collect::<Vec<_>>(),
                (d.settings().logo, d.settings().logo_black),
                d.company().map(|c| (c.logo, c.logo_black)),
            )
        })
        .unwrap_or_default();
    let (mut project_logo, mut company_logo) = (project_was, company_was);
    t.title_block_picture(ui.ctx());
    let picture = &mut t.settings.title_block;
    let Some(d) = &mut t.dialogs.project_props else { return };
    let ro = d.read_only;
    let mut edit_block = false;
    let body = ui.max_rect();
    let gap = space::XL;
    crate::settings::in_rect(ui, body, "settings.project.body", |ui| {
        egui::ScrollArea::vertical().id_salt("settings.project.scroll").auto_shrink([false, false]).show(ui, |ui| {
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
                        for k in DETAILS {
                            row(ui, detail_label(k), |ui| {
                                let r = d.detail(ui, k);
                                if picture.go.as_deref() == Some(k) {
                                    r.request_focus();
                                    r.scroll_to_me(None);
                                    picture.go = None;
                                }
                                if r.has_focus() {
                                    typing = Some(k);
                                }
                            });
                            refusal(ui, d, &Part::Field(k.to_string()));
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
                                        TextEntry::new(k, tr!("history.panel.name"))
                                            .author_id(&key_name)
                                            .id(egui::Id::unique(&key_name))
                                            .width(key_w)
                                            .show(ui)
                                    });
                                    let w = (ui.available_width() - REMOVE_WIDTH).max(OTHER_VALUE_MIN);
                                    ui.add_enabled_ui(!ro, |ui| {
                                        TextEntry::new(v, tr!("settings.sheets.value"))
                                            .author_id(&value_name)
                                            .id(egui::Id::unique(&value_name))
                                            .width(w)
                                            .show(ui)
                                    });
                                    if !ro && ui.small_button("×").on_hover_text(tr!("cables.editor.remove")).clicked() {
                                        remove = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = remove {
                                d.others.remove(i);
                            }
                            refusal(ui, d, &Part::Others);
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
                                ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, label).author_id(&id).id(egui::Id::unique(&id)).show(ui));
                            });
                            refusal(ui, d, &Part::Field(k.to_string()));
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
                        row(ui, tr!("inspector.page.sheet"), |ui| ui.label(grey(tr!("settings.project.set_in_sheets"))));
                    },
                );
            });
            ui.spacing_mut().item_spacing.x = space::S;
            ui.add_space(space::L);
            let caption = picture.caption();
            card(
                ui,
                tr!("inspector.page.title_block"),
                |ui| {
                    let b = ui.add(ecad_widgets::prim::Button::new(tr!("settings.project.edit_title_block")).small());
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
                    let none = tr!("settings.project.no_logo");
                    // With no logo of its own the project shows the company's.
                    let blank = if company_logo.is_some_and(|c| c.0.is_some()) { tr!("settings.project.logo_of_company") } else { none };
                    ui.add_enabled_ui(!ro, |ui| {
                        let words = [tr!("title_blocks.canvas.logo"), tr!("settings.project.logo_black")];
                        logo_rows(ui, &images, &mut project_logo, blank, words, [LOGO, LOGO_BLACK]);
                        if let Some(of) = &mut company_logo {
                            let words = [tr!("settings.project.company_logo"), tr!("settings.project.company_logo_black")];
                            logo_rows(ui, &images, of, none, words, [COMPANY_LOGO, COMPANY_LOGO_BLACK]);
                        }
                    });
                    ui.add(egui::Label::new(small(tr!("settings.project.logo_note"))).wrap());
                },
            );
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
    let project = (project_logo != project_was).then_some((project_logo, StyleLayer::Project));
    let company = company_logo.filter(|_| company_logo != company_was).map(|l| (l, StyleLayer::Standard));
    for ((image, black), layer) in project.into_iter().chain(company) {
        if let Err(e) = t.call::<Projectlogo>(ProjectlogoParams { image, black, layer: Some(layer) }) {
            t.cad.session.echo(e.to_string());
        }
    }
    t.settle_project_props(ui.ctx());
}

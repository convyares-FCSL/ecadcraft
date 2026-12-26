//! Settings ▸ Project info and Settings ▸ Text styles: the Project info copy laid out as cards, and the text
//! styles table. Their copy is the app's `project_props`, filled from `projectprops {}` when the
//! section is shown; Save (OK) writes the changed fields as before (one transaction per line) and
//! closes Settings, Cancel writes nothing.
//!
//! Project info shows the fields that exist today (title, drawing number, customer, status, the
//! default function and location, the project's list of functions and locations
//! ([`crate::settings::designations`]), and the free properties). People and approval, where each title
//! block field is filled from, the project's language and units are placeholders: they
//! have no data yet. The logo is chosen from the project's images and set at once (`projectlogo`).

use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::settings::sheets::{Out, Popout};
use crate::settings::{card, dashed_rect, later_row, row};
use crate::shell::app::App;
use crate::shell::bar;
use ecad_electrical::images::commands::{Projectlogo, ProjectlogoParams};
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_electrical::wires::commands::nets::{Wiresettings, WiresettingsParams};
use ecad_model::ImageId;

/// The title block preview, and a field's box in it (smallest width, height).
const PREVIEW_H: f32 = 172.0;
/// The smallest size a title block cell's value is shrunk to before it is cut short.
const MIN_VALUE_SIZE: f32 = 11.0;
const TITLE_FIELD: egui::Vec2 = egui::vec2(10.0, 20.0);
const HAIRLINE: f32 = ecad_widgets::tokens::line::HAIRLINE_PX;

/// Other properties: the key entry's width, the value's least width, and the room for the remove cross.
const OTHER_KEY_WIDTH: f32 = 110.0;
const OTHER_VALUE_MIN: f32 = 60.0;
const REMOVE_WIDTH: f32 = 30.0;

/// Said where a project is needed.
pub(crate) const NO_PROJECT: &str = "No project is open.";
/// Save and Cancel (the popouts' stable ids, their author ids).
pub(crate) const OK: &str = "ecad.projectprops.ok";
pub(crate) const CANCEL: &str = "ecad.projectprops.cancel";
/// The logo's stable id.
pub(crate) const LOGO: &str = "ecad.project.logo";
/// The title block preview's stable id.
pub(crate) const TITLE_BLOCK: &str = "settings.project.title_block";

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
    let page = t.panel.active.and_then(|a| t.panel.rows().iter().find(|r| r.id == a)).map(|r| (r.number.clone(), r.title.clone()));
    // Pages of the Book, as the title block counts them: a report's every sheet is one.
    let pages = t.status().map_or_else(|| t.panel.rows().len(), |s| s.pages);
    // The project's list, read again only after a commit that could change it.
    let designation_rows = crate::settings::designations::rows(t, ui.ctx());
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
    let Some(d) = &mut t.dialogs.project_props else { return };
    let ro = d.read_only;
    let mut out = None;
    let full = ui.max_rect();
    let foot_h = 44.0;
    let body = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - foot_h));
    let gap = space::XL;
    let left_w = ((body.width() - gap) * 0.5).floor();
    let left = Rect::from_min_max(body.min, pos2(body.left() + left_w, body.bottom()));
    let right = Rect::from_min_max(pos2(left.right() + gap, body.top()), body.max);
    crate::settings::in_rect(ui, left, "settings.project.left", |ui| {
        egui::ScrollArea::vertical().id_salt("settings.project.left.scroll").auto_shrink([false, false]).show(ui, |ui| {
            card(
                ui,
                tr!("inspector.checks_tab.project"),
                |_| {},
                |ui| {
                    row(ui, tr!("history.panel.name"), |ui| ui.label(grey(&name)));
                    for (k, label) in [
                        ("title", tr!("settings.project.title")),
                        ("drawing_number", tr!("settings.project.drawing_no")),
                        ("customer", tr!("settings.project.customer")),
                        ("status", tr!("cables.list.status")),
                    ] {
                        let v = d.fields.entry(k.to_string()).or_default();
                        row(ui, label, |ui| {
                            let id = format!("ecad.projectprops.{k}");
                            ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, label).author_id(&id).show(ui));
                        });
                    }
                    later_row(ui, tr!("settings.project.site"), tr!("settings.project.comes_with_project_details"));
                    later_row(ui, tr!("settings.project.customer_reference"), tr!("settings.project.optional_prints_on_the_cover_sheet"));
                    if !d.others.is_empty() || !ro {
                        ui.add_space(space::S);
                        ecad_widgets::prim::read_value(ui, tr!("settings.project.other_properties"));
                        let mut remove = None;
                        for (i, (k, v)) in d.others.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let (key_name, value_name) =
                                    (format!("ecad.projectprops.other.{i}.key"), format!("ecad.projectprops.other.{i}.value"));
                                ui.add_enabled_ui(!ro, |ui| {
                                    TextEntry::new(k, tr!("history.panel.name")).author_id(&key_name).width(OTHER_KEY_WIDTH).show(ui)
                                });
                                let w = (ui.available_width() - REMOVE_WIDTH).max(OTHER_VALUE_MIN);
                                ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, tr!("settings.sheets.value")).author_id(&value_name).width(w).show(ui));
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
            ui.add_space(space::L);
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
                    let n = |a| designation_rows.entries(a).len();
                    ui.label(
                        egui::RichText::new(format!(
                            "{} \u{b7} {}",
                            tr!("devices.structure.n_location", n = n(ecad_electrical::locations::designations::Aspect::Location) as u64),
                            tr!("devices.structure.n_function", n = n(ecad_electrical::locations::designations::Aspect::Function) as u64)
                        ))
                        .small()
                        .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
                    );
                    if ui.add(ecad_widgets::prim::Button::new(tr!("settings.project.open_devices_structure")).small()).clicked() {
                        to_structure = true;
                    }
                },
            );
        });
    });
    if to_structure {
        t.open_structure(None);
        return;
    }
    let title = d.fields.get("title").cloned().unwrap_or_default();
    let number = d.fields.get("drawing_number").cloned().unwrap_or_default();
    let function = d.fields.get("function").cloned().unwrap_or_default();
    let location = d.fields.get("location").cloned().unwrap_or_default();
    crate::settings::in_rect(ui, right, "settings.project.right", |ui| {
        egui::ScrollArea::vertical().id_salt("settings.project.right.scroll").auto_shrink([false, false]).show(ui, |ui| {
            card(
                ui,
                tr!("inspector.page.title_block"),
                |_| {},
                |ui| {
                    let shown = if title.is_empty() { name.clone() } else { title.clone() };
                    let (n, page_title) = page.clone().unwrap_or_default();
                    let of =
                        if n.is_empty() { String::new() } else { tr!("settings.project.n_of_pages", n = n.to_string(), pages = pages.to_string()) };
                    title_block(
                        ui,
                        &[
                            (tr!("inspector.checks_tab.project"), &shown),
                            (tr!("pages.project_panel.page_title"), &page_title),
                            (tr!("cables.detail.page"), &of),
                        ],
                        &[
                            (tr!("settings.project.drawing_no"), &number),
                            (tr!("cables.editor.function"), &function),
                            (tr!("cables.editor.location"), &location),
                            (tr!("history.release_dialog.drawn"), ""),
                            (tr!("publish.revision"), ""),
                        ],
                    );
                    ui.add_space(space::M);
                    later_row(ui, tr!("settings.project.filled_from"), tr!("settings.project.where_each_field_comes_from_comes"));
                    let label = tr!("title_blocks.canvas.logo");
                    row(ui, label, |ui| {
                        ui.add_enabled_ui(!ro, |ui| Select::new(&mut logo, &logo_names, label).author_id(LOGO).show(ui));
                    });
                    let grey = |words: &str| egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3));
                    ui.add(egui::Label::new(grey(tr!("settings.project.logo_note"))).wrap());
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
                    later_row(ui, tr!("settings.appearance.language"), tr!("languages.english"));
                    later_row(ui, tr!("settings.project.units"), "mm");
                },
            );
        });
    });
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

/// The title block preview: two rows of cells, label above value, on paper. A cell
/// with no value yet shows a dashed box. Its accessible name lists the cells that have a value.
fn title_block(ui: &mut egui::Ui, top: &[(&str, &str)], bottom: &[(&str, &str)]) {
    let sheet = crate::canvas::Sheet::Paper.tokens();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_H), egui::Sense::hover());
    // Read out as its cells, label and value, after its name.
    let cells: Vec<String> = top.iter().chain(bottom).filter(|(_, v)| !v.is_empty()).map(|(l, v)| format!("{l}: {v}")).collect();
    let name = format!("{}: {}", tr!("inspector.page.title_block"), cells.join("; "));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
    ecad_widgets::prim::author_id(&resp, TITLE_BLOCK);
    let p = ui.painter();
    p.rect_filled(r, 0.0, ecad_widgets::color(sheet.sheet));
    let ink = ecad_widgets::color(sheet.ink);
    let dim = ecad_widgets::color(sheet.ink_2);
    let st = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
    p.rect_stroke(r, 0.0, st, egui::StrokeKind::Inside);
    let mid = r.top() + r.height() * 0.5;
    p.hline(r.x_range(), mid, st);
    let label_font = bar::font(ui, ui_type::SMALL);
    let cells = |y0: f32, y1: f32, items: &[(&str, &str)], weights: &[f32], big: f32| {
        let total: f32 = weights.iter().sum();
        let mut x = r.left();
        for (i, ((label, value), w)) in items.iter().zip(weights).enumerate() {
            let cw = r.width() * w / total;
            if i > 0 {
                p.vline(x, y0..=y1, st);
            }
            p.text(pos2(x + space::M, y0 + space::M), egui::Align2::LEFT_TOP, *label, label_font.clone(), dim);
            if value.is_empty() {
                dashed_rect(
                    p,
                    Rect::from_min_size(
                        pos2(x + space::M, y1 - space::M - TITLE_FIELD.y - 2.0 * HAIRLINE),
                        vec2((cw - 2.0 * space::M).max(TITLE_FIELD.x), TITLE_FIELD.y),
                    ),
                    dim,
                );
            } else {
                // A value wider than its cell is set smaller until it fits (as a title block's own cells do), never below a
                // readable size; what still does not fit ends in an ellipsis.
                let room = cw - 2.0 * space::M;
                let mut size = big;
                let mut galley = ui.fonts_mut(|f| f.layout_no_wrap((*value).to_string(), ecad_widgets::style::ui_font(size), ink));
                if galley.size().x > room {
                    size = (big * room / galley.size().x).max(MIN_VALUE_SIZE);
                    galley = ui.fonts_mut(|f| f.layout_no_wrap((*value).to_string(), ecad_widgets::style::ui_font(size), ink));
                }
                if galley.size().x > room {
                    let job = egui::text::LayoutJob::simple_singleline((*value).to_string(), ecad_widgets::style::ui_font(size), ink);
                    let mut job = job;
                    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                    galley = ui.fonts_mut(|f| f.layout_job(job));
                }
                p.galley(pos2(x + space::M, y1 - space::M - galley.size().y), galley, ink);
            }
            x += cw;
        }
    };
    cells(r.top(), mid, top, &[3.0, 3.6, 2.4], 20.0);
    cells(mid, r.bottom(), bottom, &[3.0, 1.5, 1.9, 1.3, 1.3], 18.0);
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

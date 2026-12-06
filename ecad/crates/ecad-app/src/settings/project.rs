//! Settings ▸ Project info and Settings ▸ Pages and sheets: the Project
//! info and Project settings popouts, laid out as
//! cards. Their copy is the app's `project_props`, filled from `projectprops {}` when the
//! section is shown; Save (OK) writes the changed fields as before (one transaction per line) and
//! closes Settings, Cancel writes nothing.
//!
//! Project info shows the fields that exist today (title, drawing number, customer, status, the
//! default function and location, the project's list of functions and locations
//! ([`crate::settings::designations`]), and the free properties). People and approval, where each title
//! block field is filled from, the
//! customer logo, revision letters and the project's language and units are placeholders: they
//! have no data yet.

use cadcraft_ui_egui::i18n;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::settings::sheets::{Out, Part, Popout};
use crate::settings::{card, dashed_rect, later_row, row};
use crate::shell::app::App;
use crate::shell::bar;
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_electrical::wires::commands::nets::{Wiresettings, WiresettingsParams};

/// The title block preview, and a field's box in it (smallest width, height).
const PREVIEW_H: f32 = 172.0;
const TITLE_FIELD: egui::Vec2 = egui::vec2(10.0, 20.0);
const HAIRLINE: f32 = ecad_widgets::tokens::line::HAIRLINE_PX;

/// Other properties: the key entry's width, the value's least width, and the room for the remove cross.
const OTHER_KEY_WIDTH: f32 = 110.0;
const OTHER_VALUE_MIN: f32 = 60.0;
const REMOVE_WIDTH: f32 = 30.0;

/// Pages and sheets' two tabs.
/// The tabs' element name: each tab is this, a dot, its words in lower case.
pub(crate) const TABS_NAME: &str = "ecad.settings.pages.tabs";
pub(crate) const TABS: [&str; 3] = ["Page types", "Text styles", "Potentials"];
/// Said where a project is needed.
pub(crate) const NO_PROJECT: &str = "No project is open.";
/// Save and Cancel (the popouts' names).
pub(crate) const OK: &str = "ecad.projectprops.ok";
pub(crate) const CANCEL: &str = "ecad.projectprops.cancel";
/// The title block preview.
pub(crate) const TITLE_BLOCK: &str = "settings.project.title_block";

fn grey(text: &str) -> egui::RichText {
    egui::RichText::new(text).color(ecad_widgets::color(ecad_widgets::SHELL.text_2))
}

/// Settings ▸ Project info.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, i18n::t(NO_PROJECT));
        return;
    }
    if t.dialogs.project_props.as_ref().is_none_or(|d| d.popout != Popout::Info) {
        t.fill_project_props(Popout::Info);
    }
    let name = t.header().name.unwrap_or_default();
    let page = t.panel.active.and_then(|a| t.panel.rows().iter().find(|r| r.id == a)).map(|r| (r.number.clone(), r.title.clone()));
    let pages = t.panel.rows().len();
    // The project's list, read again only after a commit that could change it.
    let designation_rows = crate::settings::designations::rows(t, ui.ctx());
    if let Some(a) = t.settings.adding.take() {
        crate::settings::designations::start_adding(ui.ctx(), a);
    }
    let mut designation_ask: crate::settings::designations::Ask = None;
    let sheet = match t.shell.state.sheet {
        crate::canvas::Sheet::Paper => i18n::t("Paper"),
        crate::canvas::Sheet::Follow => i18n::t("Follow the theme"),
        crate::canvas::Sheet::Dark => i18n::t("Dark"),
    };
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
                i18n::t("Project"),
                |_| {},
                |ui| {
                    row(ui, i18n::t("Name"), |ui| ui.label(grey(&name)));
                    for (k, label) in [
                        ("title", i18n::t("Title")),
                        ("drawing_number", i18n::t("Drawing no.")),
                        ("customer", i18n::t("Customer")),
                        ("status", i18n::t("Status")),
                    ] {
                        let v = d.fields.entry(k.to_string()).or_default();
                        row(ui, label, |ui| {
                            let name = format!("ecad.projectprops.{k}");
                            ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, &name).show(ui));
                        });
                    }
                    later_row(ui, i18n::t("Site"), i18n::t("Comes with project details"));
                    later_row(ui, i18n::t("Customer reference"), i18n::t("Optional, prints on the cover sheet"));
                    if !d.others.is_empty() || !ro {
                        ui.add_space(space::S);
                        ecad_widgets::prim::read_value(ui, i18n::t("Other properties"));
                        let mut remove = None;
                        for (i, (k, v)) in d.others.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let (key_name, value_name) =
                                    (format!("ecad.projectprops.other.{i}.key"), format!("ecad.projectprops.other.{i}.value"));
                                ui.add_enabled_ui(!ro, |ui| TextEntry::new(k, &key_name).width(OTHER_KEY_WIDTH).show(ui));
                                let w = (ui.available_width() - REMOVE_WIDTH).max(OTHER_VALUE_MIN);
                                ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, &value_name).width(w).show(ui));
                                if !ro && ui.small_button("×").on_hover_text(i18n::t("Remove")).clicked() {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            d.others.remove(i);
                        }
                        if !ro && ui.add(ecad_widgets::prim::Button::new(i18n::t("+ Property")).small()).clicked() {
                            d.others.push((String::new(), String::new()));
                        }
                    }
                },
            );
            ui.add_space(space::L);
            card(
                ui,
                i18n::t("People and approval"),
                |_| {},
                |ui| {
                    later_row(ui, i18n::t("Drawn by"), i18n::t("Comes with people and approval"));
                    later_row(ui, i18n::t("Checked by"), i18n::t("Name, at release"));
                    later_row(ui, i18n::t("Approved by"), i18n::t("Name, at release"));
                    later_row(ui, i18n::t("Release needs"), i18n::t("Nobody · Checked · Checked and approved"));
                },
            );
            ui.add_space(space::L);
            card(
                ui,
                i18n::t("Functions and locations"),
                |_| {},
                |ui| {
                    for (k, label) in [("function", i18n::t("Function, =")), ("location", i18n::t("Location, +"))] {
                        let v = d.fields.entry(k.to_string()).or_default();
                        row(ui, label, |ui| {
                            let name = format!("ecad.projectprops.{k}");
                            ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, &name).show(ui));
                        });
                    }
                    ui.label(
                        egui::RichText::new(i18n::t("The defaults for new pages.")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
                    );
                    ui.add_space(space::S);
                    designation_ask = crate::settings::designations::body(ui, &designation_rows, ro);
                },
            );
        });
    });
    let title = d.fields.get("title").cloned().unwrap_or_default();
    let number = d.fields.get("drawing_number").cloned().unwrap_or_default();
    let function = d.fields.get("function").cloned().unwrap_or_default();
    let location = d.fields.get("location").cloned().unwrap_or_default();
    let revision = d.revision.clone();
    let mut revisions = false;
    crate::settings::in_rect(ui, right, "settings.project.right", |ui| {
        egui::ScrollArea::vertical().id_salt("settings.project.right.scroll").auto_shrink([false, false]).show(ui, |ui| {
            card(
                ui,
                i18n::t("Title block"),
                |_| {},
                |ui| {
                    let shown = if title.is_empty() { name.clone() } else { title.clone() };
                    let (n, page_title) = page.clone().unwrap_or_default();
                    let of = if n.is_empty() {
                        String::new()
                    } else {
                        i18n::format("{n}  of {pages}", &[("n", n.to_string()), ("pages", pages.to_string())])
                    };
                    title_block(
                        ui,
                        &[(i18n::t("Project"), &shown), (i18n::t("Page title"), &page_title), (i18n::t("Page"), &of)],
                        &[
                            (i18n::t("Drawing no."), &number),
                            (i18n::t("Function"), &function),
                            (i18n::t("Location"), &location),
                            (i18n::t("Drawn"), ""),
                            (i18n::t("Revision"), ""),
                        ],
                    );
                    ui.add_space(space::M);
                    later_row(ui, i18n::t("Filled from"), i18n::t("Where each field comes from: comes later"));
                    later_row(ui, i18n::t("Customer logo"), i18n::t("Drop an image: comes later"));
                },
            );
            ui.add_space(space::L);
            card(
                ui,
                i18n::t("Revisions"),
                |ui| {
                    revisions = ui.add(ecad_widgets::prim::Button::new(i18n::t("Revisions…")).small()).clicked();
                },
                |ui| {
                    row(ui, i18n::t("Current"), |ui| ui.label(grey(revision.trim_start_matches(i18n::t("Current: ")))));
                    later_row(ui, i18n::t("Revision letters"), i18n::t("A, B, C · 01, 02, 03 · P1, P2 then A"));
                    ui.label(
                        egui::RichText::new(i18n::t("The pending mark is set in Pages and sheets."))
                            .small()
                            .color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
                    );
                },
            );
            ui.add_space(space::L);
            card(
                ui,
                i18n::t("Defaults for this project"),
                |_| {},
                |ui| {
                    row(ui, i18n::t("Sheet"), |ui| ui.label(grey(i18n::t("Set in Pages and sheets"))));
                    row(ui, i18n::t("Sheet colour"), |ui| ui.label(grey(sheet)));
                    later_row(ui, i18n::t("Language"), i18n::t("English"));
                    later_row(ui, i18n::t("Units"), "mm");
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
                let c = ui.add(ecad_widgets::prim::Button::new(i18n::t("Cancel")).small());
                c.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, CANCEL));
                if c.clicked() {
                    out = Some(Out::Close);
                }
                if !ro {
                    let line = d.line();
                    let ok = ui
                        .add_enabled(line.is_ok(), ecad_widgets::prim::Button::new(i18n::t("Save")).kind(ecad_widgets::prim::Kind::Primary).small());
                    ok.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, line.is_ok(), OK));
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
    if revisions {
        t.open_revisions();
    }
    if let Some(o) = out {
        t.project_props_out(o);
    }
    // The card's edits are immediate commands.
    if let Some(cmd) = designation_ask {
        let _ = t.run_line(&cmd);
    }
}

/// The title block preview: two rows of cells, label above value, on paper. A cell
/// with no value yet shows a dashed box.
fn title_block(ui: &mut egui::Ui, top: &[(&str, &str)], bottom: &[(&str, &str)]) {
    let sheet = crate::canvas::Sheet::Paper.tokens();
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_H), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, TITLE_BLOCK));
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
            let cell = Rect::from_min_max(pos2(x, y0), pos2(x + cw, y1));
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
                p.with_clip_rect(cell.shrink(2.0)).text(
                    pos2(x + space::M, y1 - space::M),
                    egui::Align2::LEFT_BOTTOM,
                    *value,
                    ecad_widgets::style::ui_font(big),
                    ink,
                );
            }
            x += cw;
        }
    };
    cells(r.top(), mid, top, &[3.0, 3.6, 2.4], 20.0);
    cells(mid, r.bottom(), bottom, &[3.0, 1.5, 1.9, 1.3, 1.3], 18.0);
}

/// Settings ▸ Pages and sheets: the Project settings popout (sheet, references, tags, revisions,
/// numbering, wires) on its first tab, the text styles on the second, the potentials on the third.
pub(crate) fn pages(t: &mut App, ui: &mut egui::Ui) {
    use crate::settings::Section;
    let now = match t.settings.section {
        Section::TextStyles => 1,
        Section::Potentials => 2,
        _ => 0,
    };
    let mut i = now;
    ecad_widgets::prim::Segmented::new(&mut i, &TABS.map(i18n::t)).name(TABS_NAME).show(ui);
    if i != now {
        t.settings.section = [Section::Pages, Section::TextStyles, Section::Potentials].get(i).copied().unwrap_or(Section::Pages);
    }
    ui.add_space(space::M);
    match i {
        // The page type table; the sheet and numbering rows are folded under it.
        0 => {
            crate::settings::pages::show(t, ui);
            return;
        }
        2 => {
            if !t.project_open() {
                ecad_widgets::prim::read_value(ui, i18n::t(NO_PROJECT));
                return;
            }
            ui.set_max_width(900.0);
            egui::ScrollArea::vertical().id_salt("settings.potentials.scroll").auto_shrink([false, false]).show(ui, |ui| t.potentials_section(ui));
            return;
        }
        _ => {}
    }
    ui.set_max_width(900.0);
    ecad_widgets::prim::read_value(ui, i18n::t("Each kind of text: its height, weight and font, and whether it is shown. Also listed in Standards."));
    ui.add_space(space::S);
    body(t, ui, Popout::Settings, Part::Text);
}

/// The copy of `popout` drawn as `part`, filled first if there is none of that popout.
pub(crate) fn body(t: &mut App, ui: &mut egui::Ui, popout: Popout, part: Part) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, i18n::t(NO_PROJECT));
        return;
    }
    if t.dialogs.project_props.as_ref().is_none_or(|d| d.popout != popout) {
        t.fill_project_props(popout);
    }
    let Some(d) = &mut t.dialogs.project_props else { return };
    if let Some(out) = d.show_in(ui, part) {
        t.project_props_out(out);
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

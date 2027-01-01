//! The About view: what is installed, for reading and to copy into a report, where ECAD is kept, and the licences:
//! our own, and those of everything the program holds from others, where it came with their list.

use std::collections::BTreeSet;

use ecad_text_macros::tr;
use ecad_widgets::prim::{self, SectionHeader};
use ecad_widgets::tokens::{Icon, size, space, ui_type};
use ecad_widgets::{control, paging, panel};
use eframe::egui::{self, Rect, pos2, vec2};

use super::licences::Licences;
use super::{news, words};
use crate::shell::app::App;
use crate::shell::help::page::TEXT_W;
use crate::shell::{bar, report_problem, status_bar, title_bar, web};

/// The icon behind the view: the widest it is, the room at the left it leaves to the words, and how strongly it shows
/// on a dark ground and on a light one.
const ICON: f32 = 720.0;
const WORDS: f32 = 420.0;
const STRENGTH: [f32; 2] = [0.18, 0.12];

const GITHUB: &str = "https://github.com/convyares-FCSL/ecadcraft";
/// The highest an open licence stands, also where the page has less room left; a longer one scrolls.
const LICENCE_H: f32 = 320.0;

/// Whose licence it is, and its texts.
type Licence = (&'static str, &'static [&'static str]);

/// Our own.
const OURS: Licence = ("ECADCraft", &[include_str!("../../../../../LICENSE-MIT"), include_str!("../../../../../LICENSE-APACHE")]);
const NOTICE: &str = include_str!("../../../../../NOTICE");

/// How many things from others stand on a page.
const ROWS: usize = 8;
/// The list of them, and a row of it with its place.
const OTHERS: &str = "ecad.home.about.others";

/// What is open.
#[derive(Default)]
pub(crate) struct About {
    /// The notices (0) and our own licence (1).
    open: BTreeSet<usize>,
    /// The things from others, read once.
    others: Option<Others>,
    /// The one of them whose texts are shown.
    picked: Option<usize>,
}

/// The list of the things from others.
enum Others {
    Listed(Licences),
    /// The program came without it.
    Missing,
    /// It can't be read, with the system's words when it was the system that could not.
    Unreadable(Option<std::io::Error>),
}

/// The day this was built, `2026-01-31` in UTC; `None` when the build did not say.
fn built() -> Option<String> {
    let seconds = env!("ECAD_BUILT").parse().ok()?;
    chrono::DateTime::from_timestamp(seconds, 0).map(|t| t.format("%Y-%m-%d").to_string())
}

/// What is installed and what it runs on, each with its name. Nothing of the project or the person is in it.
fn details(ctx: &egui::Context, has_opc_ua: bool) -> Vec<(&'static str, String)> {
    let code = crate::text::current();
    let language = crate::languages::Language::parse(code).and_then(crate::languages::Language::native_name).unwrap_or(code);
    let mut all = vec![(tr!("publish.version"), title_bar::build_line())];
    all.extend(built().map(|day| (tr!("shell.home.built_on"), day)));
    let system = crate::shell::host::host().system.clone();
    all.extend((!system.is_empty()).then(|| (tr!("shell.home.system"), system)));
    all.push((tr!("shell.home.screen"), report_problem::screen(ctx)));
    all.push((tr!("settings.appearance.language"), language.to_string()));
    all.extend(has_opc_ua.then(|| (tr!("settings.style_catalogues.badge_built_in"), tr!("shell.home.built_in_opcua").to_string())));
    all
}

/// Draw the view.
pub(super) fn view(t: &mut App, ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    let room = ui.available_rect_before_wrap();
    let side = (room.width() - WORDS).min(room.height()).clamp(0.0, ICON);
    crate::shell::brand::large(ui, Rect::from_min_size(pos2(room.right() - side, room.top()), vec2(side, side)), STRENGTH[usize::from(!s.dark)]);
    // The words keep clear of the icon.
    ui.set_max_width((room.width() - side - space::XL).min(TEXT_W));
    ui.add_space(space::L);
    words(ui, "ECAD", ui_type::DISPLAY, s.text);
    words(ui, tr!("shell.home.about_what"), ui_type::BODY, s.text_2);
    ui.add_space(space::L);
    let details = details(ui.ctx(), t.has_opc_ua());
    for (name, value) in &details {
        control::row(ui, name, |ui| words(ui, value, ui_type::BODY, s.text));
    }
    control::row(ui, tr!("library.browser.standard"), |ui| words(ui, tr!("shell.home.standard_iso"), ui_type::BODY, s.text));
    let folder = t.in_default_folder("");
    control::row(ui, tr!("shell.home.projects_folder"), |ui| words(ui, &folder, ui_type::BODY, s.text));
    ui.add_space(space::L);
    ui.horizontal(|ui| {
        let copy = ui.add(prim::Button::new(tr!("shell.home.copy_details")));
        prim::author_id(&copy, "ecad.home.about.copy");
        if copy.on_hover_text(tr!("shell.home.copy_details_tip")).clicked() {
            let lines: Vec<String> = details.iter().map(|(name, value)| format!("{name}: {value}")).collect();
            ui.ctx().copy_text(lines.join("\n"));
            status_bar::say(ui.ctx(), tr!("shell.home.copied_details"));
        }
        for (words, address, id) in [
            ("GitHub", GITHUB, "ecad.home.about.github"),
            (crate::text::label(web::DISCORD_NAME), web::DISCORD, "ecad.home.about.discord"),
            (tr!("shell.home.roadmap"), news::ROADMAP, "ecad.home.about.roadmap"),
        ] {
            ui.add_space(space::M);
            if address == web::DISCORD {
                let (at, _) = ui.allocate_exact_size(vec2(size::ICON, size::CONTROL), egui::Sense::hover());
                let at = Rect::from_center_size(at.center(), vec2(size::ICON, size::ICON));
                ecad_widgets::icons::paint(ui.painter(), at, Icon::Chat, ecad_widgets::color(s.accent_text));
            }
            let r = control::link(ui, words);
            prim::author_id(&r, id);
            if r.on_hover_text(address).clicked() {
                web::open(ui.ctx(), address);
            }
        }
    });
    ui.add_space(space::XXL);
    words(ui, tr!("shell.home.licences"), ui_type::CAPTION, s.text_3);
    let notices: Licence = (tr!("shell.home.notices"), &[NOTICE]);
    for (i, (name, texts)) in std::iter::once(&notices).chain([&OURS]).enumerate() {
        licence(ui, &mut t.shell.home.about, i, name, texts);
    }
    ui.add_space(space::L);
    let read = t.files.licences;
    others(ui, &mut t.shell.home.about, read);
    ui.add_space(space::XXL);
}

/// Licence `i`, a fold with its texts under each other.
fn licence(ui: &mut egui::Ui, about: &mut About, i: usize, name: &str, texts: &[&str]) {
    let mut open = about.open.contains(&i);
    let head = SectionHeader::new(&mut open, name).author_id(&format!("ecad.home.licence.{i}")).show(ui);
    panel::hairline(ui, head.rect.x_range());
    if !open {
        about.open.remove(&i);
        return;
    }
    about.open.insert(i);
    texts_view(ui, egui::Id::unique("ecad.home.licence").with(i), name, texts.iter().copied());
}

/// The texts of `name` under each other, to read and copy.
fn texts_view<'a>(ui: &mut egui::Ui, id: egui::Id, name: &str, texts: impl Iterator<Item = &'a str>) {
    egui::ScrollArea::vertical().id_salt(id).max_height(LICENCE_H).min_scrolled_height(LICENCE_H).show(ui, |ui| {
        for text in texts {
            control::code_view(ui, text, name, None);
        }
    });
}

/// What the program holds from others, in pages, and under it the texts of the one picked.
fn others(ui: &mut egui::Ui, about: &mut About, read: fn() -> std::io::Result<String>) {
    let s = ecad_widgets::SHELL;
    let listed = about.others.get_or_insert_with(|| match read() {
        Ok(file) => Licences::read(&file).map_or(Others::Unreadable(None), Others::Listed),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Others::Missing,
        Err(e) => Others::Unreadable(Some(e)),
    });
    let listed = match listed {
        Others::Listed(listed) => listed,
        Others::Missing => return words(ui, tr!("shell.home.others_missing"), ui_type::BODY, s.text_2),
        Others::Unreadable(why) => {
            words(ui, tr!("shell.home.others_unreadable"), ui_type::BODY, s.text_2);
            if let Some(why) = why {
                words(ui, &why.to_string(), ui_type::BODY, s.text_2);
            }
            return;
        }
    };
    words(ui, &tr!("shell.home.others", n = listed.things.len()), ui_type::BODY, s.text_2);
    ui.add_space(space::S);
    let count = listed.things.len();
    let bar = if paging::LongLists::shown(ui.ctx()) == paging::LongLists::Pages { size::ROW_TABLE } else { 0.0 };
    let mut just_picked = false;
    ui.scope(|ui| {
        ui.set_max_height(count.min(ROWS) as f32 * size::ROW_TABLE + bar);
        ui.spacing_mut().item_spacing.y = 0.0;
        paging::list(ui, egui::Id::unique(OTHERS), count, size::ROW_TABLE, None, |ui, i| {
            let Some(thing) = listed.things.get(i) else { return };
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW_TABLE), egui::Sense::click());
            let picked = about.picked == Some(i);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("{}, {}", thing.name, thing.licence)));
            prim::author_id(&r, &format!("{OTHERS}.{i}"));
            if picked || r.hovered() || r.has_focus() {
                ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(if picked { s.accent_soft } else { s.hover }));
            }
            let middle = rect.left() + rect.width() * 0.5;
            for (text, left, right, ink) in [(&thing.name, rect.left(), middle, s.text), (&thing.licence, middle, rect.right(), s.text_2)] {
                let mut job = egui::text::LayoutJob::simple_singleline(text.clone(), bar::font(ui, ui_type::BODY), ecad_widgets::color(ink));
                job.wrap = egui::text::TextWrapping::truncate_at_width(right - left - 2.0 * space::S);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(pos2(left + space::S, rect.center().y - g.size().y / 2.0), g, ecad_widgets::color(ink));
            }
            if r.clicked() {
                about.picked = (!picked).then_some(i);
                just_picked = true;
            }
        });
    });
    let Some(thing) = about.picked.and_then(|i| listed.things.get(i)) else { return };
    let shown = ui.scope(|ui| {
        ui.add_space(space::L);
        words(ui, &format!("{}: {}", thing.name, thing.licence), ui_type::BODY, s.text);
        words(ui, &thing.from, ui_type::BODY, s.text_2);
        ui.add_space(space::S);
        texts_view(ui, egui::Id::unique(OTHERS).with(&thing.name), &thing.name, listed.texts(thing));
    });
    if just_picked {
        shown.response.scroll_to_me(None);
    }
}

//! The About view: what is installed, for reading and to copy into a report, where ECAD is kept, and the licences.

use std::collections::BTreeSet;

use ecad_text_macros::tr;
use ecad_widgets::prim::{self, SectionHeader};
use ecad_widgets::tokens::{Icon, size, space, ui_type};
use ecad_widgets::{control, panel};
use eframe::egui::{self, Rect, pos2, vec2};

use super::{news, words};
use crate::shell::app::App;
use crate::shell::help::page::TEXT_W;
use crate::shell::{report_problem, status_bar, title_bar, web};

/// The icon behind the view: the widest it is, the room at the left it leaves to the words, and how strongly it shows
/// on a dark ground and on a light one.
const ICON: f32 = 720.0;
const WORDS: f32 = 420.0;
const STRENGTH: [f32; 2] = [0.18, 0.12];

const GITHUB: &str = "https://github.com/convyares-FCSL/ecadcraft";
/// The highest an open licence stands; a longer one scrolls.
const LICENCE_H: f32 = 320.0;

/// Whose licence it is, and its texts.
type Licence = (&'static str, &'static [&'static str]);

/// The licences and notices the programs are given out with, each by the name of what it covers.
const LICENCES: &[Licence] = &[
    ("ECADCraft", &[include_str!("../../../../../LICENSE-MIT"), include_str!("../../../../../LICENSE-APACHE")]),
    ("CADCraft", &[include_str!("../../../../../licenses/cadcraft/LICENSE-MIT")]),
    ("IBM Plex Sans", &[include_str!("../../../../../assets/fonts/ibm-plex-sans/OFL.txt")]),
    ("Barlow Semi Condensed", &[include_str!("../../../../../assets/fonts/barlow-semi-condensed/OFL.txt")]),
    ("Hack", &[include_str!("../../../../../licenses/egui-fonts/Hack-Regular.txt")]),
    ("Ubuntu Light", &[include_str!("../../../../../licenses/egui-fonts/UFL.txt")]),
    (
        "jpeg-encoder",
        &[
            include_str!("../../../../../licenses/jpeg-encoder-0.7.1/LICENSE-MIT"),
            include_str!("../../../../../licenses/jpeg-encoder-0.7.1/LICENSE-APACHE"),
            include_str!("../../../../../licenses/jpeg-encoder-0.7.1/LICENSE-IJG"),
            include_str!("../../../../../licenses/jpeg-encoder-0.7.1/SIMD-NOTICE.txt"),
        ],
    ),
    ("option-ext", &[include_str!("../../../../../licenses/option-ext-0.2.0/LICENSE.txt")]),
];
const NOTICE: &str = include_str!("../../../../../NOTICE");

/// The licences open, by place: the notices first, then [`LICENCES`].
#[derive(Default)]
pub(crate) struct About(BTreeSet<usize>);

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
    control::row(ui, tr!("library.browser.standard"), |ui| words(ui, tr!("shell.home.standard_iec"), ui_type::BODY, s.text));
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
    for (i, (name, texts)) in std::iter::once(&notices).chain(LICENCES).enumerate() {
        licence(ui, &mut t.shell.home.about, i, name, texts);
    }
    ui.add_space(space::XXL);
}

/// Licence `i`, a fold with its texts under each other.
fn licence(ui: &mut egui::Ui, about: &mut About, i: usize, name: &str, texts: &[&str]) {
    let mut open = about.0.contains(&i);
    let head = SectionHeader::new(&mut open, name).author_id(&format!("ecad.home.licence.{i}")).show(ui);
    panel::hairline(ui, head.rect.x_range());
    if !open {
        about.0.remove(&i);
        return;
    }
    about.0.insert(i);
    egui::ScrollArea::vertical().id_salt(("ecad.home.licence", i)).max_height(LICENCE_H).show(ui, |ui| {
        for text in texts {
            control::code_view(ui, text, name, None);
        }
    });
}

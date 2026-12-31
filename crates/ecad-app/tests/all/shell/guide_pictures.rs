//! The pictures of the user guides (`docs/images/guides`), taken from the demo project without a screen. [`PICTURES`] is
//! the list: for each picture the page, what is open on it and what is cut out of the window. `cargo xtask
//! guide-pictures` runs [`child_takes_the_pictures`], which takes them all again; no other run writes one.
//!
//! A picture with a part of the window on it is taken twice, in the light theme (`<name>.png`) and in the dark one
//! (`<name>-dark.png`), and Help shows the one of its own theme. A picture of the page alone is the same in both, so it
//! is taken once.

use crate::common::{self};
use std::path::{Path, PathBuf};

use ecad_app::commands::actions;
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_app::shell::theme::Choice;
use ecad_canvas::Input;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_widgets::Theme;
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, shot};
use crate::pages::project_panel::{doc, rev3_app};

/// The folder the pictures are written to, set by `cargo xtask guide-pictures`.
const OUT: &str = "ECAD_GUIDE_PICTURES";
/// No picture is wider than this, in pixels.
const WIDEST: u32 = 1000;
/// All of them together, in bytes: they are in the program.
const MOST: u64 = 3 * 1024 * 1024;
/// The most pictures in one guide.
const A_GUIDE: usize = 3;
/// A corner of the page or of a crop, in millimetres from the page's bottom left corner.
type Mm = [f64; 2];

/// What a picture is cut out of.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    /// The page alone.
    Page,
    /// A part of the window, with the window's own colours on it.
    Window,
    /// One panel, which ends below its last row ([`to_last_row`]).
    Panel,
}

/// One picture: `<guide>-<what it shows>`, the project it is taken in, what it is cut out of, and what sets it up and says
/// where to cut.
struct Picture {
    name: &'static str,
    project: Project,
    of: Of,
    set: fn(&mut Stage) -> Rect,
}

impl Picture {
    /// Its files, and the theme each is taken in.
    fn files(&self) -> Vec<(Theme, String)> {
        let mut files = vec![(Theme::LIGHT, format!("{}.png", self.name))];
        if self.of != Of::Page {
            files.push((Theme::DARK, format!("{}-dark.png", self.name)));
        }
        files
    }
}

#[derive(Clone, Copy)]
enum Project {
    Demo,
    /// A new one: what a guide's reader has at the first step.
    New,
}

const fn page(name: &'static str, project: Project, set: fn(&mut Stage) -> Rect) -> Picture {
    Picture { name, project, of: Of::Page, set }
}

const fn window(name: &'static str, project: Project, set: fn(&mut Stage) -> Rect) -> Picture {
    Picture { name, project, of: Of::Window, set }
}

const fn panel(name: &'static str, project: Project, set: fn(&mut Stage) -> Rect) -> Picture {
    Picture { name, project, of: Of::Panel, set }
}

/// Every picture of the guides.
const PICTURES: &[Picture] = &[
    panel("quick-start-symbol-library", Project::New, |s| {
        s.h.state_mut().start_tool(actions::find("place.symbol").unwrap());
        s.h.run_steps(3);
        s.h.state_mut().shell.tools.symbol_library.query = "coil".into();
        s.h.run_steps(4);
        s.area(("ecad.shell.card", Card::SymbolLibrary.index()))
    }),
    page("quick-start-circuit", Project::New, |s| {
        s.run("place", json!({"symbol": "pbno", "at": [60, 200], "tag": "S01"}));
        s.run("place", json!({"symbol": "coil", "at": [60, 170], "tag": "K01"}));
        s.run("place", json!({"symbol": "no", "at": [90, 170], "tag": "K01"}));
        s.run("wire", json!({"points": [[60, 195], [60, 175]]}));
        s.crop([35.0, 142.0], [105.0, 212.0])
    }),
    window("drawing-wheel", Project::Demo, |s| {
        s.page("Control");
        let r = s.crop([45.0, 104.5], [108.0, 140.5]);
        // On the outline of -K01's coil.
        s.press([77.5, 120.0], PointerButton::Secondary);
        r.shrink2(vec2(120.0, 0.0))
    }),
    window("drawing-prompt", Project::Demo, |s| {
        s.new_page();
        s.run("place", json!({"symbol": "pbno", "at": [60, 200], "tag": "S91"}));
        s.run("place", json!({"symbol": "coil", "at": [100, 180], "tag": "K91"}));
        let r = s.crop_in([40.0, 168.0], [150.0, 208.0], Pos2::new(800.0, 390.0));
        s.tool("wire");
        s.point([60.0, 195.0]);
        s.hover([100.0, 185.0]);
        r.union(s.area("ecad.shell.intent")).union(s.area("ecad.shell.tool_card"))
    }),
    page("wires-order", Project::Demo, |s| {
        s.new_page();
        for (i, x) in [60, 85, 110, 135].into_iter().enumerate() {
            s.run("place", json!({"symbol": "coil", "at": [x, 180], "tag": format!("K9{i}")}));
        }
        s.run("place", json!({"symbol": "mcb1", "at": [40, 215], "tag": "Q91"}));
        s.run("potentialline", json!({"potential": "24V", "from": [35, 200], "to": [145, 200]}));
        s.run("wire", json!({"points": [[40, 210], [40, 200]]}));
        for x in [60, 85, 110, 135] {
            s.run("wire", json!({"points": [[x, 185], [x, 200]]}));
        }
        s.run("showwireorder", json!({"on": true}));
        s.crop([25.0, 165.0], [150.0, 230.0])
    }),
    page("wires-number", Project::Demo, |s| {
        s.new_page();
        for (y, tag) in [(200, "X91"), (180, "X92")] {
            s.run("place", json!({"symbol": "terminal_block", "at": [50, y], "tag": tag}));
            s.run("place", json!({"symbol": "terminal_block", "at": [110, y], "tag": tag}));
            let w = s.run("wire", json!({"points": [[50, y], [110, y]], "potential": "24V"}));
            if y == 180 {
                s.run("wirelabelform", json!({"wires": [w["wire"]], "form": "inline"}));
            }
        }
        s.crop([35.0, 168.0], [125.0, 212.0])
    }),
    page("wires-multi", Project::Demo, |s| {
        s.new_page();
        s.run("place", json!({"symbol": "mcb3", "at": [100, 170], "tag": "Q91"}));
        s.run("multiwire", json!({"points": [[40, 215], [150, 215]], "potentials": ["L1", "L2", "L3", "N", "PE"], "spacing": 5}));
        s.run("multiwire", json!({"points": [[95, 215], [95, 180]], "potentials": ["L1", "L2", "L3"], "spacing": 5}));
        s.crop([50.0, 157.0], [140.0, 222.0])
    }),
    page("references-contact-table", Project::Demo, |s| {
        s.page("Control");
        // The 0 V wire runs under the coil: the table stands clear of it.
        s.run("setdefault", json!({"key": "print.contact_table_gap", "value": "18"}));
        s.crop([49.0, 61.0], [139.0, 125.8])
    }),
    page("references-arrows", Project::Demo, |s| {
        s.new_page();
        for (y, name) in [(200, "24V"), (185, "0V")] {
            s.run("place", json!({"symbol": "terminal_block", "at": [50, y], "tag": "X91"}));
            s.run("place", json!({"symbol": "continuation", "at": [100, y], "rotation": 90, "name": name}));
            s.run("wire", json!({"points": [[50, y], [100, y]], "potential": name}));
        }
        s.crop([35.0, 175.0], [135.0, 210.0])
    }),
    page("references-cable", Project::Demo, |s| {
        s.page("Field");
        s.crop([50.0, 238.0], [120.0, 272.0])
    }),
    panel("connectors-builder", Project::Demo, |s| {
        s.new_page();
        s.h.state_mut().start_tool(actions::find("place.connector").unwrap());
        s.h.run_steps(3);
        for k in ["New", "Both"] {
            s.h.state_mut().cad.session.input(Input::Keyword(k.into())).unwrap();
            s.h.run_steps(3);
        }
        for k in ["m12a", "4", "Usual"] {
            s.answer(k);
        }
        for (pin, text) in [("1", "24 V supply"), ("4", "Level signal")] {
            let name = format!("Description of pin {pin}");
            s.h.get_by_label(&name).focus();
            s.h.run_steps(1);
            s.h.get_by_label(&name).type_text(text);
            s.h.run_steps(2);
        }
        s.area("ecad.shell.tool_card")
    }),
    page("connectors-across-wires", Project::Demo, |s| {
        s.new_page();
        for (i, x) in [50, 60, 70, 80].into_iter().enumerate() {
            s.run("place", json!({"symbol": "terminal_block", "at": [x, 210], "tag": "X91"}));
            s.run("place", json!({"symbol": "terminal_block", "at": [x, 160], "tag": "X92"}));
            s.run("wire", json!({"points": [[x, 210], [x, 160]], "potential": (["L1", "L2", "L3", "N"][i])}));
        }
        s.run(
            "connector",
            json!({"halves": "both", "family": "plain", "pins": 4, "names": "numbers", "layout": "pins", "line": [[45, 185], [85, 185]]}),
        );
        s.crop([30.0, 153.0], [100.0, 217.0])
    }),
    page("panel-layout-plate", Project::Demo, |s| {
        s.page("Panel layout +CP1");
        s.crop([80.0, 215.0], [230.0, 280.0])
    }),
    panel("panel-layout-views", Project::Demo, |s| {
        s.page("Panel layout +CP1");
        s.open(Card::Page);
        for section in ["This page", "Identity", "Views"] {
            s.h.get_all_by_label(section).next().unwrap().click();
            s.h.run_steps(8);
        }
        s.area(("ecad.shell.card", Card::Page.index()))
    }),
    page("panel-layout-drilling", Project::Demo, |s| {
        let page = s.run("newpage", json!({"location": "+CP1", "views": ["door-outside"]}))["page"].clone();
        for tag in ["-S01", "-S02", "-H01"] {
            s.run("setprop", json!({"device": tag, "key": "cut_out", "value": "22.5"}));
        }
        s.run("pageprops", json!({"page": page, "holes_from": "top-left"}));
        s.h.state_mut().show_page(serde_json::from_value(page).unwrap()).unwrap();
        s.h.run_steps(4);
        s.crop([145.0, 205.0], [290.0, 268.0])
    }),
];

/// The app with a project open, and what a picture is set up with.
struct Stage {
    h: Harness<'static, App>,
    deltas: Deltas,
    _folder: tempfile::TempDir,
}

impl Stage {
    fn new(project: Project, theme: Theme, demo: &Path) -> Stage {
        let deltas = Deltas::default();
        let folder = tempfile::tempdir().unwrap();
        let mut app = rev3_app();
        app.shell.state.theme = Choice::One(theme);
        // Neither is printed.
        (app.shell.state.grid, app.shell.state.points_shown) = (false, false);
        let mut h = common::built(common::Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())).app(app));
        h.run_steps(5);
        if matches!(project, Project::Demo) {
            h.state_mut().close_project();
            h.run_steps(2);
            // Of its own: what a picture is set up with is saved in it.
            let own = folder.path().join("demo.ecadproj");
            std::fs::copy(demo, &own).unwrap();
            h.state_mut().open_project(&own.to_string_lossy()).unwrap();
        }
        h.run_steps(4);
        Stage { h, deltas, _folder: folder }
    }

    fn run(&mut self, command: &str, params: Value) -> Value {
        let done = self.h.state_mut().cad.run(command, params.clone());
        self.h.run_steps(2);
        done.unwrap_or_else(|e| panic!("{command} {params}: {e}"))
    }

    /// Show the page with this title.
    fn page(&mut self, title: &str) {
        let d = doc(&mut self.h);
        let named = |p: &&ecad_model::PageId| d.pages()[*p].title == *title;
        let page = d.page_order().iter().find(named).unwrap_or_else(|| panic!("no page {title:?}"));
        self.h.state_mut().show_page(*page).unwrap();
        self.h.run_steps(4);
    }

    /// Add an empty page and show it.
    fn new_page(&mut self) {
        self.run("newpage", json!({"title": "Example"}));
        self.h.run_steps(4);
    }

    /// Bring this part of the page into the middle of the window, as large as a guide shows it, and cut it out.
    fn crop(&mut self, from: Mm, to: Mm) -> Rect {
        self.crop_in(from, to, Pos2::new(930.0, 580.0))
    }

    /// [`Stage::crop`] with its middle at `middle` in the window.
    fn crop_in(&mut self, from: Mm, to: Mm, middle: Pos2) -> Rect {
        let part = Bounds2 { min: Vec2::new(from[0], from[1]), max: Vec2::new(to[0], to[1]) };
        let room = Rect::from_center_size(middle, vec2(860.0, 640.0));
        assert!(self.h.state_mut().fit_bounds(part, room));
        self.h.run_steps(6);
        Rect::from_two_pos(self.screen(from), self.screen(to))
    }

    fn screen(&self, at: Mm) -> Pos2 {
        self.h.state().cad.canvas.xf.expect("a page is shown").to_screen(Vec2::new(at[0], at[1]))
    }

    /// Where a panel over the page is.
    fn area(&mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Rect {
        self.h.run_steps(4);
        let shown = self.h.ctx.memory(|m| m.area_rect(egui::Id::unique(&id)));
        shown.unwrap_or_else(|| panic!("no {id:?}"))
    }

    fn hover(&mut self, at: Mm) {
        let at = self.screen(at);
        self.h.event(Event::PointerMoved(at));
        self.h.run_steps(6);
    }

    fn press(&mut self, at: Mm, button: PointerButton) {
        self.hover(at);
        let pos = self.screen(at);
        for pressed in [true, false] {
            self.h.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
            self.h.run_steps(2);
        }
        self.h.run_steps(4);
    }

    fn tool(&mut self, command: &str) {
        self.h.state_mut().cad.session.start(command).unwrap();
        self.h.run_steps(3);
    }

    fn point(&mut self, at: Mm) {
        self.h.state_mut().cad.session.input(Input::Point(Vec2::new(at[0], at[1]))).unwrap();
        self.h.run_steps(3);
    }

    fn answer(&mut self, word: &str) {
        self.h.state_mut().cad.cmd.buffer = word.into();
        self.h.run_steps(1);
        self.h.state_mut().cad.session.input(Input::Text(word.into())).unwrap();
        self.h.state_mut().cad.cmd.buffer.clear();
        self.h.run_steps(3);
    }

    /// Only this card open, at the right.
    fn open(&mut self, card: Card) {
        for c in Card::ALL {
            self.h.state_mut().shell.state.card_open.open[c.index()] = c == card;
        }
        self.h.run_steps(6);
    }

    /// Cut `part` out of the window and write it.
    fn take(&mut self, part: Rect, of: Of, to: &Path) {
        let whole = shot(&self.h, &self.deltas, to).expect("a graphics adapter, also one in software");
        let cut = whole.region(&part, None);
        let cut = if of == Of::Panel { to_last_row(&cut) } else { cut };
        ecad_canvas::view::control::save_picture(&cut, to).unwrap();
    }
}

/// The picture of a panel without the empty room below its last row.
fn to_last_row(panel: &egui::ColorImage) -> egui::ColorImage {
    /// The panel's edge, its round corners and the handle it is made taller with; also the room left below the last row.
    const EDGE: usize = 12;
    let [wide, high] = panel.size;
    let empty = |y: &usize| {
        let row = &panel.pixels[y * wide + EDGE..(y + 1) * wide - EDGE];
        row.iter().all(|p| *p == row[0])
    };
    let last = (0..high - EDGE).rev().find(|y| !empty(y)).unwrap_or(0);
    panel.region(&Rect::from_min_size(Pos2::ZERO, vec2(wide as f32, (last + 1 + EDGE) as f32)), None)
}

/// A panel with rows down to 40 of its 200 pixels, an edge and a handle at its foot.
#[test]
fn a_panel_ends_below_its_last_row() {
    let (ink, paper) = (egui::Color32::BLACK, egui::Color32::WHITE);
    let mut p = egui::ColorImage::filled([100, 200], paper);
    for (x, y) in [(50, 40), (50, 192), (50, 199)] {
        p.pixels[y * 100 + x] = ink;
    }
    for y in 0..200 {
        (p.pixels[y * 100], p.pixels[y * 100 + 99]) = (ink, ink);
    }
    assert_eq!(to_last_row(&p).size, [100, 53]);
    p.pixels[185 * 100 + 50] = ink;
    assert_eq!(to_last_row(&p).size, [100, 198]);
}

/// Takes every picture again, into the folder `cargo xtask guide-pictures` names.
#[test]
#[ignore = "run by cargo xtask guide-pictures"]
fn child_takes_the_pictures() {
    let Some(out) = std::env::var_os(OUT).map(PathBuf::from) else { return };
    ecad_app::canvas::register_sheet_faces();
    let tmp = tempfile::tempdir().unwrap();
    let demo = PathBuf::from(crate::checks::ui::demo_file(tmp.path()));
    for p in PICTURES {
        for (theme, file) in p.files() {
            println!("{file}");
            let mut s = Stage::new(p.project, theme, &demo);
            let part = (p.set)(&mut s);
            s.take(part, p.of, &out.join(file));
        }
    }
}

/// The program grows by what is in the folder, so it holds what a guide shows and no more. After a picture is added or
/// taken off the list, run `cargo xtask guide-pictures`, and delete the file of one taken off.
#[test]
fn every_picture_is_listed_used_and_small() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    let mut listed: Vec<String> = PICTURES.iter().flat_map(Picture::files).map(|(_, file)| file).collect();
    listed.sort();
    let mut there = Vec::new();
    let mut all = 0;
    for file in std::fs::read_dir(docs.join("images/guides")).unwrap().map(Result::unwrap) {
        let name = file.file_name().into_string().unwrap();
        let bytes = std::fs::read(file.path()).unwrap();
        // A PNG file has its width there.
        let wide = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        assert!(wide <= WIDEST, "{name} is {wide} pixels wide");
        all += bytes.len() as u64;
        there.push(name);
    }
    there.sort();
    assert_eq!(there, listed);
    assert!(all < MOST, "{all} bytes of pictures");
    for p in PICTURES {
        let guide = |n: &str| std::fs::read_to_string(docs.join(format!("user/{n}.md"))).ok();
        // The picture's name starts with its guide's.
        let text = p.name.match_indices('-').find_map(|(i, _)| guide(&p.name[..i])).unwrap_or_else(|| panic!("no guide for {}", p.name));
        assert!(text.contains(&format!("](../images/guides/{}.png)", p.name)), "no guide shows {}", p.name);
        let shown = text.lines().filter(|l| l.trim().starts_with("![")).count();
        assert!(shown <= A_GUIDE, "{shown} pictures in the guide of {}", p.name);
    }
}

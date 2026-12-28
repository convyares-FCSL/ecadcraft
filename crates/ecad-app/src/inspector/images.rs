//! An image in the Device card: the one picked on the page ([`show`]: its name, size and place, and the way to it in
//! the Library), and the images of the device selected ([`device_section`]: a photo, a nameplate, a switch setting).
//!
//! Each change is one command: `modifyplacedimage` for the picked image, `deviceimages` for a device's list.
//!
//! **Update map:** both are read from the project every frame they are shown; a picture's pixels are read once, by
//! Library ▸ Images' previews.
//!
//! Excluded: moving, turning and deleting the picked image, which are the page's own commands.

use ecad_electrical::images::commands::{Deviceimages, DeviceimagesParams, Modifyplacedimage, ModifyplacedimageParams};
use ecad_engine::project::Mapped;
use ecad_model::objects::image::MAX_DEVICE_IMAGES;
use ecad_model::{DeviceId, ImageId, PlacedImage, PlacedImageId, Pt, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::inspector::widgets as w;
use crate::library::images::{ImagePreview, large_picture};
use crate::shell::app::App;

/// Stable ids (author ids) of the picked image's rows.
pub const NAME: &str = "ecad.image.name";
pub const WIDTH: &str = "ecad.image.width";
pub const HEIGHT: &str = "ecad.image.height";
pub const ACROSS: &str = "ecad.image.x";
pub const UP: &str = "ecad.image.y";
pub const TURN: &str = "ecad.image.turn";
pub const IN_LIBRARY: &str = "ecad.image.library";
/// A refusal, under the rows.
pub const ERROR: &str = "ecad.image.error";
/// The device's Images section: its id, the list that adds one, and the buttons that take one off
/// (`ecad.device.images.remove.<n>`).
pub const SECTION: &str = "device-images";
pub const ADD: &str = "ecad.device.images.add";
pub const REMOVE: &str = "ecad.device.images.remove";
/// The most height a device's picture takes.
const PICTURE_H: f32 = 120.0;

/// The image picked on the page shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub placed: PlacedImageId,
    pub at: PlacedImage,
    pub name: String,
}

/// A value being typed, and the last refusal.
#[derive(Debug, Default)]
pub struct ImagesTab {
    of: Option<Picked>,
    edits: std::collections::BTreeMap<&'static str, String>,
    error: Option<String>,
}

/// The image picked, when nothing else is.
pub fn picked(t: &mut App) -> Option<Picked> {
    let &[h] = t.cad.session.selection().as_slice() else { return None };
    let uid = t.cad.session.state().ok()?.uid;
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let map = &p.pages.get(&p.page_of(uid)?)?.map;
        let Some(Mapped::Image(placed)) = map.get(h) else { return None };
        let doc = p.ledger.document();
        let at = doc.placed_images().get(&placed)?.clone();
        let name = doc.images().get(&at.image)?.name.to_string();
        Some(Picked { placed, at, name })
    })
    .ok()
    .flatten()
}

/// `v` as a length is typed: up to two decimals.
pub(crate) fn mm(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The picked image's rows.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &Picked, writable: bool) {
    let tab = &mut t.settings.images_tab;
    if tab.of.as_ref() != Some(v) {
        tab.edits.clear();
        if tab.of.as_ref().is_none_or(|was| was.placed != v.placed) {
            tab.error = None;
        }
        tab.of = Some(v.clone());
    }
    let mut change: Option<ModifyplacedimageParams> = None;
    let same = || ModifyplacedimageParams { placed: v.placed, page: None, at: None, width: None, height: None, turn: None, layer: None };
    ui.add_space(space::M);
    w::read(ui, tr!("library.images.name"), &v.name, NAME);
    let [width, height] = v.at.size;
    let Pt { x, y } = v.at.at;
    let fields = [
        (tr!("settings.sheets.width"), WIDTH, width),
        (tr!("settings.text_styles.height"), HEIGHT, height),
        (tr!("inspector.images.x"), ACROSS, x),
        (tr!("inspector.images.y"), UP, y),
    ];
    for (label, id, now) in fields {
        let shown = mm(now);
        let buf = tab.edits.entry(id).or_insert_with(|| shown.clone());
        let r = w::row(ui, label, |ui| TextEntry::new(buf, label).author_id(id).hint("mm").width(ui.available_width()).read_only(!writable).show(ui));
        if !r.lost_focus() {
            continue;
        }
        let typed = buf.trim().trim_end_matches("mm").trim().replace(',', ".");
        if typed == shown {
            continue;
        }
        match typed.parse::<f64>() {
            Ok(n) if n.is_finite() => {
                use ecad_electrical::commands::input::Point;
                change = Some(match id {
                    WIDTH => ModifyplacedimageParams { width: Some(n), ..same() },
                    HEIGHT => ModifyplacedimageParams { height: Some(n), ..same() },
                    ACROSS => ModifyplacedimageParams { at: Some(Point(Pt::new(n, y))), ..same() },
                    _ => ModifyplacedimageParams { at: Some(Point(Pt::new(x, n))), ..same() },
                });
            }
            _ => {
                tab.error = Some(tr!("inspector.images.not_a_length", typed = typed).to_string());
                tab.edits.remove(id);
            }
        }
    }
    w::read(ui, tr!("inspector.images.turned"), &format!("{}\u{b0}", v.at.turn.word()), TURN);
    if let Some(e) = &tab.error {
        ui.add_space(space::S);
        let l = ui.add(egui::Label::new(w::rich(ui, e, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
        ecad_widgets::prim::author_id(&l, ERROR);
    }
    ui.add_space(space::S);
    let library = w::button(ui, tr!("inspector.images.show_in_library"), false, None);
    ecad_widgets::prim::author_id(&library, IN_LIBRARY);
    if let Some(p) = change {
        let done = t.call::<Modifyplacedimage>(p);
        let tab = &mut t.settings.images_tab;
        tab.error = done.err().map(|e| e.to_string());
        tab.of = None;
    }
    if library.clicked() {
        t.show_in_library(v.at.image);
    }
}

/// What the device's Images section shows.
pub struct DeviceImages {
    device: DeviceId,
    images: Vec<ImagePreview>,
    /// The project's other images, by name.
    others: Vec<(ImageId, String)>,
}

/// What a person asked for in the section.
pub enum Act {
    /// The device has these images now.
    Set(DeviceId, Vec<ImageId>),
    /// Library ▸ Images, with this image picked if one is given.
    Library(Option<ImageId>),
}

/// The images of device `d`.
pub fn of_device(t: &mut App, ctx: &egui::Context, d: DeviceId) -> Option<DeviceImages> {
    let (own, mut others) = t.read_doc(|doc| {
        let own = doc.devices().get(&d).map(|x| x.images.clone()).unwrap_or_default();
        let others: Vec<(ImageId, String)> = doc.images().iter().filter(|(i, _)| !own.contains(i)).map(|(i, x)| (*i, x.name.to_string())).collect();
        (own, others)
    })?;
    others.sort_by(|a, b| ecad_widgets::table::natural_cmp(&a.1, &b.1));
    let images = if own.is_empty() { Vec::new() } else { t.image_previews(ctx, &own) };
    Some(DeviceImages { device: d, images, others })
}

/// The device's **Images** section: each picture with its name and Remove, and a list that adds another.
pub(crate) fn device_section(ui: &mut egui::Ui, folded: &mut w::Folds, full: egui::Rangef, v: &DeviceImages, writable: bool) -> Option<Act> {
    let mut act = None;
    let own = || v.images.iter().map(|i| i.image);
    let count = if v.images.is_empty() { String::new() } else { v.images.len().to_string() };
    w::section(ui, folded, full, SECTION, tr!("library.images.tab"), &count, v.images.is_empty(), |ui| {
        for (n, i) in v.images.iter().enumerate() {
            if let Some(p) = &i.picture {
                large_picture(ui, p, &i.name, PICTURE_H);
            }
            ui.horizontal(|ui| {
                let remove = tr!("cables.editor.remove");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if writable {
                        let r = w::button(ui, remove, false, None);
                        ecad_widgets::prim::author_id(&r, &format!("{REMOVE}.{n}"));
                        if r.clicked() {
                            act = Some(Act::Set(v.device, own().filter(|x| *x != i.image).collect()));
                        }
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if ecad_widgets::prim::read_value(ui, &i.name).clicked() {
                            act = Some(Act::Library(Some(i.image)));
                        }
                    });
                });
            });
            if let Some(why) = i.lost {
                ui.add(egui::Label::new(w::rich(ui, why, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.warning))).wrap());
            }
            ui.add_space(space::S);
        }
        if !writable || v.images.len() >= MAX_DEVICE_IMAGES {
            return;
        }
        if v.others.is_empty() {
            let words = if v.images.is_empty() { tr!("library.images.none_yet") } else { tr!("inspector.images.has_all") };
            ui.add(egui::Label::new(w::rich(ui, words, ui_type::SMALL, w::text_3())).wrap());
            let r = w::button(ui, tr!("inspector.images.open_library"), false, None);
            ecad_widgets::prim::author_id(&r, IN_LIBRARY);
            if r.clicked() {
                act = Some(Act::Library(None));
            }
            return;
        }
        let add = tr!("inspector.images.add");
        let names: Vec<&str> = std::iter::once(add).chain(v.others.iter().map(|(_, n)| n.as_str())).collect();
        let mut k = 0;
        let changed = Select::new(&mut k, &names, add).author_id(ADD).show(ui).changed();
        if changed && let Some((image, _)) = k.checked_sub(1).and_then(|k| v.others.get(k)) {
            act = Some(Act::Set(v.device, own().chain([*image]).collect()));
        }
    });
    act
}

/// Do what the section asked for.
pub fn run(t: &mut App, act: Act) {
    match act {
        Act::Set(device, images) => {
            if let Err(e) = t.call::<Deviceimages>(DeviceimagesParams { device, images: Some(images) }) {
                t.cad.session.echo(e.to_string());
            }
        }
        Act::Library(Some(image)) => t.show_in_library(image),
        Act::Library(None) => {
            t.set_workspace(crate::shell::Workspace::Library);
            t.shell.state.set_tab(crate::shell::Tab::Images);
        }
    }
}

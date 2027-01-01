//! The labels of a panel layout page: the 2D Layout tab's **Tag**, **BOM ref** and **Auto place**, and the Device card's
//! **Labels on this page**. Each runs `panellabel` or `panelautoplace`; nothing is kept here.
//!
//! With devices or panel items picked, Tag and BOM ref change their labels; with nothing picked, the whole page's.

use ecad_electrical::panel::commands::{
    LookOrNone, PanelMoveCmd, PanelMoveParams, Panelautoplace, PanelautoplaceParams, Panellabel, PanellabelParams,
};
use ecad_electrical::reports::Owner;
use ecad_engine::panel::draw::PanelObject;
use ecad_engine::project::Mapped;
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled};
use ecad_model::{DeviceId, PageId, PageKind, PanelItemId};
use ecad_widgets::control::Select;
use eframe::egui;

use crate::commands::ribbon::LabelRun;
use crate::inspector::widgets as w;
use crate::panels::busbar::Lies;
use crate::shell::app::App;
use ecad_text_macros::tr;

/// How a label looks and where it stands; `None` when it is not shown.
type Shown = Option<(LabelLook, LabelPlace)>;

/// The picked device's labels on the panel layout page shown.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelsView {
    page: PageId,
    device: DeviceId,
    tag: Shown,
    bom_ref: Shown,
    /// Its BOM ref, when it has a row on the BOM.
    number: Option<String>,
    /// The fitted plate it stands on, where its side has one to choose.
    pub(crate) stands: Option<StandsOn>,
    /// Where it lies, for a busbar laid across devices.
    pub(crate) lies: Option<Lies>,
    /// Its part was taken off the BOM: it has no number, and none is missing.
    left_out: bool,
}

/// What a device on a panel stands on, and the fitted plates of its side.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StandsOn {
    device: DeviceId,
    face: ecad_model::Face,
    plates: Vec<(PanelItemId, String)>,
    plate: Option<PanelItemId>,
    /// The rail it is on: it is where that is.
    rail: Option<String>,
}

impl StandsOn {
    fn of(doc: &ecad_model::Document, device: DeviceId) -> Option<StandsOn> {
        use ecad_electrical::panel;
        let e = panel::enclosure_of(doc, device)?;
        let place = panel::footprint_of(doc, device)?.place;
        let plates = crate::inspector::panel_page::plates_on(doc, e, place.face);
        let rail = place.rail.and_then(|r| panel::checks::run_names(doc, e).into_iter().find(|(id, _)| *id == r));
        let rail = rail.map(|(_, n)| crate::text::said(&n.sentence()));
        (!plates.is_empty()).then_some(StandsOn { device, face: place.face, plates, plate: place.plate, rail })
    }

    /// The **On** row; the command line of the plate picked. A device on a rail names the rail alone.
    pub(crate) fn row(&self, ui: &mut egui::Ui, writable: bool) -> Option<Result<String, crate::AppError>> {
        if let Some(rail) = &self.rail {
            w::read(ui, tr!("inspector.panel_page.on"), rail, crate::inspector::panel_page::ON);
            return None;
        }
        let plate = crate::inspector::panel_page::on_row(ui, self.face, &self.plates, self.plate, writable)?;
        let params =
            PanelMoveParams { device: Some(self.device.hex()), plate: Some(plate), location: Some("keep".into()), ..PanelMoveParams::default() };
        Some(ecad_engine::commands::line::<PanelMoveCmd>(&params).map_err(crate::AppError::from))
    }
}

/// What is picked on the panel layout page shown that has labels.
#[derive(Default)]
struct Picked {
    devices: Vec<DeviceId>,
    items: Vec<PanelItemId>,
    enclosure: bool,
}

impl Picked {
    fn nothing(&self) -> bool {
        self.devices.is_empty() && self.items.is_empty() && !self.enclosure
    }
}

fn picked(t: &mut App) -> Picked {
    let mut out = Picked::default();
    let (Some(page), Some(p)) = (t.panel.active, t.project.clone()) else { return out };
    let selection = t.cad.session.selection();
    let _ = p.read(&mut t.cad.session, |p, _| {
        let (Some(shown), doc) = (p.pages.get(&page), p.ledger.document()) else { return };
        for h in selection {
            let Some(Mapped::Panel(of)) = shown.map.get(h) else { continue };
            if let Some(d) = of.device(doc) {
                if !out.devices.contains(&d) {
                    out.devices.push(d);
                }
            } else if let PanelObject::Item(i) | PanelObject::Label(LabelKey { of: Labelled::Item(i), .. }) = of {
                if !out.items.contains(&i) {
                    out.items.push(i);
                }
            } else if matches!(of, PanelObject::Label(_)) {
                out.enclosure = true;
            }
        }
    });
    out
}

/// The picked device's labels, with one device picked on a panel layout page.
pub(crate) fn view(t: &mut App) -> Option<LabelsView> {
    let page = t.panel.active?;
    let picked = picked(t);
    let (&[device], []) = (picked.devices.as_slice(), picked.items.as_slice()) else { return None };
    let p = t.project.clone()?;
    t.seen.bom_number_shown = true;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let shown = doc.pages().get(&page).filter(|p| matches!(p.kind, PageKind::PanelLayout { .. }))?;
        let footprint = ecad_electrical::panel::footprint_of(doc, device).map(|f| Labelled::Footprint(f.rep));
        let of = footprint.or_else(|| ecad_electrical::panel::busbar_place(doc, device).map(|(i, _)| Labelled::Item(i)))?;
        // As last brought up to date, and brought up to date after this frame while it is shown.
        let refs = p.last_reports().map_or_else(|| p.reports(), |o| &o.rows).bom_refs(doc);
        let label = |shows| shown.panel_labels.shown(LabelKey { of, shows });
        let number = refs.get(&Owner::Device(device)).cloned();
        Some(LabelsView {
            page,
            device,
            tag: label(LabelShows::Tag),
            bom_ref: label(LabelShows::BomRef),
            number,
            stands: StandsOn::of(doc, device),
            lies: Lies::of(doc, device),
            left_out: ecad_electrical::reports::left_out(doc, Owner::Device(device)),
        })
    })
    .ok()
    .flatten()
}

const LOOKS: [LookOrNone; 4] = [LookOrNone::Inline, LookOrNone::Leader, LookOrNone::Balloon, LookOrNone::None];

fn word(l: LookOrNone) -> &'static str {
    match l {
        LookOrNone::Inline => tr!("panels.labels.inline"),
        LookOrNone::Leader => tr!("panels.labels.leader"),
        LookOrNone::Balloon => tr!("panels.labels.balloon"),
        LookOrNone::None => tr!("panels.labels.not_shown"),
    }
}

/// The section's rows; the change asked for.
pub(crate) fn rows(ui: &mut egui::Ui, v: &LabelsView, writable: bool) -> Option<PanellabelParams> {
    let change = |shows, look, place| PanellabelParams {
        page: Some(v.page),
        devices: vec![v.device.hex()],
        items: Vec::new(),
        enclosure: false,
        shows,
        look,
        place,
    };
    let words = LOOKS.map(word);
    let mut out = None;
    for (shows, name, shown) in [(LabelShows::Tag, tr!("cables.editor.tag"), v.tag), (LabelShows::BomRef, tr!("panels.labels.bom_ref"), v.bom_ref)] {
        let (id, auto_id) = match shows {
            LabelShows::Tag => ("ecad.panel.labels.tag", "ecad.panel.labels.tag.auto"),
            LabelShows::BomRef => ("ecad.panel.labels.bom_ref", "ecad.panel.labels.bom_ref.auto"),
        };
        let look = LookOrNone::from(shown.map(|s| s.0));
        let mut k = LOOKS.iter().position(|l| *l == look).unwrap_or(0);
        if w::row(ui, name, |ui| Select::new(&mut k, &words, name).author_id(id).read_only(!writable).show(ui).changed()) {
            out = LOOKS.get(k).map(|l| change(shows, Some(*l), None));
        }
        if matches!(shown, Some((_, LabelPlace::ByHand(_)))) {
            let r = w::row(ui, "", |ui| {
                let off = (!writable).then(|| crate::text::label(crate::commands::actions::READ_ONLY));
                w::button(ui, tr!("panels.labels.place_automatically"), false, off)
            });
            let named = format!("{}: {name}", tr!("panels.labels.place_automatically"));
            ui.ctx().accesskit_node_builder(r.id, |n| {
                n.set_author_id(auto_id);
                n.set_label(named);
            });
            if r.clicked() {
                out = Some(change(shows, None, Some(LabelPlace::Auto)));
            }
        }
    }
    let none = if v.left_out { tr!("reports.bom_setup.wires_out") } else { tr!("checks.kind.no_part") };
    w::read(ui, tr!("panels.labels.item"), v.number.as_deref().unwrap_or(none), "ecad.panel.labels.item");
    out
}

/// The section's one-line summary: `Tag inline · BOM ref 7`.
pub(crate) fn summary(v: &LabelsView) -> String {
    let tag = v.tag.map(|(l, _)| format!("{} {}", tr!("cables.editor.tag"), word(Some(l).into()).to_lowercase()));
    let number = v.bom_ref.filter(|_| !v.left_out).map(|_| format!("{} {}", tr!("panels.labels.bom_ref"), v.number.as_deref().unwrap_or("?")));
    tag.into_iter().chain(number).collect::<Vec<_>>().join(" \u{b7} ")
}

impl App {
    pub(crate) fn set_panel_label(&mut self, change: &PanellabelParams) {
        self.run_typed::<Panellabel>(change);
    }

    pub(crate) fn panel_label_enabled(&mut self, run: LabelRun) -> Result<(), crate::shell::ribbon::Greyed> {
        match run {
            // Only a device has a tag to show.
            LabelRun::Look(LabelShows::Tag, _) => {
                let p = picked(self);
                if p.devices.is_empty() && !p.nothing() { Err(tr!("workspace.rows.pick_a_device_first").into()) } else { Ok(()) }
            }
            LabelRun::Look(LabelShows::BomRef, _) | LabelRun::Auto(_) => Ok(()),
        }
    }

    pub(crate) fn panel_label(&mut self, run: LabelRun) {
        let page = self.panel.active;
        match run {
            LabelRun::Look(shows, look) => {
                let p = picked(self);
                let tag = shows == LabelShows::Tag;
                self.set_panel_label(&PanellabelParams {
                    page,
                    devices: p.devices.iter().map(|d| d.hex()).collect(),
                    items: if tag { Vec::new() } else { p.items },
                    enclosure: !tag && p.enclosure,
                    shows,
                    look: Some(look),
                    place: None,
                });
            }
            LabelRun::Auto(labels) => {
                self.run_typed::<Panelautoplace>(&PanelautoplaceParams { page, labels });
            }
        }
    }
}

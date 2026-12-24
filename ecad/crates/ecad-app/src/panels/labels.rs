//! PROTOTYPE of labelling the devices of a panel layout page: the Layout tab's **Tag**, **BOM ref** and **Auto place**, and
//! the Device card's **Labels on this page**. What it sets is held in memory ([`ecad_engine::panel::prototype`]).

use ecad_engine::panel::prototype::{self, Look, PageLabels, Shows};
use ecad_model::{DeviceId, PageId, PageKind};
use ecad_widgets::control::Select;
use eframe::egui;
use serde_json::json;

use crate::commands::ribbon::LabelRun;
use crate::inspector::widgets as w;
use crate::shell::app::App;
use ecad_text_macros::tr;

/// The picked device's labels on the panel layout page shown.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelsView {
    page: PageId,
    device: DeviceId,
    labels: PageLabels,
    /// Its BOM ref, when it has a row on the BOM.
    number: Option<String>,
}

/// The device whose footprint is picked on the page shown.
fn picked(t: &mut App) -> Option<DeviceId> {
    use ecad_engine::panel::draw::PanelObject;
    use ecad_engine::project::Mapped;
    let page = t.panel.active?;
    let selection = t.cad.session.selection();
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| match p.pages.get(&page)?.map.get(*selection.first()?) {
        Some(Mapped::Panel(PanelObject::Footprint(rep))) => match p.ledger.document().representations().get(&rep)?.subject {
            ecad_model::Subject::Device(d) => Some(d),
            _ => None,
        },
        _ => None,
    })
    .ok()
    .flatten()
}

/// The picked device's labels, with one device picked on a panel layout page.
pub(crate) fn view(t: &mut App) -> Option<LabelsView> {
    let page = t.panel.active?;
    let device = picked(t)?;
    let p = t.project.clone()?;
    let number = p
        .read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            matches!(doc.pages().get(&page)?.kind, PageKind::PanelLayout { .. }).then(|| {
                match p.kept_reports() {
                    Some(k) => k.bom_refs(doc),
                    None => ecad_electrical::reports::kept::ReportModels::build_with(doc, &ecad_engine::styles::draw::LOOK).bom_refs(doc),
                }
                .get(&device)
                .cloned()
            })
        })
        .ok()
        .flatten()?;
    Some(LabelsView { page, device, labels: prototype::of(page).unwrap_or_else(PageLabels::start), number })
}

const LOOKS: [Option<Look>; 4] = [Some(Look::Inline), Some(Look::Leader), Some(Look::Balloon), None];

/// The section's rows; what was chosen.
pub(crate) fn rows(ui: &mut egui::Ui, v: &LabelsView, writable: bool) -> Option<(PageId, PageLabels)> {
    let words = [tr!("panels.labels.inline"), tr!("panels.labels.leader"), tr!("panels.labels.balloon"), tr!("panels.labels.not_shown")];
    let mut out = None;
    for (what, name) in [(Shows::Tag, tr!("cables.editor.tag")), (Shows::BomRef, tr!("panels.labels.bom_ref"))] {
        let mut k = LOOKS.iter().position(|l| *l == v.labels.look(v.device, what)).unwrap_or(0);
        let id = match what {
            Shows::Tag => "ecad.panel.labels.tag",
            Shows::BomRef => "ecad.panel.labels.bom_ref",
        };
        if w::row(ui, name, |ui| Select::new(&mut k, &words, name).author_id(id).read_only(!writable).show(ui).changed()) {
            let mut labels = v.labels.clone();
            labels.own.insert((v.device, what), LOOKS.get(k).copied().flatten());
            out = Some((v.page, labels));
        }
    }
    w::read(ui, tr!("panels.labels.item"), v.number.as_deref().unwrap_or(tr!("checks.kind.no_part")), "ecad.panel.labels.item");
    out
}

/// The section's one-line summary: `Tag inline · BOM ref 7, balloon`.
pub(crate) fn summary(v: &LabelsView) -> String {
    let word = |l: Look| match l {
        Look::Inline => tr!("panels.labels.inline"),
        Look::Leader => tr!("panels.labels.leader"),
        Look::Balloon => tr!("panels.labels.balloon"),
    };
    let tag = v.labels.look(v.device, Shows::Tag).map(|l| format!("{} {}", tr!("cables.editor.tag"), word(l).to_lowercase()));
    let number = v.labels.look(v.device, Shows::BomRef).map(|_| format!("{} {}", tr!("panels.labels.bom_ref"), v.number.as_deref().unwrap_or("?")));
    tag.into_iter().chain(number).collect::<Vec<_>>().join(" \u{b7} ")
}

impl App {
    /// Set what page `page` shows and draw it again.
    pub(crate) fn set_panel_labels(&mut self, page: PageId, labels: PageLabels) {
        prototype::set(page, labels);
        for _ in 0..2 {
            // A display switch and back: the page is drawn again, and nothing is recorded.
            let _ = self.cad.run("hiddentext", json!({}));
        }
    }

    pub(crate) fn panel_label_enabled(&mut self, run: LabelRun) -> Result<(), crate::shell::ribbon::Greyed> {
        match run {
            LabelRun::Add(..) if picked(self).is_none() => Err(tr!("workspace.rows.pick_a_device_first").into()),
            _ => Ok(()),
        }
    }

    pub(crate) fn panel_label(&mut self, run: LabelRun) {
        let Some(page) = self.panel.active else { return };
        let mut labels = prototype::of(page).unwrap_or_else(PageLabels::start);
        match run {
            LabelRun::Add(what, look) => {
                let Some(d) = picked(self) else { return };
                labels.own.insert((d, what), Some(look));
            }
            LabelRun::Auto { tags, bom_refs } => (labels.tag, labels.bom_ref) = (tags, bom_refs),
        }
        self.set_panel_labels(page, labels);
    }
}

//! Where a busbar laid on a panel lies: the Device card's **From**, **To**, **Edge** and **Length** rows, with the busbar's own fields. A
//! change runs `panelbusbar`; nothing is kept here. Its tag, size and part are the device's, as any device's are.

use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::panel::commands::{PanelbusbarCmd, PanelbusbarParams};
use ecad_electrical::panel::{busbar_devices, busbar_ends, busbar_place, busbar_span, checks, devices_along};
use ecad_model::objects::panel::{Axis, BusbarEdge, BusbarEnds, PanelItemKind};
use ecad_model::{DeviceId, Document, PanelItemId};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use eframe::egui;

use crate::inspector::panel_page::{ON, millimetres};
use crate::inspector::widgets as w;

/// The stable ids of the rows.
pub const FROM: &str = "ecad.panel.busbar.from";
pub const TO: &str = "ecad.panel.busbar.to";
pub const EDGE: &str = "ecad.panel.busbar.edge";
pub const LENGTH: &str = "ecad.panel.busbar.length";

/// A laid busbar, and the devices it can lie across.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lies {
    item: PanelItemId,
    rail: Option<String>,
    /// The rail is upright: its devices have a right and a left edge.
    upright: bool,
    ends: BusbarEnds,
    /// The devices at its ends now, picked or found; `None` when it is not drawn.
    now: Option<(DeviceId, DeviceId)>,
    edge: BusbarEdge,
    /// The devices on its rail, in order along it.
    devices: Vec<(DeviceId, String)>,
    /// Its length in mm, and how many devices it lies across; `None` when it is not drawn.
    length: Option<(f64, usize)>,
}

impl Lies {
    /// Where busbar `device` lies; `None` for any other device, and for one laid on no panel.
    pub(crate) fn of(doc: &Document, device: DeviceId) -> Option<Lies> {
        let (item, it) = busbar_place(doc, device)?;
        let PanelItemKind::Busbar { rail, ends, edge, .. } = it.kind else { return None };
        let upright = matches!(doc.panel_items().get(&rail).map(|r| &r.kind), Some(PanelItemKind::Rail { axis: Axis::Vertical, .. }));
        let name = checks::run_names(doc, it.enclosure).into_iter().find(|(id, _)| *id == rail);
        let span = busbar_span(doc, it);
        Some(Lies {
            item,
            rail: name.map(|(_, n)| crate::text::said(&n.sentence())),
            upright,
            ends,
            now: busbar_ends(doc, it).filter(|_| span.is_some()),
            edge,
            devices: devices_along(doc, it.enclosure, rail).into_iter().map(|(_, d)| (d, tag_words(doc, d))).collect(),
            length: span.map(|s| (s.length, busbar_devices(doc, it).len())),
        })
    }

    /// One end's row: Auto, with the device it finds, or a device on the rail. The device picked; `None` inside: Auto.
    fn end(&self, ui: &mut egui::Ui, label: &str, id: &str, of: fn((DeviceId, DeviceId)) -> DeviceId, writable: bool) -> Option<Option<DeviceId>> {
        let tag = |d: DeviceId| self.devices.iter().find(|x| x.0 == d).map(|x| x.1.as_str());
        let auto = match self.now.map(of).and_then(tag).filter(|_| self.ends == BusbarEnds::Auto) {
            Some(tag) => format!("{} ({tag})", tr!("properties.auto")),
            None => tr!("properties.auto").to_string(),
        };
        let words: Vec<&str> = std::iter::once(auto.as_str()).chain(self.devices.iter().map(|d| d.1.as_str())).collect();
        let before = match self.ends {
            BusbarEnds::Auto => 0,
            // One that left the rail is no choice: the row says so.
            BusbarEnds::Between { from, to } => self.devices.iter().position(|d| d.0 == of((from, to))).map_or(words.len(), |i| i + 1),
        };
        let mut k = before;
        let gone = tr!("panels.busbar.left_its_rail");
        w::row(ui, label, |ui| Select::new(&mut k, &words, label).author_id(id).placeholder(gone).read_only(!writable).show(ui));
        (k != before).then(|| k.checked_sub(1).and_then(|i| self.devices.get(i)).map(|d| d.0))
    }

    /// The rows; the command line of what was changed.
    pub(crate) fn rows(&self, ui: &mut egui::Ui, writable: bool) -> Option<Result<String, crate::AppError>> {
        let mut change = None;
        if let Some(rail) = &self.rail {
            w::read(ui, tr!("inspector.panel_page.on"), rail, ON);
        }
        // A device picked at one end keeps the other where it is now: the two are picked together.
        let two = |from: DeviceId, to: DeviceId| Some((Some(from.hex()), Some(to.hex())));
        let from = self.end(ui, tr!("inspector.dimension.from"), FROM, |e| e.0, writable);
        let to = self.end(ui, tr!("inspector.dimension.to"), TO, |e| e.1, writable);
        let ends = match (from, to) {
            (Some(None), _) | (_, Some(None)) => Some((None, None)),
            (Some(Some(d)), _) => two(d, self.now.map_or(d, |n| n.1)),
            (_, Some(Some(d))) => two(self.now.map_or(d, |n| n.0), d),
            (None, None) => None,
        };
        if let Some((from, to)) = ends {
            change = Some(PanelbusbarParams { from: Some(from), to: Some(to), ..PanelbusbarParams::default() });
        }
        let words = if self.upright {
            [tr!("inspector.dimension.right"), tr!("inspector.dimension.left")]
        } else {
            [tr!("inspector.dimension.top"), tr!("inspector.dimension.bottom")]
        };
        let edges = [BusbarEdge::Top, BusbarEdge::Bottom];
        let at = edges.iter().position(|e| *e == self.edge);
        let edge = w::row(ui, tr!("panels.busbar.edge"), |ui| w::segmented(ui, &words, at, writable, EDGE, ""));
        if let Some(edge) = edge.filter(|k| Some(*k) != at).and_then(|k| edges.get(k)) {
            change = Some(PanelbusbarParams { edge: Some(*edge), ..PanelbusbarParams::default() });
        }
        let length = match self.length {
            Some((mm, n)) => tr!("panels.busbar.length_across", length = millimetres(mm), n = n as u64),
            None => tr!("inspector.slash_picker.not_drawn").to_string(),
        };
        w::read(ui, tr!("cables.editor.length"), &length, LENGTH);
        let params = PanelbusbarParams { item: Some(self.item), ..change? };
        Some(ecad_engine::commands::line::<PanelbusbarCmd>(&params).map_err(crate::AppError::from))
    }
}

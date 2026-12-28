//! The engine side of the Devices tab: the kept list read from a live project, and
//! "Go to" a symbol selects its drawn handles.

use ecad_canvas::doc::Handle;
use ecad_model::{PageId, Pt, RepresentationId};

use crate::panel::draw::PanelObject;
use crate::project::Project;
use ecad_electrical::devices::device_list::kept;

/// For a "go to" from the list: representation `rep`'s page, a point to centre on, and its drawn
/// handles on that page (empty unless that page is the one shown).
pub fn symbol_target(p: &Project, rep: RepresentationId) -> Option<(PageId, Option<Pt>, Vec<Handle>)> {
    let doc = p.ledger.document();
    let r = doc.representations().get(&rep)?;
    let mut handles = Vec::new();
    if let Some(view) = p.pages.get(&r.page).filter(|v| v.uid.is_some()) {
        handles.extend(r.items.iter().filter_map(|i| view.map.item(*i)));
        handles.extend(r.connection_points.keys().filter_map(|t| view.map.marker(rep, *t)));
        // A footprint holds no items: the page draws it.
        handles.extend(view.map.panel_handles(PanelObject::Footprint(rep)));
    }
    let on_panel = || {
        let place = r.form.footprint()?;
        let enclosure = doc.enclosures().get(&doc.pages().get(&r.page)?.kind.enclosure()?)?;
        ecad_electrical::panel::layout::layout(doc, r.page, enclosure)?.to_page(place.face, place.at)
    };
    Some((r.page, ecad_electrical::devices::device_list::position(doc, r).or_else(on_panel), handles))
}

/// The Devices tab's list kept up to date from a project ([`kept::DeviceList`]): built whole once
/// (on open, reload or first show), then refreshed only for the devices each change touched
/// (through [`Project::device_changes_since`]).
#[derive(Debug, Clone, Default)]
pub struct DeviceList(pub kept::DeviceList);

impl std::ops::Deref for DeviceList {
    type Target = kept::DeviceList;

    fn deref(&self) -> &kept::DeviceList {
        &self.0
    }
}

impl std::ops::DerefMut for DeviceList {
    fn deref_mut(&mut self) -> &mut kept::DeviceList {
        &mut self.0
    }
}

impl DeviceList {
    /// Bring the list up to date with `p` (the project numbered `serial` by the caller). Returns
    /// whether it changed. Filtering is the caller's ([`ecad_electrical::devices::device_list::matches`]): it never
    /// rebuilds the list.
    pub fn sync(&mut self, serial: u64, p: &Project) -> bool {
        self.0.sync_with(serial, p.change_count(), p.ledger.document(), |n| p.device_changes_since(n))
    }
}

//! PROTOTYPE of a panel layout page's labels, for agreeing the look: which labels a page shows is held here, in memory, and
//! nothing is stored. It goes when the labels are records (`docs/design/panel-labels.md`).

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use ecad_model::{DeviceId, PageId};

/// What a label says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shows {
    Tag,
    /// The Item number of the device's row on the BOM page.
    BomRef,
}

/// How a label looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// In the device: level, else turned upright; where neither fits, outside with a leader.
    Inline,
    /// Outside, with a line to the device.
    Leader,
    /// Outside, in a circle with a line to the device.
    Balloon,
}

/// The labels of one page: what every device on it shows, and the devices that differ (`None`: no label).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageLabels {
    pub tag: Option<Look>,
    pub bom_ref: Option<Look>,
    pub own: BTreeMap<(DeviceId, Shows), Option<Look>>,
}

impl PageLabels {
    /// A new page's: its tags, in the devices.
    pub fn start() -> PageLabels {
        PageLabels { tag: Some(Look::Inline), ..PageLabels::default() }
    }

    /// How device `d` shows `what`.
    pub fn look(&self, d: DeviceId, what: Shows) -> Option<Look> {
        self.own.get(&(d, what)).copied().unwrap_or(match what {
            Shows::Tag => self.tag,
            Shows::BomRef => self.bom_ref,
        })
    }
}

static PAGES: LazyLock<Mutex<BTreeMap<PageId, PageLabels>>> = LazyLock::new(Mutex::default);

/// What page `page` shows; `None` while nobody has chosen (the page places its tags by itself).
pub fn of(page: PageId) -> Option<PageLabels> {
    PAGES.lock().ok()?.get(&page).cloned()
}

pub fn set(page: PageId, labels: PageLabels) {
    if let Ok(mut p) = PAGES.lock() {
        p.insert(page, labels);
    }
}

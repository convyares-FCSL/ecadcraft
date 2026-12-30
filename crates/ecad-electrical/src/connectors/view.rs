//! The connector index view (`ConnectorsView`): the kept
//! [`crate::connectors::Index`] (which connectors each page shows, and which inherit each naming
//! key from the project), and the pages a project naming or description default redraws.
//!
//! A commit reads again the devices it changed or drew elsewhere, and no other: a wire drawn reads none. Its note also
//! collects the project `connector.` naming and description keys written, whose inheritors' pages redraw, worked out on
//! the index as it is after.

use std::collections::BTreeSet;

use ecad_model::document::effect::{AreaSet, Effect};
use ecad_model::document::view::{DerivedView, NoteCx, Outcome, PageSet, Phase, ViewScope};
use ecad_model::{DeviceId, Document, ObjectRef, Subject};

use crate::connectors::Index;
use crate::views::Inputs;

/// The connector index view.
#[derive(Debug, Default)]
pub struct ConnectorsView {
    index: Index,
}

/// The devices to read again, and the project keys whose inheritors' pages redraw.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ConnectorsScope {
    pub devices: BTreeSet<DeviceId>,
    pub named: BTreeSet<String>,
}

impl ViewScope for ConnectorsScope {
    fn is_empty(&self) -> bool {
        self.devices.is_empty() && self.named.is_empty()
    }

    fn is_all(&self) -> bool {
        false
    }
}

impl ConnectorsView {
    /// The whole index of `doc`.
    pub fn build(doc: &Document) -> Self {
        ConnectorsView { index: Index::build(doc) }
    }

    /// The kept index.
    pub fn index(&self) -> &Index {
        &self.index
    }

    /// Verify mode: the kept index against a fresh build; the difference in words, and the index built again.
    pub(crate) fn check(&mut self, doc: &Document) -> Option<String> {
        let fresh = Index::build(doc);
        (self.index != fresh).then(|| {
            self.index = fresh;
            "the connectors kept are not the document's".to_string()
        })
    }
}

/// Whether `key` is a project key whose inheritors' pages redraw.
fn redraws_inheritors(key: ecad_model::document::effect::Key<'_>) -> bool {
    key.area == ecad_model::naming::keys::Area::Connector
        && (crate::defaults::connectors::is_naming_key(key.raw) || key.raw.ends_with(".description"))
}

impl<'i> DerivedView<Inputs<'i>> for ConnectorsView {
    type Scope = ConnectorsScope;
    const NAME: &'static str = "connectors";
    const AREAS: AreaSet = AreaSet::ALL;

    fn note(&self, cx: &NoteCx<'_>, effect: &Effect<'_>, scope: &mut ConnectorsScope) {
        match effect {
            Effect::Device { id, .. } | Effect::Prop { object: ObjectRef::Device(id), .. } => {
                scope.devices.insert(*id);
            }
            Effect::Rep { before, after, .. } => {
                let device = |r: &&ecad_model::Representation| if let Subject::Device(c) = r.subject { Some(c) } else { None };
                scope.devices.extend(before.iter().chain(after).filter_map(device));
            }
            Effect::Prop { .. }
            | Effect::Page { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::DeviceDefinition { .. }
            | Effect::ConnectionPoint { .. }
            | Effect::Wire { .. }
            | Effect::Route { .. }
            | Effect::Cable { .. }
            | Effect::Definition { .. }
            | Effect::Settings { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Style { .. }
            | Effect::Standard { .. }
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::OutputSet
            | Effect::Report
            | Effect::Designation { .. }
            | Effect::Project { .. }
            | Effect::Aid { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::Attachment { .. }
            | Effect::PlacedImage { .. }
            | Effect::DeviceLink { .. } => {}
        }
        if cx.phase == Phase::After
            && let Effect::Prop { object: ObjectRef::Project, key, .. } = effect
            && redraws_inheritors(*key)
        {
            scope.named.insert(key.raw.to_string());
        }
    }

    fn update(&mut self, doc: &Document, scope: ConnectorsScope, _cx: &Inputs<'i>) -> Outcome {
        for c in &scope.devices {
            #[cfg(feature = "test-counts")]
            crate::dev::count(crate::dev::Counted::DeviceForConnectors);
            self.index.set(doc, *c);
        }
        let mut pages = BTreeSet::new();
        for key in &scope.named {
            pages.extend(self.index.pages_inheriting(key));
        }
        Outcome { pages: PageSet::Only(pages), ..Outcome::default() }
    }

    fn verify(&self, _doc: &Document, _cx: &Inputs<'i>) -> Option<String> {
        None
    }
}

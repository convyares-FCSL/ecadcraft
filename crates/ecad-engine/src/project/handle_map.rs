//! ECAD ID ⇄ canvas handle for one page (session only).

use crate::project::*;

/// What a projected handle stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapped {
    Item(ecad_model::ItemId),
    /// A terminal marker of a drawn representation.
    Marker(RepresentationId, ConnectionPointId),
    /// A line of a cable's fan view: computed, not an item. Edits of it are refused.
    Fan(CableId),
    /// The derived text of a cable reference, by its reference representation:
    /// computed, not an item. Erasing it erases its reference; other edits are refused.
    RefText(RepresentationId),
    /// A device's derived tag text or terminal label beside one of its symbols, by
    /// the symbol representation: computed, not an item. Erasing it erases its representation;
    /// other edits of it alone are refused.
    Tag(RepresentationId),
    /// A conductor's derived label: computed, not an item. Left out of an edit that
    /// also touches other objects; an edit of it alone is refused.
    Label(WireId),
    /// A line or text of the page's sheet frame or title block, by its index among
    /// the frame's parts: computed, not an item. Every edit of it is refused.
    Frame(u32),
    /// A device cross-reference: the text under a contact (by the contact's
    /// representation) or a part of the contact table under a head (by the head's): computed,
    /// not an item. Left out of an edit that also touches other objects; an edit of it alone is
    /// refused.
    DeviceReference(RepresentationId),
    /// A segment of a jumper bar's line, by strip and jumper bar number:
    /// computed, not an item. Selecting it selects the jumper bar; erasing it deletes the jumper bar; other
    /// edits of it alone are refused, and it is left out of an edit with other objects.
    JumperBar(DeviceId, u32),
    /// A dash of a symbol link's line, by device and link group: computed, not an item. Selecting or erasing it acts on
    /// nothing (unlink with `unlinksymbols`); it is left out of an edit with other objects, and an edit of it alone is
    /// refused.
    SymbolLink(DeviceId, u32),
    /// A T's dot, or a part of its angle, by the route that ends on another route: computed,
    /// not an item. Left out of an edit that also touches other objects; an edit of it alone is
    /// refused.
    Tee(ecad_model::RouteId),
    /// A potential's name at an open end, by the route that ends there: computed, not an item. Left out of an edit that
    /// also touches other objects; an edit of it alone is refused.
    EndName(ecad_model::RouteId),
    /// A wire order number, by the route that ends there: computed, not an item. Left out of an edit that also touches
    /// other objects; an edit of it alone is refused.
    WireOrder(ecad_model::RouteId),
    /// A line or text of a panel layout page, by what it draws (a face, a panel item or a footprint):
    /// computed, not an item. Every edit of it is refused; the panel's own forms move it.
    Panel(crate::panel::draw::PanelObject),
    /// An image on the page.
    Image(ecad_model::PlacedImageId),
}

/// ECAD ID ⇄ canvas handle for one page. Session-only, never saved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HandleMap {
    by_handle: HashMap<Handle, Mapped>,
    items: BTreeMap<ecad_model::ItemId, Handle>,
    markers: BTreeMap<(RepresentationId, ConnectionPointId), Handle>,
    /// Computed cable drawing (fans, core labels, reference flags): (cable,
    /// index of the part) → handle.
    fans: BTreeMap<(CableId, u32), Handle>,
    /// The cables drawn as fans on this page.
    fan_cables: BTreeSet<CableId>,
    /// The member and the reference end each computed part belongs to, where it has one.
    parts: HashMap<Handle, (Option<WireId>, Option<RepresentationId>)>,
    /// The length text of each cable drawn as text.
    lengths: HashMap<Handle, CableId>,
    /// Loose wire ends at a cable end that stops at a reference: no loose-end
    /// square is shown there.
    pub(super) quiet: Vec<Pt>,
    /// Open ends lying on another wire (the yellow looks-connected ring).
    pub(super) draws: Vec<Pt>,
    /// Reference texts: reference representation → handle.
    reference_texts: BTreeMap<RepresentationId, Handle>,
    /// Tag texts and terminal labels: (symbol representation, which text) → handle.
    tags: BTreeMap<(RepresentationId, ecad_electrical::devices::texts::TextOf), Handle>,
    /// Wire labels: (route representation, part: 0 the text or box, then an inline label's number, size, colour) →
    /// (conductor, handle).
    labels: BTreeMap<(RepresentationId, u8), (WireId, Handle)>,
    /// Potentials' names at open ends: (route, end) → handle.
    end_names: BTreeMap<(ecad_model::RouteId, u8), Handle>,
    /// Wire order numbers: (route, end) → handle.
    wire_order: BTreeMap<(ecad_model::RouteId, u8), Handle>,
    /// The sheet frame's parts: index → handle.
    frame: BTreeMap<u32, Handle>,
    /// Device cross-references: (contact or head representation, part index) → handle.
    references: BTreeMap<(RepresentationId, u32), Handle>,
    /// The part each cross-reference handle is.
    device_reference_parts: HashMap<Handle, (RepresentationId, u32)>,
    /// Jumper bar line segments: (strip, jumper bar, index) → handle.
    jumper_bars: BTreeMap<(DeviceId, u32, u32), Handle>,
    /// Symbol link dashes: (device, link group, index) → handle.
    symbol_links: BTreeMap<(DeviceId, u32, u32), Handle>,
    /// The dashes of a wire of several colours, (route representation, index) → handle, mapped to
    /// the conductor as its label is (derived: left out of an edit with other objects, refused
    /// alone), and each dash's route handle.
    dashes: BTreeMap<(RepresentationId, u32), Handle>,
    dash_routes: HashMap<Handle, Handle>,
    /// The route handles drawn in a wire colour.
    coloured: BTreeSet<Handle>,
    /// The further pieces of a core line drawn broken under a twist mark: (its item, piece from 1) → handle. Each
    /// maps to its item, so picking a piece picks the line.
    pieces: BTreeMap<(ecad_model::ItemId, u32), Handle>,
    /// The parts of the T's, (route, end index, part) → handle.
    tees: BTreeMap<(ecad_model::RouteId, u8, u8), Handle>,
    /// A panel layout page's parts: what they draw → their handles, in drawing order.
    panel: BTreeMap<crate::panel::draw::PanelObject, Vec<Handle>>,
    /// The images on the page.
    images: BTreeMap<ecad_model::PlacedImageId, Handle>,
}

impl HandleMap {
    pub fn get(&self, h: Handle) -> Option<Mapped> {
        self.by_handle.get(&h).copied()
    }
    pub fn item(&self, id: ecad_model::ItemId) -> Option<Handle> {
        self.items.get(&id).copied()
    }
    pub fn marker(&self, rep: RepresentationId, t: ConnectionPointId) -> Option<Handle> {
        self.markers.get(&(rep, t)).copied()
    }
    pub fn insert_item(&mut self, id: ecad_model::ItemId, h: Handle) {
        self.items.insert(id, h);
        self.by_handle.insert(h, Mapped::Item(id));
    }
    /// The handle of piece `index` (from 1) of item `id`, drawn broken under a twist mark.
    pub fn piece(&self, id: ecad_model::ItemId, index: u32) -> Option<Handle> {
        self.pieces.get(&(id, index)).copied()
    }
    pub fn insert_piece(&mut self, id: ecad_model::ItemId, index: u32, h: Handle) {
        self.pieces.insert((id, index), h);
        self.by_handle.insert(h, Mapped::Item(id));
    }
    /// The handle of a placed image.
    pub fn image(&self, id: ecad_model::PlacedImageId) -> Option<Handle> {
        self.images.get(&id).copied()
    }
    pub fn insert_image(&mut self, id: ecad_model::PlacedImageId, h: Handle) {
        self.images.insert(id, h);
        self.by_handle.insert(h, Mapped::Image(id));
    }
    pub fn insert_marker(&mut self, rep: RepresentationId, t: ConnectionPointId, h: Handle) {
        self.markers.insert((rep, t), h);
        self.by_handle.insert(h, Mapped::Marker(rep, t));
    }
    pub fn fan(&self, cable: CableId, index: u32) -> Option<Handle> {
        self.fans.get(&(cable, index)).copied()
    }
    pub fn insert_fan(&mut self, cable: CableId, index: u32, h: Handle) {
        self.fans.insert((cable, index), h);
        self.by_handle.insert(h, Mapped::Fan(cable));
    }
    /// A computed part of `cable`'s drawing: `fan` when the cable is drawn as a fan on
    /// this page; the member (`core`) and the reference end it belongs to.
    pub fn insert_part(&mut self, cable: CableId, index: u32, h: Handle, fan: bool, core: Option<WireId>, reference: Option<RepresentationId>) {
        self.insert_fan(cable, index, h);
        if fan {
            self.fan_cables.insert(cable);
        }
        if core.is_some() || reference.is_some() {
            self.parts.insert(h, (core, reference));
        }
    }
    /// `h` is the length text of `cable`, drawn as text.
    pub fn insert_length(&mut self, cable: CableId, h: Handle) {
        self.lengths.insert(h, cable);
    }
    /// The cable whose length `h` shows beside its core line.
    pub fn length_of(&self, h: Handle) -> Option<CableId> {
        self.lengths.get(&h).copied()
    }
    /// Loose wire ends that show no loose-end square.
    pub fn quiet_ends(&self) -> &[Pt] {
        &self.quiet
    }
    /// Open ends that look connected, computed with the page's projection.
    pub fn looks_connected(&self) -> &[Pt] {
        &self.draws
    }
    /// Whether `cable` is drawn as a fan on this page.
    pub fn is_fan(&self, cable: CableId) -> bool {
        self.fan_cables.contains(&cable)
    }
    /// The member a computed part belongs to (a bend, a tail, a core label, a wire number).
    pub fn core_of(&self, h: Handle) -> Option<WireId> {
        self.parts.get(&h).and_then(|(c, _)| *c)
    }
    /// The reference end a computed part belongs to (its flag or text).
    pub fn reference_of(&self, h: Handle) -> Option<RepresentationId> {
        self.parts.get(&h).and_then(|(_, r)| *r)
    }
    /// Every handle of a fan view line.
    pub fn fan_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.fans.values().copied()
    }
    /// The handle of a reference's derived text.
    pub fn ref_text(&self, reference: RepresentationId) -> Option<Handle> {
        self.reference_texts.get(&reference).copied()
    }
    pub fn insert_ref_text(&mut self, reference: RepresentationId, h: Handle) {
        self.reference_texts.insert(reference, h);
        self.by_handle.insert(h, Mapped::RefText(reference));
    }
    /// The handle of a derived tag text or terminal label.
    pub fn tag_text(&self, rep: RepresentationId, of: ecad_electrical::devices::texts::TextOf) -> Option<Handle> {
        self.tags.get(&(rep, of)).copied()
    }
    pub fn insert_tag_text(&mut self, rep: RepresentationId, of: ecad_electrical::devices::texts::TextOf, h: Handle) {
        self.tags.insert((rep, of), h);
        self.by_handle.insert(h, Mapped::Tag(rep));
    }
    /// The derived text a handle draws (Show/Hide Text and Move Text pick by it).
    pub fn tag_text_of(&self, h: Handle) -> Option<(RepresentationId, ecad_electrical::devices::texts::TextOf)> {
        self.tags.iter().find(|(_, x)| **x == h).map(|(k, _)| *k)
    }
    /// Every handle of a tag text or terminal label.
    pub fn tag_text_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.tags.values().copied()
    }
    /// The handle of part `part` of a conductor label, by its route representation.
    pub fn label(&self, rep: RepresentationId, part: u8) -> Option<Handle> {
        self.labels.get(&(rep, part)).map(|(_, h)| *h)
    }
    /// The key of part `part` of label `number` of its line, by leg or place (`None`: the line's one label).
    pub fn label_key(number: Option<usize>, part: u8) -> u8 {
        number.map_or(part, |k| 4u8.saturating_add(u8::try_from(k.min(60)).unwrap_or(60).saturating_mul(4)).saturating_add(part))
    }
    pub fn insert_label(&mut self, rep: RepresentationId, part: u8, conductor: WireId, h: Handle) {
        self.labels.insert((rep, part), (conductor, h));
        self.by_handle.insert(h, Mapped::Label(conductor));
    }
    /// Every handle of a conductor label.
    pub fn label_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.labels.values().map(|(_, h)| *h)
    }
    /// The handle of frame part `index`.
    pub fn frame_part(&self, index: u32) -> Option<Handle> {
        self.frame.get(&index).copied()
    }
    pub fn insert_frame(&mut self, index: u32, h: Handle) {
        self.frame.insert(index, h);
        self.by_handle.insert(h, Mapped::Frame(index));
    }
    /// The handle of cross-reference part `index` of `rep`.
    pub fn reference(&self, rep: RepresentationId, index: u32) -> Option<Handle> {
        self.references.get(&(rep, index)).copied()
    }
    /// The handle of segment `index` of jumper bar `n` of `strip`.
    pub fn jumper_bar(&self, strip: DeviceId, n: u32, index: u32) -> Option<Handle> {
        self.jumper_bars.get(&(strip, n, index)).copied()
    }
    pub fn insert_jumper_bar(&mut self, strip: DeviceId, n: u32, index: u32, h: Handle) {
        self.jumper_bars.insert((strip, n, index), h);
        self.by_handle.insert(h, Mapped::JumperBar(strip, n));
    }
    /// The handle of dash `index` of link group `group` of device `device`.
    pub fn symbol_link(&self, device: DeviceId, group: u32, index: u32) -> Option<Handle> {
        self.symbol_links.get(&(device, group, index)).copied()
    }
    pub fn insert_symbol_link(&mut self, device: DeviceId, group: u32, index: u32, h: Handle) {
        self.symbol_links.insert((device, group, index), h);
        self.by_handle.insert(h, Mapped::SymbolLink(device, group));
    }
    /// The handle of part `part` of the T at end `end` of route `r`.
    pub fn tee(&self, r: ecad_model::RouteId, end: u8, part: u8) -> Option<Handle> {
        self.tees.get(&(r, end, part)).copied()
    }
    /// The handle of part `index` of what `of` draws on a panel layout page.
    pub fn panel(&self, of: crate::panel::draw::PanelObject, index: usize) -> Option<Handle> {
        self.panel_parts(of).get(index).copied()
    }
    /// An empty map with room for as many handles as `prev` has.
    pub(crate) fn sized_as(prev: &HandleMap) -> HandleMap {
        HandleMap { by_handle: HashMap::with_capacity(prev.by_handle.len()), ..HandleMap::default() }
    }
    /// The next parts of what `of` draws on a panel layout page.
    pub fn add_panel(&mut self, of: crate::panel::draw::PanelObject, handles: &[Handle]) {
        self.panel.entry(of).or_default().extend(handles);
        self.by_handle.extend(handles.iter().map(|h| (*h, Mapped::Panel(of))));
    }
    /// What a panel layout page draws, each with the handles of its parts.
    pub fn panel_objects(&self) -> impl Iterator<Item = (crate::panel::draw::PanelObject, &[Handle])> + '_ {
        self.panel.iter().map(|(of, handles)| (*of, handles.as_slice()))
    }
    /// The handles of what `of` draws on a panel layout page.
    pub fn panel_handles(&self, of: crate::panel::draw::PanelObject) -> Vec<Handle> {
        self.panel_parts(of).to_vec()
    }
    /// [`HandleMap::panel_handles`], in the map.
    pub(crate) fn panel_parts(&self, of: crate::panel::draw::PanelObject) -> &[Handle] {
        self.panel.get(&of).map_or(&[], Vec::as_slice)
    }
    pub fn insert_tee(&mut self, r: ecad_model::RouteId, end: u8, part: u8, h: Handle) {
        self.tees.insert((r, end, part), h);
        self.by_handle.insert(h, Mapped::Tee(r));
    }
    /// The handle of the potential's name at end `end` of route `r`.
    pub fn end_name(&self, r: ecad_model::RouteId, end: u8) -> Option<Handle> {
        self.end_names.get(&(r, end)).copied()
    }
    pub fn insert_end_name(&mut self, r: ecad_model::RouteId, end: u8, h: Handle) {
        self.end_names.insert((r, end), h);
        self.by_handle.insert(h, Mapped::EndName(r));
    }
    /// The handle of the wire order number at end `end` of route `r`.
    pub fn wire_order(&self, r: ecad_model::RouteId, end: u8) -> Option<Handle> {
        self.wire_order.get(&(r, end)).copied()
    }
    pub fn insert_wire_order(&mut self, r: ecad_model::RouteId, end: u8, h: Handle) {
        self.wire_order.insert((r, end), h);
        self.by_handle.insert(h, Mapped::WireOrder(r));
    }
    /// Every handle of a T's parts.
    pub fn tee_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.tees.values().copied()
    }
    /// The handle of dash `index` of route `rep`.
    pub fn dash(&self, rep: RepresentationId, index: u32) -> Option<Handle> {
        self.dashes.get(&(rep, index)).copied()
    }
    pub fn insert_dash(&mut self, rep: RepresentationId, conductor: WireId, index: u32, h: Handle, route: Handle) {
        self.dashes.insert((rep, index), h);
        self.dash_routes.insert(h, route);
        self.by_handle.insert(h, Mapped::Label(conductor));
    }
    /// The route a dash is laid over (picking a dash picks the wire).
    pub fn route_of_dash(&self, h: Handle) -> Option<Handle> {
        self.dash_routes.get(&h).copied()
    }
    /// Every handle of a dash.
    pub fn dash_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.dashes.values().copied()
    }
    /// Mark route handle `h` as drawn in a wire colour.
    pub fn insert_coloured(&mut self, h: Handle) {
        self.coloured.insert(h);
    }
    /// Whether route handle `h` is drawn in a wire colour.
    pub fn is_coloured(&self, h: Handle) -> bool {
        self.coloured.contains(&h)
    }
    pub fn insert_device_reference(&mut self, rep: RepresentationId, index: u32, h: Handle) {
        self.references.insert((rep, index), h);
        self.device_reference_parts.insert(h, (rep, index));
        self.by_handle.insert(h, Mapped::DeviceReference(rep));
    }
    /// Which cross-reference part a handle is: its representation and index.
    pub fn device_reference_part(&self, h: Handle) -> Option<(RepresentationId, u32)> {
        self.device_reference_parts.get(&h).copied()
    }
    /// The symbol whose reference text of its own is drawn as `h`: the place under a contact, or a continuation arrow's.
    pub fn reference_text_of(&self, doc: &ecad_model::Document, h: Handle) -> Option<(RepresentationId, ecad_electrical::devices::texts::TextOf)> {
        let (rep, index) = self.device_reference_part(h)?;
        (index == ecad_electrical::continuations::REF_INDEX
            && ecad_electrical::references::devices::table::own_reference(doc, rep, &crate::styles::draw::LOOK).is_some())
        .then_some((rep, ecad_electrical::devices::texts::TextOf::Reference))
    }
    /// Every handle of a cross-reference part.
    pub fn device_reference_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.references.values().copied()
    }
    /// Every handle of the sheet frame.
    pub fn frame_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.frame.values().copied()
    }
    /// Every handle of a reference text.
    pub fn ref_text_handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.reference_texts.values().copied()
    }
    pub fn len(&self) -> usize {
        self.by_handle.len()
    }
    pub fn is_empty(&self) -> bool {
        self.by_handle.is_empty()
    }
    /// Every mapped handle.
    pub fn handles(&self) -> impl Iterator<Item = Handle> + '_ {
        self.by_handle.keys().copied()
    }
    /// Whether the map is one-to-one in both directions.
    pub fn is_consistent(&self) -> bool {
        self.by_handle.len()
            == self.items.len()
                + self.markers.len()
                + self.fans.len()
                + self.reference_texts.len()
                + self.tags.len()
                + self.labels.len()
                + self.frame.len()
                + self.references.len()
                + self.jumper_bars.len()
                + self.symbol_links.len()
                + self.pieces.len()
                + self.dashes.len()
                + self.tees.len()
                + self.end_names.len()
                + self.wire_order.len()
                + self.panel.values().map(Vec::len).sum::<usize>()
                + self.images.len()
            && self.dash_routes.len() == self.dashes.len()
            && self.dashes.values().all(|h| matches!(self.by_handle.get(h), Some(Mapped::Label(_))))
            && self.jumper_bars.iter().all(|((c, n, _), h)| self.by_handle.get(h) == Some(&Mapped::JumperBar(*c, *n)))
            && self.symbol_links.iter().all(|((c, g, _), h)| self.by_handle.get(h) == Some(&Mapped::SymbolLink(*c, *g)))
            && self.pieces.iter().all(|((id, _), h)| self.by_handle.get(h) == Some(&Mapped::Item(*id)))
            && self.device_reference_parts.len() == self.references.len()
            && self
                .references
                .iter()
                .all(|(k, h)| self.by_handle.get(h) == Some(&Mapped::DeviceReference(k.0)) && self.device_reference_parts.get(h) == Some(k))
            && self.items.iter().all(|(id, h)| self.by_handle.get(h) == Some(&Mapped::Item(*id)))
            && self.markers.iter().all(|((r, t), h)| self.by_handle.get(h) == Some(&Mapped::Marker(*r, *t)))
            && self.fans.iter().all(|((k, _), h)| self.by_handle.get(h) == Some(&Mapped::Fan(*k)))
            && self.reference_texts.iter().all(|(r, h)| self.by_handle.get(h) == Some(&Mapped::RefText(*r)))
            && self.tags.iter().all(|((r, _), h)| self.by_handle.get(h) == Some(&Mapped::Tag(*r)))
            && self.labels.values().all(|(c, h)| self.by_handle.get(h) == Some(&Mapped::Label(*c)))
            && self.frame.iter().all(|(i, h)| self.by_handle.get(h) == Some(&Mapped::Frame(*i)))
            && self.tees.iter().all(|((r, _, _), h)| self.by_handle.get(h) == Some(&Mapped::Tee(*r)))
            && self.end_names.iter().all(|((r, _), h)| self.by_handle.get(h) == Some(&Mapped::EndName(*r)))
            && self.wire_order.iter().all(|((r, _), h)| self.by_handle.get(h) == Some(&Mapped::WireOrder(*r)))
            && self.images.iter().all(|(id, h)| self.by_handle.get(h) == Some(&Mapped::Image(*id)))
            && self.panel_objects().all(|(of, handles)| handles.iter().all(|h| self.by_handle.get(h) == Some(&Mapped::Panel(of))))
    }
}

impl HandleMap {
    /// The route representation whose wire label part `h` is, when it is one, and that label's number on its line.
    pub fn label_rep(&self, h: Handle) -> Option<(RepresentationId, Option<usize>)> {
        self.labels.iter().find(|(_, (_, x))| *x == h).map(|((rep, key), _)| (*rep, number_of_key(*key)))
    }
}

impl HandleMap {
    /// Every part the wire label with part `h` is drawn as, when `h` is one's.
    pub fn label_parts(&self, h: Handle) -> Vec<Handle> {
        let Some(of) = self.label_rep(h) else { return Vec::new() };
        self.labels.iter().filter(|((rep, key), _)| (*rep, number_of_key(*key)) == of).map(|(_, (_, x))| *x).collect()
    }
}

/// The number on its line a label key stands for ([`HandleMap::label_key`]).
fn number_of_key(key: u8) -> Option<usize> {
    (key >= 4).then(|| usize::from((key - 4) / 4))
}

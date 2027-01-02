//! What a merge works on: the inputs, the scope, conflicts and choices, the plan, and the
//! per-object helpers (names, pages, copying) the other parts share.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::invariant::Touched;
use crate::document::op::{ObjectRef, Op};
use crate::naming::id::{CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, PageId, RepresentationId, RouteId, WireId};
use crate::naming::tag::HighWater;
use crate::{Document, End, Subject};

/// An object a merge compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Obj {
    Page(PageId),
    Folder(FolderId),
    Layer(LayerId),
    Definition(DefinitionId),
    Device(DeviceId),
    ConnectionPoint(ConnectionPointId),
    Representation(RepresentationId),
    Item(ItemId),
    Wire(WireId),
    Cable(CableId),
    /// A route.
    Route(RouteId),
    /// A drawing aid.
    Aid(crate::naming::id::AidId),
    /// A loose part.
    LoosePart(crate::naming::id::LoosePartId),
    /// An enclosure.
    Enclosure(crate::naming::id::EnclosureId),
    /// A panel item.
    PanelItem(crate::naming::id::PanelItemId),
    /// An underlay.
    Underlay(crate::naming::id::UnderlayId),
    /// An image kept in the project.
    Image(crate::naming::id::ImageId),
    Attachment(crate::naming::id::AttachmentId),
    /// An image placed on a page.
    PlacedImage(crate::naming::id::PlacedImageId),
    Project,
}

impl Obj {
    /// The object's ID as 32 hex digits (`project` for the project).
    pub fn hex(self) -> String {
        match self {
            Obj::Page(i) => i.hex(),
            Obj::Folder(i) => i.hex(),
            Obj::Layer(i) => i.hex(),
            Obj::Definition(i) => i.hex(),
            Obj::Device(i) => i.hex(),
            Obj::ConnectionPoint(i) => i.hex(),
            Obj::Representation(i) => i.hex(),
            Obj::Item(i) => i.hex(),
            Obj::Wire(i) => i.hex(),
            Obj::Cable(i) => i.hex(),
            Obj::Route(i) => i.hex(),
            Obj::Aid(i) => i.hex(),
            Obj::LoosePart(i) => i.hex(),
            Obj::Enclosure(i) => i.hex(),
            Obj::PanelItem(i) => i.hex(),
            Obj::Underlay(i) => i.hex(),
            Obj::Image(i) => i.hex(),
            Obj::Attachment(i) => i.hex(),
            Obj::PlacedImage(i) => i.hex(),
            Obj::Project => "project".into(),
        }
    }

    /// The kind in words (`device`, `wire`, …).
    pub fn kind(self) -> &'static str {
        match self {
            Obj::Page(_) => "page",
            Obj::Folder(_) => "folder",
            Obj::Layer(_) => "layer",
            Obj::Definition(_) => "symbol definition",
            Obj::Device(_) => "device",
            Obj::ConnectionPoint(_) => "connection point",
            Obj::Representation(_) => "symbol",
            Obj::Item(_) => "drawing item",
            Obj::Wire(_) => "wire",
            Obj::Cable(_) => "cable",
            Obj::Route(_) => "route",
            Obj::Aid(_) => "drawing aid",
            Obj::LoosePart(_) => "loose part",
            Obj::Enclosure(_) => "enclosure",
            Obj::PanelItem(_) => "panel item",
            Obj::Underlay(_) => "background drawing",
            Obj::Image(_) => "image",
            Obj::Attachment(_) => "attachment",
            Obj::PlacedImage(_) => "placed image",
            Obj::Project => "project",
        }
    }
}

/// What either side changed since the fork: the objects its steps named, and whether they
/// changed the project's own properties or settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub touched: Touched,
    pub project: bool,
}

impl Scope {
    /// Add what `ops` name.
    pub fn add_ops(&mut self, ops: &[Op]) {
        for op in ops {
            self.touched.add(op);
            if matches!(
                op,
                Op::SetProperty { object: ObjectRef::Project | ObjectRef::Standard, .. }
                    | Op::SetProjectSettings { .. }
                    | Op::SetStyle { .. }
                    | Op::SetLibrary { .. }
                    | Op::SetStandard { .. }
                    | Op::AddDesignation(_)
                    | Op::RemoveDesignation(_)
                    | Op::ModifyDesignation { .. }
                    | Op::ModifyProject { .. }
                    | Op::AddDeviceLink { .. }
                    | Op::RemoveDeviceLink { .. }
                    | Op::SetIgnore { .. }
                    | Op::SetBomOrder { .. }
                    | Op::SetBomGroup { .. }
                    | Op::SetBomPlace { .. }
                    | Op::CreateReport { .. }
                    | Op::DeleteReport { .. }
                    | Op::ModifyReport { .. }
                    | Op::CreateOutputSet { .. }
                    | Op::DeleteOutputSet { .. }
                    | Op::ModifyOutputSet { .. }
                    | Op::SetOutputPage { .. }
                    | Op::SetCheckSwitch { .. }
            ) {
                self.project = true;
            }
        }
    }

    /// How many objects it names.
    pub fn len(&self) -> usize {
        let t = &self.touched;
        t.pages.len()
            + t.page_properties.len()
            + t.layers.len()
            + t.items.len()
            + t.devices.len()
            + t.connection_points.len()
            + t.representations.len()
            + t.wires.len()
            + t.cables.len()
            + t.routes.len()
            + t.aids.len()
            + t.loose_parts.len()
            + t.enclosures.len()
            + t.panel_items.len()
            + t.underlays.len()
            + t.images.len()
            + t.attachments.len()
            + t.placed_images.len()
            + t.definitions.len()
            + t.folders.len()
            + usize::from(self.project)
    }

    /// Whether it names nothing.
    pub fn is_empty(&self) -> bool {
        self.len() == 0 && !self.touched.page_order && !self.touched.folder_order
    }
}

/// A choice for a conflict. In commands the sides are named by branch (`main`, `branch`); the
/// caller maps them to [`Choice::Target`] and [`Choice::Source`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Keep the target's side.
    Target,
    /// Keep the source's side.
    Source,
    /// A typed value (property values only).
    Value(String),
    /// Bring back what the other side removed (and what it needs).
    BringBack,
    /// Leave it unconnected / remove what uses it.
    Drop,
    /// Renumber (rename) the source's object.
    RenumberSource,
    /// Renumber (rename) the target's object.
    RenumberTarget,
    /// Make the two devices (or cables) with one tag one: the source's joins the
    /// target's.
    MakeOne,
}

impl Choice {
    /// Whether `self` is the same choice as `other` (a typed value matches any typed value).
    pub(super) fn same_kind(&self, other: &Choice) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// What a conflict is about (written as its [`crate::merge::apply::kind_word`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    /// The same property or field changed differently on both sides.
    Value,
    /// Removed on one side, changed on the other.
    Removed,
    /// Something kept refers to something removed.
    Needed,
    /// Two devices now share a tag.
    Tag,
    /// Two pages now share a number.
    PageNumber,
    /// Two sibling folders now share a name.
    FolderName,
    /// Two tests now share a name.
    TestName,
    /// The page or folder order changed differently on both sides.
    Order,
}

/// One conflict and its choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Stable: `<object hex>/<property>` (`…/prop.rating`, `…/end.b`, `…/removed`,
    /// `…/needed`), or `rule/…` for the rules.
    pub id: String,
    pub kind: ConflictKind,
    pub object: Obj,
    /// What it is about (`-K01 · Rating`).
    pub what: String,
    /// The target's side in words.
    pub target: String,
    /// The source's side in words.
    pub source: String,
    /// The choices offered, in order ([`Choice::Value`] means an Edit field is offered).
    pub choices: Vec<Choice>,
    /// The choice made, if any.
    pub chosen: Option<Choice>,
    /// [`Choice::Drop`] only leaves wire ends unconnected (everything that uses the removed object
    /// is a wire end), rather than removing what uses it.
    pub drop_unconnects: bool,
}

impl Conflict {
    pub(super) fn allows(&self, c: &Choice) -> bool {
        self.choices.iter().any(|x| x.same_kind(c))
    }
}

/// One change the source made since the ancestor (the preview's "Changes from the branch").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// `+` added, `~` changed, `−` removed.
    pub sign: char,
    pub object: Obj,
    pub text: String,
    /// The page it lies on, when it has one.
    pub page: Option<PageId>,
}

/// A merge, worked out (nothing is written).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// The source's changes since the ancestor, by page then text.
    pub changes: Vec<Change>,
    /// The pages those changes lie on, in book order of the source.
    pub pages: Vec<PageId>,
    pub conflicts: Vec<Conflict>,
    /// Conflicts without a (valid) choice.
    pub unanswered: Vec<String>,
    /// The merge's ops from the target's state; empty while a conflict is unanswered, while
    /// [`Plan::problem`] is set, or when there is nothing to change.
    pub ops: Vec<Op>,
    /// Answers that contradict each other, or a result that would still break a rule: what to
    /// change before Merge (never a refusal after the preview said yes).
    pub problem: Option<String>,
    /// Answers given for conflicts the merge does not raise (any more), in words: they have no
    /// effect.
    pub ignored: Vec<String>,
    /// Why Make them one is not offered, per tag conflict ID.
    pub unavailable: BTreeMap<String, String>,
    /// The locations and functions of one tag on both sides that the merge makes one entry, by their full
    /// designations; what is under one named here is not named again.
    pub joined: Vec<String>,
    /// Provisional tags of the source given the next provisional number.
    pub provisional_renumbered: usize,
}

/// What a merge reads.
pub struct Inputs<'a> {
    pub ancestor: &'a Document,
    pub target: &'a Document,
    pub source: &'a Document,
    pub scope: &'a Scope,
    /// The sides' names, for the conflict texts (`main`, `"Option B"`).
    pub target_name: &'a str,
    pub source_name: &'a str,
    /// Project property keys a merge may write.
    pub keep_project_key: &'a dyn Fn(&str) -> bool,
    /// The larger of both sides' tag high-water marks (renumbering takes the next free number).
    pub high: &'a HighWater,
    /// Checks a value typed in an Edit field as an ordinary edit of that object's property would:
    /// the value as stored, or why it is refused.
    pub edit_rule: &'a dyn Fn(Obj, &str, &str) -> Result<String, RuleError>,
    /// The ops making device `from` part of device `into` in a state (the device merge), or why
    /// they cannot be one (Make them one). The state's index is current.
    pub join: &'a dyn Fn(&Document, DeviceId, DeviceId) -> Result<Vec<Op>, RuleError>,
}

/// The pairs of a footprint of the first list and one of the second that stand in one place on a panel in a state, whose
/// index is current.
pub type Meets<'a> = dyn Fn(&Document, &[RepresentationId], &[RepresentationId]) -> Vec<(RepresentationId, RepresentationId)> + 'a;

/// Why a rule the caller supplies ([`Inputs::edit_rule`], [`Inputs::join`]) refuses: the caller's own
/// error (the electrical rules' refusal), kept as an error; the plan shows its words.
pub type RuleError = Box<dyn std::error::Error + Send + Sync>;

/// Why two objects with the same tag cannot be made one, when the merge itself knows.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum JoinError {
    /// The tag (`-W1`) is a cable on one side and a device on the other.
    #[error("{0} is a cable on one side and a device on the other.")]
    CableAndDevice(String),
}

/// How a kept object uses another one (what "leave it unconnected / remove what uses it" does).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    End(End),
    /// A route's end (0 or 1) lands on it.
    RouteEnd(usize),
    ConnectionPoint,
    Member,
    PageFolder,
    FolderParent,
    RepItem,
    DeviceDefinition,
    /// A picture a device links to: without it the link goes.
    DeviceImage,
    /// A footprint sits on the rail.
    FootprintRail,
    /// A footprint, rail, trunking run or cut-out stands on the fitted plate.
    OnPlate,
    /// The object cannot exist without it: removed with it.
    Whole,
}

pub(super) struct Ctx<'a, 'b> {
    pub(super) inp: &'a Inputs<'b>,
    pub(super) choices: &'a BTreeMap<String, Choice>,
    pub(super) conflicts: Vec<Conflict>,
    pub(super) seen: BTreeSet<String>,
    pub(super) problems: Vec<String>,
    pub(super) unavailable: BTreeMap<String, String>,
    pub(super) provisional: usize,
    /// Whether two states are compared, not merged ([`super::compare`]): every value that differs is then recorded.
    pub(super) comparing: bool,
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// A merge of `inp` with `choices` made, nothing read yet.
    pub(super) fn new(inp: &'a Inputs<'b>, choices: &'a BTreeMap<String, Choice>) -> Self {
        Ctx {
            inp,
            choices,
            conflicts: Vec::new(),
            seen: BTreeSet::new(),
            problems: Vec::new(),
            unavailable: BTreeMap::new(),
            provisional: 0,
            comparing: false,
        }
    }

    /// The three-way pick: `Some(value)` when it resolves, `None` for a conflict, and for any difference while
    /// comparing.
    pub(super) fn pick<T: PartialEq + Clone>(&self, a: Option<&T>, t: Option<&T>, s: Option<&T>) -> Option<Option<T>> {
        if self.comparing && t != s { None } else { pick(a, t, s) }
    }

    /// Record `c` (once per ID) and return its valid choice, if any.
    pub(super) fn ask(&mut self, mut c: Conflict) -> Option<Choice> {
        let chosen = self.choices.get(&c.id).filter(|ch| c.allows(ch)).cloned();
        if self.seen.insert(c.id.clone()) {
            c.chosen = chosen.clone();
            self.conflicts.push(c);
        }
        chosen
    }

    pub(super) fn t(&self) -> &str {
        self.inp.target_name
    }

    pub(super) fn s(&self) -> &str {
        self.inp.source_name
    }
}

/// The three-way pick: `Some(value)` when it resolves, `None` for a conflict.
pub(super) fn pick<T: PartialEq + Clone>(a: Option<&T>, t: Option<&T>, s: Option<&T>) -> Option<Option<T>> {
    if t == s || a == s {
        Some(t.cloned())
    } else if a == t {
        Some(s.cloned())
    } else {
        None
    }
}

/// A property key in words (`rating` → `Rating`, `wire_number` → `Wire number`).
pub(super) fn key_words(k: &str) -> String {
    let t = k.replace('_', " ");
    let mut c = t.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

pub(super) fn shown(v: Option<&String>) -> String {
    v.map_or_else(|| "(none)".to_string(), Clone::clone)
}

/// A value as a conflict shows it; unset is `(none)`.
pub(super) fn shown_value<T: std::fmt::Display>(x: Option<&T>) -> String {
    x.map_or_else(|| "(none)".to_string(), |v| format!("\"{v}\""))
}

/// A property value as a person reads it: a value that is a
/// component's ID (32 hex digits, a component of one of `docs`) is shown as that component's tag,
/// never as the ID; any other value as stored.
pub fn value_words(docs: &[&Document], v: &str) -> String {
    let t = v.trim();
    if t.len() == 32
        && let Some(c) = DeviceId::parse(t)
        && docs.iter().any(|d| d.devices.contains_key(&c))
    {
        return name_of(docs, Obj::Device(c));
    }
    v.to_string()
}

/// The object that owns a connection point.
pub(super) fn owner_obj(owner: crate::ConnectionPointOwner) -> Obj {
    match owner {
        crate::ConnectionPointOwner::Device(c) => Obj::Device(c),
        crate::ConnectionPointOwner::Aid(a) => Obj::Aid(a),
    }
}

/// The name of `obj` for texts, from whichever state holds it.
pub fn name_of(docs: &[&Document], obj: Obj) -> String {
    let tag_of = |c: DeviceId| docs.iter().find_map(|d| d.devices.get(&c)).and_then(|c| c.tag().map(str::to_string)).unwrap_or_else(|| c.short());
    let named = |what: &str, name: Option<&crate::objects::single_line::SingleLineName>| match name {
        Some(n) => format!("{what} {n}"),
        None => what.to_string(),
    };
    let page_of = |p: PageId| {
        docs.iter()
            .find(|d| d.pages.contains_key(&p))
            .map_or_else(|| p.short(), |d| format!("Page {}", crate::document::book::stored_number(d, p).map_or_else(|| p.short(), str::to_string)))
    };
    match obj {
        Obj::Device(c) => tag_of(c),
        Obj::ConnectionPoint(t) => match docs.iter().find_map(|d| d.connection_points.get(&t)) {
            Some(term) => format!(
                "{}:{}",
                match term.owner {
                    crate::ConnectionPointOwner::Device(c) => tag_of(c),
                    crate::ConnectionPointOwner::Aid(a) => a.short(),
                },
                term.label.as_ref().map(ToString::to_string).or_else(|| term.key.as_ref().map(ToString::to_string)).unwrap_or_else(|| t.short())
            ),
            None => t.short(),
        },
        Obj::Wire(c) => match docs.iter().find(|d| d.wires.contains_key(&c)).and_then(|d| crate::connectivity::wiring::number_known(d, c)) {
            Some(n) => format!("Wire {n}"),
            // One with no number by where it runs.
            None => match docs.iter().find_map(|d| d.wires.get(&c)) {
                Some(w) => format!("Wire {}", w.ends.map(|t| name_of(docs, Obj::ConnectionPoint(t))).join(" to ")),
                None => "Wire".to_string(),
            },
        },
        Obj::Cable(c) => match docs.iter().find_map(|d| d.cables.get(&c)).and_then(|w| w.tag().map(str::to_string)) {
            Some(n) => format!("Cable {n}"),
            None => "Cable (no tag)".to_string(),
        },
        Obj::Route(r) => match docs.iter().find_map(|d| d.routes.get(&r)) {
            Some(x) => format!("Line on {}", page_of(x.page).to_lowercase()),
            None => "Line".to_string(),
        },
        Obj::Aid(x) => match docs.iter().find_map(|d| d.aids.get(&x)) {
            Some(crate::objects::aid::Aid::Continuation { name: Some(n), .. }) => format!("Reference {n}"),
            Some(crate::objects::aid::Aid::Continuation { name: None, .. }) => format!("Reference {}", x.short()),
            Some(crate::objects::aid::Aid::Cloud(_)) => "Revision cloud".to_string(),
            Some(crate::objects::aid::Aid::Outline(o)) => {
                format!("Outline of {}", tag_of(o.device))
            }
            Some(crate::objects::aid::Aid::Overview(o)) => format!("Overview of {}", tag_of(o.node)),
            Some(crate::objects::aid::Aid::SingleLine(s)) => match s {
                crate::SingleLine::Symbol(s) => format!("Single-line symbol of {}", tag_of(s.device)),
                crate::SingleLine::Supply(s) => named("Single-line supply", s.name.as_ref()),
                crate::SingleLine::Way(w) => named("Single-line way", w.name.as_ref()),
                crate::SingleLine::Line(_) => "Single-line feed".to_string(),
                crate::SingleLine::Busbar(b) => named("Single-line busbar", b.name.as_ref()),
            },
            Some(crate::objects::aid::Aid::Box(_)) | None => format!("Box {}", x.short()),
        },
        Obj::LoosePart(x) => match docs.iter().find_map(|d| d.loose_parts.get(&x)) {
            Some(p) => p.description().map_or_else(|| "Loose part".to_string(), |d| format!("Loose part \"{d}\"")),
            None => format!("Loose part {}", x.short()),
        },
        Obj::Enclosure(x) => {
            let tag = |d: &&Document| crate::document::project::designation(&d.project.locations, d.enclosures.get(&x)?.location);
            format!("Enclosure {}", docs.iter().find_map(tag).unwrap_or_else(|| x.short()))
        }
        Obj::PanelItem(x) => match docs.iter().find_map(|d| d.panel_items.get(&x)).map(|i| &i.kind) {
            Some(crate::objects::panel::PanelItemKind::Rail { .. }) => format!("Rail {}", x.short()),
            Some(crate::objects::panel::PanelItemKind::Trunking { .. }) => format!("Trunking {}", x.short()),
            Some(crate::objects::panel::PanelItemKind::CutOut { .. }) => format!("Cut-out {}", x.short()),
            Some(crate::objects::panel::PanelItemKind::Busbar { device, .. }) => format!("{} on its panel", name_of(docs, Obj::Device(*device))),
            Some(crate::objects::panel::PanelItemKind::FittedPlate { .. }) => format!("Fitted plate {}", x.short()),
            Some(crate::objects::panel::PanelItemKind::Dimension { .. }) | None => format!("Dimension {}", x.short()),
        },
        Obj::Underlay(x) => format!("Background drawing {}", x.short()),
        Obj::Attachment(x) => docs
            .iter()
            .find_map(|d| d.attachments.get(&x))
            .map_or_else(|| format!("Attachment {}", x.short()), |a| format!("{} \"{}\"", a.kind.name(), a.name)),
        Obj::Image(x) => {
            docs.iter().find_map(|d| d.images.get(&x)).map_or_else(|| format!("Image {}", x.short()), |i| format!("Image \"{}\"", i.name))
        }
        Obj::PlacedImage(x) => match docs.iter().find_map(|d| d.placed_images.get(&x)) {
            Some(p) => format!("{} on {}", name_of(docs, Obj::Image(p.image)), page_of(p.page)),
            None => format!("Placed image {}", x.short()),
        },
        Obj::Page(p) => match docs.iter().find_map(|d| d.pages.get(&p)) {
            Some(page) => format!("{} \"{}\"", page_of(p), page.title),
            None => page_of(p),
        },
        Obj::Folder(f) => format!("Folder \"{}\"", docs.iter().find_map(|d| d.folders.get(&f)).map_or_else(|| f.short(), |f| f.name.to_string())),
        Obj::Layer(l) => format!("Layer \"{}\"", docs.iter().find_map(|d| d.layers.get(&l)).map_or_else(|| l.short(), |l| l.name.to_string())),
        Obj::Definition(d) => {
            format!("Symbol \"{}\"", docs.iter().find_map(|x| x.definitions.get(&d)).map_or_else(|| d.short(), |d| d.name.to_string()))
        }
        Obj::Representation(r) => match docs.iter().find_map(|d| d.representations.get(&r)) {
            Some(rep) => {
                let subject = match rep.subject {
                    Subject::Device(c) => tag_of(c),
                    Subject::Wire(c) => name_of(docs, Obj::Wire(c)),
                    Subject::Cable(c) => name_of(docs, Obj::Cable(c)),
                    Subject::Route(c) => name_of(docs, Obj::Route(c)),
                    Subject::Aid(c) => name_of(docs, Obj::Aid(c)),
                };
                format!("{subject} symbol on {}", page_of(rep.page).to_lowercase())
            }
            None => format!("Symbol {}", r.short()),
        },
        Obj::Item(i) => match docs.iter().find_map(|d| d.items.get(&i)) {
            Some(item) => format!("Drawing item on {}", page_of(item.page).to_lowercase()),
            None => format!("Drawing item {}", i.short()),
        },
        Obj::Project => "Project".into(),
    }
}

/// The page `obj` lies on in `doc`.
pub fn page_in(doc: &Document, obj: Obj) -> Option<PageId> {
    match obj {
        Obj::Page(p) => Some(p),
        Obj::Item(i) => doc.items.get(&i).map(|i| i.page),
        Obj::Representation(r) => doc.representations.get(&r).map(|r| r.page),
        Obj::Device(c) => doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page).next(),
        Obj::Wire(c) => doc.representations_of(Subject::Wire(c)).map(|(_, r)| r.page).next(),
        Obj::Cable(c) => doc.representations_of(Subject::Cable(c)).map(|(_, r)| r.page).next(),
        Obj::Route(r) => doc.routes.get(&r).map(|r| r.page),
        Obj::Aid(x) => doc.representations_of(Subject::Aid(x)).map(|(_, r)| r.page).next(),
        Obj::ConnectionPoint(t) => doc.connection_points.get(&t).and_then(|t| page_in(doc, owner_obj(t.owner))),
        _ => None,
    }
}

/// The objects `ops` name, read through [`Scope::add_ops`]: the one reading of ops as objects,
/// for the merge's scope, for what a Make them one join changes, and for which step of the target
/// last changed each object.
pub fn objects_of(ops: &[Op]) -> BTreeSet<Obj> {
    let mut s = Scope::default();
    s.add_ops(ops);
    scope_objects(&s).into_iter().collect()
}

/// Every object of the scope, in a fixed order.
pub(super) fn scope_objects(scope: &Scope) -> Vec<Obj> {
    let t = &scope.touched;
    let mut out: Vec<Obj> = Vec::new();
    let pages: BTreeSet<PageId> = t.pages.iter().chain(&t.page_properties).copied().collect();
    out.extend(pages.into_iter().map(Obj::Page));
    out.extend(t.folders.iter().map(|x| Obj::Folder(*x)));
    out.extend(t.layers.iter().map(|x| Obj::Layer(*x)));
    out.extend(t.definitions.iter().map(|x| Obj::Definition(*x)));
    out.extend(t.devices.iter().map(|x| Obj::Device(*x)));
    out.extend(t.connection_points.iter().map(|x| Obj::ConnectionPoint(*x)));
    out.extend(t.representations.iter().map(|x| Obj::Representation(*x)));
    out.extend(t.items.iter().map(|x| Obj::Item(*x)));
    out.extend(t.wires.iter().map(|x| Obj::Wire(*x)));
    out.extend(t.cables.iter().map(|x| Obj::Cable(*x)));
    out.extend(t.routes.iter().map(|x| Obj::Route(*x)));
    out.extend(t.aids.iter().map(|x| Obj::Aid(*x)));
    out.extend(t.loose_parts.iter().map(|x| Obj::LoosePart(*x)));
    out.extend(t.enclosures.iter().map(|x| Obj::Enclosure(*x)));
    out.extend(t.panel_items.iter().map(|x| Obj::PanelItem(*x)));
    out.extend(t.underlays.iter().map(|x| Obj::Underlay(*x)));
    out.extend(t.images.iter().map(|x| Obj::Image(*x)));
    out.extend(t.attachments.iter().map(|x| Obj::Attachment(*x)));
    out.extend(t.placed_images.iter().map(|x| Obj::PlacedImage(*x)));
    if scope.project {
        out.push(Obj::Project);
    }
    out
}

/// Whether `obj` differs between `a` and `b`.
pub(super) fn differs(a: &Document, b: &Document, obj: Obj) -> bool {
    match obj {
        Obj::Page(i) => a.pages.get(&i) != b.pages.get(&i),
        Obj::Folder(i) => a.folders.get(&i) != b.folders.get(&i),
        Obj::Layer(i) => a.layers.get(&i) != b.layers.get(&i),
        Obj::Definition(i) => a.definitions.get(&i) != b.definitions.get(&i),
        Obj::Device(i) => a.devices.get(&i) != b.devices.get(&i),
        Obj::ConnectionPoint(i) => a.connection_points.get(&i) != b.connection_points.get(&i),
        Obj::Representation(i) => a.representations.get(&i) != b.representations.get(&i),
        Obj::Item(i) => a.items.get(&i) != b.items.get(&i),
        Obj::Wire(i) => a.wires.get(&i) != b.wires.get(&i),
        Obj::Cable(i) => a.cables.get(&i) != b.cables.get(&i),
        Obj::Route(i) => a.routes.get(&i) != b.routes.get(&i),
        Obj::Aid(i) => a.aids.get(&i) != b.aids.get(&i),
        Obj::LoosePart(i) => a.loose_parts.get(&i) != b.loose_parts.get(&i),
        Obj::Enclosure(i) => a.enclosures.get(&i) != b.enclosures.get(&i),
        Obj::PanelItem(i) => a.panel_items.get(&i) != b.panel_items.get(&i),
        Obj::Underlay(i) => a.underlays.get(&i) != b.underlays.get(&i),
        Obj::Image(i) => a.images.get(&i) != b.images.get(&i),
        Obj::Attachment(i) => a.attachments.get(&i) != b.attachments.get(&i),
        Obj::PlacedImage(i) => a.placed_images.get(&i) != b.placed_images.get(&i),
        Obj::Project => {
            a.display != b.display
                || a.project != b.project
                || a.settings != b.settings
                || a.libraries != b.libraries
                || a.standard != b.standard
                || a.styles != b.styles
        }
    }
}

/// Whether `doc` holds `obj` (the project always).
pub fn holds(doc: &Document, obj: Obj) -> bool {
    match obj {
        Obj::Page(i) => doc.pages.contains_key(&i),
        Obj::Folder(i) => doc.folders.contains_key(&i),
        Obj::Layer(i) => doc.layers.contains_key(&i),
        Obj::Definition(i) => doc.definitions.contains_key(&i),
        Obj::Device(i) => doc.devices.contains_key(&i),
        Obj::ConnectionPoint(i) => doc.connection_points.contains_key(&i),
        Obj::Representation(i) => doc.representations.contains_key(&i),
        Obj::Item(i) => doc.items.contains_key(&i),
        Obj::Wire(i) => doc.wires.contains_key(&i),
        Obj::Cable(i) => doc.cables.contains_key(&i),
        Obj::Route(i) => doc.routes.contains_key(&i),
        Obj::Aid(i) => doc.aids.contains_key(&i),
        Obj::LoosePart(i) => doc.loose_parts.contains_key(&i),
        Obj::Enclosure(i) => doc.enclosures.contains_key(&i),
        Obj::PanelItem(i) => doc.panel_items.contains_key(&i),
        Obj::Underlay(i) => doc.underlays.contains_key(&i),
        Obj::Image(i) => doc.images.contains_key(&i),
        Obj::Attachment(i) => doc.attachments.contains_key(&i),
        Obj::PlacedImage(i) => doc.placed_images.contains_key(&i),
        Obj::Project => true,
    }
}

/// Copy `obj` from `from` into `to` (or remove it there when `from` lacks it).
pub(super) fn copy(to: &mut Document, from: &Document, obj: Obj) {
    pub(super) fn put<K: Ord + Copy, V: Clone>(to: &mut BTreeMap<K, V>, from: &BTreeMap<K, V>, k: K) {
        match from.get(&k) {
            Some(v) => to.insert(k, v.clone()),
            None => to.remove(&k),
        };
    }
    if matches!(obj, Obj::Page(_) | Obj::Folder(_)) {
        to.book.forget();
    }
    match obj {
        Obj::Page(i) => put(&mut to.pages, &from.pages, i),
        Obj::Folder(i) => put(&mut to.folders, &from.folders, i),
        Obj::Layer(i) => put(&mut to.layers, &from.layers, i),
        Obj::Definition(i) => put(&mut to.definitions, &from.definitions, i),
        Obj::Device(i) => put(&mut to.devices, &from.devices, i),
        Obj::ConnectionPoint(i) => put(&mut to.connection_points, &from.connection_points, i),
        Obj::Representation(i) => put(&mut to.representations, &from.representations, i),
        Obj::Item(i) => put(&mut to.items, &from.items, i),
        Obj::Wire(i) => put(&mut to.wires, &from.wires, i),
        Obj::Cable(i) => put(&mut to.cables, &from.cables, i),
        Obj::Route(i) => put(&mut to.routes, &from.routes, i),
        Obj::Aid(i) => put(&mut to.aids, &from.aids, i),
        Obj::LoosePart(i) => put(&mut to.loose_parts, &from.loose_parts, i),
        Obj::Enclosure(i) => put(&mut to.enclosures, &from.enclosures, i),
        Obj::PanelItem(i) => put(&mut to.panel_items, &from.panel_items, i),
        Obj::Underlay(i) => put(&mut to.underlays, &from.underlays, i),
        Obj::Image(i) => put(&mut to.images, &from.images, i),
        Obj::Attachment(i) => put(&mut to.attachments, &from.attachments, i),
        Obj::PlacedImage(i) => put(&mut to.placed_images, &from.placed_images, i),
        Obj::Project => {}
    }
}

pub(super) fn set<K: Ord + Copy, V>(map: &mut BTreeMap<K, V>, k: K, v: Option<V>) {
    match v {
        Some(v) => map.insert(k, v),
        None => map.remove(&k),
    };
}

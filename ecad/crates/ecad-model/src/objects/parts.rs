//! Parts: what is bought for a device, a loose BOM item, a cable or a cable type, in one shape.
//!
//! # Semantics
//! - Nothing is required to store but an object's identity: every field here may be blank while the design is
//!   being built. Whether an item is complete is judged by Checks (the project's Required fields), never by the
//!   data shape; a blank field of a bought part ([`PartLine::is_bought`]) shows as `?` on the BOM so the gap is
//!   visible, and a device whose part names nothing to buy has no BOM row (a Checks row instead).
//! - A [`PartRef`] is a company's code for an item: the manufacturer and its part number, or a supplier and its
//!   order code (either may be blank; a user may type `generic`).
//! - A [`PartLine`] is one thing to buy: who makes it (`made_by`), who it is bought from (`bought_from`), what it
//!   is in words, how many and in what unit, and the pack sizes it is sold in ([`crate::objects::bom::PackSizes`]). The
//!   quantity always counts the unit; what to order in packs is the BOM's.
//! - A device has a main part (`None`: no part chosen yet, its own slot) and [`Accessory`] lines; an accessory may
//!   come from another maker. There is no shared manufacturer at device level, and nothing fills a company in
//!   silently.
//! - **A part over a default.** Where a part has a default (a strip's accessory and terminal-type parts over the
//!   project's, a jumper bar's over its strip's jumper part, a cable's over its cable type's), each blank field takes the default's field
//!   ([`PartLine::over`]), and the panels show it as inherited ([`PartLine::inherits`]). One exception: the default's supplier,
//!   order code, description and stock length are the default's part's: a part with no part number of its own takes them (whether or
//!   not the default has one); a part number of its own takes them only when the default has the same one. The defaults are stored apart; nothing copies
//!   them into the part.
//! - A part cut from stock or used up in the work (DIN rail, ferrules, cable ties) is a **consumable**, listed in the
//!   BOM's own group for them; a part somebody else buys is left out of the BOM. `on_bom` is the choice made on the line
//!   ([`OnBom`]); blank, what the thing is says it (a rail, a trunking run and a busbar are consumables, a cable is listed
//!   as its type and the BOM's setup say, anything else is listed).
//! - `stock_length` is the length one piece is sold in, in metres: a part counted by its length is then bought in whole
//!   pieces. It means nothing for a part counted in pieces.
//! - A device's main part and its accessories may bring contacts ([`PartLine::contacts`]): what one piece has. The device
//!   has them all ([`crate::Device::part_contacts`]) while no list is typed on it. Nothing else's part brings any.
//! - An accessory may say what it is ([`PartType`]): a built-in kind, a type on the project's list, or
//!   a name typed for it alone. It is told apart from
//!   the main part by where it is stored, never by its type, and the type changes no quantity, tick or purchase.
//!   Blank shows as **Accessory** and nothing asks for it.
//! - `company` is text; a typed company list may replace it later, in this one place.

use serde::{Deserialize, Serialize};

use crate::objects::bom::PackSizes;
use crate::objects::devices::{ContactSet, PartText};
use crate::objects::loose_part::{ItemUnit, MAX_QTY_MILLI, Qty};
use crate::objects::styles::StyleRef;

/// The most characters a part's description has: room for a full catalogue description.
pub const MAX_PART_DESCRIPTION: usize = 255;

/// A part's description, when given: one line, 1 to [`MAX_PART_DESCRIPTION`] characters. Longer text is refused,
/// never cut.
pub type PartDescription = crate::naming::text::Text<MAX_PART_DESCRIPTION>;

/// A company's code for an item: the manufacturer's part number or a supplier's order code.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<PartText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_number: Option<PartText>,
}

impl PartRef {
    /// Whether both are blank.
    pub fn is_blank(&self) -> bool {
        self.company.is_none() && self.part_number.is_none()
    }
}

/// One thing to buy.
///
/// # Example
/// ```
/// use ecad_model::objects::parts::{PartLine, PartRef};
/// let made_by = PartRef { company: Some("Maker".parse().unwrap()), part_number: Some("CT-9A".parse().unwrap()) };
/// let l = PartLine::one(made_by);
/// assert_eq!(serde_json::to_string(&l).unwrap(), r#"{"made_by":{"company":"Maker","part_number":"CT-9A"},"quantity":"1","unit":"pcs"}"#);
/// assert!(serde_json::from_str::<PartLine>("{}").is_ok(), "every field may be blank");
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartLine {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<PartRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bought_from: Option<PartRef>,
    /// What it is, in words (a device's main part may leave it to the device's description).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<PartDescription>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Qty>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<ItemUnit>,
    /// The sizes it is sold in, in what `quantity` counts; left out when not known.
    #[serde(default, skip_serializing_if = "PackSizes::is_empty")]
    pub packs: PackSizes,
    /// Where the BOM lists it; blank: what the thing is says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<OnBom>,
    /// The length of one piece as sold, in metres, for a part cut to length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_length: Option<Qty>,
    /// The contacts one piece of it has (a contactor's own, an auxiliary contact block's).
    #[serde(default, skip_serializing_if = "ContactSet::is_empty")]
    pub contacts: ContactSet,
}

crate::word_enum! {
    /// Where the BOM lists a part, once somebody chose.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum OnBom {
        /// With the parts.
        Listed,
        /// With the Consumables.
        Consumables,
        /// Nowhere: somebody else buys it, or it is there already.
        LeftOut,
    }
}

/// What the tick that puts a part on the BOM is called (an English key; docs/reference/fields.md).
pub const INCLUDE: &str = "Include in BOM";
/// What the tick that lists a part with the Consumables is called (an English key; docs/reference/fields.md).
pub const CONSUMABLE: &str = "Consumable";
/// What the length one piece is sold in is called.
pub const STOCK_LENGTH: &str = "Stock length";
/// What the contacts a part has are called (an English key; docs/reference/fields.md).
pub const CONTACTS: &str = "Contacts";

/// Why contacts on the part of anything but a device are refused.
pub const NO_CONTACTS: &str = "only a device's main part and its accessories have contacts";

impl PartLine {
    /// One piece made by `made_by`.
    pub fn one(made_by: PartRef) -> PartLine {
        PartLine { made_by: Some(made_by), quantity: Some(Qty::ONE), unit: Some(ItemUnit::Pcs), ..PartLine::default() }
    }

    /// How many, for sums: its quantity, else one.
    pub fn count(&self) -> Qty {
        self.quantity.unwrap_or(Qty::ONE)
    }

    /// What it counts in, for sums: its unit, else pieces.
    pub fn counted_in(&self) -> ItemUnit {
        self.unit.unwrap_or_default()
    }

    /// How many pieces it is: its quantity, or one of a part counted by its length.
    pub fn pieces(&self) -> u64 {
        if self.counted_in() == ItemUnit::Metres { 1 } else { self.count().0 / 1000 }
    }

    /// The manufacturer, when given.
    pub fn maker(&self) -> Option<&str> {
        self.made_by.as_ref().and_then(|m| m.company.as_ref()).map(|t| t.as_str())
    }

    /// The manufacturer part number, when given.
    pub fn part_number(&self) -> Option<&str> {
        self.made_by.as_ref().and_then(|m| m.part_number.as_ref()).map(|t| t.as_str())
    }

    /// The supplier, when given.
    pub fn supplier(&self) -> Option<&str> {
        self.bought_from.as_ref().and_then(|m| m.company.as_ref()).map(|t| t.as_str())
    }

    /// The supplier order code (Supplier Part No), when given.
    pub fn order_code(&self) -> Option<&str> {
        self.bought_from.as_ref().and_then(|m| m.part_number.as_ref()).map(|t| t.as_str())
    }

    /// The value of the field a command calls `key`, as text (`maker`, `article_number`, `pack` …).
    pub fn text(&self, key: &str) -> Option<String> {
        use crate::naming::words::Word;
        use crate::objects::devices::{ARTICLE_KEY, DESCRIPTION_KEY, MAKER_KEY, PART_NUMBER_KEY, SUPPLIER_KEY};
        let own = |v: Option<&str>| v.map(str::to_string);
        match key {
            MAKER_KEY => own(self.maker()),
            PART_NUMBER_KEY => own(self.part_number()),
            SUPPLIER_KEY => own(self.supplier()),
            ARTICLE_KEY => own(self.order_code()),
            DESCRIPTION_KEY => self.description.as_ref().map(ToString::to_string),
            "qty" => self.quantity.map(|q| q.to_string()),
            "unit" => self.unit.map(|u| u.word().to_string()),
            "pack" => (!self.packs.is_empty()).then(|| self.packs.to_string()),
            "on_bom" => self.on_bom.map(|on| on.word().to_string()),
            "stock_length" => self.stock_length.map(|l| l.to_string()),
            "contacts" => (!self.contacts.is_empty()).then(|| self.contacts.to_string()),
            _ => None,
        }
    }

    /// Whether it names something to buy: a maker, a part number, a supplier or an order code. A description,
    /// quantity or pack alone names nothing a buyer can order, so a BOM leaves such a part out.
    pub fn is_bought(&self) -> bool {
        self.made_by.as_ref().is_some_and(|r| !r.is_blank()) || self.bought_from.as_ref().is_some_and(|r| !r.is_blank())
    }

    /// Whether every field is blank.
    pub fn is_blank(&self) -> bool {
        *self == PartLine::default()
    }

    /// This part over a default one, field by field: each blank field of its own takes the default's
    /// ([`PartField`]: the maker and its part number, the supplier and its order code, the description, quantity,
    /// unit and pack each count as one field). The one rule for every part with a default (a strip's accessory over
    /// the project's); [`PartLine::inherits`] names the fields that came from the default.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::parts::{PartField, PartLine, PartRef};
    /// let own = PartLine { made_by: Some(PartRef { company: None, part_number: Some("ES-1".parse().unwrap()) }), ..PartLine::default() };
    /// let project = PartLine { made_by: Some(PartRef { company: Some("Maker".parse().unwrap()), part_number: Some("ES-9".parse().unwrap()) }), ..PartLine::default() };
    /// let line = own.over(&project);
    /// assert_eq!((line.maker(), line.part_number()), (Some("Maker"), Some("ES-1")));
    /// assert_eq!(own.inherits(&project), vec![PartField::Maker]);
    /// // Another part number takes no order code from the default, nor how that part is sold.
    /// let coded = PartLine { bought_from: Some(PartRef { company: None, part_number: Some("A-1".parse().unwrap()) }), ..project.clone() };
    /// assert_eq!(own.over(&coded).order_code(), None);
    /// // A blank part number takes the default's supplier even when the default has no part number either.
    /// let stocked = PartLine { bought_from: Some(PartRef { company: Some("Shop".parse().unwrap()), part_number: None }), ..PartLine::default() };
    /// assert_eq!(PartLine::default().over(&stocked).supplier(), Some("Shop"));
    /// ```
    pub fn over(&self, default: &PartLine) -> PartLine {
        // A blank part number takes every blank field; a part number of its own takes the default's supplier, order
        // code, description, quantity and pack only when the default has the same one.
        let same = match (self.part_number(), default.part_number()) {
            (None, _) => true,
            (Some(a), Some(b)) => a == b,
            (Some(_), None) => false,
        };
        let blank = PartLine::default();
        let named = if same { default } else { &blank };
        let side = |own: &Option<PartRef>, def: &Option<PartRef>| {
            let r = PartRef {
                company: own.as_ref().and_then(|r| r.company.clone()).or_else(|| def.as_ref().and_then(|r| r.company.clone())),
                part_number: own.as_ref().and_then(|r| r.part_number.clone()).or_else(|| def.as_ref().and_then(|r| r.part_number.clone())),
            };
            (!r.is_blank()).then_some(r)
        };
        PartLine {
            made_by: side(&self.made_by, &default.made_by),
            bought_from: side(&self.bought_from, &named.bought_from),
            description: self.description.clone().or_else(|| named.description.clone()),
            quantity: self.quantity.or(named.quantity),
            unit: self.unit.or(default.unit),
            packs: if self.packs.is_empty() { named.packs.clone() } else { self.packs.clone() },
            on_bom: self.on_bom.or(default.on_bom),
            stock_length: self.stock_length.or(named.stock_length),
            contacts: if self.contacts.is_empty() { named.contacts.clone() } else { self.contacts.clone() },
        }
    }

    /// The fields [`PartLine::over`] takes from `default`: blank here, given there.
    pub fn inherits(&self, default: &PartLine) -> Vec<PartField> {
        let line = self.over(default);
        <PartField as crate::naming::words::Word>::ALL.iter().copied().filter(|f| !self.has(*f) && line.has(*f)).collect()
    }

    /// Whether field `f` is given.
    pub fn has(&self, f: PartField) -> bool {
        match f {
            PartField::Maker => self.maker().is_some(),
            PartField::PartNumber => self.part_number().is_some(),
            PartField::Supplier => self.supplier().is_some(),
            PartField::OrderCode => self.order_code().is_some(),
            PartField::Description => self.description.is_some(),
            PartField::Quantity => self.quantity.is_some(),
            PartField::Unit => self.unit.is_some(),
            PartField::Pack => !self.packs.is_empty(),
            PartField::OnBom => self.on_bom.is_some(),
            PartField::StockLength => self.stock_length.is_some(),
        }
    }

    /// Why it is not well formed, if it is not: a quantity out of range, pieces that are not whole, a pack too
    /// large. (Blank fields are well formed: Checks judge completeness.)
    pub fn problem(&self) -> Option<String> {
        let unit = self.counted_in();
        if let Some(q) = self.quantity {
            if q.0 == 0 || q.0 > MAX_QTY_MILLI {
                return Some(format!("quantity {q} is out of range (more than 0, at most 9999)"));
            }
            if unit == ItemUnit::Pcs && !q.whole() {
                return Some(format!("quantity {q} pieces is not whole"));
            }
        }
        if let Some(l) = self.stock_length.filter(|l| l.0 == 0 || l.0 > MAX_QTY_MILLI) {
            return Some(format!("a stock length of {l} m is out of range (more than 0, at most 9999)"));
        }
        self.packs.problem().or_else(|| self.contacts.problem())
    }

    /// [`PartLine::problem`] of a part counted in pieces and no other way (a connector's half, a strip's terminals and
    /// accessories): metres, a stock length and contacts are one too.
    pub fn problem_in_pieces(&self) -> Option<String> {
        if self.counted_in() == ItemUnit::Metres || self.stock_length.is_some() {
            return Some("it is counted in pieces".to_string());
        }
        if !self.contacts.is_empty() {
            return Some(NO_CONTACTS.to_string());
        }
        self.problem()
    }
}

crate::word_enum! {
    /// One field of a [`PartLine`], as [`PartLine::over`] inherits it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PartField {
        Maker,
        PartNumber,
        Supplier,
        OrderCode,
        Description,
        Quantity,
        Unit,
        Pack,
        OnBom,
        StockLength,
    }
}

/// The longest kit name.
pub const MAX_KIT: usize = 64;
/// A kit's name: the lines bought together under one heading.
pub type KitName = crate::naming::text::Text<MAX_KIT>;
/// The longest sub-item name (a strip label or a fuse number).
pub const MAX_SUB: usize = 12;
/// A sub-item an accessory is counted per: a strip position's label or a fuse number.
pub type SubName = crate::naming::text::Text<MAX_SUB>;
/// Most sub-items one accessory names.
pub const MAX_SUBS: usize = 999;

crate::word_enum! {
    /// A connector's half.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Half {
        /// The socket half.
        #[strum(serialize = "s")]
        Socket,
        /// The plug half.
        #[strum(serialize = "p")]
        Plug,
    }
}

/// The key of an accessory's listed part type in the document's index of style users; never a property.
pub const PART_TYPE_KEY: &str = "part_type";

/// The name typed for a part type of one's own.
pub type PartTypeName = crate::objects::styles::StyleName;

/// What an accessory is on its device: a built-in kind, a type on the project's list, or a name typed for it alone.
///
/// Its text form, for a command: a built-in word (`contact_block`), the listed type's id (`#` and 32 hex digits), or
/// `custom:` and the name.
///
/// # Example
/// ```
/// use ecad_model::objects::parts::PartType;
/// let brake = PartType::named("Brake").unwrap();
/// assert_eq!(brake.to_string(), "custom:Brake");
/// assert_eq!(serde_json::to_string(&brake).unwrap(), r#"{"custom":"Brake"}"#);
/// assert_eq!(serde_json::to_string(&PartType::Fuse).unwrap(), r#""fuse""#);
/// // A built-in's own name is that built-in, so one kind has one type.
/// assert_eq!(PartType::named("memory card").unwrap(), PartType::MemoryCard);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartType {
    ContactBlock,
    Suppressor,
    Operator,
    Fuse,
    MemoryCard,
    Plug,
    Marker,
    Cover,
    Mounting,
    Spare,
    /// One on the project's list of part types: its name is the list's.
    Listed(StyleRef),
    /// A name typed for this accessory alone.
    Custom(PartTypeName),
}

/// What the type of a part line is called (an English key; docs/reference/fields.md).
pub const PART_TYPE: &str = "Part type";
/// What a device's main part shows as its type: it follows from where the part is stored.
pub const MAIN_PART: &str = "Main part";
/// What an accessory with no type chosen shows.
pub const ACCESSORY: &str = "Accessory";

impl PartType {
    /// Before the name of a type of one's own, in its text form.
    const CUSTOM: &str = "custom:";
    /// The built-in kinds, in the order a list shows them, each with its word and its name (an English key).
    pub const BUILT_IN: [(PartType, &'static str, &'static str); 10] = [
        (PartType::ContactBlock, "contact_block", "Contact block"),
        (PartType::Suppressor, "suppressor", "Suppressor"),
        (PartType::Operator, "operator", "Operator or handle"),
        (PartType::Fuse, "fuse", "Fuse"),
        (PartType::MemoryCard, "memory_card", "Memory card"),
        (PartType::Plug, "plug", "Plug or connector"),
        (PartType::Marker, "marker", "Marker or label"),
        (PartType::Cover, "cover", "Cover or barrier"),
        (PartType::Mounting, "mounting", "Mounting"),
        (PartType::Spare, "spare", "Spare"),
    ];

    /// The type a person calls `name`: a built-in by its word or name, in any case, else one of their own.
    ///
    /// # Errors
    /// `name` is empty, too long, or not one line of text.
    pub fn named(name: &str) -> Result<PartType, crate::naming::text::TextError> {
        let name = name.trim();
        PartType::built_in(name).map_or_else(|| PartTypeName::new(name).map(PartType::Custom), Ok)
    }

    /// The built-in kind `text` is the word or the name of, in any case.
    pub fn built_in(text: &str) -> Option<PartType> {
        let t = text.trim();
        let hit = PartType::BUILT_IN.into_iter().find(|(_, word, name)| t.eq_ignore_ascii_case(word) || t.eq_ignore_ascii_case(name));
        hit.map(|(kind, ..)| kind)
    }

    /// The type of text form `text`; `None` for a word that names no built-in.
    pub fn parse(text: &str) -> Option<PartType> {
        let t = text.trim();
        match t.get(..Self::CUSTOM.len()).filter(|p| p.eq_ignore_ascii_case(Self::CUSTOM)) {
            Some(p) => PartType::named(t.get(p.len()..)?).ok(),
            None if t.starts_with('#') => StyleRef::parse(t).map(PartType::Listed),
            None => PartType::built_in(t),
        }
    }

    /// A built-in kind's name (an English key); `None` for one of the project's or one's own.
    pub fn label(&self) -> Option<&'static str> {
        PartType::BUILT_IN.iter().find(|(kind, ..)| kind == self).map(|(.., name)| *name)
    }
}

impl std::fmt::Display for PartType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PartType::Listed(id) => write!(f, "{id}"),
            PartType::Custom(name) => write!(f, "{}{name}", Self::CUSTOM),
            built_in => f.write_str(PartType::BUILT_IN.iter().find(|(kind, ..)| kind == built_in).map_or("", |(_, word, _)| word)),
        }
    }
}

/// A device's accessory: an aux contact, a handle, a suppressor, a brake, end plates on a strip.
///
/// # Semantics
/// - `applies_to`, when given, names the sub-items it is bought for (a strip's positions, a fuse bank's fuses): its
///   quantity is per sub-item, and a sub-item the device lacks is a Checks row.
/// - `half`: on a connector, the half it belongs to (its tag and location then follow that half).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accessory {
    pub line: PartLine,
    /// What it is; blank: an accessory, nothing more said. A listed type names its entry on the project's list.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub part_type: Option<PartType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<KitName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applies_to: Vec<SubName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half: Option<Half>,
}

impl Accessory {
    /// How many of its part are fitted: its quantity, per sub-item it is bought for; none of a spare, one of a length.
    pub fn fitted(&self) -> u64 {
        if self.part_type == Some(PartType::Spare) {
            return 0;
        }
        self.line.pieces().saturating_mul(u64::try_from(self.applies_to.len().max(1)).unwrap_or(u64::MAX))
    }

    /// `line`, with no type, kit, sub-items or half.
    pub fn of(line: PartLine) -> Accessory {
        Accessory { line, part_type: None, kit: None, applies_to: Vec::new(), half: None }
    }

    /// The entry of the project's list its type is, if it is one.
    pub fn listed_type(&self) -> Option<&StyleRef> {
        match &self.part_type {
            Some(PartType::Listed(id)) => Some(id),
            _ => None,
        }
    }
}

/// Most accessories one device has.
pub const MAX_ACCESSORIES: usize = 99;

//! Parts: what is bought for a device, a loose BOM item, a cable or a cable type, in one shape.
//!
//! # Semantics
//! - Nothing is required to store but an object's identity: every field here may be blank while the design is
//!   being built. Whether an item is complete is judged by Checks (the project's Required fields), never by the
//!   data shape; a blank field of a bought part ([`PartLine::is_bought`]) shows as `?` on the BOM so the gap is
//!   visible, and a device whose part names nothing to buy has no BOM row (a Checks row instead).
//! - A [`PartLine`] is one thing to buy: who makes it and the part number there (`manufacturer`,
//!   `manufacturer_part_no`), who it is bought from and the number to order it by (`supplier`, `supplier_part_no`), what
//!   it is in words, how many and in what unit, and the pack sizes it is sold in ([`crate::objects::bom::PackSizes`]).
//!   Any of them may be blank; a company is text, and a user may type `generic`. The quantity always counts the unit;
//!   what to order in packs is the BOM's.
//! - A device has a main part (`None`: no part chosen yet, its own slot) and [`Accessory`] lines; an accessory may
//!   come from another manufacturer. There is no shared manufacturer at device level, and nothing fills a company in
//!   silently.
//! - **A part over a default.** Where a part has a default (a strip's accessory and terminal-type parts over the
//!   project's, a jumper bar's over its strip's jumper part, a cable's over its cable type's), each blank field takes the default's field
//!   ([`PartLine::over`]), and the panels show it as inherited ([`PartLine::inherits`]). One exception: the default's supplier,
//!   supplier part number, description, web addresses and stock length are the default's part's: a part with no part number of its own takes them (whether or
//!   not the default has one); a part number of its own takes them only when the default has the same one. The defaults are stored apart; nothing copies
//!   them into the part.
//! - A part has two web addresses ([`WebAddress`]): `datasheet`, the manufacturer's page or document, and `link`, the
//!   company's own place for it. Only the address is kept, never what it leads to.
//! - A part cut from stock or used up in the work (DIN rail, ferrules, cable ties) is a **consumable**, listed in the
//!   BOM's own group for them; a part somebody else buys is left out of the BOM. `on_bom` is the choice made on the line
//!   ([`OnBom`]); blank, what the thing is says it (a rail, a trunking run and a busbar are consumables, a cable is listed
//!   as its type and the BOM's setup say, anything else is listed).
//! - `wire_sizes` is the range of wire sizes a part's own terminals take, as its datasheet gives it. It belongs to the part,
//!   so it goes with the part number as the supplier part number does. Blank says nothing, and nothing asks for it.
//! - `stock_length` is the length one piece is sold in, in metres: a part counted by its length is then bought in whole
//!   pieces. It means nothing for a part counted in pieces.
//! - A device's main part and its accessories may bring contacts ([`PartLine::contacts`]): what one piece has. The device
//!   has them all ([`crate::Device::part_contacts`]) while no list is typed on it. Nothing else's part brings any.
//! - An accessory may say what it is ([`PartType`]): a built-in kind, a type on the project's list, or
//!   a name typed for it alone. It is told apart from
//!   the main part by where it is stored, never by its type, and the type changes no quantity, tick or purchase.
//!   Blank shows as **Accessory** and nothing asks for it.

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::naming::web::WebAddress;
use crate::objects::bom::PackSizes;
use crate::objects::devices::{ContactSet, PartText};
use crate::objects::loose_part::{ItemUnit, MAX_QTY_MILLI, Qty};
use crate::objects::styles::StyleRef;
use crate::objects::wire_range::WireRange;

/// The most characters a part's description has: room for a full catalogue description.
pub const MAX_PART_DESCRIPTION: usize = 255;

/// A part's description, when given: one line, 1 to [`MAX_PART_DESCRIPTION`] characters. Longer text is refused,
/// never cut.
pub type PartDescription = crate::naming::text::Text<MAX_PART_DESCRIPTION>;

/// One thing to buy.
///
/// # Example
/// ```
/// use ecad_model::objects::parts::PartLine;
/// let l = PartLine::one("Maker".parse().ok(), "CT-9A".parse().ok());
/// assert_eq!(serde_json::to_string(&l).unwrap(), r#"{"manufacturer":"Maker","manufacturer_part_no":"CT-9A","qty":"1","unit":"each"}"#);
/// assert!(serde_json::from_str::<PartLine>("{}").is_ok(), "every field may be blank");
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartLine {
    /// The company that makes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<PartText>,
    /// The manufacturer's number for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<PartText>,
    /// The company it is bought from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier: Option<PartText>,
    /// The supplier's number for it: what is ordered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<PartText>,
    /// What it is, in words (a device's main part may leave it to the device's description).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<PartDescription>,
    /// The manufacturer's page or document about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<WebAddress>,
    /// The company's own place for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<WebAddress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qty: Option<Qty>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<ItemUnit>,
    /// The sizes it is sold in, in what `qty` counts; left out when not known.
    #[serde(default, skip_serializing_if = "PackSizes::is_empty")]
    pub pack_size: PackSizes,
    /// Where the BOM lists it; blank: what the thing is says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<OnBom>,
    /// The length of one piece as sold, in metres, for a part cut to length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock_length: Option<Qty>,
    /// The contacts one piece of it has (a contactor's own, an auxiliary contact block's).
    #[serde(default, skip_serializing_if = "ContactSet::is_empty")]
    pub contacts: ContactSet,
    /// The sizes of wire it takes: a terminal's clamp, a ferrule, a device's own terminals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<WireRange>,
    /// What it does in a circuit (a timer's function, an emergency stop that stays), over the symbol of the device it is fitted to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<Box<crate::objects::behaviour::Said>>,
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
/// What the web address of a part's datasheet is called (an English key; docs/reference/fields.md).
pub const DATASHEET: &str = "Datasheet";
/// What the web address of the company's own place for a part is called (an English key; docs/reference/fields.md).
pub const LINK: &str = "Link";
/// What the sizes of wire a part takes are called (an English key; docs/reference/fields.md).
pub const WIRE_SIZES: &str = "Wire sizes it takes";
/// What the contacts a part has are called (an English key; docs/reference/fields.md).
pub const CONTACTS: &str = "Contacts";

/// What the kind and the figures of a part in a circuit are called.
pub const BEHAVIOUR: &str = "What it does";

/// Why the part of anything but a device is refused when it says what it does in a circuit.
pub const NO_BEHAVIOUR: &str = "only a device's main part and its accessories say what they do in a circuit";

/// Why contacts on the part of anything but a device are refused.
pub const NO_CONTACTS: &str = "only a device's main part and its accessories have contacts";

impl PartLine {
    /// One piece of a manufacturer's part.
    pub fn one(manufacturer: Option<PartText>, manufacturer_part_no: Option<PartText>) -> PartLine {
        PartLine { manufacturer, manufacturer_part_no, qty: Some(Qty::ONE), unit: Some(ItemUnit::Each), ..PartLine::default() }
    }

    /// How many, for sums: its quantity, else one.
    pub fn count(&self) -> Qty {
        self.qty.unwrap_or(Qty::ONE)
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
    pub fn manufacturer(&self) -> Option<&str> {
        self.manufacturer.as_ref().map(|t| t.as_str())
    }

    /// The manufacturer part number, when given.
    pub fn manufacturer_part_no(&self) -> Option<&str> {
        self.manufacturer_part_no.as_ref().map(|t| t.as_str())
    }

    /// The supplier, when given.
    pub fn supplier(&self) -> Option<&str> {
        self.supplier.as_ref().map(|t| t.as_str())
    }

    /// The supplier part number, when given.
    pub fn supplier_part_no(&self) -> Option<&str> {
        self.supplier_part_no.as_ref().map(|t| t.as_str())
    }

    /// The web address of its datasheet, when given.
    pub fn datasheet(&self) -> Option<&str> {
        self.datasheet.as_ref().map(|t| t.as_str())
    }

    /// The web address of the company's own place for it, when given.
    pub fn link(&self) -> Option<&str> {
        self.link.as_ref().map(|t| t.as_str())
    }

    /// The value of the field a command calls `key`, as text (`manufacturer`, `supplier_part_no`, `pack_size` …).
    pub fn text(&self, key: &str) -> Option<String> {
        use crate::naming::words::Word;
        use crate::objects::devices::{
            DATASHEET_KEY, DESCRIPTION_KEY, LINK_KEY, MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY,
        };
        let own = |v: Option<&str>| v.map(str::to_string);
        match key {
            MANUFACTURER_KEY => own(self.manufacturer()),
            MANUFACTURER_PART_NO_KEY => own(self.manufacturer_part_no()),
            SUPPLIER_KEY => own(self.supplier()),
            SUPPLIER_PART_NO_KEY => own(self.supplier_part_no()),
            DESCRIPTION_KEY => self.description.as_ref().map(ToString::to_string),
            DATASHEET_KEY => own(self.datasheet()),
            LINK_KEY => own(self.link()),
            "qty" => self.qty.map(|q| q.to_string()),
            "unit" => self.unit.map(|u| u.word().to_string()),
            "pack_size" => (!self.pack_size.is_empty()).then(|| self.pack_size.to_string()),
            "on_bom" => self.on_bom.map(|on| on.word().to_string()),
            "stock_length" => self.stock_length.map(|l| l.to_string()),
            "contacts" => (!self.contacts.is_empty()).then(|| self.contacts.to_string()),
            "behaviour" => self.behaviour.as_ref().map(|said| said.to_string()),
            "wire_sizes" => self.wire_sizes.map(|r| r.to_string()),
            _ => None,
        }
    }

    /// Whether it names something to buy: a manufacturer, a part number, a supplier or a supplier part number. A description,
    /// quantity or pack alone names nothing a buyer can order, so a BOM leaves such a part out.
    pub fn is_bought(&self) -> bool {
        self.manufacturer.is_some() || self.manufacturer_part_no.is_some() || self.supplier.is_some() || self.supplier_part_no.is_some()
    }

    /// What it is called in a list: its description, its manufacturer and its number, as far as they are given.
    pub fn named(&self) -> String {
        let words = [self.description.as_ref().map(|d| d.as_str()), self.manufacturer(), self.manufacturer_part_no()];
        words.into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    /// Whether every field is blank.
    pub fn is_blank(&self) -> bool {
        *self == PartLine::default()
    }

    /// This part over a default one, field by field: each blank field of its own takes the default's
    /// ([`PartField`]: the manufacturer and its part number, the supplier and its supplier part number, the description, each web
    /// address, quantity, unit and pack each count as one field). The one rule for every part with a default (a strip's accessory over
    /// the project's); [`PartLine::inherits`] names the fields that came from the default.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::parts::{PartField, PartLine};
    /// let own = PartLine { manufacturer_part_no: "ES-1".parse().ok(), ..PartLine::default() };
    /// let project = PartLine { manufacturer: "Maker".parse().ok(), manufacturer_part_no: "ES-9".parse().ok(), ..PartLine::default() };
    /// let line = own.over(&project);
    /// assert_eq!((line.manufacturer(), line.manufacturer_part_no()), (Some("Maker"), Some("ES-1")));
    /// assert_eq!(own.inherits(&project), vec![PartField::Manufacturer]);
    /// // Another part number takes no order code from the default, nor how that part is sold.
    /// let coded = PartLine { supplier_part_no: "A-1".parse().ok(), ..project.clone() };
    /// assert_eq!(own.over(&coded).supplier_part_no(), None);
    /// // A blank part number takes the default's supplier even when the default has no part number either.
    /// let stocked = PartLine { supplier: "Shop".parse().ok(), ..PartLine::default() };
    /// assert_eq!(PartLine::default().over(&stocked).supplier(), Some("Shop"));
    /// ```
    pub fn over(&self, default: &PartLine) -> PartLine {
        // A blank part number takes every blank field; a part number of its own takes the default's supplier, order
        // code, description, web addresses, quantity and pack only when the default has the same one.
        let same = match (self.manufacturer_part_no(), default.manufacturer_part_no()) {
            (None, _) => true,
            (Some(a), Some(b)) => a == b,
            (Some(_), None) => false,
        };
        let blank = PartLine::default();
        let named = if same { default } else { &blank };
        PartLine {
            manufacturer: self.manufacturer.clone().or_else(|| default.manufacturer.clone()),
            manufacturer_part_no: self.manufacturer_part_no.clone().or_else(|| default.manufacturer_part_no.clone()),
            supplier: self.supplier.clone().or_else(|| named.supplier.clone()),
            supplier_part_no: self.supplier_part_no.clone().or_else(|| named.supplier_part_no.clone()),
            description: self.description.clone().or_else(|| named.description.clone()),
            datasheet: self.datasheet.clone().or_else(|| named.datasheet.clone()),
            link: self.link.clone().or_else(|| named.link.clone()),
            qty: self.qty.or(named.qty),
            unit: self.unit.or(default.unit),
            pack_size: if self.pack_size.is_empty() { named.pack_size.clone() } else { self.pack_size.clone() },
            on_bom: self.on_bom.or(default.on_bom),
            stock_length: self.stock_length.or(named.stock_length),
            contacts: if self.contacts.is_empty() { named.contacts.clone() } else { self.contacts.clone() },
            wire_sizes: self.wire_sizes.or(named.wire_sizes),
            behaviour: self.behaviour.clone().or_else(|| named.behaviour.clone()),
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
            PartField::Manufacturer => self.manufacturer().is_some(),
            PartField::ManufacturerPartNo => self.manufacturer_part_no().is_some(),
            PartField::Supplier => self.supplier().is_some(),
            PartField::SupplierPartNo => self.supplier_part_no().is_some(),
            PartField::Description => self.description.is_some(),
            PartField::Datasheet => self.datasheet.is_some(),
            PartField::Link => self.link.is_some(),
            PartField::Qty => self.qty.is_some(),
            PartField::Unit => self.unit.is_some(),
            PartField::PackSize => !self.pack_size.is_empty(),
            PartField::OnBom => self.on_bom.is_some(),
            PartField::StockLength => self.stock_length.is_some(),
            PartField::WireSizes => self.wire_sizes.is_some(),
        }
    }

    /// Why it is not well formed, if it is not: a quantity out of range, pieces that are not whole, a pack too
    /// large. (Blank fields are well formed: Checks judge completeness.)
    pub fn problem(&self) -> Option<String> {
        let unit = self.counted_in();
        if let Some(q) = self.qty {
            if q.0 == 0 || q.0 > MAX_QTY_MILLI {
                return Some(format!("quantity {q} is out of range (more than 0, at most 9999)"));
            }
            if unit == ItemUnit::Each && !q.whole() {
                return Some(format!("quantity {q} pieces is not whole"));
            }
        }
        if let Some(l) = self.stock_length.filter(|l| l.0 == 0 || l.0 > MAX_QTY_MILLI) {
            return Some(format!("a stock length of {l} m is out of range (more than 0, at most 9999)"));
        }
        self.pack_size.problem().or_else(|| self.contacts.problem())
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
        if self.behaviour.is_some() {
            return Some(NO_BEHAVIOUR.to_string());
        }
        self.problem()
    }
}

crate::word_enum! {
    /// One field of a [`PartLine`], as [`PartLine::over`] inherits it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PartField {
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        Description,
        Datasheet,
        Link,
        Qty,
        Unit,
        PackSize,
        OnBom,
        StockLength,
        WireSizes,
    }
}

impl PartField {
    /// Its name as a list heads it (an English key; docs/reference/fields.md).
    pub fn name(self) -> &'static str {
        match self {
            PartField::Manufacturer => "Manufacturer",
            PartField::ManufacturerPartNo => "Manufacturer Part No",
            PartField::Supplier => "Supplier",
            PartField::SupplierPartNo => "Supplier Part No",
            PartField::Description => "Description",
            PartField::Datasheet => DATASHEET,
            PartField::Link => LINK,
            PartField::Qty => "Qty",
            PartField::Unit => "Unit",
            PartField::PackSize => "Pack size",
            PartField::OnBom => INCLUDE,
            PartField::StockLength => STOCK_LENGTH,
            PartField::WireSizes => WIRE_SIZES,
        }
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct Accessory {
    #[merge(nested)]
    pub line: PartLine,
    /// What it is; blank: an accessory, nothing more said. A listed type names its entry on the project's list.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    #[merge(label = "Part type")]
    pub part_type: Option<PartType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "Kit")]
    pub kit: Option<KitName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[merge(label = "For")]
    pub applies_to: Vec<SubName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "Half")]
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

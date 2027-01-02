//! The lines of the settings pages: one for each setting, with its plain name, what it changes, the defaults it holds and
//! the page it stands on. A default stands in one line, so [`place`] names the one place that sets it; the search and the
//! full list on Standard read the same table.

use ecad_model::objects::user_table::with_each;
use ecad_model::{StyleCatalogue, UserFieldNo};

use crate::settings::Section;

/// What a line shows in place of the plain controls of its defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    /// The frames as pictures, with the settings of the one picked and the project's sheet.
    Frames,
    /// The cover, with the order of its blocks.
    Cover,
    ReferenceStyle,
    ContactTable,
    /// The table of the kinds of text, with the font.
    TextTable,
    Digits,
    Dash,
    Case,
    /// The letter of each symbol.
    TagLetters,
    /// The table of tag letters.
    LetterWords,
    Provisional,
    PageStep,
    NumberBy,
    LabelRule,
    LabelMin,
    Colours,
    RevScheme,
    Pending,
    RevisionColumns,
    /// The table of page types.
    PageTypes,
    StripParts,
    StripSizes,
    PowerGroups,
    /// The way to the lists of the Wiring workspace.
    Wiring,
    /// A table of styles or types of the standard and the project, which opens from its line, or stands open on a tab with its name.
    Catalogue(StyleCatalogue),
}

impl Own {
    /// Whether it is a field of the project settings copy ([`crate::settings::sheets::ProjectProps`]).
    pub(crate) fn in_copy(self) -> bool {
        !matches!(self, Own::Cover | Own::PageTypes | Own::StripParts | Own::StripSizes | Own::PowerGroups | Own::Wiring | Own::Catalogue(_))
    }

    /// Whether it is a table or a group: its rows stand under its words, from the left edge of the page.
    pub(crate) fn group(self) -> bool {
        matches!(
            self,
            Own::Frames
                | Own::Cover
                | Own::PageTypes
                | Own::TextTable
                | Own::TagLetters
                | Own::LetterWords
                | Own::StripParts
                | Own::StripSizes
                | Own::PowerGroups
                | Own::RevScheme
        )
    }

    /// Whether it opens from its line, which is folded at first.
    pub(crate) fn opens(self) -> bool {
        matches!(self, Own::Catalogue(_))
    }
}

/// The closed parts at the foot of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fold {
    More,
    /// Measures on the picture of a page.
    Sizes,
}

impl Fold {
    pub(crate) const ALL: [Fold; 2] = [Fold::More, Fold::Sizes];

    /// Its heading's stable id.
    pub fn name(self) -> &'static str {
        match self {
            Fold::More => "settings.fold.more",
            Fold::Sizes => "settings.fold.sizes",
        }
    }
}

/// A line of a page. Its words are message ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub section: Section,
    name: &'static str,
    what: &'static str,
    /// The defaults it holds, by their registry keys.
    pub keys: &'static [&'static str],
    pub own: Option<Own>,
    pub fold: Option<Fold>,
    /// The tab it stands on, by the message id of the tab's name, on a page with several subjects ([`tabs`]).
    pub tab: Option<&'static str>,
}

impl Line {
    const fn new(section: Section, name: &'static str, what: &'static str) -> Line {
        Line { section, name, what, keys: &[], own: None, fold: None, tab: None }
    }

    const fn own(self, own: Own) -> Line {
        Line { own: Some(own), ..self }
    }

    const fn keys(self, keys: &'static [&'static str]) -> Line {
        Line { keys, ..self }
    }

    const fn under(self, fold: Fold) -> Line {
        Line { fold: Some(fold), ..self }
    }

    const fn tab(self, tab: &'static str) -> Line {
        Line { tab: Some(tab), ..self }
    }

    /// Whether it has the name of the tab it stands on, which says it already.
    pub(crate) fn named_by_tab(&self) -> bool {
        self.tab == Some(self.name)
    }

    /// Its name, in the language shown.
    pub fn name(&self) -> &'static str {
        crate::text::by_id(self.name)
    }

    /// What it changes, in the language shown.
    pub fn what(&self) -> &'static str {
        crate::text::by_id(self.what)
    }

    /// What tells it from every other line.
    pub(crate) fn id(&self) -> &'static str {
        self.what
    }

    /// Whether it holds the default `key`.
    pub fn holds(&self, key: &str) -> bool {
        self.keys.contains(&key) || (self.own == Some(Own::TagLetters) && key.ends_with(".prefix"))
    }
}

/// The lines of `section`, in the order they stand.
pub fn of(section: Section) -> impl Iterator<Item = &'static Line> {
    LINES.iter().filter(move |l| l.section == section)
}

/// The tabs of the page of `section`, by the message ids of their names, in the order their first lines stand; none on a page
/// that is one list. Every line of a page with tabs names its own.
pub fn tabs(section: Section) -> Vec<&'static str> {
    let mut out = Vec::new();
    for tab in of(section).filter_map(|l| l.tab) {
        if !out.contains(&tab) {
            out.push(tab);
        }
    }
    out
}

/// The line that sets the default `key`; none for one that is set where the thing itself is edited.
pub fn place(key: &str) -> Option<&'static Line> {
    LINES.iter().find(|l| l.holds(key))
}

/// The line that opens the table of page types.
pub(crate) fn page_types() -> Option<&'static Line> {
    LINES.iter().find(|l| l.own == Some(Own::PageTypes))
}

/// The line of a table of styles or types.
pub fn catalogue(word: StyleCatalogue) -> Option<&'static Line> {
    // The frames are pictures of their own.
    let own = if word == StyleCatalogue::Frame { Own::Frames } else { Own::Catalogue(word) };
    LINES.iter().find(|l| l.own == Some(own))
}

/// The tabs of Sheets.
const FRAMES: &str = "frames.frames";
const PAGE_TYPES: &str = "settings.pages.page_types";
const REFERENCES: &str = "commands.ribbon.references";
const CONTACT_TABLES: &str = "settings.sheets.contact_tables";
pub(crate) const COVER: &str = "generated.cover";
/// The tabs of Text and tags.
const TEXTS: &str = "properties.texts";
const LETTERS: &str = "settings.line.tag_letters";
const TAGS: &str = "settings.part.tags";
/// The tabs of Wires and cables.
const WIRES: &str = "shell.wire_set.wires";
const WIRE_NUMBERS: &str = "settings.sheets.wire_numbers";
const WIRE_LABELS: &str = "registry.label.wire_labels";
const CABLES: &str = "devices.renumber_dialog.cables";
const CABLE_TYPES: &str = "generated.cable_types";
const GLAND_TYPES: &str = "styles.gland.plural";
/// The tabs of Terminals and connectors.
const STRIPS: &str = "shell.workspace.strips";
const STRIP_PARTS: &str = "settings.strip_defaults.strip_parts";
const STRIP_PAGES: &str = "settings.line.strip_pages";
const CONNECTORS: &str = "library.browser.connectors";
const CONNECTOR_TYPES: &str = "connectors.saved.plural";
/// The tabs of PLC.
const SLOTS: &str = "plc.list.slots";
const CHANNELS: &str = "plc.list.channels";
const ADDRESSES: &str = "plc.slot_editor.addresses";
const PLC_PARTS: &str = "settings.line.plc_parts";
/// The tabs of Panel and power.
const PANEL_LAYOUT: &str = "page_types.panel_layout";
const POWER: &str = "settings.line.power_and_heat";
const CURRENT: &str = "settings.line.current_and_volt_drop";
const RATING_TABLES: &str = "settings.line.rating_tables";
const HEAT_FIGURES: &str = "settings.line.heat_figures";
/// The tabs of Lists and release.
const REVISIONS: &str = "inspector.page.revisions";
const PARTS_LIST: &str = "reports.list.parts_list";
const PART_TYPES: &str = "settings.line.part_types";
const REPORTS: &str = "shell.reports";
const PRINTING: &str = "settings.line.printing";

/// The defaults of which texts are shown, the user fields after the function.
const TEXT_KEYS: &[&str] = &with_each::<_, { 18 + UserFieldNo::COUNT }>(
    &[
        "text.font",
        "text.tag.show",
        "text.point_label.show",
        "text.description.show",
        "text.manufacturer_part_no.show",
        "text.manufacturer.show",
        "text.device_location.show",
        "text.function.show",
    ],
    &UserFieldNo::SHOW_KEYS,
    &[
        "text.tag.show.strip",
        "text.tag.show.plc",
        "text.continuation_name.show",
        "text.reference.show",
        "text.continuation_caption.show",
        "text.location.show",
        "text.wire_label.show",
        "text.table_header.show",
        "text.channel_number.show",
        "text.cable_length.show",
    ],
);

/// Every line, page by page.
#[rustfmt::skip]
pub const LINES: &[Line] = &[
    // Standard.
    Line::new(Section::Standard, "printed.language", "settings.line.drawing_language.what").keys(&["print.language"]),
    // Sheets.
    Line::new(Section::Sheets, "settings.frames.frame_and_sheet", "settings.frames.what").own(Own::Frames).keys(&["print.frame.style"]).tab(FRAMES),
    Line::new(Section::Sheets, "settings.line.point_grid", "settings.line.point_grid.what").keys(&["symbol.point_grid"]).under(Fold::Sizes).tab(FRAMES),
    Line::new(Section::Sheets, "settings.line.title_block_sizes", "settings.line.title_block_sizes.what").keys(&["page.title_block.top_row", "page.title_block.middle_row", "page.title_block.drawing_column", "page.title_block.project_column", "page.title_block.rev_box", "page.title_block.revision_rows"]).under(Fold::Sizes).tab(FRAMES),
    Line::new(Section::Sheets, "settings.line.page_weights", "settings.line.page_weights.what").keys(&["page.line.fine", "page.line.thin", "page.line.medium", "page.line.thick", "page.line.heavy"]).under(Fold::Sizes).tab(FRAMES),
    Line::new(Section::Sheets, "settings.line.symbol_lines", "settings.line.symbol_lines.what").keys(&["page.line.symbol"]).under(Fold::Sizes).tab(FRAMES),
    Line::new(Section::Sheets, "settings.pages.page_types", "settings.line.page_types.what").own(Own::PageTypes).tab(PAGE_TYPES),
    Line::new(Section::Sheets, "settings.line.reference_reads", "settings.line.reference_reads.what").own(Own::ReferenceStyle).keys(&["print.reference_style"]).tab(REFERENCES),
    Line::new(Section::Sheets, "settings.line.arrow_symbol", "settings.line.arrow_symbol.what").keys(&["continuation.symbol"]).tab(REFERENCES),
    Line::new(Section::Sheets, "settings.line.other_ends", "settings.line.other_ends.what").keys(&["continuation.places.max"]).tab(REFERENCES),
    Line::new(Section::Sheets, "settings.line.reference_spacing", "settings.line.reference_spacing.what").keys(&["continuation.reference.gap", "continuation.caption.run_gap", "continuation.caption.gap", "continuation.caption.tick"]).tab(REFERENCES),
    Line::new(Section::Sheets, "inspector.layout_tab.contact_table", "settings.line.contact_table.what").own(Own::ContactTable).tab(CONTACT_TABLES),
    Line::new(Section::Sheets, "settings.line.contacts_listed", "settings.line.contacts_listed.what").keys(&["print.contact_table_rows"]).tab(CONTACT_TABLES),
    Line::new(Section::Sheets, "settings.line.contact_descriptions", "settings.line.contact_descriptions.what").keys(&["print.contact_table_descriptions"]).tab(CONTACT_TABLES),
    Line::new(Section::Sheets, "settings.defaults.contact_table_gap", "settings.line.contact_table_gap.what").keys(&["print.contact_table_gap"]).tab(CONTACT_TABLES),
    Line::new(Section::Sheets, "settings.line.contact_table_sizes", "settings.line.contact_table_sizes.what").keys(&["print.contact_table_row_height", "print.contact_table_group_gap"]).under(Fold::Sizes).tab(CONTACT_TABLES),
    Line::new(Section::Sheets, "generated.cover", "settings.line.cover.what").own(Own::Cover).keys(&["front.cover.heading", "front.cover.customer_site", "front.cover.logo_side", "front.cover.blocks", "front.cover.notes", "front.cover.wire_colours", "front.cover.symbol_legend", "front.cover.revisions", "front.cover.structure_tags"]).tab(COVER),
    Line::new(Section::Sheets, "settings.line.cover_sizes", "settings.line.cover_sizes.what").keys(&["front.cover.line_height", "front.cover.block_gap", "front.cover.symbol_width", "front.cover.symbol_height", "front.cover.logo_width", "front.cover.block_title", "front.cover.body", "front.cover.column_head", "front.cover.customer"]).under(Fold::Sizes).tab(COVER),
    // Text and tags.
    Line::new(Section::Text, "properties.texts", "settings.line.texts.what").own(Own::TextTable).keys(TEXT_KEYS).tab(TEXTS),
    Line::new(Section::Text, "settings.line.tag_letters", "settings.line.letter_words.what").own(Own::LetterWords).tab(LETTERS),
    Line::new(Section::Text, "defaults.text.tag.form", "settings.line.tag_form.what").keys(&["text.tag.form"]).tab(TAGS),
    Line::new(Section::Text, "settings.line.tag_digits", "settings.line.tag_digits.what").own(Own::Digits).keys(&["tags.padding"]).tab(TAGS),
    Line::new(Section::Text, "settings.sheets.leading_on_tags", "settings.line.tag_dash.what").own(Own::Dash).keys(&["tags.dash"]).tab(TAGS),
    Line::new(Section::Text, "settings.line.tag_case", "settings.line.tag_case.what").own(Own::Case).keys(&["tags.case"]).tab(TAGS),
    Line::new(Section::Text, "settings.line.tag_separator", "settings.line.tag_separator.what").keys(&["tags.sub.separator"]).tab(TAGS),
    Line::new(Section::Text, "settings.line.provisional", "settings.line.provisional.what").own(Own::Provisional).tab(TAGS),
    Line::new(Section::Text, "registry.label.place_of_the_coil_or_contacts", "settings.line.coil_place.what").keys(&["text.place.side"]).under(Fold::More).tab(TEXTS),
    Line::new(Section::Text, "defaults.text.offset", "settings.line.text_offset.what").keys(&["text.offset"]).under(Fold::More).tab(TEXTS),
    Line::new(Section::Text, "settings.project.text_styles", "settings.line.text_styles.what").own(Own::Catalogue(StyleCatalogue::Text)).under(Fold::More).tab(TEXTS),
    Line::new(Section::Text, "settings.line.text_spacing", "settings.line.text_spacing.what").keys(&["text.run.align", "text.run.gap", "text.label.gap", "text.line_pitch", "text.wire_clearance", "text.bold_stroke_weight"]).under(Fold::More).tab(TEXTS),
    Line::new(Section::Text, "settings.line.text_style_of", "settings.line.text_style_of.what").keys(&["text.tag.style", "text.point_label.style", "text.description.style", "text.manufacturer_part_no.style", "text.continuation_name.style", "text.reference.style", "text.continuation_caption.style", "text.wire_label.style", "text.cable_text.style", "text.location.style", "text.title_value.style", "text.title_caption.style", "text.title_main.style", "text.grid.style", "text.table.style", "text.table_header.style", "text.free.style", "text.title_page.style", "text.title_rev.style", "text.title_number.style", "text.table_heading.style", "text.cover.style", "text.channel_text.style", "text.address.style", "text.channel_number.style", "text.terminal_text.style", "text.cable_length.style", "text.panel_tag.style"]).under(Fold::More).tab(TEXTS),
    Line::new(Section::Text, "settings.line.symbol_letters", "settings.line.tag_letters.what").own(Own::TagLetters).under(Fold::More).tab(LETTERS),
    Line::new(Section::Text, "settings.line.page_step", "settings.line.page_step.what").own(Own::PageStep).keys(&["page.number_step"]).under(Fold::More).tab(TAGS),
    Line::new(Section::Text, "defaults.tags.box_shows", "settings.line.box_shows.what").keys(&["tags.box_shows"]).under(Fold::More).tab(TAGS),
    Line::new(Section::Text, "settings.line.box_look", "settings.line.box_look.what").keys(&["location.style"]).under(Fold::More).tab(TAGS),
    Line::new(Section::Text, "settings.line.box_styles", "settings.line.box_styles.what").own(Own::Catalogue(StyleCatalogue::Location)).under(Fold::More).tab(TAGS),
    // Wires and cables.
    Line::new(Section::Wires, "inspector.page.wire_colours", "settings.line.wire_colours.what").own(Own::Colours).keys(&["wiring.colour_style"]).tab(WIRES),
    Line::new(Section::Wires, "registry.label.join_wire_ends", "settings.line.join_ends.what").keys(&["wire.join"]).tab(WIRES),
    Line::new(Section::Wires, "settings.line.tee", "settings.line.tee.what").keys(&["wiring.tee_form"]).tab(WIRES),
    Line::new(Section::Wires, "defaults.wires.set_spacing", "settings.line.set_spacing.what").keys(&["wire.set_spacing"]).tab(WIRES),
    Line::new(Section::Wires, "settings.line.potentials", "settings.line.potentials.what").own(Own::Wiring).tab(WIRES),
    Line::new(Section::Wires, "publish.line_weights", "settings.line.line_weights.what").keys(&["wiring.cable_weight", "wiring.busbar_weight", "wiring.junction_dot"]).under(Fold::More).tab(WIRES),
    Line::new(Section::Wires, "commands.actions.number_wires", "settings.line.number_wires.what").own(Own::NumberBy).tab(WIRE_NUMBERS),
    Line::new(Section::Wires, "settings.line.number_drawn", "settings.line.number_drawn.what").keys(&["wiring.number_auto"]).tab(WIRE_NUMBERS),
    Line::new(Section::Wires, "settings.line.number_cores", "settings.line.number_cores.what").keys(&["wiring.number_cores"]).tab(WIRE_NUMBERS),
    Line::new(Section::Wires, "settings.line.number_order", "settings.line.number_order.what").keys(&["wiring.number_order"]).tab(WIRE_NUMBERS),
    Line::new(Section::Wires, "settings.line.number_digits", "settings.line.number_digits.what").keys(&["wiring.digits"]).tab(WIRE_NUMBERS),
    Line::new(Section::Wires, "settings.line.number_pattern", "settings.line.number_pattern.what").keys(&["wiring.number_pattern"]).under(Fold::More).tab(WIRE_NUMBERS),
    Line::new(Section::Wires, "settings.line.label_rule", "settings.line.label_rule.what").own(Own::LabelRule).keys(&["wiring.label_rule"]).tab(WIRE_LABELS),
    Line::new(Section::Wires, "settings.line.label_shows", "settings.line.label_shows.what").keys(&["wiring.label_potential", "wiring.label_size", "wiring.label_colour", "wiring.label_ends"]).tab(WIRE_LABELS),
    Line::new(Section::Wires, "settings.line.label_stands", "settings.line.label_stands.what").keys(&["wiring.label_form", "wiring.label_box"]).tab(WIRE_LABELS),
    Line::new(Section::Wires, "settings.line.label_shortest", "settings.line.label_shortest.what").own(Own::LabelMin).keys(&["wiring.label_min_length"]).tab(WIRE_LABELS),
    Line::new(Section::Wires, "settings.line.label_row", "settings.line.label_row.what").keys(&["wiring.label_row"]).tab(WIRE_LABELS),
    Line::new(Section::Wires, "settings.line.copy_colour", "settings.line.copy_colour.what").keys(&["wiring.label_copy_colour"]).under(Fold::More).tab(WIRE_LABELS),
    Line::new(Section::Wires, "defaults.wires.cable_line", "settings.line.cable_line.what").keys(&["wiring.cable_line"]).tab(CABLES),
    Line::new(Section::Wires, "settings.line.cable_form", "settings.line.cable_form.what").keys(&["wiring.cable_form"]).tab(CABLES),
    Line::new(Section::Wires, "settings.line.cable_shows", "settings.line.cable_shows.what").keys(&["wiring.cable_length", "wiring.cable_type", "wiring.cable_core_size"]).tab(CABLES),
    Line::new(Section::Wires, "settings.line.drain_name", "settings.line.drain_name.what").keys(&["wiring.cable_drain_label"]).tab(CABLES),
    Line::new(Section::Wires, "settings.line.cable_text_shortest", "settings.line.cable_text_shortest.what").keys(&["wire.cable_text.leg_min"]).under(Fold::More).tab(CABLES),
    Line::new(Section::Wires, "generated.cable_types", "settings.line.cable_types.what").own(Own::Catalogue(StyleCatalogue::Cable)).tab(CABLE_TYPES),
    Line::new(Section::Wires, "styles.gland.plural", "settings.line.gland_types.what").own(Own::Catalogue(StyleCatalogue::Gland)).tab(GLAND_TYPES),
    // Terminals and connectors.
    Line::new(Section::Terminals, "settings.line.strip_rules", "settings.line.strip_rules.what").keys(&["terminal_block.rule.end_stops", "terminal_block.rule.end_plates", "terminal_block.rule.between_potentials", "terminal_block.rule.between_types"]).tab(STRIPS),
    Line::new(Section::Terminals, "settings.line.level_names", "settings.line.level_names.what").keys(&["terminal_block.terminal_block2.levels", "terminal_block.terminal_block2_bridged.levels", "terminal_block.terminal_block3.levels", "terminal_block.terminal_block3_bridged.levels", "terminal_block.terminal_block_lnpe.levels", "terminal_block.terminal_block_sensor.levels", "terminal_block.terminal_block_sensor2.levels", "terminal_block.level.separator"]).tab(STRIPS),
    Line::new(Section::Terminals, "settings.line.strip_sizes", "settings.line.strip_sizes.what").own(Own::StripSizes).tab(STRIPS),
    Line::new(Section::Terminals, "settings.line.terminal_names", "settings.line.terminal_names.what").keys(&["terminal_block.terminal_block.description", "terminal_block.terminal_block_pe.description", "terminal_block.terminal_block2.description", "terminal_block.terminal_block2_bridged.description", "terminal_block.terminal_block3.description", "terminal_block.terminal_block3_bridged.description", "terminal_block.terminal_block_lnpe.description", "terminal_block.terminal_block_sensor.description", "terminal_block.terminal_block_sensor2.description", "terminal_block.terminal_block_disconnect.description", "terminal_block.terminal_block_fuse.description"]).under(Fold::More).tab(STRIPS),
    Line::new(Section::Terminals, "settings.strip_defaults.strip_parts", "settings.line.strip_parts.what").own(Own::StripParts).tab(STRIP_PARTS),
    Line::new(Section::Terminals, "settings.line.plan_drawn", "settings.line.plan_drawn.what").keys(&["terminal_block.plan.style"]).tab(STRIP_PAGES),
    Line::new(Section::Terminals, "settings.line.plan_shows", "settings.line.plan_shows.what").keys(&["strippage.cable_box", "strippage.core_colours", "strippage.end_devices"]).tab(STRIP_PAGES),
    Line::new(Section::Terminals, "settings.line.plan_sizes", "settings.line.plan_sizes.what").keys(&["strippage.pitch", "strippage.body", "strippage.lead", "strippage.band_y", "strippage.tagbox", "strippage.bar", "strippage.margin", "strippage.tag_scale", "strippage.jumper_bar_gap", "strippage.cable_gap", "strippage.cable_box_width", "strippage.cable_box_height", "strippage.target_below", "strippage.target_above", "strippage.end_box_height"]).under(Fold::Sizes).tab(STRIP_PAGES),
    Line::new(Section::Terminals, "settings.line.half_names", "settings.line.half_names.what").keys(&["connector.half.separator", "connector.side.socket", "connector.side.plug"]).tab(CONNECTORS),
    Line::new(Section::Terminals, "connectors.family.pin_descriptions_on_the_drawing", "settings.line.pin_descriptions.what").keys(&["connector.pin.descriptions"]).tab(CONNECTORS),
    Line::new(Section::Terminals, "settings.line.new_connector", "settings.line.new_connector.what").keys(&["connector.builder.halves", "connector.builder.family", "connector.builder.pins", "connector.builder.names", "connector.builder.layout"]).tab(CONNECTORS),
    Line::new(Section::Terminals, "settings.line.connector_names", "settings.line.connector_names.what").keys(&["connector.plain.socket.description", "connector.plain.plug.description", "connector.dsub.socket.description", "connector.dsub.plug.description", "connector.m12.socket.description", "connector.m12.plug.description"]).under(Fold::More).tab(CONNECTORS),
    Line::new(Section::Terminals, "connectors.saved.plural", "settings.line.connector_types.what").own(Own::Catalogue(StyleCatalogue::Connector)).tab(CONNECTOR_TYPES),
    // PLC.
    Line::new(Section::Plc, "settings.line.node_slots", "settings.line.node_slots.what").keys(&["plc.slots", "plc.slot.first"]).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_tag", "settings.line.slot_tag.what").keys(&["plc.slot.tag", "plc.slot.name", "plc.slot.first.show"]).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_caption", "settings.line.slot_caption.what").keys(&["plc.slot.caption", "plc.text.caption.show"]).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_page", "settings.line.slot_page.what").keys(&["plc.page.title"]).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_pins", "settings.line.slot_pins.what").keys(&["plc.pins", "plc.points.inputs", "plc.points.outputs"]).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_frame", "settings.line.slot_frame.what").keys(&["plc.frame.show"]).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_colours", "settings.line.slot_colours.what").keys(&["plc.cpu.colour", "plc.im.colour", "plc.di.colour", "plc.dq.colour", "plc.ai.colour", "plc.ao.colour", "plc.iol.colour", "plc.ps.colour", "plc.pm.colour", "plc.cm.colour", "plc.mod.colour"]).under(Fold::More).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.tile_sizes", "settings.line.tile_sizes.what").keys(&["plc.tile.width", "plc.tile.height", "plc.tile.gap", "plc.tile.row_gap"]).under(Fold::Sizes).tab(SLOTS),
    Line::new(Section::Plc, "settings.line.slot_channels", "settings.line.slot_channels.what").keys(&["plc.di.channels", "plc.dq.channels", "plc.ai.channels", "plc.ao.channels", "plc.iol.channels"]).tab(CHANNELS),
    Line::new(Section::Plc, "settings.line.first_channel", "settings.line.first_channel.what").keys(&["plc.channel.first"]).tab(CHANNELS),
    Line::new(Section::Plc, "settings.line.channel_description", "settings.line.channel_description.what").keys(&["plc.text.channel.rotation"]).tab(CHANNELS),
    Line::new(Section::Plc, "settings.line.spare_channels", "settings.line.spare_channels.what").keys(&["plc.spare.text", "plc.not_used.text", "plc.test.spares"]).tab(CHANNELS),
    Line::new(Section::Plc, "settings.line.plc_stops", "settings.line.plc_stops.what").keys(&["plc.safe.dq", "plc.safe.ao"]).tab(CHANNELS),
    Line::new(Section::Plc, "settings.line.test_sheet_rows", "settings.line.test_sheet_rows.what").keys(&["plc.test_sheet.sign_row", "plc.test_sheet.least_row"]).under(Fold::Sizes).tab(CHANNELS),
    Line::new(Section::Plc, "plc.slot_editor.addresses", "settings.line.addresses.what").keys(&["plc.address.style", "plc.address.start.input", "plc.address.start.output", "plc.address.analog.bytes", "plc.address.iol.bytes"]).tab(ADDRESSES),
    Line::new(Section::Plc, "settings.line.channel_address", "settings.line.channel_address.what").keys(&["plc.text.address.show"]).tab(ADDRESSES),
    Line::new(Section::Plc, "settings.line.plc_parts", "settings.line.plc_parts.what").own(Own::Catalogue(StyleCatalogue::PlcPart)).tab(PLC_PARTS),
    // Panel and power.
    Line::new(Section::Panel, "settings.line.new_enclosure", "settings.line.new_enclosure.what").keys(&["panel.enclosure.size", "panel.plate.margin"]).tab(PANEL_LAYOUT),
    Line::new(Section::Panel, "settings.line.panel_snap", "settings.line.panel_snap.what").keys(&["panel.snap"]).tab(PANEL_LAYOUT),
    Line::new(Section::Panel, "settings.line.no_size", "settings.line.no_size.what").keys(&["panel.placeholder"]).tab(PANEL_LAYOUT),
    Line::new(Section::Panel, "settings.line.trunking_sizes", "settings.line.trunking_sizes.what").keys(&["panel.trunking.sizes"]).tab(PANEL_LAYOUT),
    Line::new(Section::Panel, "settings.line.layout_sizes", "settings.line.layout_sizes.what").keys(&["panel.view_gap", "panel.rail_margin", "panel.hatch_gap"]).under(Fold::Sizes).tab(PANEL_LAYOUT),
    Line::new(Section::Panel, "settings.line.supply_warning", "settings.line.supply_warning.what").keys(&["power.warn_level"]).tab(POWER),
    Line::new(Section::Panel, "settings.line.temperatures", "settings.line.temperatures.what").keys(&["power.ambient", "power.inside_limit"]).tab(POWER),
    Line::new(Section::Panel, "settings.line.loads_start", "settings.line.loads_start.what").keys(&["power.starts"]).tab(POWER),
    Line::new(Section::Panel, "settings.line.load_groups", "settings.line.load_groups.what").own(Own::PowerGroups).tab(POWER),
    Line::new(Section::Panel, "settings.line.rating_line", "settings.line.rating_line.what").keys(&["rating.template.power_supply", "rating.template.protection", "rating.template.switching", "rating.template.sensor", "rating.template.motor", "rating.template.load", "rating.template.indicator", "rating.template.busbar"]).under(Fold::More).tab(POWER),
    Line::new(Section::Panel, "single_line.lines", "single_line.lines.what").keys(&["rating.single_line.power_supply", "rating.single_line.protection", "rating.single_line.switching", "rating.single_line.motor", "rating.single_line.load", "rating.single_line.busbar"]).under(Fold::More).tab(POWER),
    Line::new(Section::Panel, "settings.line.wire_current", "settings.line.wire_current.what").keys(&["rating.wire_basis", "rating.cable_basis", "rating.table"]).tab(CURRENT),
    Line::new(Section::Panel, "settings.line.wire_conditions", "settings.line.wire_conditions.what").keys(&["rating.panel_temperature", "rating.ambient", "rating.bundling", "rating.method"]).tab(CURRENT),
    Line::new(Section::Panel, "wires.rating.volt_drop", "settings.line.volt_drop.what").keys(&["rating.vd_limit", "rating.load_vd_limit", "rating.supply_tolerance"]).tab(CURRENT),
    Line::new(Section::Panel, "settings.line.rating_tables", "settings.line.rating_tables.what").own(Own::Catalogue(StyleCatalogue::RatingTable)).tab(RATING_TABLES),
    Line::new(Section::Panel, "settings.line.heat_figures", "settings.line.heat_figures.what").own(Own::Catalogue(StyleCatalogue::HeatTransfer)).tab(HEAT_FIGURES),
    // Lists and release.
    Line::new(Section::Lists, "settings.line.revision_scheme", "settings.line.revision_scheme.what").own(Own::RevScheme).tab(REVISIONS),
    Line::new(Section::Lists, "settings.line.pending", "settings.line.pending.what").own(Own::Pending).keys(&["revisions.pending"]).tab(REVISIONS),
    Line::new(Section::Lists, "settings.line.revision_columns", "settings.line.revision_columns.what").own(Own::RevisionColumns).keys(&["revisions.columns", "revisions.page.columns"]).tab(REVISIONS),
    Line::new(Section::Lists, "settings.line.revisions_first", "settings.line.revisions_first.what").keys(&["revisions.page.order"]).tab(REVISIONS),
    Line::new(Section::Lists, "settings.line.own_column_width", "settings.line.own_column_width.what").keys(&["revisions.custom_width"]).under(Fold::More).tab(REVISIONS),
    Line::new(Section::Lists, "settings.line.cloud_arcs", "settings.line.cloud_arcs.what").keys(&["revisions.cloud_arc"]).under(Fold::Sizes).tab(REVISIONS),
    Line::new(Section::Lists, "settings.line.bom_lines", "settings.line.bom_lines.what").keys(&["bom.lines"]).tab(PARTS_LIST),
    Line::new(Section::Lists, "settings.line.bom_wires", "settings.line.bom_wires.what").keys(&["bom.cables", "bom.wires"]).tab(PARTS_LIST),
    Line::new(Section::Lists, "settings.line.item_unit", "settings.line.item_unit.what").keys(&["bom.item.unit"]).tab(PARTS_LIST),
    Line::new(Section::Lists, "settings.line.saw_cut", "settings.line.saw_cut.what").keys(&["bom.saw_cut"]).tab(PARTS_LIST),
    Line::new(Section::Lists, "settings.line.part_types", "settings.line.part_types.what").own(Own::Catalogue(StyleCatalogue::PartType)).tab(PART_TYPES),
    Line::new(Section::Lists, "defaults.group.report_tables", "settings.line.report_tables.what").keys(&["page.report.row_height", "page.report.header_height", "page.report.line_weight"]).tab(REPORTS),
    Line::new(Section::Lists, "settings.line.missing_box", "settings.line.missing_box.what").keys(&["print.missing_box_inset"]).tab(REPORTS),
    Line::new(Section::Lists, "settings.line.network_sizes", "settings.line.network_sizes.what").keys(&["page.network.box_width", "page.network.box_height", "page.network.box_gap", "page.network.row_gap"]).under(Fold::Sizes).tab(REPORTS),
    Line::new(Section::Lists, "settings.line.dates", "settings.line.dates.what").keys(&["print.date_format"]).tab(PRINTING),
    Line::new(Section::Lists, "settings.line.print_colour", "settings.line.print_colour.what").keys(&["print.colour"]).tab(PRINTING),
    Line::new(Section::Lists, "settings.line.sheets_per_file", "settings.line.sheets_per_file.what").keys(&["print.sheets_per_file"]).tab(PRINTING),
    Line::new(Section::Lists, "settings.line.watermark_height", "settings.line.watermark_height.what").keys(&["print.draft_height"]).under(Fold::Sizes).tab(PRINTING),
];

//! The report tables: the BOM, the wire and cable lists, the terminal block plan and the core table.

use super::columns::OnScreen as _;
use super::*;
use crate::terminal_strips::checks::gap_pe;
use ecad_model::Word;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::WireTypeColumn;

impl ReportModels {
    /// The BOM as a table (`Location` or `Locations` first), as the window shows it, in the
    /// project's report settings.
    pub fn bom_table(&self, group: Group) -> Table {
        self.bom_table_with(group, self.view.clone(), false)
    }

    /// The BOM as a table in `view`, its columns [`BomColumn::columns`]. `csv`: `Qty` a plain number and a
    /// `Unit`, a `Pack size` and a `Function` column, a `Line` column in the nested layout; otherwise `Qty` reads `5.6 m`,
    /// and `Consumable` and `Cut lengths` are columns only while a row has them.
    pub fn bom_table_with(&self, group: Group, view: BomView, csv: bool) -> Table {
        let nested = view.nested && group == Group::Location;
        self.bom_table_of(self.bom_with(group, nested), false, group, &view, csv)
    }

    /// [`ReportModels::bom_table_with`] with its `Item` column: the number each row has on the BOM page.
    pub fn bom_table_numbered(&self, doc: &Document, group: Group, view: BomView, csv: bool) -> Table {
        let mut rows = self.bom_with(group, view.nested && group == Group::Location);
        self.number(doc, self.has_own_order(), &mut rows);
        self.bom_table_of(rows, true, group, &view, csv)
    }

    fn bom_table_of(&self, rows: Vec<BomRow>, numbered: bool, group: Group, view: &BomView, csv: bool) -> Table {
        let mut columns = BomColumn::columns(group, view, csv);
        columns.retain(|c| numbered || *c != BomColumn::Field(BomField::Item));
        if !csv {
            columns.retain(|c| match c {
                BomColumn::Field(BomField::Consumable) => rows.iter().any(BomRow::consumable),
                BomColumn::Field(BomField::CutLengths) => rows.iter().any(|r| r.stock.is_some()),
                _ => true,
            });
        }
        Table::of_columns(&columns, rows, |c, r| c.cell(self, r, &self.row_who(r), csv)).with_names(&columns, &self.field_names)
    }

    /// The functions of the devices and items BOM row `r` counts, each once: `=FAN, =PUMP`.
    pub(super) fn functions_of(&self, r: &BomRow) -> String {
        let items = r.entries.iter().filter_map(|(owner, _)| match owner {
            Owner::Loose(id) => self.item_functions.get(id).map(String::as_str),
            _ => None,
        });
        let all: BTreeSet<&str> = r.devices.iter().filter_map(|c| self.devices.get(c)?.function.value.as_deref()).chain(items).collect();
        all.into_iter().collect::<Vec<_>>().join(", ")
    }

    /// What the devices, items, enclosures and cables BOM row `r` counts say in the user field `f` names, whichever type
    /// of object has a field of that name: each value once, `Row 1, Row 3`.
    pub(super) fn user_of(&self, r: &BomRow, f: FieldId) -> String {
        use ecad_model::objects::fields::Object;
        let Some(name) = self.field_names.get(&f).map(|n| n.to_lowercase()) else { return String::new() };
        let same = |f: &FieldId| self.field_names.get(f).is_some_and(|n| n.to_lowercase() == name);
        let mut all: BTreeSet<&str> = BTreeSet::new();
        let owners = r.entries.iter().filter_map(|(owner, _)| match owner {
            Owner::Loose(id) => Some((Object::Item, self.item_user.get(id)?)),
            Owner::Enclosure(e) => Some((Object::PanelPart, self.enclosure_user.get(e)?)),
            Owner::Gland(k, _) => Some((Object::Cable, &self.cables.get(k)?.user)),
            Owner::Device(_) | Owner::PanelItem(_) | Owner::Ferrules(_) => None,
        });
        let devices = r.devices.iter().filter_map(|c| self.devices.get(c).map(|d| (d.fields_of, &d.user)));
        let cables = r.cables.iter().filter_map(|k| Some((Object::Cable, &self.cables.get(k)?.user)));
        for (object, values) in owners.chain(devices).chain(cables) {
            all.extend(values.iter().filter(|(n, _)| n.field(object).as_ref().is_some_and(same)).map(|(_, v)| v.as_str()));
        }
        all.into_iter().collect::<Vec<_>>().join(", ")
    }

    /// Who a row's `?` hover names: the first tag, `Line 2 of -K03` for a nested line, or the item.
    pub(super) fn row_who(&self, r: &BomRow) -> String {
        if let (Some(n), Some(c)) = (r.line, r.devices.first()) {
            let tag = self.devices.get(c).map_or("?", |d| if d.tag.is_empty() { UNTAGGED } else { d.tag.as_str() });
            return format!("Line {n} of {tag}");
        }
        match r.tags.first() {
            Some(t) => t.clone(),
            None if r.item => format!("The item {}", r.description.as_deref().unwrap_or("")).trim_end().to_string(),
            None if !r.devices.is_empty() => UNTAGGED.to_string(),
            None => String::new(),
        }
    }

    /// The rating fields some BOM entry has a value for, each with its header, in the order the BOM offers them:
    /// the rating columns worth choosing.
    pub fn ratings_in_use(&self) -> Vec<(&'static str, &'static str)> {
        let used: std::collections::BTreeSet<&str> = self.entries.values().flat_map(|e| e.ratings.iter().map(|(w, _)| *w)).collect();
        crate::reports::bom::rating_column_choices().into_iter().filter(|(w, _)| used.contains(w)).collect()
    }

    /// Every wire by its number, a busbar's runs too, in every [`WireColumn`]: what the lists on screen choose from.
    pub fn wire_table(&self) -> Table {
        self.wire_table_of(&self.wire_columns())
    }

    /// Every column the wires have: a user field's while it has a name.
    pub fn wire_columns(&self) -> Vec<WireColumn> {
        WireColumn::ALL.iter().copied().filter(|c| c.user_field().is_none_or(|f| self.field_names.contains_key(&f))).collect()
    }

    /// [`ReportModels::wire_table`] in `columns` alone.
    pub fn wire_table_of(&self, columns: &[WireColumn]) -> Table {
        Table::of_columns(columns, self.wires(), |c, r| super::columns::wire_cell(c, self, r)).with_names(columns, &self.field_names)
    }

    /// The wire types as a table (`wire_types`, a row per type, size and colour).
    pub fn wire_type_table(&self, rows: &[wire_types::WireTypeRow]) -> Table {
        wire_types::table(rows).with_names(WireTypeColumn::ALL, &self.field_names)
    }

    /// The cable report as a table; `Manufacturer` and `Length` follow when any cable
    /// has them. Cables not drawn are listed; see
    /// [`ReportModels::cable_table_with`].
    pub fn cable_table(&self) -> Table {
        self.cable_table_with(true)
    }

    /// The columns of the cable report, in order: the nine every report has, then `Manufacturer` and `Length`
    /// when any listed cable has them, then `Glands`, `Shield`, `Planned from` and `Planned to`
    /// when any has them, `Drawn` when one is not drawn, and the user fields that have a name and are filled in on any.
    pub fn cable_columns(&self, include_not_drawn: bool) -> Vec<CableColumn> {
        let rows = self.cables_listed(include_not_drawn);
        let named = |c: &CableColumn| c.user_field().is_none_or(|f| self.field_names.contains_key(&f));
        CableColumn::ALL.iter().copied().filter(|c| c.shown(&rows) && named(c)).collect()
    }

    /// The cables the report lists: with or without the cables not drawn yet.
    fn cables_listed(&self, include_not_drawn: bool) -> Vec<&CableRow> {
        let mut rows = self.cables();
        if !include_not_drawn {
            rows.retain(|r| r.drawn);
        }
        rows
    }

    /// The cable report, with or without the cables not drawn yet (the choice made when the report is
    /// generated), in its columns [`ReportModels::cable_columns`].
    pub fn cable_table_with(&self, include_not_drawn: bool) -> Table {
        let columns = self.cable_columns(include_not_drawn);
        Table::of_columns(&columns, self.cables_listed(include_not_drawn), |c, r| c.on_screen(r)).with_names(&columns, &self.field_names)
    }
}

impl ReportModels {
    /// The terminal plan as a table (Reports ▸ Terminals, CSV): every strip, or `strip` only;
    /// one line per position and conductor, with where each line goes.
    pub fn terminal_block_table(&self, strip: Option<DeviceId>) -> (Table, Vec<Option<(PageId, Pt)>>) {
        self.terminal_block_table_with(strip, true)
    }

    /// [`ReportModels::terminal_block_table`], with or without the accessory gap rows (the
    /// Terminals tab's Accessories check box; view only).
    pub fn terminal_block_table_with(&self, strip: Option<DeviceId>, accessories: bool) -> (Table, Vec<Option<(PageId, Pt)>>) {
        let style = self.style;
        let mut t = Table {
            names: Vec::new(),
            units: Vec::new(),
            headers: vec![
                "Strip",
                "Clamp 1 target",
                "Clamp 1 cable",
                "Clamp 1 core",
                "Clamp 1 wire",
                "Terminal",
                "Jumper bars, bridges",
                "Clamp 2 wire",
                "Clamp 2 cable",
                "Clamp 2 core",
                "Clamp 2 target",
                "Place",
            ],
            rows: Vec::new(),
        };
        let mut go = Vec::new();
        let strips: Vec<&crate::terminal_strips::strip_model::StripData> = match strip {
            Some(c) => self.strips.get(c).into_iter().collect(),
            None => self.strips.sorted(),
        };
        for s in strips {
            for item in s.plan(accessories) {
                let (ri, r) = match item {
                    crate::terminal_strips::strip_model::PlanItem::Block(i, r) => (i, r),
                    crate::terminal_strips::strip_model::PlanItem::Gap { gap, acc } => {
                        let pe_before = gap_pe(s, gap);
                        let mut row = vec![Cell::ok(s.tag.clone()), Cell::said(s.gap_words(acc))];
                        row.extend(std::iter::repeat_n(Cell::default(), 3));
                        row.push(Cell::ok(acc.mark()));
                        row.extend(std::iter::repeat_n(Cell::default(), 5));
                        row.push(Cell::opt(&s.acc.gap_part(acc, pe_before).cloned(), || {
                            format!("This accessory has no {}.", FieldId::ManufacturerPartNo.label())
                        }));
                        t.rows.push(row);
                        go.push(None);
                        continue;
                    }
                };
                let marker = if s.acc.markers.contains(&r.label) { " \u{25ad}" } else { "" };
                // A PE mark only on a one-level PE terminal (an L/N/PE level shows `1.PE`).
                let pe_mark = r.pe && !r.ty.multi();
                if r.connection_point.is_none() {
                    let mut row = vec![Cell::ok(s.tag.clone()), Cell::word(r.state())];
                    row.extend(std::iter::repeat_n(Cell::default(), 3));
                    row.push(Cell::ok(if pe_mark { format!("{} PE{marker}", r.shown) } else { format!("{}{marker}", r.shown) }));
                    row.push(Cell::said(s.joins_cell(ri)));
                    row.extend(std::iter::repeat_n(Cell::default(), 5));
                    t.rows.push(row);
                    go.push(None);
                    continue;
                }
                let lines = r.lines();
                let (above, below) = (r.side(1), r.side(2));
                for i in 0..lines {
                    let (c1, c2) = (above.get(i).copied(), below.get(i).copied());
                    let side = |c: Option<&crate::terminal_strips::strip_model::SideCell>,
                                f: fn(&crate::terminal_strips::strip_model::SideCell) -> Option<String>,
                                why: &str| match c {
                        None => Cell::default(),
                        Some(c) => Cell::opt(&f(c), || why.to_string()),
                    };
                    let number = |c: Option<&crate::terminal_strips::strip_model::SideCell>| match c.map(|c| c.number_said()) {
                        None => Cell::default(),
                        Some(Some(said)) => said_cell(said),
                        Some(None) => Cell::unknown("The wire has no number.".into()),
                    };
                    let label = if i == 0 { format!("{}{marker}", r.shown) } else { format!("{}\u{2032}", r.shown) };
                    // A side's cable and core, where the cable lands.
                    let cable = |c: Option<&crate::terminal_strips::strip_model::SideCell>| {
                        let k = c.and_then(|c| c.cable.as_ref());
                        Cell::ok(k.map_or_else(String::new, |(_, t)| t.clone().unwrap_or_else(|| "?".into())))
                    };
                    let core = |c: Option<&crate::terminal_strips::strip_model::SideCell>| match c.filter(|c| c.cable.is_some()) {
                        Some(c) => Cell::opt(&c.core, || "The core has no label.".into()),
                        None => Cell::default(),
                    };
                    t.rows.push(vec![
                        Cell::ok(s.tag.clone()),
                        side(c1, |c| c.target.clone(), "A loose far end."),
                        cable(c1),
                        core(c1),
                        number(c1),
                        Cell::ok(if pe_mark { format!("{label} PE") } else { label }),
                        if i == 0 { Cell::said(s.joins_cell(ri)) } else { Cell::default() },
                        number(c2),
                        cable(c2),
                        core(c2),
                        side(c2, |c| c.target.clone(), "A loose far end."),
                        Cell::ok(if i == 0 { r.place.as_ref().map(|p| p.text(style)).unwrap_or_default() } else { String::new() }),
                    ]);
                    go.push(r.go);
                }
            }
        }
        (t, go)
    }

    /// The terminal plan as the release writes it (the `terminal-block-plan` slot): one line per
    /// position and conductor of every strip in tag order, each clamp with the cable and core that land on it; an
    /// absent value is an empty cell. With `only`, that strip's lines alone.
    pub fn terminal_block_plan_csv(&self, only: Option<DeviceId>) -> Table {
        let style = self.style;
        let mut t = Table {
            names: Vec::new(),
            units: Vec::new(),
            headers: vec![
                "Strip",
                FieldId::DeviceLocation.label(),
                FieldId::StripOffer.label(),
                "Terminal",
                "Terminal type",
                "State",
                "Clamp 1 target",
                "Clamp 1 cable",
                "Clamp 1 core",
                "Clamp 1 wire",
                "Bridges",
                "Clamp 2 wire",
                "Clamp 2 cable",
                "Clamp 2 core",
                "Clamp 2 target",
                "Place",
                "Row",
                "Accessory",
                "Accessory at",
                FieldId::PartMaker.label(),
                FieldId::ManufacturerPartNo.label(),
                "Marker",
                "Jumper bars",
            ],
            rows: Vec::new(),
        };
        let opt = |v: Option<&String>| Cell::ok(v.cloned().unwrap_or_default());
        for s in self.strips.sorted().into_iter().filter(|s| only.is_none_or(|c| s.component == c)) {
            for item in s.plan(true) {
                let (ri, r) = match item {
                    crate::terminal_strips::strip_model::PlanItem::Block(i, r) => (i, r),
                    crate::terminal_strips::strip_model::PlanItem::Gap { gap, acc } => {
                        let mut row =
                            vec![Cell::ok(s.tag.clone()), opt(s.location.as_ref()), Cell::ok(s.offer.map(|o| o.text()).unwrap_or_default())];
                        row.extend([Cell::default(), Cell::default(), Cell::word("accessory")]);
                        row.extend(std::iter::repeat_n(Cell::default(), 10));
                        row.extend([Cell::word("accessory"), Cell::said(acc.words()), Cell::ok(gap)]);
                        let pe = gap_pe(s, gap);
                        row.push(opt(s.acc.gap_maker(acc, pe)));
                        row.push(Cell::ok(s.acc.gap_part(acc, pe).cloned().unwrap_or_else(|| "?".into())));
                        row.extend([Cell::default(), Cell::default()]);
                        t.rows.push(row);
                        continue;
                    }
                };
                let marker = if s.acc.markers.contains(&r.label) { "yes" } else { "" };
                // Where the terminal breaks the net, the clamp each bar is on.
                let jumper_bars: Vec<String> = s
                    .acc
                    .jumper_bars
                    .iter()
                    .filter(|l| l.joins(ri))
                    .map(|l| match l.clamps_at(ri).map(|c| c.to_string()).collect::<Vec<_>>().join("+") {
                        clamps if r.breaks() => format!("{} (clamp {clamps})", l.text),
                        _ => l.text.clone(),
                    })
                    .collect();
                let bridges: Vec<String> =
                    r.bridge_clamps().map(|(g, clamps)| clamps.map_or(g.to_string(), |c| format!("{g} (clamp {c})"))).collect();
                // What it is bought as: its own part, else its type's.
                let part = r.part.as_deref().or_else(|| s.types.iter().find(|t| std::ptr::eq(t.ty, r.ty)).map(|t| &t.line));
                let (manufacturer, manufacturer_part_no) = part.map(|p| (p.manufacturer(), p.manufacturer_part_no())).unwrap_or_default();
                let (manufacturer, manufacturer_part_no) = (manufacturer.unwrap_or_default(), manufacturer_part_no.unwrap_or_default());
                let lines = r.lines();
                let (above, below) = (r.side(1), r.side(2));
                for i in 0..lines {
                    let (c1, c2) = (above.get(i).copied(), below.get(i).copied());
                    // A wire with no number is an empty cell here.
                    let number = |c: Option<&crate::terminal_strips::strip_model::SideCell>| {
                        c.and_then(|c| c.number_said()).map_or_else(Cell::default, said_cell)
                    };
                    let label = if i == 0 { r.shown.clone() } else { format!("{}\u{2032}", r.shown) };
                    let cable = |c: Option<&crate::terminal_strips::strip_model::SideCell>| {
                        Cell::ok(c.and_then(|c| c.cable.as_ref()).map(|(_, t)| t.clone().unwrap_or_else(|| "?".into())).unwrap_or_default())
                    };
                    t.rows.push(vec![
                        Cell::ok(s.tag.clone()),
                        opt(s.location.as_ref()),
                        Cell::ok(s.offer.map(|o| o.text()).unwrap_or_default()),
                        Cell::ok(label),
                        r.ty.type_cell(),
                        Cell::word(r.state()),
                        opt(c1.and_then(|c| c.target.as_ref())),
                        cable(c1),
                        opt(c1.and_then(|c| c.core.as_ref())),
                        number(c1),
                        Cell::ok(if i == 0 { bridges.join("; ") } else { String::new() }),
                        number(c2),
                        cable(c2),
                        opt(c2.and_then(|c| c.core.as_ref())),
                        opt(c2.and_then(|c| c.target.as_ref())),
                        Cell::ok(if i == 0 { r.place.as_ref().map(|p| p.text(style)).unwrap_or_default() } else { String::new() }),
                        Cell::word("terminal"),
                        Cell::default(),
                        Cell::default(),
                        Cell::ok(manufacturer.to_string()),
                        Cell::ok(manufacturer_part_no.to_string()),
                        Cell::word(marker),
                        Cell::ok(jumper_bars.join("; ")),
                    ]);
                }
            }
        }
        t
    }

    /// The cable schedule as the release writes it (the `cable-schedule` slot): every cable in
    /// tag order with its cores, an
    /// over core after the offered ones; an absent value is an empty cell.
    pub fn cable_schedule_csv(&self) -> Table {
        let mut t = Table {
            names: Vec::new(),
            units: Vec::new(),
            headers: vec![
                "Cable",
                FieldId::CableType.label(),
                FieldId::TypeCores.label(),
                "Core",
                FieldId::WireSize.label(),
                "State",
                FieldId::WireNumber.label(),
                "From",
                "To",
            ],
            rows: Vec::new(),
        };
        for r in self.cables() {
            let head = [
                Cell::ok(r.tag.clone().unwrap_or_default()),
                Cell::ok(r.kind.clone().unwrap_or_default()),
                Cell::ok(r.count.offer_text.clone().unwrap_or_default()),
            ];
            for row in self.core_table(r.cable).rows {
                let mut line = head.to_vec();
                // core_table: Core, Wire number, From, To, State; a spare core has no From.
                let get = |i: usize| row.get(i).map(|c| Cell { flag: None, ..c.clone() }).unwrap_or_default();
                let state = get(4);
                let from = if state.text == "spare" { Cell::default() } else { get(2) };
                let size = r.core_sizes.get(&get(0).text.trim().to_ascii_uppercase()).cloned();
                line.extend([get(0), Cell::ok(size.unwrap_or_default()), state, get(1), from, get(3)]);
                t.rows.push(line);
            }
        }
        t
    }

    /// The From and To of core `i` of cable row `r` (a core chain runs from its
    /// first member's outer end to its last member's), in reference style `style`: the other way round when
    /// the core's wire runs From-last ([`crate::cables::Ends::reversed`]).
    pub fn chain_ends(&self, r: &CableRow, i: usize, style: ecad_model::ReferenceStyle) -> (Option<String>, Option<String>) {
        let (from, to) = self.wire_ends(r, i, style);
        // `wire_ends` is in list order; the cable's From is the wire's end A unless it runs From-last.
        let swapped = r.members.get(i).and_then(|w| self.wires.get(w)).is_some_and(|w| w.ends_swapped);
        if r.reversed.get(i).copied().unwrap_or(false) != swapped { (to, from) } else { (from, to) }
    }

    /// The ends of core `i` of cable row `r` in the list's order, the end that sorts first first ([`ReportModels::chain_ends`] puts them From, To).
    fn wire_ends(&self, r: &CableRow, i: usize, style: ecad_model::ReferenceStyle) -> (Option<String>, Option<String>) {
        let w = r.members.get(i).and_then(|w| self.wires.get(w));
        let tail = r.tails.get(i).filter(|t| Some(**t) != r.members.get(i).copied()).and_then(|t| self.wires.get(t));
        match (w, tail) {
            (Some(h), Some(t)) => {
                let outer = |x: &WireRow, first: bool| match (x.from.continuation, x.to.continuation) {
                    (true, false) => x.to.text(style),
                    (false, true) => x.from.text(style),
                    _ if first => x.from.text(style),
                    _ => x.to.text(style),
                };
                (outer(h, true), outer(t, false))
            }
            _ => (w.and_then(|w| w.from.text(style)), w.and_then(|w| w.to.text(style))),
        }
    }

    /// One cable's core list: core, wire number, from, to, state; spare cores
    /// show `spare` in From.
    pub fn core_table(&self, k: CableId) -> Table {
        self.core_rows(k).0
    }

    /// The wire of each row of [`ReportModels::core_rows`]; `None` for a core with none.
    pub fn core_wires(&self, k: CableId) -> Vec<Option<ecad_model::WireId>> {
        let Some(r) = self.cables.get(&k) else { return Vec::new() };
        r.core_list().into_iter().map(|(member, ..)| member.and_then(|i| r.members.get(i)).copied()).collect()
    }

    /// [`ReportModels::core_table`] with each row's [`CoreState`](crate::cables::cores::CoreState),
    /// in row order.
    pub fn core_rows(&self, k: CableId) -> (Table, Vec<crate::cables::cores::CoreState>) {
        let mut t = Table { names: Vec::new(), units: Vec::new(), headers: CoreColumn::headers(), rows: Vec::new() };
        let mut states = Vec::new();
        let Some(r) = self.cables.get(&k) else { return (t, states) };
        let style = self.style;
        for (member, label, state) in r.core_list() {
            t.rows.push(match member {
                Some(i) => {
                    let w = r.members.get(i).and_then(|w| self.wires.get(w));
                    let (from, to) = self.chain_ends(r, i, style);
                    vec![
                        Cell::opt(&label, || "The core has no label.".into()),
                        Cell::ok(w.and_then(|w| w.wire_number.clone()).unwrap_or_default()),
                        Cell::ok(from.unwrap_or_default()),
                        Cell::ok(to.unwrap_or_default()),
                        Cell::word(state.word()),
                    ]
                }
                None => {
                    vec![Cell::ok(label.unwrap_or_default()), Cell::default(), Cell::word(state.word()), Cell::default(), Cell::word(state.word())]
                }
            });
            states.push(state);
        }
        (t, states)
    }
}

/// `said` as a cell: a name as it is, words for the reader's language.
fn said_cell(said: Sentence) -> Cell {
    if said.is_subject() { Cell::ok(said.english()) } else { Cell::said(said) }
}

//! The checks the kept models answer: boxes, strips, the BOM and their counts.

use super::*;
use crate::checks::choice::{IgnoredRow, tally};
use crate::checks::{About, Fill, Sentence};
use crate::language::{Language, Prints};
use crate::terminal_strips::checks::accessory_checks;

/// A row per box of `page` drawn inside a box whose location is in another branch of the project's locations: neither
/// above nor under its own. Locations with none above or under them are a list, not branches: boxes of two of those say
/// nothing, as a panel's box round a field device's does.
fn other_branch(doc: &Document, page: PageId, boxes: &[locations::LocBox]) -> Vec<Check> {
    use crate::locations::designations::{Aspect, Tree, about_key, raw};
    let placed: Vec<(&locations::LocBox, u128)> = boxes.iter().filter_map(|b| Some((b, raw(b.location_key.as_deref()?)?))).collect();
    if placed.len() < 2 {
        return Vec::new();
    }
    let tree = Tree::of(doc.project(), Language::of(doc), Aspect::Location);
    let in_branch = |l: u128| tree.above(l).len() > 1 || tree.children(Some(l)).next().is_some();
    let around = |b: &locations::LocBox| {
        let holds = |o: &locations::LocBox| o.aid != b.aid && o.area > b.area && b.vertices.iter().all(|p| locations::contains(&o.vertices, *p));
        placed.iter().filter(|(o, _)| holds(o)).min_by(|x, y| x.0.area.total_cmp(&y.0.area).then(x.0.aid.cmp(&y.0.aid)))
    };
    let mut out = Vec::new();
    for (b, l) in &placed {
        let Some((o, m)) = around(b) else { continue };
        let (Some(inner), Some(outer)) = (b.location.as_deref(), o.location.as_deref()) else { continue };
        if tree.is_under(*l, *m) || tree.is_under(*m, *l) || !(in_branch(*l) || in_branch(*m)) {
            continue;
        }
        let named = |b: &locations::LocBox| b.location_key.as_deref().and_then(|k| about_key(Aspect::Location, k));
        out.push(Check {
            kind: Kind::BoxOtherBranch,
            page: Some(page),
            at: b.vertices.first().copied(),
            object: Object::Aid(b.aid),
            said: Sentence::new("{inner} is drawn inside {outer}, which is not above it")
                .with("inner", Fill::names(named(b), inner))
                .with("outer", Fill::names(named(o), outer)),
            fix: Some(Fix::ShowDesignations),
        });
    }
    out
}

impl ReportModels {
    pub(super) fn set_box_checks(&mut self, doc: &Document, page: PageId) {
        if !doc.pages().contains_key(&page) {
            self.box_checks.remove(&page);
            return;
        }
        let boxes = locations::boxes_on(doc, page);
        let mut out = Vec::new();
        for b in &boxes {
            if locations::crosses_itself(&b.vertices) {
                out.push(Check {
                    kind: Kind::BoxCrosses,
                    page: Some(page),
                    at: b.vertices.first().copied(),
                    object: Object::Aid(b.aid),
                    said: Sentence::subject(Fill::own(b.location.clone().unwrap_or_else(|| "+?".into()))),
                    fix: None,
                });
            }
        }
        for (i, a) in boxes.iter().enumerate() {
            for b in boxes.iter().skip(i + 1) {
                if let Some(at) = crossing(&a.vertices, &b.vertices) {
                    out.push(Check {
                        kind: Kind::BoxesOverlap,
                        page: Some(page),
                        at: Some(at),
                        object: Object::Aid(a.aid),
                        said: Sentence::new("{a} and {b}")
                            .with("a", Fill::own(a.location.as_deref().unwrap_or("+?")))
                            .with("b", Fill::name(About::Aid(b.aid), b.location.as_deref().unwrap_or("+?"))),
                        fix: None,
                    });
                }
            }
        }
        out.extend(other_branch(doc, page, &boxes));
        let old = self.box_checks.get(&page);
        if old.map_or(out.is_empty(), |o| *o == out) {
            return;
        }
        let tally = |v: &[Check]| {
            let w = v.iter().filter(|c| c.severity() == crate::checks::Severity::Warning).count();
            [w, v.len() - w]
        };
        let before = old.map_or([0, 0], |o| tally(o));
        let now = tally(&out);
        for i in 0..2 {
            if let (Some(n), Some(b), Some(a)) = (self.box_counts.get_mut(i), before.get(i), now.get(i)) {
                *n = n.saturating_sub(*b) + a;
            }
        }
        self.checks_changed += 1;
        if out.is_empty() {
            self.box_checks.remove(&page);
        } else {
            self.box_checks.insert(page, out);
        }
    }

    /// The open rows: none of a check that is off, none that is ignored.
    pub fn checks(&self) -> Vec<Check> {
        let mut rows = self.every_check();
        if !self.choice.is_all_open() {
            rows.retain(|c| self.choice.is_open(c));
        }
        rows
    }

    /// The ignored rows, with their reasons.
    pub fn ignored_checks(&self) -> Vec<IgnoredRow> {
        if self.choice.is_all_open() { Vec::new() } else { self.every_check().iter().filter_map(|c| self.choice.as_ignored(c)).collect() }
    }

    /// Take the project's choice again. `before` is the row key the counts were last worked out at.
    pub(super) fn set_choice(&mut self, doc: &Document, before: u64) {
        let changed = self.choice.changed(doc);
        if changed.is_none() && self.checks_changed == before {
            return;
        }
        if let Some(choice) = changed {
            self.choice = choice;
            self.checks_changed += 1;
        }
        self.open_counts = (!self.choice.is_all_open()).then(|| tally(self.checks().iter()));
    }

    /// Every row, whatever the project chose.
    fn every_check(&self) -> Vec<Check> {
        let mut out: Vec<Check> = self.box_checks.values().flatten().cloned().collect();
        out.extend(self.continuation.iter().cloned());
        out.extend(self.bom_checks());
        out.extend(self.order_checks.iter().cloned());
        out.extend(self.required_checks());
        out.extend(self.no_length_checks());
        out.extend(self.strip_checks());
        out.extend(self.plc.checks());
        out
    }

    /// The Checks rows, from the kept strip and cable rows.
    fn strip_checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        for s in self.strips.strips.values() {
            // A strip of one terminal: often each terminal given its own tag (-X1, -X2 …) where one strip was meant.
            if s.drawn + s.drawn_pe == 1 {
                let go = s.highest().and_then(|r| r.go);
                out.push(Check {
                    kind: Kind::StripOnePosition,
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::Device(s.component),
                    said: Sentence::new("{strip} has one terminal; a terminal placed with the same tag is the strip's next position")
                        .with("strip", Fill::own(s.tag.clone())),
                    fix: None,
                });
            }
            // Per type; with no type codes, the row for the whole strip.
            for (tc, offered) in s.over_offer() {
                let together = s.offer.is_some_and(|o| o.counts_together(s.types.iter().map(|t| t.ty)));
                let hi = if together { s.highest() } else { s.highest_of(tc.ty) };
                let said = if together {
                    Sentence::new("{strip}: {n} terminals drawn, strip offers {offered}").with("n", s.drawn)
                } else {
                    Sentence::new("{strip}: {n} {type} terminals drawn, strip offers {offered}").with("n", tc.drawn).with("type", tc.ty.word)
                }
                .with("strip", Fill::own(s.tag.clone()))
                .with("offered", offered);
                out.push(Check {
                    kind: Kind::TooManyTerminalBlocks,
                    page: hi.and_then(|r| r.go).map(|(p, _)| p),
                    at: hi.and_then(|r| r.go).map(|(_, a)| a),
                    object: hi.and_then(|r| r.connection_point).map_or(Object::Device(s.component), Object::ConnectionPoint),
                    said,
                    fix: Some(Fix::OfferDrawn(s.component)),
                });
            }
            for (label, t) in &s.twice {
                let row = s.row_of(*t);
                let go = row.and_then(|r| r.go);
                // A level of a multi-level position drawn twice goes to the next free one.
                let multi = row.is_some_and(|r| r.ty.multi() || r.ty.breaks);
                out.push(Check {
                    kind: if multi { Kind::LevelTwice } else { Kind::TerminalBlockTwice },
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::ConnectionPoint(*t),
                    said: Sentence::new("{position} is drawn twice").with("position", Fill::own(format!("{}:{label}", s.tag))),
                    fix: Some(if multi { Fix::MoveToNextFree(*t) } else { Fix::RenumberStrip(s.component) }),
                });
            }
            for (label, t) in &s.one_clamp {
                let go = s.row_of(*t).and_then(|r| r.go);
                out.push(Check {
                    kind: Kind::LevelOneClamp,
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::ConnectionPoint(*t),
                    said: Sentence::new("{position} is drawn with one clamp; draw it with a symbol that has two")
                        .with("position", Fill::own(format!("{}:{label}", s.tag))),
                    fix: None,
                });
            }
            for (pos, t) in &s.mixed {
                let row = s.row_of(*t);
                let go = row.and_then(|r| r.go);
                let first = s.rows.iter().find(|r| r.label == *pos).map_or("?", |r| r.ty.word);
                let other = s.other_type_word(*t);
                out.push(Check {
                    kind: Kind::PositionMixed,
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::ConnectionPoint(*t),
                    said: Sentence::new("{position} mixes {first} and {other} symbols")
                        .with("position", Fill::own(format!("{}:{pos}", s.tag)))
                        .with("first", first)
                        .with("other", other),
                    fix: Some(Fix::MoveToNewPosition(*t)),
                });
            }
            for (n, items) in &s.level_missing {
                let go = s.rows.iter().find(|r| r.go.is_some()).and_then(|r| r.go);
                let first = items.first().cloned().unwrap_or_default();
                let pos = ecad_model::connectivity::jumper_bars::split_level(&first).map(|(p, _)| p.to_string()).unwrap_or_default();
                let levels = s.rows.iter().filter(|r| r.label == pos).count();
                out.push(Check {
                    kind: Kind::LevelMissing,
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::Device(s.component),
                    said: if levels == 1 {
                        Sentence::new("{strip}: jumper bar {n} names {items}, but {strip}:{pos} has 1 level")
                    } else {
                        Sentence::new("{strip}: jumper bar {n} names {items}, but {strip}:{pos} has {levels} levels").with("levels", levels)
                    }
                    .with("strip", Fill::own(s.tag.clone()))
                    .with("n", *n)
                    .with("items", items.join(", "))
                    .with("pos", pos),
                    fix: Some(Fix::LevelMissing(s.component, u16::try_from(*n).unwrap_or(u16::MAX))),
                });
            }
            if s.unknown_types > 0 {
                let go = s.rows.iter().find(|r| r.go.is_some()).and_then(|r| r.go);
                let n = s.unknown_types;
                out.push(Check {
                    kind: Kind::TerminalTypeUnknown,
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::Device(s.component),
                    said: if n == 1 {
                        Sentence::new("{strip}: 1 offer or part entry names a terminal type no library has; write the offer again with `strip`")
                    } else {
                        Sentence::new("{strip}: {n} offer or part entries name a terminal type no library has; write the offer again with `strip`")
                            .with("n", n)
                    }
                    .with("strip", Fill::own(s.tag.clone())),
                    fix: None,
                });
            }
            out.extend(accessory_checks(s));
        }
        // Fuse terminals that are devices of their own, and fuse positions with no
        // rating: one Info row each.
        let fuses = self.strips.fuse_devices.len();
        if fuses > 0 {
            let said = if fuses == 1 {
                Sentence::new("1 fuse terminal is a device of its own")
            } else {
                Sentence::new("{n} fuse terminals are devices of their own").with("n", fuses)
            };
            out.push(Check { kind: Kind::FuseDevice, page: None, at: None, object: Object::None, said, fix: Some(Fix::FuseDevices) });
        }
        if self.stale_starters > 0 {
            let said = if self.stale_starters == 1 {
                Sentence::new("1 built-in symbol is older than the library's")
            } else {
                Sentence::new("{n} built-in symbols are older than the library's").with("n", self.stale_starters)
            };
            out.push(Check { kind: Kind::StarterOutOfDate, page: None, at: None, object: Object::None, said, fix: Some(Fix::UpdateStarters) });
        }
        let unrated: usize = self.strips.strips.values().map(|s| s.no_rating).sum();
        if unrated > 0 {
            let said = if unrated == 1 {
                Sentence::new("1 fuse position has no rating")
            } else {
                Sentence::new("{n} fuse positions have no rating").with("n", unrated)
            };
            out.push(Check { kind: Kind::NoFuseRating, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        for r in self.cables.values() {
            let tag = r.tag.clone().unwrap_or_else(|| "?".into());
            let Some(offer) = &r.count.offer else {
                // No core count: a required-blank row (`cable.cores`, counted in `cable_checks`; a cable not drawn is
                // `cable-not-drawn`'s).
                for i in &r.count.twice {
                    out.push(self.core_twice(r, &tag, *i));
                }
                continue;
            };
            if let Some(first) = r.count.over.first().and_then(|i| r.members.get(*i)) {
                let go = self.wire(*first).and_then(|w| w.go);
                let named = match (&r.kind, &r.count.offer_text) {
                    (Some(k), _) => k.clone(),
                    (None, Some(t)) => t.clone(),
                    (None, None) => String::new(),
                };
                out.push(Check {
                    kind: Kind::TooManyCores,
                    page: go.map(|(p, _)| p),
                    at: go.map(|(_, a)| a),
                    object: Object::Wire(*first),
                    said: Sentence::new("{tag}: {used} cores used, cable offers {offered} ({named})")
                        .with("tag", Fill::own(tag.clone()))
                        .with("used", r.members.len())
                        .with("offered", offer.len())
                        .with("named", named),
                    fix: Some(Fix::SetCores(r.cable)),
                });
            }
            for i in &r.count.twice {
                out.push(self.core_twice(r, &tag, *i));
            }
        }
        out
    }

    pub(super) fn core_twice(&self, r: &CableRow, tag: &str, i: usize) -> Check {
        let w = r.members.get(i).copied();
        let go = w.and_then(|w| self.wire(w)).and_then(|x| x.go);
        let label = w.and_then(|w| self.wire(w)).map(|x| x.cable.clone()).unwrap_or_default();
        let core = label.rsplit(" core ").next().unwrap_or("?").to_string();
        Check {
            kind: Kind::CoreTwice,
            page: go.map(|(p, _)| p),
            at: go.map(|(_, a)| a),
            object: w.map_or(Object::None, Object::Wire),
            said: Sentence::new("{tag}: core {core} is used by two wires")
                .with("tag", Fill::own(tag.to_string()))
                .with("core", core)
                .also(Fill::name(About::Cable(r.cable), "")),
            fix: w.map(Fix::NextFreeCore),
        }
    }

    /// The BOM rows of the Checks list, from the kept counts and sets.
    fn bom_checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let gaps = self.fuse_gap_count();
        if gaps > 0 {
            let said = if gaps == 1 { Sentence::new("1 fuse has no insert") } else { Sentence::new("{n} fuses have no insert").with("n", gaps) };
            out.push(Check { kind: Kind::FuseNoInsert, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        for pk in &self.article_conflicts {
            let Some(set) = self.articles.get(pk) else { continue };
            let Some(first) = self.by_part.get(pk).and_then(|s| s.iter().next()).and_then(|(_, _, c, n)| self.entries.get(&(*c, *n))) else {
                continue;
            };
            let mut values: Vec<(&String, &usize)> = set.iter().collect();
            values.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let words: Vec<String> = values.iter().map(|(a, n)| format!("{a} ({n})")).collect();
            let pn = first.part_number.clone().unwrap_or_default();

            out.push(Check {
                kind: Kind::ArticleConflict,
                page: None,
                at: None,
                object: first.owner.device().map_or(Object::None, Object::Device),
                said: if values.len() == 2 {
                    Sentence::new("{pn} has two supplier part numbers: {articles}")
                } else {
                    Sentence::new("{pn} has {n} supplier part numbers: {articles}").with("n", values.len())
                }
                .with("pn", pn)
                .with("articles", words.join(", ")),
                fix: Some(Fix::UseArticle(first.owner, first.line)),
            });
        }
        for (c, n) in &self.for_missing {
            let Some(e) = self.entries.get(&(Owner::Device(*c), *n)) else { continue };
            let main = self.devices.get(c).and_then(|d| d.goto);
            let strip = self.strips.get(*c).is_some();
            let said = match (strip, e.missing.len() == 1) {
                (true, true) => Sentence::new("{tag} line {n} names position {names}, which {tag} does not have"),
                (true, false) => Sentence::new("{tag} line {n} names positions {names}, which {tag} does not have"),
                (false, true) => Sentence::new("{tag} line {n} names fuse {names}, which {tag} does not have"),
                (false, false) => Sentence::new("{tag} line {n} names fuses {names}, which {tag} does not have"),
            }
            .with("tag", Fill::own(e.device_words()))
            .with("n", *n)
            .with("names", e.missing.join(", "));
            out.push(Check {
                kind: Kind::PartForMissing,
                page: main.map(|(_, p, _)| p),
                at: main.and_then(|(_, _, a)| a),
                object: Object::Device(*c),
                said,
                fix: Some(Fix::DropMissingFor(*c, *n)),
            });
        }
        for ((c, line), t) in &self.part_twice {
            let Some(e) = self.entries.get(&(Owner::Device(*c), *line)) else { continue };
            let main = self.devices.get(c).and_then(|d| d.goto);
            out.push(Check {
                kind: Kind::PartTwice,
                page: main.map(|(_, p, _)| p),
                at: main.and_then(|(_, _, a)| a),
                object: Object::Device(*c),
                said: t.said(&e.device_words(), e.part_number.as_deref().unwrap_or_default()),
                fix: t.kept.is_ok().then_some(Fix::PartTwice(*c, *line, t.sum)),
            });
        }
        for c in &self.whole_and_halves {
            let Some(whole) = self.entry(Owner::Device(*c), 0) else { continue };
            let part = |number: &Option<String>, maker: &Option<String>| number.clone().or_else(|| maker.clone());
            let halves: Vec<String> = self.connectors.get(c).into_iter().flatten().filter_map(|r| part(&r.part_number, &r.maker)).collect();
            let main = self.devices.get(c).and_then(|d| d.goto);
            out.push(Check {
                kind: Kind::ConnectorPartTwice,
                page: main.map(|(_, p, _)| p),
                at: main.and_then(|(_, _, a)| a),
                object: Object::Device(*c),
                said: Sentence::new("{tag} has a part for the whole connector ({whole}) and for its halves ({halves}): it may be bought twice")
                    .with("tag", Fill::own(whole.device_words()))
                    .with(
                        "whole",
                        part(&whole.part_number, &whole.maker)
                            .or_else(|| whole.supplier.clone())
                            .or_else(|| whole.article_number.clone())
                            .unwrap_or_default(),
                    )
                    .with("halves", halves.join(", ")),
                fix: None,
            });
        }
        for ((o, line), page) in &self.cut_too_long {
            let Some((e, stock)) = self.entries.get(&(*o, *line)).and_then(|e| Some((e, e.stock?))) else { continue };
            let goto = o.device().and_then(|c| self.devices.get(&c)).and_then(|d| d.goto);
            let what = e.description.clone().or_else(|| e.part_number.clone()).unwrap_or_else(|| "?".into());
            // A device's part is named with its tag, anything else with where it goes.
            let of = if e.is_item() { e.location.clone() } else { Some(e.device_words()) };
            let said = match of {
                Some(of) => Sentence::new("{what} on {of}: a cut of {cut} m is longer than its stock length, {stock} m").with("of", Fill::own(of)),
                None => Sentence::new("{what}: a cut of {cut} m is longer than its stock length, {stock} m"),
            };
            out.push(Check {
                kind: Kind::CutTooLong,
                page: goto.map(|(_, p, _)| p).or(*page),
                at: goto.and_then(|(_, _, a)| a),
                object: match o {
                    Owner::Device(c) => Object::Device(*c),
                    Owner::PanelItem(i) => Object::PanelItem(*i),
                    Owner::Enclosure(e) => Object::Enclosure(*e),
                    Owner::Gland(k, _) => Object::Cable(*k),
                    Owner::Loose(_) => Object::None,
                },
                said: said.with("what", Fill::own(what)).with("cut", e.qty.to_string()).with("stock", stock.to_string()),
                fix: None,
            });
        }
        // Devices with nothing bought: the BOM leaves them out, so they show here.
        for c in &self.no_part {
            let d = self.devices.get(c);
            let main = d.and_then(|d| d.goto);
            out.push(Check {
                kind: Kind::NoPart,
                page: main.map(|(_, p, _)| p),
                at: main.and_then(|(_, _, a)| a),
                object: Object::Device(*c),
                said: Sentence::subject(Fill::own(d.map_or_else(|| "?".to_string(), |d| d.tag.clone()))),
                fix: Some(Fix::ChoosePart(Owner::Device(*c))),
            });
        }
        // Enclosures, rails, trunking runs and busbars with nothing bought, likewise.
        for (o, n) in &self.panel_no_part {
            let object = match o {
                Owner::Enclosure(e) => Object::Enclosure(*e),
                Owner::PanelItem(i) => Object::PanelItem(*i),
                Owner::Device(c) => Object::Device(*c),
                Owner::Gland(k, _) => Object::Cable(*k),
                Owner::Loose(_) => Object::None,
            };
            out.push(Check { kind: Kind::NoPart, page: n.page, at: None, object, said: n.said.clone(), fix: Some(Fix::ChoosePart(*o)) });
        }
        // Glands whose type has no part, likewise: the part is given to the gland type.
        for ((k, side), gland) in &self.gland_no_part {
            let go = self.cables.get(k).and_then(|r| r.go);
            out.push(Check {
                kind: Kind::NoPart,
                page: go.map(|(p, _)| p),
                at: go.map(|(_, a)| a),
                object: Object::Cable(*k),
                said: Sentence::new("{name}'s gland {gland}, {end}")
                    .with("name", Fill::own(self.cables.get(k).and_then(|r| r.tag.clone()).unwrap_or_else(|| "?".into())))
                    .with("gland", gland.clone())
                    .with("end", Fill::Word(side.words())),
                fix: Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Gland)),
            });
        }
        out
    }

    /// Uncovered fuses, counted only once the project lists any fuse insert.
    pub(super) fn fuse_gap_count(&self) -> usize {
        if self.inserts.is_empty() { 0 } else { self.fuse_gaps.values().sum() }
    }

    /// The `cable-no-length` rows: the cables with no length, while the project requires one (the kept blank count).
    fn no_length_rows(&self) -> usize {
        use ecad_model::objects::fields::FieldId;
        if self.blanks.requires(FieldId::CableLength) { self.blanks.count(FieldId::CableLength) } else { 0 }
    }

    /// The check rows by severity: (errors, warnings, info), as [`ReportModels::checks`] would give
    /// them. O(1): kept by every change (the badge).
    pub fn check_counts(&self) -> (usize, usize, usize) {
        // With a check off or a row ignored, the counts of the rows left.
        if let Some([errors, warnings, info]) = self.open_counts {
            return (errors, warnings, info);
        }
        let info = self.box_counts[1]
            + usize::from(self.fuse_gap_count() > 0)
            + self.blanks.rows().len()
            + self.no_part.len()
            + self.panel_no_part.len()
            + self.gland_no_part.len()
            + self.order_checks.len()
            + self.no_length_rows();
        // The strips' and cables' rows, kept with them.
        let warnings = self.box_counts[0]
            + self.strips.check_warnings
            + self.cable_checks[0]
            + self.cable_checks[1]
            + self.article_conflicts.len()
            + self.for_missing.len()
            + self.cut_too_long.len()
            + self.part_twice.len()
            + self.whole_and_halves.len();
        (self.strips.check_errors, warnings, info)
    }

    /// The fields the project shows by another name (Settings ▸ Checks), with that name.
    pub fn field_names(&self) -> &std::collections::BTreeMap<ecad_model::objects::fields::FieldId, String> {
        &self.field_names
    }

    /// What the check rows depend on: [`ReportModels::checks_changed`] (the required-blank counts move it too).
    pub fn checks_key(&self) -> u64 {
        self.checks_changed
    }

    /// The required-blank rows: one per required field some object leaves blank.
    pub fn required_checks(&self) -> Vec<Check> {
        self.blanks
            .rows()
            .into_iter()
            .map(|(f, said)| {
                use ecad_model::objects::fields::Object as O;
                // Where the objects are listed: cables, the cable types, the location and function lists, else the reports.
                let fix = match f.object() {
                    O::Cable => Fix::ShowCables,
                    O::CableType => Fix::OpenStandards(ecad_model::StyleCatalogue::Cable),
                    O::Designation => Fix::ShowDesignations,
                    _ => Fix::ShowReports,
                };
                // The words name the field as the project calls it, so its own word tells the rows apart.
                Check { kind: Kind::RequiredBlank, page: None, at: None, object: Object::None, said: said.also(f.word()), fix: Some(fix) }
            })
            .collect()
    }

    /// While the project requires a cable's length: one `cable-no-length` row per cable with none, at the cable.
    fn no_length_checks(&self) -> Vec<Check> {
        if !self.blanks.requires(ecad_model::objects::fields::FieldId::CableLength) {
            return Vec::new();
        }
        self.cables
            .values()
            .filter(|r| r.length.is_none())
            .map(|r| Check {
                kind: Kind::CableNoLength,
                page: r.go.map(|(p, _)| p),
                at: r.go.map(|(_, a)| a),
                object: Object::Cable(r.cable),
                said: Sentence::subject(Fill::own(r.tag.clone().unwrap_or_else(|| "?".into()))),
                fix: None,
            })
            .collect()
    }
}

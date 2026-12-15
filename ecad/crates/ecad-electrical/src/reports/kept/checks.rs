//! The checks the kept models answer: boxes, strips, the BOM and their counts.

use super::*;
use crate::checks::Sentence;
use crate::terminal_strips::checks::accessory_checks;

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
                    said: Sentence::subject(b.location.clone().unwrap_or_else(|| "+?".into())),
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
                            .with("a", a.location.as_deref().unwrap_or("+?"))
                            .with("b", b.location.as_deref().unwrap_or("+?")),
                        fix: None,
                    });
                }
            }
        }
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

    /// The location rows of the Checks list.
    pub fn checks(&self) -> Vec<Check> {
        let mut out: Vec<Check> = self.box_checks.values().flatten().cloned().collect();
        out.extend(self.continuation.iter().cloned());
        let (n, l) = (self.no_part_number, self.lines_no_part);
        if n > 0 || l > 0 {
            let said = match (n, l) {
                (1, 0) => Sentence::new("1 device has no part number"),
                (_, 0) => Sentence::new("{n} devices have no part number"),
                (0, 1) => Sentence::new("1 part line has no part number"),
                (0, _) => Sentence::new("{l} part lines have no part number"),
                _ => Sentence::new("{n} devices and {l} part lines have no part number"),
            }
            .with("n", n)
            .with("l", l);
            out.push(Check { kind: Kind::NoPartNumber, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        out.extend(self.bom_checks());
        let n = self.no_location;
        if n > 0 && n < self.devices.len() {
            let said = if n == 1 { Sentence::new("1 device has no location") } else { Sentence::new("{n} devices have no location").with("n", n) };
            out.push(Check { kind: Kind::NoLocation, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        // `function-none`, as `location-none`.
        let n = self.no_function;
        if n > 0 && n < self.devices.len() {
            let said = if n == 1 { Sentence::new("1 device has no function") } else { Sentence::new("{n} devices have no function").with("n", n) };
            out.push(Check { kind: Kind::NoFunction, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        out.extend(self.strip_checks());
        out.extend(self.plc.checks());
        out
    }

    /// The Checks rows, from the kept strip and cable rows.
    pub fn strip_checks(&self) -> Vec<Check> {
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
                        .with("strip", s.tag.clone()),
                    fix: None,
                });
            }
            // Per type; with no type codes, the row for the whole strip.
            for (tc, offered) in s.over_offer() {
                let legacy = s.offer.is_some_and(|o| o.counts.iter().skip(2).all(|n| *n == 0)) && s.types.iter().all(|t| t.ty.legacy());
                let hi = if legacy { s.highest() } else { s.highest_of(tc.ty) };
                let said = if legacy {
                    Sentence::new("{strip}: {n} terminals drawn, strip offers {offered}").with("n", s.drawn)
                } else {
                    Sentence::new("{strip}: {n} {type} terminals drawn, strip offers {offered}").with("n", tc.drawn).with("type", tc.ty.word)
                }
                .with("strip", s.tag.clone())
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
                    said: Sentence::new("{position} is drawn twice").with("position", format!("{}:{label}", s.tag)),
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
                        .with("position", format!("{}:{label}", s.tag)),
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
                        .with("position", format!("{}:{pos}", s.tag))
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
                    .with("strip", s.tag.clone())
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
                    .with("strip", s.tag.clone()),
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
        let unrated: usize = self.strips.strips.values().map(|s| s.no_rating).sum();
        if unrated > 0 {
            let said = if unrated == 1 {
                Sentence::new("1 fuse position has no rating")
            } else {
                Sentence::new("{n} fuse positions have no rating").with("n", unrated)
            };
            out.push(Check { kind: Kind::NoFuseRating, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        if self.strips.acc_no_part > 0 {
            let n = self.strips.acc_no_part;
            let said = if n == 1 {
                Sentence::new("1 strip accessory has no part number")
            } else {
                Sentence::new("{n} strip accessories have no part number").with("n", n)
            };
            out.push(Check { kind: Kind::NoAccessoryPart, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        let mut unknown = 0;
        for r in self.cables.values() {
            let tag = r.tag.clone().unwrap_or_else(|| "?".into());
            let Some(offer) = &r.count.offer else {
                // `cable-not-drawn` covers a cable not drawn yet.
                unknown += usize::from(r.drawn);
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
                        .with("tag", tag.clone())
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
        if unknown > 0 {
            let said = if unknown == 1 {
                Sentence::new("1 cable has no core count")
            } else {
                Sentence::new("{n} cables have no core count").with("n", unknown)
            };
            out.push(Check { kind: Kind::NoCoreCount, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowCables) });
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
            said: Sentence::new("{tag}: core {core} is used by two wires").with("tag", tag.to_string()).with("core", core),
            fix: w.map(Fix::NextFreeCore),
        }
    }

    /// The BOM rows of the Checks list, from the kept counts and sets.
    pub fn bom_checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let n = self.items_no_part;
        if n > 0 {
            let said = if n == 1 { Sentence::new("1 item has no part number") } else { Sentence::new("{n} items have no part number").with("n", n) };
            out.push(Check { kind: Kind::ItemNoPartNumber, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
        let n = self.items_no_description;
        if n > 0 {
            let said = if n == 1 { Sentence::new("1 item has no description") } else { Sentence::new("{n} items have no description").with("n", n) };
            out.push(Check { kind: Kind::ItemNoDescription, page: None, at: None, object: Object::None, said, fix: Some(Fix::ShowReports) });
        }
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
                    Sentence::new("{pn} has two article numbers: {articles}")
                } else {
                    Sentence::new("{pn} has {n} article numbers: {articles}").with("n", values.len())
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
            .with("tag", e.tag.clone())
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
        out
    }

    /// Uncovered fuses, counted only once the project lists any fuse insert.
    pub(super) fn fuse_gap_count(&self) -> usize {
        if self.inserts.is_empty() { 0 } else { self.fuse_gaps.values().sum() }
    }

    /// The check rows by severity: (errors, warnings, info), as [`ReportModels::checks`] would give
    /// them. O(1): kept by every change (the badge).
    pub fn check_counts(&self) -> (usize, usize, usize) {
        let info = self.box_counts[1]
            + usize::from(self.strips.acc_no_part > 0)
            + usize::from(self.no_part_number > 0 || self.lines_no_part > 0)
            + usize::from(self.items_no_part > 0)
            + usize::from(self.items_no_description > 0)
            + usize::from(self.fuse_gap_count() > 0)
            + usize::from(self.no_location > 0 && self.no_location < self.devices.len())
            + usize::from(self.no_function > 0 && self.no_function < self.devices.len())
            + usize::from(self.cable_checks[2] > 0);
        // The strips' and cables' rows, kept with them.
        let warnings = self.box_counts[0]
            + self.strips.check_warnings
            + self.cable_checks[0]
            + self.cable_checks[1]
            + self.article_conflicts.len()
            + self.for_missing.len();
        (self.strips.check_errors, warnings, info)
    }

    /// What the check rows depend on besides [`ReportModels::checks_changed`]: the three count rows.
    pub fn checks_key(&self) -> (u64, usize, usize, usize, usize) {
        (self.checks_changed, self.no_part_number, self.no_location, self.no_function, self.devices.len())
    }
}

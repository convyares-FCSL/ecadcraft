//! The field-by-field merge that `#[derive(Merge3)]` (crate `ecad-merge-derive`) writes for a stored struct:
//! [`Fields`] carries the object, its words and the key prefix, [`Fields::value`] merges one value and asks a
//! conflict when both sides changed it differently, and [`Shown`] says how a value reads in that conflict.
//!
//! This module excludes which objects are merged and the merges that are not field by field (property maps,
//! lists, the project): those are in `conflicts`.

use std::collections::{BTreeMap, BTreeSet};

use super::state::{Ctx, Obj};
use crate::objects::devices::{DESCRIPTION_KEY, Description};
use crate::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, OwnLabel, PanelLabels};
use crate::objects::panel_looks::{ItemFill, ItemLook, PanelLooks};
use crate::{Document, Word};

/// One object's merge in progress: the context, the object, its words (`-K01`, `Page 3`) and the prefix of its
/// fields' keys (`datasheet.`, `heat.`, `potential.24V.`).
pub(crate) struct Fields<'f, 'a, 'b> {
    ctx: &'f mut Ctx<'a, 'b>,
    obj: Obj,
    what: &'f str,
    prefix: String,
    docs: [&'b Document; 3],
}

impl<'f, 'a, 'b> Fields<'f, 'a, 'b> {
    /// The merge of `obj`, named `what`, its keys under `prefix`.
    pub(super) fn new(ctx: &'f mut Ctx<'a, 'b>, obj: Obj, what: &'f str, prefix: impl Into<String>) -> Self {
        let docs = [ctx.inp.target, ctx.inp.source, ctx.inp.ancestor];
        Self { ctx, obj, what, prefix: prefix.into(), docs }
    }

    /// Field `key` (its words `label`) merged as one value: one side's change, or a conflict whose two sides are
    /// `show`n.
    pub(crate) fn value<T: PartialEq + Clone>(&mut self, key: &str, label: &str, a: &T, t: &T, s: &T, show: fn(&T, &[&Document]) -> String) -> T {
        let docs = self.docs;
        super::conflicts::field(self.ctx, self.obj, &format!("{}{key}", self.prefix), format!("{} · {label}", self.what), a, t, s, &|v| {
            show(v, &docs)
        })
    }

    /// A struct field merged field by field, its keys under this prefix with `prefix` added.
    pub(crate) fn nested<T: Merge3>(&mut self, prefix: &str, a: &T, t: &T, s: &T) -> T {
        let outer = self.prefix.clone();
        self.prefix.push_str(prefix);
        let v = T::merge3(self, a, t, s);
        self.prefix = outer;
        v
    }

    /// A part of the object with a name of its own (an accessory), merged field by field: its keys under this prefix with
    /// `prefix` added, its words after the object's.
    pub(super) fn named<T: Merge3>(&mut self, prefix: &str, words: &str, a: &T, t: &T, s: &T) -> T {
        let what = format!("{} \u{b7} {words}", self.what);
        T::merge3(&mut Fields { ctx: self.ctx, obj: self.obj, what: &what, prefix: format!("{}{prefix}", self.prefix), docs: self.docs }, a, t, s)
    }

    /// The context, for a field merged by hand (`with`).
    pub(super) fn ctx(&mut self) -> &mut Ctx<'a, 'b> {
        self.ctx
    }

    /// The object merged.
    pub(super) fn obj(&self) -> Obj {
        self.obj
    }

    /// The object's words.
    pub(super) fn what(&self) -> &str {
        self.what
    }

    /// The three states, target first, for naming what a value refers to.
    pub(super) fn docs(&self) -> [&'b Document; 3] {
        self.docs
    }
}

/// A stored struct merged field by field: derived with `#[derive(ecad_merge_derive::Merge3)]`.
pub(crate) trait Merge3: Sized {
    /// The merge of `a` (the ancestor), `t` (the target) and `s` (the source).
    fn merge3(f: &mut Fields<'_, '_, '_>, a: &Self, t: &Self, s: &Self) -> Self;
}

impl<T: Merge3> Merge3 for Box<T> {
    fn merge3(f: &mut Fields<'_, '_, '_>, a: &Self, t: &Self, s: &Self) -> Self {
        Box::new(T::merge3(f, a, t, s))
    }
}

/// A value as a merge conflict shows it to the person choosing; `docs` name what it refers to (a device by its
/// tag, a page by its title).
pub(crate) trait Shown {
    fn shown(&self, docs: &[&Document]) -> String;
}

impl<T: Shown> Shown for Option<T> {
    /// Unset is `(none)`.
    fn shown(&self, docs: &[&Document]) -> String {
        self.as_ref().map_or_else(|| "(none)".into(), |v| v.shown(docs))
    }
}

/// A property map (`with`): key by key, each with a conflict of its own.
pub(crate) fn props(f: &mut Fields<'_, '_, '_>, a: &crate::Properties, t: &crate::Properties, s: &crate::Properties) -> crate::Properties {
    let (obj, what) = (f.obj(), f.what().to_string());
    super::conflicts::merge_props(f.ctx(), obj, &what, a, t, s, &|_| true)
}

/// A panel layout page's labels (`with`): the rule for its tags, the rule for its BOM refs, and each label that
/// differs, each on its own.
pub(crate) fn panel_labels(f: &mut Fields<'_, '_, '_>, a: &PanelLabels, t: &PanelLabels, s: &PanelLabels) -> PanelLabels {
    let show = |v: &Option<LabelLook>, _: &[&Document]| v.map_or("not shown", Word::word).to_string();
    let tag = f.value("labels.tag", "its tags", &a.tag, &t.tag, &s.tag, show);
    let bom_ref = f.value("labels.bom_ref", "its BOM refs", &a.bom_ref, &t.bom_ref, &s.bom_ref, show);
    let keys: BTreeSet<LabelKey> = a.own.keys().chain(t.own.keys()).chain(s.own.keys()).copied().collect();
    let mut own = BTreeMap::new();
    for k in keys {
        let docs = f.docs();
        let (id, of) = match k.of {
            Labelled::Footprint(r) => (r.hex(), super::state::name_of(&docs, Obj::Representation(r))),
            Labelled::Item(i) => (i.hex(), super::state::name_of(&docs, Obj::PanelItem(i))),
            Labelled::Enclosure => ("enclosure".to_string(), "the enclosure".to_string()),
        };
        let what = match k.shows {
            LabelShows::Tag => "tag",
            LabelShows::BomRef => "BOM ref",
        };
        let [a, t, s] = [a, t, s].map(|v| v.own.get(&k).copied());
        let label = f.value(&format!("labels.{id}.{}", k.shows.word()), &format!("the {what} of {of}"), &a, &t, &s, |v, _| match v {
            None => "as the page's others".into(),
            Some(OwnLabel::Removed) => "deleted".into(),
            Some(OwnLabel::Shown { look, place: LabelPlace::Auto }) => look.word().into(),
            Some(OwnLabel::Shown { look, place: LabelPlace::ByHand(p) }) => format!("{}, moved to {}, {}", look.word(), p.x, p.y),
        });
        own.extend(label.map(|l| (k, l)));
    }
    PanelLabels { tag, bom_ref, own }
}

/// How the trunking runs and cut-outs of a panel layout page look (`with`): the fill and the place of each on its own.
pub(crate) fn panel_looks(f: &mut Fields<'_, '_, '_>, a: &PanelLooks, t: &PanelLooks, s: &PanelLooks) -> PanelLooks {
    let keys: BTreeSet<crate::PanelItemId> = a.keys().chain(t.keys()).chain(s.keys()).copied().collect();
    let mut out = PanelLooks::new();
    for k in keys {
        let of = super::state::name_of(&f.docs(), Obj::PanelItem(k));
        let [a, t, s] = [a, t, s].map(|v| v.get(&k).copied().unwrap_or_default());
        let fill = f.value(&format!("looks.{}.fill", k.hex()), &format!("the fill of {of}"), &a.fill, &t.fill, &s.fill, |v, _| {
            match v {
                ItemFill::Usual => "as it is drawn by itself",
                ItemFill::None => "none",
                ItemFill::Own(f) => match f.pattern {
                    crate::FillPattern::Solid => "solid",
                    crate::FillPattern::Lines { .. } => "lines",
                    crate::FillPattern::Dots { .. } => "dots",
                },
            }
            .into()
        });
        let order = f.value(&format!("looks.{}.order", k.hex()), &format!("what lies on top of {of}"), &a.order, &t.order, &s.order, |v, _| {
            match v.signum() {
                0 => "in its usual place",
                1 => "in front",
                _ => "behind",
            }
            .into()
        });
        let look = ItemLook { fill, order };
        if look != ItemLook::default() {
            out.insert(k, look);
        }
    }
    out
}

/// A device's description (`with`): merged as a property is, so a conflict offers a value typed in place of both.
pub(crate) fn description(
    f: &mut Fields<'_, '_, '_>, a: &Option<Description>, t: &Option<Description>, s: &Option<Description>,
) -> Option<Description> {
    let bag = |d: &Option<Description>| -> crate::Properties { d.iter().map(|d| (DESCRIPTION_KEY.to_string(), d.to_string())).collect() };
    let merged = props(f, &bag(a), &bag(t), &bag(s));
    let text = merged.get(DESCRIPTION_KEY).map(|v| v.trim()).filter(|v| !v.is_empty());
    text.map(Description::new).transpose().unwrap_or_else(|e| {
        let what = format!("{} · {}: {e}", f.what(), super::state::key_words(DESCRIPTION_KEY));
        f.ctx().problems.push(what);
        t.clone()
    })
}

/// A cable's cores (`with`): kept, added and removed by their position.
pub(crate) fn cores(f: &mut Fields<'_, '_, '_>, a: &[crate::Core], t: &[crate::Core], s: &[crate::Core]) -> Vec<crate::Core> {
    super::conflicts::merge_members(f, a, t, s)
}

/// A device's type (`with`): its kind, and each value of its kind on its own.
pub(crate) fn device_type(f: &mut Fields<'_, '_, '_>, a: &crate::DeviceType, t: &crate::DeviceType, s: &crate::DeviceType) -> crate::DeviceType {
    let (obj, what, docs) = (f.obj(), f.what().to_string(), f.docs());
    super::conflicts::merge_device_type(f.ctx(), obj, &what, &docs, a, t, s)
}

/// An object's user fields (`with`): each number on its own.
pub(crate) fn user(
    f: &mut Fields<'_, '_, '_>, a: &super::conflicts::UserFields, t: &super::conflicts::UserFields, s: &super::conflicts::UserFields,
) -> super::conflicts::UserFields {
    let (obj, what) = (f.obj(), f.what().to_string());
    super::conflicts::merge_user(f.ctx(), obj, &what, a, t, s)
}

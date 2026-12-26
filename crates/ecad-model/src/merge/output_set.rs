//! The merge of the output sets: each set's settings field by field, and each page and layer it leaves out on its own.

use std::collections::{BTreeMap, BTreeSet};

use super::conflicts::field;
use super::fields::{Fields, Merge3 as _, Shown};
use super::state::{Ctx, Obj};
use crate::objects::output_set::{DxfVersion, LeftOut, OutputFormat, OutputSet, OutputSets, PrintLayer};
use crate::{Document, Word as _};

/// Merge the output sets (`[ancestor, target, source]`). A set removed on one side and changed on the other is a question.
pub(super) fn merge(ctx: &mut Ctx<'_, '_>, obj: Obj, sides: [&OutputSets; 3]) -> OutputSets {
    let mut out = OutputSets::new();
    for id in sides.iter().flat_map(|x| x.keys()).copied().collect::<BTreeSet<_>>() {
        let [a, t, s] = sides.map(|x| x.get(&id));
        let key = format!("output_set.{}", id.hex());
        let name = [t, s, a].into_iter().flatten().next().map(|x| x.settings.name.to_string()).unwrap_or_default();
        let what = format!("Output set {name}");
        let merged = match (a, t, s) {
            (Some(a), Some(t), Some(s)) => {
                let mut f = Fields::new(ctx, obj, &what, format!("{key}."));
                let settings = crate::objects::output_set::OutputSettings::merge3(&mut f, &a.settings, &t.settings, &s.settings);
                Some(OutputSet { settings, left_out: left_out(&mut f, [&a.left_out, &t.left_out, &s.left_out]) })
            }
            _ => {
                let show = |x: &Option<OutputSet>| x.as_ref().map_or_else(|| "removed".into(), |x| format!("\"{}\"", x.settings.name));
                field(ctx, obj, &key, what, &a.cloned(), &t.cloned(), &s.cloned(), &show)
            }
        };
        out.extend(merged.map(|x| (id, x)));
    }
    out
}

/// The pages left out, each on its own.
fn left_out(f: &mut Fields<'_, '_, '_>, sides: [&BTreeMap<crate::PageId, LeftOut>; 3]) -> BTreeMap<crate::PageId, LeftOut> {
    let pages: BTreeSet<_> = sides.iter().flat_map(|x| x.keys()).copied().collect();
    let mut out = BTreeMap::new();
    for page in pages {
        let [a, t, s] = sides.map(|x| x.get(&page).cloned());
        let label = page.shown(&f.docs());
        out.extend(f.value(&format!("page.{}", page.hex()), &label, &a, &t, &s, Shown::shown).map(|x| (page, x)));
    }
    out
}

/// The layers left out (`with`), each on its own: two sides cannot differ on one that the ancestor settles.
pub(crate) fn layers(
    f: &mut Fields<'_, '_, '_>, a: &BTreeSet<PrintLayer>, t: &BTreeSet<PrintLayer>, s: &BTreeSet<PrintLayer>,
) -> BTreeSet<PrintLayer> {
    let mut out = BTreeSet::new();
    for l in PrintLayer::ALL {
        let [a, t, s] = [a, t, s].map(|x| x.contains(l));
        if f.value(&format!("without.{}", l.word()), l.word(), &a, &t, &s, Shown::shown) {
            out.insert(*l);
        }
    }
    out
}

impl Shown for LeftOut {
    fn shown(&self, _: &[&Document]) -> String {
        match self {
            LeftOut::Page => "left out".into(),
            LeftOut::Sheets(s) => format!("{} sheets left out", s.len()),
        }
    }
}

impl Shown for OutputFormat {
    fn shown(&self, _: &[&Document]) -> String {
        self.word().to_uppercase()
    }
}

impl Shown for DxfVersion {
    fn shown(&self, _: &[&Document]) -> String {
        self.word().into()
    }
}

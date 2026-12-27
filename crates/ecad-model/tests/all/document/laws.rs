//! Laws of the document, checked on random runs of ops (`proptest`):
//! - every op, then its inverse, gives back the exact document, and a whole run undone in reverse
//!   gives back the document it started from;
//! - the nets kept up to date by every op equal nets built fresh from the stored objects;
//! - merging a project with itself changes nothing: no conflicts, and its ops (if any) leave the
//!   target as it was, whatever the common ancestor.
//!
//! A run is drawn by `incremental::random_run` (ops that may name removed or never-made objects,
//! with a wrong recorded state now and then; only the ops that apply are kept). The inverse and
//! merge laws hold for the documents a project can hold, so their runs keep only ops that leave the
//! document passing its full check; the nets must match on any document an op leaves, rule-breaking
//! ones included, so that law keeps every op that applies. The default case
//! counts keep everyday runs fast; the `_at_length` tests repeat each law on many more and longer
//! runs, in the slow set.

use std::collections::BTreeMap;

use ecad_model::connectivity::Connectivity;
use ecad_model::merge::apply::plan;
use ecad_model::merge::state::{Inputs, RuleError, Scope};
use ecad_model::naming::tag::HighWater;
use ecad_model::{Document, Op};
use proptest::prelude::*;

use super::incremental::random_run;

fn bytes(doc: &Document) -> Vec<u8> {
    serde_json::to_vec(doc).unwrap_or_default()
}

/// Op then inverse, one op at a time and for the whole run.
fn inverse_law(seed: u64, steps: usize) -> Result<(), TestCaseError> {
    let (ops, start, end) = random_run(seed, steps, true);
    let mut doc = start.clone();
    for op in &ops {
        let before = doc.clone();
        op.apply(&mut doc).map_err(|e| TestCaseError::fail(format!("{} no longer applies: {e}", op.name())))?;
        let after = doc.clone();
        let mut back = after.clone();
        op.inverse().apply(&mut back).map_err(|e| TestCaseError::fail(format!("inverse of {}: {e}", op.name())))?;
        prop_assert_eq!(bytes(&back), bytes(&before), "inverse of {}", op.name());
        prop_assert!(back == before, "inverse of {} left a different document", op.name());
    }
    prop_assert!(doc == end, "the run replayed to a different document");
    for op in ops.iter().rev() {
        op.inverse().apply(&mut doc).map_err(|e| TestCaseError::fail(format!("undoing {}: {e}", op.name())))?;
    }
    prop_assert_eq!(bytes(&doc), bytes(&start));
    prop_assert!(doc == start, "the run undone in reverse left a different document");
    Ok(())
}

/// The kept nets equal a fresh build after every op.
fn connectivity_law(seed: u64, steps: usize) -> Result<(), TestCaseError> {
    let (ops, start, _) = random_run(seed, steps, false);
    let mut doc = start;
    for op in &ops {
        op.apply(&mut doc).map_err(|e| TestCaseError::fail(format!("{} no longer applies: {e}", op.name())))?;
        let fresh = Connectivity::build(&doc);
        prop_assert_eq!(doc.connectivity().differs_from(&fresh), None, "after {}", op.name());
    }
    Ok(())
}

/// The merge of `doc` into itself, from `ancestor`, with every object the run touched in scope.
fn merge_self(ancestor: &Document, doc: &Document, ops: &[Op]) -> ecad_model::merge::state::Plan {
    let all = |_: &str| true;
    let high = HighWater::new();
    let rule = |_: ecad_model::merge::state::Obj, _: &str, v: &str| -> Result<String, RuleError> { Ok(v.to_string()) };
    let join = |_: &Document, _: ecad_model::DeviceId, _: ecad_model::DeviceId| -> Result<Vec<Op>, RuleError> { Ok(Vec::new()) };
    let mut scope = Scope::default();
    scope.add_ops(ops);
    let inp = Inputs {
        ancestor,
        target: doc,
        source: doc,
        scope: &scope,
        target_name: "main",
        source_name: "copy",
        keep_project_key: &all,
        high: &high,
        edit_rule: &rule,
        join: &join,
        meets: &|_, _, _| Vec::new(),
    };
    plan(&inp, &BTreeMap::new())
}

/// merge(a, a) = a, from the run's start, from a point inside the run, and from `a` itself.
fn merge_law(seed: u64, steps: usize, cut: usize) -> Result<(), TestCaseError> {
    let (ops, start, end) = random_run(seed, steps, true);
    let cut = cut.min(ops.len());
    let mut middle = start.clone();
    for op in ops.iter().take(cut) {
        op.apply(&mut middle).map_err(|e| TestCaseError::fail(format!("{} no longer applies: {e}", op.name())))?;
    }
    for (name, ancestor) in [("the start", &start), ("the middle", &middle), ("itself", &end)] {
        let p = merge_self(ancestor, &end, &ops);
        prop_assert!(p.conflicts.is_empty(), "from {}: conflicts {:?}", name, p.conflicts);
        let mut merged = end.clone();
        for op in &p.ops {
            op.apply(&mut merged).map_err(|e| TestCaseError::fail(format!("from {name}: {} does not apply: {e}", op.name())))?;
        }
        prop_assert_eq!(bytes(&merged), bytes(&end), "from {}: the merge changed the project", name);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn an_op_then_its_inverse_is_the_identity(seed in any::<u64>(), steps in 1usize..24) {
        inverse_law(seed, steps)?;
    }

    #[test]
    fn the_kept_nets_equal_a_fresh_build(seed in any::<u64>(), steps in 1usize..24) {
        connectivity_law(seed, steps)?;
    }

    #[test]
    fn a_project_merged_with_itself_is_unchanged(seed in any::<u64>(), steps in 1usize..24, cut in 0usize..24) {
        merge_law(seed, steps, cut)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 500, ..ProptestConfig::default() })]

    #[test]
    #[ignore = "slow: 500 runs of up to 120 ops per law"]
    fn an_op_then_its_inverse_is_the_identity_at_length(seed in any::<u64>(), steps in 1usize..120) {
        inverse_law(seed, steps)?;
    }

    #[test]
    #[ignore = "slow: 500 runs of up to 120 ops per law"]
    fn the_kept_nets_equal_a_fresh_build_at_length(seed in any::<u64>(), steps in 1usize..120) {
        connectivity_law(seed, steps)?;
    }

    #[test]
    #[ignore = "slow: 500 runs of up to 120 ops per law"]
    fn a_project_merged_with_itself_is_unchanged_at_length(seed in any::<u64>(), steps in 1usize..120, cut in 0usize..120) {
        merge_law(seed, steps, cut)?;
    }
}

/// The runs the laws draw reach what the laws are about: valid runs keep many ops, touch wires
/// and keep a cable, and runs end with more than one net.
#[test]
fn the_runs_reach_wires_cables_and_nets() {
    let (mut kept, mut wired, mut cabled, mut netted) = (0, 0, 0, 0);
    for seed in 0..64u64 {
        let (ops, _, end) = random_run(seed, 24, true);
        kept += ops.len();
        wired += usize::from(ops.iter().any(|o| matches!(o, Op::CreateWire { .. } | Op::ModifyWire { .. } | Op::DeleteWire { .. })));
        cabled += usize::from(!end.cables().is_empty());
        let (_, _, raw) = random_run(seed, 24, false);
        netted += usize::from(raw.connectivity().nets().count() > 1);
    }
    assert!(kept > 600 && wired > 30 && cabled > 30 && netted > 48, "kept {kept}, wired {wired}, cabled {cabled}, netted {netted}");
}

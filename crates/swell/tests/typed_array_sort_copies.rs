//! `sort`, `toSorted`, `toReversed` and `with` of `%TypedArray.prototype%`
//! (`story:typed-array-sort-and-copies`; ECMA-262 23.2.3.29, 23.2.3.33, 23.2.3.32 and 23.2.3.36):
//! the steps and the memory the four methods charge, and what a sort holds across a comparator
//! that allocates. Everything else is held by the test262 run of the story's list. Run also with
//! the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// A sort of a typed array of 2^22 elements charges a step for each element it reads before it
/// reads one (`#sec-sortindexedproperties`): under a step budget of 2^20 the script
/// `new Uint8Array(2 ** 22)` alone is `Normal` (the construction charges 2^16 steps for its
/// bytes) and `new Uint8Array(2 ** 22).sort()` ends in `Terminated(StepBudget)`; so do
/// `toSorted()` and a sort with a comparator.
#[test]
fn sort_of_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 20;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 22).length + ''"),
        text("4194304")
    );
    assert_eq!(agent.state(), AgentState::Alive);
    for call in [
        "sort()",
        "toSorted()",
        "sort(function (x, y) { return y - x; })",
    ] {
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let script = format!("new Uint8Array(2 ** 22).{call}");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::StepBudget),
            "{script}"
        );
    }
}

/// The copy loops of `toReversed` and `with` charge a step per element
/// (`#sec-%typedarray%.prototype.toreversed`, step 6; `#sec-%typedarray%.prototype.with`, step
/// 10): under a step budget of 2^16, `new Uint8Array(2 ** 18)` alone is `Normal` and its
/// `toReversed()` and `with(0, 1)` end in `Terminated(StepBudget)`.
#[test]
fn the_copies_of_a_long_typed_array_end_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 16;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 18).length + ''"),
        text("262144")
    );
    for call in ["toReversed()", "with(0, 1)"] {
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let script = format!("new Uint8Array(2 ** 18).{call}");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::StepBudget),
            "{script}"
        );
    }
}

/// The steps one entry of the agent charged for `script`, which answers a String.
fn steps_of(script: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert!(
        matches!(eval_text(&mut agent, &realm, script), Outcome::Normal(_)),
        "{script}"
    );
    agent.last_entry_steps().unwrap()
}

/// The steps the call `call` charges more over a typed array of 16 bytes than over one of 8
/// (both make the same zero-fill charge for their buffer).
fn steps_of_sixteen_over_eight(call: &str) -> u64 {
    let steps = |elements: u32| steps_of(&format!("new Uint8Array({elements}).{call}; 'x'"));
    steps(16) - steps(8)
}

/// The steps of each method are pinned (a step for each element
/// read, for each comparison, for each element a merge moves and for each element written): the
/// merge sort of 16 elements that are already in order charges 16 (reads) + 32 (comparisons) +
/// 64 (4 passes of 16 moved) + 16 (writes) = 128 steps and the sort of 8 elements 8 + 12 + 24 +
/// 8 (the odd number of passes copies the values back) + 8 = 60, 68 more; `toSorted` charges
/// the same. `toReversed` and `with` charge one step for each element.
#[test]
fn each_method_charges_its_steps_for_the_elements_it_reads_compares_moves_and_writes() {
    assert_eq!(steps_of_sixteen_over_eight("sort()"), 68, "sort");
    assert_eq!(steps_of_sixteen_over_eight("toSorted()"), 68, "toSorted");
    assert_eq!(steps_of_sixteen_over_eight("toReversed()"), 8, "toReversed");
    assert_eq!(steps_of_sixteen_over_eight("with(0, 1)"), 8, "with");
}

/// The values and the buffer of a sort are charged to the memory budget by their capacity before
/// they are made (`story:typed-array-sort-and-copies`, the list a story keeps): over a budget of
/// 8 MiB `new Uint8Array(2 ** 20).sort()` ends in `Terminated(MemoryBudget)` while the array
/// alone and the sort of a shorter array are `Normal`; and what a sort charged is credited when
/// it ends, so the heap reads the same after a collection.
#[test]
fn the_values_of_a_sort_are_charged_to_the_memory_budget_and_credited() {
    let mut limits = limits();
    limits.memory_bytes = 8 * 1024 * 1024;
    limits.steps_per_entry = 1 << 22;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 20).length + ''"),
        text("1048576")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "var t = new Uint8Array(2 ** 14); 'ok'"),
        text("ok")
    );
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "t.sort(); 'sorted'"),
        text("sorted")
    );
    agent.collect().unwrap();
    let after = agent.heap_bytes().unwrap();
    assert!(
        after < before + (1 << 16),
        "{before} bytes before the sort, {after} after it"
    );
    for call in ["sort()", "toSorted()"] {
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let script = format!("new Uint8Array(2 ** 20).{call}");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::MemoryBudget),
            "{script}"
        );
    }
}

/// A sort whose comparator allocates keeps every value it holds alive and reads the array
/// again after the call (`#sec-array.prototype.sort`, `#sec-sortindexedproperties`): a
/// BigInt64Array and a BigUint64Array, whose elements are BigInts the sort makes, sorted and
/// copied by a comparator that makes arrays, objects and Strings at every comparison; `with`
/// over an array whose buffer shrinks while the index converts reads `undefined` for the
/// elements past the new end and writes `0`; a comparator that shrinks the buffer leaves the
/// values written only as far as the array still reaches.
#[test]
fn a_sort_with_a_comparator_keeps_every_value_it_holds_across_each_collection() {
    let script = "
        var out = [];
        var calls = 0;
        function compare(x, y) {
            calls++;
            var junk = [x, y, { x: x }, 'c' + calls];
            return x < y ? -1 : x > y ? 1 : 0;
        }
        var big = new BigInt64Array([5n, -3n, 9n, 0n, -1n, 7n, 2n, 8n]);
        big.sort(compare);
        out.push([...big].join());
        var ubig = new BigUint64Array([5n, 3n, 9n, 0n, 1n, 7n]);
        out.push([...ubig.toSorted(compare)].join());
        out.push([...ubig.toReversed()].join());
        var wide = new BigInt64Array([1n, 2n, 3n]);
        out.push([...wide.with(-1, { valueOf() { return 40n; } })].join());
        var rab = new ArrayBuffer(8, { maxByteLength: 16 });
        var tracking = new Uint8Array(rab);
        for (var i = 0; i < 8; i++) tracking[i] = i + 1;
        out.push([...tracking.with(0, { valueOf() { rab.resize(4); return 9; } })].join());
        var rab2 = new ArrayBuffer(8, { maxByteLength: 16 });
        var shrinking = new Uint8Array(rab2);
        for (var i = 0; i < 8; i++) shrinking[i] = 8 - i;
        shrinking.sort(function (x, y) { rab2.resize(4); return x - y; });
        out.push([...shrinking].join());
        out.join(';');
    ";
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("-3,-1,0,2,5,7,8,9;0,1,3,5,7,9;7,1,0,9,3,5;1,2,40;9,2,3,4,0,0,0,0;1,2,3,4")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

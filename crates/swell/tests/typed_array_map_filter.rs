//! `%TypedArray%.prototype.map` and `filter` (`story:typed-array-map-and-filter`; ECMA-262
//! 23.2.3.22 and 23.2.3.10): the step charge of their element loops and the handles they hold
//! across a call into script. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Every element the loop of `map` visits charges a step before it is read (decision 3): the
/// script `new Uint8Array(2 ** 18)` alone is `Normal` under a step budget of 2^14 (the
/// construction charges 2^12 steps for its 2^18 bytes) and `new Uint8Array(2 ** 18).map((x) =>
/// x)` under the same budget ends in `Terminated(StepBudget)`, as does `filter`.
#[test]
fn map_over_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 14;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "'' + new Uint8Array(2 ** 18).length"),
        text("262144")
    );
    for method in ["map", "filter"] {
        let script = format!("new Uint8Array(2 ** 18).{method}((x) => x)");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::StepBudget),
            "{script}"
        );
    }
    assert_eq!(agent.state(), AgentState::Alive);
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

/// The steps a script charges for each of `n` more elements: its steps at `2 * n` elements less
/// its steps at `n`, `make(elements)` being the script.
fn steps_per_element(n: u64, make: impl Fn(u64) -> String) -> u64 {
    (steps_of(&make(2 * n)) - steps_of(&make(n))) / n
}

/// The loop of `map` charges the same steps for each element, whatever the callback: one for
/// the visit, which the walk charges before it reads, and one for the call of the native
/// callback `Math.abs`; the write of the mapped value charges none. The count per element is
/// pinned, so that a charge taken out of the loop shows. The buffers' share, one step per 64
/// bytes, is under one step an element and falls out of the integer division.
#[test]
fn each_element_of_map_costs_the_same_steps() {
    const N: u64 = 2048;
    let per_element = steps_per_element(N, |n| format!("new Uint8Array({n}).map(Math.abs); 'x'"));
    assert_eq!(per_element, EXPECTED_MAP_STEPS_PER_ELEMENT);
}

/// The steps per element of `map` above.
const EXPECTED_MAP_STEPS_PER_ELEMENT: u64 = 2;

/// The loop of `filter` charges the same steps for each element: one for the visit, one for the
/// call of the native callback `Number.isInteger` and, for a kept element, one for the copy of
/// the kept value into the result; here every element is kept.
#[test]
fn each_element_of_filter_costs_the_same_steps() {
    const N: u64 = 2048;
    let per_element = steps_per_element(N, |n| {
        format!("new Uint8Array({n}).filter(Number.isInteger); 'x'")
    });
    assert_eq!(per_element, EXPECTED_FILTER_STEPS_PER_ELEMENT);
}

/// The steps per element of `filter` above.
const EXPECTED_FILTER_STEPS_PER_ELEMENT: u64 = 3;

/// A collection while a callback, a species constructor or a conversion runs keeps what the two
/// methods hold across them: the result of `map` and its mapped BigInts, the values `filter`
/// kept in its list (BigInts made from the bytes, which nothing else holds), and the
/// receiver. Each of those scripts allocates between the read and the use. Run with a
/// collection at every safe point this fails when a handle is held only in a local.
#[test]
fn a_collection_in_a_callback_keeps_the_values_map_and_filter_hold() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "
        function churn() { var junk = []; for (var j = 0; j < 8; j++) junk.push({ j: j, s: 'x' + j }); return junk; }
        var out = [];
        var big = new BigInt64Array([1n, 2n, 3n, 4n, 5n]);
        var kept = big.filter(function (v, i) { churn(); return v !== 3n; });
        out.push(kept.length, kept[0], kept[1], kept[2], kept[3]);
        var mapped = big.map(function (v) { churn(); return { valueOf: function () { churn(); return v * 2n; } }; });
        out.push(mapped.length, mapped[0], mapped[4]);
        function Species(n) { churn(); return new BigInt64Array(n); }
        big.constructor = { [Symbol.species]: Species };
        var viaSpecies = big.filter(function (v) { return v > 2n; });
        out.push(viaSpecies.length, viaSpecies[0], viaSpecies[2]);
        var viaMap = big.map(function (v) { churn(); return v + 100n; });
        out.push(viaMap[0], viaMap[4]);
        var floats = new Float64Array([0.5, 1.5, 2.5]);
        var half = floats.map(function (v) { churn(); return v / 2; });
        out.push(half[0], half[2]);
        out.join(',')";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("4,1,2,4,5,5,2,10,3,3,5,101,105,0.25,1.25")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The methods read the array again after each call into script: a callback that shrinks the
/// buffer under a length-tracking array leaves the later elements `undefined`, which `map` writes
/// as the conversion of `undefined` (NaN, so 0) and `filter` reads as `undefined` for the
/// callback; a callback that detaches the receiver ends no walk early and no read panics.
#[test]
fn a_callback_that_shrinks_or_detaches_the_buffer_is_read_again() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "
        var out = [];
        var rab = new ArrayBuffer(4, { maxByteLength: 8 });
        var ta = new Uint8Array(rab);
        for (var i = 0; i < 4; i++) ta[i] = 7;
        var seen = [];
        var m = ta.map(function (v, i) { seen.push(v); if (i === 0) rab.resize(2); return 9; });
        out.push(m.length, seen.join('|'));
        var rab2 = new ArrayBuffer(4, { maxByteLength: 8 });
        var ta2 = new Uint8Array(rab2);
        for (var i = 0; i < 4; i++) ta2[i] = 7;
        var seen2 = [];
        var f = ta2.filter(function (v, i) { seen2.push(v); if (i === 0) rab2.resize(2); return true; });
        out.push(f.length, f[0], f[1], f[2], f[3], seen2.join('|'));
        var ta3 = new Uint8Array(4);
        var d = ta3.map(function (v, i) { if (i === 1) ta3.buffer.transfer(); return i; });
        out.push(d.length, d[0], d[1], d[3]);
        out.join(',')";
    let answer = eval_text(&mut agent, &realm, script);
    assert_eq!(answer, text("4,7|7||,4,7,7,0,0,7|7||,4,0,1,3"));
}

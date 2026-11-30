//! The callback methods of `%TypedArray.prototype%` (`story:typed-array-callback-methods`;
//! ECMA-262 23.2.3): the step charge of the walk, and the values the walk holds across a call
//! into script. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// The length of the typed array of the budget test as a power of two, and the step budget: the
/// story's 2^22 elements under 2^20 steps; with the feature `collect-every-safe-point`, where
/// every safe point of each callback collects, 2^18 elements under 2^13 steps. In both the
/// construction charges one step per 64 bytes, under half the budget, and the walk charges one
/// step per element, over it.
const LONG_EXPONENT: u32 = if cfg!(feature = "collect-every-safe-point") {
    18
} else {
    22
};
const LONG_BUDGET: u64 = if cfg!(feature = "collect-every-safe-point") {
    1 << 13
} else {
    1 << 20
};

/// Every element the walk visits charges a step before it is read (`#sec-%typedarray%.prototype.
/// foreach`, step 5): the script `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget
/// of 2^20 (the construction charges 2^16 steps) and
/// `new Uint8Array(2 ** 22).forEach(() => {})` under the same budget ends in
/// `Terminated(StepBudget)`; the sizes of the mode with a collection at every safe point are
/// `LONG_EXPONENT` and `LONG_BUDGET`.
#[test]
fn for_each_over_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = LONG_BUDGET;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let length = 1_u64 << LONG_EXPONENT;
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("'' + new Uint8Array(2 ** {LONG_EXPONENT}).length")
        ),
        text(&length.to_string())
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("new Uint8Array(2 ** {LONG_EXPONENT}).forEach(() => {{}})")
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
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

/// The elements of one round of the pinned counts: 64 in the mode with a collection at every
/// safe point, 1,024 otherwise (the buffer's share, one step per 64 bytes, falls out of the
/// division by the elements).
const ROUND: u64 = if cfg!(feature = "collect-every-safe-point") {
    64
} else {
    1024
};

/// The steps each element of a walk charges: 4, the step the walk charges before it reads the
/// element (the `Repeat` of `#sec-%typedarray%.prototype.every` and the others) and the three
/// of the call of a script callback.
const PER_ELEMENT: u64 = 4;

/// The steps each element of the walk of each method charges: the difference of the steps at
/// `2 * ROUND` and at `ROUND` elements, divided by `ROUND`. The count is pinned, so that a
/// charge taken out of a loop shows. `reduce` and `reduceRight` run with and without an initial
/// value.
#[test]
fn each_element_of_a_callback_walk_charges_its_step() {
    let methods: &[(&str, &str, u64)] = &[
        ("every", "every(() => true)", PER_ELEMENT),
        ("some", "some(() => false)", PER_ELEMENT),
        ("forEach", "forEach(() => {})", PER_ELEMENT),
        ("reduce", "reduce((a, v) => a, 0)", PER_ELEMENT),
        ("reduce, no initial", "reduce((a, v) => a)", PER_ELEMENT),
        ("reduceRight", "reduceRight((a, v) => a, 0)", PER_ELEMENT),
        (
            "reduceRight, no initial",
            "reduceRight((a, v) => a)",
            PER_ELEMENT,
        ),
    ];
    let mut report = Vec::new();
    for (name, call, expected) in methods {
        let steps = |n: u64| steps_of(&format!("new Uint8Array({n}).{call}; 'x'"));
        let per_element = (steps(2 * ROUND) - steps(ROUND)) / ROUND;
        if per_element != *expected {
            report.push(format!(
                "{name}: {per_element} steps an element, {expected} expected"
            ));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// What a walk reads before a call into script and uses after it is kept for the collector: the
/// BigInt elements, the accumulator of `reduce` and `reduceRight`, and the array itself. The
/// callback allocates, so a collection at a safe point runs inside the call; and a callback
/// that shrinks the buffer makes the walk read `undefined` for the elements it took away
/// (`#sec-typedarraygetelement`, step 1).
#[test]
fn the_values_a_walk_holds_across_its_callbacks_are_kept() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "\
        var junk = () => { var l = []; for (var i = 0; i < 20; i++) l.push({ i }); return l; };\n\
        var big = new BigInt64Array([10n, 20n, 30n]);\n\
        var sum = big.reduce((acc, v) => { junk(); return acc + v; }, 2n ** 70n);\n\
        var right = big.reduceRight((acc, v) => { junk(); return acc + ',' + v; });\n\
        var seen = [];\n\
        var rab = new ArrayBuffer(4, { maxByteLength: 8 });\n\
        var small = new Uint8Array(rab);\n\
        for (var j = 0; j < 4; j++) small[j] = j + 1;\n\
        small.forEach((v, i) => { seen.push(v); if (i === 0) rab.resize(2); });\n\
        var every = new Float64Array([1, 2]).every((v, i, a) => { junk(); return a[i] === v; });\n\
        '' + sum + '|' + right + '|' + seen + '|' + every";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("1180591620717411303484|30,20,10|1,2,,|true")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

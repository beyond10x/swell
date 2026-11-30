//! The step charges of the typed arrays (`story:typed-array-ground`; ECMA-262 23.2 and 10.4.5):
//! the element loop of a typed array made from a typed array of another type, and
//! `[[OwnPropertyKeys]]`, which charges its keys before it makes the list. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// A typed array made from a typed array of another type converts element by element and
/// charges a step for each (`#sec-initializetypedarrayfromtypedarray`, step 11); one of the same
/// type clones the bytes and charges by the 64 bytes (CloneArrayBuffer). Under a step budget of
/// 2^18 `new Float32Array(new Uint8Array(2 ** 20))` ends in `Terminated(StepBudget)` and
/// `new Uint8Array(new Uint8Array(2 ** 20))` is `Normal`.
#[test]
fn a_typed_array_converted_from_another_type_charges_a_step_per_element() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 18;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "'' + new Uint8Array(new Uint8Array(2 ** 20)).length"
        ),
        text("1048576")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new Float32Array(new Uint8Array(2 ** 20))"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// `[[OwnPropertyKeys]]` of a typed array charges a step per index and per other key before it
/// makes the list (`#sec-integer-indexed-exotic-objects-ownpropertykeys`): under a step budget
/// of 2^18 `Object.keys(new Uint8Array(2 ** 20))` ends in `Terminated(StepBudget)` and the
/// agent holds no list of 2^20 keys afterwards.
#[test]
fn the_keys_of_a_long_typed_array_are_charged_before_the_list_is_made() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 18;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "var t = new Uint8Array(2 ** 20); 'ok'"),
        text("ok")
    );
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "Object.keys(t)"),
        Outcome::Terminated(Termination::StepBudget)
    );
    agent.collect().unwrap();
    let after = agent.heap_bytes().unwrap();
    assert!(
        after < before + (1 << 20),
        "{before} bytes before, {after} after the refused list"
    );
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

/// The steps a script charges for each of `n` more rounds: its steps at `2 * n` rounds less its
/// steps at `n` rounds, `make(rounds)` being the script.
fn steps_per_round(n: u64, make: impl Fn(u64) -> String) -> u64 {
    (steps_of(&make(2 * n)) - steps_of(&make(n))) / n
}

/// The element loop of `InitializeTypedArrayFromElements` (`#sec-initializetypedarrayfromlist`,
/// `#sec-initializetypedarrayfromarraylike`) charges the same steps for every element: one for
/// the loop and one for the write of TypedArraySetElement (measured: the `Get` of an ordinary
/// source adds none), and one per 64 bytes of the buffer, under a step an element. The count per
/// element is pinned, so that a charge taken out of the loop shows.
#[test]
fn each_element_of_a_typed_array_built_from_an_array_like_costs_the_same_steps() {
    const N: u64 = 4096;
    // The buffer's share, one step per 64 bytes, is under one step an element and falls out of
    // the integer division.
    let per_element = steps_per_round(N, |n| format!("new Uint8Array({{ length: {n} }}); 'x'"));
    assert_eq!(per_element, EXPECTED_STEPS_PER_ELEMENT);
}

/// The steps per element of the loop above.
const EXPECTED_STEPS_PER_ELEMENT: u64 = 2;

/// An internal method of a typed array charges one step (10.4.5, `#sec-integer-indexed-exotic-
/// objects`): the same script over a typed array and over an ordinary object differs by one step
/// for each call. Two rounds are enough (the first round of the loop may cost more, and the
/// difference of 4 and 2 rounds leaves it out); with a collection at every safe point each round
/// is dear.
fn one_step_more_than_an_ordinary_object(on_typed: &'static str, on_ordinary: &'static str) {
    const N: u64 = 2;
    let rounds = |statement: &'static str| {
        move |n: u64| {
            format!(
                "var t = new Uint8Array(8), o = {{ 0: 0 }}; \
                 for (var i = 0; i < {n}; i++) {{ {statement}; }} 'x'"
            )
        }
    };
    let typed = steps_per_round(N, rounds(on_typed));
    let ordinary = steps_per_round(N, rounds(on_ordinary));
    assert_eq!(
        typed.wrapping_sub(ordinary),
        1,
        "{typed} steps a call of `{on_typed}`, {ordinary} of `{on_ordinary}`, one more expected"
    );
}

/// `[[Get]]` charges its step.
#[test]
fn the_get_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object("t[0]", "o[0]");
}

/// `[[Set]]` charges its step.
#[test]
fn the_set_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object("t[0] = 1", "o[0] = 1");
}

/// `[[HasProperty]]` charges its step.
#[test]
fn the_has_property_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object("0 in t", "0 in o");
}

/// `[[Delete]]` charges its step.
#[test]
fn the_delete_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object("delete t[0]", "delete o[0]");
}

/// `[[DefineOwnProperty]]` charges its step.
#[test]
fn the_define_own_property_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object(
        "Reflect.defineProperty(t, '0', { value: 1 })",
        "Reflect.defineProperty(o, '0', { value: 1 })",
    );
}

/// `[[GetOwnProperty]]` charges its step.
#[test]
fn the_get_own_property_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object(
        "Reflect.getOwnPropertyDescriptor(t, '0')",
        "Reflect.getOwnPropertyDescriptor(o, '0')",
    );
}

/// `[[PreventExtensions]]` charges its step.
#[test]
fn the_prevent_extensions_of_a_typed_array_charges_its_step() {
    one_step_more_than_an_ordinary_object(
        "Reflect.preventExtensions(t)",
        "Reflect.preventExtensions(o)",
    );
}

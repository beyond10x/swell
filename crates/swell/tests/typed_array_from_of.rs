//! `%TypedArray%.from` and `%TypedArray%.of` (`story:typed-array-from-and-of`; ECMA-262 23.2.2,
//! `#sec-%typedarray%.from`, `#sec-%typedarray%.of`): the element loops charge a step for each
//! element, the list `from` collects from an iterable is charged to the memory budget by its
//! capacity, and what the methods hold across a mapper or a conversion that runs script is
//! kept for the collector. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// `Int8Array.from({ length: 2 ** 22 })` makes a typed array of 2^22 elements: the walk charges
/// a step for each element (`#sec-%typedarray%.from`, the array-like path), so under a step
/// budget of 2^18 it ends in `Terminated(StepBudget)`, where the object alone is `Normal`.
#[test]
fn from_over_a_long_array_like_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 18;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "({ length: 2 ** 22 }); 'ok'"),
        text("ok")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "Int8Array.from({ length: 2 ** 22 })"),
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

/// The steps a script charges for each of `n` more rounds: its steps at `2 * n` rounds less its
/// steps at `n` rounds, `make(rounds)` being the script.
fn steps_per_round(n: u64, make: impl Fn(u64) -> String) -> u64 {
    (steps_of(&make(2 * n)) - steps_of(&make(n))) / n
}

/// Each element `from` and `of` visit charges the same steps, pinned so that a charge taken out
/// of a loop shows: the array-like path of `from` charges two (the loop's one and what the
/// `Get` of an index charges); the iterable path five (the collecting loop's one, the writing
/// loop's one and the steps of the iterator's own `next`); `of` one for its loop, over what
/// `Reflect.apply` charges to make the list of its arguments (the control).
#[test]
fn each_element_of_from_and_of_costs_the_same_steps() {
    const N: u64 = 1024;
    let array_like = steps_per_round(N, |n| format!("Int8Array.from({{ length: {n} }}); 'x'"));
    let iterable = steps_per_round(N, |n| format!("Int8Array.from(new Array({n})); 'x'"));
    let control = steps_per_round(N, |n| {
        format!("Reflect.apply(Function.prototype, null, new Array({n}).fill(0)); 'x'")
    });
    let of = steps_per_round(N, |n| {
        format!("Reflect.apply(Int8Array.of, Int8Array, new Array({n}).fill(0)); 'x'")
    });
    assert_eq!(
        (array_like, iterable, of.checked_sub(control)),
        (STEPS_ARRAY_LIKE, STEPS_ITERABLE, Some(STEPS_OF)),
        "of {of}, control {control}"
    );
}

/// The steps of each element of `Int8Array.from({ length })`.
const STEPS_ARRAY_LIKE: u64 = 2;
/// The steps of each element of `Int8Array.from(new Array(length))`.
const STEPS_ITERABLE: u64 = 5;
/// The steps `of` charges for each element beside the call of `Reflect.apply`.
const STEPS_OF: u64 = 1;

/// The list `from` collects from an iterable is charged to the memory budget by its capacity
/// before it grows (`#sec-%typedarray%.from`, IteratorToList): with a memory budget 512 KiB over
/// what a realm holds at its peak, `Int8Array.from(new Array(100000))` collects 100,000 values
/// of 16 bytes in a list of room for 2^17, 2 MiB, which the budget refuses, so the run ends in
/// `Terminated(MemoryBudget)` (the length is no power of two, so that no later charge of the
/// stack stands in for the growth of the list); a list that fits is collected before and after
/// it, and the agent stays `Alive`. The room is a delta of this work: the budget is the realm's
/// own reading plus the room, never an absolute number. In the default mode the garbage of the
/// iterator's results also fills the room before a collection, so the test decides the charge of
/// the list with a collection at every safe point only: without the charge it ends `Normal`.
#[test]
fn the_list_from_collects_is_charged_to_the_memory_budget() {
    let mut probe = agent_with(limits()).unwrap();
    let _ = new_realm(&mut probe);
    let realm_bytes = probe.heap_bytes().unwrap();
    let mut limits = limits();
    limits.steps_per_entry = 1 << 26;
    limits.memory_bytes = realm_bytes + 512 * 1024;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let small = "'' + Int8Array.from(new Array(2 ** 8)).length";
    assert_eq!(eval_text(&mut agent, &realm, small), text("256"));
    assert_eq!(
        eval_text(&mut agent, &realm, "Int8Array.from(new Array(100000))"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(eval_text(&mut agent, &realm, small), text("256"));
}

/// What `from` holds across a mapper and a conversion that allocate: the values of the list,
/// the mapper's results and the target are kept for the collector. The elements are objects
/// whose `valueOf` allocates and answers their number, over an iterable (the list is the
/// values the iterator made) and an array-like, for a Number and for a BigInt target; the
/// mapper allocates too. With a collection at every safe point a value that is not kept is
/// freed and the sum is wrong or the run ends in a fault.
#[test]
fn from_keeps_its_list_its_mapped_values_and_its_target_while_script_allocates() {
    let script = "
        function make(i) { return { valueOf() { return [i, {}, 'x' + i][0]; } }; }
        function* values(n) { for (let i = 0; i < n; i++) yield make(i); }
        let out = [];
        const mapper = function (v, k) { const junk = [{}, 'y' + k]; return make(k + 1); };
        for (const C of [Int16Array, Float64Array]) {
            out.push(Array.from(C.from(values(6))).join());
            out.push(Array.from(C.from(values(6), mapper)).join());
            out.push(Array.from(C.from({ length: 4, 0: make(7), 1: make(8), 2: make(9), 3: make(10) }, mapper)).join());
            out.push(Array.from(C.of(make(1), make(2), make(3))).join());
        }
        const big = BigInt64Array.from(values(4), function (v, k) { return BigInt(k * 3); });
        out.push(Array.from(big, String).join());
        Object.defineProperty(Number.prototype, 'length', { value: 3 });
        Number.prototype[0] = make(5);
        Number.prototype[1] = make(6);
        Number.prototype[2] = make(7);
        out.push(Array.from(Int16Array.from(7)).join());
        const fresh = {
            [Symbol.iterator]() {
                let i = 0;
                return {
                    get next() {
                        return function () {
                            const junk = [{}, 'z' + i];
                            return i < 4
                                ? { done: false, get value() { const more = [{}, 'q' + i]; return make(i++); } }
                                : { value: undefined, done: true };
                        };
                    },
                };
            },
        };
        out.push(Array.from(Int16Array.from(fresh)).join());
        out.join('|')";
    let expected = [
        "0,1,2,3,4,5",
        "1,2,3,4,5,6",
        "1,2,3,4",
        "1,2,3",
        "0,1,2,3,4,5",
        "1,2,3,4,5,6",
        "1,2,3,4",
        "1,2,3",
        "0,3,6,9",
        "5,6,7",
        "0,1,2,3",
    ]
    .join("|");
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, script), text(&expected));
    assert_eq!(agent.state(), AgentState::Alive);
}

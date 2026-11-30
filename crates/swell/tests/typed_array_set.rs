//! `%TypedArray%.prototype.set` (`story:typed-array-set`; ECMA-262 23.2.3.26,
//! `#sec-%typedarray%.prototype.set`): the step charge of its two paths, the list a source in the
//! target's own buffer is read into, what a conversion that runs script leaves, and the overlap
//! and the errors of the clause. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::Termination;

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Run `script` in a new agent and realm and require the String `expected`.
fn answers(script: &str, expected: &str) {
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text(expected),
        "{script}"
    );
}

/// `SetTypedArrayFromArrayLike` (`#sec-settypedarrayfromarraylike`) charges a step for each
/// element it reads: `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^20 (the
/// construction charges 2^16 steps, one for each 64 bytes of the buffer), and
/// `new Uint8Array(2 ** 22).set({ length: 2 ** 22 })` under the same budget ends in
/// `Terminated(StepBudget)`.
#[test]
fn set_from_a_long_array_like_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 20;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "'' + new Uint8Array(2 ** 22).length"),
        text("4194304")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new Uint8Array(2 ** 22).set({ length: 2 ** 22 })"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// The steps one entry of the agent charged for `script`, which answers a String.
fn steps_of(script: &str) -> u64 {
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert!(
        matches!(eval_text(&mut agent, &realm, script), Outcome::Normal(_)),
        "{script}"
    );
    agent.last_entry_steps().unwrap()
}

/// Each element `set` takes from an array-like costs the same steps: two of the loop (one before
/// the read of the element, one before its write) and one that the write of TypedArraySetElement
/// charges (measured by the difference of the steps at 2 * n and at n elements, the buffer's
/// one step per 64 bytes falling out of the integer division). The count is pinned, so that a
/// charge taken out of the loop shows.
#[test]
fn each_element_set_from_an_array_like_costs_the_same_steps() {
    const N: u64 = 4096;
    let script = |n: u64| format!("new Uint8Array({n}).set({{ length: {n} }}); 'x'");
    let per_element = (steps_of(&script(2 * N)) - steps_of(&script(N))) / N;
    assert_eq!(per_element, 3);
}

/// `SetTypedArrayFromTypedArray` (`#sec-settypedarrayfromtypedarray`) of a source of another
/// type charges a step for each element it converts: `Float32Array(2 ** 16)` made from a
/// `Uint8Array(2 ** 16)` of another buffer takes 2^16 steps, so under a budget of 2^15 it ends in
/// `Terminated(StepBudget)`, and under the default budget it is `Normal`. A source of the same
/// type is a byte copy that charges a step per 64 bytes (`copy_data_block_bytes`).
#[test]
fn set_from_a_typed_array_of_another_type_charges_a_step_per_element() {
    const SCRIPT: &str = "new Float32Array(2 ** 16).set(new Uint8Array(2 ** 16)); 'ok'";
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, SCRIPT), text("ok"));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "new Uint8Array(2 ** 22).set(new Uint8Array(2 ** 22)); 'ok'"
        ),
        text("ok")
    );
    let mut limits = limits();
    limits.steps_per_entry = 1 << 15;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, SCRIPT),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// A source of another type in the target's own buffer is read into a list first, and the list
/// is charged to the memory budget before it is made: `Int8Array(b).set(new Uint8Array(b))` over
/// a buffer of 2^23 bytes would take a list of 2^23 Numbers, 64 MiB, and ends in
/// `Terminated(MemoryBudget)` under the 64 MiB of the test limits, before it takes a step. Its
/// two loops each charge a step per element: over a buffer of 2^16 bytes it is `Normal` under a
/// budget of 2^17 + 2^16 and ends in `Terminated(StepBudget)` under one of 2^16 + 2^15 (one loop
/// fits, two do not).
#[test]
fn set_from_the_targets_own_buffer_charges_its_list_and_both_loops() {
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "const b = new ArrayBuffer(2 ** 23); new Int8Array(b).set(new Uint8Array(b))"
        ),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    const SCRIPT: &str = "const b = new ArrayBuffer(2 ** 16); \
                          new Int8Array(b).set(new Uint8Array(b)); 'ok'";
    for (steps, expected) in [
        ((1 << 17) + (1 << 16), text("ok")),
        (
            (1 << 16) + (1 << 15),
            Outcome::Terminated(Termination::StepBudget),
        ),
    ] {
        let mut limits = limits();
        limits.steps_per_entry = steps;
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(eval_text(&mut agent, &realm, SCRIPT), expected, "{steps}");
    }
}

/// What the collector must find alive across the script a conversion runs: the object `ToObject`
/// made of a String source, the value a getter of the source answered (an object whose `valueOf`
/// allocates), a BigInt that a conversion made, and a buffer that a `valueOf` shrinks, so that
/// the elements after it are not written and none is read past the end. With a collection at
/// every safe point this holds the target, the wrapper and the values; the write after a
/// conversion reads the buffer's state again.
#[test]
fn set_keeps_the_values_and_the_source_its_conversions_hold_across_collections() {
    answers(
        "function churn() {
           const a = [];
           for (let i = 0; i < 12; i++) a.push({ i, s: 'x' + i });
           return a.length;
         }
         const out = [];
         const ta = new Float64Array(6);
         ta.set('1234', 1);
         ta.set({
           length: 3,
           0: { valueOf() { churn(); return 7; } },
           get 1() { churn(); return { valueOf() { churn(); return 9; } }; },
           2: 5,
         });
         out.push(Array.from(ta).join());
         const big = new BigInt64Array(3);
         big.set([{ valueOf() { churn(); return 5n; } }, '12', 2n ** 64n + 3n]);
         out.push(Array.from(big, String).join());
         const rab = new ArrayBuffer(8, { maxByteLength: 16 });
         const t = new Uint8Array(rab);
         t.set([1, { valueOf() { rab.resize(2); return 9; } }, 3, 4]);
         out.push(t.length, Array.from(t).join());
         out.join(' | ')",
        "7,9,5,3,4,0 | 5,12,3 | 2 | 1,9",
    );
}

/// The clause's overlap and error cases: a source in the target's own buffer is read as it was
/// before the write (a byte copy of the same type and a conversion of another type); a negative
/// offset, an offset or a source too long for the target and an offset of `Infinity` are a
/// `RangeError`; a `this` that is no TypedArray, a source of the other content type and a
/// `null` source are a `TypeError`; the 64-bit integer types copy their bytes; `set` has length
/// 1 and answers `undefined`.
#[test]
fn set_reads_an_overlapping_source_as_it_was_and_throws_the_errors_of_the_clause() {
    answers(
        "const out = [];
         const u8 = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]);
         u8.set(new Uint8Array(u8.buffer, 0, 6), 2);
         out.push(Array.from(u8).join(''));
         const bytes = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]);
         new Int16Array(bytes.buffer).set(new Uint8Array(bytes.buffer, 0, 4));
         out.push(Array.from(bytes).join(''));
         const name = (f) => { try { f(); return 'none'; } catch (e) { return e.name; } };
         const t = new Uint8Array(4);
         out.push(name(() => t.set([1], -1)));
         out.push(name(() => t.set([1, 2], 3)));
         out.push(name(() => t.set([], Infinity)));
         out.push(name(() => t.set(new Uint8Array(5))));
         out.push(name(() => t.set(new BigInt64Array(1))));
         out.push(name(() => t.set(null)));
         out.push(name(() => t.set.call({}, [])));
         out.push(String(new BigUint64Array(1).set(new BigInt64Array([-1n]))));
         const wide = new BigUint64Array(1);
         wide.set(new BigInt64Array([-1n]));
         out.push(String(wide[0]), t.set.length);
         out.join(' ')",
        "12123456 10203040 RangeError RangeError RangeError RangeError TypeError TypeError \
         TypeError undefined 18446744073709551615 1",
    );
}

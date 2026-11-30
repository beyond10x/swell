//! `%TypedArray%.prototype.slice` and `subarray` (`story:typed-array-slice-and-subarray`;
//! ECMA-262 23.2.3.27 and 23.2.3.30): the steps of the byte copy and of the element loop, the
//! forward copy of a result that overlaps its source, and the handles a call that runs script
//! holds. The values are held by the test262 run of the list. Run also with the feature
//! `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Bytes of the buffers of the step tests below: 2^22, one step per 64 bytes is 2^16.
const LONG: &str = "2 ** 22";

/// `slice` copies the bytes of a result of its own type by the 64 bytes
/// (`#sec-%typedarray%.prototype.slice`, the branch of equal types, CopyDataBlockBytes): `new Uint8Array(2 ** 22)`
/// alone is `Normal` under a step budget of 2^16 + 2^15 (its construction charges 2^16 steps, one
/// per 64 bytes), and `new Uint8Array(2 ** 22).slice()` under the same budget ends in
/// `Terminated(StepBudget)` (the result's construction charges 2^16 and the copy 2^16 more).
#[test]
fn slice_of_a_long_typed_array_charges_a_step_per_64_bytes() {
    let mut limits = limits();
    limits.steps_per_entry = (1 << 16) + (1 << 15);
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("new Uint8Array({LONG}).length + ''")
        ),
        text("4194304")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("new Uint8Array({LONG}).slice()")
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A result of another element type is written element by element, one step for each
/// (`#sec-%typedarray%.prototype.slice`, the branch of different types): a Uint8Array of 2^18 elements whose species
/// makes a Float32Array is `slice`d under a step budget of 2^15 (its constructions charge 2^12 and
/// 2^14 steps) and ends in `Terminated(StepBudget)`; the first 2^12 elements of it are `Normal`.
#[test]
fn slice_into_another_element_type_charges_a_step_per_element() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 15;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let setup = "var a = new Uint8Array(2 ** 18); \
        a.constructor = { [Symbol.species]: function (n) { return new Float32Array(n); } }; 'ok'";
    assert_eq!(eval_text(&mut agent, &realm, setup), text("ok"));
    assert_eq!(
        eval_text(&mut agent, &realm, "a.slice(0, 2 ** 12).length + ''"),
        text("4096")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "a.slice()"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A result that is a view of the source's own buffer, behind the source, is written forward
/// byte by byte (`#sec-%typedarray%.prototype.slice`, the branch of equal types): the first byte reaches every
/// byte of the result, as the loop of the clause makes it, and the copy charges one step per 64
/// bytes: under a step budget of 2^14 + 2^12, the buffer of 2^20 bytes is made and a copy of 2^19
/// bytes ends in `Terminated(StepBudget)`.
#[test]
fn slice_into_a_view_behind_its_source_copies_forward_by_the_64_bytes() {
    let mut limits = limits();
    limits.steps_per_entry = (1 << 14) + (1 << 12);
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let small = "var b = new ArrayBuffer(8); var s = new Uint8Array(b, 0, 4); s[0] = 7; s[1] = 8; s[2] = 9; s[3] = 10; \
        s.constructor = { [Symbol.species]: function (n) { return new Uint8Array(b, 1, n); } }; \
        s.slice(); Array.prototype.join.call(new Uint8Array(b))";
    assert_eq!(
        eval_text(&mut agent, &realm, small),
        text("7,7,7,7,7,0,0,0")
    );
    let long = "var c = new ArrayBuffer(2 ** 20); var l = new Uint8Array(c, 0, 2 ** 19); \
        l.constructor = { [Symbol.species]: function (n) { return new Uint8Array(c, 1, n); } }; \
        l.slice()";
    assert_eq!(
        eval_text(&mut agent, &realm, long),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A call that runs script holds its handles and reads the array again after it
/// (`#sec-%typedarray%.prototype.slice`, the steps after the species constructor): a species constructor that makes many
/// objects, and a `valueOf` that shrinks a resizable buffer under the call, leave the result and
/// the new count right, for a Number array, for a BigInt array whose species is the other BigInt
/// type, and for `subarray` of a length-tracking array. With a collection at every safe point
/// each of these handles is read after a collection.
#[test]
fn slice_and_subarray_hold_their_handles_across_script_and_a_collection() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "
        var junk; var join = Function.prototype.call.bind(Array.prototype.join);
        function churn(make) {
            return { [Symbol.species]: function (n) {
                junk = [{}, {}, {}, {}];
                return make(n);
            } };
        }
        var rab = new ArrayBuffer(8, { maxByteLength: 16 });
        var ta = new Uint8Array(rab);
        ta[1] = 2; ta[2] = 3; ta[3] = 4;
        ta.constructor = churn(function (n) { return new Uint8Array(n); });
        var shrink = { valueOf() { rab.resize(4); return 1; } };
        var first = join(ta.slice(shrink, 6));
        var big = new BigInt64Array([-1n, 2n, -3n]);
        big.constructor = churn(function (n) { return new BigUint64Array(n); });
        var second = join(big.slice());
        var rab2 = new ArrayBuffer(8, { maxByteLength: 16 });
        var tracking = new Uint8Array(rab2);
        tracking.constructor = churn(function (n) { return new Uint8Array(rab2, 2); });
        var grow = { valueOf() { rab2.resize(12); return 1; } };
        var third = tracking.subarray(grow).length;
        first + ' ' + second + ' ' + third;";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("2,3,4,0,0 18446744073709551615,2,18446744073709551613 10")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

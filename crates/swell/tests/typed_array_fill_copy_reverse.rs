//! The step charges and the handles of `copyWithin`, `fill` and `reverse` of
//! `%TypedArray.prototype%` (`story:typed-array-fill-copywithin-reverse`; ECMA-262 23.2.3.6,
//! 23.2.3.9 and 23.2.3.25). Their behaviour is held by the test262 part run. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{Agent, AgentState, Realm, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// `reverse` charges one step for each pair it swaps (`#sec-%typedarray%.prototype.reverse`,
/// step 6): under a step budget of 2^20, `new Uint8Array(2 ** 22)` alone is `Normal` (the
/// construction charges 2^16 steps) and `new Uint8Array(2 ** 22).reverse()` ends in
/// `Terminated(StepBudget)` (2^21 pairs).
#[test]
fn reverse_of_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 20;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "'' + new Uint8Array(2 ** 22).length"),
        text("4194304")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 22).reverse()"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The steps the last entry of `agent` charged for `script`, which answers a String.
fn steps_of(agent: &mut Agent<TestHost>, realm: &Realm, script: &str) -> u64 {
    assert!(
        matches!(eval_text(agent, realm, script), Outcome::Normal(_)),
        "{script}"
    );
    agent.last_entry_steps().unwrap()
}

/// Each element `fill` writes, each pair `reverse` swaps and each 64 bytes `copyWithin` moves
/// charge one step, and nothing else grows with the length: the steps of the call on an array
/// of 2^13 elements less those on one of 2^12 are 4096, 2048 and 64.
#[test]
fn the_three_methods_charge_a_step_for_each_element_pair_and_block_of_bytes() {
    const N: u64 = 4096;
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    steps_of(
        &mut agent,
        &realm,
        "var a = new Uint8Array(4096), b = new Uint8Array(8192); 'x'",
    );
    for (call, expected) in [
        ("fill(1)", N),
        ("reverse()", N / 2),
        ("copyWithin(0, 0)", N / 64),
        ("copyWithin(1, 0)", N / 64),
    ] {
        let small = steps_of(&mut agent, &realm, &format!("a.{call}; 'x'"));
        let large = steps_of(&mut agent, &realm, &format!("b.{call}; 'x'"));
        assert_eq!(large - small, expected, "{call}");
    }
}

/// What `fill` and `copyWithin` hold across a conversion that runs script keeps: a `valueOf`
/// that allocates, resizes the buffer under the array or detaches it. `fill` holds the value
/// as the bytes of its conversion, reads the length again, and fills the longest prefix that is
/// still there; a BigInt value made by a `valueOf` is written whole; a `copyWithin` whose
/// argument detaches the buffer is a `TypeError`, and one whose argument shrinks it moves the
/// prefix that is still there. Run with a collection at every safe point.
#[test]
fn a_conversion_that_allocates_and_resizes_keeps_what_fill_and_copy_within_hold() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "
        const log = [];
        const junk = () => { let s = []; for (let i = 0; i < 8; i++) s.push({ i }, 'k' + i); };
        const err = f => { try { f(); return 'none'; } catch (e) { return e.name; } };
        const rab = new ArrayBuffer(16, { maxByteLength: 32 });
        const t = new Uint8Array(rab);
        t.fill({ valueOf() { junk(); rab.resize(8); return 7; } }, 0, 16);
        log.push(t.length + ':' + [...t].join(''));
        rab.resize(16);
        for (let i = 0; i < 16; i++) t[i] = i + 1;
        t.copyWithin(4, 0, { valueOf() { junk(); rab.resize(6); return 4; } });
        log.push(t.length + ':' + [...t].join(','));
        const big = new BigInt64Array(3);
        big.fill({ valueOf() { junk(); return 2n ** 70n + 5n; } }, { valueOf() { junk(); return 1; } });
        log.push([...big].join(','));
        const ab = new ArrayBuffer(16);
        const d = new Uint16Array(ab);
        log.push(err(() => d.fill(1, { valueOf() { junk(); ab.transfer(); return 0; } })));
        const ab2 = new ArrayBuffer(16);
        const e = new Uint16Array(ab2);
        log.push(err(() => e.copyWithin(0, 1, { valueOf() { junk(); ab2.transfer(); return 4; } })));
        log.join('|');
    ";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("8:77777777|6:1,2,3,4,1,2|0,5,5|TypeError|TypeError")
    );
}

/// The bytes the three methods leave: `reverse` swaps whole elements (a Float32 or BigInt64
/// element keeps its bytes in order), `copyWithin` moves an overlapping range as `memmove`
/// does in either direction (`#sec-%typedarray%.prototype.copywithin`, step 8.m), also over a
/// typed array that starts inside its buffer, and `fill` writes its element to each place of
/// the range and answers the array itself.
#[test]
fn reverse_copy_within_and_fill_move_whole_elements_in_the_range_the_clauses_give() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "
        const out = []; const safe = f => { try { return f(); } catch (e) { return e.name + ': ' + e.message; } };
        const show = t => [...t].join(',');
        out.push(safe(() => show(new Float32Array([1.5, -2, 3, 4, 5]).reverse())));
        out.push(safe(() => show(new BigInt64Array([1n, -2n, 3n]).reverse())));
        out.push(safe(() => show(new Uint8Array([1, 2, 3, 4, 5]).copyWithin(1, 0))));
        out.push(safe(() => show(new Uint8Array([1, 2, 3, 4, 5]).copyWithin(0, 1))));
        out.push(safe(() => show(new Uint8Array([1, 2, 3, 4, 5]).copyWithin(-2, -4, -1))));
        const buf = new ArrayBuffer(12);
        const view = new Uint16Array(buf, 2, 4);
        for (let i = 0; i < 4; i++) view[i] = i + 1;
        safe(() => view.copyWithin(1, 0, 3));
        out.push(safe(() => show(view) + '/' + [...new Uint8Array(buf)].join('')));
        const filled = new Int16Array(4);
        out.push(safe(() => String(filled.fill(-2, 1, -1) === filled) + show(filled)));
        out.join('|');
    ";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text(
            "5,4,3,-2,1.5|3,-2,1|1,1,2,3,4|2,3,4,5,5|1,2,3,2,3\
             |1,1,2,3/001010203000|true0,-2,-2,0"
        )
    );
}

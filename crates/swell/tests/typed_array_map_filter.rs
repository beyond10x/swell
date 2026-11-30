//! `%TypedArray%.prototype.map` and `filter` (`story:typed-array-map-and-filter`; ECMA-262
//! 23.2.3.22 and 23.2.3.10): the step charge of their element loops, the memory charge of the
//! room `filter` keeps its values in, the handles they hold across a call into script, the
//! order of the clauses, the species results, callbacks that change the buffer, and the
//! arguments of the callback. Run also with the feature `collect-every-safe-point`. Methods of
//! other stories are not installed on every base, so the scripts that need `join`, `fill` or
//! `set` of `%TypedArray%` get them from `PRE`.
#![cfg(test)]

use crate::support;
use std::cell::Cell;

use support::host::{TestHost, agent_with, limits, realm as new_realm};
use support::script::{Outcome, define_function, eval_text};
use swell::{
    Agent, AgentState, Completion, Cx, HostCall, InterruptHandle, Realm, Termination, Value,
};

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

/// The helpers the scripts use: `join`, `fill` and `set` of the base's `%TypedArray%.prototype`.
const PRE: &str = "var TA = Object.getPrototypeOf(Int8Array.prototype); \
    TA.join = Array.prototype.join; \
    TA.fill = function (v) { for (var i = 0; i < this.length; i++) this[i] = v; return this; }; \
    TA.set = function (a, o) { o = o || 0; for (var i = 0; i < a.length; i++) this[o + i] = a[i]; }; 1";

fn fresh() -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, PRE),
        Outcome::Normal("1".into())
    );
    (agent, realm)
}

/// Each `(script, answer)` is evaluated in one agent; the answer is the text of a String.
fn check(cases: &[(&str, &str)]) {
    let (mut agent, realm) = fresh();
    for (script, answer) in cases {
        assert_eq!(
            eval_text(&mut agent, &realm, script),
            text(answer),
            "{script}"
        );
    }
    assert_eq!(agent.state(), AgentState::Alive);
}

const SPECIES_LOG: &str = "var log = []; var ta = new Uint8Array(2); \
    ta.constructor = { [Symbol.species]: function (n) { log.push('s' + n); return new Uint8Array(n); } };";

/// 23.2.3.22 and 23.2.3.10 steps 1 to 5: `this` is validated, then the callback; `map` makes its
/// result before the first callback, `filter` after the last.
#[test]
fn the_steps_of_map_and_filter_run_in_the_order_of_the_clauses() {
    check(&[
        (
            "try { Uint8Array.prototype.map.call({}, function () { throw new RangeError('cb'); }) } catch (e) { e.constructor.name }",
            "TypeError",
        ),
        (
            "var bad = { get length() { throw new RangeError('len'); } }; \
             try { Uint8Array.prototype.filter.call(bad, 1) } catch (e) { e.constructor.name }",
            "TypeError",
        ),
        (
            &format!(
                "{SPECIES_LOG} try {{ ta.map(1) }} catch (e) {{ log.push(e.constructor.name) }} log.join()"
            ),
            "TypeError",
        ),
        (
            &format!(
                "{SPECIES_LOG} try {{ ta.filter({{}}) }} catch (e) {{ log.push(e.constructor.name) }} log.join()"
            ),
            "TypeError",
        ),
        (
            &format!(
                "{SPECIES_LOG} ta.map(function () {{ log.push('c'); return 1; }}); log.join()"
            ),
            "s2,c,c",
        ),
        (
            &format!(
                "{SPECIES_LOG} ta.filter(function () {{ log.push('c'); return true; }}); log.join()"
            ),
            "c,c,s2",
        ),
        (
            &format!("{SPECIES_LOG} ta.filter(function () {{ return false; }}); log.join()"),
            "s0",
        ),
    ]);
}

/// The result of TypedArraySpeciesCreate: shorter, longer, another element type, another content
/// type, the receiver itself, a view of the receiver's buffer, one the constructor changes.
#[test]
fn the_result_of_the_species_constructor_is_checked_and_filled() {
    check(&[
        (
            "var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: function (n) { return new Uint8Array(n - 1); } }; \
          var r = []; try { ta.map(function () { return 1; }); } catch (e) { r.push(e.constructor.name); } \
          try { ta.filter(function () { return true; }); } catch (e) { r.push(e.constructor.name); } r.join()",
            "TypeError,TypeError",
        ),
        (
            "var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: function (n) { var r = new Uint8Array(n + 2); r.fill(9); return r; } }; \
          ta.map(function () { return 1; }).join() + '|' + ta.filter(function (v, i) { return i != 1; }).join()",
            "1,1,1,9,9|0,0,9,9",
        ),
        (
            "var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: Int8Array }; ta.map(function () { return 200; }).join()",
            "-56,-56,-56",
        ),
        (
            "var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: Float64Array }; ta.map(function () { return 1.5; }).join()",
            "1.5,1.5,1.5",
        ),
        (
            "var ta = new Float32Array([1.5, 2.5]); ta.constructor = { [Symbol.species]: Uint8Array }; ta.filter(function () { return true; }).join()",
            "1,2",
        ),
        (
            "var r = []; var a = new Uint8Array(3); a.constructor = { [Symbol.species]: BigInt64Array }; \
          try { a.map(function () { return 1n; }); } catch (e) { r.push(e.constructor.name); } \
          try { a.filter(function () { return true; }); } catch (e) { r.push(e.constructor.name); } \
          var b = new BigInt64Array(3); b.constructor = { [Symbol.species]: Uint8Array }; \
          try { b.map(function () { return 1; }); } catch (e) { r.push(e.constructor.name); } \
          try { b.filter(function () { return true; }); } catch (e) { r.push(e.constructor.name); } r.join()",
            "TypeError,TypeError,TypeError,TypeError",
        ),
        (
            "var ta = new Uint8Array([1, 2, 3]); ta.constructor = { [Symbol.species]: function () { return ta; } }; \
          var r = ta.map(function (v, i) { return v * 2 + i; }); (r === ta) + ':' + ta.join()",
            "true:2,5,8",
        ),
        (
            "var ta = new Uint8Array([1, 2, 3]); ta.constructor = { [Symbol.species]: function () { return ta; } }; \
          var r = ta.filter(function (v, i) { return i != 1; }); (r === ta) + ':' + ta.join()",
            "true:1,3,3",
        ),
        (
            "var buf = new ArrayBuffer(6); var ta = new Uint8Array(buf, 0, 3); ta.set([1, 2, 3]); \
          ta.constructor = { [Symbol.species]: function () { return new Uint8Array(buf, 1, 3); } }; \
          ta.map(function (v) { return v + 10; }); ta.join() + '|' + new Uint8Array(buf).join()",
            "1,11,21|1,11,21,31,0,0",
        ),
        (
            "var rab = new ArrayBuffer(4, { maxByteLength: 8 }); var ta = new Uint8Array(4); \
          ta.constructor = { [Symbol.species]: function () { var r = new Uint8Array(rab); rab.resize(1); return r; } }; \
          try { ta.map(function () { return 1; }); } catch (e) { e.constructor.name }",
            "TypeError",
        ),
        (
            "var ta = new Uint8Array(4); ta.constructor = { [Symbol.species]: function (n) { var r = new Uint8Array(n); r.buffer.transfer(); return r; } }; \
          try { ta.filter(function () { return true; }); } catch (e) { e.constructor.name }",
            "TypeError",
        ),
        (
            "var ta = new Uint8Array([5, 6, 7]); var seen = []; \
          ta.constructor = { [Symbol.species]: function (n) { ta.buffer.transfer(); return new Uint8Array(n); } }; \
          var r = ta.map(function (v, i) { seen.push(String(v)); return i + 1; }); r.join() + '|' + seen.join()",
            "1,2,3|undefined,undefined,undefined",
        ),
        (
            "var ta = new Uint8Array(2); ta.constructor = { [Symbol.species]: function () { return {}; } }; \
          try { ta.map(function () {}); } catch (e) { e.constructor.name }",
            "TypeError",
        ),
        (
            "var ta = new Uint8Array([1, 2]); var c = 0; ta.constructor = { [Symbol.species]: function () { throw new SyntaxError('q'); } }; \
          try { ta.filter(function () { c++; return true; }); } catch (e) { e.constructor.name + c }",
            "SyntaxError2",
        ),
    ]);
}

/// A callback that changes the buffer: the first length is walked, the rest reads `undefined`,
/// `filter` keeps it when the callback takes it and the copy converts it (23.2.3.10 step 10 and
/// TypedArraySetElement): NaN in a Float array, 0 in an integer array, `TypeError` in a BigInt
/// array. The write of `map` after a shrink or a detach of the result is skipped, no throw.
#[test]
fn a_callback_or_a_conversion_that_changes_a_buffer_follows_the_clauses() {
    check(&[
        (
            "var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Float32Array(rab); ta.set([1, 2]); \
          ta.filter(function (v, i) { if (i == 0) rab.resize(4); return true; }).join()",
            "1,NaN",
        ),
        (
            "var rab = new ArrayBuffer(4, { maxByteLength: 8 }); var ta = new Uint8Array(rab); ta.set([1, 2, 3, 4]); \
          ta.filter(function (v, i) { if (i == 0) rab.resize(2); return true; }).join()",
            "1,2,0,0",
        ),
        (
            "var rab = new ArrayBuffer(32, { maxByteLength: 64 }); var ta = new BigInt64Array(rab); \
          try { ta.filter(function (v, i) { if (i == 0) rab.resize(8); return true; }); } catch (e) { e.constructor.name }",
            "TypeError",
        ),
        (
            "var rab = new ArrayBuffer(32, { maxByteLength: 64 }); var ta = new BigInt64Array(rab); \
          ta.filter(function (v, i) { if (i == 0) rab.resize(8); return v !== undefined; }).join()",
            "0",
        ),
        (
            "var rab = new ArrayBuffer(2, { maxByteLength: 8 }); var ta = new Uint8Array(rab); ta.set([1, 2]); var seen = []; \
          var r = ta.map(function (v, i) { if (i == 0) rab.resize(6); seen.push(v); return v; }); r.length + ':' + seen.join()",
            "2:1,2",
        ),
        (
            "var rab = new ArrayBuffer(4, { maxByteLength: 8 }); var ta = new Uint8Array(rab); ta.set([7, 7, 7, 7]); var seen = []; \
          var r = ta.map(function (v, i) { seen.push(String(v)); if (i == 0) rab.resize(2); return 9; }); r.join() + '|' + seen.join()",
            "9,9,9,9|7,7,undefined,undefined",
        ),
        (
            "var rab = new ArrayBuffer(16, { maxByteLength: 32 }); var ta = new BigInt64Array(rab); \
          ta.map(function (v, i) { if (i == 0) rab.resize(8); return 1n; }).join()",
            "1,1",
        ),
        (
            "var rab = new ArrayBuffer(4, { maxByteLength: 8 }); var ta = new Uint8Array(4); \
          ta.constructor = { [Symbol.species]: function () { return new Uint8Array(rab); } }; \
          var r = ta.map(function (v, i) { if (i == 1) rab.resize(2); return 9; }); r.length + ':' + new Uint8Array(rab).join()",
            "2:9,9",
        ),
        (
            "var res; var ta = new Uint8Array(4); ta.constructor = { [Symbol.species]: function (n) { res = new Uint8Array(n); return res; } }; \
          var r = ta.map(function (v, i) { if (i == 1) res.buffer.transfer(); return 9; }); r.length + ':' + r.byteLength",
            "0:0",
        ),
        (
            "var res; var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: function (n) { res = new Uint8Array(n); return res; } }; \
          try { ta.map(function (v, i) { return i == 1 ? { valueOf() { throw new RangeError('x'); } } : 5; }); } catch (e) { e.constructor.name + ':' + res.join() }",
            "RangeError:5,0,0",
        ),
        (
            "var res; var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: function (n) { res = new Uint8Array(n); return res; } }; \
          var r = ta.map(function (v, i) { return i == 1 ? { valueOf() { res.buffer.transfer(); return 7; } } : 5; }); r.length + ':' + r.byteLength",
            "0:0",
        ),
        (
            "var rab = new ArrayBuffer(4, { maxByteLength: 8 }); var ta = new Uint8Array(4); \
          ta.constructor = { [Symbol.species]: function () { return new Uint8Array(rab); } }; \
          var r = ta.map(function (v, i) { return i == 1 ? { valueOf() { rab.resize(1); return 7; } } : 5; }); r.length + ':' + new Uint8Array(rab).join()",
            "1:5",
        ),
        (
            "var res; var ta = new Uint8Array(3); ta.constructor = { [Symbol.species]: function (n) { res = new Uint8Array(n); return res; } }; \
          try { ta.map(function (v, i) { return i == 2 ? 1n : 5; }); } catch (e) { e.constructor.name + ':' + res.join() }",
            "TypeError:5,5,0",
        ),
        (
            "var res; var ta = new BigInt64Array(3); ta.constructor = { [Symbol.species]: function (n) { res = new BigInt64Array(n); return res; } }; \
          try { ta.map(function (v, i) { return i == 2 ? 1 : 5n; }); } catch (e) { e.constructor.name + ':' + res.join() }",
            "TypeError:5,5,0",
        ),
        (
            "var rab = new ArrayBuffer(4, { maxByteLength: 8 }); var ta = new Uint8Array(rab); ta.set([1, 2, 3, 4]); var seen = []; \
          ta.constructor = { [Symbol.species]: function (n) { rab.resize(2); return new Uint8Array(n); } }; \
          var r = ta.map(function (v) { seen.push(String(v)); return 1; }); r.length + ':' + seen.join()",
            "4:1,2,undefined,undefined",
        ),
    ]);
}

/// The callback, `thisArg` and `this` are held across a collection: callbacks of every kind.
#[test]
fn callbacks_of_every_kind_under_collection() {
    check(&[(
        "function churn() { var j = []; for (var k = 0; k < 8; k++) j.push({ k: k, s: 'x' + k }); return j; } \
          var ta = new BigInt64Array([1n, 2n, 3n, 4n]); \
          var f = function (a, v) { churn(); return v * a; }.bind(null, 3n); \
          var p = new Proxy(function () { return 0n; }, { apply(t, th, a) { churn(); return a[0] * 2n; } }); \
          var q = new Proxy(function () { return 0; }, { apply(t, th, a) { churn(); return a[0] > 2n; } }); \
          ta.map(f).join() + '|' + ta.map(p).join() + '|' + ta.filter(q).join() + '|' + \
          Reflect.apply(BigInt64Array.prototype.__proto__.map, ta, [function (v) { churn(); return v + 1n; }]).join() + '|' + \
          Reflect.apply(BigInt64Array.prototype.__proto__.filter, ta, [function (v) { churn(); return v < 3n; }]).join() + '|' + \
          ta.filter(function (v) { return this.keep.has(v); }, { keep: new Set([2n, 4n]) }).join()",
        "3,6,9,12|2,4,6,8|3,4|2,3,4,5|1,2|2,4",
    )]);
}

fn nothing(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::Undefined)
}

/// A host function that allocates (a String, which keeps what it holds) and answers it.
fn make_string(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    let a = cx.new_string("text")?;
    let _b = cx.new_string("kept")?;
    Ok(Value::String(a))
}

thread_local! {
    static HANDLE: Cell<Option<InterruptHandle>> = const { Cell::new(None) };
}

fn interrupt_now(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    HANDLE.with(|slot| {
        if let Some(handle) = slot.take() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// A host function as a callback, and a callback that calls host functions.
#[test]
fn host_functions_as_callbacks_and_in_callbacks() {
    let (mut agent, realm) = fresh();
    define_function(&mut agent, &realm, "nothing", 0, nothing, false);
    define_function(&mut agent, &realm, "makeString", 0, make_string, false);
    let script = "var ta = new BigInt64Array([1n, 2n, 3n, 4n]); \
        var a = ta.map(function (v) { makeString(); nothing(); return v + 1n; }).join(); \
        var b = ta.filter(function (v) { makeString(); return v > 2n; }).join(); \
        var c = ta.filter(nothing).length; \
        var d = ta.filter(function (v) { return makeString() === 'text' && v < 2n; }).join(); \
        a + '|' + b + '|' + c + '|' + d";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("2,3,4,5|3,4|0|1")
    );
}

/// The kept slots of `filter` stay in one run when the callback keeps and releases: nested
/// `filter`, `map`, `Array.prototype.sort` with a comparator and `JSON.stringify` to depth 50, on
/// the same and on another typed array, and a callback that throws at the n-th element.
#[test]
fn the_kept_stack_stays_in_one_run_nested_a() {
    kept_stack(0..3, false);
}

/// The second half of the nested kinds, and the throw at each element.
#[test]
fn the_kept_stack_stays_in_one_run_nested_b() {
    kept_stack(3..6, true);
}

fn kept_stack(kinds_run: std::ops::Range<usize>, throws: bool) {
    let (mut agent, realm) = fresh();
    let setup = "var big = new BigInt64Array([1n, 2n, 3n, 4n, 5n, 6n]); var other = new BigInt64Array([10n, 11n, 12n]); \
        function model(a) { var r = []; for (var i = 0; i < a.length; i++) if (a[i] % 2n === 0n) r.push(a[i]); return r.join(); } \
        var depth = 50; \
        var kinds = [ \
          function (d) { return big.filter(function (v, i) { if (i === 0 && d > 0) nest(d - 1); return v % 2n === 0n; }); }, \
          function (d) { return big.filter(function (v, i) { if (i === 2 && d > 0) other.map(function (w, j) { if (j === 0) nest(d - 1); return w; }); return v % 2n === 0n; }); }, \
          function (d) { var once = true; return big.filter(function (v, i) { if (i === 1 && d > 0) [3, 2, 1].sort(function (a, b) { if (once) { once = false; nest(d - 1); } return a - b; }); return v % 2n === 0n; }); }, \
          function (d) { return big.filter(function (v, i) { if (i === 5 && d > 0) JSON.stringify({ toJSON: function () { nest(d - 1); return 1; } }); return v % 2n === 0n; }); }, \
          function (d) { return big.filter(function (v, i) { if (i === 0 && d > 0) { try { other.filter(function (w) { if (w === 10n) nest(d - 1); throw new RangeError('x'); }); } catch (e) {} } return v % 2n === 0n; }); }, \
          function (d) { return other.filter(function (v, i) { if (i === 0 && d > 0) big.filter(function (w, j) { if (j === 3) nest(d - 1); return w % 2n === 0n; }); return true; }); }, \
        ]; \
        var which = 0; \
        function nest(d) { return kinds[which](d); } 1";
    assert_eq!(
        eval_text(&mut agent, &realm, setup),
        Outcome::Normal("1".into())
    );
    for which in kinds_run {
        let script = format!(
            "which = {which}; var r = nest(depth); var again = big.filter(function (v) {{ return v % 2n === 0n; }}); \
             (which === 5 ? r.join() === '10,11,12' : r.join() === model(big)) + ':' + again.join() + ':' + model(big)"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            text("true:2,4,6:2,4,6"),
            "kind {which}"
        );
    }
    // A callback that throws at the n-th element; the next filter answers as the model.
    for n in 0..(if throws { 6 } else { 0 }) {
        let script = format!(
            "var seen = 0; var thrown; try {{ big.filter(function (v) {{ if (seen++ === {n}) throw new RangeError('z'); return true; }}); }} \
             catch (e) {{ thrown = e.constructor.name + seen; }} \
             thrown + ':' + big.filter(function (v) {{ return v % 2n === 0n; }}).join()"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            text(&format!("RangeError{}:2,4,6", n + 1))
        );
    }
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Heap bytes after two collections: the reading.
fn settled(agent: &mut Agent<TestHost>) -> (u64, u64) {
    agent.collect().unwrap();
    agent.collect().unwrap();
    (agent.live_bytes().unwrap(), agent.heap_bytes().unwrap())
}

/// Rounds of `filter` and `map` of every ending (taken, rejected, a throw, a termination of the
/// walk), 60 calls of each kind in the default mode and 30 with a collection at every safe point,
/// twice, leave `live_bytes()` where it was after the first pass: nothing stays on the kept
/// stack, nothing stays charged. `heap_bytes()` is printed and not compared: the second pass grew
/// an arena the first had not (by 57,344 bytes) at 519 places with no host function of `task
/// test-realm-sizes`, and the arenas keep their capacity; a value kept or a charge left behind is
/// in the live reading. Then six runs of `filter` and `map` calls of a new agent reuse their slots
/// (`support::host::assert_the_runs_reuse_their_slots`).
#[test]
fn the_heap_after_many_calls_is_where_it_was() {
    let mut limits = limits();
    let (calls, ends, shift) = if cfg!(feature = "collect-every-safe-point") {
        (30, 1, 12)
    } else {
        (60, 10, 14)
    };
    limits.steps_per_entry = 1 << shift;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
    define_function(&mut agent, &realm, "interruptNow", 0, interrupt_now, false);
    let setup = "var big = new BigInt64Array(16); for (var i = 0; i < 16; i++) big[i] = BigInt(i) * 1000003n; \
        var long = new Uint8Array(1 << SHIFT); var ok = 0; 1".replace("SHIFT", &shift.to_string());
    assert_eq!(
        eval_text(&mut agent, &realm, &setup),
        Outcome::Normal("1".into())
    );
    let round = |agent: &mut Agent<TestHost>, n: usize| {
        for _ in 0..n / 5 {
            let script = "for (var c = 0; c < 5; c++) { \
               var r = big.filter(function (v) { return v % 2n === 0n; }); ok += r.length; \
               var m = big.map(function (v) { return v + 1n; }); ok += m.length; \
               try { big.filter(function (v, i) { if (i === 7) throw new RangeError('z'); return true; }); } catch (e) { ok++; } \
               try { big.map(function (v, i) { if (i === 3) throw new RangeError('z'); return v; }); } catch (e) { ok++; } \
             } r = m = undefined; ok";
            assert!(matches!(
                eval_text(agent, &realm, script),
                Outcome::Normal(_)
            ));
        }
    };
    let mut before = (0, 0);
    for pass in 0..2 {
        round(&mut agent, calls);
        for _ in 0..ends {
            assert_eq!(
                eval_text(
                    &mut agent,
                    &realm,
                    "long.filter(function () { return true; })"
                ),
                Outcome::Terminated(Termination::StepBudget)
            );
            assert_eq!(
                eval_text(&mut agent, &realm, "long.map(function (x) { return x; })"),
                Outcome::Terminated(Termination::StepBudget)
            );
            HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
            assert_eq!(
                eval_text(
                    &mut agent,
                    &realm,
                    "big.filter(function (v, i) { if (i === 5) interruptNow(); return true; })"
                ),
                Outcome::Terminated(Termination::Interrupted)
            );
            assert_eq!(agent.state(), AgentState::Alive);
            assert_eq!(
                eval_text(
                    &mut agent,
                    &realm,
                    "Array.prototype.join.call(big.filter(function (v) { return v < 5000000n; }))"
                ),
                text("0,1000003,2000006,3000009,4000012")
            );
        }
        let now = settled(&mut agent);
        eprintln!("pass {pass}: (live, heap) {now:?}");
        if pass == 0 {
            before = now;
        }
        if pass == 1 {
            assert_eq!(
                now.0, before.0,
                "live bytes after the calls and the terminations: (live, heap) {now:?} against \
                 {before:?}"
            );
        }
    }
    // The calls reuse the slots the calls before them freed: six runs of `filter` and `map`
    // calls, a collection after each, read the same `heap_bytes()` after the third and the
    // sixth. A heap that frees a slot and never hands it out again grows an arena every few
    // runs, which the live readings above leave out. A new agent runs them: the arenas the
    // passes above grew have room for six runs of slots never used. The collect mode makes 4 calls
    // of each a run: one makes too few records for six runs to pass the room of an arena.
    let reuse = if cfg!(feature = "collect-every-safe-point") {
        4
    } else {
        20
    };
    let mut agent = agent_with(self::limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "var small = new Uint8Array(64); 1"),
        Outcome::Normal("1".into())
    );
    support::host::assert_the_runs_reuse_their_slots(&mut agent, "filter and map", |agent| {
        for _ in 0..reuse {
            assert_eq!(
                eval_text(
                    agent,
                    &realm,
                    "small.filter(function (v) { return true; }).length + \
                     small.map(function (v) { return v + 1; }).length"
                ),
                Outcome::Normal("128".into())
            );
        }
    });
}

/// The test of the charge `filter` makes for the room of each value it takes (`reserve_kept`
/// before the value is kept): a `filter` that takes every element of a long array (8,192
/// elements) under a memory budget of 30,000 bytes above the array ends in `Terminated(
/// MemoryBudget)`, with the agent alive and the budget given back. With the charge removed the
/// kept stack grows uncharged and the call answers.
///
/// The setup of the probe and of the agent also makes, as garbage, the records of the control
/// with no `filter` (the source array, a copy of two elements by `slice`, its text and a
/// function): the control after the termination then takes the slots they freed, where a first
/// run of it needed a growth of an arena the realm leaves full (at 7, 8 and 9 host functions of
/// `task test-realm-sizes`) that the room the filter used up no longer held. No `filter` runs
/// before the measured one, so a charge its first call makes and leaves is in the reading after
/// it.
#[test]
fn filter_charges_the_room_of_the_values_it_takes_to_the_memory_budget() {
    let array = "var ta = new Uint8Array(1 << 13); \
                 Array.prototype.join.call(new Uint8Array([1, 2, 3]).slice(1)); (function (v) { return v > 1; }); 1";
    let (mut probe, probe_realm) = {
        let mut agent = agent_with(limits()).unwrap();
        let realm = new_realm(&mut agent);
        (agent, realm)
    };
    assert_eq!(
        eval_text(&mut probe, &probe_realm, array),
        Outcome::Normal("1".into())
    );
    let reading = settled(&mut probe).1;
    let mut small = limits();
    small.memory_bytes = reading + 30_000;
    let mut agent = agent_with(small).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, array),
        Outcome::Normal("1".into())
    );
    let before = settled(&mut agent).1;
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "ta.filter(function () { return true; })"
        ),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(settled(&mut agent).1, before, "the room is given back");
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Array.prototype.join.call(new Uint8Array([1, 2, 3]).filter(function (v) { return v > 1; }))"
        ),
        text("2,3")
    );
}

/// The same with the elements fresh BigInts, which each charge a record of their own. The setup
/// makes the records of the control as garbage with no `filter`, as in the test above (red at 7
/// and 8 host functions without them), BigInt records of the values the callback reads included.
#[test]
fn a_long_bigint_array_filtered_ends_in_the_memory_budget() {
    let array = "var ta = new BigInt64Array(1 << 9); for (var i = 0; i < ta.length; i++) ta[i] = 1152921504606846976n; \
                 Array.prototype.join.call(new BigInt64Array([1n, 2n]).slice(1)); [BigInt(1), BigInt(2), BigInt(3)]; \
                 (function (v) { return v > 1n; }); 1";
    let mut generous = limits();
    generous.steps_per_entry = 1 << 20;
    let mut probe = agent_with(generous).unwrap();
    let probe_realm = new_realm(&mut probe);
    assert_eq!(
        eval_text(&mut probe, &probe_realm, array),
        Outcome::Normal("1".into())
    );
    let reading = settled(&mut probe).1;
    let mut small = generous;
    small.memory_bytes = reading + 20_000;
    let mut agent = agent_with(small).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, array),
        Outcome::Normal("1".into())
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "ta.filter(function () { return true; })"
        ),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Array.prototype.join.call(new BigInt64Array([1n, 2n]).filter(function (v) { return v > 1n; }))"
        ),
        text("2")
    );
}

/// 23.2.3.10 and 23.2.3.22 arguments: `thisArg`, the index and the receiver, in strict and
/// sloppy callbacks.
#[test]
fn the_callback_gets_this_arg_the_value_the_index_and_the_receiver() {
    check(&[
        (
            "var ta = new Uint8Array([4, 5]); var t = {}; var log = []; \
          ta.map(function (v, i, o) { log.push(this === t, v, i, o === ta, arguments.length); return 0; }, t); \
          ta.filter(function (v, i, o) { log.push(this === t, v, i, o === ta, arguments.length); return 0; }, t); log.join()",
            "true,4,0,true,3,true,5,1,true,3,true,4,0,true,3,true,5,1,true,3",
        ),
        (
            "var ta = new Uint8Array([4]); var r = []; \
          ta.map(function () { 'use strict'; r.push(this === undefined); }); \
          ta.filter(function () { r.push(this === globalThis); }); \
          ta.map(function () { 'use strict'; r.push(typeof this); }, 5); r.join()",
            "true,true,number",
        ),
        (
            "var ta = new Uint8Array([1, 2, 3]); ta.map(function (v) { return v + 1; }) instanceof Uint8Array && \
          ta.filter(function (v) { return v > 1; }).buffer !== ta.buffer ? 'fresh' : 'shared'",
            "fresh",
        ),
    ]);
}

/// 23.2.3.10 / 23.2.3.22 properties: length 1, the name, no `prototype`, not a constructor, the
/// attributes of the property, and the own keys of `%TypedArray%.prototype` this unit adds (each
/// name once, `filter` before `map`, before the symbol keys).
#[test]
fn the_functions_have_the_shape_the_spec_gives() {
    check(&[
        (
            "var P = Object.getPrototypeOf(Int8Array.prototype); var o = []; \
          for (var n of ['map', 'filter']) { var f = P[n]; var d = Object.getOwnPropertyDescriptor(P, n); \
            var l = Object.getOwnPropertyDescriptor(f, 'length'); var m = Object.getOwnPropertyDescriptor(f, 'name'); \
            o.push(n, f.length, f.name, Object.hasOwn(f, 'prototype'), d.writable, d.enumerable, d.configurable, \
                   l.writable, l.enumerable, l.configurable, m.writable, m.enumerable, m.configurable, \
                   Object.getPrototypeOf(f) === Function.prototype); \
            try { new f(); } catch (e) { o.push(e.constructor.name); } \
            try { Reflect.construct(function () {}, [], f); } catch (e) { o.push(e.constructor.name); } } o.join()",
            "map,1,map,false,true,false,true,false,false,true,false,false,true,true,TypeError,TypeError,filter,1,filter,false,true,false,true,false,false,true,false,false,true,true,TypeError,TypeError",
        ),
        (
            "var P = Object.getPrototypeOf(Int8Array.prototype); var all = Reflect.ownKeys(P); all.filter(function (k) { return k === 'map' || k === 'filter'; }).join() + '|' + (all.indexOf('map') < all.findIndex(function (k) { return typeof k === 'symbol'; }))",
            "filter,map|true",
        ),
        (
            "var P = Object.getPrototypeOf(Int8Array.prototype); var r = []; \
          for (var n of ['map', 'filter']) { try { P[n].call(new DataView(new ArrayBuffer(1)), function () {}); } catch (e) { r.push(e.constructor.name); } \
            try { P[n].call([], function () {}); } catch (e) { r.push(e.constructor.name); } \
            try { P[n].call(undefined, function () {}); } catch (e) { r.push(e.constructor.name); } \
            var d = new Uint8Array(2); d.buffer.transfer(); try { P[n].call(d, function () {}); } catch (e) { r.push(e.constructor.name); } } r.join()",
            "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError",
        ),
    ]);
}

/// SpeciesConstructor over the receiver's `constructor`: a subclass, `undefined` and `null`
/// species (the default), a species that is no constructor, a `constructor` that is no object.
#[test]
fn the_species_constructor_is_looked_up_on_the_receiver() {
    check(&[
        (
            "class X extends Uint8Array {} var x = new X(3); var m = x.map(function () { return 1; }); var f = x.filter(function () { return true; }); \
          (m instanceof X) + ',' + (f instanceof X) + ',' + m.length + ',' + f.length",
            "true,true,3,3",
        ),
        (
            "var t = new Uint8Array(1); var r = []; \
          t.constructor = undefined; r.push(t.map(function () { return 1; }).constructor.name); \
          t.constructor = { [Symbol.species]: null }; r.push(t.filter(function () { return true; }).constructor.name); \
          t.constructor = 1; try { t.map(function () { return 1; }); } catch (e) { r.push(e.constructor.name); } \
          t.constructor = { [Symbol.species]: Math.max }; try { t.filter(function () { return true; }); } catch (e) { r.push(e.constructor.name); } \
          t.constructor = { [Symbol.species]: 1 }; try { t.map(function () { return 1; }); } catch (e) { r.push(e.constructor.name); } r.join()",
            "Uint8Array,Uint8Array,TypeError,TypeError,TypeError",
        ),
        (
            "var t = new Uint8Array([1, 2, 3]); var seen = []; \
          t.constructor = { [Symbol.species]: function (n) { seen.push(arguments.length + ':' + n + ':' + (new.target === undefined)); return new Uint8Array(n); } }; \
          t.map(function (v) { return v; }); t.filter(function (v) { return v > 1; }); seen.join()",
            "1:3:false,1:2:false",
        ),
    ]);
}

/// Empty and all-rejected results, and the length-0 species call.
#[test]
fn empty_and_all_rejected_results() {
    check(&[
        (
            "var r = new BigInt64Array([1n, 2n]).filter(function () { return false; }); r.length + ':' + (r instanceof BigInt64Array)",
            "0:true",
        ),
        (
            "new Uint8Array(0).filter(function () { return true; }).length + ':' + new Uint8Array(0).map(function () { return 1; }).length",
            "0:0",
        ),
    ]);
}

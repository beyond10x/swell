//! `%TypedArray%.from` and `%TypedArray%.of` (`story:typed-array-from-and-of`; ECMA-262 23.2.2,
//! `#sec-%typedarray%.from`, `#sec-%typedarray%.of`): the steps of the clauses in their order and
//! for every kind of source, constructor and conversion; the element loops charge a step for each
//! element; the list `from` collects from an iterable is charged to the memory budget by its
//! capacity; what the methods hold across a mapper or a conversion that runs script is kept for
//! the collector; every way out gives the room back. Run also with the feature
//! `collect-every-safe-point`.
//!
//! The counts of the memory budgets and of the nesting are lower with a collection at every safe
//! point, where each safe point walks the heap.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm, realm_room, stack_with_room};
use support::script::{Outcome, eval_text, parse};
use support::stack::{on_bounded_stack, test_path};
use swell::{AgentState, Termination};

const PRELUDE: &str = r#"
    const log = [];
    const E = (f) => { try { const v = f(); return ArrayBuffer.isView(v) ? Array.from(v).join() : String(v); } catch (e) { return 'throws ' + (e && e.name); } };
    const TA = Object.getPrototypeOf(Int8Array);
    const A = (t) => Array.from(t).join();
"#;

fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

fn wrap(body: &str) -> String {
    format!("(function () {{ {PRELUDE} {body} }})()")
}

/// Each case is its own script in one agent; every mismatch is reported at once.
fn table(cases: &[(&str, &str, &str)]) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let mut bad = Vec::new();
    for (name, body, expected) in cases {
        let got = eval_text(&mut agent, &realm, &wrap(body));
        if got != text(expected) {
            bad.push(format!("{name}:\n   got  {got:?}\n   want {expected:?}"));
        }
        if agent.state() != AgentState::Alive {
            bad.push(format!("{name}: agent is {:?}", agent.state()));
            break;
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn from_checks_this_then_the_mapper_then_reads_the_iterator_method() {
    let eight_type = ["throws TypeError"; 8].join("|");
    table(&[
        (
            "this is no constructor, before the mapper and @@iterator",
            r#"
            const seen = [];
            const src = { get [Symbol.iterator]() { seen.push('iter'); return undefined; }, length: 0 };
            const bad = [undefined, null, 1, 'x', {}, () => 1, Math.max, Symbol.iterator];
            const r = bad.map((t) => E(() => TA.from.call(t, src, { get call() { seen.push('m'); } })));
            const q = bad.map((t) => E(() => TA.of.call(t, { valueOf() { seen.push('v'); return 1; } })));
            return r.join('|') + '#' + q.join('|') + '#' + seen.length;"#,
            &format!("{eight_type}#{eight_type}#0"),
        ),
        (
            "a mapper that is not callable throws before @@iterator is read",
            r#"
            const seen = [];
            const src = { get [Symbol.iterator]() { seen.push('iter'); return undefined; }, length: 0 };
            return [E(() => Int8Array.from(src, 5)), E(() => Int8Array.from(src, {})), E(() => Int8Array.from(src, null)),
                    E(() => Int8Array.from(src, undefined)), seen.length].join('|');"#,
            "throws TypeError|throws TypeError|throws TypeError||1",
        ),
        (
            "@@iterator undefined, null, not callable, a getter that throws",
            r#"
            const k = (v) => ({ [Symbol.iterator]: v, length: 2, 0: 4, 1: 5 });
            return [E(() => A(Int8Array.from(k(undefined)))), E(() => A(Int8Array.from(k(null)))),
                    E(() => Int8Array.from(k(5))), E(() => Int8Array.from(k({}))),
                    E(() => Int8Array.from({ get [Symbol.iterator]() { throw new RangeError('g'); } }))].join('|');"#,
            "4,5|4,5|throws TypeError|throws TypeError|throws RangeError",
        ),
        (
            "primitive sources",
            r#"
            return [E(() => Int8Array.from(undefined)), E(() => Int8Array.from(null)), E(() => A(Int8Array.from(5))),
                    E(() => A(Int8Array.from('123'))), E(() => A(Int8Array.from(Symbol('s')))),
                    E(() => A(Int8Array.from(1n))), E(() => A(Int8Array.from(true)))].join('|');"#,
            "throws TypeError|throws TypeError||1,2,3|||",
        ),
    ]);
}

#[test]
fn from_over_an_iterable_reads_every_result_before_it_makes_the_array() {
    table(&[
        (
            "the whole iterator is read before the constructor, which is called once with the length",
            r#"
            const src = {
              get [Symbol.iterator]() { log.push('get@@iterator'); return function () {
                log.push('call@@iterator'); let i = 0;
                return { get next() { log.push('get next'); return function () { log.push('next' + i);
                  return { get done() { log.push('done' + i); return i >= 2; }, get value() { log.push('value' + i); return i++ * 10; } }; }; },
                  return() { log.push('RETURN'); return {}; } }; }; }
            };
            class C extends Int8Array { constructor(...a) { log.push('ctor(' + a.length + ':' + a[0] + ')'); super(...a); } }
            const r = C.from(src, function (v, k) { log.push('map(' + v + ',' + typeof k + k + ',' + arguments.length + ')'); return v + 1; });
            log.push(A(r)); log.push(r instanceof C);
            return log.join(' ');"#,
            "get@@iterator call@@iterator get next next0 done0 value0 next1 done1 value1 next2 done2 ctor(1:2) map(0,number0,2) map(10,number1,2) 1,11 true",
        ),
        (
            "next throws, answers a non-object, done or value getters throw: no return call",
            r#"
            const mk = (next) => ({ [Symbol.iterator]() { return { next, return() { log.push('RETURN'); return {}; } }; } });
            const out = [
              E(() => Int8Array.from(mk(() => { throw new RangeError('n'); }))),
              E(() => Int8Array.from(mk(() => 1))),
              E(() => Int8Array.from(mk(() => ({ get done() { throw new EvalError('d'); } })))),
              E(() => Int8Array.from(mk(() => ({ done: false, get value() { throw new URIError('v'); } })))),
              E(() => Int8Array.from(mk(() => ({ done: true })), () => { log.push('mapped'); })),
            ];
            return out.join('|') + '#' + log.join();"#,
            "throws RangeError|throws TypeError|throws EvalError|throws URIError|#",
        ),
        (
            "a mapper that throws at the third element: no return call, two written",
            r#"
            let T;
            class C extends Int8Array { constructor(n) { super(n); T = this; } }
            const it = { [Symbol.iterator]() { let i = 0; return { next() { return { done: i >= 5, value: i++ }; }, return() { log.push('RETURN'); return {}; } }; } };
            const r = E(() => C.from(it, (v, k) => { if (k === 2) throw new SyntaxError('m'); return v + 10; }));
            return r + '#' + A(T) + '#' + log.join();"#,
            "throws SyntaxError#10,11,0,0,0#",
        ),
        (
            "mapper arguments and this, with and without thisArg",
            r#"
            const thisArg = {}; const seen = [];
            Int8Array.from([5, 6], function () { 'use strict'; seen.push(this === undefined ? 'u' : this === thisArg ? 'T' : 'o'); seen.push(arguments.length + ':' + typeof arguments[1]); return 0; });
            Int8Array.from([5, 6], function () { 'use strict'; seen.push(this === thisArg ? 'T' : 'o'); return 0; }, thisArg);
            Int8Array.from([5], function () { seen.push(this === globalThis ? 'G' : 'o'); return 0; });
            Int8Array.from({ length: 2, 0: 1, 1: 2 }, function () { 'use strict'; seen.push(this === thisArg ? 'T' : 'o'); seen.push(arguments.length); return 0; }, thisArg);
            return seen.join();"#,
            "u,2:number,u,2:number,T,T,G,T,2,T,2",
        ),
        (
            "the argument values the mapper sees on both paths",
            r#"
            const seen = [];
            Int8Array.from(['a', 'b'], (v, k) => { seen.push(v + k); return 0; });
            Int8Array.from({ length: 2, 0: 'c', 1: 'd' }, (v, k) => { seen.push(v + k); return 0; });
            return seen.join();"#,
            "a0,b1,c0,d1",
        ),
    ]);
}

#[test]
fn from_over_an_array_like_reads_the_length_before_the_constructor() {
    table(&[
        (
            "length once, before the constructor; Get, mapper, write for each index; no has",
            r#"
            const target = { length: 2, 0: 5, 1: 6 };
            const p = new Proxy(target, {
              get(t, k, r) { log.push('get ' + String(k)); return Reflect.get(t, k, r); },
              has(t, k) { log.push('has ' + String(k)); return Reflect.has(t, k); },
              ownKeys(t) { log.push('ownKeys'); return Reflect.ownKeys(t); },
            });
            class C extends Int8Array { constructor(n) { log.push('ctor(' + n + ')'); super(n); } }
            const r = C.from(p, (v, k) => { log.push('map(' + v + ',' + k + ')'); return v + 1; });
            return log.join() + '#' + A(r);"#,
            "get Symbol(Symbol.iterator),get length,ctor(2),get 0,map(5,0),get 1,map(6,1)#6,7",
        ),
        (
            "lengths: String, negative, NaN, hole, fractional, Infinity-ish",
            r#"
            return [A(Int8Array.from({ length: '2', 0: 1, 1: 2 })), A(Int8Array.from({ length: -1, 0: 1 })), A(Int8Array.from({ length: NaN, 0: 1 })),
                    A(Int8Array.from({ length: 3, 1: 7 })), A(Int8Array.from({ length: 2.9, 0: 1, 1: 2, 2: 3 })),
                    A(Int8Array.from({ length: { valueOf() { return 1; } }, 0: 8, 1: 9 }))].join('|');"#,
            "1,2|||0,7,0|1,2|8",
        ),
        (
            "a length above 2^32 is a RangeError of the concrete constructor before any index Get",
            r#"
            const get0 = { get 0() { log.push('get0'); return 0; } };
            const out = [E(() => Int8Array.from(Object.defineProperty({ length: 2 ** 32 + 1 }, 0, Object.getOwnPropertyDescriptor(get0, 0)))),
                         E(() => Float64Array.from(Object.defineProperty({ length: 2 ** 53 + 10 }, 0, Object.getOwnPropertyDescriptor(get0, 0))))];
            return out.join('|') + '#' + log.join();"#,
            "throws RangeError|throws RangeError#",
        ),
        (
            "a Proxy over an iterable is walked by @@iterator",
            r#"
            const p = new Proxy([3, 4], { get(t, k, r) { log.push(String(k)); return Reflect.get(t, k, r); } });
            const r = Int8Array.from(p);
            return A(r) + '#' + log.join();"#,
            "3,4#Symbol(Symbol.iterator),length,0,length,1,length",
        ),
        (
            "a getter of an index that throws at the second index; the first written",
            r#"
            let T;
            class C extends Int8Array { constructor(n) { super(n); T = this; } }
            const src = { length: 3, 0: 4, get 1() { throw new TypeError('g1'); }, get 2() { log.push('get2'); return 1; } };
            return E(() => C.from(src)) + '#' + A(T) + '#' + log.join();"#,
            "throws TypeError#4,0,0#",
        ),
    ]);
}

#[test]
fn constructors_of_the_script_and_the_conversions_of_of() {
    table(&[
        (
            "a constructor of the script's own: shorter, longer, other type, non-typed, detached, tracking",
            r#"
            const rab = new ArrayBuffer(4, { maxByteLength: 8 });
            const F = {
              shorter: function (n) { return new Int8Array(n - 1); },
              longer: function (n) { const a = new Int8Array(n + 2); a[n] = 9; a[n + 1] = 9; return a; },
              f64: function (n) { return new Float64Array(n); },
              big: function (n) { return new BigInt64Array(n); },
              plain: function () { return { length: 9 }; },
              detached: function (n) { const a = new Int8Array(n); a.buffer.transfer(); return a; },
              tracking: function () { return new Int8Array(rab); },
              logged: function () { log.push('ctor' + arguments.length + ':' + arguments[0]); return new Int8Array(arguments[0]); },
            };
            const out = [];
            out.push(E(() => TA.from.call(F.shorter, [1, 2, 3])));
            out.push(E(() => TA.from.call(F.longer, [1, 2])));
            out.push(E(() => TA.from.call(F.f64, [1.5, 2.5], (v) => { return v; })));
            out.push(E(() => TA.from.call(F.big, [1, 2], (v) => { log.push('m' + v); return v; })) + log.splice(0).join());
            out.push(E(() => TA.from.call(F.plain, [1])));
            out.push(E(() => TA.from.call(F.detached, [1])));
            out.push(E(() => TA.from.call(F.tracking, [1, 2, 3])));
            out.push(E(() => TA.from.call(F.logged, { length: 2, 0: 1, 1: 2 })) + log.splice(0).join());
            out.push(E(() => TA.from.call(F.logged, [7, 8, 9])) + log.splice(0).join());
            out.push(E(() => TA.of.call(F.logged, 7, 8, 9, 10)) + log.splice(0).join());
            out.push(E(() => TA.of.call(F.shorter, 1, 2)));
            out.push(E(() => TA.of.call(F.big, 1)));
            out.push(E(() => TA.of.call(F.plain)));
            out.push(E(() => TA.of.call(F.tracking, 5, 6)));
            return out.join('|');"#,
            "throws TypeError|1,2,9,9|1.5,2.5|throws TypeErrorm1|throws TypeError|throws TypeError|1,2,3,0|1,2ctor1:2|7,8,9ctor1:3|7,8,9,10ctor1:4|throws TypeError|throws TypeError|throws TypeError|5,6,3,0",
        ),
        (
            "BigInt values into a Number array, and a BigInt target from Numbers, mapped",
            r#"
            const out = [E(() => Int8Array.from([1n])), E(() => A(BigInt64Array.from([1, 2], (v) => BigInt(v)))),
                         E(() => TA.from.call(function (n) { return new Int8Array(n); }, [1n]))];
            return out.join('|');"#,
            "throws TypeError|1,2|throws TypeError",
        ),
        (
            "a Proxy and a bound function as this",
            r#"
            return [A(TA.from.call(new Proxy(Int8Array, {}), [1, 2])), A(TA.of.call(Int8Array.bind(null), 3, 4)),
                    TA.from.call(Int8Array.bind(null), [1]) instanceof Int8Array,
                    Object.getPrototypeOf(TA.of.call(new Proxy(Uint8Array, {}), 1)) === Uint8Array.prototype].join('|');"#,
            "1,2|3,4|true|true",
        ),
        (
            "of: constructor with the count, conversions in order, after the constructor",
            r#"
            class C extends Int8Array { constructor(...a) { log.push('ctor(' + a.length + ':' + a[0] + ')'); super(...a); } }
            const r = C.of({ valueOf() { log.push('a'); return 1; } }, { valueOf() { log.push('b'); return 2; } }, 3);
            const z = C.of();
            return log.join() + '#' + A(r) + '#' + z.length + (r instanceof C);"#,
            "ctor(1:3),a,b,ctor(1:0)#1,2,3#0true",
        ),
        (
            "of: an item whose valueOf detaches: later items still converted, none written, no throw",
            r#"
            let T;
            class C extends Int8Array { constructor(n) { super(n); T = this; } }
            const r = C.of({ valueOf() { log.push('a'); T.buffer.transfer(); return 1; } }, { valueOf() { log.push('b'); return 2; } }, 3);
            return log.join() + '#' + r.length + '#' + (r === T);"#,
            "a,b#0#true",
        ),
        (
            "from: a mapper that detaches: the mapper runs for each element, nothing is written, no throw",
            r#"
            let T;
            class C extends Int8Array { constructor(n) { super(n); T = this; } }
            const r1 = C.from([1, 2, 3], (v, k) => { log.push('m' + k); if (k === 0) T.buffer.transfer(); return v; });
            const r2 = C.from({ length: 3, 0: 1, 1: 2, 2: 3 }, (v, k) => { log.push('n' + k); if (k === 1) T.buffer.transfer(); return v; });
            return log.join() + '#' + r1.length + '#' + r2.length;"#,
            "m0,m1,m2,n0,n1,n2#0#0",
        ),
        (
            "of: the buffer shrinks and grows again between items: out of bounds writes nothing, in bounds writes",
            r#"
            const rab = new ArrayBuffer(4, { maxByteLength: 8 });
            function F() { return new Int8Array(rab, 0, 3); }
            const r = TA.of.call(F, { valueOf() { rab.resize(1); return 7; } }, { valueOf() { rab.resize(8); return 8; } }, 9);
            return A(new Int8Array(rab, 0, 3)) + '#' + r.length;"#,
            "0,8,9#3",
        ),
        (
            "from: a length-tracking target that grows and shrinks under the conversions",
            r#"
            const rab = new ArrayBuffer(2, { maxByteLength: 8 });
            function F() { return new Int8Array(rab); }
            const grown = TA.from.call(F, [{ valueOf() { rab.resize(6); return 1; } }, 2]);
            const rab2 = new ArrayBuffer(2, { maxByteLength: 8 });
            function G() { return new Int8Array(rab2); }
            const shrunk = TA.of.call(G, 1, { valueOf() { rab2.resize(1); return 2; } });
            return A(grown) + '#' + A(shrunk);"#,
            "1,2,0,0,0,0#1",
        ),
    ]);
}

#[test]
fn each_element_is_converted_and_written_by_typedarraysetelement() {
    table(&[
        (
            "conversions of every kind through from",
            r#"
            const out = [];
            out.push(A(Int8Array.from([-0, NaN, 128, 129.7, -129, Infinity, '12', true, null, undefined, { valueOf() { return 3; } }, [4], '0x10', ' 7 '])));
            out.push(Object.is(Float32Array.from([-0])[0], -0) + ':' + Object.is(Float64Array.of(-0)[0], -0) + ':' + Object.is(Int8Array.of(-0)[0], 0));
            out.push(A(BigInt64Array.from([2n ** 64n + 5n, -1n, 2n ** 63n, '7', true])));
            out.push(A(BigUint64Array.of(-1n, 2n ** 64n)));
            out.push(E(() => BigInt64Array.from([1])), E(() => Int8Array.from([1n])), E(() => BigInt64Array.of(1)), E(() => Int8Array.of(Symbol())));
            out.push(A(Int8Array.from([{ valueOf() { return {}; }, toString() { log.push('ts'); return '9'; } }])) + log.join());
            out.push(E(() => Int8Array.from([{ valueOf() { return {}; }, toString() { return {}; } }])));
            out.push(A(Uint8ClampedArray.from([-5, 300, 1.5, 2.5, NaN, 254.5, 255.5])));
            return out.join('|');"#,
            "0,0,-128,-127,127,0,12,1,0,0,3,4,16,7|true:true:true|5,-1,-9223372036854775808,7,1|18446744073709551615,0|throws TypeError|throws TypeError|throws TypeError|throws TypeError|9ts|throws TypeError|0,255,2,2,0,254,255",
        ),
        (
            "a mapped value that is an object with a valueOf that throws leaves the earlier writes",
            r#"
            let T;
            class C extends Int8Array { constructor(n) { super(n); T = this; } }
            const r = E(() => C.from([1, 2, 3], (v, k) => k === 1 ? { valueOf() { throw new RangeError('x'); } } : v));
            return r + '#' + A(T);"#,
            "throws RangeError#1,0,0",
        ),
    ]);
}

fn collect_mode() -> bool {
    cfg!(feature = "collect-every-safe-point")
}

#[test]
fn from_and_of_nest_100_deep_through_every_callback() {
    let depth = if collect_mode() { "40" } else { "100" };
    let body = r#"
        function nest(d) { let inner; return Int8Array.from([1, 2, 3], function (v, k) { if (d > 0 && k === 0) inner = nest(d - 1); return d > 0 ? inner[k] + 1 : 0; }); }
        function viaNext(d) { let inner; return Int8Array.from({ [Symbol.iterator]() { let i = 0; return { next() { i++; return i > 2 ? { done: true } : { done: false, value: d > 0 ? (inner || (inner = viaNext(d - 1)))[0] + 1 : 0 }; } }; } }); }
        function viaVal(d) { return Int8Array.from([{ valueOf() { return d > 0 ? viaVal(d - 1)[0] + 1 : 0; } }, '5']); }
        function viaOf(d) { return Int8Array.of({ valueOf() { return d > 0 ? viaOf(d - 1)[0] + 1 : 0; } }, 4); }
        function viaLike(d) { return Int8Array.from({ length: 2, get 0() { return d > 0 ? viaLike(d - 1)[0] + 1 : 0; }, 1: 6 }); }
        return [A(nest(DEPTH)), A(viaNext(DEPTH)), A(viaVal(DEPTH)), A(viaOf(DEPTH)), A(viaLike(DEPTH))].join('|');"#
        .replace("DEPTH", depth);
    let expected = "DEPTH,DEPTH,DEPTH|DEPTH,DEPTH|DEPTH,5|DEPTH,4|DEPTH,6".replace("DEPTH", depth);
    table(&[(
        "100 deep through the mapper, next, valueOf, of and an array-like getter",
        &body,
        &expected,
    )]);
}

#[test]
fn inner_walks_that_end_early_leave_the_outer_list_whole() {
    let levels = if collect_mode() { "3" } else { "10" };
    let body = r#"
        const big = () => (function* () { for (let i = 0; i < 80; i++) yield i; throw new Error('late'); })();
        function lvl(d) {
          return Int8Array.from(['10', '20', '30'], function (v, k) {
            try { Int8Array.from(big(), function (x) { if (x === 70) throw new Error('mid'); return x; }); } catch (e) { }
            try { Int8Array.from(big()); } catch (e) { }
            try { Int8Array.of({ valueOf() { throw new Error('conv'); } }); } catch (e) { }
            try { Int8Array.from({ length: 5, get 3() { throw new Error('get'); } }); } catch (e) { }
            if (d > 0 && k === 0) lvl(d - 1);
            return +v + k;
          });
        }
        return A(lvl(LEVELS));"#
        .replace("LEVELS", levels);
    table(&[("inner levels end early", &body, "10,21,32")]);
}

#[test]
fn a_next_that_keeps_many_slots_in_the_middle_of_a_list_gives_the_right_array() {
    table(&[(
        "nested builtins that keep, 100 deep, in the middle of a list",
        r#"
        function deep(d) { if (d > 0) [1].forEach(() => deep(d - 1)); return d; }
        const it = { [Symbol.iterator]() { let i = 0; return { next() { i++; if (i === 90) deep(100); return { done: i > 200, value: i }; } }; } };
        const r = Int8Array.from(it);
        return r.length + ':' + r[0] + ':' + r[199];"#,
        "200:1:-56",
    )]);
}

fn run_with(limits: swell::Limits, scripts: &[&str]) -> (Vec<Outcome>, u64, AgentState) {
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let outs = scripts
        .iter()
        .map(|s| eval_text(&mut agent, &realm, s))
        .collect();
    let steps = agent.last_entry_steps().unwrap();
    (outs, steps, agent.state())
}

/// The base of a memory budget: the room of a probe that parsed every script the agent under the
/// budget runs (`support::host::realm_room`), never a constant fitted to one size of the realm.
fn room_for(scripts: &[&str]) -> u64 {
    realm_room(|agent, realm| {
        for script in scripts {
            parse(agent, realm, script);
        }
    })
    .bytes
}

/// A sweep of memory budgets around the need of `script`, a run of `from` or `of` that makes a
/// list or an array of a few thousand elements: at each budget of `points` over the room of the
/// realm (the default mode's, or the collection mode's, where the garbage of the run is freed at
/// every safe point and the budgets are lower), the run ends in the result, a `RangeError` of an
/// array buffer the budget refuses, or `Terminated(MemoryBudget)`, never in another outcome; the
/// agent stays `Alive`, and after a collection the next entry runs, or ends in the memory budget
/// where the budget is the room the realm needs for it. The points reach both sides: at least
/// one refusal (a `RangeError` or the memory budget) and at least one completion.
///
/// The probe of the base and every agent of the sweep leave free slots in the arena of Strings
/// (`support::host::leave_free_string_slots`) for the Strings the reading of an outcome makes
/// (the key `name` of a thrown RangeError): at 6 host functions of `task test-realm-sizes` the
/// realm left that arena full, and the key needed a growth of it that the budget the run had
/// used up did not hold.
fn sweep(which: &str, script: &str, points: &[u64]) {
    const READING_STRINGS: usize = 16;
    let base = realm_room(|agent, realm| {
        for script in [script, "'' + (1 + 1)"] {
            parse(agent, realm, script);
        }
        support::host::leave_free_string_slots(agent, realm, READING_STRINGS);
    })
    .bytes;
    let mut bad = Vec::new();
    let mut ended = String::new();
    for &kib in points {
        let mut limits = limits();
        limits.steps_per_entry = 1 << 26;
        limits.memory_bytes = base + kib * 1024;
        let Ok(mut agent) = agent_with(limits) else {
            continue;
        };
        let realm = new_realm(&mut agent);
        support::host::leave_free_string_slots(&mut agent, &realm, READING_STRINGS);
        agent.collect().unwrap();
        let got = eval_text(&mut agent, &realm, script);
        let tag = match &got {
            Outcome::Normal(_) => 'N',
            Outcome::Throw(name) if name == "RangeError" => 'R',
            Outcome::Terminated(Termination::MemoryBudget) => 'M',
            other => {
                bad.push(format!("{which} at +{kib} KiB: {other:?}"));
                '?'
            }
        };
        ended.push(tag);
        if agent.state() != AgentState::Alive {
            bad.push(format!("{which} at +{kib} KiB: {:?}", agent.state()));
        }
        agent.collect().unwrap();
        let after = eval_text(&mut agent, &realm, "'' + (1 + 1)");
        if after != text("2") && !matches!(after, Outcome::Terminated(Termination::MemoryBudget)) {
            bad.push(format!("{which} at +{kib} KiB: next entry {after:?}"));
        }
    }
    println!("sweep {which}: {ended}");
    assert!(bad.is_empty(), "{bad:?}");
    assert!(
        ended.contains('N') && (ended.contains('M') || ended.contains('R')),
        "sweep {which}: {ended} does not reach both a refusal and a completion"
    );
}

/// The budgets of a sweep by mode, in KiB over the room of the realm. The default mode's lie
/// below, at and above the edge where each script below starts to fit (found by running them), the
/// collection mode's are two budgets, one that refuses the run and one that fits it.
fn points(default: &[u64], collect: &[u64]) -> Vec<u64> {
    let chosen = if collect_mode() { collect } else { default };
    chosen.to_vec()
}

/// In the default mode the run of `from` holds its garbage (2,500 iterator results) until a
/// collection, which waits for 1 MiB of garbage or the live bytes, whichever is more: the run
/// first fits between 1,024 and 1,536 KiB over the room of the realm, and between 1,536 and
/// 2,048 KiB at 1,024 host functions of `task test-realm-sizes`. The points up to 480 KiB never
/// reached a completion there; 4,096 KiB reaches one at every size the lane runs.
#[test]
fn memory_budgets_end_from_over_an_array_in_the_result_or_the_budget() {
    sweep(
        "array",
        "'' + Int8Array.from(new Array(2500)).length",
        &points(&[16, 128, 480, 1024, 1536, 2048, 4096], &[16, 96]),
    );
}

#[test]
fn memory_budgets_end_from_over_an_iterator_that_reuses_its_result_in_the_result_or_the_budget() {
    sweep(
        "reused",
        "'' + Int8Array.from({ [Symbol.iterator]() { let i = 0; const r = { done: false, value: 1 }; return { next() { r.done = ++i > 2500; return r; } }; } }).length",
        &points(&[16, 64, 72, 76, 80, 160], &[16, 96]),
    );
}

#[test]
fn memory_budgets_end_of_with_500_items_in_the_result_or_the_budget() {
    sweep(
        "of",
        "const a = new Array(500).fill(1); '' + Reflect.apply(Int8Array.of, Int8Array, a).length",
        &points(&[16, 28, 32, 36, 40, 96], &[16, 96]),
    );
}

#[test]
fn memory_budgets_end_from_an_array_like_of_2500_mapped_in_the_result_or_the_budget() {
    sweep(
        "array-like",
        "'' + Float64Array.from({ length: 2500 }, (v, k) => k).length",
        &points(&[4, 8, 20, 24, 28, 96], &[8, 96]),
    );
}

/// The list `from` collects is charged to the memory budget, held in the default mode: a finite
/// iterator that answers one result object again and again makes no garbage, so that without a
/// collection only the charge of the list can end the run in `Terminated(MemoryBudget)`: with
/// the room of the list not reserved, or reserved short of the value kept, the run ends `Normal`.
/// The test is the default mode's holder of the charge; the test of the list `from` collects
/// ([`the_list_from_collects_is_charged_to_the_memory_budget`]) holds it with a collection at
/// every safe point, where an iterator that makes a result object for each value leaves no
/// garbage either. With a collection at every safe point this test holds it too, at a count of
/// 4,000.
#[test]
fn the_list_is_charged_in_the_default_mode_for_an_iterator_that_reuses_its_result() {
    let (values, kib) = if collect_mode() {
        (4000, 24)
    } else {
        (20000, 128)
    };
    let script = "'' + Int8Array.from({ [Symbol.iterator]() { let i = 0; const r = { done: false, value: 1 }; return { next() { r.done = ++i > VALUES; return r; } }; } }).length"
        .replace("VALUES", &values.to_string());
    let mut limits = limits();
    limits.steps_per_entry = 1 << 26;
    limits.memory_bytes = room_for(&[&script, "'ok'"]) + kib * 1024;
    let (outs, _, state) = run_with(limits, &[&script, "'ok'"]);
    assert_eq!(state, AgentState::Alive);
    assert_eq!(
        outs,
        vec![Outcome::Terminated(Termination::MemoryBudget), text("ok")]
    );
}

/// A generator that never ends finishes in the step budget or the memory budget, and the next
/// entry runs.
#[test]
fn an_endless_generator_ends_and_the_agent_runs_on() {
    let scripts = [
        "function* g() { for (;;) yield 1; } Int8Array.from(g())",
        "'ok'",
    ];
    let base = room_for(&scripts);
    for (steps, memory) in [(1_u64 << 13, 64 * 1024 * 1024), (1 << 26, base + 64 * 1024)] {
        let mut limits = limits();
        limits.steps_per_entry = steps;
        limits.memory_bytes = memory;
        let (outs, _, state) = run_with(limits, &scripts);
        assert_eq!(state, AgentState::Alive);
        assert!(
            matches!(
                outs[0],
                Outcome::Terminated(Termination::StepBudget | Termination::MemoryBudget)
            ),
            "{outs:?}"
        );
        assert_eq!(outs[1], text("ok"));
    }
}

struct Way {
    name: &'static str,
    steps: u64,
    memory: Option<u64>,
    script: String,
    reached: Option<&'static str>,
}

fn ways() -> Vec<Way> {
    let list = "function* g(n, end) { for (let i = 0; i < n; i++) yield i; if (end) throw new RangeError('n'); }";
    let way = |name, steps, memory, script: String, reached| Way {
        name,
        steps,
        memory,
        script,
        reached,
    };
    vec![
        way("next throws", 1 << 26, None, format!("{list} try {{ Int8Array.from(g(100, true)); }} catch (e) {{}}"), None),
        way("mapper throws", 1 << 26, None, format!("{list} try {{ Int8Array.from(g(100), (v, k) => {{ if (k === 80) throw 1; return v; }}); }} catch (e) {{}}"), None),
        way("constructor throws", 1 << 26, None, format!("{list} try {{ Int8Array.from.call(function () {{ throw 1; }}, g(100)); }} catch (e) {{}}"), None),
        way("conversion throws", 1 << 26, None, format!("{list} try {{ Int8Array.from(g(100), (v, k) => k === 60 ? {{ valueOf() {{ throw 1; }} }} : v); }} catch (e) {{}}"), None),
        way("of conversion throws", 1 << 26, None, "try { Reflect.apply(Int8Array.of, Int8Array, [1, 2, { valueOf() { throw 1; } }, 4]); } catch (e) {}".to_string(), None),
        way("step budget in the collect loop", 3000, None, format!("{list} Int8Array.from(g(100000));"), None),
        way("step budget in the write loop", 3000, None, format!("{list} globalThis.h = 0; Int8Array.from(g(100), (v) => {{ globalThis.h++; let s = 0; for (let i = 0; i < 40; i++) s += i; return s; }});"), Some("globalThis.h > 0")),
        way("step budget in the array-like loop", 3000, None, "Int8Array.from({ length: 100000 });".to_string(), None),
        way("memory budget", 1 << 26, Some(100 * 1024), "Int8Array.from(new Array(30000));".to_string(), None),
    ]
}

/// `heap_bytes()` after a collection reads the same after `second` more rounds as after `first`,
/// for each way out of `from` and `of` in `range` of [`ways`]: a way out that leaves room behind
/// (the kept stack's, or a charge) grows it for each round. The warm-up rounds come first: any
/// script that runs a generator (a `for of` or a spread too, with or without `from`) grows the
/// realm by 1,792 bytes once, between its 32nd and 62nd run, and nothing after; that is the
/// engine's own first growth, not the room of a way out. A warm-up of 70 runs of a generator
/// that yields once takes it before the first reading (2 with a collection at every safe
/// point, where each run is slow); the way's own script then runs 2 rounds more, and the
/// readings are `first` and `second` rounds apart.
fn ways_out(range: core::ops::Range<usize>) {
    let (warm, first, second) = if collect_mode() {
        (6, 2, 2)
    } else {
        (70, 10, 10)
    };
    let ways: Vec<Way> = ways()
        .into_iter()
        .skip(range.start)
        .take(range.len())
        .collect();
    let checks: Vec<String> = ways
        .iter()
        .filter_map(|way| way.reached.map(|check| format!("'' + ({check})")))
        .collect();
    let sources: Vec<&str> = ways
        .iter()
        .map(|way| way.script.as_str())
        .chain(checks.iter().map(String::as_str))
        .collect();
    let base = room_for(&sources);
    let mut bad = Vec::new();
    for way in ways {
        let mut limits = limits();
        limits.steps_per_entry = way.steps;
        if let Some(extra) = way.memory {
            limits.memory_bytes = base + extra;
        }
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let rounds = |count: usize, agent: &mut swell::Agent<_>| {
            for _ in 0..count {
                let _ = eval_text(agent, &realm, &way.script);
            }
            agent.collect().unwrap();
            agent.heap_bytes().unwrap()
        };
        for _ in 0..warm {
            let _ = eval_text(
                &mut agent,
                &realm,
                "function* w() { yield 1; } for (const x of w()) {}",
            );
        }
        let _ = rounds(2, &mut agent);
        let at_first = rounds(first, &mut agent);
        let at_second = rounds(second, &mut agent);
        if at_first != at_second || agent.state() != AgentState::Alive {
            bad.push(format!(
                "{}: {at_first} then {at_second}, {:?}",
                way.name,
                agent.state()
            ));
        }
        if let Some(check) = way.reached {
            let got = eval_text(&mut agent, &realm, &format!("'' + ({check})"));
            if got != text("true") {
                bad.push(format!("{}: {check} is {got:?}", way.name));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn ways_out_by_a_throw_give_the_room_back() {
    ways_out(0..3);
}

#[test]
fn ways_out_by_the_step_budget_give_the_room_back() {
    ways_out(5..8);
}

#[test]
fn ways_out_by_the_memory_budget_give_the_room_back() {
    ways_out(8..9);
}

#[test]
fn values_stay_alive_across_scripts_that_allocate_through_call_apply_bind_and_proxies() {
    table(&[
        (
            "fresh objects, strings and BigInts, from through call, apply and bind",
            r#"
            function* g(n) { for (let i = 0; i < n; i++) { const junk = [{}, 'j' + i]; yield i % 3 === 0 ? { valueOf() { return [i, {}, 'x' + i][0]; } } : i % 3 === 1 ? 'n' + i + ''.padEnd(3, ' ') === '' ? 0 : String(i) : i; } }
            function* gb(n) { for (let i = 0; i < n; i++) { const junk = [{}, 'j' + i]; yield i % 3 === 0 ? { valueOf() { return BigInt(i) * 2n ** 64n + BigInt(i); } } : i % 3 === 1 ? String(i) : BigInt(i); } }
            return [A(Int16Array.from(g(7))), A(TA.from.call(Int16Array, g(7))), A(Reflect.apply(TA.from, Int16Array, [g(7)])),
                    A(TA.from.bind(Int16Array)(g(7))), A(BigInt64Array.from(gb(7))), A(Reflect.apply(TA.from, BigInt64Array, [gb(7), (v, k) => BigInt(k)]))].join('|');"#,
            "0,1,2,3,4,5,6|0,1,2,3,4,5,6|0,1,2,3,4,5,6|0,1,2,3,4,5,6|0,1,2,3,4,5,6|0,1,2,3,4,5,6",
        ),
        (
            "an array-like Proxy with a trap that allocates, indices past 300; a primitive Boolean source",
            r#"
            const p = new Proxy({ length: 400 }, { get(t, k) { if (typeof k === 'symbol') return undefined; const junk = [{}, 'q' + String(k)]; return k === 'length' ? 400 : { valueOf() { return Number(k) % 100; } }; } });
            const r = Int8Array.from(p, (v, k) => { const junk = [{}, 'm' + k]; return v; });
            Object.defineProperty(Boolean.prototype, 'length', { value: 2 });
            Object.defineProperty(Boolean.prototype, '0', { get() { const junk = [{}]; return { valueOf() { return [11, {}][0]; } }; } });
            Boolean.prototype[1] = { valueOf() { return [12, {}][0]; } };
            return r.length + ':' + r[399] + ':' + A(Int8Array.from(true)) + ':' + A(Int8Array.from(false, (v) => { const j = ['z']; return v; }));"#,
            "400:99:11,12:11,12",
        ),
        (
            "the target across a mapper and a constructor that allocate; the mapped value across a valueOf that allocates",
            r#"
            let T;
            class C extends Int8Array { constructor(n) { super(n); T = this; const junk = [{}, 'c']; } }
            const r = C.from([1, 2, 3], (v, k) => { const junk = [{}, 'm' + k]; return { valueOf() { const j = [{}, 'v']; return v * 10 + k; }, toString() { return '0'; } }; });
            const same = r === T ? 'same' : 'other';
            const s = C.of({ valueOf() { return [1, {}][0]; } }, { valueOf() { const j = [{}]; return 2; } });
            const pr = new Proxy({ valueOf() { return {}; }, toString() { return '5'; } }, { get(t, k, rc) { const junk = [{}, 'g']; return Reflect.get(t, k, rc); } });
            const w = Int8Array.from([1], () => pr);
            return A(r) + '#' + same + '#' + A(s) + '#' + A(w);"#,
            "10,21,32#same#1,2#5",
        ),
    ]);
}

fn steps_of(script: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = eval_text(&mut agent, &realm, script);
    assert!(matches!(got, Outcome::Normal(_)), "{script}: {got:?}");
    agent.last_entry_steps().unwrap()
}

/// A script that is built for a count of elements.
type Build<'a> = &'a dyn Fn(u64) -> String;

/// The steps as formulas of n: the iterable path 5 n (collect loop n + 1 and write loop n with
/// the iterator's three), the array-like path 2 n, `of` n over its control; for n of 0, 1, 2 and
/// 64, with and without a mapper.
#[test]
fn each_element_of_from_and_of_costs_the_same_steps() {
    let mut bad = Vec::new();
    let it = |n: u64| format!("Int8Array.from(new Array({n})); 'x'");
    let it_map = |n: u64| format!("Int8Array.from(new Array({n}), Math.abs); 'x'");
    let al = |n: u64| format!("Int8Array.from({{ length: {n} }}); 'x'");
    let al_map = |n: u64| format!("Int8Array.from({{ length: {n} }}, Math.abs); 'x'");
    let of =
        |n: u64| format!("Reflect.apply(Int8Array.of, Int8Array, new Array({n}).fill(0)); 'x'");
    let ctl =
        |n: u64| format!("Reflect.apply(Function.prototype, null, new Array({n}).fill(0)); 'x'");
    let table: [(&str, Build, Option<Build>, u64); 5] = [
        ("iterable", &it, None, 5),
        ("array-like", &al, None, 2),
        ("of", &of, Some(&ctl), 1),
        ("iterable mapped minus plain", &it_map, Some(&it), 0),
        ("array-like mapped minus plain", &al_map, Some(&al), 0),
    ];
    let mut slopes = Vec::new();
    for (name, f, control, per) in table {
        let s = |n: u64| {
            let own = steps_of(&f(n));
            match control {
                Some(c) => own as i64 - steps_of(&c(n)) as i64,
                None => own as i64,
            }
        };
        let one = s(1);
        let mut seen = vec![one - s(0)];
        for n in [2_u64, 64] {
            let d = s(n) - one;
            seen.push(d);
            if per != 0 && d != (per * (n - 1)) as i64 {
                bad.push(format!(
                    "{name} n={n}: {d} steps over n=1, want {}",
                    per * (n - 1)
                ));
            }
        }
        if per == 0 && seen[2] != 63 * seen[1] {
            bad.push(format!("{name}: {seen:?} is not linear"));
        }
        slopes.push((name, seen));
    }
    println!("slopes: {slopes:?}");
    assert!(bad.is_empty(), "{bad:?}");
}

/// Each path ends in the step budget on a long input, in the loop that the case names, and the
/// agent runs on.
#[test]
fn each_loop_of_from_and_of_ends_in_the_step_budget_on_a_long_input() {
    let n_of: u64 = if collect_mode() { 8192 } else { 65536 };
    let of_build = format!(
        "const a = new Array({n_of}).fill(0); Reflect.apply(Function.prototype, null, a); 'x'"
    );
    let of_budget = steps_of(&of_build) + 3000;
    let mapped_build =
        "globalThis.h = 0; const a = new Array(1000).fill(1); Int8Array.from(a); 'x'";
    let mapped_budget = steps_of(mapped_build) + 1000;
    let of_script = format!(
        "globalThis.ran = false; function F(n) {{ globalThis.ran = true; return new Int8Array(n); }} const a = new Array({n_of}).fill(0); Reflect.apply(Object.getPrototypeOf(Int8Array).of, F, a)"
    );
    let cases: [(u64, String, &str); 4] = [
        (
            1 << 15,
            "function* g() { for (;;) yield 0; } Int8Array.from(g())".to_string(),
            "true",
        ),
        (
            mapped_budget,
            "globalThis.h = 0; const a = new Array(1000).fill(1); Int8Array.from(a, (v) => { globalThis.h++; let s = 0; for (let i = 0; i < 50; i++) s += i; return s; })".to_string(),
            "globalThis.h > 0 && globalThis.h < 1000",
        ),
        (
            1 << 14,
            "Int8Array.from({ length: 2 ** 22 })".to_string(),
            "true",
        ),
        (of_budget, of_script, "globalThis.ran === true"),
    ];
    for (budget, script, check) in cases {
        let mut limits = limits();
        limits.steps_per_entry = budget;
        let (outs, _, state) = run_with(limits, &[&script, &format!("'' + ({check})"), "'ok'"]);
        assert_eq!(state, AgentState::Alive, "{script}");
        assert_eq!(
            outs[0],
            Outcome::Terminated(Termination::StepBudget),
            "{script}"
        );
        assert_eq!(outs[1], text("true"), "{script}");
        assert_eq!(outs[2], text("ok"), "{script}");
    }
}

#[test]
fn from_and_of_have_the_shape_the_spec_gives_them() {
    table(&[(
        "length, name, attributes, inheritance, own keys",
        r#"
        const d = (o, k) => { const x = Object.getOwnPropertyDescriptor(o, k); return x ? [x.writable, x.enumerable, x.configurable, typeof x.value].join(':') : 'none'; };
        return [TA.from.length, TA.of.length, TA.from.name, TA.of.name, d(TA, 'from'), d(TA, 'of'), Object.hasOwn(TA.from, 'prototype'),
                Object.hasOwn(TA.of, 'prototype'), E(() => new TA.from()), E(() => new TA.of()), Object.hasOwn(Int8Array, 'from'),
                Object.hasOwn(Float64Array, 'of'), Int8Array.from === TA.from, BigInt64Array.of === TA.of, Int8Array.from === Float64Array.from,
                Reflect.ownKeys(TA).map(String).join(' '), Object.hasOwn(TA.from, 'caller')].join('|');"#,
        "1|0|from|of|true:false:true:function|true:false:true:function|false|false|throws TypeError|throws TypeError|false|false|true|true|true|length name prototype from of Symbol(Symbol.species)|false",
    )]);
}

/// Past `reentry_depth` the answer is a `RangeError`, on the stack the limits promise: seven
/// eighths of `Limits::min_stack_bytes()`, in a child process (the test thread's own 2 MiB
/// holds fewer than 256 re-entries). With a collection at every safe point the limit is 50 and
/// the shallow nesting 20: the collector traces every activation at every safe point, so the
/// cost grows with the square of the depth, and the test at 256 took 9.7 CPU seconds alone in
/// that mode (1.7 at 50); a test stays under 2.5 CPU seconds. The nesting past
/// the limit still re-enters through `from` and `of` at each level.
#[test]
fn nesting_past_the_reentry_limit_is_a_range_error_not_a_fault() {
    let stack = stack_with_room(nesting_limits());
    on_bounded_stack(
        test_path!("nesting_past_the_reentry_limit_is_a_range_error_not_a_fault"),
        stack,
        beyond_the_reentry_limit,
    )
    .unwrap();
}

/// The limits of the test above: `reentry_depth` 256, and 50 with a collection at every safe point.
fn nesting_limits() -> swell::Limits {
    let mut limits = limits();
    if collect_mode() {
        limits.reentry_depth = 50;
    }
    limits
}

fn beyond_the_reentry_limit() {
    let mut agent = agent_with(nesting_limits()).unwrap();
    let realm = new_realm(&mut agent);
    let shallow = if collect_mode() { 20 } else { 50 };
    let script = wrap(&format!(
        r#"
        function nest(d) {{ return Int8Array.from([1], function () {{ return d > 0 ? nest(d - 1)[0] + 1 : 0; }}); }}
        function nestOf(d) {{ return Int8Array.of({{ valueOf() {{ return d > 0 ? nestOf(d - 1)[0] + 1 : 0; }} }}); }}
        return [E(() => nest(2000)), E(() => nestOf(2000)), E(() => nest({shallow})), E(() => nestOf({shallow}))].join('|');"#
    ));
    let got = eval_text(&mut agent, &realm, &script);
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        got,
        text(&format!(
            "throws RangeError|throws RangeError|{shallow}|{shallow}"
        ))
    );
}

#[test]
fn other_iterables_and_an_iterator_whose_done_is_not_a_boolean() {
    table(&[
        (
            "a Set, a Map with a mapper, a String, a generator, an iterator whose done is not a Boolean",
            r#"
            function* gen() { yield 1; yield 2; yield 3; }
            const odd = { [Symbol.iterator]() { let i = 0; return { next() { i++; return i < 3 ? { done: i === 1 ? undefined : 0, value: i } : { done: 'yes', value: 99 }; } }; } };
            return [A(Int8Array.from(new Set([1, 2, 2, 3]))), A(Float32Array.from(new Map([[1, 2], [3, 4]]), ([a, b]) => a + b)),
                    A(Uint8Array.from('907')), A(Int16Array.from(gen())), A(Int8Array.from(odd))].join('|');"#,
            "1,2,3|3,7|9,0,7|1,2,3|1,2",
        ),
        (
            "an empty iterable and an empty array-like call the constructor with 0",
            r#"
            class C extends Int8Array { constructor(...a) { log.push('ctor' + a.length + ':' + a[0]); super(...a); } }
            const r = [C.from([]), C.from({ length: 0 }), C.of(), C.from([], () => { log.push('never'); })];
            return log.join() + '#' + r.map((x) => x.length).join();"#,
            "ctor1:0,ctor1:0,ctor1:0,ctor1:0#0,0,0,0",
        ),
    ]);
}

#[test]
fn ways_out_by_a_throw_of_the_mapper_or_a_conversion_give_the_room_back() {
    ways_out(3..5);
}

/// A `next` that recurses through `[1].forEach(...)` 100 deep keeps one slot for each level above
/// the list, more than the 64 of `LIST_MARGIN`, and pushes into a full stack, which grows by
/// doubling; the loop charges that growth after the call (`charge_kept_capacity`). The levels'
/// own objects exceed the small budget at the first call, so both runs end in
/// `Terminated(MemoryBudget)` with or without the recursion, and the agent stays `Alive` and
/// runs the next entry: the test holds that a stack that deep ends clean, and does not decide
/// the charge of the growth, which the tests of `charge_kept_capacity` in the library hold. No
/// test runs the recursion past the list's budget: with a collection at every safe point each
/// level walks the heap, which a list of thousands of calls cannot afford, and without one the
/// garbage of the levels ends the run first.
#[test]
fn a_next_that_nests_100_deep_ends_in_the_memory_budget_not_a_fault() {
    let (values, extra) = if collect_mode() {
        (1500, 12 * 1024)
    } else {
        (6000, 48 * 1024)
    };
    let make = |deep: u32| {
        format!(
            "function deep(d) {{ if (d > 0) [1].forEach(() => deep(d - 1)); }}
             '' + Int8Array.from({{ [Symbol.iterator]() {{ let i = 0; const r = {{ done: false, value: 1 }};
               return {{ next() {{ deep({deep}); r.done = ++i > {values}; return r; }} }}; }} }}).length"
        )
    };
    let (shallow, deep) = (make(0), make(100));
    let mut limits = limits();
    limits.steps_per_entry = 1 << 28;
    limits.memory_bytes = room_for(&[&shallow, &deep]) + extra;
    let (outs, _, state) = run_with(limits, &[&shallow, &deep]);
    assert_eq!(state, AgentState::Alive);
    assert_eq!(
        outs,
        vec![
            Outcome::Terminated(Termination::MemoryBudget),
            Outcome::Terminated(Termination::MemoryBudget)
        ],
        "without the recursion, then with it"
    );
}

/// The list `from` collects from an iterable is charged to the memory budget by its capacity
/// before it grows (`#sec-%typedarray%.from`, IteratorToList): with a memory budget 512 KiB over
/// what a realm holds, `Int8Array.from(new Array(100000))` collects 100,000 values of 16 bytes
/// in a list that needs room for them, 1.6 MB, which the budget refuses, so the run ends in
/// `Terminated(MemoryBudget)` (the length is no power of two, so that no later charge of the
/// stack stands in for the growth of the list); a list that fits is collected before and after
/// it, and the agent stays `Alive`. The room is a delta of this work: the budget is the realm's
/// own reading plus the room, never an absolute number. In the default mode the garbage of the
/// iterator's results also fills the room before a collection, so the test decides the charge of
/// the list with a collection at every safe point only (without the charge it ends `Normal`
/// there); the default mode's holder of the charge is
/// [`the_list_is_charged_in_the_default_mode_for_an_iterator_that_reuses_its_result`], whose
/// iterator makes no garbage.
#[test]
fn the_list_from_collects_is_charged_to_the_memory_budget() {
    let small = "'' + Int8Array.from(new Array(2 ** 8)).length";
    let big = "Int8Array.from(new Array(100000))";
    let mut limits = limits();
    limits.steps_per_entry = 1 << 26;
    limits.memory_bytes = room_for(&[small, big]) + 512 * 1024;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, small), text("256"));
    assert_eq!(
        eval_text(&mut agent, &realm, big),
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

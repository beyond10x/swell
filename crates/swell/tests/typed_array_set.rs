//! `%TypedArray%.prototype.set` (`story:typed-array-set`; ECMA-262 23.2.3.26,
//! `#sec-%typedarray%.prototype.set`): the step charge of its paths, the clone a source in the
//! target's own buffer is read from, what a conversion that runs script leaves, the order of the
//! checks, the conversions into every element type, the bytes of every pair of element types
//! against a model in script, and the overlap and the errors of the clause. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval, eval_text};
use swell::{Agent, AgentState, Outcome as HostOutcome, Realm, Termination};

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

const PRELUDE: &str = "const nm = (f) => { try { f(); return 'none'; } catch (e) { return e.name; } };
const TA = Object.getPrototypeOf(Uint8Array);
const set = TA.prototype.set;
function churn() { const a = []; for (let i = 0; i < 12; i++) a.push({ i, s: 'x' + i }); return a.length; }
";

fn unbounded() -> swell::Limits {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 40;
    limits
}

/// Run every case in a fresh agent; collect the mismatches and assert none.
fn check(cases: &[(&str, &str, &str)]) {
    let mut bad = Vec::new();
    for (label, script, expected) in cases {
        let mut agent = agent_with(unbounded()).unwrap();
        let realm = new_realm(&mut agent);
        let got = eval_text(&mut agent, &realm, &format!("{PRELUDE}{script}"));
        if got != text(expected) {
            bad.push(format!("{label}: expected {expected:?}, got {got:?}"));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// The order of the checks of `set` and of its two paths (`#sec-%typedarray%.prototype.set`,
/// steps 3 to 7; `#sec-settypedarrayfromarraylike`; `#sec-settypedarrayfromtypedarray`, steps 13
/// to 15: the `RangeError`s of the offset and of the length come before the `TypeError` of the
/// content types), the offset converted before anything of the target is looked at, a target or
/// a source made out of bounds or detached by the conversion, the lengths a getter changes, and
/// the source's `length` read once.
#[test]
fn set_checks_in_the_order_of_the_clause() {
    check(&[
        (
            "len before content",
            "nm(() => new Float64Array(1).set(new BigInt64Array(2)))",
            "RangeError",
        ),
        (
            "inf before content",
            "nm(() => new Float64Array(2).set(new BigInt64Array(1), Infinity))",
            "RangeError",
        ),
        (
            "content",
            "nm(() => new Float64Array(2).set(new BigInt64Array(1)))",
            "TypeError",
        ),
        (
            "content offset",
            "nm(() => new Float64Array(2).set(new BigInt64Array(1), 1))",
            "TypeError",
        ),
        (
            "big len",
            "nm(() => new BigInt64Array(2).set(new Float64Array(3)))",
            "RangeError",
        ),
        (
            "big target number elements",
            "nm(() => new BigInt64Array(1).set([1]))",
            "TypeError",
        ),
        (
            "number target bigint element",
            "nm(() => new Uint8Array(1).set([1n]))",
            "TypeError",
        ),
        (
            "out of bounds before the call",
            "const r = new ArrayBuffer(8, { maxByteLength: 16 }); const s = new Uint8Array(r, 4); r.resize(2); const d = new Uint8Array(2); d.buffer.transfer(); [nm(() => new Uint8Array(4).set(s)), nm(() => s.set([1])), nm(() => new Uint8Array(4).set(new Uint8Array(0), -1)), nm(() => d.set([], -1)), nm(() => d.set(null)), nm(() => d.set(new Uint8Array(0)))].join()",
            "TypeError,TypeError,RangeError,RangeError,TypeError,TypeError",
        ),
        (
            "offset valueOf detaches target typed",
            "const b = new ArrayBuffer(8); const t = new Uint8Array(b); nm(() => t.set(new Uint8Array(2), { valueOf() { b.transfer(); return 0; } }))",
            "TypeError",
        ),
        (
            "offset valueOf detaches target arraylike",
            "const b = new ArrayBuffer(8); const t = new Uint8Array(b); nm(() => t.set([1], { valueOf() { b.transfer(); return 0; } }))",
            "TypeError",
        ),
        (
            "offset valueOf detaches source",
            "const sb = new ArrayBuffer(8); const t = new Uint8Array(8); nm(() => t.set(new Uint8Array(sb), { valueOf() { sb.transfer(); return 0; } }))",
            "TypeError",
        ),
        (
            "offset valueOf makes target oob",
            "const r = new ArrayBuffer(8, { maxByteLength: 16 }); const t = new Uint8Array(r, 4, 4); nm(() => t.set([1], { valueOf() { r.resize(2); return 0; } }))",
            "TypeError",
        ),
        (
            "offset valueOf makes source oob",
            "const r = new ArrayBuffer(8, { maxByteLength: 16 }); const s = new Uint8Array(r, 4, 2); nm(() => new Uint8Array(4).set(s, { valueOf() { r.resize(2); return 0; } }))",
            "TypeError",
        ),
        (
            "offset valueOf shrinks target typed",
            "const r = new ArrayBuffer(8, { maxByteLength: 16 }); const t = new Uint8Array(r); nm(() => t.set(new Uint8Array(4), { valueOf() { r.resize(2); return 0; } }))",
            "RangeError",
        ),
        (
            "offset valueOf shrinks target arraylike",
            "const r = new ArrayBuffer(8, { maxByteLength: 16 }); const t = new Uint8Array(r); nm(() => t.set([1, 2, 3, 4], { valueOf() { r.resize(2); return 0; } }))",
            "RangeError",
        ),
        (
            "offset valueOf grows target",
            "const r = new ArrayBuffer(2, { maxByteLength: 16 }); const t = new Uint8Array(r); const x = nm(() => t.set(new Uint8Array(6), { valueOf() { r.resize(8); return 0; } })); x + ',' + t.length",
            "none,8",
        ),
        (
            "negative offset before ToObject",
            "[nm(() => new Uint8Array(2).set(null, -1)), nm(() => new Uint8Array(2).set(undefined)), nm(() => new Uint8Array(2).set(null))].join()",
            "RangeError,TypeError,TypeError",
        ),
        (
            "offset values",
            "const t = new Uint8Array(4); const o = []; for (const x of [-1, -Infinity, Infinity, 2 ** 32, 5]) o.push(nm(() => t.set([], x))); for (const x of [-0, -0.5, NaN, '1', {}, undefined, 4, 4.9]) o.push(nm(() => t.set([], x))); o.push(nm(() => t.set([1], Symbol()))); o.push(nm(() => t.set([1], 1n))); o.push(nm(() => t.set([], 2 ** 53))); o.join()",
            "RangeError,RangeError,RangeError,RangeError,RangeError,none,none,none,none,none,none,none,none,TypeError,TypeError,RangeError",
        ),
        (
            "fraction offset index",
            "const t = new Uint8Array(4); t.set([9], 1.9); t.set([7], -0.5); Array.from(t).join('')",
            "7900",
        ),
        (
            "this not typed array, offset not converted",
            "let n = 0; const o = { valueOf() { n++; return 0; } }; [{}, [], new DataView(new ArrayBuffer(1)), new Proxy(new Uint8Array(1), {}), 1, undefined, null].map((x) => nm(() => set.call(x, [], o))).join() + n",
            "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError0",
        ),
        (
            "sources",
            "const t = new Uint8Array(4); t.set('12', 1); const a = Array.from(t).join(''); const o = [a, nm(() => t.set(5)), nm(() => t.set(true)), nm(() => t.set(Symbol())), nm(() => t.set(5n)), nm(() => t.set(function (a, b) {}, 1))]; const u = new Uint8Array(4); u.set(new Proxy([7, 8], {})); o.push(Array.from(u).join('')); const w = new Uint8Array(4); w.set(new Proxy({ length: 2 }, { get(o, k) { return k === 'length' ? 2 : { valueOf() { return 3; } }; } }), 1); o.push(Array.from(w).join('')); o.push(nm(() => t.set(new Proxy(new Uint8Array(2), {})))); o.join()",
            "0120,none,none,none,none,none,7800,0330,TypeError",
        ),
        (
            "length getter detaches target",
            "const b = new ArrayBuffer(4); const t = new Uint8Array(b); let calls = 0; const x = nm(() => t.set({ get length() { b.transfer(); return 3; }, get 0() { calls++; return 1; }, get 1() { calls++; return 2; }, get 2() { calls++; return 3; } })); [x, calls, t.length].join()",
            "none,3,0",
        ),
        (
            "element getter detaches target",
            "const b = new ArrayBuffer(4); const t = new Uint8Array(b); let calls = 0; const x = nm(() => t.set({ length: 4, get 0() { calls++; return 1; }, get 1() { calls++; b.transfer(); return 2; }, get 2() { calls++; return 3; }, get 3() { calls++; return 4; } })); [x, calls, t.length].join()",
            "none,4,0",
        ),
        (
            "element getter shrinks target",
            "const r = new ArrayBuffer(4, { maxByteLength: 8 }); const t = new Uint8Array(r); let calls = 0; const x = nm(() => t.set({ length: 4, get 0() { calls++; r.resize(2); return 5; }, get 1() { calls++; return 6; }, get 2() { calls++; return 7; }, get 3() { calls++; return 8; } })); [x, calls, t.length, Array.from(t).join('')].join()",
            "none,4,2,56",
        ),
        (
            "stale target length (grown by the length getter)",
            "const r = new ArrayBuffer(4, { maxByteLength: 16 }); const t = new Uint8Array(r); nm(() => t.set({ get length() { r.resize(8); return 6; } }))",
            "RangeError",
        ),
        (
            "stale target length (shrunk by the length getter)",
            "const r = new ArrayBuffer(4, { maxByteLength: 16 }); const t = new Uint8Array(r); let calls = 0; const x = nm(() => t.set({ get length() { r.resize(2); return 3; }, get 0() { calls++; return 1; }, get 1() { calls++; return 2; }, get 2() { calls++; return 3; } })); [x, calls, t.length].join()",
            "none,3,2",
        ),
        (
            "array-like lengths",
            "const t = new Uint8Array(4); [{ length: -1 }, { length: NaN }, { length: '2' }, { length: 2 ** 53 }, { length: 2 ** 53 - 1 }, { length: Infinity }, { length: 5 }].map((s) => nm(() => t.set(s))).join()",
            "none,none,none,RangeError,RangeError,RangeError,RangeError",
        ),
        (
            "source length read once",
            "let n = 0; const t = new Uint8Array(4); t.set({ get length() { n++; return 1; }, 0: 5 }); n + ',' + t[0]",
            "1,5",
        ),
        (
            "length-2^53-1 with big offset",
            "const t = new Uint8Array(4); [nm(() => t.set({ length: 1 }, 2 ** 53 - 1)), nm(() => t.set({ length: 2 ** 53 - 1 }, 2 ** 53 - 1)), nm(() => t.set([], 1e300))].join()",
            "RangeError,RangeError,RangeError",
        ),
        (
            "empty sources at the end of a target",
            "const b = new ArrayBuffer(8); const t = new Uint8Array(b, 8, 0); const u = new Uint8Array(b, 4, 4); const f = new Float32Array(b, 0, 0); const i8 = new Int8Array(b, 4, 0); [nm(() => t.set([])), nm(() => t.set(new Uint8Array(0))), nm(() => t.set(new Float32Array(0))), nm(() => u.set([], 4)), nm(() => u.set(new Uint8Array(b, 0, 0), 4)), nm(() => u.set(new Float32Array(b, 0, 0), 4)), nm(() => u.set(i8, 4)), nm(() => u.set(new Uint16Array(b, 0, 0), 5)), nm(() => t.set(new Uint8Array(b, 0, 1)))].join()",
            "none,none,none,none,none,none,none,RangeError,RangeError",
        ),
        (
            "tracking source and target in one resizable buffer",
            "const r = new ArrayBuffer(8, { maxByteLength: 32 }); new Uint8Array(r).set([1, 2, 3, 4, 5, 6, 7, 8]); const a = new Int8Array(r); const s = new Uint8Array(r, 2); a.set(s); const out = [Array.from(a).join('')]; r.resize(24); new Float64Array(r).set(new Uint16Array(r, 0, 3)); out.push(Array.from(new Float64Array(r)).join()); out.join('|')",
            "34567878|1027,1541,2055",
        ),
    ]);
}

/// Table of conversions.
#[test]
fn set_converts_into_every_element_type_as_the_clause_says() {
    check(&[
        (
            "clamped",
            "const f = new Float64Array([-1, 0.5, 1.5, 2.5, 254.5, 255.5, 256, NaN, Infinity, -Infinity, -0, 1e300, 2 ** 53 + 2, -129, 128, 3.9, -3.9]); const t = new Uint8ClampedArray(17); t.set(f); Array.from(t).join()",
            "0,0,2,2,254,255,255,0,255,0,0,255,255,0,128,4,0",
        ),
        (
            "uint8",
            "const f = new Float64Array([-1, 0.5, 1.5, 2.5, 254.5, 255.5, 256, NaN, Infinity, -Infinity, -0, 1e300, 2 ** 53 + 2, -129, 128, 3.9, -3.9]); const t = new Uint8Array(17); t.set(f); Array.from(t).join()",
            "255,0,1,2,254,255,0,0,0,0,0,0,2,127,128,3,253",
        ),
        (
            "int8",
            "const f = new Float64Array([-1, 0.5, 1.5, 2.5, 254.5, 255.5, 256, NaN, Infinity, -Infinity, -0, 1e300, 2 ** 53 + 2, -129, 128, 3.9, -3.9]); const t = new Int8Array(17); t.set(f); Array.from(t).join()",
            "-1,0,1,2,-2,-1,0,0,0,0,0,0,2,127,-128,3,-3",
        ),
        (
            "uint32 and int32",
            "const u = new Uint32Array(4); u.set(new Float64Array([-1, 2 ** 32, 2 ** 32 + 1.5, -(2 ** 31)])); const i = new Int32Array(3); i.set(new Float64Array([2 ** 31, 2 ** 32 + 5, -(2 ** 31) - 1])); Array.from(u).join() + '|' + Array.from(i).join()",
            "4294967295,0,1,2147483648|-2147483648,5,2147483647",
        ),
        (
            "float32",
            "const t = new Float32Array(4); t.set(new Float64Array([1e40, 16777217, 1 + 2 ** -24, 1 + 2 ** -24 + 2 ** -40])); Array.from(t).join()",
            "Infinity,16777216,1,1.0000001192092896",
        ),
        (
            "bigint edges",
            "const a = new BigUint64Array(4); a.set(new BigInt64Array([-1n, -(2n ** 63n), 2n ** 63n - 1n, 0n])); const b = new BigInt64Array(3); b.set(new BigUint64Array([2n ** 64n - 1n, 2n ** 63n, 2n ** 63n - 1n])); Array.from(a, String).join() + '|' + Array.from(b, String).join()",
            "18446744073709551615,9223372036854775808,9223372036854775807,0|-1,-9223372036854775808,9223372036854775807",
        ),
        (
            "nan payloads kept for the same type",
            "const u = new Uint32Array([0x7fc00001, 0xffc12345, 0x7f800001, 0xff800001]); const g = new Float32Array(4); g.set(new Float32Array(u.buffer)); const d = new Uint32Array([1, 0x7ff80000, 0xdeadbeef, 0xfff00001]); const h = new Float64Array(2); h.set(new Float64Array(d.buffer)); Array.from(new Uint32Array(g.buffer)).join() === Array.from(u).join() && Array.from(new Uint32Array(h.buffer)).join() === Array.from(d).join() ? 'kept' : 'lost'",
            "kept",
        ),
        (
            "nan payload across types is a NaN",
            "const u = new Uint32Array([0x7fc00001, 0xffc12345]); const h = new Float64Array(2); h.set(new Float32Array(u.buffer)); const back = new Float32Array(2); back.set(h); [Number.isNaN(h[0]), Number.isNaN(h[1]), Number.isNaN(back[0]), Number.isNaN(back[1])].join()",
            "true,true,true,true",
        ),
    ]);
}

/// The shape of the function.
#[test]
fn set_has_the_shape_of_a_builtin_method() {
    check(&[(
        "shape",
        "const d = Object.getOwnPropertyDescriptor(TA.prototype, 'set'); [typeof d.value, d.writable, d.enumerable, d.configurable, set.length, set.name, Object.getOwnPropertyDescriptor(set, 'length').configurable, Object.getOwnPropertyDescriptor(set, 'name').configurable, Object.prototype.hasOwnProperty.call(set, 'prototype'), nm(() => new set()), nm(() => Reflect.construct(set, [])), Object.getPrototypeOf(set) === Function.prototype, Reflect.ownKeys(set).join(), Reflect.ownKeys(TA.prototype).filter((k) => k === 'set').length + ':' + (Reflect.ownKeys(TA.prototype).indexOf('set') < Reflect.ownKeys(TA.prototype).findIndex((k) => typeof k === 'symbol'))].join('|')",
        "function|true|false|true|1|set|true|true|false|TypeError|TypeError|true|length,name|1:true",
    )]);
}

/// A model in script: every pair of element types, one buffer or two, with a fixed seed.
#[test]
fn set_leaves_the_bytes_of_a_model_for_every_pair_of_types() {
    const SETUP: &str = "
const TYPES = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array, Float16Array];
const BIG = [BigInt64Array, BigUint64Array];
let seed = 20251130;
function rnd(n) { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return (seed >>> 8) % n; }
function rnd32() { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed; }
const EDGES = [0, -0, 1, -1, 0.5, -0.5, 1.5, 2.5, 127.5, 128, 255, 255.5, 256, -129, 32767, 32768, 65535, 65536, 65504, 65519.99, 65520, 5.960464477539063e-8, 2.9802322387695312e-8, 2 ** 31, 2 ** 32 - 1, 2 ** 32, -(2 ** 31) - 1, 2 ** 53, 1e300, -1e300, Infinity, -Infinity, NaN, 1e-320, 3.4028235e38, 3.5e38, 1e-46];
const BEDGES = [0n, -1n, 1n, 2n ** 63n - 1n, -(2n ** 63n), 2n ** 63n, 2n ** 64n - 1n];
function fill(buf) { const w = new Uint32Array(buf); for (let i = 0; i < w.length; i++) w[i] = rnd32(); }
function same(a, b) { const x = new Uint32Array(a), y = new Uint32Array(b); for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return false; return true; }
function pair(S, D, count) {
  const big = S === BigInt64Array || S === BigUint64Array;
  const edges = big ? BEDGES : EDGES;
  const ss = S.BYTES_PER_ELEMENT, ds = D.BYTES_PER_ELEMENT;
  const sameBytes = S === D || big;
  for (let c = 0; c < count; c++) {
    const shared = rnd(2) === 1;
    const n = rnd(5), extra = rnd(3), m = n + extra, off = rnd(extra + 1);
    const sbuf = new ArrayBuffer(96);
    const dbuf = shared ? sbuf : new ArrayBuffer(96);
    fill(sbuf); if (!shared) fill(dbuf);
    const sOff = ss * rnd(6), dOff = ds * rnd(6);
    const src = new S(sbuf, sOff, n), tgt = new D(dbuf, dOff, m);
    for (let i = 0; i < n; i++) if (rnd(3) === 0) src[i] = edges[rnd(edges.length)];
    const expected = new Uint8Array(new Uint8Array(dbuf)).buffer;
    const eview = new D(expected, dOff, m);
    if (sameBytes) {
      const bytes = Array.from(new Uint8Array(sbuf, sOff, n * ss));
      const e8 = new Uint8Array(expected);
      for (let i = 0; i < bytes.length; i++) e8[dOff + off * ds + i] = bytes[i];
    } else {
      const vals = Array.from(src);
      for (let i = 0; i < n; i++) eview[off + i] = vals[i];
    }
    tgt.set(src, off);
    if (!same(dbuf, expected)) return S.name + '->' + D.name + ' shared=' + shared + ' n=' + n + ' m=' + m + ' off=' + off + ' sOff=' + sOff + ' dOff=' + dOff;
  }
  return '';
}
";
    let mut agent = agent_with(unbounded()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &format!("{SETUP} 'ok'")),
        text("ok")
    );
    let mut cases = 0;
    let mut bad = Vec::new();
    for pair in 0..(100 + 4) {
        let (s, d) = if pair < 100 {
            (
                format!("TYPES[{}]", pair / 10),
                format!("TYPES[{}]", pair % 10),
            )
        } else {
            (
                format!("BIG[{}]", (pair - 100) / 2),
                format!("BIG[{}]", (pair - 100) % 2),
            )
        };
        // With a collection at every safe point a case takes 0.1 s of CPU: one case for a fifth
        // of the pairs.
        let count = if cfg!(feature = "collect-every-safe-point") {
            if pair % 5 != 0 {
                continue;
            }
            1
        } else {
            3
        };
        let got = eval_text(&mut agent, &realm, &format!("pair({s}, {d}, {count})"));
        cases += count;
        if got != text("") {
            bad.push(format!("{got:?}"));
        }
    }
    assert!(
        cases
            >= if cfg!(feature = "collect-every-safe-point") {
                20
            } else {
                300
            }
    );
    assert!(
        bad.is_empty(),
        "{} mismatches in {cases} cases: {}",
        bad.len(),
        bad.join("\n")
    );
}

fn completion_root(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> swell::Root {
    match eval(agent, realm, source) {
        HostOutcome::Normal(root) | HostOutcome::Throw(root) => root,
        HostOutcome::Terminated(termination) => panic!("{source} ended in {termination:?}"),
    }
}

/// The realm of the errors: the realm of the function that runs `set`.
#[test]
fn set_throws_the_errors_of_its_own_realm() {
    let mut agent = agent_with(unbounded()).unwrap();
    let a = new_realm(&mut agent);
    let b = new_realm(&mut agent);
    let pack = completion_root(
        &mut agent,
        &b,
        "[Object.getPrototypeOf(Uint8Array).prototype.set, TypeError, RangeError]",
    );
    let probe = completion_root(
        &mut agent,
        &a,
        "(function (pack) {
           const [setB, TE, RE] = pack;
           const which = (f) => { try { f(); return 'none'; } catch (e) {
             if (e instanceof TE || e instanceof RE) return 'B';
             if (e instanceof TypeError || e instanceof RangeError) return 'A';
             return '?'; } };
           const out = [];
           out.push(which(() => setB.call(new Uint8Array(2), null)));
           out.push(which(() => setB.call(new Uint8Array(2), [1], -1)));
           out.push(which(() => setB.call({}, [])));
           out.push(which(() => setB.call(new Uint8Array(1), [1, 2])));
           out.push(which(() => setB.call(new Uint8Array(1), new Uint8Array(2))));
           out.push(which(() => setB.call(new Uint8Array(1), new BigInt64Array(1))));
           const buf = new ArrayBuffer(4);
           out.push(which(() => setB.call(new Uint8Array(buf), [1], { valueOf() { buf.transfer(); return 0; } })));
           return out.join();
         })",
    );
    let undefined = agent
        .with_cx(&a, |cx| cx.root(swell::Value::Undefined).unwrap())
        .unwrap();
    let outcome = agent.call(&a, &probe, &undefined, &[&pack]).unwrap();
    assert_eq!(
        support::script::describe(&mut agent, &a, outcome),
        text("B,B,B,B,B,B,B")
    );
}

/// Source primitive wrappers whose accessors run script; elements whose conversions run script
/// at a point where only the Rust locals hold the value. With a collection at every safe point.
#[test]
fn set_keeps_the_wrapper_and_the_value_across_collections() {
    check(&[
        (
            "number wrapper with accessors on the prototype",
            "Object.defineProperty(Number.prototype, 'length', { get() { return 3; }, configurable: true });
             for (let i = 0; i < 3; i++) Object.defineProperty(Number.prototype, i, { get() { churn(); return { valueOf() { churn(); return 10 + i; } }; }, configurable: true });
             const t = new Uint8Array(4); t.set(5, 1); Array.from(t).join()",
            "0,10,11,12",
        ),
        (
            "value converted through a getter of Symbol.toPrimitive",
            "const t = new Uint8Array(3);
             t.set({ length: 3, get 0() { return { get [Symbol.toPrimitive]() { churn(); return undefined; }, valueOf() { return 7; } }; },
                     get 1() { return { get valueOf() { churn(); return () => 8; } }; },
                     get 2() { return { valueOf: undefined, toString() { churn(); return '9'; } }; } });
             Array.from(t).join()",
            "7,8,9",
        ),
        (
            "toPrimitive getter answering a fresh function",
            "const t = new Uint8Array(2);
             t.set({ length: 2, get 0() { return { get [Symbol.toPrimitive]() { churn(); return () => 7; } }; },
                     get 1() { return { get [Symbol.toPrimitive]() { return function () { churn(); return 8; }; } }; } });
             Array.from(t).join()",
            "7,8",
        ),
        (
            "bigint through a getter",
            "const t = new BigInt64Array(2);
             t.set({ length: 2, get 0() { return { get [Symbol.toPrimitive]() { churn(); return undefined; }, valueOf() { churn(); return 2n ** 70n + 5n; } }; }, get 1() { return { toString() { churn(); return '12'; }, valueOf: undefined }; } });
             Array.from(t, String).join()",
            "5,12",
        ),
        (
            "proxy answering fresh objects",
            "const t = new Uint8Array(3); t.set(new Proxy({ length: 3 }, { get(o, k) { return k === 'length' ? 3 : { valueOf() { churn(); return 4; } }; } })); Array.from(t).join()",
            "4,4,4",
        ),
        (
            "string wrapper",
            "const t = new Float64Array(4); t.set('1234'); Array.from(t).join()",
            "1,2,3,4",
        ),
    ]);
}

/// Each path ends in the step budget on a long source and leaves the agent usable.
#[test]
fn set_ends_in_the_step_budget_on_every_path_and_leaves_the_agent_usable() {
    for (label, setup, script) in [
        (
            "array-like",
            ["'ok'", "'ok'"],
            "new Uint8Array(2 ** 17).set({ length: 2 ** 17 })",
        ),
        (
            "other type",
            ["'ok'", "'ok'"],
            "new Float32Array(2 ** 17).set(new Uint8Array(2 ** 17))",
        ),
        (
            "same type bytes",
            [
                "var a = new Uint8Array(2 ** 21); 'ok'",
                "var c = new Uint8Array(2 ** 21); 'ok'",
            ],
            "for (let i = 0; i < 3; i++) a.set(c)",
        ),
        (
            "bigint pair bytes",
            [
                "var a = new BigUint64Array(2 ** 18); 'ok'",
                "var c = new BigInt64Array(2 ** 18); 'ok'",
            ],
            "for (let i = 0; i < 3; i++) a.set(c)",
        ),
        (
            "own buffer read loop",
            ["'ok'", "'ok'"],
            "const b = new ArrayBuffer(2 ** 17); new Int8Array(b).set(new Uint8Array(b))",
        ),
        (
            "own buffer same type",
            ["var b = new ArrayBuffer(2 ** 21); 'ok'", "'ok'"],
            "for (let i = 0; i < 5; i++) new Uint8Array(b, 0, 2 ** 20).set(new Uint8Array(b, 2 ** 20, 2 ** 20))",
        ),
    ] {
        let mut limits = limits();
        limits.steps_per_entry = 1 << 16;
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        for setup in setup {
            assert_eq!(
                eval_text(&mut agent, &realm, setup),
                text("ok"),
                "{label} setup"
            );
        }
        let out = eval_text(&mut agent, &realm, script);
        assert_eq!(out, Outcome::Terminated(Termination::StepBudget), "{label}");
        assert_eq!(agent.state(), AgentState::Alive, "{label}");
        assert_eq!(
            eval_text(&mut agent, &realm, "'' + (1 + 1)"),
            text("2"),
            "{label}"
        );
    }
}

/// The answer of `op` after `setup` and the rise of `heap_bytes()` it leaves, before any
/// collection.
fn bigint_case(label: &str, setup: &str, op: &str) -> (Outcome, i64) {
    let mut agent = agent_with(unbounded()).unwrap();
    let realm = new_realm(&mut agent);
    let out = eval_text(&mut agent, &realm, setup);
    assert!(matches!(out, Outcome::Normal(_)), "{label} setup: {out:?}");
    let before = agent.heap_bytes().unwrap();
    let out = eval_text(&mut agent, &realm, op);
    let rise = i64::try_from(agent.heap_bytes().unwrap()).unwrap() - i64::try_from(before).unwrap();
    (out, rise)
}

/// A source of BigInts, of bytes that are read as BigInts, of Strings or of Booleans makes no
/// BigInt record for each element (the loop has no safe point, so each would stay until it
/// ends): over 16,384 elements the heap rises by under 64 KiB for a byte-moving pair, a source
/// in the target's own buffer and an Array of one BigInt, of Strings or of Booleans. Default
/// mode only: with a collection at every safe point the setup alone takes minutes.
#[test]
fn set_from_a_bigint_source_allocates_nothing_an_element() {
    if cfg!(feature = "collect-every-safe-point") {
        // The item is the default mode; with a collection at every safe point it takes minutes.
        return;
    }
    let typed = "var a = new BigUint64Array(16384), b = new BigInt64Array(16384); 'ok'";
    let mut bad = Vec::new();
    for (label, setup, op) in [
        ("BigInt64 into BigUint64", typed, "a.set(b); 'ok'"),
        ("BigUint64 into BigInt64", typed, "b.set(a); 'ok'"),
        (
            "BigInt64 into BigInt64, other buffer",
            "var b = new BigInt64Array(16384), c = new BigInt64Array(16384); 'ok'",
            "b.set(c); 'ok'",
        ),
        (
            "same type, same buffer, overlapping",
            "var buf = new ArrayBuffer(16384 * 16); var x = new BigInt64Array(buf); 'ok'",
            "x.set(new BigInt64Array(buf, 8, 16383)); 'ok'",
        ),
        (
            "BigInt64 into BigUint64, same buffer",
            "var buf = new ArrayBuffer(16384 * 16); var x = new BigUint64Array(buf), y = new BigInt64Array(buf, 0, 16384); 'ok'",
            "x.set(y, 1); 'ok'",
        ),
        (
            "plain Array of one BigInt repeated",
            "var a = new BigInt64Array(16384), arr = new Array(16384).fill(5n); 'ok'",
            "a.set(arr); 'ok'",
        ),
        (
            "plain Array of Strings",
            "var a = new BigInt64Array(16384), arr = new Array(16384).fill('7'); 'ok'",
            "a.set(arr); 'ok'",
        ),
        (
            "plain Array of Booleans",
            "var a = new BigInt64Array(16384), arr = new Array(16384).fill(true); 'ok'",
            "a.set(arr); 'ok'",
        ),
    ] {
        let (out, rise) = bigint_case(label, setup, op);
        if out != text("ok") || rise > 64 * 1024 {
            bad.push(format!("{label}: {out:?}, heap rose by {rise}"));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// `SetTypedArrayFromArrayLike` (`#sec-settypedarrayfromarraylike`) charges one step for each
/// element it reads: `new Uint8Array(2 ** 22)` alone is `Normal` under a step budget of 2^18
/// (the construction charges 2^16 steps, one for each 64 bytes of the buffer), and
/// `new Uint8Array(2 ** 22).set({ length: 2 ** 22 })` under the same budget ends in
/// `Terminated(StepBudget)`.
#[test]
fn set_from_a_long_array_like_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 18;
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

/// The steps for each element the array-like path takes, pinned on two sources and said by whose
/// they are: the loop's one step an element is the same for both; the `Get` of a filled Array
/// costs none, so its element costs 1; the `Get` of a missing key of a plain object takes one
/// step for the hop to `Object.prototype`, so its element costs 2. (The buffer's one step per 64
/// bytes falls out of the integer division of the plain object's measure, and the filled Array's
/// is the difference of the script with and without the `set`.) A charge taken out of the loop
/// shows in both.
#[test]
fn each_element_set_from_an_array_like_costs_the_steps_of_its_loop_and_its_get() {
    const N: u64 = 2048;
    let per = |make: &dyn Fn(u64) -> String| (steps_of(&make(2 * N)) - steps_of(&make(N))) / N;
    let plain = per(&|n| format!("new Uint8Array({n}).set({{ length: {n} }}); 'x'"));
    assert_eq!(
        plain, 2,
        "a plain object: the loop's step and the hop of Get"
    );
    let filled =
        per(&|n| format!("const a = new Array({n}).fill(1); new Uint8Array({n}).set(a); 'x'"))
            - per(&|n| format!("const a = new Array({n}).fill(1); new Uint8Array({n}); 'x'"));
    assert_eq!(filled, 1, "a filled Array: the loop's step alone");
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

/// A source of another type in the target's own buffer is cloned first (step 16 of the clause):
/// one step per 64 bytes for the clone and one step per element for the loop that reads from it.
/// The steps of `Int8Array(b).set(new Uint8Array(b))` over a buffer of `n` bytes at `2 * n` less
/// those at `n` are `n` for the elements, `n / 64` for the clone and `n / 64` for the buffer
/// that the script makes.
#[test]
fn set_from_the_targets_own_buffer_charges_the_clone_and_the_loop() {
    const N: u64 = 4096;
    let script = |n: u64| {
        format!("const b = new ArrayBuffer({n}); new Int8Array(b).set(new Uint8Array(b)); 'x'")
    };
    assert_eq!(
        steps_of(&script(2 * N)) - steps_of(&script(N)),
        N + 2 * (N / 64)
    );
}

/// The clone of a source in the target's own buffer is charged to the memory budget before it is
/// made, and one the budget refuses is a `RangeError` the script can catch (step 16: a clone
/// that cannot be made): over a buffer of 2^25 bytes under the 64 MiB of the test limits the
/// clone of 32 MiB is refused; the agent stays `Alive`, the target is as it was, nothing stays
/// charged by a second attempt and the next entry runs.
#[test]
fn set_from_the_targets_own_buffer_over_the_memory_budget_throws_a_range_error() {
    const ATTEMPT: &str = "var r; try { new Int8Array(b).set(new Uint8Array(b)); r = 'done'; } \
                           catch (e) { r = e instanceof RangeError ? 'RangeError' : e.name; } \
                           r + ',' + w[0] + w[1] + w[2 ** 25 - 1]";
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "const b = new ArrayBuffer(2 ** 25); const w = new Uint8Array(b); \
             w[0] = 1; w[1] = 2; w[2 ** 25 - 1] = 3; 'ok'"
        ),
        text("ok")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, ATTEMPT),
        text("RangeError,123")
    );
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, ATTEMPT),
        text("RangeError,123")
    );
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before, "nothing stays charged");
    assert_eq!(eval_text(&mut agent, &realm, "'' + (1 + 1)"), text("2"));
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

/// The places of the bytes: a source before the target in one buffer, one after it with a wider
/// target (each read from the clone, so that a write does not reach a byte not read yet), a
/// target at a byte offset for a byte copy and for a conversion, the offset in elements of the
/// target's size with a source of another size, and a conversion of a float into an integer type
/// of the same size, which is not a byte copy.
#[test]
fn set_puts_each_element_at_the_offset_of_the_target_and_reads_the_clone_not_the_buffer() {
    answers(
        "const out = [];
         const before = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]);
         new Int16Array(before.buffer, 2, 3).set(new Uint8Array(before.buffer, 0, 3));
         out.push(Array.from(before).join(''));
         const after = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]);
         new Int16Array(after.buffer, 0, 3).set(new Uint8Array(after.buffer, 1, 3));
         out.push(Array.from(after).join(''));
         const copy = new Uint8Array(8);
         new Uint8Array(copy.buffer, 4, 2).set(new Uint8Array([9, 8]));
         out.push(Array.from(copy).join(''));
         const convert = new Uint8Array(8);
         new Uint16Array(convert.buffer, 2, 2).set(new Uint8Array([7, 8]));
         out.push(Array.from(convert).join(''));
         const f = new Float32Array(4);
         f.set(new Uint8Array([1, 2]), 1);
         out.push(Array.from(f).join());
         const i = new Int32Array(1);
         i.set(new Float32Array([1.5]));
         out.push(i[0]);
         out.join(' ')",
        "12102030 20304078 00009800 00708000 0,1,2,0 1",
    );
}

/// 100 calls ended by the step budget inside the clone, 100 ended inside the loop over the clone
/// and 100 that complete, each over a buffer of 4,096 bytes, leave nothing charged: the clone is
/// given back on every way out (the heap and the live bytes, after two collections, rise by less
/// than the 100 clones would take).
#[test]
fn the_own_buffer_clone_is_given_back_on_every_way_out() {
    const CALL: &str = "var b = new ArrayBuffer(4096); new Int8Array(b).set(new Uint8Array(b))";
    let whole = {
        let mut agent = agent().unwrap();
        let realm = new_realm(&mut agent);
        eval_text(&mut agent, &realm, CALL);
        agent.last_entry_steps().unwrap()
    };
    // The call takes a few steps of its own, 64 for the buffer, 64 for the clone and 4,096 for
    // the loop over it: a budget of the whole less 4,128 ends inside the clone, one of the whole
    // less 2,048 ends inside the loop.
    for (label, budget) in [
        ("in the clone", whole - 4128),
        ("in the loop", whole - 2048),
        ("complete", 1_000_000),
    ] {
        let mut limits = limits();
        limits.steps_per_entry = budget;
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let expected = if budget == 1_000_000 {
            Outcome::Normal("undefined".to_string())
        } else {
            Outcome::Terminated(Termination::StepBudget)
        };
        for _ in 0..20 {
            assert_eq!(eval_text(&mut agent, &realm, CALL), expected, "{label}");
        }
        agent.collect().unwrap();
        agent.collect().unwrap();
        let heap = agent.heap_bytes().unwrap();
        let live = agent.live_bytes().unwrap();
        for _ in 0..100 {
            assert_eq!(eval_text(&mut agent, &realm, CALL), expected, "{label}");
        }
        agent.collect().unwrap();
        agent.collect().unwrap();
        let (heap_rise, live_rise) = (
            agent.heap_bytes().unwrap().cast_signed() - heap.cast_signed(),
            agent.live_bytes().unwrap().cast_signed() - live.cast_signed(),
        );
        assert!(heap_rise.abs() < 16 * 1024, "{label}: heap {heap_rise}");
        assert!(live_rise.abs() < 16 * 1024, "{label}: live {live_rise}");
    }
}

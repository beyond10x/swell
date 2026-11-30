//! Cases over the typed arrays of `story:typed-array-ground`, in script: handles across
//! safe points, a resizable buffer and the witness, the ordinary paths that meet a typed array
//! and the clauses of the constructors. Every script answers the list of its failed checks, empty
//! when all held. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::AgentState;

/// The prelude: `THIN` is true when every safe point collects, where a run is some hundred times
/// slower: a case that loops over a list of keys or names then takes the first of them; `eq`
/// records a failed check, `thr` names what a function throws, `run` answers the failed checks of
/// a function.
const PRELUDE: &str = "var F = [];
function eq(n, a, b) { if (!Object.is(a, b)) { F.push(n + ': got ' + String(a) + ', want ' + String(b)); } }
function thr(f) { try { f(); return 'none'; } catch (e) { return e === null || typeof e !== 'object' ? 'thrown ' + String(e) : e.constructor.name; } }
function run(f) { F = []; try { f(); } catch (e) { F.push('uncaught: ' + (e && e.constructor && e.constructor.name) + ' ' + (e && e.message)); } return F.join(' | '); }
var lenGet = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Int8Array.prototype), 'length').get;
function len(x) { return lenGet.call(x); }
function j(x, s) { return Array.prototype.join.call(x, s); }
'ready'";

/// Run each `(name, body)` in a fresh function after the prelude, in one agent; every body must
/// leave no failed check. A mismatch of any is reported with all the others.
fn all_hold(cases: &[(&str, &str)]) {
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "var THIN = {};\n{PRELUDE}",
                cfg!(feature = "collect-every-safe-point")
            )
        ),
        Outcome::Normal("\"ready\"".to_string())
    );
    let mut report = Vec::new();
    for (name, body) in cases {
        let script = format!("run(function () {{\n{body}\n}})");
        let outcome = eval_text(&mut agent, &realm, &script);
        if outcome != Outcome::Normal("\"\"".to_string()) {
            report.push(format!("{name}: {outcome:?}"));
        }
        assert_eq!(agent.state(), AgentState::Alive, "{name}");
    }
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

/// A prototype that a getter of NewTarget answers fresh each time is the prototype of the result,
/// in every argument form (the handle is kept across the safe points of the conversions).
#[test]
fn a_fresh_prototype_from_a_getter_is_the_prototype_of_the_result() {
    all_hold(&[(
        "fresh prototype from a getter, no argument, a primitive, a typed array",
        "var made = [];
             var nt = new Proxy(function () {}, { get(t, k, r) {
               if (k === 'prototype') { var p = { n: made.length }; made.push(p); return p; }
               return Reflect.get(t, k, r); } });
             for (var i = 0; i < (THIN ? 2 : 6); i++) {
               var a = Reflect.construct(Uint8Array, [1 << 10], nt);
               eq('proto length ' + i, Object.getPrototypeOf(a), made[made.length - 1]);
               eq('n ' + i, a.n, made.length - 1);
               var b = Reflect.construct(Float64Array, [], nt);
               eq('proto none ' + i, Object.getPrototypeOf(b), made[made.length - 1]);
               var c = Reflect.construct(Int16Array, ['16'], nt);
               eq('proto string ' + i, Object.getPrototypeOf(c), made[made.length - 1]);
               eq('len string ' + i, len(c), 16);
               var d = Reflect.construct(Float32Array, [new Uint8Array(32)], nt);
               eq('proto typed ' + i, Object.getPrototypeOf(d), made[made.length - 1]);
               var e = Reflect.construct(Uint8Array, [[1, 2, 3]], nt);
               eq('proto list ' + i, Object.getPrototypeOf(e), made[made.length - 1]);
               eq('list ' + i, e[2], 3);
               var f = Reflect.construct(Uint8Array, [new ArrayBuffer(8), 2], nt);
               eq('proto buffer ' + i, Object.getPrototypeOf(f), made[made.length - 1]);
               eq('buffer len ' + i, len(f), 6);
             }",
    )]);
}

/// A BigInt element reaches the caller from every read.
#[test]
fn a_bigint_element_reaches_the_caller_from_every_read() {
    all_hold(&[(
        "a BigInt element reaches the caller from every read",
        "var b = new BigInt64Array([1n, -2n, 3n]);
             var s = []; for (var x of b) { s.push(x); }
             eq('for of', s.join(), '1,-2,3');
             eq('entries', Array.from(b.entries()).join(), '0,1,1,-2,2,3');
             eq('descriptor', Object.getOwnPropertyDescriptor(b, '1').value, -2n);
             eq('Object.entries', Object.entries(b).join(), '0,1,1,-2,2,3');
             eq('assign', Object.assign({}, b)[2], 3n);
             var v = { valueOf() { return 5n; } };
             b[0] = v; eq('set', b[0], 5n);
             var u = new BigUint64Array(b); eq('copy', u[1], 18446744073709551614n);
             eq('from list', new BigInt64Array([7n, { valueOf() { return 8n; } }])[1], 8n);
             eq('from iterable', new BigUint64Array(new Set([1n, 2n]))[1], 2n);
             eq('spread', [...b].join(), '5,-2,3');
             var [p, q] = b; eq('destructure', p + q, 3n);",
    )]);
}

/// A getter that answers a fresh String or object for each element.
#[test]
fn a_getter_that_answers_a_fresh_value_for_each_element_is_converted() {
    all_hold(&[(
        "a getter that answers a fresh String or object for each element",
        "var n = THIN ? 20 : 50; var like = { length: n };
             for (var i = 0; i < n; i++) { (function (i) { Object.defineProperty(like, i,
               { get() { return { valueOf() { return String(i) + '0'; } }; } }); })(i); }
             var t = new Uint16Array(like);
             eq('a', t[n - 1], (n - 1) * 10);
             var like2 = { length: 20 };
             for (var i = 0; i < 20; i++) { (function (i) { Object.defineProperty(like2, i,
               { get() { return 'x'.repeat(i) + '1'; } }); })(i); }
             var t2 = new Float64Array(like2);
             eq('b', t2[0], 1); eq('c', Number.isNaN(t2[3]), true);",
    )]);
}

/// A failing element leaves nothing kept.
#[test]
fn a_failing_element_leaves_nothing_kept() {
    all_hold(&[
        (
            "a failing element leaves nothing kept",
            "var big = new Array(300).fill(1);
             big[150] = { valueOf() { throw new RangeError('boom'); } };
             for (var i = 0; i < (THIN ? 2 : 4); i++) {
               eq('iterable ' + i, thr(function () { new Uint8Array(big); }), 'RangeError');
               eq('arraylike ' + i, thr(function () { new Uint8Array({ length: 300, get 150() { throw new RangeError('x'); } }); }), 'RangeError');
               eq('bigint ' + i, thr(function () { new BigInt64Array([1n, 2]); }), 'TypeError');
               eq('typed ' + i, thr(function () { new BigInt64Array(new Uint8Array(4)); }), 'TypeError');
             }",
        ),
    ]);
}

/// `busy` runs script, and `many` holds eight objects whose `valueOf` runs it: the elements of the
/// cases below, which read them while a collection may run at each safe point.
const BUSY_AND_MANY: &str = "function busy() { var s = 0; for (var i = 0; i < 6; i++) { s += i; } return s; }
             var many = [];
             for (var i = 0; i < 8; i++) { (function (i) { many.push({ valueOf() { busy(); return i + 1; } }); })(i); }";

/// The list of an array stays alive while a valueOf runs script.
#[test]
fn the_list_of_an_array_stays_alive_while_a_value_of_runs_script() {
    all_hold(&[(
        "an array of objects",
        &format!(
            "{BUSY_AND_MANY}
             eq('array of objects', j(new Uint8Array(many)), '1,2,3,4,5,6,7,8');"
        ),
    )]);
}

/// The list of a Set stays alive while a valueOf runs script.
#[test]
fn the_list_of_a_set_stays_alive_while_a_value_of_runs_script() {
    all_hold(&[(
        "a Set of objects",
        &format!(
            "{BUSY_AND_MANY}
             eq('set of objects', j(new Float64Array(new Set(many))), '1,2,3,4,5,6,7,8');"
        ),
    )]);
}

/// The list of the keys of a Map stays alive while a valueOf runs script.
#[test]
fn the_list_of_the_keys_of_a_map_stays_alive_while_a_value_of_runs_script() {
    all_hold(&[(
        "the keys of a Map of objects",
        &format!(
            "{BUSY_AND_MANY}
             eq('map keys', j(new Int16Array(new Map(many.map(function (o) {{ return [o, 0]; }})).keys())), '1,2,3,4,5,6,7,8');"
        ),
    )]);
}

/// The iterator of a generator and the BigInts made by objects stay alive while script runs.
#[test]
fn the_iterator_of_a_generator_and_bigint_objects_stay_alive_while_script_runs() {
    all_hold(&[(
        "a generator of objects and BigInt objects",
        &format!(
            "{BUSY_AND_MANY}
             eq('generator of objects', j(new Uint32Array((function* () {{ for (var k = 0; k < 8; k++) {{ yield many[k]; }} }})())), '1,2,3,4,5,6,7,8');
             eq('bigint objects', j(new BigInt64Array(many.map(function (o, k) {{ return {{ valueOf() {{ busy(); return BigInt(k); }} }}; }}))), '0,1,2,3,4,5,6,7');"
        ),
    )]);
}

/// A fresh iterator whose results have getters that run script, and a `next` that deletes itself.
#[test]
fn a_fresh_iterator_and_a_next_that_deletes_itself_stay_alive_while_getters_run_script() {
    all_hold(&[(
        "an iterator made at each call, and a next the record holds",
        "function busy() { var s = 0; for (var i = 0; i < 6; i++) { s += i; } return s; }
             var src = { [Symbol.iterator]() { return { n: 0, next() {
               var k = this.n++;
               return k < 6 ? { done: false, get value() { busy(); return k + 1; } } : { done: true, get value() { busy(); } }; } }; } };
             eq('fresh iterator with getters on each result', j(new Uint8Array(src)), '1,2,3,4,5,6');
             var calls = 0;
             var src2 = { [Symbol.iterator]() {
               var o = { n: 0 };
               o.next = function () { delete o.next; calls++;
                 return this.n++ < 6 ? { done: false, get value() { busy(); return 7; } } : { done: true }; };
               return o; } };
             var r = thr(function () { new Uint8Array(src2); });
             eq('a next that deletes itself is the one called every step', [r, calls].join(), 'none,7');",
    )]);
}

/// A `next` read from a getter once stays alive while getters run script.
#[test]
fn a_next_read_from_a_getter_stays_alive_while_getters_run_script() {
    all_hold(&[(
        "a next from a getter",
        "function busy() { var s = 0; for (var i = 0; i < 6; i++) { s += i; } return s; }
             var src3 = { [Symbol.iterator]() { return { n: 0, get next() { var self = this; return function () {
               return self.n++ < 5 ? { done: false, get value() { busy(); return 2; } } : { done: true }; }; } }; } };
             eq('a next from a getter is read once and kept', j(new Uint8Array(src3)), '2,2,2,2,2');",
    )]);
}

/// The source of the iterator pair `P` and the iterators made from it, which only the record of the
/// call holds.
const ITERATOR_FROM_THE_PROTOTYPE: &str = "function busy() { var s = 0; for (var i = 0; i < 6; i++) { s += i; } return s; }
             var P = { next() { var k = this.n++;
               return k < 6 ? { done: false, get value() { busy(); return k + 10; } } : { done: true }; } };";

/// An iterator that only the record holds stays alive while getters run script.
#[test]
fn an_iterator_that_only_the_record_holds_stays_alive_while_getters_run_script() {
    all_hold(&[(
        "an iterator from the prototype",
        &format!(
            "{ITERATOR_FROM_THE_PROTOTYPE}
             var src4 = {{ [Symbol.iterator]() {{ var it = Object.create(P); it.n = 0; return it; }} }};
             eq('an iterator that only the record holds', j(new Uint8Array(src4)), '10,11,12,13,14,15');"
        ),
    )]);
}

/// A method that only the getter answered stays alive while getters run script.
#[test]
fn a_method_that_only_a_getter_answered_stays_alive_while_getters_run_script() {
    all_hold(&[(
        "a method from a getter",
        &format!(
            "{ITERATOR_FROM_THE_PROTOTYPE}
             var src5 = {{ get [Symbol.iterator]() {{ return function () {{ var it = Object.create(P); it.n = 0; return it; }}; }} }};
             eq('a method that only the getter answered', j(new Uint8Array(src5)), '10,11,12,13,14,15');"
        ),
    )]);
}

/// The lengths, byte lengths and offsets of five arrays over a resizable buffer in each state of the
/// buffer (the witness record).
#[test]
fn the_lengths_of_arrays_over_a_resizable_buffer_in_each_state_of_the_buffer() {
    all_hold(&[
        (
            "lengths in each state of the buffer",
            "var rab = new ArrayBuffer(16, { maxByteLength: 40 });
             var lt = new Uint8Array(rab, 4), lt16 = new Uint16Array(rab, 2),
                 fx = new Uint8Array(rab, 4, 8), z = new Uint8Array(rab, 16),
                 fx0 = new Uint8Array(rab, 8, 0);
             function snap(a) { return [a.length, a.byteLength, a.byteOffset].join('/'); }
             function st() { return [snap(lt), snap(lt16), snap(fx), snap(z), snap(fx0)].join(' '); }
             eq('16', st(), '12/12/4 7/14/2 8/8/4 0/0/16 0/0/8');
             rab.resize(10); eq('10', st(), '6/6/4 4/8/2 0/0/0 0/0/0 0/0/8');
             rab.resize(4); eq('4', st(), '0/0/4 1/2/2 0/0/0 0/0/0 0/0/0');
             rab.resize(3); eq('3', st(), '0/0/0 0/0/2 0/0/0 0/0/0 0/0/0');
             rab.resize(0); eq('0', st(), '0/0/0 0/0/0 0/0/0 0/0/0 0/0/0');
             rab.resize(9); eq('9', st(), '5/5/4 3/6/2 0/0/0 0/0/0 0/0/8');
             rab.resize(16); eq('16 again', st(), '12/12/4 7/14/2 8/8/4 0/0/16 0/0/8');
             rab.resize(40); eq('40', st(), '36/36/4 19/38/2 8/8/4 24/24/16 0/0/8');",
        ),
    ]);
}

/// Each operation on an array that is out of bounds and back.
#[test]
fn each_operation_on_an_array_that_is_out_of_bounds_and_back() {
    all_hold(&[
        (
            "each operation on an array that is out of bounds and back",
            "var rab = new ArrayBuffer(16, { maxByteLength: 16 });
             var fx = new Uint8Array(rab, 4, 8), lt = new Uint8Array(rab, 8);
             var u8 = new Uint8Array(rab); for (var i = 0; i < 16; i++) { u8[i] = 100 + i; }
             eq('in-bounds get', fx[0], 104); eq('lt get', lt[7], 115);
             eq('in', [0 in fx, 7 in fx, 8 in fx, 0 in lt, 8 in lt].join(), 'true,true,false,true,false');
             rab.resize(10);
             eq('oob fx get', fx[0], undefined); eq('lt get 1', lt[1], 109); eq('lt get 2', lt[2], undefined);
             eq('oob in', [0 in fx, 1 in lt, 2 in lt].join(), 'false,true,false');
             eq('oob keys', Object.keys(fx).length, 0); eq('lt keys', Object.keys(lt).join(), '0,1');
             eq('oob own', Reflect.ownKeys(fx).length, 0);
             eq('oob gopd', Object.getOwnPropertyDescriptor(fx, '0'), undefined);
             eq('oob define', Reflect.defineProperty(fx, '0', { value: 1 }), false);
             eq('oob define throws', thr(function () { Object.defineProperty(fx, '0', { value: 1 }); }), 'TypeError');
             eq('oob delete', Reflect.deleteProperty(fx, '0'), true);
             eq('lt delete in', Reflect.deleteProperty(lt, '1'), false);
             eq('lt delete out', Reflect.deleteProperty(lt, '2'), true);
             var calls = 0;
             fx[0] = { valueOf() { calls++; return 7; } };
             eq('oob write converts', calls, 1);
             lt[5] = { valueOf() { calls++; return 7; } };
             eq('lt out-of-range write converts', calls, 2);
             eq('write on oob keeps length', fx.length, 0);
             eq('Reflect.set oob', Reflect.set(fx, 0, 1), true);
             rab.resize(16);
             eq('back', [fx[0], fx.length, fx.byteOffset, lt[7]].join(), '104,8,4,0');
             eq('write did nothing', u8[4], 104);",
        ),
    ]);
}

/// A valueOf that shrinks or detaches the buffer: no write, no fault.
#[test]
fn a_value_of_that_shrinks_or_detaches_the_buffer_writes_nothing() {
    all_hold(&[
        (
            "a valueOf that shrinks or detaches the buffer: no write, no fault",
            "var rab = new ArrayBuffer(16, { maxByteLength: 16 });
             var fx = new Uint8Array(rab, 4, 8), lt = new Uint8Array(rab, 4);
             fx[7] = { valueOf() { rab.resize(10); return 99; } };
             eq('after shrink', fx.length, 0);
             lt[5] = { valueOf() { rab.resize(5); return 99; } };
             eq('lt after shrink', lt.length, 1);
             rab.resize(16);
             eq('nothing written', j(new Uint8Array(rab), '').replace(/0/g, ''), '');
             var buf = new ArrayBuffer(8); var t = new Uint8Array(buf);
             t[0] = { valueOf() { buf.transfer(); return 5; } };
             eq('detached', buf.detached, true);
             eq('detached length', t.length, 0);
             var big = new BigInt64Array(new ArrayBuffer(16));
             big[1] = { valueOf() { big.buffer.transfer(); return 5n; } };
             eq('detached big', big.length, 0);
             var buf2 = new ArrayBuffer(16, { maxByteLength: 16 }); var d = new Float64Array(buf2);
             Object.defineProperty(d, '1', { value: { valueOf() { buf2.resize(8); return 1.5; } } });
             eq('define shrinks', [d.length, d[0]].join(), '1,0');
             var s = new Uint8Array(buf2, 0, 2);
             Reflect.set(s, 1, { valueOf() { buf2.resize(1); return 1; } }, s);
             eq('set receiver', s.length, 0);",
        ),
    ]);
}

/// The Array Iterator after the array goes out of bounds, and after it ended.
#[test]
fn the_array_iterator_after_the_array_goes_out_of_bounds_and_after_it_ended() {
    all_hold(&[(
        "the Array Iterator after the array goes out of bounds, and after it ended",
        "var rab = new ArrayBuffer(8, { maxByteLength: 16 });
             var fx = new Uint8Array(rab, 4, 4), lt = new Uint8Array(rab);
             var it = fx.values(); it.next();
             rab.resize(6);
             eq('next after oob', thr(function () { it.next(); }), 'TypeError');
             rab.resize(8);
             eq('next back in bounds', it.next().done, false);
             var done = fx.values(); for (var i = 0; i < 4; i++) { done.next(); }
             eq('ended', done.next().done, true);
             rab.resize(2);
             eq('ended stays done after oob', done.next().done, true);
             rab.resize(16);
             eq('ended stays done after regrow', done.next().done, true);
             var tr = lt.values(); for (var i = 0; i < 16; i++) { tr.next(); }
             eq('tracking done', tr.next().done, true);
             rab.resize(0);
             eq('tracking done on empty', lt.values().next().done, true);
             var grow = lt.values(); eq('first', grow.next().done, true);
             rab.resize(16); eq('grown after done', grow.next().done, true);
             var b2 = new ArrayBuffer(4); var t2 = new Uint8Array(b2); var it2 = t2.values();
             for (var i = 0; i < 4; i++) { it2.next(); }
             eq('end', it2.next().done, true);
             b2.transfer();
             eq('ended then detached', it2.next().done, true);
             var b3 = new ArrayBuffer(4); var it3 = new Uint8Array(b3).entries(); it3.next();
             b3.transfer();
             eq('detached next', thr(function () { it3.next(); }), 'TypeError');",
    )]);
}

/// Prevent extensions, freeze and seal.
#[test]
fn prevent_extensions_freeze_and_seal_over_a_fixed_and_a_resizable_buffer() {
    all_hold(&[
        (
            "prevent extensions, freeze and seal",
            "var rab = new ArrayBuffer(8, { maxByteLength: 16 });
             var fixed = new ArrayBuffer(8);
             function pe(t) { return Reflect.preventExtensions(t); }
             eq('fixed 0', pe(new Uint8Array(fixed, 0, 0)), true);
             eq('fixed n', pe(new Uint8Array(fixed, 0, 4)), true);
             eq('fixed tracking-like on fixed buffer', pe(new Uint8Array(fixed)), true);
             eq('resizable, fixed length n', pe(new Uint8Array(rab, 0, 4)), false);
             eq('resizable, fixed length 0', pe(new Uint8Array(rab, 0, 0)), false);
             eq('tracking', pe(new Uint8Array(rab)), false);
             eq('tracking offset', pe(new Uint8Array(rab, 8)), false);
             eq('freeze 0', thr(function () { Object.freeze(new Uint8Array(fixed, 0, 0)); }), 'none');
             eq('freeze n', thr(function () { Object.freeze(new Uint8Array(fixed, 0, 2)); }), 'TypeError');
             eq('seal 0', thr(function () { Object.seal(new Uint8Array(fixed, 0, 0)); }), 'none');
             eq('seal n', thr(function () { Object.seal(new Uint8Array(fixed, 0, 2)); }), 'TypeError');
             eq('freeze tracking', thr(function () { Object.freeze(new Uint8Array(rab)); }), 'TypeError');
             eq('freeze tracking empty', thr(function () { Object.freeze(new Uint8Array(rab, 8)); }), 'TypeError');
             eq('seal resizable fixed 0', thr(function () { Object.seal(new Uint8Array(rab, 0, 0)); }), 'TypeError');
             eq('isExtensible', Object.isExtensible(new Uint8Array(rab)), true);
             var f = new Uint8Array(fixed, 0, 0); Object.preventExtensions(f);
             f.x = 1; eq('prevented', f.x, undefined); eq('isExtensible after', Object.isExtensible(f), false);
             var g = new Uint8Array(2); Object.preventExtensions(g); g[0] = 4; eq('still writable', g[0], 4);
             eq('frozen no', Object.isFrozen(g), false);
             var det = new ArrayBuffer(4); var dt = new Uint8Array(det, 0, 2); det.transfer();
             eq('detached fixed length', pe(dt), true);",
        ),
    ]);
}

/// A detached buffer makes an array out of bounds, also when it is empty or at offset 0.
#[test]
fn a_detached_buffer_makes_an_array_out_of_bounds_also_when_it_is_empty() {
    all_hold(&[
        (
            "a detached buffer makes an array out of bounds, also when it is empty or at offset 0",
            "var b = new ArrayBuffer(8); var z = new Uint8Array(b, 0, 0); b.transfer();
             eq('empty values', thr(function () { z.values(); }), 'TypeError');
             eq('empty entries', thr(function () { z.entries(); }), 'TypeError');
             eq('empty as source', thr(function () { new Uint8Array(z); }), 'TypeError');
             eq('empty as source of another type', thr(function () { new Float32Array(z); }), 'TypeError');
             var b2 = new ArrayBuffer(8); var e = new Uint8Array(b2, 8); b2.transfer();
             eq('at the end values', thr(function () { e.values(); }), 'TypeError');
             var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var tr = new Uint8Array(rab);
             rab.transfer();
             eq('tracking values', thr(function () { tr.values(); }), 'TypeError');
             eq('tracking as source', thr(function () { new Uint8Array(tr); }), 'TypeError');
             eq('tracking lengths', [tr.length, tr.byteLength, tr.byteOffset].join(), '0,0,0');
             var rab2 = new ArrayBuffer(8, { maxByteLength: 16 }); var tr2 = new Uint8Array(rab2, 8);
             rab2.transfer();
             eq('tracking at the end values', thr(function () { tr2.values(); }), 'TypeError');
             var b3 = new ArrayBuffer(8); var live = new Uint8Array(b3, 0, 0);
             eq('live empty values', thr(function () { live.values(); }), 'none');
             eq('live empty as source', new Uint8Array(live).length, 0);",
        ),
    ]);
}

/// A typed array as the prototype of an ordinary object: `for in`, get, `in`, and a set that
/// is invalid or valid.
#[test]
fn a_typed_array_as_the_prototype_of_an_ordinary_object() {
    all_hold(&[
        (
            "a typed array as the prototype of an ordinary object",
            "var u = new Uint8Array([10, 20, 30]);
             var o = Object.create(u);
             var ks = []; for (var k in o) { ks.push(k); }
             eq('for in', ks.join(), '0,1,2');
             eq('get', [o[0], o[2], o[3], o[-1], o[1.5]].join(), '10,30,,,');
             eq('in', [1 in o, 3 in o, -0 in o, '-0' in o, '1.5' in o, 'Infinity' in o].join(), 'true,false,true,false,false,false');
             o[1] = 5; eq('set own', [Object.prototype.hasOwnProperty.call(o, '1'), o[1], u[1]].join(), 'true,5,20');
             o[7] = 5; eq('invalid set', [Object.prototype.hasOwnProperty.call(o, '7'), o[7]].join(), 'false,');
             o['-0'] = 5; eq('-0 set', Object.prototype.hasOwnProperty.call(o, '-0'), false);
             o['1.5'] = 5; eq('1.5 set', Object.prototype.hasOwnProperty.call(o, '1.5'), false);
             o.Infinity = 5; eq('Infinity set', Object.prototype.hasOwnProperty.call(o, 'Infinity'), false);
             o.NaN = 5; eq('NaN set', Object.prototype.hasOwnProperty.call(o, 'NaN'), false);
             o.foo = 5; eq('foo set', Object.prototype.hasOwnProperty.call(o, 'foo'), true);
             eq('strict invalid set', (function () { 'use strict'; try { o[9] = 1; return 'none'; } catch (e) { return e.constructor.name; } })(), 'none');
             var oo = Object.create(o); eq('two deep', [oo[0], oo[1], oo[9], 2 in oo].join(), '10,5,,true');",
        ),
    ]);
}

/// A typed array as the prototype of an Array.
#[test]
fn a_typed_array_as_the_prototype_of_an_array() {
    all_hold(&[
        (
            "a typed array as the prototype of an Array",
            "var u = new Uint8Array([10, 20, 30]);
             var a = []; Object.setPrototypeOf(a, u);
             eq('get', [a[0], a[1], a[5], a.length].join(), '10,20,,0');
             eq('in', [1 in a, 5 in a].join(), 'true,false');
             a[9] = 1; eq('invalid index set leaves length', [a.length, Object.prototype.hasOwnProperty.call(a, '9')].join(), '0,false');
             a[1] = 7; eq('valid index defines own', [a.length, a[1], u[1], Object.prototype.hasOwnProperty.call(a, '1')].join(), '2,7,20,true');
             var b = [1, 2]; Object.setPrototypeOf(b, u); b[2] = 5; eq('append at a valid index', [b.length, b[2]].join(), '3,5');
             b[3] = 6; eq('append at an invalid index', [b.length, b[3]].join(), '3,');
             var ks = []; for (var k in a) { ks.push(k); } eq('for in', ks.join(), '1,0,2');",
        ),
    ]);
}

/// A polluted Object.prototype is never reached by a canonical numeric key.
#[test]
fn a_polluted_object_prototype_is_never_reached_by_a_canonical_numeric_key() {
    all_hold(&[
        (
            "a polluted Object.prototype is never reached by a canonical numeric key",
            "var keys = ['1.5', '-0', 'Infinity', '-Infinity', 'NaN', '1e+21', '1e-7', '4294967295', '9007199254740992', '-1', '5', '-1.7976931348623157e+308', '1.7976931348623157e+308'];
             if (THIN) { keys = keys.slice(0, 4).concat(keys.slice(-2)); }
             var u = new Uint8Array(3);
             for (var i = 0; i < keys.length; i++) { Object.defineProperty(Object.prototype, keys[i], { value: 'P', configurable: true, writable: true }); }
             var o = Object.create(u), a = []; Object.setPrototypeOf(a, u);
             var p = { __proto__: u };
             for (var i = 0; i < keys.length; i++) {
               var k = keys[i];
               eq('u ' + k, u[k], undefined); eq('o ' + k, o[k], undefined); eq('a ' + k, a[k], undefined);
               eq('p ' + k, p[k], undefined); eq('in u ' + k, k in u, false); eq('in o ' + k, k in o, false);
               eq('has u ' + k, Reflect.has(u, k), false);
               eq('get recv ' + k, Reflect.get(u, k, { x: 1 }), undefined);
             }
             for (var i = 0; i < keys.length; i++) { delete Object.prototype[keys[i]]; }",
        ),
    ]);
}

/// Canonical and not canonical numeric strings.
#[test]
fn canonical_and_not_canonical_numeric_strings_as_keys() {
    all_hold(&[
        (
            "canonical and not canonical numeric strings",
            "var u = new Uint8Array(2);
             var canon = ['-0', '1.5', 'Infinity', '-Infinity', 'NaN', '1e+21', '1e-7', '4294967295', '9007199254740992', '-1', '2', '1e+300', '-1.7976931348623157e+308', '-5e-324', '123456789012345680000', '0.1'];
             var plain = ['1.0', '+1', '01', '1e3', '0.0000001', '1234567890123456789012345', '9007199254740993', '0x1', ' 1', '1 ', '-', 'I', 'N', 'Inf', 'nan', '1e+', '.5', '5.', '-00', '1e21', '-0.0'];
             if (THIN) { canon = [canon[0], canon[1], canon[4], canon[7], canon[12]]; plain = [plain[0], plain[1], plain[5], plain[6], plain[10], plain[12]]; }
             for (var i = 0; i < canon.length; i++) { u[canon[i]] = 9; }
             eq('canonical stores nothing', Object.getOwnPropertyNames(u).join(), '0,1');
             for (var i = 0; i < plain.length; i++) { u[plain[i]] = i; }
             eq('plain are ordinary', Object.getOwnPropertyNames(u).join(), '0,1,' + plain.join());
             for (var i = 0; i < plain.length; i++) { eq('read ' + plain[i], u[plain[i]], i); eq('has ' + plain[i], plain[i] in u, true);
               eq('own ' + plain[i], Object.prototype.hasOwnProperty.call(u, plain[i]), true); }
             for (var i = 0; i < canon.length; i++) { eq('canon read ' + canon[i], u[canon[i]], undefined);
               eq('canon own ' + canon[i], Object.prototype.hasOwnProperty.call(u, canon[i]), false);
               eq('canon define ' + canon[i], Reflect.defineProperty(u, canon[i], { value: 1 }), false);
               eq('canon delete ' + canon[i], Reflect.deleteProperty(u, canon[i]), true);
               eq('canon gopd ' + canon[i], Object.getOwnPropertyDescriptor(u, canon[i]), undefined); }
             eq('delete plain', Reflect.deleteProperty(u, '1.0'), true);",
        ),
    ]);
}

/// The interpreter's own paths for an index key.
#[test]
fn the_interpreters_own_paths_for_an_index_key() {
    all_hold(&[
        (
            "the interpreter's own paths for an index key",
            "var u = new Uint8Array([10, 20, 30]);
             u[0]++; eq('postfix', u[0], 11); ++u[0]; eq('prefix', u[0], 12);
             u[0] += 5; eq('compound', u[0], 17); u[1] **= 2; eq('exp', u[1], 144);
             u[2] ||= 7; eq('or assign', u[2], 30); u[2] &&= 0; eq('and assign', u[2], 0);
             u[2] ??= 5; eq('nullish assign', u[2], 0);
             eq('call', thr(function () { u[0](); }), 'TypeError');
             eq('delete in', delete u[0], false); eq('delete out', delete u[5], true);
             eq('optional', [u?.[0], u?.[9]].join(), '17,');
             eq('in', [0 in u, 3 in u, -1 in u, 0.5 in u, (2 ** 32) in u, '2' in u, 2.0 in u].join(), 'true,false,false,false,false,true,true');
             var sum = 0; for (var i = 0; i < u.length; i++) { sum += u[i]; } eq('loop', sum, 161);
             var big = new Float64Array(2); big[0] = -0; eq('-0 kept', Object.is(big[0], -0), true);
             eq('computed', u['0'] + u[1.0] + u[2 - 1], 305);
             u[1] = 300; eq('wrap', u[1], 44);
             var key = { toString() { return '1'; } }; eq('toString key', u[key], 44);
             var sym = Symbol('s'); u[sym] = 5; eq('symbol', u[sym], 5);
             u.length = 9; eq('length setter-less', u.length, 3);
             eq('strict length', (function () { 'use strict'; try { u.length = 9; return 'none'; } catch (e) { return e.constructor.name; } })(), 'TypeError');
             eq('strict oob write', (function () { 'use strict'; try { u[10] = 9; return 'none'; } catch (e) { return e.constructor.name; } })(), 'none');
             eq('strict delete', (function () { 'use strict'; try { delete u[0]; return 'none'; } catch (e) { return e.constructor.name; } })(), 'TypeError');
             eq('strict delete oob', (function () { 'use strict'; try { delete u[10]; return 'none'; } catch (e) { return e.constructor.name; } })(), 'none');",
        ),
    ]);
}

/// Library functions that meet a typed array.
#[test]
fn library_functions_that_meet_a_typed_array() {
    all_hold(&[
        (
            "library functions that meet a typed array",
            "var u = new Uint8Array([10, 20, 30]);
             eq('isArray', Array.isArray(u), false);
             eq('join', Array.prototype.join.call(u), '10,20,30');
             eq('Array.from', Array.from(u).join('+'), '10+20+30');
             eq('spread', [...u].length, 3);
             var [a, b, c] = u; eq('destructure', a + b + c, 60);
             var { 0: z, length } = u; eq('object destructure', z + length, 13);
             eq('JSON', JSON.stringify(u), '{\"0\":10,\"1\":20,\"2\":30}');
             eq('assign', JSON.stringify(Object.assign({}, u)), '{\"0\":10,\"1\":20,\"2\":30}');
             eq('entries', JSON.stringify(Object.entries(u)), '[[\"0\",10],[\"1\",20],[\"2\",30]]');
             eq('values', Object.values(u).join(), '10,20,30');
             var cc = [].concat(u); eq('concat', [cc.length, cc[0] === u].join(), '1,true');
             eq('slice call', Array.prototype.slice.call(u, 1).join(), '20,30');
             eq('map call', Array.prototype.map.call(u, function (x) { return x + 1; }).join(), '11,21,31');
             eq('isView', [ArrayBuffer.isView(u), ArrayBuffer.isView(new Float16Array(1)), ArrayBuffer.isView(new ArrayBuffer(1)), ArrayBuffer.isView({}), ArrayBuffer.isView(new Proxy(u, {}))].join(), 'true,true,false,false,false');
             u.b = 1; u[Symbol.for('s1')] = 2; u.a = 3; u['1.0'] = 4;
             eq('ownKeys order', Reflect.ownKeys(u).map(String).join(), '0,1,2,b,a,1.0,Symbol(s1)');
             eq('keys', Object.keys(u).join(), '0,1,2,b,a,1.0');
             eq('names', Object.getOwnPropertyNames(u).join(), '0,1,2,b,a,1.0');
             eq('syms', Object.getOwnPropertySymbols(u).length, 1);
             eq('hasOwn', [Object.hasOwn(u, '1'), Object.hasOwn(u, '3'), Object.hasOwn(u, 'b')].join(), 'true,false,true');
             eq('toString', Object.prototype.toString.call(u), '[object Uint8Array]');
             eq('propertyIsEnumerable', [u.propertyIsEnumerable('0'), u.propertyIsEnumerable('3')].join(), 'true,false');
             eq('getOwnPropertyDescriptors', Object.getOwnPropertyDescriptors(u)[1].value, 20);
             eq('structured keys', Object.keys(Object.getOwnPropertyDescriptors(u)).join(), '0,1,2,b,a,1.0');",
        ),
    ]);
}

/// A Proxy over a typed array with no traps.
#[test]
fn a_proxy_over_a_typed_array_with_no_traps() {
    all_hold(&[
        (
            "a Proxy over a typed array with no traps",
            "var u = new Uint8Array([10, 20, 30]);
             var p = new Proxy(u, {});
             eq('get', [p[0], p[2], p[3], p[-1]].join(), '10,30,,');
             p[0] = 5; eq('set', u[0], 5);
             p[1] = 300; eq('set wraps', u[1], 44);
             p[7] = 1; eq('set oob', Object.keys(u).join(), '0,1,2');
             eq('keys', Object.keys(p).join(), '0,1,2');
             eq('in', [0 in p, 3 in p].join(), 'true,false');
             eq('length', thr(function () { p.length; }), 'TypeError');
             eq('gopd', Object.getOwnPropertyDescriptor(p, '1').value, 44);
             eq('define', Reflect.defineProperty(p, '2', { value: 9 }), true); eq('defined', u[2], 9);
             eq('define oob', Reflect.defineProperty(p, '5', { value: 9 }), false);
             eq('delete', [Reflect.deleteProperty(p, '0'), Reflect.deleteProperty(p, '5')].join(), 'false,true');
             eq('iterate', thr(function () { [...p]; }), 'TypeError');
             eq('Array.from', thr(function () { Array.from(p); }), 'TypeError');
             eq('preventExtensions', Reflect.preventExtensions(p), true);
             eq('isExtensible', Reflect.isExtensible(u), false);
             eq('toString', Object.prototype.toString.call(p), '[object Object]');",
        ),
    ]);
}

/// Each field of a descriptor a typed array refuses or takes.
#[test]
fn each_field_of_a_descriptor_a_typed_array_refuses_or_takes() {
    all_hold(&[
        (
            "each field of a descriptor a typed array refuses or takes",
            "var u = new Uint8Array(2);
             var d = function (desc) { return Reflect.defineProperty(u, '0', desc); };
             eq('writable false', d({ value: 1, writable: false }), false);
             eq('writable false alone', d({ writable: false }), false);
             eq('enumerable false', d({ value: 1, enumerable: false }), false);
             eq('configurable false', d({ value: 1, configurable: false }), false);
             eq('getter', d({ get() {} }), false);
             eq('setter', d({ set(v) {} }), false);
             eq('nothing was written', u[0], 0);
             eq('all true', d({ value: 9, writable: true, enumerable: true, configurable: true }), true);
             eq('all true wrote', u[0], 9);
             eq('empty', d({}), true); eq('empty keeps', u[0], 9);
             eq('value only', d({ value: 3 }), true); eq('value only wrote', u[0], 3);
             eq('writable true alone', d({ writable: true }), true);
             eq('configurable true alone', d({ configurable: true }), true);
             eq('enumerable true alone', d({ enumerable: true }), true);
             eq('negative zero key', Reflect.defineProperty(u, '-0', { value: 1 }), false);
             eq('descriptor of 0', JSON.stringify(Object.getOwnPropertyDescriptor(u, '0')), '{\"value\":3,\"writable\":true,\"enumerable\":true,\"configurable\":true}');",
        ),
    ]);
}

/// The prototype of NewTarget is read after ToIndex of a primitive length and before the
/// conversions of an object argument; a failing ToIndex reads nothing.
#[test]
fn the_prototype_is_read_after_to_index_and_before_an_object_argument() {
    all_hold(&[
        (
            "order: ToIndex of a primitive before the prototype, the prototype before an object",
            "var log = [];
             var nt = function () {}.bind();
             Object.defineProperty(nt, 'prototype', { get() { log.push('prototype'); return {}; } });
             eq('negative', thr(function () { Reflect.construct(Uint8Array, [-1], nt); }), 'RangeError');
             eq('symbol', thr(function () { Reflect.construct(Uint8Array, [Symbol()], nt); }), 'TypeError');
             eq('bigint', thr(function () { Reflect.construct(Uint8Array, [1n], nt); }), 'TypeError');
             eq('too long', thr(function () { Reflect.construct(Uint8Array, [2 ** 53], nt); }), 'RangeError');
             eq('no prototype read before the error', log.join(), '');
             Reflect.construct(Uint8Array, ['2'], nt); eq('after', log.join(), 'prototype');
             log = [];
             var order = [];
             var v = { valueOf() { order.push('valueOf'); return 2; } };
             Reflect.construct(Uint8Array, [v], nt);
             eq('object: prototype first', log.join(), 'prototype');
             var traps = [];
             var like = new Proxy({ length: 2, 0: 1, 1: 2 }, { get(t, k) { traps.push(String(k)); return t[k]; } });
             log = []; Reflect.construct(Uint8Array, [like], nt);
             eq('traps', log.join() + '/' + traps.join(), 'prototype/Symbol(Symbol.iterator),length,0,1');
             log = [];
             var ab = new ArrayBuffer(8);
             Reflect.construct(Uint8Array, [ab, { valueOf() { log.push('offset'); return 0; } }, { valueOf() { log.push('length'); return 2; } }], nt);
             eq('buffer order', log.join(), 'prototype,offset,length');",
        ),
    ]);
}

/// Iterator against length, null and not callable iterators.
#[test]
fn the_iterator_wins_over_the_length_and_a_null_or_bad_iterator_is_read_as_the_clause_says() {
    all_hold(&[
        (
            "iterator against length, null and not callable iterators",
            "var both = { length: 5, [Symbol.iterator]: function* () { yield 1; yield 2; } };
             eq('iterator wins', new Uint8Array(both).length, 2);
             eq('null iterator', j(new Uint8Array({ length: 2, 0: 7, 1: 8, [Symbol.iterator]: null })), '7,8');
             eq('undefined iterator', j(new Uint8Array({ length: 2, 0: 7, 1: 8, [Symbol.iterator]: undefined })), '7,8');
             eq('number iterator', thr(function () { new Uint8Array({ length: 2, [Symbol.iterator]: 5 }); }), 'TypeError');
             eq('object iterator', thr(function () { new Uint8Array({ [Symbol.iterator]: {} }); }), 'TypeError');
             eq('string source', j(new Uint8Array(new String('12'))), '1,2');
             eq('a function', new Uint8Array(function (a, b) {}).length, 2);
             eq('array-like with length -1', new Uint8Array({ length: -1 }).length, 0);
             eq('array-like with huge length', thr(function () { new Uint8Array({ length: 2 ** 53 - 1 }); }), 'RangeError');
             eq('array-like length 1e21', thr(function () { new Uint8Array({ length: 1e21 }); }), 'RangeError');
             eq('array-like length Infinity', thr(function () { new Uint8Array({ length: Infinity }); }), 'RangeError');
             eq('array-like length NaN', new Uint8Array({ length: NaN }).length, 0);
             eq('array-like length string', new Uint8Array({ length: '3' }).length, 3);
             eq('array-like length object', new Uint8Array({ length: { valueOf() { return 2; } } }).length, 2);
             eq('length throws', thr(function () { new Uint8Array({ get length() { throw new SyntaxError(); } }); }), 'SyntaxError');
             eq('iterator throws', thr(function () { new Uint8Array({ get [Symbol.iterator]() { throw new SyntaxError(); } }); }), 'SyntaxError');
             eq('next not callable', thr(function () { new Uint8Array({ [Symbol.iterator]() { return {}; } }); }), 'TypeError');
             eq('result not object', thr(function () { new Uint8Array({ [Symbol.iterator]() { return { next() { return 1; } }; } }); }), 'TypeError');
             var count = 0;
             eq('iterator returns close? no', thr(function () { new Uint8Array({ [Symbol.iterator]() { return { n: 0, next() { return this.n++ < 3 ? { done: false, value: { valueOf() { throw new SyntaxError(); } } } : { done: true }; }, return() { count++; return {}; } }; } }); }), 'SyntaxError');
             eq('return not called: the list is read to the end first', count, 0);",
        ),
    ]);
}

/// A typed array argument ignores its iterator; a Proxy and a DataView.
#[test]
fn a_typed_array_argument_ignores_its_iterator_but_a_proxy_and_a_data_view_do_not() {
    all_hold(&[
        (
            "a typed array argument ignores its iterator; a Proxy and a DataView",
            "var t = new Uint8Array([1, 2, 3]);
             Object.defineProperty(t, Symbol.iterator, { value: function* () { yield 9; } });
             eq('own iterator', j(new Uint8Array(t)), '1,2,3');
             var TA = Object.getPrototypeOf(Uint8Array);
             var saved = Object.getOwnPropertyDescriptor(TA.prototype, Symbol.iterator);
             delete TA.prototype[Symbol.iterator];
             eq('deleted', j(new Uint8Array(new Uint8Array([4, 5]))), '4,5');
             eq('deleted, other type', j(new Float32Array(new Uint8Array([4, 5]))), '4,5');
             Object.defineProperty(TA.prototype, Symbol.iterator, saved);
             eq('proxy', thr(function () { new Uint8Array(new Proxy(new Uint8Array(2), {})); }), 'TypeError');
             eq('proxy of an array', j(new Uint8Array(new Proxy([1, 2], {}))), '1,2');
             if (typeof DataView === 'function') {
               eq('dataview', new Uint8Array(new DataView(new ArrayBuffer(4))).length, 0);
             }",
        ),
    ]);
}

/// An ArrayBuffer whose offset or length valueOf detaches or resizes it.
#[test]
fn a_buffer_whose_offset_or_length_value_of_detaches_or_resizes_it() {
    all_hold(&[
        (
            "an ArrayBuffer whose offset or length valueOf detaches or resizes it",
            "var b = new ArrayBuffer(8);
             eq('offset detaches', thr(function () { new Uint8Array(b, { valueOf() { b.transfer(); return 0; } }); }), 'TypeError');
             var b2 = new ArrayBuffer(8);
             eq('length detaches', thr(function () { new Uint8Array(b2, 0, { valueOf() { b2.transfer(); return 2; } }); }), 'TypeError');
             var b3 = new ArrayBuffer(8);
             eq('offset detaches, length undefined', thr(function () { new Uint8Array(b3, { valueOf() { b3.transfer(); return 8; } }); }), 'TypeError');
             var rab = new ArrayBuffer(8, { maxByteLength: 32 });
             eq('offset shrinks', thr(function () { new Uint8Array(rab, { valueOf() { rab.resize(2); return 4; } }); }), 'RangeError');
             eq('length shrinks', thr(function () { new Uint8Array(rab, 0, { valueOf() { rab.resize(1); return 8; } }); }), 'RangeError');
             rab.resize(8);
             var t = new Uint8Array(rab, 0, { valueOf() { rab.resize(32); return 20; } });
             eq('length grows', t.length, 20);
             rab.resize(8);
             var t2 = new Uint8Array(rab, { valueOf() { rab.resize(16); return 8; } });
             eq('offset grows', [t2.length, t2.byteOffset].join(), '8,8');
             var t3 = new Uint16Array(rab, 0, undefined);
             eq('length undefined tracks', t3.length, 8);
             rab.resize(7); eq('tracks odd', t3.length, 3);
             var fx = new ArrayBuffer(7);
             eq('fixed not multiple', thr(function () { new Uint16Array(fx); }), 'RangeError');
             eq('fixed not multiple with length', new Uint16Array(fx, 0, 3).length, 3);
             eq('resizable not multiple ok', new Uint16Array(new ArrayBuffer(7, { maxByteLength: 8 })).length, 3);",
        ),
    ]);
}

/// Offset and length checks.
#[test]
fn the_offset_and_length_checks_of_the_buffer_form() {
    all_hold(&[
        (
            "offset and length checks",
            "var b = new ArrayBuffer(8);
             eq('offset not multiple', thr(function () { new Uint16Array(b, 1); }), 'RangeError');
             eq('offset at end', new Uint8Array(b, 8).length, 0);
             eq('offset past end', thr(function () { new Uint8Array(b, 9); }), 'RangeError');
             eq('offset NaN', new Uint8Array(b, NaN).length, 8);
             eq('offset negative', thr(function () { new Uint8Array(b, -1); }), 'RangeError');
             eq('offset -0.5', new Uint8Array(b, -0.5).length, 8);
             eq('offset string', new Uint8Array(b, '2').length, 6);
             eq('length too long', thr(function () { new Uint8Array(b, 4, 5); }), 'RangeError');
             eq('length exact', new Uint8Array(b, 4, 4).length, 4);
             eq('length huge', thr(function () { new Uint8Array(b, 0, 2 ** 53 - 1); }), 'RangeError');
             eq('length too big for ToIndex', thr(function () { new Uint8Array(b, 0, 2 ** 53); }), 'RangeError');
             eq('length zero at end', new Uint8Array(b, 8, 0).length, 0);
             eq('length Infinity', thr(function () { new Float64Array(b, 0, Infinity); }), 'RangeError');
             eq('length times size overflow', thr(function () { new Float64Array(b, 0, 2 ** 52); }), 'RangeError');
             eq('detached', thr(function () { var d = new ArrayBuffer(8); d.transfer(); new Uint8Array(d); }), 'TypeError');
             eq('detached, bad offset first', thr(function () { var d = new ArrayBuffer(8); d.transfer(); new Uint16Array(d, 1); }), 'RangeError');
             eq('detached, bad length first', thr(function () { var d = new ArrayBuffer(8); d.transfer(); new Uint16Array(d, 0, -1); }), 'RangeError');
             eq('offset above for tracking', thr(function () { new Uint8Array(new ArrayBuffer(4, { maxByteLength: 8 }), 5); }), 'RangeError');
             eq('offset at end for tracking', new Uint8Array(new ArrayBuffer(4, { maxByteLength: 8 }), 4).length, 0);
             eq('offset multiple but tracking buffer odd', new Uint16Array(new ArrayBuffer(5, { maxByteLength: 8 }), 2).length, 1);",
        ),
    ]);
}

/// A source typed array that is out of bounds or of the other content type.
#[test]
fn a_source_typed_array_that_is_out_of_bounds_or_of_the_other_content_type() {
    all_hold(&[
        (
            "a source typed array that is out of bounds or of the other content type",
            "var rab = new ArrayBuffer(8, { maxByteLength: 8 });
             var fx = new Uint8Array(rab, 4, 4); rab.resize(6);
             eq('oob source', thr(function () { new Uint8Array(fx); }), 'TypeError');
             eq('oob source, other type', thr(function () { new Float32Array(fx); }), 'TypeError');
             var tr = new Uint8Array(rab, 8 > 6 ? 6 : 0);
             eq('tracking at the end', new Uint8Array(tr).length, 0);
             rab.resize(3);
             eq('tracking oob', thr(function () { new Uint8Array(tr); }), 'TypeError');
             var d = new Uint8Array(4); d.buffer.transfer();
             eq('detached source', thr(function () { new Uint8Array(d); }), 'TypeError');
             eq('big from number', thr(function () { new BigInt64Array(new Float64Array(1)); }), 'TypeError');
             eq('number from big', thr(function () { new Float64Array(new BigUint64Array(1)); }), 'TypeError');
             eq('big from big', new BigUint64Array(new BigInt64Array([-1n]))[0], 18446744073709551615n);
             eq('same type shares nothing', (function () { var a = new Int16Array([1, 2]); var b = new Int16Array(a); return b.buffer !== a.buffer; })(), true);
             var src = new Uint8Array(new Uint8Array([1, 2, 3, 4, 5]).buffer, 1, 3);
             eq('copy of a view', j(new Uint16Array(src)), '2,3,4'); eq('copy keeps offset', new Uint8Array(src).buffer.byteLength, 3);
             var sub = new Float32Array(new Float64Array([1.5, 2.5e40, -0, NaN, 16777217]));
             eq('f64 to f32', [sub[0], sub[1], Object.is(sub[2], -0), sub[3], sub[4]].join(), '1.5,Infinity,true,NaN,16777216');",
        ),
    ]);
}

/// `%TypedArray%` is no function to call or construct, a subclass and a NewTarget whose prototype
/// is not an object.
#[test]
fn the_typed_array_intrinsic_a_subclass_and_a_new_target_with_another_prototype() {
    all_hold(&[
        (
            "%TypedArray%, subclassing, new.target of another realm, shape",
            "var TA = Object.getPrototypeOf(Uint8Array);
             eq('call TA', thr(function () { TA(); }), 'TypeError');
             eq('construct TA', thr(function () { new TA(); }), 'TypeError');
             eq('construct TA with args', thr(function () { new TA(2); }), 'TypeError');
             eq('Reflect.construct TA', thr(function () { Reflect.construct(TA, [], Uint8Array); }), 'TypeError');
             eq('call Uint8Array', thr(function () { Uint8Array(1); }), 'TypeError');
             eq('call with new.target undefined via Reflect', thr(function () { Uint8Array.call({}, 1); }), 'TypeError');
             class Sub extends Uint8Array { constructor(n) { super(n); this.tag = 'sub'; } }
             var s = new Sub(3);
             eq('subclass', [s.length, s.tag, Object.getPrototypeOf(s) === Sub.prototype, s instanceof Uint8Array, Object.prototype.toString.call(s)].join(), '3,sub,true,true,[object Uint8Array]');
             class Sub2 extends Float64Array {}
             eq('subclass of array', j(new Sub2([1.5, 2])), '1.5,2');
             var nt = function () {}.bind(); nt.prototype = null;
             var other = Reflect.construct(Uint8Array, [1], nt);
             eq('null prototype falls to the default', Object.getPrototypeOf(other), Uint8Array.prototype);
             var nt2 = function () {}.bind(); nt2.prototype = 5;
             eq('number prototype', Object.getPrototypeOf(Reflect.construct(Int8Array, [1], nt2)), Int8Array.prototype);
             ",
        ),
    ]);
}

/// The twelve constructors: the descriptors of the global, `BYTES_PER_ELEMENT`, `prototype`,
/// `constructor` and `length`, and their own names.
#[test]
fn the_twelve_constructors_have_the_properties_the_spec_gives() {
    all_hold(&[
        (
            "the descriptors of the constructors",
            "var TA = Object.getPrototypeOf(Uint8Array);
             var names = ['Int8Array', 'Uint8Array', 'Uint8ClampedArray', 'Int16Array', 'Uint16Array', 'Int32Array', 'Uint32Array', 'Float16Array', 'Float32Array', 'Float64Array', 'BigInt64Array', 'BigUint64Array'];
             if (THIN) { names = [names[0], names[7], names[10]]; }
             names.forEach(function (n) {
               var C = globalThis[n];
               var d = Object.getOwnPropertyDescriptor(globalThis, n);
               eq(n + ' global', [d.writable, d.enumerable, d.configurable].join(), 'true,false,true');
               var d1 = Object.getOwnPropertyDescriptor(C, 'BYTES_PER_ELEMENT');
               eq(n + ' BPE', [typeof d1.value, d1.writable, d1.enumerable, d1.configurable].join(), 'number,false,false,false');
               var d2 = Object.getOwnPropertyDescriptor(C.prototype, 'BYTES_PER_ELEMENT');
               eq(n + ' proto BPE', [d2.value === d1.value, d2.writable, d2.enumerable, d2.configurable].join(), 'true,false,false,false');
               var d3 = Object.getOwnPropertyDescriptor(C, 'prototype');
               eq(n + ' prototype', [d3.writable, d3.enumerable, d3.configurable].join(), 'false,false,false');
               var d4 = Object.getOwnPropertyDescriptor(C.prototype, 'constructor');
               eq(n + ' constructor', [d4.writable, d4.enumerable, d4.configurable].join(), 'true,false,true');
               eq(n + ' own names', Object.getOwnPropertyNames(C).sort().join(), n === 'Uint8Array' ? 'BYTES_PER_ELEMENT,fromBase64,fromHex,length,name,prototype' : 'BYTES_PER_ELEMENT,length,name,prototype');
               eq(n + ' proto own names', Object.getOwnPropertyNames(C.prototype).sort().join(), n === 'Uint8Array' ? 'BYTES_PER_ELEMENT,constructor,setFromBase64,setFromHex,toBase64,toHex' : 'BYTES_PER_ELEMENT,constructor');
               eq(n + ' length', [C.length, C.name].join(), '3,' + n);
               var dl = Object.getOwnPropertyDescriptor(C, 'length'); eq(n + ' length desc', [dl.writable, dl.enumerable, dl.configurable].join(), 'false,false,true');
             });
             ",
        ),
    ]);
}

/// The accessors of `%TypedArray%.prototype`, `@@toStringTag`, `@@species` and a detached array.
#[test]
fn the_accessors_of_the_prototype_the_tag_and_the_species_have_the_shape_the_spec_gives() {
    all_hold(&[
        (
            "the accessors of %TypedArray%.prototype",
            "var TA = Object.getPrototypeOf(Uint8Array);
             var ts = Object.getOwnPropertyDescriptor(TA.prototype, Symbol.toStringTag);
             eq('toStringTag', [ts.set, ts.enumerable, ts.configurable, ts.get.length, ts.get.name].join(), ',false,true,0,get [Symbol.toStringTag]');
             eq('toStringTag other this', [ts.get.call({}), ts.get.call(null), ts.get.call(undefined), ts.get.call(new ArrayBuffer(1)), ts.get.call(new Proxy(new Uint8Array(1), {}))].join(), ',,,,');
             eq('toStringTag typed', ts.get.call(new BigUint64Array(1)), 'BigUint64Array');
             var sp = Object.getOwnPropertyDescriptor(TA, Symbol.species);
             eq('species', [sp.set, sp.enumerable, sp.configurable, sp.get.call(5), sp.get.name].join(), ',false,true,5,get [Symbol.species]');
             ['buffer', 'byteLength', 'byteOffset', 'length'].forEach(function (k) {
               var g = Object.getOwnPropertyDescriptor(TA.prototype, k).get;
               eq(k + ' throws for a non typed array', thr(function () { g.call({}); }), 'TypeError');
               eq(k + ' throws for a DataView-like', thr(function () { g.call(new ArrayBuffer(1)); }), 'TypeError');
               eq(k + ' throws for a proxy', thr(function () { g.call(new Proxy(new Uint8Array(1), {})); }), 'TypeError');
               eq(k + ' name', g.name, 'get ' + k);
             });
             var detached = new Uint8Array(4); var db = detached.buffer; db.transfer();
             eq('buffer of a detached', detached.buffer, db);
             eq('byteLength of detached', [detached.byteLength, detached.byteOffset, detached.length].join(), '0,0,0');
             eq('TA length and name', [TA.length, TA.name].join(), '0,TypedArray');
             eq('TA proto', Object.getPrototypeOf(TA), Function.prototype);",
        ),
    ]);
}

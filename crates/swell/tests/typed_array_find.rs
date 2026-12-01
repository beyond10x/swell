//! `find`, `findIndex`, `findLast` and `findLastIndex` of `%TypedArray.prototype%`
//! (`story:typed-array-find-methods`; ECMA-262 23.2.3, FindViaPredicate, `#sec-findviapredicate`):
//! the walk charges a step per index, and what the walk holds across the predicate stays
//! reachable when the collector runs at every safe point. Run also with the feature
//! `collect-every-safe-point`.
//!
//! Each test says in its comment which mode holds what it holds. The cases after
//! `steps_per_index` cover the clause steps, the shape, the receivers, a buffer that changes
//! under the walk, floats, and the handles and the kept stack across predicate calls.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm as new_realm};
use support::script::{Outcome, define_function, eval_text};
use swell::{AgentState, Completion, Cx, HostCall, Termination, Value};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Run `script` in a fresh agent and expect the String `expected`.
fn says(script: &str, expected: &str) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, script), text(expected));
}

/// The names and helpers the scripts below share.
const PRELUDE: &str = r#"
    var TA = Object.getPrototypeOf(Int8Array);
    var P = TA.prototype;
    var NAMES = ['find', 'findIndex', 'findLast', 'findLastIndex'];
    function kind(f) { try { f(); return 'ok'; } catch (e) { return e.constructor.name; } }
    function churn() {
        var l = [];
        for (var j = 0; j < 2; j++) l.push({ j: j, s: 'k' + j });
        return l.length;
    }
"#;

/// The length of the typed array of the budget test (as a power of two) and the step budget it
/// runs under: the construction of the array charges a sixty-fourth of its bytes, far under the
/// budget, and the walk charges one step an index, far over it. 2^19 elements under 2^17 steps
/// in the default mode (2^22 under 2^20 took 1.2 CPU seconds alone for one method); 2^13 under
/// 2^9 with the collector at every safe point, where a step costs about 280 microseconds.
const fn walk_and_budget() -> (u32, u64) {
    if cfg!(feature = "collect-every-safe-point") {
        (13, 1 << 9)
    } else {
        (19, 1 << 17)
    }
}

/// The walk of a typed array charges one step per index: `new Uint8Array(n)` alone is `Normal`
/// under the step budget, and `new Uint8Array(n).find(() => false)`, `findIndex`, `findLast` and
/// `findLastIndex` over it each end in `Terminated(StepBudget)` with the agent `Alive`
/// afterwards. A walk that charged nothing would run to its end and answer `undefined`.
#[test]
fn find_over_a_long_typed_array_ends_in_the_step_budget() {
    let (bits, budget) = walk_and_budget();
    let mut limits = limits();
    limits.steps_per_entry = budget;
    for method in ["find", "findIndex", "findLast", "findLastIndex"] {
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("'' + new Uint8Array(2 ** {bits}).length")
            ),
            text(&(1u64 << bits).to_string()),
            "{method}"
        );
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("new Uint8Array(2 ** {bits}).{method}(() => false)")
            ),
            Outcome::Terminated(Termination::StepBudget),
            "{method}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// What a walk holds across the predicate: the BigInt a BigInt64Array element makes is held by
/// nothing but the walk while the predicate runs, and is the answer of `find` and `findLast`; the
/// predicate allocates, so a collection at its safe points would free it from an unkept local.
/// The array is read again after each call: a predicate that shrinks the buffer leaves the later
/// indices reading `undefined` (the length is the one read before the walk), one that grows it
/// adds no index, and one that detaches it leaves `undefined` for every later index.
#[test]
fn find_holds_what_it_reads_across_a_predicate_that_allocates() {
    let script = r#"
        function churn() {
            var l = [];
            for (var j = 0; j < 2; j++) l.push({ j: j, s: 'k' + j });
            return l.length;
        }
        var big = new BigInt64Array(4);
        for (var i = 0; i < 4; i++) big[i] = BigInt(i + 1) * 1000000000000n;
        var r = [];
        r.push(big.find(function (v, i) { churn(); return i === 2; }) === 3000000000000n);
        r.push(big.findLast(function (v, i) { churn(); return i === 1; }) === 2000000000000n);
        r.push(big.findIndex(function (v) { churn(); return v === 4000000000000n; }));
        r.push(big.findLastIndex(function (v) { churn(); return v === 1000000000000n; }));
        r.push(String(big.find(function () { churn(); return false; })));

        var rab = new ArrayBuffer(4, { maxByteLength: 8 });
        var ta = new Uint8Array(rab);
        for (var k = 0; k < 4; k++) ta[k] = k + 1;
        var seen = [];
        ta.find(function (v, i) {
            if (i === 0) rab.resize(2);
            churn();
            seen.push(v);
            return false;
        });
        r.push(seen.length + ':' + seen[1] + ':' + seen[2]);

        var grown = [];
        ta.findLast(function (v, i) {
            if (i === 1) rab.resize(4);
            grown.push(i + '=' + v);
            return false;
        });
        r.push(grown.join('/'));

        var detached = [];
        new Uint8Array(rab).find(function (v, i) {
            if (i === 0) rab.transfer();
            detached.push(v);
            return false;
        });
        r.push(detached.length + ':' + detached[0] + ':' + detached[1]);
        r.join(',');
    "#;
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("true,true,3,0,undefined,4:2:undefined,1=2/0=1,4:1:undefined")
    );
}

/// The steps the one entry of `script` charged: the script answers a String.
fn steps_of(script: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert!(
        matches!(eval_text(&mut agent, &realm, script), Outcome::Normal(_)),
        "{script}"
    );
    agent.last_entry_steps().unwrap()
}

/// The steps one more index costs a walk: the steps at `2 * n` indices less those at `n`, per
/// index. The share of the buffer's construction, a step per 64 bytes, falls out of the integer
/// division.
fn steps_per_index(method: &str, n: u64) -> u64 {
    let steps = |n: u64| steps_of(&format!("new Uint8Array({n}).{method}(() => false); 'x'"));
    (steps(2 * n) - steps(n)) / n
}

/// Each index of a walk charges one step before it is read, beside the steps of the predicate
/// call (`#sec-findviapredicate`, step 4): the count per index of each of the four methods is
/// pinned, so that the charge taken out of the walk shows.
#[test]
fn each_index_of_a_find_walk_charges_its_step() {
    for method in ["find", "findIndex", "findLast", "findLastIndex"] {
        assert_eq!(
            steps_per_index(method, 64),
            EXPECTED_STEPS_PER_INDEX,
            "{method}"
        );
    }
}

/// The steps per index of the walks above: one for the walk, and the steps of calling an arrow
/// function that answers `false` (measured: three).
const EXPECTED_STEPS_PER_INDEX: u64 = 4;

/// The shape of the four functions (23.2.3.11 to 23.2.3.14):
/// length 1, their names, writable and configurable but not enumerable, no `prototype`,
/// not constructors, the function prototype as prototype, shared with the concrete prototypes,
/// not the functions of `Array.prototype`, and the four keys in a row in the order of the
/// clauses. Both modes hold it alike.
#[test]
fn the_four_functions_have_the_shape_the_clauses_give() {
    let script = format!(
        r#"{PRELUDE}
        var r = [];
        NAMES.forEach(function (n) {{
            var f = P[n];
            var d = Object.getOwnPropertyDescriptor(P, n);
            var l = Object.getOwnPropertyDescriptor(f, 'length');
            var m = Object.getOwnPropertyDescriptor(f, 'name');
            r.push([n, typeof f, f.length, f.name, d.writable, d.enumerable, d.configurable,
                f.hasOwnProperty('prototype'), kind(function () {{ new f(); }}),
                kind(function () {{ Reflect.construct(function () {{}}, [], f); }}),
                l.writable, l.enumerable, l.configurable, m.writable, m.enumerable, m.configurable,
                Object.getPrototypeOf(f) === Function.prototype,
                Uint8Array.prototype[n] === f, Uint8Array.prototype.hasOwnProperty(n),
                Array.prototype[n] !== f].join(' '));
        }});
        var keys = Reflect.ownKeys(P).filter(function (k) {{ return typeof k === 'string'; }});
        var at = keys.indexOf('find');
        r.push(keys.slice(at, at + 4).join());
        r.join('|');
    "#
    );
    let one = |n: &str| {
        format!(
            "{n} function 1 {n} true false true false TypeError TypeError false false true false false true true true false true"
        )
    };
    let expected = format!(
        "{}|{}|{}|{}|find,findIndex,findLast,findLastIndex",
        one("find"),
        one("findIndex"),
        one("findLast"),
        one("findLastIndex")
    );
    says(&script, &expected);
}

/// The steps of the clauses that decide an answer, at the first line of each: `this` is
/// validated before the predicate is checked (the message tells which TypeError came first); a
/// predicate that is not callable throws for every kind of value and over a length of 0; the
/// predicate gets `(value, index, array)` with `thisArg` as `this` (a primitive stays one in
/// strict code, and an absent one is `undefined`, so the global object in sloppy code); and
/// ToBoolean of the answer decides, for each falsy and truthy value.
#[test]
fn find_follows_the_clause_steps_for_this_the_predicate_and_the_arguments() {
    let script = format!(
        r#"{PRELUDE}
        var out = [];
        var bad = '';
        try {{ P.find.call({{}}, 1); }} catch (e) {{ bad = e.message; }}
        out.push('a:' + (bad.indexOf('predicate') < 0 ? 'this-first' : 'pred-first'));
        var nc = 0, tot = 0;
        NAMES.forEach(function (n) {{
            [undefined, null, 1, 'f', {{}}, [], Symbol(), 1n, new Proxy({{}}, {{}})].forEach(function (b) {{
                tot++;
                if (kind(function () {{ new Uint8Array(0)[n](b); }}) === 'TypeError') nc++;
            }});
        }});
        out.push('b:' + nc + '/' + tot);
        out.push('b2:' + kind(function () {{ new Uint8Array(0).find(); }}));
        var ta = new Int16Array([5, 6]), th = {{}}, seen = [];
        ta.find(function (v, i, o) {{
            'use strict';
            seen.push([this === th, v, typeof i, i, o === ta, arguments.length].join());
            return false;
        }}, th);
        out.push('c:' + seen.join(';'));
        out.push('c2:' + ta.findIndex(function () {{ 'use strict'; return typeof this === 'number'; }}, 7));
        out.push('c3:' + ta.findLastIndex(function () {{ return this === globalThis; }}));
        out.push('c4:' + ta.findIndex(() => true, 1));
        var vals = [0, -0, NaN, '', null, undefined, false, 0n, '0', {{}}, [], -1, 1n, Symbol(), 'false'];
        var t = new Uint8Array(15);
        for (var i = 0; i < 15; i++) t[i] = i;
        out.push('d:' + t.findIndex(function (v) {{ return vals[v]; }}) + ',' + t.findLastIndex(function (v) {{ return vals[v] && v < 14; }}));
        out.join('|');
    "#
    );
    says(
        &script,
        "a:this-first|b:36/36|b2:TypeError|c:true,5,number,0,true,3;true,6,number,1,true,3|c2:0|c3:1|c4:0|d:8,13",
    );
}

/// The walk of the clause: the first true answer ends it (the number of calls is counted) and
/// `findLast` goes down from the last index; an empty array and an array with no match answer
/// `undefined` or `-1`; index 0 and the last index are answered as numbers; the order of the
/// indices is that of each method; a write of the predicate to an index ahead is read there; a
/// throw at the third index ends the walk with that value; a revoked callable Proxy is callable,
/// so over an empty array nothing throws and over one element the call does; the answer is the
/// element the predicate was given, though the predicate wrote another value to its index.
#[test]
fn find_stops_at_the_first_true_and_answers_none_as_the_clause_says() {
    let script = format!(
        r#"{PRELUDE}
        var out = [];
        var t = new Uint8Array(15);
        for (var i = 0; i < 15; i++) t[i] = i;
        var calls = 0;
        var fv = t.find(function (v) {{ calls++; return v === 3; }});
        var c1 = calls; calls = 0;
        var lv = t.findLast(function (v) {{ calls++; return v === 3; }});
        out.push('e:' + fv + ',' + c1 + ',' + lv + ',' + calls);
        var e0 = new Uint8Array(0), e3 = new Uint8Array(3);
        out.push('f:' + [e0.find(() => true), e0.findIndex(() => true), e0.findLast(() => true), e0.findLastIndex(() => true),
            e3.find(() => false), e3.findIndex(() => false), e3.findLast(() => false), e3.findLastIndex(() => false)].join());
        out.push('g:' + [Object.is(e3.findIndex(() => true), 0), e3.findLastIndex(() => true),
            Object.is(new Uint8Array(1).findLastIndex(() => true), 0)].join());
        var ord = [];
        new Uint8Array(4).findLast(function (v, i) {{ ord.push(i); return false; }});
        var ord2 = [];
        new Uint8Array(4).findLastIndex(function (v, i) {{ ord2.push(i); return false; }});
        var ord3 = [];
        new Uint8Array(4).findIndex(function (v, i) {{ ord3.push(i); return false; }});
        out.push('h:' + ord.join('') + ',' + ord2.join('') + ',' + ord3.join(''));
        var q = new Uint8Array(3);
        var live = [];
        q.find(function (v, i) {{ if (i < 2) q[i + 1] = 9; live.push(v); return false; }});
        var live2 = [], q2 = new Uint8Array(3);
        q2.findLast(function (v, i) {{ if (i > 0) q2[i - 1] = 7; live2.push(v); return false; }});
        out.push('i:' + live.join('') + ',' + live2.join(''));
        var n = 0, w = '';
        try {{ new Uint8Array(5).find(function (v, i) {{ if (i === 2) throw new RangeError('x'); n++; return false; }}); }} catch (e) {{ w = e.constructor.name; }}
        var w2 = '';
        try {{ new Uint8Array(5).findLast(function () {{ throw 5; }}); }} catch (e) {{ w2 = e; }}
        out.push('j:' + w + n + ',' + w2);
        var rv = Proxy.revocable(function () {{}}, {{}});
        rv.revoke();
        out.push('k:' + kind(function () {{ new Uint8Array(0).find(rv.proxy); }}) + kind(function () {{ new Uint8Array(1).find(rv.proxy); }}));
        out.push('l:' + new Uint8Array([4, 5]).find(function (v, i, o) {{ o[i] = 9; return true; }}) + ',' + new Uint8Array([4, 5]).findLast(function (v, i, o) {{ o[i] = 9; return true; }}));
        out.join('|');
    "#
    );
    let expected = "e:3,4,3,12|f:,-1,,-1,,-1,,-1|g:true,2,true|h:3210,3210,0123|i:099,077|j:RangeError2,5|k:okTypeError|l:4,5";
    says(&script, expected);
}

/// Float elements: `-0` and NaN reach the predicate and the answer (`Object.is`), a Float32
/// element is the rounded value, and the NaN a Float64Array reads from bytes with a payload comes
/// back as the canonical NaN (`7ff80000:0`; ECMA-262 leaves the payload to the implementation).
#[test]
fn find_passes_negative_zero_and_nan_to_the_predicate_and_the_answer() {
    let script = format!(
        r#"{PRELUDE}
        var out = [];
        var f64 = new Float64Array([-0, NaN, 1]);
        var seen = [];
        f64.find(function (v) {{ seen.push(Object.is(v, -0) ? 'z' : Object.is(v, NaN) ? 'n' : String(v)); return false; }});
        out.push(seen.join(''));
        out.push(Object.is(f64.find(function (v) {{ return Object.is(v, -0); }}), -0));
        out.push(Object.is(f64.findLast(function (v) {{ return v !== v; }}), NaN));
        out.push(f64.findIndex(function (v) {{ return v === 0; }}));
        out.push(f64.findIndex(function (v) {{ return Object.is(v, 0); }}));
        var f32 = new Float32Array([-0, 0.1]);
        out.push(Object.is(f32.findLast(function () {{ return true; }}), Math.fround(0.1)));
        out.push(Object.is(f32.find(function () {{ return true; }}), -0));
        var buf = new ArrayBuffer(8), u = new Uint32Array(buf);
        u[1] = 0x7ff80001; u[0] = 0xdeadbeef;
        var got = new Float64Array(buf).find(function () {{ return true; }});
        var b2 = new ArrayBuffer(8);
        new Float64Array(b2)[0] = got;
        var u2 = new Uint32Array(b2);
        out.push(u2[1].toString(16) + ':' + u2[0].toString(16));
        out.join();
    "#
    );
    says(&script, "zn1,true,true,0,-1,true,true,7ff80000:0");
}

/// A predicate that changes the buffer under the walk (`#sec-findviapredicate`: the length is
/// read once, each element is `Get(O, Pk)` after the previous call): a fixed-length array whose
/// buffer shrinks to 0 reads `undefined` at every later index, a length-tracking array too past
/// its new length, a grow adds no index, an offset array out of bounds reads `undefined`, and a
/// detach reads `undefined` after it (also for BigInt elements); an array that is detached or
/// out of bounds before the call throws a `TypeError` with the predicate never called, also from
/// inside a predicate that made it so.
#[test]
fn find_reads_a_buffer_that_a_predicate_resizes_or_detaches_as_the_array_is_then() {
    let script = format!(
        r#"{PRELUDE}
        var out = []; try {{
        function str(a) {{ return a.map(String).join(); }}
        var rab = new ArrayBuffer(4, {{ maxByteLength: 8 }});
        var ta = new Uint8Array(rab);
        function fill() {{ for (var k = 0; k < 4; k++) ta[k] = k + 1; }}
        var fixed = new Uint8Array(rab, 0, 4);
        fill();
        var seen = [];
        var r1 = fixed.findIndex(function (v, i) {{ if (i === 0) rab.resize(0); seen.push(v); return false; }});
        out.push(r1 + ':' + str(seen));
        rab.resize(4); fill();
        out.push(fixed.findIndex(function (v, i) {{ if (i === 0) rab.resize(0); return v === undefined; }}));
        rab.resize(4); fill();
        out.push(String(fixed.find(function (v, i) {{ if (i === 0) rab.resize(0); return v === undefined; }})));
        rab.resize(4); fill();
        out.push(fixed.findLastIndex(function (v, i) {{ if (i === 3) rab.resize(0); return v === undefined; }}));
        rab.resize(4); fill();
        out.push(String(fixed.findLast(function (v, i) {{ if (i === 3) rab.resize(0); return v === undefined; }})));
        rab.resize(4); fill();
        var s2 = [];
        ta.find(function (v, i) {{ if (i === 0) rab.resize(2); s2.push(v); return false; }});
        out.push('lt:' + str(s2));
        rab.resize(2); ta[0] = 1; ta[1] = 2;
        var s3 = [];
        ta.findLast(function (v, i) {{ if (i === 1) rab.resize(8); s3.push(i + '=' + v); return false; }});
        out.push('grow:' + s3.join('/') + ':' + ta.length);
        rab.resize(4); fill();
        var off = new Uint8Array(rab, 2);
        var s4 = [];
        off.find(function (v, i) {{ if (i === 0) rab.resize(1); s4.push(v); return false; }});
        out.push('off:' + str(s4));
        var ab = new ArrayBuffer(4);
        var fx = new Uint8Array(ab);
        var s6 = [];
        fx.find(function (v, i) {{ if (i === 1) ab.transfer(); s6.push(v); return false; }});
        out.push('det:' + str(s6));
        var ab2 = new ArrayBuffer(16);
        var bg = new BigInt64Array(ab2);
        var s7 = [];
        bg.findIndex(function (v, i) {{ if (i === 0) ab2.transfer(); s7.push(typeof v); return false; }});
        out.push('bdet:' + s7.join('/'));
        var ab3 = new ArrayBuffer(4), t3 = new Uint8Array(ab3);
        ab3.transfer();
        var called = false;
        out.push('pre:' + kind(function () {{ t3.find(function () {{ called = true; }}); }}) + called);
        rab.resize(4);
        var fx2 = new Uint8Array(rab, 0, 4);
        rab.resize(2);
        out.push('oob:' + kind(function () {{ fx2.findLast(function () {{ called = true; }}); }}) + called);
        rab.resize(4); fill();
        var inner = '';
        fixed.find(function (v, i) {{ if (i === 0) {{ rab.resize(1); inner = kind(function () {{ fixed.find(function () {{}}); }}); }} return false; }});
        out.push('inner:' + inner);
        }} catch (e) {{ out.push('ERR ' + e.message + ' after ' + out.length); }}
        out.join('|');
    "#
    );
    let expected = "-1:1,undefined,undefined,undefined|1|undefined|2|undefined|lt:1,2,undefined,undefined|grow:1=2/0=1:8|off:3,undefined|det:0,0,undefined,undefined|bdet:bigint/undefined|pre:TypeErrorfalse|oob:TypeErrorfalse|inner:TypeError";
    says(&script, expected);
}

/// ValidateTypedArray for every kind of `this` (ValidateTypedArray: a TypeError for what is no
/// TypedArray, also a Proxy of one, an object that inherits from one, a DataView, an
/// ArrayBuffer, an array-like and the prototypes themselves), a subclass instance is walked and
/// `Reflect.apply` passes `thisArg` and the array through, and the `this` of a sloppy predicate
/// without `thisArg` is the global object.
#[test]
fn find_refuses_what_is_not_a_typed_array_and_takes_a_subclass() {
    let script = format!(
        r#"{PRELUDE}
        var out = [];
        var recv = [[], {{ length: 1, 0: 1 }}, new DataView(new ArrayBuffer(2)), undefined, null, 1, 'ab', P,
            TA, new Proxy(new Uint8Array(2), {{}}), Object.create(new Uint8Array(2)), new ArrayBuffer(2)];
        var bad = 0;
        NAMES.forEach(function (n) {{
            recv.forEach(function (r) {{
                if (kind(function () {{ P[n].call(r, function () {{ return true; }}); }}) === 'TypeError') bad++;
            }});
        }});
        out.push(bad + '/' + (4 * recv.length));
        class Sub extends Uint8Array {{}}
        var s = new Sub(3);
        s[2] = 7;
        out.push(s.find(function (v) {{ return v === 7; }}) + ',' + s.findLastIndex(function (v) {{ return v === 0; }}));
        out.push(Reflect.apply(P.findIndex, s, [function (v, i, o) {{ return o === s && this === Math; }}, Math]));
        var ctx = [];
        Int8Array.prototype.find.call(new Int8Array(1), function () {{ ctx.push(typeof this); }});
        out.push(ctx.join());
        out.join('|');
    "#
    );
    says(&script, "48/48|7,1|0|object");
}

/// A host function that allocates three Strings, so a collection can run inside the call, and
/// answers `true` at index 1.
fn host_churn(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    for k in 0..3 {
        let _ = cx.new_string(&format!("host{k}"))?;
    }
    let index = call.args.get(1).copied();
    Ok(Value::Boolean(
        matches!(index, Some(Value::Number(n)) if n == 1.0),
    ))
}

/// The BigInt a BigInt64Array element makes, which `find` and `findLast` answer, stays valid
/// when the predicate is a bound function, a Proxy with an `apply` trap, a host function, a
/// function with a `thisArg` held by nothing else, or a function that stores the element, each
/// allocating, and the answer is read after later allocations. A collection at every safe point
/// holds it (the default mode answers the same and holds the values alone); the kept element
/// itself is not what saves it, see the module comment of `find.rs`.
#[test]
fn find_holds_its_answer_across_bound_proxy_and_host_predicates() {
    let script = format!(
        r#"{PRELUDE}
        var out = [];
        var big = new BigInt64Array(3);
        for (var i = 0; i < 3; i++) big[i] = BigInt(i + 1) * 1000000000000n;
        var bound = (function (v, i) {{ churn(); return i === 1; }}).bind(null);
        var r1 = big.find(bound);
        churn(); churn();
        out.push(r1 === 2000000000000n);
        var viaProxy = new Proxy(function () {{}}, {{ apply: function (t, th, a) {{ churn(); return a[1] === 1; }} }});
        var r2 = Reflect.apply(P.findLast, big, [viaProxy]);
        churn();
        out.push(r2 === 2000000000000n);
        var r3 = big.find(hostChurn);
        churn();
        out.push(r3 === 2000000000000n);
        var r4 = big.findLast(function (v) {{ churn(); return this.tag === 'x' && v === 1000000000000n; }}, {{ tag: 'x' }});
        churn();
        out.push(r4 === 1000000000000n);
        var r5 = big.findIndex(hostChurn, {{ }});
        out.push(r5);
        var held = [];
        var r6 = new BigInt64Array([5n, 6n]).find(function (v) {{ held.push(v); churn(); return v === 6n; }});
        churn();
        out.push(r6 === 6n && held[1] === r6);
        out.join();
    "#
    );
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    define_function(&mut agent, &realm, "hostChurn", 2, host_churn, false);
    assert_eq!(
        eval_text(&mut agent, &realm, &script),
        text("true,true,true,true,1,true")
    );
}

/// A predicate that throws, and walks that end normally, many times: after a collection the live
/// bytes come back to their reading before the rounds and the heap is flat between the last two
/// rounds, so a walk that leaves its kept typed array or element on the kept stack shows. The
/// release of the typed array kept at the top of `run_find_builtin` is held by this test only
/// with a collection at every safe point (the kept stack is cut at the end of each entry, so in
/// the default mode a leak is gone before the next reading): the default mode holds it by
/// `find_leaves_nothing_kept_between_calls_under_a_memory_budget`.
#[test]
fn a_throwing_predicate_leaves_the_kept_stack_as_it_was() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let run = |agent: &mut swell::Agent<TestHost>, s: &str| {
        assert!(
            matches!(eval_text(agent, &realm, s), Outcome::Normal(_)),
            "{s}"
        );
    };
    let settle = |agent: &mut swell::Agent<TestHost>| {
        for _ in 0..2 {
            let _ = agent.collect().unwrap();
        }
    };
    run(
        &mut agent,
        "var n = 0, i = 0; function f(m) { try { new BigInt64Array(2)[m](function (v, k) { throw k; }); } catch (e) { n++; } } \
         function g(m) { return new BigInt64Array(2)[m](function () { return false; }); } 0",
    );
    run(&mut agent, "f('find'); f('findLast'); g('find'); 0");
    settle(&mut agent);
    let live = agent.live_bytes().unwrap();
    // 125 rounds of calls in the default mode; 2 with a collection at every safe point, where
    // each call costs a collection (1.76 CPU seconds at 3).
    let iters: u32 = if cfg!(feature = "collect-every-safe-point") {
        2
    } else {
        125
    };
    let expected_n = (2 + 6 * 4 * iters).to_string();
    let lp = format!(
        "for (i = 0; i < {iters}; i++) {{ f('find'); f('findIndex'); f('findLast'); f('findLastIndex'); g('findIndex'); g('findLast'); }} 0"
    );
    let lp = lp.as_str();
    run(&mut agent, lp);
    settle(&mut agent);
    let mut heaps = vec![agent.heap_bytes().unwrap()];
    for round in 0..5 {
        run(&mut agent, lp);
        settle(&mut agent);
        assert_eq!(
            agent.live_bytes().unwrap(),
            live,
            "live after round {round}"
        );
        heaps.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(heaps[4], heaps[5], "heap per round: {heaps:?}");
    assert_eq!(eval_text(&mut agent, &realm, "'' + n"), text(&expected_n));
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A walk keeps nothing on the kept stack after it returns: each `find` on a fresh typed array
/// leaves the array garbage, so 2^13 of them run under a memory budget of 3 MiB, and with the
/// array left on the kept stack by a missing release at the top of `run_find_builtin` the
/// budget ends the run (an entry cuts the kept stack only when it ends, so the leaks add up
/// inside the one script). The default mode alone
/// holds it: with a collection at every safe point 2^13 rounds cost a collection per step, and
/// the 16 rounds that fit the bound add fewer bytes than one growth step of the arena, so that
/// mode only runs the loop.
#[test]
fn find_leaves_nothing_kept_between_calls_under_a_memory_budget() {
    let rounds: u32 = if cfg!(feature = "collect-every-safe-point") {
        16
    } else {
        1 << 13
    };
    let mut limits = limits();
    limits.memory_bytes = 3 * 1024 * 1024;
    limits.steps_per_entry = 1 << 26;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "var n = 0; for (var i = 0; i < {rounds}; i++) {{ \
                 n += new Uint8Array(8).findIndex(function () {{ return true; }}); }} 'ok' + n"
            )
        ),
        text("ok0")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Each of the four ends in the step budget over BigInt and Float arrays, and the agent stays
/// usable: 2^17 elements under 2^14 steps (2^11 under 2^8 with a collection at every safe point).
#[test]
fn find_over_bigint_and_float_arrays_ends_in_the_step_budget() {
    let (bits, budget): (u32, u64) = if cfg!(feature = "collect-every-safe-point") {
        (11, 1 << 8)
    } else {
        (17, 1 << 14)
    };
    let mut limits = limits();
    limits.steps_per_entry = budget;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    for ctor in ["BigInt64Array", "Float64Array"] {
        for method in ["find", "findIndex", "findLast", "findLastIndex"] {
            assert_eq!(
                eval_text(
                    &mut agent,
                    &realm,
                    &format!("new {ctor}(2 ** {bits}).{method}(() => false)")
                ),
                Outcome::Terminated(Termination::StepBudget),
                "{ctor} {method}"
            );
            assert_eq!(agent.state(), AgentState::Alive);
            assert_eq!(
                eval_text(
                    &mut agent,
                    &realm,
                    "'' + new Uint8Array(3).findIndex(() => true)"
                ),
                text("0"),
                "{ctor} {method}: usable"
            );
        }
    }
}

/// A long walk over a BigInt array under a small memory budget: each element is garbage after
/// its call, so a walk that kept every element for the whole call (a missing release of the
/// kept element at each index of `find_via_predicate`) ends in `Terminated(MemoryBudget)`: 2^16
/// elements under 5 MiB. The default mode alone holds it: with a collection at every safe point
/// a walk of that length costs a collection per step (about 280 microseconds each), and the
/// shorter walk that fits the bound adds fewer bytes than one growth step of the arena, so the
/// test returns there.
#[test]
fn a_long_bigint_walk_releases_each_element_under_a_memory_budget() {
    if cfg!(feature = "collect-every-safe-point") {
        return;
    }
    let mut limits = limits();
    limits.memory_bytes = 5 * 1024 * 1024;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    for method in ["find", "findLastIndex"] {
        let want = if method.ends_with("Index") {
            "-1"
        } else {
            "undefined"
        };
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("var a = new BigInt64Array(2 ** 16); String(a.{method}(() => false))")
            ),
            text(want),
            "{method}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

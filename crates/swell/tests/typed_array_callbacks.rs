//! The callback methods of `%TypedArray.prototype%` (`story:typed-array-callback-methods`;
//! ECMA-262 23.2.3): the step charge of the walk, and the values the walk holds across a call
//! into script. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, define_function, eval_text, nothing};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// The length of the typed array of the budget test, 2^16 elements, and the step budget, 2^12:
/// the construction charges one step per 64 bytes (2^10), under the budget, and the walk charges
/// at least one step per element (2^16), over it. The story's 2^22 elements under 2^20 steps
/// prove the same and cost a second of CPU for each form.
const LONG_LENGTH: u32 = 1 << 16;
const LONG_BUDGET: u64 = 1 << 12;

/// Every element the walk visits charges a step before it is read (`#sec-%typedarray%.prototype.
/// foreach`, step 5): the script `new Uint8Array(65536)` alone is `Normal` under a step budget of
/// 2^12, and each of the five methods over it, `reduce` and `reduceRight` with and without an
/// initial value, ends in `Terminated(StepBudget)`. After each the agent is `Alive` and the
/// next entry runs, a walk of a short array included.
#[test]
fn for_each_over_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = LONG_BUDGET;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("'' + new Uint8Array({LONG_LENGTH}).length")
        ),
        text(&LONG_LENGTH.to_string())
    );
    for call in [
        "every(() => true)",
        "some(() => false)",
        "forEach(() => {})",
        "reduce((a, v) => a, 0)",
        "reduce((a, v) => a)",
        "reduceRight((a, v) => a, 0)",
        "reduceRight((a, v) => a)",
    ] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("new Uint8Array({LONG_LENGTH}).{call}")
            ),
            Outcome::Terminated(Termination::StepBudget),
            "{call}"
        );
        assert_eq!(agent.state(), AgentState::Alive, "{call}");
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "'' + new Uint8Array(4).reduce((a, v) => a + 1, 0)"
            ),
            text("4"),
            "{call}"
        );
    }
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

/// The elements of one round of the pinned counts: 64 in the mode with a collection at every
/// safe point, 1,024 otherwise (the buffer's share, one step per 64 bytes, falls out of the
/// division by the elements).
const ROUND: u64 = if cfg!(feature = "collect-every-safe-point") {
    64
} else {
    1024
};

/// The steps each element of a walk charges: 4, the step the walk charges before it reads the
/// element (the `Repeat` of `#sec-%typedarray%.prototype.every` and the others) and the three
/// of the call of a script callback.
const PER_ELEMENT: u64 = 4;

/// The steps each element of the walk of each method charges: the difference of the steps at
/// `2 * ROUND` and at `ROUND` elements, divided by `ROUND`. The count is pinned, so that a
/// charge taken out of a loop shows. `reduce` and `reduceRight` run with and without an initial
/// value.
#[test]
fn each_element_of_a_callback_walk_charges_its_step() {
    let methods: &[(&str, &str, u64)] = &[
        ("every", "every(() => true)", PER_ELEMENT),
        ("some", "some(() => false)", PER_ELEMENT),
        ("forEach", "forEach(() => {})", PER_ELEMENT),
        ("reduce", "reduce((a, v) => a, 0)", PER_ELEMENT),
        ("reduce, no initial", "reduce((a, v) => a)", PER_ELEMENT),
        ("reduceRight", "reduceRight((a, v) => a, 0)", PER_ELEMENT),
        (
            "reduceRight, no initial",
            "reduceRight((a, v) => a)",
            PER_ELEMENT,
        ),
    ];
    let mut report = Vec::new();
    for (name, call, expected) in methods {
        let steps = |n: u64| steps_of(&format!("new Uint8Array({n}).{call}; 'x'"));
        let per_element = (steps(2 * ROUND) - steps(ROUND)) / ROUND;
        if per_element != *expected {
            report.push(format!(
                "{name}: {per_element} steps an element, {expected} expected"
            ));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// What a walk reads before a call into script and uses after it is kept for the collector: the
/// BigInt elements, the accumulator of `reduce` and `reduceRight`, and the array itself. The
/// callback allocates, so a collection at a safe point runs inside the call; and a callback
/// that shrinks the buffer makes the walk read `undefined` for the elements it took away
/// (`#sec-typedarraygetelement`, step 1).
#[test]
fn the_values_a_walk_holds_across_its_callbacks_are_kept() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let script = "\
        var junk = () => { var l = []; for (var i = 0; i < 20; i++) l.push({ i }); return l; };\n\
        var big = new BigInt64Array([10n, 20n, 30n]);\n\
        var sum = big.reduce((acc, v) => { junk(); return acc + v; }, 2n ** 70n);\n\
        var right = big.reduceRight((acc, v) => { junk(); return acc + ',' + v; });\n\
        var seen = [];\n\
        var rab = new ArrayBuffer(4, { maxByteLength: 8 });\n\
        var small = new Uint8Array(rab);\n\
        for (var j = 0; j < 4; j++) small[j] = j + 1;\n\
        small.forEach((v, i) => { seen.push(v); if (i === 0) rab.resize(2); });\n\
        var every = new Float64Array([1, 2]).every((v, i, a) => { junk(); return a[i] === v; });\n\
        '' + sum + '|' + right + '|' + seen + '|' + every";
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("1180591620717411303484|30,20,10|1,2,,|true")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A script that fills `fails` and answers its lines; the case passes when there are none.
fn clean_script(script: &str) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let source = format!(
        "var fails = [];\n\
         function t(name, got, want) {{ if (!Object.is(got, want)) fails.push(name + ': got ' + String(got) + ' want ' + String(want)); }}\n\
         function throwsT(name, f) {{ try {{ f(); fails.push(name + ': no throw'); }} catch (e) {{ if (!(e instanceof TypeError)) fails.push(name + ': ' + e); }} }}\n\
         var P = Object.getPrototypeOf(Int8Array.prototype);\n\
         var methods = ['every', 'some', 'forEach', 'reduce', 'reduceRight'];\n\
         {script}\n\
         fails.join('\\n')"
    );
    assert_eq!(eval_text(&mut agent, &realm, &source), text(""));
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The order of the clauses (`#sec-%typedarray%.prototype.every`, steps 1 to 4): a this value
/// that is no TypedArray, a detached one and an out-of-bounds one throw a `TypeError` before the
/// callback is checked; a callback that is not callable throws over length 0 too; `reduce` of
/// length 0 throws without an initial value and answers it with one, `undefined` included; the
/// shape of the five functions (length, name, no `prototype`, not a constructor, attributes).
#[test]
fn validation_comes_before_the_callback_and_the_walk() {
    clean_script(
        r#"
        for (var m of methods) {
          var f = P[m];
          var calls = 0;
          var cb = function () { calls++; return true; };
          var bad = [undefined, null, 1, 's', {}, [], new DataView(new ArrayBuffer(1)), new ArrayBuffer(1), Symbol()];
          for (var b of bad) throwsT(m + ' this ' + String(typeof b), () => f.call(b, cb));
          var buf = new ArrayBuffer(8);
          var ta = new Uint8Array(buf);
          buf.transfer();
          throwsT(m + ' detached', () => f.call(ta, cb));
          throwsT(m + ' detached non-callable', () => f.call(ta, 1));
          var rab = new ArrayBuffer(8, { maxByteLength: 16 });
          var oob = new Uint8Array(rab, 4, 4);
          rab.resize(6);
          throwsT(m + ' oob', () => f.call(oob, cb));
          t(m + ' calls after bad this', calls, 0);
          for (var nc of [undefined, null, 1, 's', {}, [], Symbol()]) {
            throwsT(m + ' empty non-callable ' + typeof nc, () => f.call(new Uint8Array(0), nc));
            throwsT(m + ' non-empty non-callable ' + typeof nc, () => f.call(new Uint8Array(3), nc));
          }
          throwsT(m + ' no args', () => f.call(new Uint8Array(2)));
          t(m + ' length', f.length, 1);
          t(m + ' name', f.name, m);
          t(m + ' prototype', Object.prototype.hasOwnProperty.call(f, 'prototype'), false);
          throwsT(m + ' new', () => new f());
          var d = Object.getOwnPropertyDescriptor(P, m);
          t(m + ' writable', d.writable, true);
          t(m + ' enumerable', d.enumerable, false);
          t(m + ' configurable', d.configurable, true);
          t(m + ' is function', typeof d.value, 'function');
        }
        throwsT('reduce empty', () => new Uint8Array(0).reduce(() => 1));
        throwsT('reduceRight empty', () => new Uint8Array(0).reduceRight(() => 1));
        t('reduce empty initial', new Uint8Array(0).reduce(() => { throw 1; }, 7), 7);
        t('reduce empty undefined initial', new Uint8Array(0).reduce(() => { throw 1; }, undefined), undefined);
        t('reduceRight empty initial', new Uint8Array(0).reduceRight(() => { throw 1; }, 7), 7);
        t('reduce explicit undefined', new Uint8Array([5]).reduce((a, v) => String(a) + v, undefined), 'undefined5');
        t('reduce no initial one', new Uint8Array([5]).reduce(() => { throw 1; }), 5);
        t('reduceRight no initial one', new Uint8Array([5]).reduceRight(() => { throw 1; }), 5);
        t('every empty', new Uint8Array(0).every(() => false), true);
        t('some empty', new Uint8Array(0).some(() => true), false);
        t('forEach empty', new Uint8Array(0).forEach(() => 1), undefined);
        "#,
    );
}

/// The callback gets the value, the index as a Number and the array; `this` is `thisArg` for
/// `every`, `some` and `forEach` and `undefined` for `reduce` and `reduceRight`, whose callback
/// gets the accumulator first; ToBoolean of the answer decides `every` and `some`, which stop at
/// the first answer that decides; the order of `reduce` and `reduceRight` with and without an
/// initial value, and a thrown value reaches the caller as it is.
#[test]
fn the_callback_gets_its_arguments_and_this_and_every_and_some_stop() {
    clean_script(
        r#"
        var ta = new Int16Array([10, 20, 30]);
        var thisArg = { tag: 1 };
        var log = [];
        function rec(v, i, a) {
          'use strict';
          log.push([v, typeof i, i, a === ta, arguments.length, this === thisArg, this === undefined].join(','));
          return true;
        }
        ta.forEach(rec, thisArg);
        t('forEach log', log.join('|'), '10,number,0,true,3,true,false|20,number,1,true,3,true,false|30,number,2,true,3,true,false');
        log = [];
        ta.every(rec, thisArg);
        t('every this', log.length, 3);
        t('every this arg', log[0], '10,number,0,true,3,true,false');
        log = [];
        ta.some(rec);
        t('some stops at first true', log.length, 1);
        t('some undefined this', log[0], '10,number,0,true,3,false,true');
        log = [];
        function rrec(acc, v, i, a) {
          'use strict';
          log.push([acc, v, typeof i, i, a === ta, arguments.length, this === undefined].join(','));
          return acc + v;
        }
        t('reduce', ta.reduce(rrec, 1), 61);
        t('reduce log', log.join('|'), '1,10,number,0,true,4,true|11,20,number,1,true,4,true|31,30,number,2,true,4,true');
        log = [];
        t('reduce no init', ta.reduce(rrec), 60);
        t('reduce no init log', log.join('|'), '10,20,number,1,true,4,true|30,30,number,2,true,4,true');
        log = [];
        t('reduceRight', ta.reduceRight(rrec, 1), 61);
        t('reduceRight log', log.join('|'), '1,30,number,2,true,4,true|31,20,number,1,true,4,true|51,10,number,0,true,4,true');
        log = [];
        t('reduceRight no init', ta.reduceRight(rrec), 60);
        t('reduceRight no init log', log.join('|'), '30,20,number,1,true,4,true|50,10,number,0,true,4,true');
        t('reduce initial object', new Uint8Array([1]).reduce(function (a, v) { 'use strict'; return this === undefined && a === thisArg ? 'ok' : 'bad'; }, thisArg), 'ok');
        var falsy = [0, '', null, undefined, NaN, false, 0n, -0];
        var truthy = [1, 'a', {}, [], true, 1n, -1, Symbol(), '0', 'false'];
        var one = new Uint8Array(1);
        for (var x of falsy) {
          t('every falsy ' + String(typeof x) + String(x), one.every(() => x), false);
          t('some falsy ' + String(typeof x) + String(x), one.some(() => x), false);
        }
        for (var y of truthy) {
          t('every truthy ' + typeof y, one.every(() => y), true);
          t('some truthy ' + typeof y, one.some(() => y), true);
        }
        var n = 0;
        new Uint8Array(5).every(() => { n++; return n < 3; });
        t('every stop count', n, 3);
        n = 0;
        new Uint8Array(5).some(() => { n++; return n >= 2; });
        t('some stop count', n, 2);
        t('forEach answers', new Uint8Array(3).forEach(() => 5), undefined);
        var err = {};
        try { ta.forEach(() => { throw err; }); fails.push('no throw'); } catch (e) { t('throw identity', e, err); }
        try { ta.reduce(() => { throw err; }, 0); fails.push('no throw'); } catch (e) { t('throw identity reduce', e, err); }
        class Sub extends Uint8Array {}
        var s = new Sub(2);
        t('subclass same object', s.every((v, i, a) => a === s), true);
        var bi = new BigUint64Array([1n, 2n ** 64n - 1n]);
        var seenb = [];
        bi.forEach((v, i) => seenb.push(typeof v + v + ':' + typeof i));
        t('bigint elements', seenb.join(), 'bigint1:number,bigint18446744073709551615:number');
        t('bigint reduce', bi.reduce((a, v) => a + v, 0n), 2n ** 64n);
        t('bigint reduceRight', new BigInt64Array([1n, 2n, 3n]).reduceRight((a, v) => a + '' + v), '321');
        "#,
    );
}

/// A walk visits the length it read at the start (`#sec-%typedarray%.prototype.foreach`, steps 3
/// and 6): a callback that shrinks the buffer makes the rest read `undefined`, one that grows it
/// adds no element, one that detaches it makes the rest read `undefined`; a `length` getter on the
/// instance is never read; a length-tracking array walks the length of the start; a write ahead
/// of or behind the walk is seen by the later reads.
#[test]
fn a_walk_visits_the_length_read_at_the_start() {
    clean_script(
        r#"
        var want = { forEach: '1,2,undefined,undefined', reduce: '1,2,undefined,undefined', reduceRight: '4,undefined,2,1', every: '1,2,undefined,undefined', some: '1,2,undefined,undefined' };
        for (var m of methods) {
          var f = P[m];
          var rab = new ArrayBuffer(4, { maxByteLength: 8 });
          var ta = new Uint8Array(rab);
          for (var j = 0; j < 4; j++) ta[j] = j + 1;
          var seen = [];
          var red = m.startsWith('reduce');
          var first = m === 'reduceRight' ? 3 : 0;
          var cb = (a, b, c) => { var v = red ? b : a; var i = red ? c : b; seen.push(v); if (i === first) rab.resize(2); return red ? 0 : m === 'every'; };
          if (red) f.call(ta, cb, 0); else f.call(ta, cb);
          t(m + ' shrink', seen.map(String).join(), want[m]);
        }
        var rab2 = new ArrayBuffer(2, { maxByteLength: 8 });
        var tr = new Uint8Array(rab2);
        var count = 0;
        tr.forEach((v, i) => { count++; if (i === 0) rab2.resize(8); });
        t('grow tracking', count, 2);
        count = 0;
        tr.reduce((a, v, i) => { count++; rab2.resize(2); return a; }, 0);
        t('regrow', count, 8);
        var buf = new ArrayBuffer(4);
        var d = new Uint8Array(buf);
        var vs = [];
        d.forEach((v, i) => { vs.push(v); if (i === 1) buf.transfer(); });
        t('detach forEach', vs.join(), '0,0,,');
        var buf3 = new ArrayBuffer(3);
        var d3 = new Uint8Array(buf3);
        var accs = [];
        t('detach reduce', d3.reduce((a, v, i) => { accs.push(String(v)); if (i === 1) buf3.transfer(); return a + 1; }, 0), 3);
        t('detach reduce vs', accs.join(), '0,0,undefined');
        var buf4 = new ArrayBuffer(3);
        var d4 = new Uint8Array(buf4);
        var r4 = [];
        d4.reduceRight((a, v, i) => { r4.push(i + ':' + v); if (i === 2) buf4.transfer(); return 0; }, 0);
        t('detach reduceRight', r4.join(), '2:0,1:undefined,0:undefined');
        var g = new Uint8Array(3);
        Object.defineProperty(g, 'length', { get() { throw new Error('length read'); } });
        var gn = 0;
        for (var m of methods) P[m].call(g, () => { gn++; return true; });
        t('length getter', gn > 0, true);
        var rab3 = new ArrayBuffer(8, { maxByteLength: 16 });
        var lt = new Uint8Array(rab3, 2);
        t('tracking len', lt.length, 6);
        var cnt = 0;
        lt.forEach(() => { cnt++; });
        t('tracking forEach', cnt, 6);
        rab3.resize(12);
        cnt = 0;
        lt.forEach(() => { cnt++; });
        t('tracking forEach 2', cnt, 10);
        var rab4 = new ArrayBuffer(8, { maxByteLength: 16 });
        var fixed = new Uint8Array(rab4, 4, 4);
        var seen4 = [];
        fixed.forEach((v, i) => { seen4.push(v); if (i === 0) rab4.resize(5); });
        t('fixed goes oob', seen4.join(), '0,,,');
        var w = new Uint8Array([1, 2, 3]);
        var ws = [];
        w.forEach((v, i, a) => { ws.push(v); if (i + 1 < a.length) a[i + 1] = 9; });
        t('written ahead', ws.join(), '1,9,9');
        var w2 = new Uint8Array([1, 2, 3]);
        var ws2 = [];
        w2.reduceRight((acc, v, i, a) => { ws2.push(v); if (i > 0) a[i - 1] = 7; return 0; }, 0);
        t('written behind', ws2.join(), '3,7,7');
        "#,
    );
}

/// A Float64Array and a Float32Array hand `-0`, `NaN` and the infinities to the callback as the
/// element holds them, and `reduce` and `reduceRight` answer the element itself.
#[test]
fn float_elements_reach_the_callback_exactly() {
    clean_script(
        r#"
        var f64 = new Float64Array([-0, 0, NaN, Infinity, -Infinity, 1.5]);
        var got = [];
        f64.forEach(v => got.push(v));
        t('-0', Object.is(got[0], -0), true);
        t('+0', Object.is(got[1], 0), true);
        t('nan', Object.is(got[2], NaN), true);
        t('inf', got[3], Infinity);
        t('-inf', got[4], -Infinity);
        t('reduce -0', new Float64Array([-0]).reduce((a, v) => v), -0);
        t('reduce -0 initial', Object.is(new Float64Array([0]).reduce((a, v) => a, -0), -0), true);
        t('reduceRight first -0', Object.is(new Float64Array([1, -0]).reduceRight((a, v, i) => a), -0), true);
        var f32 = new Float32Array([-0, NaN, 16777217]);
        var g2 = [];
        f32.forEach(v => g2.push(v));
        t('f32 -0', Object.is(g2[0], -0), true);
        t('f32 nan', Object.is(g2[1], NaN), true);
        t('f32 round', g2[2], 16777216);
        var u32 = new Uint32Array([0x00000001, 0x7ff80000]);
        var pay = new Float64Array(u32.buffer);
        var out = new Float64Array(1);
        var seen;
        pay.forEach(v => { seen = v; out[0] = v; });
        t('payload is nan', Object.is(seen, NaN), true);
        var back = new Uint32Array(out.buffer);
        "#,
    );
}

/// A callback of every kind (a Proxy with `apply`, a bound function, a bound function of a bound
/// function, a host function, a script function) that allocates between the reads of the walk
/// leaves the BigInt elements, a String, object and BigInt accumulator, the `thisArg` and an
/// array that nothing else holds intact, with a collection at every safe point too.
#[test]
fn what_the_walk_reads_is_kept_across_callbacks_of_every_kind() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    define_function(&mut agent, &realm, "hostNothing", 1, nothing, false);
    let source = r#"
        var fails = [];
        function t(name, got, want) { if (!Object.is(got, want)) fails.push(name + ': got ' + String(got) + ' want ' + String(want)); }
        var junk = () => { var l = []; for (var i = 0; i < 3; i++) l.push({ i }); return l; };
        var N = 10;
        var big = new BigInt64Array(N);
        var ubig = new BigUint64Array(N);
        var sum = 0n, text = '';
        for (var i = 0; i < N; i++) { big[i] = BigInt(i) * 100000000000000000n; ubig[i] = 18446744073709551615n - BigInt(i); sum += big[i]; text += big[i]; }
        var px = new Proxy(function () {}, { apply(target, thisArg, args) { junk(); return { n: args[0].n + args[1] }; } });
        t('proxy reduce', big.reduce(px, { n: 0n }).n, sum);
        var px2 = new Proxy(function () {}, { apply(target, thisArg, args) { junk(); return args[0] + args[1]; } });
        t('proxy reduceRight', big.reduceRight(px2), sum);
        t('proxy reduce no initial', big.reduce(px2), sum);
        function addf(tag, acc, v) { junk(); return { n: acc.n + v, tag }; }
        var bnd = addf.bind(undefined, { tag: 1 });
        t('bound reduce', big.reduce(bnd, { n: 0n }).n, sum);
        var bnd2 = bnd.bind(undefined);
        t('bound bound reduceRight', big.reduceRight(bnd2, { n: 0n }).n, sum);
        var o;
        big.forEach(function (v) { junk(); this.k += v; o = this; }, { k: 0n });
        t('thisArg object', o.k, sum);
        var eo;
        t('every object answers', big.every((v, i, a) => { junk(); eo = {}; return eo; }), true);
        t('some object answers', ubig.some((v, i, a) => { junk(); return v === 0n || { fresh: v }; }), true);
        t('hostNothing forEach', big.forEach(hostNothing), undefined);
        t('hostNothing reduce', big.reduce(hostNothing, 5n), undefined);
        t('hostNothing some', big.some(hostNothing), false);
        t('hostNothing every', big.every(hostNothing), false);
        t('string accumulator', big.reduce((acc, v) => { junk(); return acc + v; }, ''), text);
        t('string accumulator right', big.reduceRight((acc, v) => { junk(); return acc + ',' + v; }, ''), [...text].length > 0 ? Array.from({ length: N }, (_, k) => ',' + big[N - 1 - k]).join('') : '');
        t('unreferenced array', new BigInt64Array([1n, 2n, 3n]).reduce((acc, v, i, a) => { junk(); return acc + v + BigInt(a.length); }, 0n), 15n);
        t('unreferenced Float64', new Float64Array([1.5, 2.5]).reduceRight((acc, v) => { junk(); return acc + v; }), 4);
        var seen = [];
        ubig.reduce((acc, v, i) => { junk(); seen.push(v); return acc; }, 0n);
        t('ubig elements', seen.join(), Array.from({ length: N }, (_, k) => 18446744073709551615n - BigInt(k)).join());
        fails.join('\n')
    "#;
    assert_eq!(eval_text(&mut agent, &realm, source), text(""));
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The live bytes after two collections of a walk that ends in a throw, run again, move as the
/// bytes of a script that throws without a walk do: the mark of the kept stack is released.
#[test]
fn a_walk_that_throws_releases_what_it_kept() {
    fn delta(call: &str) -> i128 {
        let mut agent = agent_with(limits()).unwrap();
        let realm = new_realm(&mut agent);
        let script = format!("try {{ var ta = new Uint8Array(4); {call}; }} catch (e) {{ }} 'x'");
        let mut live = Vec::new();
        for _ in 0..4 {
            assert_eq!(eval_text(&mut agent, &realm, &script), text("x"), "{call}");
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            live.push(i128::from(agent.live_bytes().unwrap()));
        }
        live[3] - live[2]
    }
    let control = delta("throw new Error('x')");
    for call in [
        "ta.forEach(() => { throw new Error('x'); })",
        "ta.every(() => { throw new Error('x'); })",
        "ta.some(() => { throw new Error('x'); })",
        "ta.reduce(() => { throw new Error('x'); }, {})",
        "ta.reduce(() => { throw new Error('x'); })",
        "ta.reduceRight(() => { throw new Error('x'); }, {})",
        "ta.reduceRight(() => { throw new Error('x'); })",
        "ta.forEach(1)",
        "new Uint8Array(0).reduce(() => 1)",
    ] {
        assert_eq!(delta(call), control, "{call}");
    }
}

/// `reduce` whose accumulator doubles a String ends in the memory budget.
#[test]
fn a_reduce_that_grows_a_string_ends_in_the_memory_budget() {
    let mut limits = limits();
    limits.memory_bytes = 4 * 1024 * 1024;
    limits.steps_per_entry = 1 << 40;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let outcome = eval_text(
        &mut agent,
        &realm,
        "new Uint8Array(64).reduce((a, v) => a + a + 'x'.repeat(1000), 'y')",
    );
    assert!(
        matches!(outcome, Outcome::Terminated(Termination::MemoryBudget)),
        "{outcome:?}"
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(eval_text(&mut agent, &realm, "'' + (1 + 1)"), text("2"));
}

/// The steps of the first element of `reduce` and `reduceRight` without an initial value
/// (step 9 of each, `#sec-%typedarray%.prototype.reduce`): the steps of a walk over 64 elements
/// with an initial value less the steps of the same walk without it are 4. The 4 are one more
/// call of the callback and its walk step (`PER_ELEMENT`, 4), plus the step of the literal `0`
/// (1), less the step charged for the first element, which the walk without an initial value
/// takes instead of a call (1). Without that charge the difference is 5.
#[test]
fn the_first_element_of_a_reduce_without_an_initial_value_charges_its_step() {
    let n = 64;
    let mut report = Vec::new();
    for method in ["reduce", "reduceRight"] {
        let with = steps_of(&format!(
            "var f = (a, v) => a; new Uint8Array({n}).{method}(f, 0); 'x'"
        ));
        let without = steps_of(&format!(
            "var f = (a, v) => a; new Uint8Array({n}).{method}(f); 'x'"
        ));
        if with - without != 4 {
            report.push(format!(
                "{method}: with {with} without {without}, the difference is not 4"
            ));
        }
    }
    assert!(report.is_empty(), "{}", report.join("; "));
}

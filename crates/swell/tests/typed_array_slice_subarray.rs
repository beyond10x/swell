//! `%TypedArray%.prototype.slice` and `subarray` (`story:typed-array-slice-and-subarray`;
//! ECMA-262 23.2.3.27 and 23.2.3.30): the steps of the byte copy, of the forward copy and of the
//! element loop, the clause order around script, the arguments of the species constructor, a
//! model of the byte and the element loop over one buffer, the handles a call that runs script
//! holds, and generated scenarios that reach no engine fault. Run also with the feature
//! `collect-every-safe-point`; the generated tests keep a count per mode.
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
/// (`#sec-%typedarray%.prototype.slice`, the branch of equal types): the first byte reaches every
/// byte of the result, as the byte loop of the clause makes it. The copy charges one step a
/// chunk of at most 64 bytes (`an_overlapping_slice_charges_a_step_per_chunk_of_its_distance`
/// pins the counts): under a step budget of 2^14 + 2^12, the buffer of 2^20 bytes is made and a
/// copy of 2^19 bytes ends in `Terminated(StepBudget)`, and the next entry runs.
#[test]
fn slice_into_a_view_behind_its_source_copies_forward_and_ends_in_the_step_budget() {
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
    assert_eq!(
        eval_text(&mut agent, &realm, "l.slice(0, 4).length + ''"),
        text("4")
    );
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
    // The same with a `valueOf` of the end that makes objects too (joined from the adversary
    // pass: this case repeats the first and adds the conversion of `end` and `subarray`'s call).
    run_cases(&[(
        "churn in species, then the end conversion churns too",
        "(function () { var junk; \
             function churn(make) { return sp(function () { junk = [{}, {}, {}, {}]; return make.apply(null, arguments); }); } \
             var ta = new Uint8Array([1, 2, 3, 4, 5]); \
             ta.constructor = churn(function (n) { return new Uint8Array(n); }); \
             var end = { valueOf() { junk = [{}, {}, {}]; return 4; } }; \
             var a = J(ta.slice(1, end)); \
             ta.constructor = sp(function (b, o, l) { junk = [{}, {}, {}]; return new Uint8Array(b, o, l); }); \
             var b = J(ta.subarray({ valueOf() { junk = [{}, {}]; return 1; } }, end)); \
             var big = new BigInt64Array([-1n, 5n]); big.constructor = churn(function (n) { return new BigUint64Array(n); }); \
             var c = Array.prototype.map.call(big.slice(), String).join(); \
             var d = ta.subarray(1).length; \
             return a + '|' + b + '|' + c + '|' + d; })()",
        "2,3,4|2,3,4|18446744073709551615,5|4",
    )]);
}

const PRELUDE: &str = "var J = Function.prototype.call.bind(Array.prototype.join); \
    function sp(f) { return { [Symbol.species]: f }; } \
    function cap(f) { try { return f(); } catch (e) { return e.name; } } 'ready'";

fn run_cases(cases: &[(&str, &str, &str)]) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, PRELUDE), text("ready"));
    let mut wrong = Vec::new();
    for (name, script, expected) in cases {
        let wrapped = format!(
            "(function () {{ try {{ return \"\" + ({script}); }} catch (e) {{ return \"THROW \" + e.name + \": \" + e.message; }} }})()"
        );
        let got = eval_text(&mut agent, &realm, &wrapped);
        if got != text(expected) {
            wrong.push(format!("{name}: expected {expected:?}, got {got:?}"));
        }
        assert_eq!(agent.state(), AgentState::Alive, "{name}");
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn slice_follows_the_clause_order_around_script_and_the_species() {
    run_cases(&[
        (
            "detached in start, count 0",
            "(function () { var ta = new Uint8Array(4); var log = []; \
             ta.constructor = sp(function (n) { log.push('c' + n); return new Uint8Array(n); }); \
             var r = ta.slice({ valueOf() { ta.buffer.transfer(); return 4; } }, 4); \
             return r.length + ':' + log.join(); })()",
            "0:c0",
        ),
        (
            "detached in start, count 1",
            "(function () { var ta = new Uint8Array(4); var log = []; \
             ta.constructor = sp(function (n) { log.push('c' + n); return new Uint8Array(n); }); \
             var e = cap(function () { return ta.slice({ valueOf() { ta.buffer.transfer(); return 3; } }, 4); }); \
             return e + ':' + log.join(); })()",
            "TypeError:c1",
        ),
        (
            "detached in species, count 0 and 4",
            "(function () { var out = []; \
             [4, 0].forEach(function (s) { var ta = new Uint8Array(4); \
               ta.constructor = sp(function (n) { ta.buffer.transfer(); return new Uint8Array(n); }); \
               out.push(cap(function () { return ta.slice(s).length; })); }); return out.join(); })()",
            "0,TypeError",
        ),
        (
            "out of bounds after start valueOf, count 8",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); \
             var ta = new Uint8Array(rab, 0, 8); var log = []; \
             ta.constructor = sp(function (n) { log.push('c' + n); return new Uint8Array(n); }); \
             var e = cap(function () { return ta.slice({ valueOf() { rab.resize(4); return 0; } }); }); \
             return e + ':' + log.join(); })()",
            "TypeError:c8",
        ),
        (
            "end clamped again, rest kept",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); \
             var ta = new Uint8Array(rab); for (var i = 0; i < 8; i++) ta[i] = i + 1; \
             ta.constructor = sp(function (n) { rab.resize(4); var r = new Uint8Array(n); for (var i = 0; i < r.length; i++) r[i] = 9; return r; }); \
             return J(ta.slice(2, 8)); })()",
            "3,4,9,9,9,9",
        ),
        (
            "start past the new length copies nothing",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); \
             var ta = new Uint8Array(rab); for (var i = 0; i < 8; i++) ta[i] = i + 1; \
             ta.constructor = sp(function (n) { rab.resize(4); var r = new Uint8Array(n); for (var i = 0; i < r.length; i++) r[i] = 9; return r; }); \
             return J(ta.slice(6, 8)); })()",
            "9,9",
        ),
        (
            "species answers the source",
            "(function () { var ta = new Uint8Array([1, 2, 3, 4]); \
             ta.constructor = sp(function (n) { return ta; }); var r = ta.slice(1, 3); \
             return (r === ta) + ':' + J(ta); })()",
            "true:2,3,3,4",
        ),
        (
            "species answers the source behind, element size 2",
            "(function () { var ta = new Uint16Array([1, 2, 3, 4]); \
             ta.constructor = sp(function (n) { return ta; }); var r = ta.slice(0, 3); \
             return J(ta); })()",
            "1,2,3,4",
        ),
        (
            "species grows the buffer under a tracking source",
            "(function () { var rab = new ArrayBuffer(4, { maxByteLength: 16 }); \
             var ta = new Uint8Array(rab); for (var i = 0; i < 4; i++) ta[i] = i + 1; \
             ta.constructor = sp(function (n) { rab.resize(8); return new Uint8Array(n); }); \
             return J(ta.slice(1)); })()",
            "2,3,4",
        ),
        (
            "element branch with a shrinking species",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); \
             var ta = new Uint8Array(rab); for (var i = 0; i < 8; i++) ta[i] = i + 1; \
             ta.constructor = sp(function (n) { rab.resize(5); var r = new Float32Array(n); for (var i = 0; i < n; i++) r[i] = 7; return r; }); \
             return J(ta.slice(1)); })()",
            "2,3,4,5,7,7,7",
        ),
        (
            "species of the other content type",
            "(function () { var a = new BigInt64Array(2); a.constructor = sp(function (n) { return new Uint8Array(n); }); \
             var b = new Uint8Array(2); b.constructor = sp(function (n) { return new BigInt64Array(n); }); \
             return cap(function () { return a.slice(); }) + cap(function () { return b.slice(); }) \
             + cap(function () { return a.subarray(); }) + cap(function () { return b.subarray(); }); })()",
            "TypeErrorTypeErrorTypeErrorRangeError",
        ),
        (
            "short result",
            "(function () { var a = new Uint8Array(4); a.constructor = sp(function (n) { return new Uint8Array(n - 1); }); \
             return cap(function () { return a.slice(); }); })()",
            "TypeError",
        ),
    ]);
}

#[test]
fn subarray_gives_the_species_the_clause_arguments_in_order() {
    run_cases(&[
        (
            "arguments of a fixed source",
            "(function () { var b = new ArrayBuffer(16); var ta = new Uint8Array(b, 4, 8); var rec = []; \
             ta.constructor = sp(function (buf, off, len) { \
               rec.push([buf === b, typeof off, off, len, arguments.length].join('/')); \
               return new Uint8Array(buf, off, len); }); \
             ta.subarray(2, 6); ta.subarray(2); ta.subarray(-0, -0); ta.subarray(NaN, Infinity); \
             ta.subarray(-Infinity, -Infinity); ta.subarray(2 ** 60, 2 ** 61); ta.subarray(-(2 ** 60)); \
             ta.subarray(2, undefined); ta.subarray(undefined, -2); \
             return rec.join(' '); })()",
            "true/number/6/4/3 true/number/6/6/3 true/number/4/0/3 true/number/4/8/3 true/number/4/0/3 \
             true/number/12/0/3 true/number/4/8/3 true/number/6/6/3 true/number/4/6/3",
        ),
        (
            "arguments of a length-tracking source",
            "(function () { var rab = new ArrayBuffer(16, { maxByteLength: 32 }); var ta = new Uint8Array(rab, 4); var rec = []; \
             ta.constructor = sp(function (buf, off, len) { \
               rec.push([buf === rab, typeof off, off, len, arguments.length].join('/')); \
               return new Uint8Array(buf, off, len); }); \
             ta.subarray(2); ta.subarray(2, undefined); ta.subarray(2, 5); ta.subarray(-2); ta.subarray(); \
             ta.subarray(0, 12); ta.subarray(0, Infinity); \
             return rec.join(' '); })()",
            "true/number/6//2 true/number/6//2 true/number/6/3/3 true/number/14//2 true/number/4//2 \
             true/number/4/12/3 true/number/4/12/3",
        ),
        (
            "conversion order, the first throw ends it",
            "(function () { var log = []; \
             var s = { valueOf() { log.push('s'); throw 1; } }; var e = { valueOf() { log.push('e'); throw 2; } }; \
             var ta = new Uint8Array(4); var out = []; \
             try { ta.subarray(s, e); } catch (x) { out.push(x); } \
             var s2 = { valueOf() { log.push('s2'); return 0; } }; \
             try { ta.subarray(s2, e); } catch (x) { out.push(x); } \
             try { ta.slice(s, e); } catch (x) { out.push(x); } \
             try { ta.slice(s2, e); } catch (x) { out.push(x); } \
             return log.join() + '|' + out.join(); })()",
            "s,s2,e,s,s2,e|1,2,1,2",
        ),
        (
            "undefined end is not converted",
            "(function () { var n = 0; var old = Number; var ta = new Uint8Array(6); \
             var s = { valueOf() { n++; return 1; } }; \
             return ta.subarray(s).length + ':' + ta.subarray(s, undefined).length + ':' + n; })()",
            "5:5:2",
        ),
        (
            "the length is read before start is converted",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Uint8Array(rab); \
             ta.constructor = sp(function (buf, off, len) { return new Uint8Array(buf, off, len); }); \
             return ta.subarray({ valueOf() { rab.resize(12); return 0; } }, 100).length; })()",
            "8",
        ),
        (
            "the length is read before start is converted, shrink",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Uint8Array(rab, 0); \
             var r = cap(function () { return ta.subarray({ valueOf() { rab.resize(2); return 0; } }, 100).length; }); \
             return r; })()",
            "RangeError",
        ),
        (
            "out of bounds source has length 0",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Uint8Array(rab, 0, 8); \
             rab.resize(4); var r = ta.subarray(1); return r.length + ',' + r.byteOffset; })()",
            "0,0",
        ),
        (
            "out of bounds source with an offset past the end",
            "(function () { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var ta = new Uint8Array(rab, 6, 2); \
             rab.resize(4); return cap(function () { return ta.subarray(); }); })()",
            "RangeError",
        ),
        (
            "detached source",
            "(function () { var ta = new Uint8Array(8); ta.buffer.transfer(); \
             return cap(function () { return ta.subarray(); }) + cap(function () { return ta.slice(); }); })()",
            "TypeErrorTypeError",
        ),
        (
            "not a typed array",
            "(function () { var TA = Object.getPrototypeOf(Int8Array.prototype); \
             var dv = new DataView(new ArrayBuffer(2)); var out = []; \
             [TA.slice, TA.subarray].forEach(function (f) { \
               [undefined, null, 1, {}, [], dv, new ArrayBuffer(1)].forEach(function (t) { \
                 out.push(cap(function () { return f.call(t); })); }); }); \
             return out.join(); })()",
            "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,\
             TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError",
        ),
        (
            "subarray shares the buffer",
            "(function () { var b = new ArrayBuffer(8); var ta = new Uint16Array(b, 2, 3); \
             var s = ta.subarray(1, 2); s[0] = 0x0102; return (s.buffer === b) + ',' + s.byteOffset + ',' + s.length + ',' + J(new Uint8Array(b)); })()",
            "true,4,1,0,0,0,0,2,1,0,0",
        ),
        (
            "subarray of an object whose species is the exemplar",
            "(function () { var ta = new Uint8Array(4); ta.constructor = sp(function () { return ta; }); \
             return cap(function () { return ta.subarray(1) === ta; }); })()",
            "true",
        ),
    ]);
}

#[test]
fn slice_and_subarray_have_the_shape_of_builtin_methods() {
    run_cases(&[(
        "shape",
        "(function () { var TA = Object.getPrototypeOf(Int8Array.prototype); var P = TA; var out = []; \
             ['slice', 'subarray'].forEach(function (n) { var f = P[n]; var d = Object.getOwnPropertyDescriptor(P, n); \
               var l = Object.getOwnPropertyDescriptor(f, 'length'); var m = Object.getOwnPropertyDescriptor(f, 'name'); \
               out.push([f.length, f.name, f.hasOwnProperty('prototype'), cap(function () { return new f(); }), \
                 d.writable, d.enumerable, d.configurable, l.writable, l.enumerable, l.configurable, \
                 m.writable, m.enumerable, m.configurable, Object.getPrototypeOf(f) === Function.prototype].join('/')); }); \
             var all = Reflect.ownKeys(P); var keys = all.filter(function (k) { return typeof k === 'string'; }); \
             var count = function (n) { return keys.filter(function (k) { return k === n; }).length; }; \
             var sym = all.findIndex(function (k) { return typeof k === 'symbol'; }); \
             return out.join(' ') + ' ' + [count('slice'), count('subarray'), keys.indexOf('slice') < keys.indexOf('subarray'), all.indexOf('subarray') < sym].join('-'); })()",
        "2/slice/false/TypeError/true/false/true/false/false/true/false/false/true/true \
             2/subarray/false/TypeError/true/false/true/false/false/true/false/false/true/true \
             1-1-true-true",
    )]);
}

#[test]
fn slice_of_bigint_arrays_copies_the_64_bits_at_the_edges() {
    run_cases(&[
        (
            "signed into unsigned",
            "(function () { var s = new BigInt64Array([-1n, 2n ** 63n - 1n, -(2n ** 63n), 0n, 1n]); \
             s.constructor = sp(function (n) { return new BigUint64Array(n); }); \
             return Array.prototype.map.call(s.slice(), String).join(); })()",
            "18446744073709551615,9223372036854775807,9223372036854775808,0,1",
        ),
        (
            "unsigned into signed",
            "(function () { var s = new BigUint64Array([2n ** 64n - 1n, 2n ** 63n, 0n, 2n ** 63n - 1n]); \
             s.constructor = sp(function (n) { return new BigInt64Array(n); }); \
             return Array.prototype.map.call(s.slice(1), String).join(); })()",
            "-9223372036854775808,0,9223372036854775807",
        ),
        (
            "over one buffer, behind",
            "(function () { var b = new ArrayBuffer(48); var s = new BigInt64Array(b, 0, 4); \
             s[0] = 1n; s[1] = 2n; s[2] = 3n; s[3] = -4n; \
             s.constructor = sp(function (n) { return new BigUint64Array(b, 8, n); }); \
             s.slice(); return Array.prototype.map.call(new BigUint64Array(b), String).join(); })()",
            "1,1,1,1,1,0",
        ),
        (
            "over one buffer, before",
            "(function () { var b = new ArrayBuffer(48); var s = new BigInt64Array(b, 16, 3); \
             s[0] = 1n; s[1] = 2n; s[2] = -3n; \
             s.constructor = sp(function (n) { return new BigUint64Array(b, 8, n); }); \
             s.slice(); return Array.prototype.map.call(new BigUint64Array(b), String).join(); })()",
            "0,1,2,18446744073709551613,18446744073709551613,0",
        ),
    ]);
}

const MODEL: &str = "
var seed = SEED;
function rnd(n) { seed = (seed * 48271) % 2147483647; return seed % n; }
var B = 32;
var out = []; var done = 0, overlapped = 0, skipped = 0;
function clampIdx(v, len, d) { if (v === undefined) return d; return v < 0 ? Math.max(len + v, 0) : Math.min(v, len); }
function one(S, T) {
  var szS = S.BYTES_PER_ELEMENT, szT = T.BYTES_PER_ELEMENT;
  var sOff = szS * rnd(Math.floor(B / szS) / 2 + 1);
  var sLen = rnd(Math.floor((B - sOff) / szS) + 1);
  var start = rnd(sLen + 4) - 2; var end = rnd(5) === 0 ? undefined : rnd(sLen + 4) - 2;
  var si = clampIdx(start, sLen, 0), ei = clampIdx(end, sLen, sLen), n = Math.max(ei - si, 0);
  var room = B - n * szT;
  if (room < 0) { skipped++; return; }
  var tOff;
  if (rnd(3) > 0) {
    var base = Math.floor(sOff / szT) * szT + szT * (rnd(5) - 2);
    tOff = (base >= 0 && base <= room) ? base : szT * rnd(Math.floor(room / szT) + 1);
  } else tOff = szT * rnd(Math.floor(room / szT) + 1);
  var buf = new ArrayBuffer(B); var u = new Uint8Array(buf); var init = [];
  for (var i = 0; i < B; i++) { u[i] = rnd(256); init.push(u[i]); }
  var src = new S(buf, sOff, sLen);
  src.constructor = sp(function (c) { return new T(buf, tOff, c); });
  var r = src.slice(start, end);
  var real = J(u);
  var buf2 = new ArrayBuffer(B); var m = new Uint8Array(buf2); for (var i = 0; i < B; i++) m[i] = init[i];
  if (S === T) {
    var s = si * szS + sOff, t = tOff, lim = tOff + n * szS;
    if (t > s && t < lim) overlapped++;
    while (t < lim) { m[t] = m[s]; s++; t++; }
  } else {
    var sv = new S(buf2, sOff, sLen), tv = new T(buf2, tOff, n);
    for (var k = si, w = 0; k < ei; k++, w++) tv[w] = sv[k];
    if (tOff > sOff && tOff < sOff + (sLen) * szS) overlapped++;
  }
  var model = J(m);
  var rm = J(new T(buf2, tOff, n));
  done++;
  if (real !== model || J(r) !== rm || r.length !== n)
    out.push(S.name + '>' + T.name + ' sOff=' + sOff + ' sLen=' + sLen + ' start=' + start + ' end=' + end + ' tOff=' + tOff + ' real=' + real + ' model=' + model);
}
";

fn model_script(seed: u32, body: &str) -> String {
    format!(
        "{}try {{ {} }} catch (e) {{ out.push('THROW ' + e.name + ': ' + e.message); }} out.length ? out.slice(0, 3).join(' ;; ') : 'ok ' + done + ' ' + (overlapped > 0) ;",
        MODEL.replace("SEED", &seed.to_string()),
        body
    )
}

const FUZZ: &str = "
var seed = SEED;
function rnd(n) { seed = (seed * 48271) % 2147483647; return seed % n; }
var Ts = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array];
var Bs = [BigInt64Array, BigUint64Array];
var names = {}; var ok = 0;
function note(e) { var k = (e && e.name) || String(e); names[k] = (names[k] || 0) + 1; }
function scenario() {
  var pool = rnd(5) === 0 ? Bs : Ts;
  var S = pool[rnd(pool.length)], sz = S.BYTES_PER_ELEMENT;
  var resizable = rnd(3) > 0;
  var buf = resizable ? new ArrayBuffer(32, { maxByteLength: 64 }) : new ArrayBuffer(32);
  var u = new Uint8Array(buf); for (var i = 0; i < 32; i++) u[i] = rnd(256);
  var srcOff = sz * rnd(Math.floor(32 / sz) / 2 + 1);
  var tracking = resizable && rnd(2) === 0;
  var given = rnd(Math.floor((32 - srcOff) / sz) + 1);
  var src = tracking ? new S(buf, srcOff) : new S(buf, srcOff, given);
  function act() {
    var k = rnd(6);
    try {
      if (k === 1 || k === 2) buf.resize(rnd(65));
      else if (k === 3) buf.resize(rnd(33));
      else if (k === 4 && rnd(4) === 0) buf.transfer();
    } catch (e) { note(e); }
  }
  function val() {
    var k = rnd(9);
    if (k === 0) return undefined;
    if (k === 1) return -0;
    if (k === 2) return NaN;
    if (k === 3) return Infinity;
    if (k === 4) return -Infinity;
    if (k === 5) return { valueOf() { act(); return rnd(40) - 8; } };
    if (k === 6) return { valueOf() { return rnd(40) - 8; } };
    return rnd(40) - 8;
  }
  var kind = rnd(7);
  src.constructor = sp(function () {
    act();
    var args = arguments;
    var S2 = (pool === Bs ? Bs : Ts);
    S2 = S2[rnd(S2.length)];
    if (kind === 0) return new S2(args.length === 1 ? args[0] : 0);
    if (kind === 1) { var c = args.length === 1 ? args[0] : 0; return new S2(buf, S2.BYTES_PER_ELEMENT * rnd(Math.floor(32 / S2.BYTES_PER_ELEMENT) / 2 + 1), c + rnd(2)); }
    if (kind === 2) return new S2(buf, S2.BYTES_PER_ELEMENT * rnd(Math.floor(32 / S2.BYTES_PER_ELEMENT) / 2 + 1));
    if (kind === 3) return src;
    if (kind === 4) return new S2(args.length === 1 ? Math.max(args[0] - 1, 0) : 0);
    if (kind === 5) return new S(buf, srcOff, rnd(3));
    return new S(buf);
  });
  try { var r = src.slice(val(), val()); ok++; var l = r.length; J(r); } catch (e) { note(e); }
  try { var r2 = src.subarray(val(), val()); ok++; var l2 = r2.length; J(r2); } catch (e) { note(e); }
}
";

/// A step budget ends the BigInt element branch and leaves the agent usable.
#[test]
fn slice_of_bigint_elements_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 14;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let setup = "var a = new BigInt64Array(2 ** 15); \
        a.constructor = sp(function (n) { return new BigUint64Array(n); }); 'ok'";
    assert_eq!(eval_text(&mut agent, &realm, PRELUDE), text("ready"));
    assert_eq!(eval_text(&mut agent, &realm, setup), text("ok"));
    assert_eq!(
        eval_text(&mut agent, &realm, "a.slice()"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(eval_text(&mut agent, &realm, "1 + 1 + ''"), text("2"));
}

/// A `slice` whose result is over the memory budget is a `RangeError` the script can catch (the
/// allocation of the result is refused), with no fault and the agent `Alive`.
#[test]
fn slice_over_the_memory_budget_ends_without_a_fault() {
    let mut limits = limits();
    limits.memory_bytes = 3 * 1024 * 1024;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, PRELUDE), text("ready"));
    let script = "var a = new Uint8Array(2 ** 20 + 2 ** 19); \
        try { a.slice(); 'made' } catch (e) { e.name }";
    assert_eq!(eval_text(&mut agent, &realm, script), text("RangeError"));
    assert_eq!(agent.state(), AgentState::Alive);
}

/// Sources that end at the last byte of their buffer, with the result at the front, at the same
/// place, behind it (as far as the buffer goes) and the source itself, for every element type
/// (two sizes with a collection at every safe point, where each pass costs a tenth of a second).
#[test]
fn slice_of_sources_that_end_at_the_last_byte_of_the_buffer() {
    let types = if cfg!(feature = "collect-every-safe-point") && !full_counts() {
        "Uint8Array, Float64Array"
    } else {
        "Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array"
    };
    let script = "(function () { var out = []; var bad = []; \
         var all = [TYPES]; \
         all.forEach(function (T) { var sz = T.BYTES_PER_ELEMENT; \
           [0, 1, 2, 3].forEach(function (mode) { \
             var buf = new ArrayBuffer(24); var src = new T(buf, 24 - 3 * sz, 3); \
             for (var i = 0; i < 3; i++) src[i] = i + 1; \
             var at = [0, 24 - 3 * sz, Math.max(24 - 4 * sz, 0), 0][mode]; \
             src.constructor = sp(function (n) { return mode === 3 ? src : new T(buf, at, n); }); \
             var r = src.slice(1); \
             var want = mode === 3 ? '2,3,3' : '2,3'; \
             if (mode === 3) { if (J(src) !== want) bad.push(T.name + mode + ' ' + J(src)); } \
             else if (J(r) !== want) bad.push(T.name + mode + ' ' + J(r)); }); }); \
         return 'bad=' + bad.join(' '); })()"
        .replace("TYPES", types);
    run_cases(&[("edges", &script, "bad=")]);
}

/// A result that is a view of another buffer at an offset inside the range read: the bytes land in
/// that other buffer and the source's buffer stays as it was.
#[test]
fn slice_into_another_buffer_at_an_offset_leaves_the_source_buffer() {
    run_cases(&[(
        "another buffer",
        "(function () { var src = new Uint8Array([1, 2, 3, 4]); var b2 = new ArrayBuffer(8); \
         src.constructor = sp(function (n) { return new Uint8Array(b2, 2, n); }); src.slice(); \
         return J(new Uint8Array(b2)) + '|' + J(src); })()",
        "0,0,1,2,3,4,0,0|1,2,3,4",
    )]);
}

/// The byte branch is charged by the 64 bytes and no more: 2^18 bytes under a budget of 2^14
/// steps are copied (the element branch would charge 2^18).
#[test]
fn slice_of_equal_types_costs_under_a_step_per_64_bytes() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 14;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, PRELUDE), text("ready"));
    let script = "var a = new Uint8Array(2 ** 17); a[0] = 3; var r = a.slice(); r[0] + ''";
    assert_eq!(eval_text(&mut agent, &realm, script), text("3"));
}

/// Whether the lane `slow` asks for the full counts (`SWELL_FULL_COUNTS=1`).
fn full_counts() -> bool {
    std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
}

/// The count of cases of a generated test: `full` in the lane `slow` (`SWELL_FULL_COUNTS=1`),
/// `full_collect` in the lane's build with a collection at every safe point (each case there costs
/// 0.05 to 0.07 CPU seconds at opt-level 1, and a test stays under 2.5 CPU seconds at its full
/// count), `sample` with a collection at every safe point in the gate (each case then costs about
/// a second and a half), `gate` otherwise. The smaller counts still read the same code; the
/// default mode, which the gate and the lane run, keeps the count that finds a wrong byte.
fn count(full: u32, full_collect: u32, gate: u32, sample: u32) -> u32 {
    if full_counts() {
        if cfg!(feature = "collect-every-safe-point") {
            full_collect
        } else {
            full
        }
    } else if cfg!(feature = "collect-every-safe-point") {
        sample
    } else {
        gate
    }
}

/// Run the model script over `cases` cases of `body` (which names `cases`) and check that no case
/// differs from the byte loop (or the element loop) written in the script. The answer starts with
/// `expect_prefix`.
fn check_model(seed: u32, body: &str, expect_prefix: &str) {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, PRELUDE), text("ready"));
    let got = eval_text(&mut agent, &realm, &model_script(seed, body));
    match &got {
        Outcome::Normal(s) if s.starts_with(&format!("\"{expect_prefix}")) => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(agent.state(), AgentState::Alive);
}

/// `slice` into a view of one buffer with the same element type equals the clause's byte loop
/// (a model written in the script), for every element size, with the result before, at and
/// behind the range read, and `start` and `end` in and out of the array: 200 cases in the gate,
/// 270 in the lane `slow` (27 with a collection at every safe point), 1 with a collection at every
/// safe point in the gate.
#[test]
fn slice_of_one_type_over_one_buffer_equals_the_byte_loop() {
    let cases = count(270, 27, 200, 1);
    // At 200 cases the result goes behind the range read in some of them (that is the point).
    let prefix = if cases >= 200 {
        format!("ok {cases} true")
    } else {
        format!("ok {cases} ")
    };
    check_model(
        20_261_130,
        &format!(
            "var Ts = [Int8Array, Uint8Array, Int16Array, Uint16Array, Int32Array, Float32Array, Float64Array, BigInt64Array, BigUint64Array]; \
             for (var q = 0; q < {cases}; q++) {{ var T = Ts[q % Ts.length]; one(T, T); }}"
        ),
        &prefix,
    );
}

/// `slice` into a view of one buffer with another element type equals the clause's element loop,
/// for pairs of types of one size and of two sizes, Number and BigInt: 200 cases in the gate,
/// 270 in the lane `slow` (27 with a collection at every safe point), 1 with a collection at every
/// safe point in the gate.
#[test]
fn slice_of_two_types_over_one_buffer_equals_the_element_loop() {
    let cases = count(270, 27, 200, 1);
    check_model(
        4_711,
        &format!(
            "var Ps = [[Int8Array, Uint8Array], [Int16Array, Uint16Array], [BigInt64Array, BigUint64Array], [Float32Array, Int32Array], \
             [Uint8Array, Int8Array], [BigUint64Array, BigInt64Array], [Int32Array, Float32Array], [Uint16Array, Uint8Array], [Uint8Array, Uint16Array]]; \
             for (var q = 0; q < {cases}; q++) {{ var P = Ps[q % Ps.length]; one(P[0], P[1]); }}"
        ),
        "ok ",
    );
}

/// Generated scenarios of `slice` and `subarray` (resizable and fixed buffers, a shrink, a
/// growth or a detach in a `valueOf` and in the species constructor, results of every shape)
/// reach no engine fault: each scenario ends in a value, a `TypeError` or a `RangeError`, and
/// the agent goes on. Five seeds of 40 scenarios in the gate, of 150 in the lane `slow` (7 with a
/// collection at every safe point; the five seeds stay), of 1 (one seed) with a collection at every
/// safe point in the gate.
#[test]
fn slice_and_subarray_reach_no_engine_fault_in_generated_scenarios() {
    let scenarios = count(150, 7, 40, 1);
    let seeds = if cfg!(feature = "collect-every-safe-point") && !full_counts() {
        1
    } else {
        5
    };
    for seed in [1_u32, 777_777, 31_337, 2_024, 99].into_iter().take(seeds) {
        let script = format!(
            "{}for (var q = 0; q < {scenarios}; q++) scenario(); JSON.stringify(names) + ' ok=' + ok;",
            FUZZ.replace("SEED", &seed.to_string())
        );
        let mut agent = agent_with(limits()).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(eval_text(&mut agent, &realm, PRELUDE), text("ready"));
        let got = eval_text(&mut agent, &realm, &script);
        assert!(matches!(got, Outcome::Normal(_)), "seed {seed}: {got:?}");
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// The steps an entry spent on `script`, which answers `'x'`.
fn steps_of(script: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, script), text("x"));
    agent.last_entry_steps().unwrap()
}

/// A copy of 2^16 bytes into a view of its own buffer `distance` bytes behind goes forward in
/// chunks of `min(distance, 64)` bytes, one step a chunk: the steps of `slice(0, 65536)` over those of
/// `slice(0, 0)` (the same script, no byte moved) are 1,024 at a distance of 64 (one step per 64
/// bytes), 8,192 at 8 and 65,536 at 1.
#[test]
fn an_overlapping_slice_charges_a_step_per_chunk_of_its_distance() {
    for (distance, expected) in [(64_u32, 1_024_u64), (8, 8_192), (1, 65_536)] {
        let make = |call: &str| {
            format!(
                "var c = new ArrayBuffer(2 ** 16 + 128); var l = new Uint8Array(c, 0, 2 ** 16); \
                 l.constructor = {{ [Symbol.species]: function (n) {{ return new Uint8Array(c, {distance}, n); }} }}; \
                 {call}; 'x'"
            )
        };
        let moved = steps_of(&make("l.slice(0, 65536)"));
        let none = steps_of(&make("l.slice(0, 0)"));
        assert_eq!(moved - none, expected, "distance {distance}");
    }
}

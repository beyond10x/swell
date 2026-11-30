//! Tests of `copyWithin`, `fill` and `reverse` of `%TypedArray.prototype%`
//! (`story:typed-array-fill-copywithin-reverse`; ECMA-262 23.2.3.6, 23.2.3.9 and 23.2.3.25): the
//! bytes of the three methods against a model written in script for the 12 element types, the
//! order of the conversions and the reads of the length again, the faults an array at the edge of
//! its buffer could cause, the handles held across conversions that allocate, the step charges
//! and what a budget leaves. Run also with the feature `collect-every-safe-point`, where the
//! model cases are a smaller sample. The behaviour on the whole is held by the test262 part run.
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

fn say(outcome: Outcome) -> String {
    match outcome {
        Outcome::Normal(s) => s,
        other => format!("{other:?}"),
    }
}

const PRELUDE: &str = r##"
var seed = 2463534242, cases = 0;
function rnd(n) { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return (seed >>> 8) % n; }
function rb() { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed >>> 24; }
var names = ['Int8Array','Uint8Array','Uint8ClampedArray','Int16Array','Uint16Array','Int32Array','Uint32Array','Float32Array','Float64Array','BigInt64Array','BigUint64Array','Float16Array'];
if (!HEAVY) names = ['Uint8Array','Float32Array'];
function trunc(r) { return r < 0 ? Math.ceil(r) : Math.floor(r); }
function idx(v, len, dflt) {
  if (v === undefined) return dflt;
  var r = Number(v); if (r !== r) r = 0; r = trunc(r);
  if (r === -Infinity) return 0;
  if (r < 0) return Math.max(len + r, 0);
  return Math.min(r, len);
}
function arg(len) {
  var k = rnd(16);
  if (k === 0) return undefined;
  if (k === 1) return Infinity;
  if (k === 2) return -Infinity;
  if (k === 3) return NaN;
  if (k === 4) return (rnd(2) ? 1 : -1) * (rnd(len + 3) + 0.5);
  if (k === 5) return String(rnd(len + 3) - 1);
  if (k === 6) return 9007199254740992;
  if (k === 7) return -9007199254740992;
  return rnd(2 * len + 7) - (len + 3);
}
function specialNaN(size) {
  var s = rnd(2) << 7;
  if (size === 4) return [rnd(256) | 1, rnd(256), 0x80 | rnd(64), 0x7f | s];
  if (size === 8) return [rnd(256) | 1, rnd(256), rnd(256), rnd(256), rnd(256), rnd(256), 0xf0 | rnd(8), 0x7f | s];
  return [rnd(256) | 1, 0x7d | s];
}
function build(name, mode, L) {
  var T = globalThis[name], size = T.BYTES_PER_ELEMENT;
  var off = (mode & 1) ? size * (1 + rnd(3)) : 0;
  var tracking = (mode & 2) !== 0;
  var total = off + L * size + rnd(size);
  var buf, ta;
  if (tracking) { buf = new ArrayBuffer(total, { maxByteLength: total + 32 }); ta = new T(buf, off); }
  else { buf = new ArrayBuffer(total); ta = new T(buf, off, L); }
  if (ta.length !== L) throw new Error('length ' + ta.length + ' for ' + L);
  var u8 = new Uint8Array(buf);
  for (var i = 0; i < total; i++) u8[i] = (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) >>> 24;
  if (name.charAt(0) === 'F' && L >= 2) {
    var p = rnd(L), q = (p + 1 + rnd(L - 1)) % L, nb = specialNaN(size);
    for (var j = 0; j < size; j++) { u8[off + p * size + j] = nb[j]; u8[off + q * size + j] = j === size - 1 ? 0x80 : 0; }
  }
  return { T: T, size: size, off: off, L: L, buf: buf, ta: ta, u8: u8, total: total, tracking: tracking };
}
function copyOf(u8) { var n = u8.length, m = new Uint8Array(n); for (var i = 0; i < n; i++) m[i] = u8[i]; return m; }
function same(c, model, what) {
  var a = c.u8, n = c.total; for (var i = 0; i < n; i++) if (a[i] !== model[i]) throw new Error(what + ' byte ' + i + ' got ' + c.u8[i] + ' want ' + model[i] + ' T=' + c.T.name + ' off=' + c.off + ' L=' + c.L + ' tracking=' + c.tracking);
  cases++;
}
function modelCopyWithin(m, off, size, len, target, start, end) {
  var t = idx(target, len, 0), s = idx(start, len, 0), e = idx(end, len, len);
  var count = Math.min(e - s, len - t);
  if (count > 0) {
    var to = t * size + off, from = s * size + off, cb = count * size, dir = 1;
    if (from < to && to < from + cb) { dir = -1; from += cb - 1; to += cb - 1; }
    while (cb > 0) { m[to] = m[from]; from += dir; to += dir; cb--; }
  }
}
function modelFill(m, off, size, len, vb, start, end) {
  var s = idx(start, len, 0), e = idx(end, len, len);
  for (var k = s; k < e; k++) for (var j = 0; j < size; j++) m[off + k * size + j] = vb[j];
}
function modelReverse(m, off, size, len) {
  var mid = Math.floor(len / 2);
  for (var lo = 0; lo !== mid; lo++) {
    var up = len - lo - 1;
    for (var j = 0; j < size; j++) { var x = m[off + lo * size + j]; m[off + lo * size + j] = m[off + up * size + j]; m[off + up * size + j] = x; }
  }
}
"##;

const COPY_WITHIN: &str = r##"
var fixed = HEAVY ? [[2, 0, undefined], [0, 3, undefined], [1, 0, -1], [5, 2, -3]] : [];
for (var n = 0; n < names.length; n++) {
  for (var f = 0; f < fixed.length; f++) {
    var size = globalThis[names[n]].BYTES_PER_ELEMENT, L = Math.ceil(140 / size);
    var c = build(names[n], 3, L);
    var m = copyOf(c.u8);
    var t = fixed[f][0], s = fixed[f][1], e = fixed[f][2] === undefined ? undefined : L + fixed[f][2];
    c.ta.copyWithin(t, s, e);
    modelCopyWithin(m, c.off, c.size, L, t, s, e);
    same(c, m, 'fixed copyWithin(' + t + ',' + s + ',' + e + ')');
  }
}
for (var round = 0; round < (HEAVY ? 2 : 1); round++)
for (var n = 0; n < names.length; n++) {
  for (var mode = 0; mode < 4; mode++) {
    var L = rnd(18);
    var c = build(names[n], mode, L);
    var m = copyOf(c.u8);
    var t = arg(L), s = arg(L), e = arg(L);
    var r = (e === undefined && rnd(2)) ? c.ta.copyWithin(t, s) : c.ta.copyWithin(t, s, e);
    if (r !== c.ta) throw new Error('copyWithin answered another object');
    modelCopyWithin(m, c.off, c.size, L, t, s, e);
    same(c, m, 'copyWithin(' + String(t) + ',' + String(s) + ',' + String(e) + ')');
  }
}
'copyWithin ' + cases;
"##;

const FILL: &str = r##"
var numbers = [0, -0, NaN, 1.5, -1.5, 2.5, 0.5, 254.5, 255.5, 255, 256, 257, -1, 127, 128, -129, 32768, 65535, 65536, 65537, 2147483648, 4294967299, 9007199254740993, 1e40, -1e40, 3.4e38, 1e-50, Infinity, -Infinity, 16777217, 300, -5, '7', true, null, undefined];
var bigs = [0n, -1n, 1n, 9223372036854775808n, 18446744073709551621n, -9223372036854775808n, 1180591620717411303431n, -36893488147419103232n, 18446744073709551616n];
for (var round = 0; round < (HEAVY ? 2 : 1); round++)
for (var n = 0; n < names.length; n++) {
  for (var mode = 0; mode < 4; mode++) {
    var L = rnd(18);
    var c = build(names[n], mode, L);
    var big = names[n].charAt(0) === 'B';
    var v = big ? bigs[rnd(bigs.length)] : numbers[rnd(numbers.length)];
    var scratch = new c.T(1); scratch[0] = (big || typeof v === 'number') ? v : Number(v);
    var vb = new Uint8Array(scratch.buffer);
    var m = copyOf(c.u8);
    var s = arg(L), e = arg(L);
    var r = (e === undefined && rnd(2)) ? c.ta.fill(v, s) : c.ta.fill(v, s, e);
    if (r !== c.ta) throw new Error('fill answered another object');
    modelFill(m, c.off, c.size, L, vb, s, e);
    same(c, m, 'fill(' + String(v) + ',' + String(s) + ',' + String(e) + ')');
  }
}
'fill ' + cases;
"##;

const REVERSE: &str = r##"
for (var L = 0; L <= 9; L += (HEAVY ? 1 : 5))
for (var n = 0; n < names.length; n++) {
  for (var mode = 3; mode < 4; mode++) {
    var c = build(names[n], mode, L);
    var m = copyOf(c.u8);
    var r = c.ta.reverse();
    if (r !== c.ta) throw new Error('reverse answered another object');
    modelReverse(m, c.off, c.size, L);
    same(c, m, 'reverse');
  }
}
'reverse ' + cases;
"##;

/// The bytes against a model in script, one run of `script` after the prelude; it answers
/// `"<label> <cases>"` with the number of cases that agreed.
fn model_run(script: &str, label: &str, most_cases_below: u32) {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 28;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let heavy = !cfg!(feature = "collect-every-safe-point");
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var HEAVY = {heavy}; {PRELUDE} 'ready'")
        ),
        text("ready")
    );
    let got = say(eval_text(&mut agent, &realm, script));
    assert!(got.starts_with(&format!("\"{label} ")), "{label}: {got}");
    let total: u32 = got
        .trim_matches('"')
        .rsplit(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    println!("MODEL {label} {total} cases");
    assert!(total >= if heavy { most_cases_below } else { 4 }, "{got}");
}

/// 12 types x (4 fixed ranges over 140 bytes + 2 rounds x 4 modes of generated arguments).
#[test]
fn bytes_against_a_model_copy_within() {
    model_run(COPY_WITHIN, "copyWithin", 144);
}

/// 12 types x 2 rounds x 4 modes of generated values and ranges.
#[test]
fn bytes_against_a_model_fill() {
    model_run(FILL, "fill", 96);
}

/// every length from 0 to 9, 12 types, an array with a byte offset on a length-tracking buffer.
#[test]
fn bytes_against_a_model_reverse() {
    model_run(REVERSE, "reverse", 120);
}

const VALUE_BYTES: &str = r##"
function vb(T, v) { var t = new T(2); t.fill(v, 1); return [...new Uint8Array(t.buffer, T.BYTES_PER_ELEMENT)].join(','); }
var out = [];
out.push(vb(Float32Array, NaN));
out.push(vb(Float32Array, -0));
out.push(vb(Float32Array, 1e40));
out.push(vb(Float32Array, -1e40));
out.push(vb(Float32Array, 16777217));
out.push(vb(Float16Array, NaN) + ';' + vb(Float16Array, -0) + ';' + vb(Float16Array, 1.5) + ';' + vb(Float16Array, 65520) + ';' + vb(Float16Array, 65519) + ';' + vb(Float16Array, 1e-8) + ';' + vb(Float16Array, 6e-8));
out.push(String(new BigInt64Array(1).fill('12')[0] === 12n) + String(new BigInt64Array(1).fill(true)[0] === 1n) + (() => { try { new BigInt64Array(1).fill(null); return 'none'; } catch (e) { return e.name; } })() + String(new BigUint64Array(1).fill(-1n)[0] === 2n ** 64n - 1n));
out.push(vb(Float64Array, NaN));
out.push(vb(Float64Array, -0));
out.push(vb(Float64Array, 1.5));
out.push(vb(Uint8Array, 257) + ';' + vb(Uint8Array, -1) + ';' + vb(Uint8Array, 1.9) + ';' + vb(Uint8Array, -1.9) + ';' + vb(Uint8Array, NaN) + ';' + vb(Uint8Array, Infinity) + ';' + vb(Uint8Array, 4294967301));
out.push(vb(Int8Array, 128) + ';' + vb(Int8Array, 255) + ';' + vb(Int8Array, -129));
out.push(vb(Uint8ClampedArray, 300) + ';' + vb(Uint8ClampedArray, -5) + ';' + vb(Uint8ClampedArray, 1.5) + ';' + vb(Uint8ClampedArray, 2.5) + ';' + vb(Uint8ClampedArray, 0.5) + ';' + vb(Uint8ClampedArray, 254.5) + ';' + vb(Uint8ClampedArray, 255.5) + ';' + vb(Uint8ClampedArray, NaN) + ';' + vb(Uint8ClampedArray, Infinity) + ';' + vb(Uint8ClampedArray, -Infinity));
out.push(vb(Int16Array, 65537) + ';' + vb(Int16Array, 32768));
out.push(vb(Uint32Array, 4294967299) + ';' + vb(Uint32Array, -1) + ';' + vb(Int32Array, 2147483648));
out.push(vb(BigInt64Array, 2n ** 64n + 5n) + ';' + vb(BigInt64Array, -1n) + ';' + vb(BigInt64Array, 2n ** 70n + 2n ** 63n));
out.push(vb(BigUint64Array, -1n) + ';' + vb(BigUint64Array, 2n ** 64n) + ';' + vb(BigUint64Array, 2n ** 200n + 3n));
out.join('|');
"##;

/// The bytes `fill` writes for NaN, -0, values past the range and a BigInt over 64 bits.
#[test]
fn fill_bytes_of_special_values() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let want = [
        "0,0,192,127",
        "0,0,0,128",
        "0,0,128,127",
        "0,0,128,255",
        "0,0,128,75",
        "0,126;0,128;0,62;0,124;255,123;0,0;1,0",
        "truetrueTypeErrortrue",
        "0,0,0,0,0,0,248,127",
        "0,0,0,0,0,0,0,128",
        "0,0,0,0,0,0,248,63",
        "1;255;1;255;0;0;5",
        "128;255;127",
        "255;0;2;2;0;254;255;0;255;0",
        "1,0;0,128",
        "3,0,0,0;255,255,255,255;0,0,0,128",
        "5,0,0,0,0,0,0,0;255,255,255,255,255,255,255,255;0,0,0,0,0,0,0,128",
        "255,255,255,255,255,255,255,255;0,0,0,0,0,0,0,0;3,0,0,0,0,0,0,0",
    ]
    .join("|");
    assert_eq!(eval_text(&mut agent, &realm, VALUE_BYTES), text(&want));
}

const ORDER: &str = r##"
var out = [], log = [];
function vo(name, v) { return { valueOf() { log.push(name); return v; } }; }
function flush() { var s = log.join(''); log = []; return s; }
function tryit(f) { var r; try { f(); r = 'ok'; } catch (e) { r = e.name; } return r + ':' + flush(); }
function det(ab, v) { return { valueOf() { ab.transfer(); return v; } }; }
function rs(rab, n, v) { return { valueOf() { rab.resize(n); return v; } }; }
function show(t) { return [...t].join(','); }
function mk() { var rab = new ArrayBuffer(8, { maxByteLength: 16 }); var t = new Uint8Array(rab); for (var i = 0; i < 8; i++) t[i] = i + 1; return { rab: rab, t: t }; }
var TAP = Object.getPrototypeOf(Uint8Array.prototype);
out.push(tryit(() => new BigInt64Array(2).fill(1, vo('s', 0), vo('e', 2))));
out.push(tryit(() => new Uint8Array(2).fill(1n, vo('s', 0), vo('e', 2))));
out.push(tryit(() => new Uint8Array(2).fill(vo('v', 1), vo('s', 0), vo('e', 2))));
out.push(tryit(() => new BigInt64Array(2).fill({ valueOf() { log.push('v'); return 1n; } }, vo('s', 0), vo('e', 2))));
out.push(tryit(() => new Uint8Array(4).copyWithin(vo('t', 0), vo('s', 1), vo('e', 3))));
out.push(tryit(() => new Uint8Array(2).fill({ valueOf() { log.push('v'); throw new RangeError('x'); } }, vo('s', 0))));
out.push(tryit(() => new Uint8Array(2).fill(1, { valueOf() { log.push('s'); throw new RangeError('x'); } }, vo('e', 0))));
out.push(tryit(() => new Uint8Array(2).copyWithin({ valueOf() { log.push('t'); throw new RangeError('x'); } }, vo('s', 0))));
out.push(tryit(() => TAP.fill.call({}, vo('v', 1))));
out.push(tryit(() => TAP.copyWithin.call(undefined, vo('t', 1))));
out.push(tryit(() => TAP.reverse.call(new DataView(new ArrayBuffer(2)))));
out.push(tryit(() => new Uint8Array(2).fill(Symbol())));
out.push(tryit(() => new BigInt64Array(2).fill(1.5)));
out.push(tryit(() => new BigInt64Array(2).fill('x')));
out.push(show(new Uint8Array([1, 2, 3, 4]).copyWithin(0, 1, undefined)));
out.push(show(new Uint8Array([1, 2, 3, 4]).fill(9, 1, undefined)));
var ab, t, r;
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
out.push(tryit(() => t.fill(det(ab, 1))));
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
out.push(tryit(() => t.fill(1, det(ab, 0))));
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
out.push(tryit(() => t.fill(1, 0, det(ab, 4))));
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
out.push(tryit(() => t.fill(1, 8, det(ab, 4))));
ab = new ArrayBuffer(0); t = new Uint8Array(ab);
out.push(tryit(() => t.fill(1, 0, det(ab, 0))));
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
out.push(tryit(() => t.copyWithin(det(ab, 0), 1, 4)));
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
out.push(tryit(() => t.copyWithin(0, 1, det(ab, 4))));
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
r = t.copyWithin(0, 4, det(ab, 2)); out.push('c0 ' + (r === t) + ab.detached);
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
r = t.copyWithin(det(ab, 0), 0, 0); out.push('c0b ' + (r === t) + ab.detached);
ab = new ArrayBuffer(8); t = new Uint8Array(ab);
ab.transfer();
out.push(tryit(() => t.reverse()) + tryit(() => t.fill(1)) + tryit(() => t.copyWithin(0, 1)));
var x;
x = mk(); x.t.fill(9, 0, rs(x.rab, 4, 8)); out.push('a ' + show(x.t));
x = mk(); x.t.fill(9, rs(x.rab, 2, 5), 8); out.push('b ' + show(x.t));
x = mk(); x.t.fill(rs(x.rab, 4, 9)); out.push('c ' + show(x.t));
x = mk(); r = x.t.copyWithin(0, 4, rs(x.rab, 6, 8)); out.push('d ' + show(x.t) + (r === x.t));
x = mk(); x.t.copyWithin(0, 6, rs(x.rab, 4, 8)); out.push('e ' + show(x.t));
x = mk(); x.t.copyWithin(rs(x.rab, 6, 2), 0, 4); out.push('f ' + show(x.t));
x = mk(); x.t.copyWithin(4, 0, rs(x.rab, 5, 8)); out.push('g ' + show(x.t));
x = mk(); x.t.fill(7, 0, rs(x.rab, 12, 4)); out.push('h ' + show(x.t));
x = mk(); x.t.copyWithin(0, 4, rs(x.rab, 12, 8)); out.push('i ' + show(x.t));
x = mk(); x.t.copyWithin(4, 0, rs(x.rab, 12, 8)); out.push('s ' + show(x.t));
x = mk(); x.t.copyWithin(rs(x.rab, 12, 6), 0, 8); out.push('s2 ' + show(x.t));
x = mk(); var f = new Uint8Array(x.rab, 4, 4);
out.push('j ' + tryit(() => f.fill(1, rs(x.rab, 6, 0))));
x = mk(); f = new Uint8Array(x.rab, 4, 4);
out.push('j2 ' + tryit(() => f.copyWithin(rs(x.rab, 6, 0), 1, 3)));
x = mk(); var g = new Uint8Array(x.rab, 4);
out.push('k ' + tryit(() => g.fill(1, 0, rs(x.rab, 3, 2))));
x = mk(); g = new Uint8Array(x.rab, 4);
r = g.fill(1, 0, rs(x.rab, 4, 2)); out.push('k2 ' + (r === g) + g.length + show(new Uint8Array(x.rab)));
x = mk(); g = new Uint8Array(x.rab, 4);
r = g.copyWithin(0, 1, rs(x.rab, 4, 3)); out.push('k3 ' + (r === g) + g.length + show(new Uint8Array(x.rab)));
x = mk(); x.t.fill(rs(x.rab, 0, 7)); out.push('l ' + x.t.length);
x = mk(); r = x.t.copyWithin(0, 4, rs(x.rab, 0, 8)); out.push('m ' + (r === x.t) + x.t.length);
x = mk(); x.t.fill(1, 4, rs(x.rab, 4, 8)); out.push('n ' + show(x.t));
x = mk(); x.t.copyWithin(0, 4, rs(x.rab, 4, 8)); out.push('o ' + show(x.t));
x = mk(); x.t.copyWithin(0, 5, rs(x.rab, 4, 8)); out.push('p ' + show(x.t));
x = mk(); var h = new Uint16Array(x.rab, 2); h.copyWithin(1, 0, rs(x.rab, 6, 3)); out.push('q ' + show(new Uint8Array(x.rab)));
x = mk(); var h2 = new Uint16Array(x.rab, 2); h2.fill(0x0101, 0, rs(x.rab, 5, 3)); out.push('r ' + show(new Uint8Array(x.rab)));
out.join('|');
"##;

/// The order of the clauses: `fill` converts its value, then `start`, then `end`; `copyWithin`
/// its target, start and end; a detach is a `TypeError`, a shrink clamps, and the answer is the
/// array itself.
#[test]
fn order_and_resizing() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = say(eval_text(&mut agent, &realm, ORDER));
    println!("ORDER {got}");
    let want = [
        "TypeError:",
        "TypeError:",
        "ok:vse",
        "ok:vse",
        "ok:tse",
        "RangeError:v",
        "RangeError:s",
        "RangeError:t",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "SyntaxError:",
        "2,3,4,4",
        "1,9,9,9",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "TypeError:",
        "c0 truetrue",
        "c0b truetrue",
        "TypeError:TypeError:TypeError:",
        "a 9,9,9,9",
        "b 1,2",
        "c 9,9,9,9",
        "d 5,6,3,4,5,6true",
        "e 1,2,3,4",
        "f 1,2,1,2,3,4",
        "g 1,2,3,4,1",
        "h 7,7,7,7,5,6,7,8,0,0,0,0",
        "i 5,6,7,8,5,6,7,8,0,0,0,0",
        "s 1,2,3,4,1,2,3,4,0,0,0,0",
        "s2 1,2,3,4,5,6,1,2,0,0,0,0",
        "j TypeError:",
        "j2 TypeError:",
        "k TypeError:",
        "k2 true01,2,3,4",
        "k3 true01,2,3,4",
        "l 0",
        "m true0",
        "n 1,2,3,4",
        "o 1,2,3,4",
        "p 1,2,3,4",
        "q 1,2,3,4,3,4",
        "r 1,2,1,1,5",
    ]
    .join("|");
    assert_eq!(got, format!("\"{want}\""));
}

const FAULTS: &str = r##"
var out = [];
function show(t) { return [...t].join(','); }
var TAP = Object.getPrototypeOf(Uint8Array.prototype);
function all(t) { var a = t.fill(t instanceof BigInt64Array ? 1n : 1), b = t.copyWithin(0, 0), c = t.reverse(); return (a === t) + '' + (b === t) + (c === t); }
// a byte offset at the end of the buffer
var b8 = new ArrayBuffer(8);
out.push(all(new Uint8Array(b8, 8, 0)) + all(new Uint16Array(b8, 8)) + all(new Float64Array(b8, 8)) + all(new BigInt64Array(b8, 8, 0)));
// a length-tracking array on a resizable buffer at its least and largest length
var rab = new ArrayBuffer(0, { maxByteLength: 16 });
var tr = new Uint16Array(rab);
out.push(all(tr) + tr.length);
rab.resize(16);
for (var i = 0; i < 8; i++) tr[i] = i + 1;
out.push(show(tr.reverse().copyWithin(1, 0, 7).fill(0, 6)) + tr.length);
rab.resize(1);
out.push(tr.length + show(tr.fill(7)) + all(tr));
rab.resize(0);
out.push(tr.length + all(tr));
// offset 4, tracking: resize to exactly the offset, below it
var rab2 = new ArrayBuffer(8, { maxByteLength: 16 });
var o4 = new Uint8Array(rab2, 4);
rab2.resize(4);
out.push(o4.length + all(o4));
rab2.resize(3);
var e = 'none'; try { o4.fill(1); } catch (er) { e = er.name; }
var e2 = 'none'; try { o4.reverse(); } catch (er) { e2 = er.name; }
var e3 = 'none'; try { o4.copyWithin(0, 1); } catch (er) { e3 = er.name; }
out.push(e + e2 + e3);
rab2.resize(16);
out.push(o4.length + show(o4.fill(5, 3, 20)));
// the largest range clamps
var big = new Float64Array(4);
out.push(show(big.fill(1, -Infinity, Infinity)) + show(big.copyWithin(Infinity, -Infinity, Infinity)) + show(big.copyWithin(-Infinity, Infinity, Infinity)) + show(big.copyWithin(2 ** 53, -(2 ** 53), 2 ** 53)));
out.push(show(new Uint8Array([1, 2, 3, 4, 5, 6]).copyWithin(-Infinity, -Infinity, 2 ** 53)));
out.push(show(new Uint8Array([1, 2, 3, 4, 5, 6]).copyWithin(1, 4, 2 ** 53)));
out.join('|');
"##;

/// An array at the edge of its buffer, a length-tracking array at its least and largest length
/// and indices of 2^53 and infinity end in no engine fault and no panic.
#[test]
fn edges_and_faults() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = say(eval_text(&mut agent, &realm, FAULTS));
    println!("FAULTS {got}");
    assert!(!got.contains("Terminated"), "{got}");
    let want = [
        "truetruetrue".repeat(4).as_str(),
        "truetruetrue0",
        "8,8,7,6,5,4,0,08",
        "0truetruetrue",
        "0truetruetrue",
        "0truetruetrue",
        "TypeErrorTypeErrorTypeError",
        "120,0,0,5,5,5,5,5,5,5,5,5",
        "1,1,1,11,1,1,11,1,1,11,1,1,1",
        "1,2,3,4,5,6",
        "1,5,6,4,5,6",
    ]
    .join("|");
    assert_eq!(got, format!("\"{want}\""));
}

const COLLECT: &str = r##"
var out = [];
var junk = () => { var s = []; for (var i = 0; i < 8; i++) s.push({ i }, 'k' + i, [i]); return s; };
var TAP = Object.getPrototypeOf(Uint8Array.prototype);
var vf = (v) => ({ valueOf() { junk(); return v; } });
var a = Reflect.apply(TAP.fill, new Uint8Array(4), [vf(3), vf(1), vf(3)]);
out.push([...a].join(''));
var bnd = TAP.fill.bind(new BigInt64Array(3));
var r = bnd({ valueOf() { junk(); return 2n ** 70n + 9n; } }, vf(1));
out.push([...r].join(','));
var cw = TAP.copyWithin.bind(new Uint8Array([1, 2, 3, 4, 5, 6]));
out.push([...cw(vf(0), vf(2), vf(5))].join(''));
var rv = TAP.reverse.bind(new Float32Array([1, 2, 3]));
out.push([...rv()].join(','));
out.push([...Reflect.apply(TAP.reverse, new BigUint64Array([1n, 2n, 3n, 4n]), [])].join(','));
// fill value of fresh BigInt from an allocating valueOf, many times
var bt = new BigInt64Array(4);
for (var i = 0; i < 20; i++) bt.fill({ valueOf() { junk(); return BigInt(i) ** 30n; } }, 1);
out.push(String(bt[0] === 0n && bt[1] === BigInt.asIntN(64, 19n ** 30n) && bt[3] === bt[1]));
// this only reachable from the call: a temporary array that the valueOf resizes
var rab = new ArrayBuffer(8, { maxByteLength: 16 });
var res = Reflect.apply(TAP.fill, new Uint8Array(rab), [vf(1), { valueOf() { junk(); rab.resize(4); return 0; } }, { valueOf() { junk(); return 8; } }]);
out.push([...res].join(''));
out.join('|');
"##;

/// What the methods hold across a conversion that allocates, through `Reflect.apply`, a bound
/// function and a temporary array, so that a collection at every safe point can move it: the
/// array, the BigInt of a value and the values read after the call stay as they were.
#[test]
fn the_array_and_the_values_stay_kept_across_conversions_that_allocate() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = say(eval_text(&mut agent, &realm, COLLECT));
    println!("COLLECT {got}");
    let want = [
        "0330", "0,9,9", "345456", "3,2,1", "4,3,2,1", "true", "1111",
    ]
    .join("|");
    assert_eq!(got, format!("\"{want}\""));
}

const SHAPE: &str = r##"
var out = [];
var TAP = Object.getPrototypeOf(Uint8Array.prototype);
[['copyWithin', 2], ['fill', 1], ['reverse', 0]].forEach(function (p) {
  var d = Object.getOwnPropertyDescriptor(TAP, p[0]), f = d.value;
  var c = 'none'; try { new f(); } catch (e) { c = e.name; }
  var c2 = 'none'; try { Reflect.construct(String, [], f); } catch (e) { c2 = e.name; }
  out.push([typeof f, f.length, f.name, d.writable, d.enumerable, d.configurable, f.hasOwnProperty('prototype'), Object.getPrototypeOf(f) === Function.prototype, c, c2, Object.getOwnPropertyNames(f).join('/'), Object.prototype.toString.call(f)].join(','));
  var own = Object.getOwnPropertyDescriptor(Uint8Array.prototype, p[0]);
  out.push(String(own));
});
var keys = Reflect.ownKeys(TAP).map(String);
out.push(keys.join(' '));
var i = keys.indexOf('copyWithin');
out.push(keys[i - 1] + keys[i + 1] + keys[i + 2] + keys[i + 3]);
out.join('|');
"##;

/// The three are builtin functions of the lengths 2, 1 and 0 that are not constructors, writable,
/// not enumerable and configurable, in the own keys of `%TypedArray.prototype%` after `values`.
#[test]
fn shape() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let got = say(eval_text(&mut agent, &realm, SHAPE));
    println!("SHAPE {got}");
    let fnshape = |len: u8, name: &str| {
        format!(
            "function,{len},{name},true,false,true,false,true,TypeError,TypeError,length/name,[object Function]|undefined"
        )
    };
    assert!(got.contains(&fnshape(2, "copyWithin")), "{got}");
    assert!(got.contains(&fnshape(1, "fill")), "{got}");
    assert!(got.contains(&fnshape(0, "reverse")), "{got}");
}

/// The steps of the call as formulas, for lengths 0, 1, 2, 3, 64 and 65.
#[test]
fn step_formulas() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let setup = "var lens = [0, 1, 2, 3, 64, 65], u8 = [], u32 = [], b64 = []; \
        for (var i = 0; i < 6; i++) { u8.push(new Uint8Array(lens[i])); u32.push(new Uint32Array(lens[i])); b64.push(new BigInt64Array(lens[i])); } 'x'";
    assert_eq!(eval_text(&mut agent, &realm, setup), text("x"));
    let lens = [0_u64, 1, 2, 3, 64, 65];
    // reverse(), copyWithin(0,0), copyWithin(1,0), copyWithin(0,1) and copyWithin(2,1,3); the
    // loop after this one does fill(1).
    for (arr, size) in [("u8", 1_u64), ("u32", 4), ("b64", 8)] {
        for (call, formula) in [
            (
                "reverse()",
                (|n: u64, _s: u64| n / 2) as fn(u64, u64) -> u64,
            ),
            ("copyWithin(0, 0)", |n, s| (n * s).div_ceil(64)),
            ("copyWithin(1, 0)", |n, s| {
                (n.saturating_sub(1) * s).div_ceil(64)
            }),
            ("copyWithin(0, 1)", |n, s| {
                (n.saturating_sub(1) * s).div_ceil(64)
            }),
            ("copyWithin(2, 1, 3)", |n, s| {
                (n.saturating_sub(2).min(2) * s).div_ceil(64)
            }),
        ] {
            let mut base = 0;
            for (i, &n) in lens.iter().enumerate() {
                let script = format!("{arr}[{i}].{call}; 'x'");
                assert!(matches!(
                    eval_text(&mut agent, &realm, &script),
                    Outcome::Normal(_)
                ));
                let steps = agent.last_entry_steps().unwrap();
                if i == 0 {
                    base = steps;
                }
                assert_eq!(steps - base, formula(n, size), "{arr} {call} n={n}");
            }
        }
    }
    for arr in ["u8", "u32", "b64"] {
        let mut base = 0;
        for (i, &n) in lens.iter().enumerate() {
            let one = if arr == "b64" { "1n" } else { "1" };
            let script = format!("{arr}[{i}].fill({one}); 'x'");
            assert!(matches!(
                eval_text(&mut agent, &realm, &script),
                Outcome::Normal(_)
            ));
            let steps = agent.last_entry_steps().unwrap();
            if i == 0 {
                base = steps;
            }
            assert_eq!(steps - base, n, "{arr} fill n={n}");
        }
    }
}

/// The text of the outcome of `s` in `realm`.
fn run_ok(agent: &mut Agent<TestHost>, realm: &Realm, s: &str) -> String {
    say(eval_text(agent, realm, s))
}

/// Each of the three ends in the step budget on a long array and the agent stays usable; the
/// buffer after a `fill` or a `reverse` that the budget ended is a prefix of the work (in the
/// collect mode a sample of it: the first and last element).
#[test]
fn budget_prefix_and_usable() {
    let collecting = cfg!(feature = "collect-every-safe-point");
    let (budget, nf, nr, chunk): (u64, usize, usize, usize) = if collecting {
        (1 << 10, 1500, 2200, 6)
    } else {
        (1 << 10, 1200, 2200, 6)
    };
    let mut lim = limits();
    lim.steps_per_entry = budget;
    let mut agent = agent_with(lim).unwrap();
    let realm = new_realm(&mut agent);
    // fill
    let s = format!("var a = new Uint8Array({nf}); var phase = 0, bad = 0, k = -1; 'x'");
    assert_eq!(run_ok(&mut agent, &realm, &s), "\"x\"");
    assert_eq!(
        eval_text(&mut agent, &realm, "a.fill(1)"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(run_ok(&mut agent, &realm, "1 + 1"), "2");
    if collecting {
        assert_eq!(
            run_ok(&mut agent, &realm, "a[0] + ',' + a[a.length - 1]"),
            "\"1,0\""
        );
    } else {
        for c in 0..(nf / chunk + 1) {
            let s = format!(
                "for (var i = {c} * {chunk}; i < {c} * {chunk} + {chunk} && i < {nf}; i++) {{ var v = a[i]; if (phase === 0) {{ if (v === 0) {{ phase = 1; k = i; }} else if (v !== 1) bad++; }} else if (v !== 0) bad++; }} 'x'"
            );
            assert_eq!(run_ok(&mut agent, &realm, &s), "\"x\"");
        }
        let got = run_ok(&mut agent, &realm, "bad + ',' + phase + ',' + k");
        println!("FILLPREFIX {got}");
        let parts: Vec<i64> = got
            .trim_matches('"')
            .split(',')
            .map(|p| p.parse().unwrap())
            .collect();
        assert_eq!(parts[0], 0, "{got}");
        assert_eq!(parts[1], 1, "{got}");
        assert!(
            parts[2] > (budget / 2) as i64 && parts[2] <= budget as i64,
            "{got}"
        );
    }
    // reverse
    let s = format!("var N = {nr}, w = new Uint16Array(N); 'x'");
    assert_eq!(run_ok(&mut agent, &realm, &s), "\"x\"");
    let init = if collecting { 0 } else { nr / chunk + 1 };
    for c in 0..init {
        let s = format!(
            "for (var i = {c} * {chunk}; i < {c} * {chunk} + {chunk} && i < {nr}; i++) w[i] = i; 'x'"
        );
        assert_eq!(run_ok(&mut agent, &realm, &s), "\"x\"");
    }
    if collecting {
        assert_eq!(
            run_ok(&mut agent, &realm, "w[0] = 1; w[N - 1] = 2; 'x'"),
            "\"x\""
        );
    }
    assert_eq!(
        eval_text(&mut agent, &realm, "w.reverse()"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        run_ok(&mut agent, &realm, "var ph = 0, bd = 0, kk = -1; 1 + 1"),
        "2"
    );
    if collecting {
        assert_eq!(
            run_ok(&mut agent, &realm, "w[0] + ',' + w[N - 1] + ',' + w[N / 2]"),
            "\"2,1,0\""
        );
    } else {
        let half = nr / 2;
        for c in 0..(half / chunk + 1) {
            let s = format!(
                "for (var i = {c} * {chunk}; i < {c} * {chunk} + {chunk} && i < {half}; i++) {{ var x = w[i], y = w[N - 1 - i]; var sw = x === N - 1 - i && y === i, un = x === i && y === N - 1 - i; if (!sw && !un) bd++; else if (ph === 0) {{ if (un) {{ ph = 1; kk = i; }} }} else if (sw) bd++; }} 'x'"
            );
            assert_eq!(run_ok(&mut agent, &realm, &s), "\"x\"");
        }
        let got = run_ok(&mut agent, &realm, "bd + ',' + ph + ',' + kk");
        println!("REVPREFIX {got}");
        let parts: Vec<i64> = got
            .trim_matches('"')
            .split(',')
            .map(|p| p.parse().unwrap())
            .collect();
        assert_eq!(parts[0], 0, "{got}");
        assert_eq!(parts[1], 1, "{got}");
        assert!(
            parts[2] > (budget / 2) as i64 && parts[2] <= budget as i64,
            "{got}"
        );
    }
    assert_eq!(run_ok(&mut agent, &realm, "w.length"), nr.to_string());
    // copyWithin
    let mut lim = limits();
    lim.steps_per_entry = 65536 + 4000;
    let mut agent = agent_with(lim).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        run_ok(&mut agent, &realm, "var c = new Uint8Array(2 ** 22); 'x'"),
        "\"x\""
    );
    assert_eq!(
        run_ok(&mut agent, &realm, "c.copyWithin(1, 0); 'x'"),
        "\"x\""
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "c.copyWithin(1, 0); c.copyWithin(0, 1); 'x'"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(run_ok(&mut agent, &realm, "1 + 1"), "2");
}

/// `fill(1n)`, `copyWithin(1, 0)` and `reverse()` on a BigInt64Array and a BigUint64Array of
/// 65,536 elements under a memory budget of 4 MiB above the arrays: each answers, and the heap
/// does not rise by a BigInt an element.
#[test]
fn bigint_arrays_do_not_allocate_a_bigint_an_element() {
    const SETUP: &str = "var big = new BigInt64Array(65536), ubig = new BigUint64Array(65536); 'x'";
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(run_ok(&mut agent, &realm, SETUP), "\"x\"");
    let base = agent.heap_bytes().unwrap();
    let before_one = agent.heap_bytes().unwrap();
    assert_eq!(
        run_ok(&mut agent, &realm, "var one = [2n ** 70n + 12345n]; 'x'"),
        "\"x\""
    );
    let per_bigint = agent.heap_bytes().unwrap() - before_one;
    println!("MEMORY base {base} one-bigint-and-array {per_bigint}");
    let mut lim = limits();
    lim.memory_bytes = base + 4 * 1024 * 1024;
    let mut agent = agent_with(lim).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(run_ok(&mut agent, &realm, SETUP), "\"x\"");
    for name in ["big", "ubig"] {
        for call in [
            "fill(1n)",
            "copyWithin(1, 0)",
            "reverse()",
            "fill(2n ** 63n + 7n)",
            "reverse()",
            "copyWithin(0, 1)",
        ] {
            let before = agent.heap_bytes().unwrap();
            let outcome = eval_text(&mut agent, &realm, &format!("{name}.{call}; 'x'"));
            let after = agent.heap_bytes().unwrap();
            println!("MEMORY {name}.{call} {before} -> {after} {outcome:?}");
            assert_eq!(
                outcome,
                Outcome::Normal("\"x\"".to_string()),
                "{name}.{call}"
            );
            assert_eq!(agent.state(), AgentState::Alive);
            assert!(
                after.saturating_sub(before) < 64 * 1024,
                "{name}.{call}: heap rose by {} (one BigInt an element would be at least {})",
                after.saturating_sub(before),
                65536 * 16
            );
        }
    }
}

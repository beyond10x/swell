//! BigInt values (ECMA-262 6.1.6.2, `#sec-ecmascript-language-types-bigint-type`;
//! `docs/design/engine.md`, decisions 3, 4 and 6): BigInt literals (`#sec-numericvalue`), made
//! at compile time and stored as a record of the heap at each evaluation; `typeof` and
//! ToBoolean (`#sec-toboolean`); IsStrictlyEqual, SameValue and SameValueZero
//! (`#sec-numeric-types-bigint-equal`), with BigInt keys of `Map` and `Set`; ToString
//! (`#sec-numeric-types-bigint-tostring`) and ToPropertyKey; unary `-`
//! (`#sec-numeric-types-bigint-unaryMinus`) under the host's `bigint_bits`; ToNumber's
//! TypeError; and the memory budget and the collector over BigInt records. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits};
use support::script::{Outcome, eval_text, run, run_both};
use swell::{Limits, Termination};

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

fn throw(name: &str) -> Outcome {
    Outcome::Throw(name.to_string())
}

/// `source` as written and in strict mode both answer `expected`.
fn both(source: &str, expected: Outcome) {
    let (sloppy, strict) = run_both(source);
    assert_eq!(sloppy, expected, "{source}");
    assert_eq!(strict, expected, "strict: {source}");
}

/// The value of a literal of every form (`#sec-numericvalue`: `DecimalBigIntegerLiteral` and
/// `NonDecimalIntegerLiteral` with `BigIntLiteralSuffix`), read back through ToString.
#[test]
fn literals_of_every_form_have_their_value() {
    for (source, expected) in [
        ("String(1_000n)", "\"1000\""),
        ("String(0x1Fn)", "\"31\""),
        ("String(0X1fn)", "\"31\""),
        ("String(0o17n)", "\"15\""),
        ("String(0b101n)", "\"5\""),
        ("String(0b1_0_1n)", "\"5\""),
        (
            "String(1234567890123456789012345678901234567890n)",
            "\"1234567890123456789012345678901234567890\"",
        ),
        (
            "String(0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFn)",
            "\"340282366920938463463374607431768211455\"",
        ),
        ("String(18446744073709551616n)", "\"18446744073709551616\""),
    ] {
        both(source, normal(expected));
    }
}

/// `typeof` answers "bigint" (`#sec-typeof-operator`, Table 41), and ToBoolean
/// (`#sec-toboolean`) is false for 0n alone, through `!`, a condition and `||`.
#[test]
fn typeof_and_to_boolean() {
    for (source, expected) in [
        ("typeof 1n", "\"bigint\""),
        ("typeof 0n", "\"bigint\""),
        ("!0n", "true"),
        ("!1n", "false"),
        ("!!123456789012345678901234567890n", "true"),
        ("0n ? 1 : 2", "2"),
        ("18446744073709551616n ? 1 : 2", "1"),
        ("0n || \"x\"", "\"x\""),
        ("var n = 0; if (0x0n) n = 1; else n = 2; n", "2"),
        ("Boolean(0n) === false && Boolean(-1n) === true", "true"),
    ] {
        both(source, normal(expected));
    }
}

/// IsStrictlyEqual, SameValue and SameValueZero compare two BigInts by their values
/// (`#sec-numeric-types-bigint-equal`): two literals of one value evaluated apart are `===`,
/// `Object.is` and found by `includes` and `indexOf`; a BigInt is never strictly equal to a
/// Number, and 0n is not -0.
#[test]
fn strict_equality_same_value_and_same_value_zero_compare_values() {
    for (source, expected) in [
        ("1n === 1n", "true"),
        ("var a = 1n; function f() { return 1n; } a === f()", "true"),
        (
            "18446744073709551616n === 18446744073709551616n && 18446744073709551616n !== 18446744073709551617n",
            "true",
        ),
        ("1n !== 2n && 1n !== -1n", "true"),
        ("Object.is(1n, 1n) && !Object.is(1n, 2n)", "true"),
        ("Object.is(-5n, -5n) && !Object.is(5n, -5n)", "true"),
        ("[1n].includes(1n) && ![1n].includes(1)", "true"),
        ("[0n, 2n].indexOf(2n)", "1"),
        ("1n !== 1 && 1 !== 1n", "true"),
        ("0n !== -0 && !Object.is(0n, 0)", "true"),
        ("0n === 0n && 0x0n === 0b0n", "true"),
        (
            "switch (3n) { case 3: \"number\"; break; case 3n: \"bigint\"; }",
            "\"bigint\"",
        ),
    ] {
        both(source, normal(expected));
    }
}

/// `Map` and `Set` key a BigInt by its value (SameValueZero, `#sec-samevaluezero`): two BigInts
/// of one value are one key, a BigInt and a Number of the same mathematical value two. A key
/// whose BigInts the script no longer holds stays found after a collection: the table's trace
/// keeps the key's BigInt.
#[test]
fn map_and_set_key_bigints_by_value() {
    for (source, expected) in [
        (
            "new Map([[18446744073709551616n, 1]]).get(18446744073709551616n)",
            "1",
        ),
        (
            "var m = new Map(); m.set(1n, \"a\"); m.set(1, \"b\"); m.set(1n, \"c\"); m.size + m.get(1n) + m.get(1)",
            "\"2cb\"",
        ),
        (
            "var s = new Set(); s.add(123456789012345678901234567890n); s.add(123456789012345678901234567890n); s.size",
            "1",
        ),
        (
            "var s = new Set([5n, -5n, 0n]); [s.has(5n), s.has(-5n), s.has(5), s.delete(-5n), s.has(-5n), s.size].join()",
            "\"true,true,false,true,false,2\"",
        ),
        ("new Map().get(7n)", "undefined"),
    ] {
        both(source, normal(expected));
    }
    let mut agent = agent_with(limits()).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var kept = new Set(); kept.add(-123456789012345678901234567890n); \
             var map = new Map([[18446744073709551616n, \"v\"]]); kept.size"
        ),
        normal("1")
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "[kept.has(-123456789012345678901234567890n), map.get(18446744073709551616n)].join()"
        ),
        normal("\"true,v\"")
    );
}

/// ToString of a BigInt is its decimal text (`#sec-numeric-types-bigint-tostring`), through a
/// template, `String` and ToPropertyKey: the name of a property named by a BigInt literal is
/// that text (`#sec-static-semantics-propname`), for an object literal and a class method, and
/// `o[1n]` is `o["1"]`. A text longer than `string_length` is the RangeError of that limit.
#[test]
fn to_string_and_property_keys() {
    for (source, expected) in [
        ("`${1n}`", "\"1\""),
        (
            "`<${-18446744073709551616n}>`",
            "\"<-18446744073709551616>\"",
        ),
        ("({ 0x10n: 1 })[\"16\"]", "1"),
        (
            "Object.keys({ 0b11n: 0, 18446744073709551616n: 0 }).join()",
            "\"3,18446744073709551616\"",
        ),
        ("var o = {}; o[1n] = \"x\"; o[\"1\"]", "\"x\""),
        ("var o = { \"2\": \"y\" }; o[2n]", "\"y\""),
        ("class C { 1n() { return 2; } } new C()[\"1\"]()", "2"),
        ("var { 0x7n: seven } = { 7: \"s\" }; seven", "\"s\""),
    ] {
        both(source, normal(expected));
    }
    let literal = "1234567890123456789012345678901234567890";
    let mut short = limits();
    short.string_length = 39;
    assert_eq!(
        run(
            short,
            &format!(
                "try {{ String({literal}n); }} catch (e) {{ e.name + (e.message.indexOf(\"string_length\") >= 0); }}"
            )
        ),
        normal("\"RangeErrortrue\"")
    );
    short.string_length = 40;
    assert_eq!(
        run(short, &format!("String({literal}n).length")),
        normal("40")
    );
}

/// BigInt::unaryMinus (`#sec-numeric-types-bigint-unaryMinus`): -0n is 0n, the one zero, and
/// a negation of a negation is the value.
#[test]
fn unary_minus_of_a_bigint() {
    for (source, expected) in [
        ("-0n === 0n", "true"),
        ("Object.is(-0n, 0n)", "true"),
        ("String(-0n)", "\"0\""),
        ("String(-5n)", "\"-5\""),
        ("String(-(-5n))", "\"5\""),
        (
            "String(-18446744073709551616n)",
            "\"-18446744073709551616\"",
        ),
        ("var x = 7n; -x === -7n && -(-x) === x", "true"),
        ("typeof -1n", "\"bigint\""),
    ] {
        both(source, normal(expected));
    }
}

/// ToNumber of a BigInt throws a TypeError (`#sec-tonumber`, step 2): unary `+` and every
/// operation that converts to a Number.
#[test]
fn unary_plus_and_to_number_throw_a_type_error() {
    for source in [
        "+1n",
        "+0n",
        "Math.abs(1n)",
        "isNaN(2n)",
        "[3n].fill(0, 1n)",
    ] {
        both(source, throw("TypeError"));
    }
}

/// The hexadecimal digits of the literal of [`a_literal_is_charged_to_the_memory_budget`]:
/// 100,000 of them, 400,000 bits, 6,250 limbs of 8 bytes.
const LITERAL_DIGITS: usize = 100_000;

/// A literal's record is charged to the memory budget (decision 4, "Memory budget": "`BigInt`
/// limbs"): a script whose function makes a literal of 100,000 hexadecimal digits and keeps it
/// reads at least the literal's 50,000 bytes more in `heap_bytes()` after one call than before;
/// with `memory_bytes` 1 MiB above the reading before the calls, 100 calls (5,000,000 bytes of
/// records) end in `Terminated(MemoryBudget)`.
#[test]
fn a_literal_is_charged_to_the_memory_budget() {
    let digits: String = "f".repeat(LITERAL_DIGITS);
    let source =
        format!("var keep = []; function make() {{ keep.push(0x{digits}n); return 1; }} 1");
    let mut agent = agent_with(limits()).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, &source), normal("1"));
    let before = agent.heap_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, "make()"), normal("1"));
    let after = agent.heap_bytes().unwrap();
    println!("heap_bytes before {before}, after one literal {after}");
    let limbs = u64::try_from(LITERAL_DIGITS / 16).unwrap();
    assert!(
        after >= before + 8 * limbs,
        "{after} read after the literal, {before} before"
    );

    let mut tight = limits();
    let budget = before + (1 << 20);
    tight.memory_bytes = budget;
    let mut agent = agent_with(tight).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, &source), normal("1"));
    let reading = agent.heap_bytes().unwrap();
    println!("heap_bytes {reading} of a budget of {budget}");
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "for (var i = 0; i < 100; i++) make(); keep.length"
        ),
        Outcome::Terminated(Termination::MemoryBudget)
    );
}

/// The negations of the loop of [`bigints_made_in_a_loop_are_collected`]: fewer with a
/// collection at every safe point, which makes each iteration cost a collection; 40 records
/// left unswept would still read four times the 10 kept.
const NEGATIONS: u32 = if cfg!(feature = "collect-every-safe-point") {
    40
} else {
    10_000
};

/// A BigInt record no value holds is freed by the collector and its bytes credited: after
/// `NEGATIONS` negations, each a new record of 2 limbs, and one `collect()`, `live_bytes()`
/// reads at most the bytes of 10 such records (measured by 10 kept in an array) more than
/// before the loop.
#[test]
fn bigints_made_in_a_loop_are_collected() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var x = 123456789012345678901234567890n, keep = []; 1"
        ),
        normal("1")
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    let empty = agent.live_bytes().unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "for (var i = 0; i < 10; i++) keep.push(-x); keep.length"
        ),
        normal("10")
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    let before = agent.live_bytes().unwrap();
    let ten = before - empty;
    assert!(ten >= 10 * 16, "10 records of 2 limbs read {ten} bytes");
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "for (var i = 0; i < {NEGATIONS}; i++) x = -x; x === 123456789012345678901234567890n"
            )
        ),
        normal("true")
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    let after = agent.live_bytes().unwrap();
    println!(
        "live_bytes {empty} before the 10 kept, {before} with them, {after} after {NEGATIONS} negations"
    );
    assert!(
        after <= before + ten,
        "{after} after the loop, {before} before, {ten} for 10 records"
    );
}

/// `bigint_bits` (`docs/design/host-interface.md`, decision 3) bounds every BigInt computed at
/// run time: with 0, `-1n` throws a RangeError whose message names `bigint_bits`, while `-0n`
/// (0 bits) answers 0n and a literal, which is not computed, is made; with 64, the negation of
/// a value of 64 bits is made and one of 65 bits throws.
#[test]
fn negation_reaches_bigint_bits() {
    let at = |bits: u64, source: &str| -> Outcome {
        let limits = Limits {
            bigint_bits: bits,
            ..limits()
        };
        run(limits, source)
    };
    assert_eq!(
        at(
            0,
            "try { -1n; } catch (e) { e instanceof RangeError && e.message.indexOf(\"bigint_bits\") >= 0; }"
        ),
        normal("true")
    );
    assert_eq!(at(0, "-0n === 0n && String(-0n)"), normal("\"0\""));
    assert_eq!(
        at(0, "String(18446744073709551616n)"),
        normal("\"18446744073709551616\"")
    );
    assert_eq!(
        at(64, "String(-18446744073709551615n)"),
        normal("\"-18446744073709551615\"")
    );
    assert_eq!(at(64, "-18446744073709551616n"), throw("RangeError"));
}

/// A literal is not limited by `bigint_bits`, in eval code too: it is bounded by its source
/// text, which the memory budget and `string_length` bound, and its conversion is paid in
/// steps. With `bigint_bits` 64, `eval` of a literal of 65 bits answers its value, and its
/// negation, computed at run time, throws the RangeError.
#[test]
fn a_literal_in_eval_code_is_not_limited_by_bigint_bits() {
    let limits = Limits {
        bigint_bits: 64,
        ..limits()
    };
    assert_eq!(
        run(
            limits,
            "var r = [String(eval(\"18446744073709551616n\"))]; \
             try { -eval(\"18446744073709551616n\"); } catch (e) { r.push(e.name); } r.join()"
        ),
        normal("\"18446744073709551616,RangeError\"")
    );
}

// ---------------------------------------------------------------------------------------------
// Keys, holders, step and memory charges, literal forms and every place a BigInt reaches.

/// A new agent of `limits` and its realm.
fn agent_and_realm(limits: Limits) -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    (agent, realm)
}

/// A `collect()` that answers normally.
fn collected(agent: &mut swell::Agent<support::host::TestHost>) {
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
}

/// A hexadecimal literal of `limbs` limbs whose top digit is `top` (1 to f).
fn hex_literal(limbs: usize, top: char) -> String {
    format!("0x{top}{}n", "f".repeat(limbs * 16 - 1))
}

/// The table of key BigInts drops the entry of a dead key and credits its
/// copy of the limbs. Eight keys of 500 limbs (32,000 bytes of copies) entered into a `Map`
/// and dropped with it: after a warm-up round of eight other values and `collect()`,
/// `heap_bytes()` after the measured round and `collect()` is less than half the copies above
/// the reading before it.
#[test]
fn the_key_table_sweep_credits_the_limb_copies() {
    let tops = [
        '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f', '7',
    ];
    let mut cases = String::new();
    for (i, top) in tops.iter().enumerate() {
        let limbs = if i == 15 { 499 } else { 500 };
        cases.push_str(&format!("case {i}: return {};\n", hex_literal(limbs, *top)));
    }
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "function mk(i) {{ switch (i) {{ {cases} }} }} var m = null, i = 0, w = new Set([0n]); w = null; 1"
            )
        ),
        normal("1")
    );
    let round = |from: u32| {
        format!(
            "m = new Map(); for (i = {from}; i < {from} + 8; i++) m.set(mk(i), i); var n = m.size; m = null; n"
        )
    };
    assert_eq!(eval_text(&mut agent, &realm, &round(0)), normal("8"));
    collected(&mut agent);
    let before = agent.heap_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, &round(8)), normal("8"));
    collected(&mut agent);
    let after = agent.heap_bytes().unwrap();
    println!("heap_bytes {before} before the measured round, {after} after it");
    assert!(
        after < before + 16_000,
        "{after} after, {before} before: the copies of dead keys stay charged"
    );
}

/// 10,000 distinct keys (500 with a collection at every safe point) added to
/// a `Set` and dropped, twice: the second round reuses the table's room, it does not double
/// it again (`heap_bytes()` after the second round and `collect()` equals the reading after
/// the first, within 1 KiB).
#[test]
fn a_second_round_of_keys_reuses_the_key_table_room() {
    let count: u32 = if cfg!(feature = "collect-every-safe-point") {
        200
    } else {
        10_000
    };
    let mut list = String::new();
    for i in 0..count {
        list.push_str(&format!("{}n,", u64::from(i) * 1_000_003 + 1));
    }
    let source = format!("var s = new Set([{list}]); var n = s.size; s = null; n");
    let (mut agent, realm) = agent_and_realm(limits());
    collected(&mut agent);
    let start = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        normal(&count.to_string())
    );
    collected(&mut agent);
    let first = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        normal(&count.to_string())
    );
    collected(&mut agent);
    let second = agent.heap_bytes().unwrap();
    println!(
        "heap_bytes {start} at the start, {first} after round 1 (+{}), {second} after round 2",
        first - start
    );
    assert!(
        second <= first + 1024,
        "round 2 charged {} more bytes",
        second - first
    );
}

/// Keys whose BigInt dies while another BigInt of the value lives; a `Map`
/// cleared, deleted from, collected and read with a new BigInt; one value in two `Map`s and as
/// a `WeakMap`'s value; `1n`, `1` and `"1"` are three keys; `0n` and `-0n` one.
#[test]
fn key_bigints_across_collections() {
    let (mut agent, realm) = agent_and_realm(limits());
    let setup = format!(
        "function mk(i) {{ switch (i) {{ case 0: return {}; case 1: return {}; case 2: return {}; case 3: return {}; }} }} 1",
        hex_literal(3, '1'),
        hex_literal(3, '2'),
        hex_literal(3, '3'),
        hex_literal(3, '4')
    );
    assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var m = new Map(); m.set(mk(0), 'a'); var other = mk(0); m.delete(mk(0)); \
             var c = new Map([[mk(1), 'x']]); c.clear(); \
             var m1 = new Map([[mk(2), 1]]), m2 = new Map([[mk(2), 2]]); \
             var wk = {}, wm = new WeakMap([[wk, mk(2)]]); m1.delete(mk(2)); \
             var s = new Set([mk(0), mk(1), mk(3)]); var it = s.values(); \
             var first = it.next().value === mk(0); s.delete(mk(1)); s.add(5n); 1"
        ),
        normal("1")
    );
    collected(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "m.set(other, 'b'); var r = [m.get(mk(0)), m.size, c.has(mk(1)), c.size]; \
             c.set(mk(1), 'y'); r.push(c.get(mk(1)), m2.get(mk(2)), m1.has(mk(2)), wm.get(wk) === mk(2)); \
             var rest = []; for (var q = it.next(); !q.done; q = it.next()) rest.push(q.value === mk(3) ? 3 : q.value === 5n ? 5 : 9); \
             r.push(first, rest.join(':'), s.has(mk(1)), s.size); r.join()"
        ),
        normal("\"b,1,false,0,y,2,false,true,true,3:5,false,3\"")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "m2 = null; m1 = null; 1"),
        normal("1")
    );
    collected(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var m3 = new Map([[wm.get(wk), 'w']]); [m3.get(mk(2)), m3.size, m.size].join()"
        ),
        normal("\"w,1,1\"")
    );
    for (source, expected) in [
        (
            "var k = new Map([[1n, 'b'], [1, 'n'], ['1', 's']]); [k.size, k.get(1n), k.get(1), k.get('1')].join()",
            "\"3,b,n,s\"",
        ),
        (
            "var z = new Map([[0n, 'z']]); z.set(-0n, 'm'); [z.size, z.get(0n), new Set([0n]).has(-0n), [0n].includes(-0n), [-0n].indexOf(0n)].join()",
            "\"1,m,true,true,0\"",
        ),
        (
            "var e = new Set([-1n, 1n, -18446744073709551616n, 18446744073709551616n]); [e.size, e.has(-(-1n)), e.has(-18446744073709551616n), e.has(18446744073709551615n)].join()",
            "\"4,true,true,false\"",
        ),
    ] {
        both(source, normal(expected));
    }
}

/// A BigInt held only by a `Map` key, a `Set` entry, a `WeakMap` value, a
/// closure, a generator's saved registers, a promise's result and a queued promise reaction
/// survives `collect()`, reads back equal, and is freed when its holder goes: `live_bytes()`
/// returns to within one record of the reading before.
#[test]
fn a_bigint_held_by_each_holder_survives_and_is_freed() {
    let (mut agent, realm) = agent_and_realm(limits());
    let mut cases = String::new();
    for (i, top) in ['1', '2', '3', '4', '5', '6', '7'].iter().enumerate() {
        cases.push_str(&format!("case {i}: return {};\n", hex_literal(1_000, *top)));
    }
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("function mk(i) {{ switch (i) {{ {cases} }} }} var h = null, out = null; 1")
        ),
        normal("1")
    );
    collected(&mut agent);
    let empty = agent.live_bytes().unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "h = {}; h.map = new Map([[mk(0), 1]]); h.set = new Set([mk(1)]); \
             h.wk = {}; h.weak = new WeakMap([[h.wk, mk(2)]]); \
             h.closure = (function () { var x = mk(3); return function () { return x; }; })(); \
             h.gen = (function* () { var x = mk(4); yield 1; yield x; })(); h.gen.next(); \
             h.promise = Promise.resolve(mk(5)); \
             h.pending = new Promise(function (r) { h.resolve = r; }); \
             h.pending.then(function (v) { out = v === mk(6); }); h.resolve(mk(6)); 1"
        ),
        normal("1")
    );
    collected(&mut agent);
    let held = agent.live_bytes().unwrap();
    println!("live_bytes {empty} empty, {held} held");
    assert!(held >= empty + 7 * 8_000, "{held} held, {empty} empty");
    let _ = agent.perform_microtask_checkpoint().unwrap();
    collected(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "h.promise.then(function (v) { h.p = v === mk(5); }); 1"
        ),
        normal("1")
    );
    let _ = agent.perform_microtask_checkpoint().unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "[h.map.keys().next().value === mk(0), h.set.has(mk(1)), h.weak.get(h.wk) === mk(2), \
              h.closure() === mk(3), h.gen.next().value === mk(4), h.p, out].join()"
        ),
        normal("\"true,true,true,true,true,true,true\"")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "h = null; out = null; 1"),
        normal("1")
    );
    collected(&mut agent);
    let after = agent.live_bytes().unwrap();
    println!("live_bytes {after} after the holders went");
    assert!(after <= empty + 8_000, "{after} after, {empty} empty");
}

/// A step budget the operation alone must pass. The copy at
/// `Instruction::BigInt` of a literal of 10,000 limbs, ten times, is 99,990 steps: over a
/// budget of 50,000 the run ends in `StepBudget`; a literal of one limb passes.
#[test]
fn the_copy_of_a_long_literal_is_charged_a_step_per_limb() {
    let mut tight = limits();
    tight.steps_per_entry = 50_000;
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "function big() {{ return {}; }} function small() {{ return 7n; }} var i = 0; 1",
                hex_literal(10_000, '1')
            )
        ),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "for (i = 0; i < 10; i++) small(); 1"),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "for (i = 0; i < 10; i++) big(); 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// Two records of one value of 10,000 limbs compared ten times by `===` are
/// 99,990 steps: over 50,000 the run ends in `StepBudget`; one record compared with itself
/// costs none.
#[test]
fn strict_equality_of_long_bigints_is_charged_a_step_per_limb() {
    let mut tight = limits();
    tight.steps_per_entry = 50_000;
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "function big() {{ return {}; }} var i = 0; 1",
                hex_literal(10_000, '1')
            )
        ),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "var a = big(); 1"),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "var b = big(); 1"),
        normal("1")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var t = true; for (i = 0; i < 10; i++) t = t && a === a; t"
        ),
        normal("true")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var t = true; for (i = 0; i < 10; i++) t = t && a === b; t"
        ),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// A key of 10,000 limbs is hashed after a step per limb, at a lookup and at
/// an insertion: ten of either over a budget of 50,000 end in `StepBudget`.
#[test]
fn a_long_key_is_charged_a_step_per_limb() {
    let mut tight = limits();
    tight.steps_per_entry = 50_000;
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "function big() {{ return {}; }} var i = 0, s = new Set(); 1",
                hex_literal(10_000, '1')
            )
        ),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "var a = big(); 1"),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "for (i = 0; i < 10; i++) s.has(a); 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "for (i = 0; i < 10; i++) s.add(a); 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// `String(a)` of a value of 1,000 limbs charges `to_radix_cost` and a step
/// per code unit of its text: with a budget of the conversion's steps and half the text's
/// units the run ends in `StepBudget`.
#[test]
fn to_string_charges_a_step_per_code_unit() {
    let limbs = vec![u64::MAX; 1_000];
    let value = swell_num::bigint::BigInt::from_limbs(&limbs, false).unwrap();
    let units = value
        .to_radix(10, &mut swell_num::bigint::Counter::new())
        .unwrap()
        .len() as u64;
    let ops = swell_num::bigint::to_radix_cost(1_000, 10).limb_ops;
    let mut tight = limits();
    tight.steps_per_entry = ops + units / 2;
    println!("to_radix steps {ops}, units {units}");
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var a = {}; 1", hex_literal(1_000, 'f'))
        ),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "String(a).length"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// The negation of a value of 5,000 limbs holds a temporary of its result
/// (40,000 bytes) while the record is charged: with a budget of the reading before, the
/// record's charge and half the temporary, the run ends in `MemoryBudget`.
#[test]
fn the_temporary_of_a_negation_is_charged() {
    // The setup's parse and compile peak above its reading; a filler String made after it
    // takes the room the budget leaves, so the budget is above that peak.
    let setup = format!(
        "function big() {{ return {}; }} var a = big(), b = null, fill = null; 1",
        hex_literal(5_000, '1')
    );
    let filler = "fill = []; for (var j = 0; j < 20; j++) fill.push('x'.repeat(50000)); 1";
    let mut roomy = limits();
    roomy.steps_per_entry = 1 << 26;
    let (mut agent, realm) = agent_and_realm(roomy);
    assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
    assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
    let before = agent.heap_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, "b = -a; 1"), normal("1"));
    let record = agent.heap_bytes().unwrap() - before;
    println!("heap_bytes {before} before, the negation's record {record}");
    let mut tight = roomy;
    tight.memory_bytes = before + record + 20_000;
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
    assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
    println!("the second agent reads {}", agent.heap_bytes().unwrap());
    assert_eq!(
        eval_text(&mut agent, &realm, "b = -a; 1"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
}

/// `eval` of a decimal literal of 50,000 digits. The design charges a step
/// per code unit of eval code and a step per limb operation of a BigInt
/// (`docs/design/engine.md`, "The step budget"); the conversion's limb operations
/// (`from_radix_digits_cost`) are far above 20,000, so a budget of the code units and 20,000
/// more ends in `StepBudget`. The time of one eval of 200,000 digits is printed.
#[test]
fn eval_of_a_long_literal_charges_its_conversion() {
    let digits = "1234567890".repeat(5_000);
    let ops = swell_num::bigint::from_radix_digits_cost(50_000, 10).limb_ops;
    let million = swell_num::bigint::from_radix_digits_cost(1_000_000, 10).limb_ops;
    println!("limb operations: 50,000 digits {ops}, 1,000,000 digits {million}");
    let mut tight = limits();
    tight.steps_per_entry = 50_001 + 20_000;
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(
        eval_text(&mut agent, &realm, &format!("var t = \"{digits}n\"; 1")),
        normal("1")
    );
    let long = "1234567890".repeat(20_000);
    let mut roomy = limits();
    roomy.steps_per_entry = 1 << 30;
    let (mut timed, timed_realm) = agent_and_realm(roomy);
    assert_eq!(
        eval_text(&mut timed, &timed_realm, &format!("var t = \"{long}n\"; 1")),
        normal("1")
    );
    let start = std::time::Instant::now();
    let outcome = eval_text(&mut timed, &timed_realm, "eval(t); 1");
    println!(
        "eval of 200,000 digits: {outcome:?} in {:?}",
        start.elapsed()
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "eval(t); 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// `bigint_bits` at the bit length of a value, one below it, and at the
/// type's maximum.
#[test]
fn negation_at_the_edges_of_bigint_bits() {
    let at = |bits: u64, source: &str| -> Outcome {
        run(
            Limits {
                bigint_bits: bits,
                ..limits()
            },
            source,
        )
    };
    let x = hex_literal(2, '1');
    assert_eq!(at(125, &format!("String(-{x}).length")), normal("39"));
    assert_eq!(at(124, &format!("-{x}")), throw("RangeError"));
    assert_eq!(at(u64::MAX, &format!("String(-{x}).length")), normal("39"));
    assert_eq!(at(124, &format!("String({x}).length")), normal("38"));
}

/// Every form of the literal parses to its value or is a SyntaxError of the lexer, never a
/// refusal; in scripts, strict code, `eval` and `Function`. The forms of each kind share one
/// script, so that a collection at every safe point does not make an agent per form.
#[test]
fn literal_forms_parse_or_are_syntax_errors() {
    let forms = [
        ("0n", "0"),
        ("0x0n", "0"),
        ("0X0n", "0"),
        ("0o0n", "0"),
        ("0O7n", "7"),
        ("0b0n", "0"),
        ("0B1n", "1"),
        ("1_2_3n", "123"),
        ("0x1_Fn", "31"),
        ("0x0000_0001n", "1"),
        ("0b0000n", "0"),
        ("0o0_7_7n", "63"),
        ("9_223_372_036_854_775_807n", "9223372036854775807"),
        ("9223372036854775808n", "9223372036854775808"),
        ("18446744073709551615n", "18446744073709551615"),
        ("0xFFFFFFFFFFFFFFFFn", "18446744073709551615"),
        ("0x10000000000000000n", "18446744073709551616"),
        ("0o2000000000000000000000n", "18446744073709551616"),
        ("36893488147419103232n", "36893488147419103232"),
        (
            "0x80000000000000000000000000000000n",
            "170141183460469231731687303715884105728",
        ),
        (
            "0x100000000000000000000000000000000n",
            "340282366920938463463374607431768211456",
        ),
        (
            "0x200000000000000000000000000000000n",
            "680564733841876926926749214863536422912",
        ),
        ("0x1_0000_0000_0000_0001n", "18446744073709551617"),
    ];
    let source = forms
        .iter()
        .map(|(form, _)| {
            format!(
                "[String({form}), String(eval(\"{form}\")), String(Function(\"return {form}\")())].join()"
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let expected = forms
        .iter()
        .map(|(_, value)| format!("{value},{value},{value}"))
        .collect::<Vec<_>>()
        .join(";");
    both(
        &format!("[{source}].join(\";\")"),
        normal(&format!("\"{expected}\"")),
    );
    let b64 = format!("0b1{}n", "0".repeat(64));
    both(
        &format!(
            "{b64} === 18446744073709551616n && 0x10000000000000000n === 0o2000000000000000000000n"
        ),
        normal("true"),
    );
    let refused = [
        "00n",
        "01n",
        "08n",
        "09n",
        "07n",
        "0.n",
        ".5n",
        "1.5n",
        "1e3n",
        "1E3n",
        "1_n",
        "1__0n",
        "0x_1n",
        "0_1n",
        "1na",
        "1n1",
        "1n_",
        "0xn",
        "0bn",
        "0on",
        "0b2n",
        "0o8n",
        "0xgn",
        "1N",
        "1n\\u0061",
        "0n0",
        "1.0n",
        "0x1.5n",
        "1nn",
    ];
    for source in refused {
        let outcome = run(limits(), source);
        let Outcome::Errors(messages) = &outcome else {
            panic!("{source}: {outcome:?}");
        };
        assert!(
            messages.iter().all(|m| !m.contains("not supported")),
            "{source}: {messages:?}"
        );
    }
    let checks = refused
        .iter()
        .map(|source| {
            format!(
                "(function () {{ var r = []; try {{ eval(\"{source}\"); }} catch (e) {{ r.push(e.name); }} \
                 try {{ Function(\"{source}\"); }} catch (e) {{ r.push(e.name); }} return r.join(); }})()"
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let expected = vec!["SyntaxError,SyntaxError"; refused.len()].join(";");
    assert_eq!(
        run(limits(), &format!("[{checks}].join(\";\")")),
        normal(&format!("\"{expected}\"")),
        "eval and Function of every refused form"
    );
}

/// Literals of thousands of digits in each radix read the value
/// `swell-num` computes for the same text; a decimal literal prints back its own text.
#[test]
fn long_literals_in_every_radix_agree() {
    let decimal_of = |text: &str| -> String {
        let value = swell_num::bigint::literal_value(
            text.as_bytes(),
            &mut swell_num::bigint::Counter::new(),
        )
        .unwrap()
        .unwrap();
        String::from_utf8(
            value
                .to_radix(10, &mut swell_num::bigint::Counter::new())
                .unwrap(),
        )
        .unwrap()
    };
    let digits: String = "1234567890".repeat(500);
    both(
        &format!("String({digits}n) === \"{digits}\""),
        normal("true"),
    );
    let hex = format!("0x{}", "9a3f".repeat(1_000));
    let oct = format!("0o{}", "7105".repeat(1_000));
    let bin = format!("0b{}", "1101".repeat(1_000));
    for text in [hex, oct, bin] {
        let decimal = decimal_of(&text);
        both(
            &format!("{text}n === {decimal}n && String({text}n) === \"{decimal}\""),
            normal("true"),
        );
    }
    let power = decimal_of(&format!("0x1{}", "0".repeat(3_000)));
    both(
        &format!(
            "0x1{}n === 0b1{}n && 0o1{}n === 0x1{}n && String(0x1{}n) === \"{power}\"",
            "0".repeat(3_000),
            "0".repeat(12_000),
            "0".repeat(4_000),
            "0".repeat(3_000),
            "0".repeat(3_000)
        ),
        normal("true"),
    );
}

/// The property name of a BigInt literal is its decimal text, in every
/// position that takes a literal property name.
#[test]
fn property_names_of_bigint_literals_are_decimal_text() {
    for (source, expected) in [
        (
            "Object.keys({ 9007199254740993n: 1 })[0]",
            "\"9007199254740993\"",
        ),
        ("({ 1_0n: 1 })[10]", "1"),
        ("({ 0n: 'z' })['0']", "\"z\""),
        ("class C { static 1n() { return 7; } } C[1]()", "7"),
        (
            "class C { static get 2n() { return 'g'; } } C['2']",
            "\"g\"",
        ),
        ("({ get 0x10n() { return 5; } })[16]", "5"),
        (
            "var o = { set 0b11n(v) { this.x = v; } }; o[3] = 9; o.x",
            "9",
        ),
        ("({ [1n]: 2 })['1']", "2"),
        (
            "var { 18446744073709551616n: big } = { '18446744073709551616': 4 }; big",
            "4",
        ),
        (
            "var o = { 1n: 'a', 1: 'b' }; Object.keys(o).length + o[1]",
            "\"1b\"",
        ),
        ("eval('({ 0x10n: 1 })')[16]", "1"),
        ("Object.keys({ 0o777n: 1, 0x0n: 2 }).join()", "\"0,511\""),
        ("({ 5n: function () {} })[5].name", "\"5\""),
        ("({ 5n() {} })[5].name", "\"5\""),
    ] {
        both(source, normal(expected));
    }
}

/// ToString and ToPropertyKey of a BigInt where the base reached them with
/// another primitive (this story's): each answers the value of the specification.
#[test]
fn to_string_and_to_property_key_in_every_place() {
    for (source, expected) in [
        ("'a' + 1n", "\"a1\""),
        ("1n + 'a'", "\"1a\""),
        ("'a'.concat(1n, -2n)", "\"a1-2\""),
        ("String.prototype.concat.call(3n, 'x')", "\"3x\""),
        (
            "var o = { 1: 'one' }; [o[1n], 1n in o, delete o[1n], 1n in o].join()",
            "\"one,true,true,false\"",
        ),
        ("Object.keys({ [10n]: 1, [-1n]: 2 }).join()", "\"10,-1\""),
        ("Symbol(1n).description", "\"1\""),
        ("new Error(12n).message", "\"12\""),
        ("[1n, -2n, 0n].join()", "\"1,-2,0\""),
        ("[1, 2].join(0n)", "\"102\""),
        ("[10n, 9n, 1n].sort().join()", "\"1,10,9\""),
        ("parseInt(10n) + parseFloat(2n)", "12"),
        ("encodeURIComponent(5n)", "\"5\""),
        ("[5][0n]", "5"),
        ("'abc'[1n]", "\"b\""),
        ("Object.fromEntries([[1n, 2]])['1']", "2"),
        ("Reflect.has({ 7: 0 }, 7n)", "true"),
        ("({}).hasOwnProperty.call({ 3: 0 }, 3n)", "true"),
        ("Object.defineProperty({}, 4n, { value: 'v' })[4]", "\"v\""),
        (
            "Error.prototype.toString.call({ name: 1n, message: 2n })",
            "\"1: 2\"",
        ),
        ("'abc'.padStart(5, 1n)", "\"11abc\""),
        ("new RegExp(12n).source", "\"12\""),
        ("/1/.test(1n)", "true"),
        ("String.raw({ raw: [1n, 2n] }, 3n)", "\"132\""),
        (
            "(function () { 'use strict'; return typeof this; }).call(1n)",
            "\"bigint\"",
        ),
        ("typeof eval(1n)", "\"bigint\""),
        ("new Array(1n).length + Array.of(2n).length", "2"),
        ("-{ valueOf() { return 4n; } } === -4n", "true"),
        ("Number.isInteger(1n) || Number.isNaN(1n)", "false"),
        ("[1n, 2n].lastIndexOf(2n)", "1"),
        (
            "JSON.parse('[1]', function (k, v) { return v; }).length",
            "1",
        ),
    ] {
        both(source, normal(expected));
    }
}

/// The stories of slice 12 whose arms a script with a BigInt still reaches before they are
/// merged: each such arm ends the run in `Terminated(EngineFault)` until its story lands. A
/// story takes its name out of this list as its first, red step; the close of the slice
/// asserts the list is empty.
const PENDING: &[&str] = &[ARITHMETIC, CONSTRUCTOR, JSON_AND_NUMBER];

const ARITHMETIC: &str = "bigint-arithmetic-and-bitwise-operators";
const CONSTRUCTOR: &str = "bigint-constructor-and-prototype";
const JSON_AND_NUMBER: &str = "bigint-json-number-and-joined-cases";
const COMPARISON: &str = "bigint-comparison-and-loose-equality";

/// Every place a script can bring a BigInt, each with the later story that owns its arm, or
/// none when this story answers it. A source whose owner is in [`PENDING`] ends in
/// `Terminated(EngineFault)` today; every other source ends in anything else, never a fault
/// and never a Rust panic. So the test fails for a story that leaves one of its arms, and for
/// a fault this story brings. A second table holds the answers of loose equality and of the
/// relational operators that `story:bigint-comparison-and-loose-equality` gives, the
/// specification's (`#sec-islooselyequal`, `#sec-islessthan`). The outcome of each source is
/// printed.
#[test]
fn no_script_with_a_bigint_reaches_an_engine_fault() {
    let sources: &[(&str, Option<&str>)] = &[
        ("Number(1n)", Some(JSON_AND_NUMBER)),
        ("new Number(1n)", Some(JSON_AND_NUMBER)),
        ("1n | 0", Some(ARITHMETIC)),
        ("1n + 1n", Some(ARITHMETIC)),
        ("1n + 1", Some(ARITHMETIC)),
        ("1n - 1n", Some(ARITHMETIC)),
        ("1n * 2n", Some(ARITHMETIC)),
        ("1n / 1n", Some(ARITHMETIC)),
        ("1n % 1n", Some(ARITHMETIC)),
        ("1n ** 1n", Some(ARITHMETIC)),
        ("1n << 1n", Some(ARITHMETIC)),
        ("1n >> 1n", Some(ARITHMETIC)),
        ("1n >>> 1n", Some(ARITHMETIC)),
        ("1n & 1n", Some(ARITHMETIC)),
        ("1n ^ 1n", Some(ARITHMETIC)),
        ("~1n", Some(ARITHMETIC)),
        ("var x = 1n; x++", Some(ARITHMETIC)),
        ("var x = 1n; ++x", Some(ARITHMETIC)),
        ("var x = 1n; x--", Some(ARITHMETIC)),
        ("var x = 1n; x += 1n", Some(ARITHMETIC)),
        ("1n != 2n", None),
        ("typeof Object(1n)", Some(CONSTRUCTOR)),
        ("Object(1n)", Some(CONSTRUCTOR)),
        ("1n.toString()", Some(CONSTRUCTOR)),
        ("1n.constructor", Some(CONSTRUCTOR)),
        ("1n?.x", Some(CONSTRUCTOR)),
        ("1n['x']", Some(CONSTRUCTOR)),
        ("Object.keys(1n)", Some(CONSTRUCTOR)),
        ("Object.getPrototypeOf(1n)", Some(CONSTRUCTOR)),
        ("Object.prototype.toString.call(1n)", Some(CONSTRUCTOR)),
        ("Object.assign({}, 1n)", Some(CONSTRUCTOR)),
        ("Object.entries(1n)", Some(CONSTRUCTOR)),
        ("for (var k in 1n) {} 1", Some(CONSTRUCTOR)),
        ("[...1n]", Some(CONSTRUCTOR)),
        ("var { a } = 1n; a", Some(CONSTRUCTOR)),
        ("with (1n) {} 1", Some(CONSTRUCTOR)),
        (
            "(function () { return typeof this; }).call(1n)",
            Some(CONSTRUCTOR),
        ),
        (
            "Array.prototype.map.call(1n, function (v) { return v; })",
            Some(CONSTRUCTOR),
        ),
        ("Reflect.get(1n, 'x')", None),
        ("'x' in 1n", None),
        ("1n instanceof Object", None),
        ("JSON.stringify(1n)", Some(JSON_AND_NUMBER)),
        ("JSON.stringify({ a: 1n })", Some(JSON_AND_NUMBER)),
        ("JSON.stringify([1n])", Some(JSON_AND_NUMBER)),
        (
            "JSON.stringify({ toJSON() { return 1n; } })",
            Some(JSON_AND_NUMBER),
        ),
        ("isNaN(1n)", None),
        ("isFinite(1n)", None),
        ("Math.max(1n)", None),
        ("String.fromCharCode(1n)", None),
        ("'abc'.repeat(1n)", None),
        ("[1, 2, 3].slice(1n)", None),
        ("new Date(1n)", None),
        ("[2, 1].sort(function () { return 1n; })", None),
        ("Number.prototype.toString.call(1n)", None),
        ("new WeakMap().set(1n, 1)", None),
        ("new WeakSet().add(1n)", None),
        ("new WeakRef(1n)", None),
        (
            "new FinalizationRegistry(function () {}).register(1n, 1)",
            None,
        ),
        ("Symbol.keyFor(1n)", None),
        ("Object.defineProperty(1n, 'x', {})", None),
        ("Object.freeze(1n)", None),
        ("Object.is(1n, Object(1n))", Some(CONSTRUCTOR)),
        ("BigInt(1)", None),
        ("[1n].toLocaleString()", Some(CONSTRUCTOR)),
        ("Promise.resolve(1n).then(String)", None),
        ("new Proxy({}, { get() { return 1n; } }).x === 1n", None),
        ("Array.from({ length: 1n })", None),
        (
            "Function.prototype.apply.call(function () {}, null, 1n)",
            None,
        ),
        ("Reflect.ownKeys(1n)", None),
        ("'abc'.at(1n)", None),
        ("String(Symbol(1n))", None),
        ("`${Object(1n)}`", Some(CONSTRUCTOR)),
    ];
    let mut wrong = Vec::new();
    for &(source, owner) in sources {
        let pending = owner.is_some_and(|owner| PENDING.contains(&owner));
        match std::panic::catch_unwind(|| run(limits(), source)) {
            Ok(outcome) => {
                println!("{source:<60} {owner:?} {outcome:?}");
                let faulted = outcome == Outcome::Terminated(Termination::EngineFault);
                if faulted != pending {
                    wrong.push((source, owner, outcome));
                }
            }
            Err(_) => {
                println!("{source:<60} {owner:?} PANIC");
                wrong.push((source, owner, Outcome::Errors(vec!["panic".to_string()])));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} sources do not end as their owner's place in PENDING says: {wrong:#?}",
        wrong.len()
    );
    let faults = sources
        .iter()
        .filter(|(_, owner)| owner.is_some_and(|owner| PENDING.contains(&owner)))
        .count();
    println!("{faults} sources end in Terminated(EngineFault) until their story lands");
    for (source, expected) in [
        ("1n == 1", normal("true")),
        ("1n == '1'", normal("true")),
        ("1n == true", normal("true")),
        ("1n < 2n", normal("true")),
        ("1n <= 2", normal("true")),
    ] {
        assert_eq!(
            run(limits(), source),
            expected,
            "{source}: the specification's answer, which {COMPARISON} gives"
        );
    }
}

/// An agent of 300,000 steps per entry whose global `t` is the source of a decimal BigInt
/// literal of 50,000 digits and whose `u` is the same digits as a Number literal. The code
/// units of either fit the budget; the BigInt conversion's limb operations
/// (`from_radix_digits_cost`) do not.
fn agent_with_long_texts() -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let digits = "1234567890".repeat(5_000);
    let mut tight = limits();
    tight.steps_per_entry = 300_000;
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var t = \"{digits}n\", u = \"{digits}\"; 1")
        ),
        normal("1")
    );
    (agent, realm)
}

/// The step charge that ends `eval` of a long literal comes in the middle of its compile: the
/// compile's charges to the memory budget are credited (`live_bytes` after a collection reads
/// what it read before), and the agent runs the next entries.
#[test]
fn a_refused_step_charge_in_eval_credits_the_compile() {
    let (mut agent, realm) = agent_with_long_texts();
    collected(&mut agent);
    let before = agent.live_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "eval(t); 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
    collected(&mut agent);
    let after = agent.live_bytes().unwrap();
    println!("live_bytes {before} before the refused eval, {after} after it");
    assert_eq!(after, before);
    assert_eq!(eval_text(&mut agent, &realm, "eval(u) > 1"), normal("true"));
    assert_eq!(
        eval_text(&mut agent, &realm, "eval('7n') === 7n"),
        normal("true")
    );
}

/// An interrupt set before `eval` of a long literal ends the entry as `Interrupted`, not as
/// `StepBudget`.
#[test]
fn an_interrupt_before_eval_of_a_long_literal_is_an_interrupt() {
    let (mut agent, realm) = agent_with_long_texts();
    agent.interrupt_handle().interrupt();
    assert_eq!(
        eval_text(&mut agent, &realm, "eval(t); 1"),
        Outcome::Terminated(Termination::Interrupted)
    );
}

/// `Function` (`#sec-createdynamicfunction`) charges the conversion of a literal in a
/// parameter's default, in the body and under `new`, and an indirect `eval` charges it too;
/// the same sources with a Number literal fit the budget.
#[test]
fn function_and_indirect_eval_charge_the_conversion() {
    let (mut agent, realm) = agent_with_long_texts();
    for source in [
        "typeof Function('a = ' + u, 'return a')",
        "typeof Function('return ' + u)",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            normal("\"function\""),
            "{source}"
        );
    }
    for source in [
        "Function('a = ' + t, 'return 1'); 1",
        "Function('return ' + t); 1",
        "new Function('a', 'return a + ' + t); 1",
        "(0, eval)(t); 1",
        "var e = eval; e(t); 1",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            Outcome::Terminated(Termination::StepBudget),
            "{source}"
        );
    }
}

/// `new Function` in a promise job charges its literal's conversion to the job's entry.
#[test]
fn new_function_in_a_promise_job_charges_the_conversion() {
    let (mut agent, realm) = agent_with_long_texts();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Promise.resolve().then(function () { new Function('return ' + t); }); 1"
        ),
        normal("1")
    );
    let checkpoint = agent.perform_microtask_checkpoint().unwrap();
    println!("checkpoint: {checkpoint:?}");
    assert!(matches!(
        checkpoint,
        swell::Outcome::Terminated(Termination::StepBudget)
    ));
}

/// `eval` in a module body charges its literal's conversion to the module's entry; the same
/// source with a Number literal fits the budget.
#[test]
fn eval_in_a_module_body_charges_the_conversion() {
    let (mut agent, realm) = agent_with_long_texts();
    for (source, refused) in [("eval(u);", false), ("eval(t);", true)] {
        let module = match agent
            .parse_module(&realm, swell::Source::Utf8(source), None)
            .unwrap()
        {
            swell::Parsed::Parsed(module) => module,
            other => panic!("{source}: {other:?}"),
        };
        let loaded = agent.load_requested_modules(&module, None).unwrap();
        assert!(matches!(loaded, swell::Outcome::Normal(_)), "{loaded:?}");
        let linked = agent.link(&module).unwrap();
        assert!(matches!(linked, swell::Outcome::Normal(())), "{linked:?}");
        let evaluated = agent.evaluate_module(&module).unwrap();
        println!("{source}: {evaluated:?}");
        assert_eq!(
            matches!(
                evaluated,
                swell::Outcome::Terminated(Termination::StepBudget)
            ),
            refused,
            "{source}"
        );
        if !refused {
            assert!(matches!(evaluated, swell::Outcome::Normal(_)), "{source}");
        }
    }
}

/// Sources that the table of `no_script_with_a_bigint_reaches_an_engine_fault` does not list.
/// Each answers the specification's value, or ends where a source of the table owned by
/// `bigint-constructor-and-prototype` ends (ToObject of a BigInt).
#[test]
fn sources_beside_the_table() {
    for (source, expected) in [
        (
            "(function (s, v) { return typeof v + s.length; })`a${1n}b`",
            normal("\"bigint2\""),
        ),
        (
            "var r = 0; switch (2n) { case 2: r = 'n'; break; case 2n: r = 'b'; } r",
            normal("\"b\""),
        ),
        ("1n in { 1: 0 }", normal("true")),
        (
            "try { ({}) instanceof 1n; } catch (e) { e.name }",
            normal("\"TypeError\""),
        ),
        ("class C { [1n]() { return 7; } } new C()[1]()", normal("7")),
        ("[10, 20][1n]", normal("20")),
        ("Symbol(5n).description", normal("\"5\"")),
        (
            "var o = { f: 1n }; try { o.f?.(); } catch (e) { e.name }",
            normal("\"TypeError\""),
        ),
        ("var o = { f: 1n }; typeof o.g?.()", normal("\"undefined\"")),
        ("typeof void 1n", normal("\"undefined\"")),
        (
            "try { throw 1n; } catch (e) { typeof e + String(e) }",
            normal("\"bigint1\""),
        ),
        (
            "(function* () { return 3n; })().next().value === 3n",
            normal("true"),
        ),
        (
            "(function* () { yield 4n; })().next().value === 4n",
            normal("true"),
        ),
        (
            "var s = ''; for (var v of [1n, 2n]) s += v; s",
            normal("\"12\""),
        ),
        ("'' + 1n", normal("\"1\"")),
        ("`${1n}`", normal("\"1\"")),
        ("typeof 1n.x", Outcome::Terminated(Termination::EngineFault)),
        ("delete 1n.x", Outcome::Terminated(Termination::EngineFault)),
        ("1n.f?.()", Outcome::Terminated(Termination::EngineFault)),
    ] {
        let outcome = run(limits(), source);
        println!("{source:<70} {outcome:?}");
        assert_eq!(outcome, expected, "{source}");
    }
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var out = []; (async function () { out.push((await 5n) === 5n); })(); \
             Promise.resolve(6n).then(function (v) { out.push(v === 6n); }); \
             (async function () { return 8n; })().then(function (v) { out.push(v === 8n); }); 1"
        ),
        normal("1")
    );
    let _ = agent.perform_microtask_checkpoint().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "out.join()"),
        normal("\"true,true,true\"")
    );
}

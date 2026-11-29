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
        ("String(0n)", "\"0\""),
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

//! The BigInt objects (ECMA-262 21.2, `#sec-bigint-objects`): the constructor `BigInt ( value
//! )` (`#sec-bigint-constructor-number-value`) with NumberToBigInt (`#sec-numbertobigint`),
//! ToBigInt (`#sec-tobigint`) and StringToBigInt (`#sec-stringtobigint`); `BigInt.asIntN` and
//! `BigInt.asUintN` (`#sec-bigint.asintn`, `#sec-bigint.asuintn`); `BigInt.prototype` with
//! `toLocaleString`, `toString`, `valueOf` and `@@toStringTag` (21.2.3), ThisBigIntValue
//! (`#sec-thisbigintvalue`); and the BigInt object that ToObject of a BigInt makes
//! (`#sec-toobject`), with its [[BigIntData]] kept across a collection. Every expected value is
//! a literal, never the result of a binary operator on BigInts. Run also with the feature
//! `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits};
use support::script::{Outcome, eval_text, run, run_both};
use swell::{Agent, Limits, Realm, Termination};
use swell_num::bigint::{
    BigInt, Counter, as_n_cost, from_f64_cost, from_radix_digits_cost, to_radix_cost,
};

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

/// The limits of the tests with `bigint_bits` set to `bits`.
fn with_bits(bits: u64) -> Limits {
    Limits {
        bigint_bits: bits,
        ..limits()
    }
}

/// A new agent of `limits` and its realm.
fn agent_and_realm(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    (agent, realm)
}

/// The outcome of `source` in `realm` and the steps its entry spent, read before the outcome
/// is described, which is an entry of its own.
fn entry_steps(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> (Outcome, u64) {
    let script = support::script::parse(agent, realm, source);
    let outcome = agent.evaluate_script(&script).unwrap();
    let steps = agent.last_entry_steps().unwrap();
    (support::script::describe(agent, realm, outcome), steps)
}

/// The steps of the entry `source`, which must answer `expected`.
fn steps_of(agent: &mut Agent<TestHost>, realm: &Realm, source: &str, expected: &str) -> u64 {
    let (outcome, steps) = entry_steps(agent, realm, source);
    assert_eq!(outcome, normal(expected), "{source}");
    steps
}

/// The temporary of `operation`, `temporary` bytes, is held charged to the memory budget while
/// its result is made, as `the_temporary_of_a_negation_is_charged` of `bigint_values` reads
/// it: `setup` (which declares `b` and `fill`) and a filler of 1,000,000 code units run in a
/// roomy agent, whose `heap_bytes()` is read before and after `b = <operation>`, the result's
/// record; a second agent whose budget is that reading, the record and half the temporary
/// runs the same and ends in `MemoryBudget`. The filler takes the room the budget leaves above
/// the setup's parse and compile.
fn a_temporary_is_held(setup: &str, operation: &str, temporary: u64) {
    let filler = "fill = []; for (var j = 0; j < 20; j++) fill.push('x'.repeat(50000)); 1";
    let assignment = format!("b = {operation}; 1");
    let roomy = Limits {
        steps_per_entry: 1 << 26,
        ..limits()
    };
    let (mut agent, realm) = agent_and_realm(roomy);
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
    let before = agent.heap_bytes().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, &assignment), normal("1"));
    let record = agent.heap_bytes().unwrap() - before;
    println!(
        "{operation}: heap_bytes {before} before, the record {record}, the temporary {temporary}"
    );
    let tight = Limits {
        memory_bytes: before + record + temporary / 2,
        ..roomy
    };
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
    assert_eq!(
        eval_text(&mut agent, &realm, &assignment),
        Outcome::Terminated(Termination::MemoryBudget),
        "{operation}"
    );
}

/// The bytes `bigint_charge` holds for an operation of `cost`.
fn held_bytes(cost: swell_num::bigint::Cost) -> u64 {
    (cost.scratch_limbs + cost.result_limbs) * 8
}

/// `BigInt ( value )` converts a Number through NumberToBigInt, a String through
/// StringToBigInt (white space at either end, a sign, a prefix, the empty String as 0n), a
/// Boolean to 0n or 1n, and a BigInt to itself, after ToPrimitive with hint number.
#[test]
fn the_constructor_converts_numbers_strings_and_booleans() {
    for source in [
        "BigInt(42) === 42n",
        "typeof BigInt(42) === 'bigint'",
        "BigInt(1e21) === 1000000000000000000000n",
        "BigInt(-0) === 0n",
        "BigInt(-7) === -7n",
        "BigInt(9007199254740992) === 9007199254740992n",
        "BigInt(\" 0x1F \") === 31n",
        "BigInt(\"0b101\") === 5n",
        "BigInt(\"0o17\") === 15n",
        "BigInt(\"\\n -12 \\t\") === -12n",
        "BigInt(\"+12\") === 12n",
        "BigInt(\"000123\") === 123n",
        "BigInt(\"\") === 0n",
        "BigInt(\"   \") === 0n",
        "BigInt(\"340282366920938463463374607431768211456\") === 340282366920938463463374607431768211456n",
        "BigInt(true) === 1n",
        "BigInt(false) === 0n",
        "BigInt(7n) === 7n",
        "BigInt({ valueOf: function () { return 5; } }) === 5n",
        "BigInt({ valueOf: function () { return '6'; } }) === 6n",
        "BigInt({ [Symbol.toPrimitive]: function (hint) { return hint === 'number' ? 8 : 0; } }) === 8n",
    ] {
        both(source, normal("true"));
    }
    both("String(BigInt(42))", normal("\"42\""));
    // The steps of the conversions, read as the difference of two entries of one shape:
    // StringToBigInt charges a step per code unit of the String before it reads it and then the
    // limb operations of `from_radix_digits_cost` of its significant digits; NumberToBigInt
    // charges `from_f64_cost`, which ToBigInt of a Boolean does not.
    let digits = "1234567890".repeat(5);
    let long = format!("{}{digits}", " ".repeat(10_000));
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var s = '{long}', t = '1', n = 1, b = true; 1")
        ),
        normal("1")
    );
    let long_steps = steps_of(&mut agent, &realm, "typeof BigInt(s)", "\"bigint\"");
    let short_steps = steps_of(&mut agent, &realm, "typeof BigInt(t)", "\"bigint\"");
    let expected = (long.len() as u64 - 1) + from_radix_digits_cost(50, 10).limb_ops
        - from_radix_digits_cost(1, 10).limb_ops;
    println!("BigInt of a String: {long_steps} and {short_steps} steps, {expected} apart");
    assert_eq!(long_steps - short_steps, expected);
    let number_steps = steps_of(&mut agent, &realm, "typeof BigInt(n)", "\"bigint\"");
    let boolean_steps = steps_of(&mut agent, &realm, "typeof BigInt(b)", "\"bigint\"");
    assert_eq!(number_steps - boolean_steps, from_f64_cost().limb_ops);
}

/// The throws of the constructor: a Number that is not integral (NaN and the infinities
/// included) is a RangeError; undefined, null and a Symbol a TypeError; a String that is no
/// `StringIntegerLiteral` a SyntaxError; a call with a NewTarget a TypeError. With
/// `bigint_bits` 64 a String or a Number of more than 64 bits is a RangeError whose message
/// names `bigint_bits`, values of 64 bits are made, and a String that is no
/// `StringIntegerLiteral` is a SyntaxError whatever its length (its form is read first).
#[test]
fn the_constructor_throws_where_the_specification_says() {
    for (source, name) in [
        ("BigInt(1.5)", "RangeError"),
        ("BigInt(-0.5)", "RangeError"),
        ("BigInt(NaN)", "RangeError"),
        ("BigInt(Infinity)", "RangeError"),
        ("BigInt(-Infinity)", "RangeError"),
        ("BigInt(5e-324)", "RangeError"),
        ("BigInt()", "TypeError"),
        ("BigInt(undefined)", "TypeError"),
        ("BigInt(null)", "TypeError"),
        ("BigInt(Symbol())", "TypeError"),
        ("BigInt(\"1n\")", "SyntaxError"),
        ("BigInt(\"1.5\")", "SyntaxError"),
        ("BigInt(\"1e3\")", "SyntaxError"),
        ("BigInt(\"-0x1\")", "SyntaxError"),
        ("BigInt(\"1_000\")", "SyntaxError"),
        ("BigInt(\"Infinity\")", "SyntaxError"),
        ("BigInt(\"0x\")", "SyntaxError"),
        ("new BigInt(1)", "TypeError"),
        ("new BigInt()", "TypeError"),
    ] {
        assert_eq!(run(limits(), source), throw(name), "{source}");
    }
    let names_the_limit = |expression: &str| {
        format!(
            "try {{ {expression}; 'no throw' }} catch (e) {{ e instanceof RangeError && e.message.indexOf('bigint_bits') >= 0 }}"
        )
    };
    for expression in [
        "BigInt(\"1\".repeat(1000))",
        "BigInt(2 ** 80)",
        "BigInt(2 ** 64)",
    ] {
        assert_eq!(
            run(with_bits(64), &names_the_limit(expression)),
            normal("true"),
            "{expression}"
        );
    }
    for source in [
        "BigInt(\"18446744073709551615\") === 18446744073709551615n",
        "BigInt(\"-18446744073709551615\") === -18446744073709551615n",
        "BigInt(2 ** 63) === 9223372036854775808n",
        "BigInt(-(2 ** 63)) === -9223372036854775808n",
    ] {
        assert_eq!(run(with_bits(64), source), normal("true"), "{source}");
    }
    assert_eq!(
        run(with_bits(64), "BigInt(\"1\".repeat(1000) + \"x\")"),
        throw("SyntaxError")
    );
    // The limit comes before the conversion is charged: a refused String of 1,000 digits costs
    // the steps of a String of as many units that is no literal, and a refused Number of 81
    // bits the steps of a Number that is not integral.
    let (mut agent, realm) = agent_and_realm(with_bits(64));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var long = '1'.repeat(1000), bad = '1'.repeat(999) + 'x', big = 2 ** 80, half = 1.5; 1"
        ),
        normal("1")
    );
    let catch = |name: &str| format!("try {{ BigInt({name}); }} catch (e) {{ e.name }}");
    let refused = steps_of(&mut agent, &realm, &catch("long"), "\"RangeError\"");
    let no_literal = steps_of(&mut agent, &realm, &catch("bad"), "\"SyntaxError\"");
    assert_eq!(refused, no_literal);
    let refused = steps_of(&mut agent, &realm, &catch("big"), "\"RangeError\"");
    let fraction = steps_of(&mut agent, &realm, &catch("half"), "\"RangeError\"");
    assert_eq!(refused, fraction);
}

/// The properties of `%BigInt%` (21.2.2) and `%BigInt.prototype%` (21.2.3): `length`, `name`
/// and every descriptor, the [[Prototype]] of both, `constructor`, `@@toStringTag`, the global
/// property, [[Construct]] (IsConstructor is true), and `Object.prototype.toString` of a
/// BigInt.
#[test]
fn the_properties_of_the_constructor_and_the_prototype() {
    let attributes = "function a(o, k) { var d = Object.getOwnPropertyDescriptor(o, k); \
                      return [d.writable, d.enumerable, d.configurable].join(); }\n";
    for (expression, expected) in [
        ("BigInt.length", "1"),
        ("BigInt.name", "\"BigInt\""),
        ("a(BigInt, 'length')", "\"false,false,true\""),
        ("a(BigInt, 'name')", "\"false,false,true\""),
        ("a(BigInt, 'prototype')", "\"false,false,false\""),
        ("a(BigInt, 'asIntN')", "\"true,false,true\""),
        ("a(BigInt, 'asUintN')", "\"true,false,true\""),
        ("a(globalThis, 'BigInt')", "\"true,false,true\""),
        (
            "Object.getPrototypeOf(BigInt) === Function.prototype",
            "true",
        ),
        (
            "Object.getPrototypeOf(BigInt.prototype) === Object.prototype",
            "true",
        ),
        ("BigInt.asIntN.length", "2"),
        ("BigInt.asIntN.name", "\"asIntN\""),
        ("BigInt.asUintN.length", "2"),
        ("BigInt.asUintN.name", "\"asUintN\""),
        ("BigInt.prototype.constructor === BigInt", "true"),
        ("a(BigInt.prototype, 'constructor')", "\"true,false,true\""),
        ("BigInt.prototype.toString.length", "0"),
        ("BigInt.prototype.toString.name", "\"toString\""),
        ("a(BigInt.prototype, 'toString')", "\"true,false,true\""),
        ("BigInt.prototype.toLocaleString.length", "0"),
        ("BigInt.prototype.toLocaleString.name", "\"toLocaleString\""),
        (
            "a(BigInt.prototype, 'toLocaleString')",
            "\"true,false,true\"",
        ),
        ("BigInt.prototype.valueOf.length", "0"),
        ("BigInt.prototype.valueOf.name", "\"valueOf\""),
        ("a(BigInt.prototype, 'valueOf')", "\"true,false,true\""),
        ("BigInt.prototype[Symbol.toStringTag]", "\"BigInt\""),
        (
            "a(BigInt.prototype, Symbol.toStringTag)",
            "\"false,false,true\"",
        ),
        ("Object.prototype.toString.call(1n)", "\"[object BigInt]\""),
        (
            "Object.prototype.toString.call(Object(1n))",
            "\"[object BigInt]\"",
        ),
        (
            "typeof Reflect.construct(function () {}, [], BigInt)",
            "\"object\"",
        ),
        ("typeof BigInt.asIntN.prototype", "\"undefined\""),
    ] {
        both(&format!("{attributes}{expression}"), normal(expected));
    }
    // 21.2.3: the prototype "is not a BigInt object; it does not have a [[BigIntData]]
    // internal slot".
    both("BigInt.prototype.valueOf()", throw("TypeError"));
    both("new BigInt.asIntN(1, 1n)", throw("TypeError"));
}

/// The values below 2^53 the radix test converts, both signs.
const RADIX_VALUES: &str = "[0, 1, 35, 36, 1295, 123456789, 9007199254740991]";

/// The radices the radix test converts in: every one from 2 to 36, but with a collection at
/// every safe point, where each iteration of the script's loop costs a collection per
/// instruction (the 35 radices took 6.1 s there on the build node), the radix 2, a power of two,
/// 16, the one of the long value below, and 36, the last digit of the table. That count still
/// catches a value or a text that a conversion holds across a safe point without a root, in
/// both kinds of radix, and a digit table cut short.
const RADICES: &str = if cfg!(feature = "collect-every-safe-point") {
    "[2, 16, 36]"
} else {
    "[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, \
     26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36]"
};

/// The digits of a decimal text in radix 16: the long division of the digits by 16, again
/// and again, the remainders the hexadecimal digits from the last.
fn decimal_to_hex(decimal: &str) -> String {
    let mut digits: Vec<u32> = decimal.bytes().map(|b| u32::from(b - b'0')).collect();
    let mut hex = Vec::new();
    while !digits.is_empty() {
        let mut quotient = Vec::new();
        let mut remainder = 0;
        for digit in &digits {
            let current = remainder * 10 + digit;
            let q = current / 16;
            remainder = current % 16;
            if !quotient.is_empty() || q != 0 {
                quotient.push(q);
            }
        }
        hex.push(char::from_digit(remainder, 16).unwrap());
        digits = quotient;
    }
    hex.iter().rev().collect()
}

/// `BigInt.prototype.toString ( [ radix ] )` (`#sec-bigint.prototype.tostring`) with
/// BigInt::toString (`#sec-numeric-types-bigint-tostring`): in every radix from 2 to 36
/// ([`RADICES`]), the text of a value below 2^53 is the text `Number.prototype.toString` gives
/// the same value, both signs; a value of 400 decimal digits gives its literal's text in radix
/// 10 and its hexadecimal text in radix 16, both signs.
#[test]
fn to_string_in_every_radix() {
    let source = format!(
        "var vs = {RADIX_VALUES}, rs = {RADICES}, bad = [];\n\
         for (var j = 0; j < rs.length; j++) for (var i = 0; i < vs.length; i++) {{\n\
           var v = vs[i], r = rs[j];\n\
           if (BigInt(v).toString(r) !== v.toString(r)) bad.push(v + '/' + r);\n\
           if (BigInt(-v).toString(r) !== (-v).toString(r)) bad.push(-v + '/' + r);\n\
         }}\n\
         bad.join() || 'none'"
    );
    assert_eq!(run(limits(), &source), normal("\"none\""));
    let decimal = format!("9{}", "1234567890".repeat(40))[..400].to_string();
    assert_eq!(decimal.len(), 400);
    let hex = decimal_to_hex(&decimal);
    assert_eq!(decimal_to_hex("255"), "ff");
    assert_eq!(decimal_to_hex("4096"), "1000");
    for (expression, expected) in [
        (format!("{decimal}n.toString()"), decimal.clone()),
        (format!("{decimal}n.toString(10)"), decimal.clone()),
        (format!("{decimal}n.toString(16)"), hex.clone()),
        (format!("0x{hex}n.toString()"), decimal.clone()),
        (format!("(-{decimal}n).toString(16)"), format!("-{hex}")),
        (format!("(-0x{hex}n).toString(10)"), format!("-{decimal}")),
        (
            format!("(-{decimal}n).toLocaleString()"),
            format!("-{decimal}"),
        ),
    ] {
        assert_eq!(
            run(limits(), &expression),
            normal(&format!("\"{expected}\"")),
            "{expression}"
        );
    }
    // The steps of a conversion in radix 2 against one in radix 10 of a value of 64 limbs,
    // entries of one shape: each charges `to_radix_cost` of its radix and a step per code unit
    // of its text, as `bigint_to_string` charges radix 10.
    let value = BigInt::from_limbs(&[u64::MAX; 64], false).unwrap();
    let text_len = |radix: u32| value.to_radix(radix, &mut Counter::new()).unwrap().len() as u64;
    let cost = |radix: u32| (to_radix_cost(64, radix).limb_ops + text_len(radix)) as i64;
    let (mut agent, realm) = agent_and_realm(limits());
    let literal = format!("0x{}n", "f".repeat(64 * 16));
    assert_eq!(
        eval_text(&mut agent, &realm, &format!("var a = {literal}; 1")),
        normal("1")
    );
    let binary = steps_of(&mut agent, &realm, "a.toString(2).length", "4096");
    let decimal = steps_of(&mut agent, &realm, "a.toString(10).length", "1234");
    println!("toString of 64 limbs: radix 2 {binary} steps, radix 10 {decimal}");
    assert_eq!(binary as i64 - decimal as i64, cost(2) - cost(10));
    // The temporary of `to_radix` in radix 16 of a value of 3,000 limbs is held while the
    // String is made.
    a_temporary_is_held(
        &format!(
            "var a = 0x{}n, b = null, fill = null; 1",
            "f".repeat(3_000 * 16)
        ),
        "a.toString(16)",
        held_bytes(to_radix_cost(3_000, 16)),
    );
}

/// SnapToInteger(radix, truncate, 2, 36) (`#sec-snaptointeger`): a radix below 2 or above 36,
/// NaN and the infinities throw a RangeError; undefined is radix 10 and a fraction is
/// truncated. A text longer than `string_length` is a RangeError too.
#[test]
fn to_string_with_a_radix_out_of_range_throws_a_range_error() {
    for source in [
        "10n.toString(1)",
        "10n.toString(0)",
        "10n.toString(37)",
        "10n.toString(Infinity)",
        "10n.toString(-Infinity)",
        "10n.toString(NaN)",
        "10n.toString('x')",
        "Object(10n).toString(37)",
    ] {
        both(source, throw("RangeError"));
    }
    for (source, expected) in [
        ("10n.toString(undefined)", "\"10\""),
        ("10n.toString(2.9)", "\"1010\""),
        ("10n.toString(36.5)", "\"a\""),
        ("10n.toString('16')", "\"a\""),
        ("(-255n).toString(16)", "\"-ff\""),
        ("0n.toString(2)", "\"0\""),
    ] {
        both(source, normal(expected));
    }
    both("10n.toString(Symbol())", throw("TypeError"));
    // A text longer than `string_length` is a RangeError before the String is made, in a radix
    // other than 10 too: with `string_length` 1,000, a value of 1,024 bits has 1,024 binary
    // digits and 256 hexadecimal ones.
    let short = Limits {
        string_length: 1_000,
        ..limits()
    };
    let value = format!("0x{}n", "f".repeat(256));
    assert_eq!(
        run(short, &format!("{value}.toString(2)")),
        throw("RangeError")
    );
    assert_eq!(
        run(short, &format!("{value}.toString(16).length")),
        normal("256")
    );
}

/// ThisBigIntValue (`#sec-thisbigintvalue`): a BigInt, or an object with [[BigIntData]], whose
/// BigInt it answers; anything else a TypeError, before the radix is read.
#[test]
fn this_bigint_value_reads_a_primitive_or_a_wrapper() {
    for (source, expected) in [
        ("BigInt.prototype.valueOf.call(Object(5n)) === 5n", "true"),
        ("BigInt.prototype.valueOf.call(5n) === 5n", "true"),
        ("BigInt.prototype.toString.call(Object(255n), 16)", "\"ff\""),
        (
            "BigInt.prototype.toLocaleString.call(Object(-3n))",
            "\"-3\"",
        ),
        ("BigInt.prototype.toLocaleString.call(42n)", "\"42\""),
    ] {
        both(source, normal(expected));
    }
    for source in [
        "BigInt.prototype.toString.call(1)",
        "BigInt.prototype.valueOf.call({})",
        "BigInt.prototype.valueOf.call(Object(1))",
        "BigInt.prototype.valueOf.call('1')",
        "BigInt.prototype.valueOf.call(undefined)",
        "BigInt.prototype.toLocaleString.call(null)",
        "BigInt.prototype.toString.call({}, 37)",
    ] {
        both(source, throw("TypeError"));
    }
}

/// ToObject of a BigInt (`#sec-toobject`) makes a BigInt object whose [[Prototype]] is
/// `%BigInt.prototype%` and whose [[BigIntData]] is the BigInt: `Object(1n)`, a property read
/// of a BigInt, and a method or a getter of `BigInt.prototype`, which reads `this` as the BigInt
/// in strict code and as a wrapper in sloppy code.
#[test]
fn to_object_makes_a_wrapper_with_the_bigint_prototype() {
    for (source, expected) in [
        ("typeof Object(1n)", "\"object\""),
        (
            "Object.getPrototypeOf(Object(1n)) === BigInt.prototype",
            "true",
        ),
        ("Object(1n).valueOf() === 1n", "true"),
        ("Object(1n) !== Object(1n)", "true"),
        ("Object(1n) instanceof BigInt", "true"),
        ("Object.keys(Object(1n)).length", "0"),
        ("1n.toString()", "\"1\""),
        ("1n.constructor === BigInt", "true"),
        ("String(Object(12n))", "\"12\""),
        (
            "BigInt.prototype.f = function () { 'use strict'; return typeof this; }; 1n.f()",
            "\"bigint\"",
        ),
        (
            "Object.defineProperty(BigInt.prototype, 'g', { get: function () { 'use strict'; return typeof this; } }); 1n.g",
            "\"bigint\"",
        ),
    ] {
        both(source, normal(expected));
    }
    for (source, expected) in [
        (
            "BigInt.prototype.f = function () { return typeof this; }; 1n.f()",
            "\"object\"",
        ),
        (
            "Object.defineProperty(BigInt.prototype, 'g', { get: function () { return typeof this; } }); 1n.g",
            "\"object\"",
        ),
        (
            "BigInt.prototype.h = function () { return this.valueOf() === 2n && this instanceof BigInt; }; 2n.h()",
            "true",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// `BigInt.asIntN` and `BigInt.asUintN` (`#sec-bigint.asintn`, `#sec-bigint.asuintn`): the
/// value modulo 2^bits, read as signed or unsigned, for bits from 0 to 130; ToIndex of `bits`
/// (a RangeError for −1 and 2^53) before ToBigInt of `bigint` (a TypeError for a Number), read
/// by the order of two `valueOf` calls.
#[test]
fn as_int_n_and_as_uint_n() {
    let sources = [
        "BigInt.asIntN(0, 5n) === 0n",
        "BigInt.asUintN(0, -5n) === 0n",
        "BigInt.asIntN(1, 1n) === -1n",
        "BigInt.asIntN(1, 2n) === 0n",
        "BigInt.asIntN(1, -1n) === -1n",
        "BigInt.asUintN(1, -1n) === 1n",
        "BigInt.asUintN(1, 3n) === 1n",
        "BigInt.asIntN(8, 255n) === -1n",
        "BigInt.asIntN(8, 127n) === 127n",
        "BigInt.asIntN(8, 128n) === -128n",
        "BigInt.asIntN(8, -129n) === 127n",
        "BigInt.asUintN(8, -1n) === 255n",
        "BigInt.asUintN(8, 256n) === 0n",
        "BigInt.asUintN(8, 257n) === 1n",
        "BigInt.asIntN(64, 9223372036854775808n) === -9223372036854775808n",
        "BigInt.asIntN(64, 9223372036854775807n) === 9223372036854775807n",
        "BigInt.asIntN(64, -9223372036854775809n) === 9223372036854775807n",
        "BigInt.asUintN(64, -1n) === 18446744073709551615n",
        "BigInt.asUintN(64, 18446744073709551616n) === 0n",
        "BigInt.asUintN(65, -1n) === 36893488147419103231n",
        "BigInt.asIntN(65, 18446744073709551616n) === -18446744073709551616n",
        "BigInt.asUintN(128, -1n) === 340282366920938463463374607431768211455n",
        "BigInt.asIntN(129, 340282366920938463463374607431768211456n) === -340282366920938463463374607431768211456n",
        "BigInt.asIntN(130, -1n) === -1n",
        "BigInt.asUintN(130, -1n) === 1361129467683753853853498429727072845823n",
        "BigInt.asUintN(130, 1361129467683753853853498429727072845824n) === 0n",
        "BigInt.asIntN(200, 5n) === 5n",
        "BigInt.asUintN(9007199254740991, 0n) === 0n",
        "BigInt.asIntN(9007199254740991, -7n) === -7n",
        "BigInt.asIntN(-0.9, 1n) === 0n",
        "BigInt.asIntN(NaN, 5n) === 0n",
        "BigInt.asIntN(8, '255') === -1n",
        "BigInt.asIntN(8, true) === 1n",
        "BigInt.asUintN(8, Object(-1n)) === 255n",
    ];
    // With the feature `collect-every-safe-point` the comparisons run as one script: a run of
    // its own for each of them, in sloppy and strict code, took the test over its CPU bound
    // there. A safe point inside any of them still collects.
    if cfg!(feature = "collect-every-safe-point") {
        both(&sources.join(" && "), normal("true"));
    } else {
        for source in sources {
            both(source, normal("true"));
        }
    }
    for (source, name) in [
        ("BigInt.asIntN(-1, 0n)", "RangeError"),
        ("BigInt.asUintN(-1, 0n)", "RangeError"),
        ("BigInt.asIntN(2 ** 53, 0n)", "RangeError"),
        ("BigInt.asUintN(2 ** 53, 0n)", "RangeError"),
        ("BigInt.asIntN(Infinity, 0n)", "RangeError"),
        ("BigInt.asIntN(8, 1)", "TypeError"),
        ("BigInt.asUintN(8)", "TypeError"),
        ("BigInt.asUintN(8, '1.5')", "SyntaxError"),
    ] {
        both(source, throw(name));
    }
    let order = "var log = ''; \
                 var bits = { valueOf: function () { log += 'b'; return 8; } }; \
                 var value = { valueOf: function () { log += 'v'; return 255n; } }; \
                 var r = BigInt.asIntN(bits, value); \
                 var bad = { valueOf: function () { log += 'x'; return -1; } }; \
                 try { BigInt.asUintN(bad, value); } catch (e) { log += e.name; } \
                 log + (r === -1n)";
    both(order, normal("\"bvxRangeErrortrue\""));
    // The steps of `as_n_cost`, read against the same call with 0 bits, which costs none:
    // asUintN of -1n in 4,096 bits writes 64 limbs; asIntN of a value of 4,096 bits in 4,096
    // bits reads 64 limbs and negates them.
    let (mut agent, realm) = agent_and_realm(limits());
    let literal = format!("0x{}n", "f".repeat(64 * 16));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var m = -1n, w = {literal}; 1")
        ),
        normal("1")
    );
    for (call, value, bits, negative, signed) in [
        ("BigInt.asUintN", "m", 1, true, false),
        ("BigInt.asIntN", "w", 4096, false, true),
    ] {
        let wide = steps_of(
            &mut agent,
            &realm,
            &format!("typeof {call}(4096, {value})"),
            "\"bigint\"",
        );
        let none = steps_of(
            &mut agent,
            &realm,
            &format!("typeof {call}(0, {value})"),
            "\"bigint\"",
        );
        assert_eq!(
            wide - none,
            as_n_cost(4096, bits, negative, signed).limb_ops,
            "{call}"
        );
    }
    // The result of asUintN of -1n in 2^19 bits, 8,192 limbs, is held as a temporary while
    // its record is made.
    a_temporary_is_held(
        "var a = -1n, b = null, fill = null; 1",
        "BigInt.asUintN(2 ** 19, a)",
        held_bytes(as_n_cost(1 << 19, 1, true, false)),
    );
}

/// `bigint_bits` bounds `asUintN` before it computes (`docs/design/host-interface.md`, decision
/// 3): with `bigint_bits` 2^20, `BigInt.asUintN(2 ** 40, -1n)`, whose result has 2^40 bits,
/// throws a RangeError and its entry spends fewer than 10,000 steps (read before the outcome is
/// described, which is an entry of its own); on the same agent `BigInt.asUintN(2 ** 19, -1n)`,
/// of 2^19 bits, is made: `asIntN` of 2^19 bits reads it as −1n, so it is 2^(2^19) − 1. Its
/// hexadecimal text is not made: the conversion of 8,192 limbs took 1.04 s alone on the build
/// node at opt-level 0 and is charged more steps than the test limits give, as is that of 1,024
/// limbs. The text of a value of 2^12 bits, 64 limbs, has 1,024 digits.
#[test]
fn as_uint_n_refuses_a_result_over_bigint_bits_before_computing() {
    let mut agent = agent_with(with_bits(1 << 20)).unwrap();
    let realm = support::host::realm(&mut agent);
    let script = support::script::parse(
        &mut agent,
        &realm,
        "try { BigInt.asUintN(2 ** 40, -1n); 'no throw' } catch (e) { e.name + ':' + (e.message.indexOf('bigint_bits') >= 0) }",
    );
    let outcome = agent.evaluate_script(&script).unwrap();
    let steps = agent.last_entry_steps().unwrap();
    let outcome = support::script::describe(&mut agent, &realm, outcome);
    println!("steps of the refused asUintN: {steps}");
    assert_eq!(outcome, normal("\"RangeError:true\""));
    assert!(steps < 10_000, "{steps} steps");
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "BigInt.asIntN(2 ** 19, BigInt.asUintN(2 ** 19, -1n)) === -1n"
        ),
        normal("true")
    );
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "BigInt.asUintN(2 ** 12, -1n).toString(16).length"
        ),
        normal("1024")
    );
}

/// A BigInt object keeps its [[BigIntData]] alive (the trace of `OrdinaryData::BigInt`): a
/// wrapper of a BigInt of 1,000 limbs, made by a script whose other references to the BigInt
/// are dropped when it ends, answers the same value from `valueOf()` after `collect()`,
/// compared with a second literal of the same text.
#[test]
fn a_wrapper_keeps_its_bigint_across_collect() {
    let literal = format!("0x1{}n", "f".repeat(1000 * 16 - 1));
    let mut agent = agent_with(limits()).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var w = Object({literal}); typeof w")
        ),
        normal("\"object\"")
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("w.valueOf() === {literal} && typeof w.valueOf()")
        ),
        normal("\"bigint\"")
    );
}

/// The methods of `String.prototype` given a BigInt `this` or argument: `indexOf` reads ToString
/// of its `this` (a primitive or a BigInt object) and of its search string; and `split`,
/// `replace` and `search` given a BigInt pattern do not read the method `BigInt.prototype`
/// holds under their well-known symbol, since they look one up on an Object only
/// (`#sec-string.prototype.split`, step 3: "If separator is an Object"; the cases
/// `cstm-*-on-bigint-primitive` of the story's list): a getter there that throws is not called,
/// and the BigInt's ToString is the pattern. A BigInt object as the pattern is an Object, so its
/// method is called, with the wrapper as `this`.
#[test]
fn the_methods_of_string_prototype_given_a_bigint_this() {
    for (source, expected) in [
        ("String.prototype.indexOf.call(12n, '2')", "1"),
        ("String.prototype.indexOf.call(Object(12n), '2')", "1"),
        ("'a12'.indexOf(12n)", "1"),
        (
            "BigInt.prototype[Symbol.split] = function (s) { return typeof this + ':' + s; }; 'a'.split(Object(1n))",
            "\"object:a\"",
        ),
    ] {
        both(source, normal(expected));
    }
    for (symbol, expression, expected) in [
        ("split", "'a1b1c'.split(1n).join('|')", "\"a|b|c\""),
        ("split", "'a1b1c'.split(1n, 1).join('|')", "\"a\""),
        ("replace", "'a1b'.replace(1n, '-')", "\"a-b\""),
        ("search", "'ab1'.search(1n)", "2"),
    ] {
        let source = format!(
            "Object.defineProperty(BigInt.prototype, Symbol.{symbol}, {{ get: function () {{ throw new Error('read'); }} }}); {expression}"
        );
        both(&source, normal(expected));
    }
}

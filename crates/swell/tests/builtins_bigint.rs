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
/// the setup's parse and compile. The refused agent is used again: with the filler dropped and
/// collected the same assignment answers, and `b` reads as [`DIGEST`] read it in the roomy
/// agent, which was never refused.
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
    let answer = eval_text(&mut agent, &realm, DIGEST);
    println!("{operation}: {answer:?}");
    assert!(
        matches!(answer, Outcome::Normal(_)),
        "{operation}: {answer:?}"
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
    assert_eq!(eval_text(&mut agent, &realm, "fill = null; 1"), normal("1"));
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    assert_eq!(
        eval_text(&mut agent, &realm, &assignment),
        normal("1"),
        "{operation} after the refusal"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, DIGEST),
        answer,
        "{operation} after the refusal"
    );
}

/// What [`a_temporary_is_held`] reads of `b`, cheaply: the length and both ends of a String;
/// the low 64 bits of a BigInt, unsigned and signed, and whether it fits in 64, 4,096, 2^19
/// and 2^19 + 1 bits unsigned.
const DIGEST: &str = "typeof b === 'string' \
    ? 'string ' + b.length + ' ' + b.slice(0, 32) + ' ' + b.slice(-32) \
    : typeof b + ' ' + BigInt.asUintN(64, b).toString(16) + ' ' \
      + BigInt.asIntN(64, b).toString(16) + ' ' \
      + [64, 4096, 524288, 524289].map(function (n) { return BigInt.asUintN(n, b) === b; }).join()";

/// The bytes `bigint_charge` holds for an operation of `cost`.
fn held_bytes(cost: swell_num::bigint::Cost) -> u64 {
    (cost.scratch_limbs + cost.result_limbs) * 8
}

/// The host charges what is free of the budget past `room` (`charge_host_bytes`), so that
/// `memory_bytes - heap_bytes()` reads exactly `room`, runs `script` and gives the charge back:
/// whether the run answered. The charge is made after every parse, so the room is the run's
/// alone.
fn answers_in(
    agent: &mut Agent<TestHost>,
    realm: &Realm,
    memory: u64,
    script: &swell::Script,
    room: u64,
) -> bool {
    let free = memory - agent.heap_bytes().unwrap();
    let held = agent
        .with_cx(realm, |cx| cx.charge_host_bytes(free - room))
        .unwrap()
        .unwrap();
    assert_eq!(memory - agent.heap_bytes().unwrap(), room, "the room left");
    let outcome = agent.evaluate_script(script).unwrap();
    agent.credit_host_bytes(held).unwrap();
    matches!(outcome, swell::Outcome::Normal(_))
}

/// The least room in which `script` answers, read by halving after a collection each time: the
/// most it holds at once above what was held before it. The script runs once with all the room
/// first, so the arenas have grown to what it holds and every run after starts alike.
fn least_room(
    agent: &mut Agent<TestHost>,
    realm: &Realm,
    memory: u64,
    script: &swell::Script,
) -> u64 {
    let collect = |agent: &mut Agent<TestHost>| {
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    };
    let (mut low, mut high) = (0u64, 1u64 << 20);
    collect(agent);
    assert!(answers_in(agent, realm, memory, script, high));
    collect(agent);
    assert!(!answers_in(agent, realm, memory, script, low));
    while low + 1 < high {
        let middle = (low + high) / 2;
        collect(agent);
        if answers_in(agent, realm, memory, script, middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// NumberToBigInt holds the temporary `from_f64_cost` names (17 limbs, 136 bytes) while its
/// record is made: `BigInt(1)` needs exactly that much more room than `BigInt(true)`, whose
/// record is the same 1n and which holds no temporary ([`least_room`]).
#[test]
fn number_to_bigint_holds_its_temporary_while_the_record_is_made() {
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(
        eval_text(&mut agent, &realm, "var n = 1, t = true, b = null; 1"),
        normal("1")
    );
    let number = support::script::parse(&mut agent, &realm, "b = BigInt(n); 1");
    let boolean = support::script::parse(&mut agent, &realm, "b = BigInt(t); 1");
    let number_room = least_room(&mut agent, &realm, limits().memory_bytes, &number);
    let boolean_room = least_room(&mut agent, &realm, limits().memory_bytes, &boolean);
    println!("least room: BigInt(1) {number_room}, BigInt(true) {boolean_room}");
    assert_eq!(number_room - boolean_room, held_bytes(from_f64_cost()));
}

/// `b = BigInt(s); 1` in a fresh agent after `setup` (which declares `s` and `b`) and a
/// collection: with `room` the host leaves ([`answers_in`]), whether it answered; with no room
/// given, the bytes the heap grew by.
fn fresh_bigint_of(setup: &str, room: Option<u64>) -> (bool, u64) {
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    let script = support::script::parse(&mut agent, &realm, "b = BigInt(s); 1");
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    match room {
        None => {
            let before = agent.heap_bytes().unwrap();
            let outcome = agent.evaluate_script(&script).unwrap();
            assert!(matches!(outcome, swell::Outcome::Normal(_)), "{outcome:?}");
            (true, agent.heap_bytes().unwrap() - before)
        }
        Some(room) => (
            answers_in(&mut agent, &realm, limits().memory_bytes, &script, room),
            0,
        ),
    }
}

/// StringToBigInt holds its temporary until its record is made. In a fresh agent the first
/// BigInt grows the heap by about 1,000 bytes beside its record (`growth`, read apart), more
/// than the copy of the code units of a String of 256 hexadecimal digits (516 bytes), which is
/// given back once the digits are read: the most such a run holds at once is the temporary of
/// `from_radix_digits_cost` (144 bytes) and that growth, at the record. `BigInt(true)`, whose
/// first record grows the heap as well and which holds no temporary, gives the room of the rest
/// of the run, read by halving in fresh agents; the String then needs exactly the temporary and
/// the difference of the two growths more: one byte less ends in `Terminated(MemoryBudget)`.
/// A temporary given back before the record is made would need 144 bytes less.
#[test]
fn string_to_bigint_holds_its_temporary_until_the_record_is_made() {
    let boolean = "var s = true, b = null; 1";
    let string = "var s = '0x' + 'f'.repeat(256), b = null; 1";
    let (_, boolean_growth) = fresh_bigint_of(boolean, None);
    let (_, string_growth) = fresh_bigint_of(string, None);
    let (mut low, mut high) = (0u64, 1u64 << 13);
    assert!(
        fresh_bigint_of(boolean, Some(high)).0,
        "a premise of the test, not a defect of the conversion: the halving starts from {high} \
         bytes of room, which must hold the run of BigInt(true) in a fresh agent; if the heap now \
         grows by more there, raise the start to fit the test to it"
    );
    assert!(!fresh_bigint_of(boolean, Some(low)).0);
    while low + 1 < high {
        let middle = (low + high) / 2;
        if fresh_bigint_of(boolean, Some(middle)).0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    let temporary = held_bytes(from_radix_digits_cost(256, 16));
    let room = high + temporary + string_growth - boolean_growth;
    println!(
        "growth: true {boolean_growth}, the String {string_growth}; least room of true {high}; \
         the temporary {temporary}; the String's room {room}"
    );
    let units = 2 * (256 + 2);
    assert!(
        string_growth > units + temporary,
        "a premise of the test, not a defect of the conversion: the test needs the first BigInt \
         record of a fresh agent to grow the heap by more than the copy of the code units and the \
         temporary ({string_growth} bytes against {units} and {temporary}), so that the record, \
         not the reading of the digits, is the most the run holds at once; a failure here is a \
         change of the heap's growth to fit the test to"
    );
    assert!(fresh_bigint_of(string, Some(room)).0, "{room}");
    assert!(
        !fresh_bigint_of(string, Some(room - 1)).0,
        "{room} less one"
    );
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
}

/// The temporary of `to_radix` in radix 16 of a value of 3,000 limbs is held while the String
/// is made (split from [`to_string_in_every_radix`] for the time with a collection at every
/// safe point).
#[test]
fn to_string_holds_its_temporary_while_the_string_is_made() {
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

// The BigInt objects against the specification, against a reference computed apart from
// `swell-num`, and against the limits at their edges.

/// A magnitude in limbs of 32 bits, least significant first, with no high zero limb: the
/// reference of the tests below, computed apart from `swell-num`.
#[derive(Clone, Debug, PartialEq)]
struct RefMag(Vec<u32>);

impl RefMag {
    fn trimmed(mut limbs: Vec<u32>) -> RefMag {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        RefMag(limbs)
    }

    fn from_u64(value: u64) -> RefMag {
        RefMag::trimmed(vec![value as u32, (value >> 32) as u32])
    }

    fn pow2(k: usize) -> RefMag {
        let mut limbs = vec![0u32; k / 32 + 1];
        limbs[k / 32] = 1 << (k % 32);
        RefMag(limbs)
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn bit(&self, i: usize) -> bool {
        self.0
            .get(i / 32)
            .is_some_and(|limb| (limb >> (i % 32)) & 1 == 1)
    }

    fn bit_len(&self) -> usize {
        match self.0.last() {
            None => 0,
            Some(&top) => (self.0.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn add(&self, other: &RefMag) -> RefMag {
        let n = self.0.len().max(other.0.len()) + 1;
        let mut out = Vec::new();
        let mut carry = 0u64;
        for i in 0..n {
            let sum = u64::from(*self.0.get(i).unwrap_or(&0))
                + u64::from(*other.0.get(i).unwrap_or(&0))
                + carry;
            out.push(sum as u32);
            carry = sum >> 32;
        }
        RefMag::trimmed(out)
    }

    /// self − other, for self ≥ other.
    fn sub(&self, other: &RefMag) -> RefMag {
        let mut out = Vec::new();
        let mut borrow = 0i64;
        for i in 0..self.0.len() {
            let mut d = i64::from(self.0[i]) - i64::from(*other.0.get(i).unwrap_or(&0)) - borrow;
            borrow = 0;
            if d < 0 {
                d += 1 << 32;
                borrow = 1;
            }
            out.push(d as u32);
        }
        assert_eq!(borrow, 0, "sub of a larger value");
        RefMag::trimmed(out)
    }

    fn add_small(&self, value: u64) -> RefMag {
        self.add(&RefMag::from_u64(value))
    }

    fn sub_small(&self, value: u64) -> RefMag {
        self.sub(&RefMag::from_u64(value))
    }

    fn mul_small(&self, m: u32) -> RefMag {
        let mut out = Vec::new();
        let mut carry = 0u64;
        for &limb in &self.0 {
            let product = u64::from(limb) * u64::from(m) + carry;
            out.push(product as u32);
            carry = product >> 32;
        }
        out.push(carry as u32);
        RefMag::trimmed(out)
    }

    fn pow(radix: u32, k: u32) -> RefMag {
        let mut value = RefMag::from_u64(1);
        for _ in 0..k {
            value = value.mul_small(radix);
        }
        value
    }

    fn low_bits(&self, bits: usize) -> RefMag {
        let mut limbs: Vec<u32> = self.0.iter().copied().take(bits.div_ceil(32)).collect();
        if !bits.is_multiple_of(32)
            && let Some(top) = limbs.get_mut(bits / 32)
        {
            *top &= (1u32 << (bits % 32)) - 1;
        }
        RefMag::trimmed(limbs)
    }

    /// The digits in `radix`, by repeated division, lower case.
    fn to_radix(&self, radix: u32) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut digits = Vec::new();
        let mut limbs = self.0.clone();
        while !limbs.is_empty() {
            let mut remainder = 0u64;
            for limb in limbs.iter_mut().rev() {
                let current = (remainder << 32) | u64::from(*limb);
                *limb = (current / u64::from(radix)) as u32;
                remainder = current % u64::from(radix);
            }
            digits.push(char::from_digit(remainder as u32, radix).unwrap());
            while limbs.last() == Some(&0) {
                limbs.pop();
            }
        }
        digits.iter().rev().collect()
    }

    /// The integer an integral finite f64 is, from its bits.
    fn of_f64(number: f64) -> RefMag {
        let bits = number.to_bits();
        let exponent = ((bits >> 52) & 0x7FF) as i64;
        if exponent == 0 {
            assert_eq!(bits & ((1 << 52) - 1), 0, "a subnormal");
            return RefMag(Vec::new());
        }
        let significand = (bits & ((1 << 52) - 1)) | (1 << 52);
        let shift = exponent - 1075;
        if shift < 0 {
            let s = (-shift) as u32;
            assert_eq!(significand & ((1u64 << s) - 1), 0, "not integral");
            return RefMag::from_u64(significand >> s);
        }
        let mut value = RefMag::from_u64(significand);
        for _ in 0..shift {
            value = value.mul_small(2);
        }
        value
    }
}

/// A signed integer of the reference.
#[derive(Clone, Debug)]
struct RefInt {
    negative: bool,
    mag: RefMag,
}

impl RefInt {
    fn new(negative: bool, mag: RefMag) -> RefInt {
        RefInt {
            negative: negative && !mag.is_zero(),
            mag,
        }
    }

    /// A BigInt literal of the value (a negation of a hexadecimal literal when negative).
    fn literal(&self) -> String {
        if self.mag.is_zero() {
            "0n".to_string()
        } else if self.negative {
            format!("(-0x{}n)", self.mag.to_radix(16))
        } else {
            format!("0x{}n", self.mag.to_radix(16))
        }
    }

    fn text(&self, radix: u32) -> String {
        format!(
            "{}{}",
            if self.negative { "-" } else { "" },
            self.mag.to_radix(radix)
        )
    }

    /// ℝ(x) modulo 2^bits.
    fn as_uint_n(&self, bits: usize) -> RefInt {
        let low = self.mag.low_bits(bits);
        if !self.negative || low.is_zero() {
            RefInt::new(false, low)
        } else {
            RefInt::new(false, RefMag::pow2(bits).sub(&low))
        }
    }

    /// The modulo read as signed: mod − 2^bits when mod ≥ 2^(bits − 1).
    fn as_int_n(&self, bits: usize) -> RefInt {
        if bits == 0 {
            return RefInt::new(false, RefMag(Vec::new()));
        }
        let unsigned = self.as_uint_n(bits).mag;
        if unsigned.bit(bits - 1) {
            RefInt::new(true, RefMag::pow2(bits).sub(&unsigned))
        } else {
            RefInt::new(false, unsigned)
        }
    }
}

/// A fixed xorshift, so that every run converts the same values.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A magnitude of `limbs` limbs of 64 bits whose top limb is not 0.
    fn mag(&mut self, limbs: usize) -> RefMag {
        let mut out = Vec::new();
        for i in 0..limbs {
            let mut word = self.next();
            if i + 1 == limbs {
                word |= 1 << 63;
            }
            out.push(word as u32);
            out.push((word >> 32) as u32);
        }
        RefMag::trimmed(out)
    }
}

/// A case of [`run_cases`]: an expression that must answer `true`, or one that must throw
/// an error of the name.
enum Want {
    True(String),
    Throws(String, &'static str),
}

fn yes(expression: &str) -> Want {
    Want::True(expression.to_string())
}

fn throws(expression: &str, name: &'static str) -> Want {
    Want::Throws(expression.to_string(), name)
}

/// With a collection at every safe point, every `n`-th case of `cases` (for the time).
fn thinned(cases: Vec<Want>, n: usize) -> Vec<Want> {
    if cfg!(feature = "collect-every-safe-point") {
        cases
            .into_iter()
            .enumerate()
            .filter(|(i, _)| i % n == 0)
            .map(|(_, case)| case)
            .collect()
    } else {
        cases
    }
}

/// The cases in one script with `limits` after `prelude`, as written and (with `strict`) in
/// strict code too: the test fails with every case that answered otherwise, by its text.
fn run_cases(limits: Limits, prelude: &str, cases: &[Want], strict: bool) {
    let mut source = String::from(
        "var bad = [];\n\
         function ok(i, f) { try { var r = f(); if (r !== true) bad.push(i + '=' + String(r)); } \
           catch (e) { bad.push(i + '!' + (e && e.name) + ': ' + (e && e.message)); } }\n\
         function th(i, f, n) { var r; try { r = f(); } catch (e) { \
           if (!e || e.name !== n) bad.push(i + '!' + (e && e.name) + ': ' + (e && e.message)); return; } \
           bad.push(i + '=no throw: ' + String(r)); }\n",
    );
    source.push_str(prelude);
    source.push('\n');
    for (i, case) in cases.iter().enumerate() {
        match case {
            Want::True(expression) => source.push_str(&format!(
                "ok({i}, function () {{ return {expression}; }});\n"
            )),
            Want::Throws(expression, name) => source.push_str(&format!(
                "th({i}, function () {{ return {expression}; }}, '{name}');\n"
            )),
        }
    }
    source.push_str("bad.join(' | ') || 'ok'");
    let mut texts = vec![source.clone()];
    if strict {
        texts.push(format!("\"use strict\";\n{source}"));
    }
    for (mode, text) in texts.iter().enumerate() {
        let outcome = run(limits, text);
        if outcome == normal("\"ok\"") {
            continue;
        }
        let mut report = format!(
            "{} mode, outcome {outcome:?}\n",
            if mode == 0 { "sloppy" } else { "strict" }
        );
        if let Outcome::Normal(answer) = &outcome {
            for part in answer.trim_matches('"').split(" | ") {
                let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(i) = digits.parse::<usize>() {
                    let text = match &cases[i] {
                        Want::True(expression) => format!("{expression} === true"),
                        Want::Throws(expression, name) => format!("{expression} throws {name}"),
                    };
                    report.push_str(&format!("  {part}\n      case: {text}\n"));
                }
            }
        }
        panic!("{report}");
    }
}

/// Limits with room for long scripts of cases.
fn roomy_limits() -> Limits {
    Limits {
        steps_per_entry: 50_000_000,
        ..limits()
    }
}

/// `BigInt ( value )` with NumberToBigInt, ToBigInt and StringToBigInt, value by value: Numbers
/// against their exact integers computed apart, every white space and line terminator of
/// StringToNumber, the prefixes in both cases, a sign with a prefix, digits outside the radix,
/// objects through ToPrimitive with hint number, the call forms, and the same conversions through
/// `asIntN` and `asUintN` (ToBigInt: a Number is a TypeError there), with ToIndex of the bits
/// first.
#[test]
fn constructor_and_to_bigint_against_the_specification() {
    let mut cases = Vec::new();
    for number in [
        1.0f64,
        -7.0,
        4_503_599_627_370_495.0,
        4_503_599_627_370_497.0,
        9_007_199_254_740_992.0,
        9_007_199_254_740_994.0,
        -9_007_199_254_740_994.0,
        18_446_744_073_709_551_616.0,
        18_446_744_073_709_555_712.0,
        1e21,
        1e22,
        1e23,
        -1e308,
        1.797_693_134_862_315_7e308,
        -1.797_693_134_862_315_7e308,
        8.988_465_674_311_58e307,
        123_456_789e200,
        2_251_799_813_685_246.0,
    ] {
        let expected = RefInt::new(number < 0.0, RefMag::of_f64(number.abs()));
        cases.push(yes(&format!(
            "BigInt({number:e}) === {}",
            expected.literal()
        )));
    }
    cases.push(yes(
        "BigInt(1.7976931348623157e308).toString(16) === 'fffffffffffff8' + '0'.repeat(242)",
    ));
    cases.push(yes("Object.is(BigInt(-0), 0n)"));
    for number in [
        "2251799813685247.5",
        "4503599627370495.5",
        "0.5",
        "1e-7",
        "-5e-324",
        "-Infinity",
    ] {
        cases.push(throws(&format!("BigInt({number})"), "RangeError"));
    }
    for (text, value) in [
        ("\\u00A0 12 \\uFEFF", "12n"),
        ("\\u2028-5\\u2029", "-5n"),
        ("\\u3000\\u1680 7 \\u205F\\u2000\\u200A\\u202F", "7n"),
        ("\\v\\f12\\r\\n", "12n"),
        ("0X1f", "31n"),
        ("0B11", "3n"),
        ("0O17", "15n"),
        ("09", "9n"),
        ("-0", "0n"),
        ("-000", "0n"),
        ("+0", "0n"),
        ("  0x0  ", "0n"),
        ("\\t", "0n"),
        ("0xABCDEF", "11259375n"),
        ("0xabcdef", "0xabcdefn"),
        ("-9007199254740993", "-9007199254740993n"),
        ("0o777", "511n"),
    ] {
        cases.push(yes(&format!("BigInt('{text}') === {value}")));
    }
    cases.push(yes("BigInt('0x' + '0'.repeat(50) + '1') === 1n"));
    cases.push(yes("BigInt('0b' + '0'.repeat(70) + '1') === 1n"));
    cases.push(yes("BigInt('-' + '0'.repeat(70) + '7') === -7n"));
    for text in [
        "+0x1",
        "-0b1",
        "-0o1",
        "-",
        "+",
        "- 1",
        "1 2",
        "0b2",
        "0o8",
        "0xg",
        "00x1",
        "1.0",
        ".5",
        "1.",
        "-Infinity",
        "\\uD800",
        "1\\uD800",
        "\\u0661",
        "\\uFF10",
        "\\u180E1",
        "\\u200B1",
        "0x 1",
        "0_1",
        "1e0",
        "0n",
        "--1",
        "+-1",
        "0b",
        "0o",
        "0X",
        "x10",
        "NaN",
    ] {
        cases.push(throws(&format!("BigInt('{text}')"), "SyntaxError"));
    }
    for expression in [
        "BigInt({ valueOf: function () { return 7n; } }) === 7n",
        "BigInt({ valueOf: function () { return {}; }, toString: function () { return '9'; } }) === 9n",
        "(function () { var log = []; var o = { [Symbol.toPrimitive]: function (h) { log.push(h); return 3; } }; return BigInt(o) === 3n && log.join() === 'number'; })()",
        "(function () { var log = []; var o = { valueOf: function () { log.push('v'); return 4; }, toString: function () { log.push('s'); return '5'; } }; return BigInt(o) === 4n && log.join() === 'v'; })()",
        "BigInt(Object(5n)) === 5n",
        "BigInt(Object(-5n)) === -5n",
        "BigInt(new Date(5)) === 5n",
        "BigInt(Object('12')) === 12n",
        "BigInt(Object(true)) === 1n",
        "BigInt(new Number(4)) === 4n",
        "BigInt([]) === 0n",
        "BigInt(['7']) === 7n",
        "BigInt([7]) === 7n",
        "BigInt.call(null, '7') === 7n",
        "BigInt.apply(undefined, [8]) === 8n",
        "BigInt(1, 2) === 1n",
        "Reflect.apply(BigInt, undefined, ['0x10']) === 16n",
        "BigInt({ toString: function () { return '11'; }, valueOf: undefined }) === 11n",
        "(function () { try { BigInt({ valueOf: function () { throw 42; } }); } catch (e) { return e === 42; } })()",
    ] {
        cases.push(yes(expression));
    }
    for (expression, name) in [
        ("Reflect.construct(BigInt, [1], Object)", "TypeError"),
        ("Reflect.construct(BigInt, [1])", "TypeError"),
        ("Reflect.construct(BigInt, [], BigInt)", "TypeError"),
        ("new BigInt('1')", "TypeError"),
        (
            "(function () { class X extends BigInt {} return new X(1); })()",
            "TypeError",
        ),
        (
            "BigInt({ [Symbol.toPrimitive]: function () { return {}; } })",
            "TypeError",
        ),
        (
            "BigInt({ valueOf: function () { return {}; }, toString: function () { return {}; } })",
            "TypeError",
        ),
        ("BigInt(Object(Symbol()))", "TypeError"),
        ("BigInt(new Date(NaN))", "RangeError"),
        (
            "BigInt({ valueOf: function () { return 0.5; } })",
            "RangeError",
        ),
        ("BigInt(Object(1.5))", "RangeError"),
        (
            "BigInt({ toString: function () { return '1n'; }, valueOf: undefined })",
            "SyntaxError",
        ),
    ] {
        cases.push(throws(expression, name));
    }
    // Through asIntN and asUintN: ToBigInt with hint number, and ToIndex of the bits.
    for expression in [
        "BigInt.asUintN(64, '0x10') === 16n",
        "BigInt.asUintN(64, false) === 0n",
        "BigInt.asIntN(64, ' -3 ') === -3n",
        "BigInt.asIntN(64, { valueOf: function () { return 1n; }, toString: function () { return '2'; } }) === 1n",
        "BigInt.asIntN(64, { [Symbol.toPrimitive]: function (h) { return h === 'number' ? 1n : 2n; } }) === 1n",
        "BigInt.asIntN(64, Object(5n)) === 5n",
        "BigInt.asIntN(64, []) === 0n",
        "BigInt.asIntN('8', 255n) === -1n",
        "BigInt.asIntN(' 8 ', 255n) === -1n",
        "BigInt.asIntN([8], 255n) === -1n",
        "BigInt.asIntN(undefined, 5n) === 0n",
        "BigInt.asIntN(null, 5n) === 0n",
        "BigInt.asIntN({}, 5n) === 0n",
        "BigInt.asIntN(-0, 5n) === 0n",
        "BigInt.asIntN(-1e-300, 5n) === 0n",
        "BigInt.asIntN(8.9, 255n) === -1n",
        "BigInt.asIntN(true, 1n) === -1n",
        "BigInt.asUintN('', -1n) === 0n",
        "BigInt.asUintN(9007199254740991, 1n) === 1n",
        "BigInt.asIntN(9007199254740991, 1n) === 1n",
        "BigInt.asIntN(2 ** 40, -5n) === -5n",
        "BigInt.asUintN(2 ** 40, 5n) === 5n",
        "(function () { var log = ''; try { BigInt.asUintN(-1, { valueOf: function () { log += 'v'; return 1n; } }); } catch (e) { log += e.name; } return log === 'RangeError'; })()",
        "(function () { var log = ''; try { BigInt.asUintN(Symbol(), { valueOf: function () { log += 'v'; return 1n; } }); } catch (e) { log += e.name; } return log === 'TypeError'; })()",
        "(function () { var log = ''; try { BigInt.asIntN({ valueOf: function () { log += 'b'; return 1; } }, 1); } catch (e) { log += e.name; } return log === 'bTypeError'; })()",
    ] {
        cases.push(yes(expression));
    }
    for (expression, name) in [
        ("BigInt.asUintN(64, null)", "TypeError"),
        ("BigInt.asUintN(64, undefined)", "TypeError"),
        ("BigInt.asUintN(64, Symbol())", "TypeError"),
        ("BigInt.asUintN(64, 1.5)", "TypeError"),
        ("BigInt.asUintN(64, NaN)", "TypeError"),
        ("BigInt.asUintN(64, Object(1))", "TypeError"),
        ("BigInt.asIntN(64, new Date(0))", "TypeError"),
        ("BigInt.asUintN(64, '1n')", "SyntaxError"),
        ("BigInt.asIntN(1n, 1n)", "TypeError"),
        ("BigInt.asIntN(Symbol(), 1n)", "TypeError"),
        ("BigInt.asIntN(Object(1n), 1n)", "TypeError"),
        ("BigInt.asIntN(-1, 1n)", "RangeError"),
        ("BigInt.asIntN(-Infinity, 1n)", "RangeError"),
        ("BigInt.asIntN('9007199254740992', 0n)", "RangeError"),
        ("BigInt.asUintN(1e300, 0n)", "RangeError"),
    ] {
        cases.push(throws(expression, name));
    }
    let cases = thinned(cases, 6);
    run_cases(
        roomy_limits(),
        "",
        &cases,
        !cfg!(feature = "collect-every-safe-point"),
    );
}

/// `asIntN` and `asUintN` against the reference: bits at either side of 2^(b − 1) and 2^b for
/// limb edges and inside a limb, both signs, and values of up to six limbs in bits inside and at
/// the edge of a limb.
#[test]
fn as_int_n_and_as_uint_n_against_a_reference() {
    let mut values: Vec<(RefInt, Vec<usize>)> = Vec::new();
    let all_bits = vec![
        0usize, 1, 2, 31, 32, 33, 63, 64, 65, 96, 127, 128, 129, 191, 192, 193, 320,
    ];
    for b in [1usize, 31, 32, 33, 63, 64, 65, 127, 128, 129] {
        let half = RefMag::pow2(b - 1);
        let full = RefMag::pow2(b);
        let mut mags = vec![
            half.add_small(1),
            half.clone(),
            full.add_small(1),
            full.clone(),
        ];
        if b > 1 {
            mags.push(half.sub_small(1));
        }
        mags.push(full.sub_small(1));
        let bits = vec![b - 1, b, b + 1];
        for mag in mags {
            values.push((RefInt::new(false, mag.clone()), bits.clone()));
            values.push((RefInt::new(true, mag), bits.clone()));
        }
    }
    for small in [0u64, 1] {
        values.push((
            RefInt::new(false, RefMag::from_u64(small)),
            all_bits.clone(),
        ));
    }
    values.push((RefInt::new(true, RefMag::from_u64(1)), all_bits.clone()));
    let mut rng = Xorshift(0x9E37_79B9_7F4A_7C15);
    for limbs in [1usize, 2, 3, 4, 5, 6] {
        let mag = rng.mag(limbs);
        values.push((RefInt::new(false, mag.clone()), all_bits.clone()));
        values.push((RefInt::new(true, mag), all_bits.clone()));
    }
    let mut cases = Vec::new();
    for (value, bits) in &values {
        for &b in bits {
            cases.push(yes(&format!(
                "BigInt.asIntN({b}, {}) === {}",
                value.literal(),
                value.as_int_n(b).literal()
            )));
            cases.push(yes(&format!(
                "BigInt.asUintN({b}, {}) === {}",
                value.literal(),
                value.as_uint_n(b).literal()
            )));
        }
    }
    // The reference itself, on the clauses' examples.
    let minus_one = RefInt::new(true, RefMag::from_u64(1));
    assert_eq!(minus_one.as_uint_n(8).text(10), "255");
    assert_eq!(
        RefInt::new(false, RefMag::from_u64(128))
            .as_int_n(8)
            .text(10),
        "-128"
    );
    assert_eq!(minus_one.as_int_n(64).text(10), "-1");
    println!("{} comparisons", cases.len());
    let cases = thinned(cases, 50);
    run_cases(
        roomy_limits(),
        "",
        &cases,
        !cfg!(feature = "collect-every-safe-point"),
    );
}

/// `toString` against the reference in every radix: r − 1, r and r + 1, r^k and its neighbours
/// where r^k first passes 2^64 and 2^128, and values of 2, 5 and 9 limbs, both signs; and
/// `BigInt` of the text in radix 2, 8, 10 and 16 gives the value back.
#[test]
fn to_string_against_a_reference() {
    let radices: Vec<u32> = if cfg!(feature = "collect-every-safe-point") {
        vec![3, 7, 36]
    } else {
        (2..=36).collect()
    };
    let mut rng = Xorshift(0x2545_F491_4F6C_DD1D);
    let mut cases = Vec::new();
    for &radix in &radices {
        let mut mags = vec![
            RefMag::from_u64(u64::from(radix) - 1),
            RefMag::from_u64(u64::from(radix)),
            RefMag::from_u64(u64::from(radix) + 1),
        ];
        for limit in [64usize, 128] {
            let mut k = 1;
            while RefMag::pow(radix, k).bit_len() <= limit {
                k += 1;
            }
            let power = RefMag::pow(radix, k);
            mags.push(power.sub_small(1));
            mags.push(power.add_small(1));
            mags.push(power);
        }
        for limbs in [2usize, 5, 9] {
            mags.push(rng.mag(limbs));
        }
        cases.push(yes(&format!("0n.toString({radix}) === '0'")));
        for mag in mags {
            for negative in [false, true] {
                let value = RefInt::new(negative, mag.clone());
                cases.push(yes(&format!(
                    "{}.toString({radix}) === '{}'",
                    value.literal(),
                    value.text(radix)
                )));
            }
        }
    }
    for limbs in [1usize, 3, 7] {
        let value = RefInt::new(false, rng.mag(limbs));
        let negative = RefInt::new(true, value.mag.clone());
        let v = value.literal();
        let n = negative.literal();
        for (prefix, radix) in [("0b", 2), ("0o", 8), ("0x", 16), ("", 10)] {
            cases.push(yes(&format!(
                "BigInt('{prefix}' + {v}.toString({radix})) === {v}"
            )));
        }
        cases.push(yes(&format!("BigInt({n}.toString()) === {n}")));
        cases.push(yes(&format!("BigInt({n}.toLocaleString()) === {n}")));
    }
    println!("{} comparisons", cases.len());
    let cases = thinned(cases, 8);
    run_cases(
        roomy_limits(),
        "",
        &cases,
        !cfg!(feature = "collect-every-safe-point"),
    );
}

/// The radix argument against SnapToInteger(radix, truncate, 2, 36) of the pinned draft, the
/// order of ThisBigIntValue and the radix's conversion, `toLocaleString` with arguments, and
/// every method on receivers that are no BigInt and no wrapper.
#[test]
fn radix_argument_and_receivers() {
    let mut cases = Vec::new();
    for expression in [
        "10n.toString(2.5) === '1010'",
        "10n.toString(36.9) === 'a'",
        "10n.toString({ valueOf: function () { return 16; } }) === 'a'",
        "10n.toString('0x10') === 'a'",
        "10n.toString(' 8 ') === '12'",
        "10n.toString([16]) === 'a'",
        "10n.toString(new Number(2)) === '1010'",
        "(-10n).toString(36.9999) === '-a'",
        "35n.toString(36) === 'z'",
        "(-35n).toString(36) === '-z'",
        "(function () { var log = ''; try { BigInt.prototype.toString.call(1, { valueOf: function () { log += 'r'; return 10; } }); } catch (e) { log += e.name; } return log === 'TypeError'; })()",
        "(function () { var n = 0; var r = 10n.toString({ valueOf: function () { n++; return 2; } }); return r === '1010' && n === 1; })()",
        "10n.toLocaleString('de-DE', { style: 'currency' }) === '10'",
        "10n.toLocaleString(16) === '10'",
        "(-1234567n).toLocaleString(undefined, undefined, 1) === '-1234567'",
        "BigInt.prototype.toLocaleString.call(Object(7n), 'x') === '7'",
        "(function () { var n = 0; 10n.toLocaleString({ valueOf: function () { n++; return 2; } }); return n === 0; })()",
    ] {
        cases.push(yes(expression));
    }
    for radix in [
        "-0", "1.9", "null", "true", "37.0001", "-2", "''", "{}", "2 ** 53", "-1e-10",
    ] {
        cases.push(throws(&format!("10n.toString({radix})"), "RangeError"));
    }
    for radix in ["16n", "Object(16n)"] {
        cases.push(throws(&format!("10n.toString({radix})"), "TypeError"));
    }
    for method in ["valueOf", "toString", "toLocaleString"] {
        for receiver in [
            "1",
            "'a'",
            "true",
            "Symbol()",
            "{}",
            "[]",
            "Object(1)",
            "Object('1')",
            "new Proxy(Object(1n), {})",
            "Object.create(BigInt.prototype)",
            "BigInt.prototype",
            "null",
            "undefined",
            "function () {}",
        ] {
            cases.push(throws(
                &format!("BigInt.prototype.{method}.call({receiver})"),
                "TypeError",
            ));
        }
    }
    let cases = thinned(cases, 4);
    run_cases(
        roomy_limits(),
        "",
        &cases,
        !cfg!(feature = "collect-every-safe-point"),
    );
}

/// The wrapper and the functions across two realms of one agent: a wrapper of realm B read by
/// the methods of realm A, the errors of B's functions made in B, ToObject in B's `Object` and in
/// a sloppy function of B.
#[test]
fn another_realm() {
    let mut agent = agent_with(limits()).unwrap();
    let a = support::host::realm(&mut agent);
    let b = support::host::realm(&mut agent);
    let global_b = support::host::global(&mut agent, &b);
    let check = match support::script::eval(
        &mut agent,
        &a,
        "(function (gB) {\n\
           var out = [];\n\
           var w = gB.Object(1n);\n\
           out.push(Object.getPrototypeOf(w) === gB.BigInt.prototype);\n\
           out.push(BigInt.prototype.valueOf.call(w) === 1n);\n\
           out.push(BigInt.prototype.toString.call(w, 16) === '1');\n\
           out.push(gB.BigInt('7') === 7n);\n\
           out.push(gB.BigInt.asIntN(8, 255n) === -1n);\n\
           try { gB.BigInt.prototype.valueOf.call({}); out.push('no throw'); } catch (e) { out.push(e instanceof gB.TypeError && !(e instanceof TypeError)); }\n\
           try { BigInt.prototype.valueOf.call(new gB.Object()); out.push('no throw'); } catch (e) { out.push(e instanceof TypeError); }\n\
           try { new gB.BigInt(1); out.push('no throw'); } catch (e) { out.push(e instanceof gB.TypeError); }\n\
           try { gB.BigInt(1.5); out.push('no throw'); } catch (e) { out.push(e instanceof gB.RangeError); }\n\
           try { gB.BigInt('x'); out.push('no throw'); } catch (e) { out.push(e instanceof gB.SyntaxError); }\n\
           try { gB.BigInt.prototype.toString.call(1n, 99); out.push('no throw'); } catch (e) { out.push(e instanceof gB.RangeError); }\n\
           out.push(gB.Object.prototype.toString.call(1n) === '[object BigInt]');\n\
           out.push((function () { return Object.getPrototypeOf(this) === BigInt.prototype; }).call(1n));\n\
           var f = gB.eval('(function () { return this; })');\n\
           out.push(Object.getPrototypeOf(f.call(1n)) === gB.BigInt.prototype);\n\
           out.push(gB.BigInt.prototype.valueOf.call(Object(2n)) === 2n);\n\
           return out.join();\n\
         })",
    ) {
        swell::Outcome::Normal(root) => root,
        other => panic!("the check did not answer: {other:?}"),
    };
    let undefined = agent
        .with_cx(&a, |cx| cx.root(swell::Value::Undefined).unwrap())
        .unwrap();
    let outcome = agent.call(&a, &check, &undefined, &[&global_b]).unwrap();
    let outcome = support::script::describe(&mut agent, &a, outcome);
    let expected = vec!["true"; 15].join(",");
    assert_eq!(outcome, normal(&format!("\"{expected}\"")));
}

/// The BigInt object: identity, equality, its own keys and those of the constructor and the
/// prototype, a write to a primitive in either mode, a setter and a method given a primitive
/// `this` in either mode, a wrapper as a key, frozen, without a prototype, and
/// `Object.prototype.toString` without `@@toStringTag`.
#[test]
fn the_wrapper_object() {
    let mut cases = Vec::new();
    for expression in [
        "(Object(1n) == Object(1n)) === false",
        "(function () { var w = Object(1n); return w == w && w === w; })()",
        "Object(1n) instanceof Object",
        "Object.getPrototypeOf(1n) === BigInt.prototype",
        "Object.getOwnPropertyNames(BigInt).sort().join() === 'asIntN,asUintN,length,name,prototype'",
        "Object.getOwnPropertyNames(BigInt.prototype).sort().join() === 'constructor,toLocaleString,toString,valueOf'",
        "Object.getOwnPropertySymbols(BigInt.prototype).length === 1 && Object.getOwnPropertySymbols(BigInt.prototype)[0] === Symbol.toStringTag",
        "Object.getOwnPropertySymbols(BigInt).length === 0",
        "Reflect.ownKeys(Object(1n)).length === 0",
        "Object.getOwnPropertyDescriptor(1n, 'x') === undefined",
        "Object.prototype.hasOwnProperty.call(1n, 'toString') === false",
        "Object.isExtensible(Object(1n))",
        "(function () { var w = Object.freeze(Object(2n)); return Object.isFrozen(w) && w.valueOf() === 2n; })()",
        "(function () { var m = new WeakMap(), w = Object(1n); m.set(w, 5); return m.get(w) === 5 && !m.has(Object(1n)); })()",
        "new Set([Object(1n), Object(1n)]).size === 2",
        "(function () { var w = Object(3n); var s = new Set([w, w]); return s.size === 1 && s.has(w); })()",
        "(function () { var w = Object(1n); Object.setPrototypeOf(w, null); return BigInt.prototype.valueOf.call(w) === 1n && Object.prototype.toString.call(w) === '[object Object]'; })()",
        "(function () { var w = Object(1n); w.x = 5; return w.x === 5 && Object.keys(w).join() === 'x'; })()",
        "Object.prototype.valueOf.call(1n) instanceof BigInt",
        "typeof Object.prototype.valueOf.call(1n) === 'object'",
        "Object.prototype.toLocaleString.call(12n) === '12'",
        "Function.prototype.call.call(BigInt.prototype.valueOf, 3n) === 3n",
        "Array.isArray(Object(1n)) === false",
        "Error.isError(Object(1n)) === false",
        "Array.prototype.join.call(Object(1n)) === ''",
        "Object(1n).constructor === BigInt",
        "1n.toString === BigInt.prototype.toString",
        "Object(1n).toString(16) === '1'",
        "(function () { var w = Object(1n); return Object.is(w.valueOf(), 1n) && !Object.is(w, Object(1n)); })()",
        "(function () { var o = Object(5n); return Object(o) === o; })()",
        "[1n].includes(1n) && [1n].indexOf(1n) === 0",
        "new Set([1n, 1n]).size === 1",
        "new Map([[1n, 'a']]).get(1n) === 'a'",
        "(function () { 'use strict'; try { 1n.x = 1; return 'no throw'; } catch (e) { return e instanceof TypeError; } })()",
        "(function () { 'use strict'; BigInt.prototype.strictKind = function () { return typeof this; }; var r = 1n.strictKind(); delete BigInt.prototype.strictKind; return r === 'bigint'; })()",
        "(function () { 'use strict'; var got; Object.defineProperty(BigInt.prototype, 'setterKind', { set: function (v) { got = typeof this + v; }, configurable: true }); 1n.setterKind = 2; delete BigInt.prototype.setterKind; return got === 'bigint2'; })()",
        "(function () { delete BigInt.prototype[Symbol.toStringTag]; return Object.prototype.toString.call(1n) === '[object Object]'; })()",
    ] {
        cases.push(yes(expression));
    }
    run_cases(
        roomy_limits(),
        "",
        &cases,
        !cfg!(feature = "collect-every-safe-point"),
    );
    // Sloppy code only: a write to a primitive is dropped, `this` is the wrapper.
    let sloppy = vec![
        yes("(function () { 1n.x = 1; return 1n.x === undefined; })()"),
        yes(
            "(function () { BigInt.prototype.sloppyKind = function () { return typeof this; }; var r = 1n.sloppyKind(); delete BigInt.prototype.sloppyKind; return r === 'object'; })()",
        ),
        yes(
            "(function () { var got; Object.defineProperty(BigInt.prototype, 'setterKind', { set: function (v) { got = typeof this + v; }, configurable: true }); 1n.setterKind = 2; delete BigInt.prototype.setterKind; return got === 'object2'; })()",
        ),
    ];
    run_cases(roomy_limits(), "", &sloppy, false);
}

/// `bigint_bits` at 0, 1, 64 and 1,000 for each conversion, at the edge of the lower bound and of
/// the exact length: a value whose lower bound passes the check but whose length does not (a
/// decimal or octal String, a binary String of 65 bits, `asIntN` and `asUintN` of a long literal
/// in more bits than the limit) is a RangeError, not a BigInt longer than the limit.
#[test]
fn bigint_bits_at_its_edges() {
    let names = |cases: Vec<Want>| -> Vec<Want> {
        cases
            .into_iter()
            .map(|case| match case {
                Want::Throws(expression, "RangeError") => Want::True(format!(
                    "(function () {{ try {{ {expression}; return 'no throw'; }} catch (e) {{ return e instanceof RangeError && e.message.indexOf('bigint_bits') >= 0 || e.name + ': ' + e.message; }} }})()"
                )),
                other => other,
            })
            .collect()
    };
    let zero = vec![
        yes("BigInt(0) === 0n"),
        yes("BigInt(-0) === 0n"),
        yes("BigInt('0x0') === 0n"),
        yes("BigInt('-0') === 0n"),
        yes("BigInt(false) === 0n"),
        yes("BigInt.asIntN(0, 5n) === 0n"),
        yes("BigInt.asUintN(64, 0n) === 0n"),
        yes("BigInt.asIntN(64, 0n) === 0n"),
        yes("BigInt.asUintN(64, 18446744073709551616n) === 0n"),
        yes("5n.toString(2) === '101'"),
        throws("BigInt(1)", "RangeError"),
        throws("BigInt(-1)", "RangeError"),
        throws("BigInt('1')", "RangeError"),
        throws("BigInt('0b1')", "RangeError"),
        throws("BigInt(true)", "RangeError"),
        throws("BigInt.asUintN(1, 1n)", "RangeError"),
        throws("BigInt.asIntN(1, 1n)", "RangeError"),
    ];
    run_cases(with_bits(0), "", &names(zero), false);
    let one = vec![
        yes("BigInt(1) === 1n"),
        yes("BigInt(-1) === -1n"),
        yes("BigInt('-1') === -1n"),
        yes("BigInt(true) === 1n"),
        yes("BigInt.asIntN(2, 1n) === 1n"),
        yes("BigInt.asUintN(1, -1n) === 1n"),
        yes("BigInt.asIntN(1, 1n) === -1n"),
        yes("BigInt.asIntN(2, 3n) === -1n"),
        yes("BigInt.asUintN(1, 3n) === 1n"),
        throws("BigInt(2)", "RangeError"),
        throws("BigInt(-2)", "RangeError"),
        throws("BigInt('2')", "RangeError"),
        throws("BigInt('0b10')", "RangeError"),
        throws("BigInt.asIntN(2, 2n)", "RangeError"),
        throws("BigInt.asUintN(2, 3n)", "RangeError"),
        throws("BigInt.asUintN(2, -1n)", "RangeError"),
        throws("BigInt.asUintN(2 ** 40, -1n)", "RangeError"),
    ];
    run_cases(with_bits(1), "", &names(one), false);
    // Long literals (a literal is not limited) for asIntN and asUintN in more bits than 64.
    let top = RefMag::pow2(199);
    let x1 = RefInt::new(false, top.add(&RefMag::pow2(98)).add_small(1));
    let x2 = RefInt::new(false, top.add(&RefMag::pow2(99)).add_small(3));
    let x3 = RefInt::new(false, top.add(&RefMag::pow2(64)));
    let x4 = RefInt::new(false, RefMag::pow2(150).add_small(5));
    let x5 = RefInt::new(false, top.add(&RefMag::from_u64(u64::MAX - 6)));
    let sixty_four = vec![
        yes("BigInt('10000000000000000000') === 10000000000000000000n"),
        yes("BigInt('0xffffffffffffffff') === 18446744073709551615n"),
        yes("BigInt(18446744073709549568) === 18446744073709549568n"),
        yes("BigInt.asUintN(64, -1n) === 18446744073709551615n"),
        yes("BigInt.asIntN(64, 9223372036854775808n) === -9223372036854775808n"),
        yes(&format!("BigInt.asUintN(100, {}) === 5n", x4.literal())),
        yes(&format!(
            "BigInt.asUintN(64, {}) === {}",
            x5.literal(),
            x5.as_uint_n(64).literal()
        )),
        yes(&format!(
            "BigInt.asIntN(64, {}) === {}",
            x5.literal(),
            x5.as_int_n(64).literal()
        )),
        yes("BigInt.asIntN(2 ** 40, 5n) === 5n"),
        throws("BigInt('18446744073709551616')", "RangeError"),
        throws("BigInt('-18446744073709551616')", "RangeError"),
        throws("BigInt('0x10000000000000000')", "RangeError"),
        throws("BigInt('0o2' + '0'.repeat(21))", "RangeError"),
        throws("BigInt('0b1' + '0'.repeat(64))", "RangeError"),
        throws("BigInt(18446744073709551616)", "RangeError"),
        throws(
            &format!("BigInt.asIntN(100, {})", x1.literal()),
            "RangeError",
        ),
        throws(
            &format!("BigInt.asIntN(100, {})", x2.literal()),
            "RangeError",
        ),
        throws(
            &format!("BigInt.asIntN(65, {})", x3.literal()),
            "RangeError",
        ),
        throws(
            &format!("BigInt.asUintN(65, {})", x3.literal()),
            "RangeError",
        ),
        throws(
            &format!("BigInt.asUintN(100, {})", x2.literal()),
            "RangeError",
        ),
    ];
    run_cases(with_bits(64), "", &names(sixty_four), false);
    let thousand = vec![
        yes(&format!(
            "BigInt('1' + '0'.repeat(301)) === 1{}n",
            "0".repeat(301)
        )),
        throws("BigInt('1' + '0'.repeat(302))", "RangeError"),
        throws("BigInt('-1' + '0'.repeat(302))", "RangeError"),
    ];
    run_cases(with_bits(1_000), "", &names(thousand), false);
}

/// `string_length` at its edge in radix 2, 10 and 16: a text of exactly `string_length` code
/// units is made; one unit more (a digit or the sign) is a RangeError.
#[test]
fn string_length_at_its_edge() {
    let short = Limits {
        string_length: 1_000,
        ..roomy_limits()
    };
    let p2 = RefInt::new(false, RefMag::pow2(999));
    let p2_more = RefInt::new(false, RefMag::pow2(1000));
    let p10 = RefInt::new(false, RefMag::pow(10, 999));
    let p16 = RefInt::new(false, RefMag::pow(16, 999));
    let p16_more = RefInt::new(false, RefMag::pow(16, 1000));
    let negative = |value: &RefInt| RefInt::new(true, value.mag.clone()).literal();
    let cases = vec![
        yes(&format!("{}.toString(2).length === 1000", p2.literal())),
        throws(&format!("{}.toString(2)", negative(&p2)), "RangeError"),
        throws(&format!("{}.toString(2)", p2_more.literal()), "RangeError"),
        yes(&format!("{}.toString(10).length === 1000", p10.literal())),
        yes(&format!("{}.toString().length === 1000", p10.literal())),
        throws(&format!("{}.toString()", negative(&p10)), "RangeError"),
        throws(
            &format!("{}.toLocaleString()", negative(&p10)),
            "RangeError",
        ),
        yes(&format!("{}.toString(16).length === 1000", p16.literal())),
        throws(&format!("{}.toString(16)", negative(&p16)), "RangeError"),
        throws(
            &format!("{}.toString(16)", p16_more.literal()),
            "RangeError",
        ),
    ];
    run_cases(short, "", &cases, false);
}

/// An entry of `steps` steps refused at fewer steps, at several places, in StringToBigInt,
/// NumberToBigInt, `asUintN` and `toString` in radix 2, 10 and 36: `Terminated(StepBudget)`,
/// the heap after a collection reads the same after a second refusal, and the agent runs the next
/// entry; with the steps it needs it answers.
#[test]
fn refused_steps_leave_the_agent_usable() {
    let literal = format!("0x{}n", "f".repeat(1024));
    let radix36 = RefMag::trimmed(vec![u32::MAX; 128])
        .to_radix(36)
        .len()
        .to_string();
    let entries: Vec<(String, &str, &str)> = vec![
        (
            "var s = '9'.repeat(2000); 1".to_string(),
            "typeof BigInt(s)",
            "\"bigint\"",
        ),
        (
            "var n = 2 ** 60; 1".to_string(),
            "typeof BigInt(n)",
            "\"bigint\"",
        ),
        (
            "var m = -1n; 1".to_string(),
            "typeof BigInt.asUintN(4096, m)",
            "\"bigint\"",
        ),
        (
            format!("var a = {literal}; 1"),
            "a.toString(36).length",
            radix36.as_str(),
        ),
        (
            format!("var a = {literal}; 1"),
            "a.toString(10).length",
            "1234",
        ),
        (
            format!("var a = {literal}; 1"),
            "a.toString(2).length",
            "4096",
        ),
    ];
    let entries = if cfg!(feature = "collect-every-safe-point") {
        entries.into_iter().step_by(3).collect()
    } else {
        entries
    };
    for (setup, entry, expected) in &entries {
        let (mut agent, realm) = agent_and_realm(limits());
        let (outcome, setup_steps) = entry_steps(&mut agent, &realm, setup);
        assert_eq!(outcome, normal("1"));
        let steps = steps_of(&mut agent, &realm, entry, expected);
        println!("{entry}: {steps} steps, the setup {setup_steps}");
        for short in [steps - 1, steps - 3, steps / 2]
            .into_iter()
            .filter(|&short| short > setup_steps + 1)
        {
            let tight = Limits {
                steps_per_entry: short,
                ..limits()
            };
            let (mut agent, realm) = agent_and_realm(tight);
            assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"), "{setup}");
            let script = support::script::parse(&mut agent, &realm, entry);
            let mut readings = Vec::new();
            for _ in 0..2 {
                let outcome = agent.evaluate_script(&script).unwrap();
                assert!(
                    matches!(outcome, swell::Outcome::Terminated(Termination::StepBudget)),
                    "{entry} at {short} of {steps} steps: {outcome:?}"
                );
                assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
                readings.push(agent.heap_bytes().unwrap());
            }
            assert_eq!(readings[0], readings[1], "{entry} at {short} steps");
            assert_eq!(
                eval_text(&mut agent, &realm, "1 + 1"),
                normal("2"),
                "{entry}"
            );
        }
        let exact = Limits {
            steps_per_entry: steps,
            ..limits()
        };
        let (mut agent, realm) = agent_and_realm(exact);
        assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
        assert_eq!(
            eval_text(&mut agent, &realm, entry),
            normal(expected),
            "{entry} at {steps}"
        );
    }
}

/// A temporary refused at the memory budget (as `a_temporary_is_held` places it): the entry
/// ends in `Terminated(MemoryBudget)`, a second run reads the same `heap_bytes()` after a
/// collection, and the agent runs the next entry. For `toString` in radix 7 and StringToBigInt
/// (with a collection at every safe point `toString` alone, for the time).
#[test]
fn refused_memory_leaves_the_agent_usable() {
    let hex = "f".repeat(3_000 * 16);
    let cases: Vec<(String, &str, u64)> = vec![
        (
            format!("var a = 0x{hex}n, b = null, fill = null; 1"),
            "a.toString(7)",
            held_bytes(to_radix_cost(3_000, 7)),
        ),
        (
            format!(
                "var a = 0x{hex}n, b = null, fill = null, s = null; s = '0x' + a.toString(16); 1"
            ),
            "BigInt(s)",
            held_bytes(from_radix_digits_cost(3_000 * 16, 16)),
        ),
    ];
    let cases: Vec<(String, &str, u64)> = if cfg!(feature = "collect-every-safe-point") {
        cases.into_iter().take(1).collect()
    } else {
        cases
    };
    let filler = "fill = []; for (var j = 0; j < 20; j++) fill.push('x'.repeat(50000)); 1";
    for (setup, operation, temporary) in &cases {
        let assignment = format!("b = {operation}; 1");
        let roomy = Limits {
            steps_per_entry: 1 << 26,
            ..limits()
        };
        let (mut agent, realm) = agent_and_realm(roomy);
        assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
        agent.collect().unwrap();
        assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
        agent.collect().unwrap();
        let script = support::script::parse(&mut agent, &realm, &assignment);
        let before = agent.heap_bytes().unwrap();
        let outcome = agent.evaluate_script(&script).unwrap();
        assert!(matches!(outcome, swell::Outcome::Normal(_)), "{outcome:?}");
        let record = agent.heap_bytes().unwrap() - before;
        let tight = Limits {
            memory_bytes: before + record + temporary / 2,
            ..roomy
        };
        let (mut agent, realm) = agent_and_realm(tight);
        assert_eq!(
            eval_text(&mut agent, &realm, setup),
            normal("1"),
            "{operation}: setup"
        );
        agent.collect().unwrap();
        let after_setup = agent.heap_bytes().unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, filler),
            normal("1"),
            "{operation}: filler, budget {}, before {before}, record {record}, after the setup {after_setup}",
            tight.memory_bytes
        );
        agent.collect().unwrap();
        let script = support::script::parse(&mut agent, &realm, &assignment);
        let mut readings = Vec::new();
        for _ in 0..2 {
            let outcome = agent.evaluate_script(&script).unwrap();
            assert!(
                matches!(
                    outcome,
                    swell::Outcome::Terminated(Termination::MemoryBudget)
                ),
                "{operation}: {outcome:?}"
            );
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            readings.push(agent.heap_bytes().unwrap());
        }
        println!("{operation}: record {record}, temporary {temporary}, readings {readings:?}");
        assert_eq!(readings[0], readings[1], "{operation}");
        assert_eq!(
            eval_text(&mut agent, &realm, "typeof b"),
            normal("\"object\""),
            "{operation}"
        );
    }
}

/// The temporary of StringToBigInt (`from_radix_digits_cost`, held through `bigint_charge`) is
/// held while the digits are converted, beside the copy of the String's code units: a budget
/// that holds the larger of the copy and the record and half the temporary above the reading
/// before the entry ends it in `Terminated(MemoryBudget)`; without the temporary's bytes it
/// would answer.
#[test]
fn the_temporary_of_string_to_bigint_is_held() {
    let hex = "f".repeat(3_000 * 16);
    let setup = format!(
        "var a = 0x{hex}n, b = null, fill = null, s = null; s = '0x' + a.toString(16); a = null; 1"
    );
    let filler = "fill = []; for (var j = 0; j < 20; j++) fill.push('x'.repeat(50000)); 1";
    let temporary = held_bytes(from_radix_digits_cost(3_000 * 16, 16));
    let units = 2 * (3_000 * 16 + 2) as u64;
    let roomy = Limits {
        steps_per_entry: 1 << 26,
        ..limits()
    };
    let (mut agent, realm) = agent_and_realm(roomy);
    assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
    agent.collect().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
    agent.collect().unwrap();
    let script = support::script::parse(&mut agent, &realm, "b = BigInt(s); 1");
    let before = agent.heap_bytes().unwrap();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(matches!(outcome, swell::Outcome::Normal(_)), "{outcome:?}");
    let record = agent.heap_bytes().unwrap() - before;
    let tight = Limits {
        memory_bytes: before + units.max(record) + temporary / 2,
        ..roomy
    };
    println!("before {before}, record {record}, units {units}, temporary {temporary}");
    let (mut agent, realm) = agent_and_realm(tight);
    assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
    agent.collect().unwrap();
    assert_eq!(eval_text(&mut agent, &realm, filler), normal("1"));
    agent.collect().unwrap();
    let script = support::script::parse(&mut agent, &realm, "b = BigInt(s); 1");
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(
        matches!(
            outcome,
            swell::Outcome::Terminated(Termination::MemoryBudget)
        ),
        "{outcome:?}"
    );
}

/// 12,000 conversions (3 runs of 1,000 rounds of StringToBigInt, `asUintN`, `toString` in radix
/// 7 and ToObject; 10 rounds with a collection at every safe point) leave nothing charged: after
/// a collection `live_bytes()` and `heap_bytes()` read the same after the second and the third
/// run (the first grows the arenas, whose room `heap_bytes()` keeps).
#[test]
fn conversions_leave_nothing_charged() {
    let rounds = if cfg!(feature = "collect-every-safe-point") {
        10
    } else {
        1_000
    };
    let (mut agent, realm) = agent_and_realm(roomy_limits());
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var s = '123456789012345678901234567890', x, y, z, w; 1"
        ),
        normal("1")
    );
    let script = support::script::parse(
        &mut agent,
        &realm,
        &format!(
            "for (var i = 0; i < {rounds}; i++) {{ x = BigInt(s); y = BigInt.asUintN(200, -x); z = y.toString(7); w = Object(y); }} typeof w.valueOf()"
        ),
    );
    let mut readings = Vec::new();
    for _ in 0..3 {
        let outcome = agent.evaluate_script(&script).unwrap();
        assert_eq!(
            support::script::describe(&mut agent, &realm, outcome),
            normal("\"bigint\"")
        );
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        readings.push((agent.live_bytes().unwrap(), agent.heap_bytes().unwrap()));
    }
    println!("live and heap bytes after each run: {readings:?}");
    assert_eq!(readings[1], readings[2]);
}

/// Conversions across collections (with a collection at every safe point, a collection at each
/// of them): `BigInt` of an object whose `valueOf` allocates, `asIntN` of two such objects, a
/// wrapper whose only holder is the `this` of a running method, a wrapper kept across
/// allocations, and `toString` of a fresh BigInt that nothing holds.
#[test]
fn conversions_across_collections() {
    let collect = cfg!(feature = "collect-every-safe-point");
    let (n, allocations) = if collect { (10, 30) } else { (50, 1_000) };
    let fresh = RefInt::new(false, RefMag::trimmed(vec![u32::MAX; 25]));
    let negative = RefInt::new(true, RefMag::pow(10, 60).sub_small(1));
    let allocate = format!("var a = []; for (var i = 0; i < {n}; i++) a.push({{ i: i }});");
    let cases = vec![
        yes(&format!(
            "BigInt({{ valueOf: function () {{ {allocate} return '0x' + 'f'.repeat(40); }} }}) === 0x{}n",
            "f".repeat(40)
        )),
        yes(&format!(
            "BigInt.asIntN({{ valueOf: function () {{ {allocate} return 64; }} }}, {{ valueOf: function () {{ {allocate} return BigInt.asUintN(65, -1n); }} }}) === -1n"
        )),
        yes(&format!(
            "(function () {{ var w = Object(BigInt('0x' + 'e'.repeat(64))); var junk = []; for (var i = 0; i < {allocations}; i++) junk.push({{ i: i }}); junk = null; return w.valueOf() === 0x{}n; }})()",
            "e".repeat(64)
        )),
        yes(&format!(
            "BigInt('0x' + 'f'.repeat(200)).toString(36) === '{}'",
            fresh.text(36)
        )),
        yes(&format!(
            "BigInt.asUintN(300, BigInt('-' + '9'.repeat(60))).toString(16) === '{}'",
            negative.as_uint_n(300).text(16)
        )),
        yes("Object(BigInt('0x' + 'c'.repeat(100))).toString(16) === 'c'.repeat(100)"),
        yes(&format!(
            "Object(BigInt('0x' + 'd'.repeat(64))).toString({{ valueOf: function () {{ {allocate} return 16; }} }}) === 'd'.repeat(64)"
        )),
        yes(&format!(
            "BigInt.prototype.toString.call(BigInt.asUintN(300, -1n), {{ valueOf: function () {{ {allocate} return 2; }} }}) === '1'.repeat(300)"
        )),
        yes(&format!(
            "(function () {{ BigInt.prototype.method = function () {{ {allocate} return BigInt.prototype.valueOf.call(this) === 12345678901234567890123456789n && typeof this === 'object'; }}; var r = 12345678901234567890123456789n.method(); delete BigInt.prototype.method; return r; }})()"
        )),
    ];
    run_cases(roomy_limits(), "", &cases, false);
}

// Every way a function of the group is entered from part e of `run_builtin`, and the halving
// of `least_room` against a scan of the rooms around its answer.

/// Each function of the group through a call, `new`, `Reflect.construct` with another
/// `newTarget`, `Function.prototype.call` and `apply`, `Reflect.apply`, a bound function, a
/// getter, and a property read in another realm and called from this one: the answers of the
/// specification.
#[test]
fn every_way_of_entering_a_function_of_the_group() {
    let mut cases = Vec::new();
    for expression in [
        "BigInt(1) === 1n",
        "BigInt.call(undefined, 2) === 2n",
        "BigInt.call({}, '3') === 3n",
        "BigInt.apply(null, [4]) === 4n",
        "Reflect.apply(BigInt, null, [true]) === 1n",
        "BigInt.bind(null, 5)() === 5n",
        "BigInt.bind(null)(6) === 6n",
        "Function.prototype.call.call(BigInt, null, 7) === 7n",
        "Function.prototype.apply.call(BigInt, null, ['0x8']) === 8n",
        "(function () { class C extends BigInt {} try { new C(1); return 'no throw'; } catch (e) { return e instanceof TypeError; } })()",
        "(function () { var log = ''; try { new BigInt({ valueOf: function () { log += 'v'; return 1; } }); } catch (e) { log += e.name; } return log === 'TypeError'; })()",
        "(function () { var touched = false; var p = new Proxy(function () {}, { get: function (t, k) { touched = true; return t[k]; } }); try { Reflect.construct(BigInt, [1], p); return 'no throw'; } catch (e) { return e instanceof TypeError && !touched; } })()",
        "BigInt.asIntN(8, 255n) === -1n",
        "BigInt.asIntN.call(null, 8, 255n) === -1n",
        "BigInt.asIntN.apply(undefined, [8, 128n]) === -128n",
        "Reflect.apply(BigInt.asIntN, 1n, [8, 128n]) === -128n",
        "BigInt.asIntN.bind(null, 8)(255n) === -1n",
        "BigInt.asIntN.bind(null, 8, 127n)() === 127n",
        "Function.prototype.apply.call(BigInt.asIntN, null, [4, 15n]) === -1n",
        "BigInt.asUintN(8, -1n) === 255n",
        "BigInt.asUintN.call('x', 1, 3n) === 1n",
        "BigInt.asUintN.apply(null, [8, -1n]) === 255n",
        "Reflect.apply(BigInt.asUintN, undefined, [65, -1n]) === 36893488147419103231n",
        "BigInt.asUintN.bind(null, 8)(-2n) === 254n",
        "Function.prototype.call.call(BigInt.asUintN, null, 3, 9n) === 1n",
        "BigInt.prototype.toString.call(255n, 16) === 'ff'",
        "BigInt.prototype.toString.call(Object(255n), 2) === '11111111'",
        "BigInt.prototype.toString.apply(255n, [36]) === '73'",
        "BigInt.prototype.toString.apply(255n) === '255'",
        "BigInt.prototype.toString.apply(255n, [undefined]) === '255'",
        "BigInt.prototype.toString.call(255n, undefined) === '255'",
        "255n.toString(undefined) === '255'",
        "255n.toString(void 0, 16) === '255'",
        "Reflect.apply(BigInt.prototype.toString, -255n, [16]) === '-ff'",
        "BigInt.prototype.toString.bind(255n)(16) === 'ff'",
        "BigInt.prototype.toString.bind(255n, 16)() === 'ff'",
        "BigInt.prototype.toString.bind(Object(255n))() === '255'",
        "Function.prototype.call.call(BigInt.prototype.toString, 10n, 2) === '1010'",
        "BigInt.prototype.toLocaleString.call(255n) === '255'",
        "BigInt.prototype.toLocaleString.apply(Object(-3n), ['en', {}]) === '-3'",
        "BigInt.prototype.toLocaleString.bind(12n)() === '12'",
        "Reflect.apply(BigInt.prototype.toLocaleString, 4n, []) === '4'",
        "BigInt.prototype.valueOf.call(5n) === 5n",
        "BigInt.prototype.valueOf.call(Object(5n)) === 5n",
        "BigInt.prototype.valueOf.apply(Object(6n)) === 6n",
        "Reflect.apply(BigInt.prototype.valueOf, 7n, []) === 7n",
        "BigInt.prototype.valueOf.bind(Object(8n))() === 8n",
        "(function () { var w = Object(9n); Object.defineProperty(w, 'v', { get: BigInt.prototype.valueOf }); return w.v === 9n; })()",
        "(function () { Object.defineProperty(BigInt.prototype, 'asText', { get: BigInt.prototype.toString, configurable: true }); var r = 10n.asText; delete BigInt.prototype.asText; return r === '10'; })()",
        "(function () { var o = Object.defineProperty({}, 'v', { get: BigInt.prototype.valueOf }); try { o.v; return 'no throw'; } catch (e) { return e instanceof TypeError; } })()",
    ] {
        cases.push(yes(expression));
    }
    for expression in [
        "new BigInt(1)",
        "new BigInt()",
        "Reflect.construct(BigInt, [1], Object)",
        "Reflect.construct(BigInt, [1])",
        "Reflect.construct(BigInt, [1], function () {})",
        "new (BigInt.bind(null))(1)",
        "Reflect.construct(BigInt.bind(null, 1), [])",
        "BigInt.apply(null, [])",
        "new BigInt.asIntN(8, 1n)",
        "Reflect.construct(BigInt.asIntN, [8, 1n], Object)",
        "new (BigInt.asIntN.bind(null, 8))(1n)",
        "new BigInt.asUintN(8, 1n)",
        "Reflect.construct(BigInt.asUintN, [8, 1n], Object)",
        "new BigInt.prototype.toString()",
        "Reflect.construct(BigInt.prototype.toString, [], Object)",
        "BigInt.prototype.toString.bind(1)()",
        "BigInt.prototype.toString.call()",
        "new BigInt.prototype.toLocaleString()",
        "Reflect.construct(BigInt.prototype.toLocaleString, [], Object)",
        "BigInt.prototype.toLocaleString.bind('1')()",
        "new BigInt.prototype.valueOf()",
        "Reflect.construct(BigInt.prototype.valueOf, [], Object)",
        "BigInt.prototype.valueOf.bind({})()",
        "BigInt.asIntN.apply(null, [8, 1])",
    ] {
        cases.push(throws(expression, "TypeError"));
    }
    cases.push(throws(
        "BigInt.prototype.toString.call(255n, 1)",
        "RangeError",
    ));
    cases.push(throws("BigInt.call(null, 1.5)", "RangeError"));
    cases.push(throws("BigInt.bind(null, 0.5)()", "RangeError"));
    let cases = thinned(cases, 2);
    run_cases(
        roomy_limits(),
        "",
        &cases,
        !cfg!(feature = "collect-every-safe-point"),
    );

    // Each function read from realm B as a property and called from realm A.
    let mut agent = agent_with(limits()).unwrap();
    let a = support::host::realm(&mut agent);
    let b = support::host::realm(&mut agent);
    let global_b = support::host::global(&mut agent, &b);
    let checks = [
        "(function () { var f = gB.BigInt; return f(1) === 1n; })()",
        "(function () { var f = gB.BigInt; return f.call(null, '0x10') === 16n && f.bind(null, 2)() === 2n; })()",
        "(function () { var g = gB.BigInt.asIntN; return g(8, 255n) === -1n && g.apply(null, [8, 128n]) === -128n; })()",
        "(function () { var g = gB.BigInt.asUintN; return g.call(null, 8, -1n) === 255n && g.bind(null, 1)(3n) === 1n; })()",
        "(function () { var t = gB.BigInt.prototype.toString; return t.call(255n, 16) === 'ff' && t.call(Object(255n), 16) === 'ff' && t.call(255n, undefined) === '255'; })()",
        "(function () { var v = gB.BigInt.prototype.valueOf; return v.call(Object(3n)) === 3n && v.call(3n) === 3n; })()",
        "(function () { var l = gB.BigInt.prototype.toLocaleString; return l.call(Object(4n)) === '4' && l.bind(5n)() === '5'; })()",
        "(function () { var w = gB.Object(5n); return Function.prototype.call.call(BigInt.prototype.valueOf, w) === 5n && BigInt.prototype.toString.apply(w, [2]) === '101'; })()",
        "(function () { try { Reflect.construct(gB.BigInt, [1], Object); return 'no throw'; } catch (e) { return e instanceof gB.TypeError && !(e instanceof TypeError); } })()",
        "(function () { try { new (gB.BigInt.bind(null))(1); return 'no throw'; } catch (e) { return e instanceof gB.TypeError; } })()",
        "(function () { try { gB.Reflect.construct(BigInt, [1], gB.Object); return 'no throw'; } catch (e) { return e instanceof TypeError && !(e instanceof gB.TypeError); } })()",
        "(function () { var t = gB.BigInt.prototype.toString; try { t.call(1); return 'no throw'; } catch (e) { return e instanceof gB.TypeError; } })()",
        "(function () { var f = gB.BigInt; try { f.call(null, 1.5); return 'no throw'; } catch (e) { return e instanceof gB.RangeError; } })()",
        "(function () { try { new gB.BigInt.asIntN(8, 1n); return 'no throw'; } catch (e) { return e.name === 'TypeError'; } })()",
    ];
    let source = format!(
        "(function (gB) {{ return [{}].join(); }})",
        checks.join(",\n")
    );
    let check = match support::script::eval(&mut agent, &a, &source) {
        swell::Outcome::Normal(root) => root,
        other => panic!("the check did not answer: {other:?}"),
    };
    let undefined = agent
        .with_cx(&a, |cx| cx.root(swell::Value::Undefined).unwrap())
        .unwrap();
    let outcome = agent.call(&a, &check, &undefined, &[&global_b]).unwrap();
    let outcome = support::script::describe(&mut agent, &a, outcome);
    let expected = vec!["true"; checks.len()].join(",");
    assert_eq!(outcome, normal(&format!("\"{expected}\"")));
}

/// `least_room` answers the least room only if a run answers in every room from it up and in
/// none below it: the 16 rooms on either side of the least room of `BigInt(1)` and
/// `BigInt(true)` and every 16th room below it, in one agent, and the 8 rooms on either side of
/// the String's least room of `string_to_bigint_holds_its_temporary_until_the_record_is_made`
/// and every 128th room below it, each in a fresh agent. (Read once with every room from 0 to
/// 64 past the edge, and 64 rooms on either side for the String: the same answer.)
#[test]
fn least_room_is_a_threshold() {
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(
        eval_text(&mut agent, &realm, "var n = 1, t = true, b = null; 1"),
        normal("1")
    );
    let memory = limits().memory_bytes;
    for text in ["b = BigInt(n); 1", "b = BigInt(t); 1"] {
        let script = support::script::parse(&mut agent, &realm, text);
        let least = least_room(&mut agent, &realm, memory, &script);
        let mut wrong = Vec::new();
        for room in (0..least)
            .step_by(16)
            .chain(least.saturating_sub(16)..=least + 16)
        {
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            if answers_in(&mut agent, &realm, memory, &script, room) != (room >= least) {
                wrong.push(room);
            }
        }
        println!("{text}: least room {least}");
        assert_eq!(wrong, Vec::<u64>::new(), "{text}: least room {least}");
    }
    // The fresh agents of the String with a collection at every safe point are over the time.
    if cfg!(feature = "collect-every-safe-point") {
        return;
    }
    let string = "var s = '0x' + 'f'.repeat(256), b = null; 1";
    // Only the start of the halving: the scan below checks the answer it finds on both sides.
    let (mut low, mut high) = (0u64, 1u64 << 13);
    while low + 1 < high {
        let middle = (low + high) / 2;
        if fresh_bigint_of(string, Some(middle)).0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    let wrong: Vec<u64> = (high.saturating_sub(8)..=high + 8)
        .chain((0..high).step_by(128))
        .filter(|&room| fresh_bigint_of(string, Some(room)).0 != (room >= high))
        .collect();
    println!("the String: least room {high}");
    assert_eq!(wrong, Vec::<u64>::new(), "the String: least room {high}");
}

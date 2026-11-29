//! The BigInt operators (ECMA-262 6.1.6.2, `#sec-ecmascript-language-types-bigint-type`;
//! `docs/design/engine.md`, decisions 3, 4 and 6; `docs/design/host-interface.md`, decision 3,
//! `bigint_bits`): the binary operators through ApplyStringOrNumericBinaryOperator
//! (`#sec-applystringornumericbinaryoperator`, steps 4 to 8: a TypeError for a BigInt beside a
//! Number, the BigInt operation of Table 2 otherwise), `~` (`#sec-numeric-types-bigint-bitwiseNOT`),
//! `++` and `--` (BigInt::add of 1n) and the compound assignments; and the limit and the charges
//! of an operation, in the order the engine keeps for a String it builds: the lower bound of the
//! result's bit length against `bigint_bits` (a RangeError), then its steps, then its memory,
//! all before it computes; the result's exact length against `bigint_bits` after. Run also with
//! the feature `collect-every-safe-point`.
#![cfg(test)]

use std::cell::Cell;

use crate::support;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, describe, eval, eval_text, run, run_both};
use swell::{Completion, Cx, HostCall, InterruptHandle, Limits, Termination, Value};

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

/// Each source of `cases` answers its String in sloppy and strict mode.
fn strings(cases: &[(&str, &str)]) {
    for &(source, expected) in cases {
        both(source, Outcome::Normal(format!("\"{expected}\"")));
    }
}

/// The test limits with `bigint_bits` set to `bits`.
fn with_bits(bits: u64) -> Limits {
    Limits {
        bigint_bits: bits,
        ..limits()
    }
}

/// The outcome of the script `source` in `realm` and the steps its entry spent, read before
/// the outcome is described: describing a value is an entry of its own, which starts the count
/// again.
fn with_steps(
    agent: &mut swell::Agent<TestHost>,
    realm: &swell::Realm,
    source: &str,
) -> (Outcome, u64) {
    let outcome = eval(agent, realm, source);
    let steps = agent.last_entry_steps().unwrap();
    (describe(agent, realm, outcome), steps)
}

/// A hexadecimal literal of `limbs` limbs whose top digit is 1 and every other digit f.
fn hex_literal(limbs: usize) -> String {
    format!("0x1{}n", "f".repeat(limbs * 16 - 1))
}

/// The pairs of [`add_sub_mul_agree_with_numbers_for_small_values`]: 1,000 in the default mode,
/// 25 with a collection at every safe point, where each instruction collects and the 1,000
/// took 32.5 s of wall time on the build node. The 25 are the five edge pairs and the first 20
/// drawn: a wrong sign, carry or operation fails at them as it fails at the 1,000.
const PAIRS: usize = if cfg!(feature = "collect-every-safe-point") {
    25
} else {
    1_000
};

/// BigInt::add, ::subtract and ::multiply agree with the Number operations wherever the Number
/// result is exact: [`PAIRS`] pairs of integers below 2^26 in magnitude (so every product is
/// below 2^52), drawn by a fixed linear congruential generator and written by the test as
/// literals into the source it generates, one call `check(12n, -34n, 12, -34)` each; each BigInt
/// result is compared with the Number result through `String`, and each is a BigInt.
#[test]
fn add_sub_mul_agree_with_numbers_for_small_values() {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        i64::try_from((state >> 33) % (1 << 27)).unwrap() - (1 << 26)
    };
    let mut source = String::from(
        "var bad = [];\n\
         function check(a, b, x, y) {\n\
           if (String(a + b) !== String(x + y) || String(a - b) !== String(x - y) ||\n\
               String(a * b) !== String(x * y) || typeof (a * b) !== \"bigint\" ||\n\
               typeof (a - b) !== \"bigint\")\n\
             bad.push(String(a) + \",\" + String(b));\n\
         }\n",
    );
    let edges = [
        (0, 0),
        (0, -5),
        (-7, 0),
        (1, -1),
        (-(1 << 26) + 1, (1 << 26) - 1),
    ];
    for i in 0..PAIRS {
        let (a, b) = edges.get(i).copied().unwrap_or_else(|| (next(), next()));
        source.push_str(&format!("check({a}n, {b}n, {a}, {b});\n"));
    }
    source.push_str("bad.length + \":\" + bad.slice(0, 5).join(\" \")");
    assert_eq!(run(limits(), &source), normal("\"0:\""));
}

/// BigInt::divide truncates toward zero and BigInt::remainder takes the sign of the dividend
/// (`#sec-numeric-types-bigint-divide`, `#sec-numeric-types-bigint-remainder`), for one limb
/// and past it; a zero result is 0n, never a negative zero.
#[test]
fn division_truncates_and_the_remainder_takes_the_dividend_sign() {
    strings(&[
        (
            "[7n / 2n, -7n / 2n, 7n / -2n, -7n / -2n].join()",
            "3,-3,-3,3",
        ),
        (
            "[7n % 2n, -7n % 2n, 7n % -2n, -7n % -2n].join()",
            "1,-1,1,-1",
        ),
        ("[0n / 5n, -1n / 2n, 1n / -2n, 6n / 3n].join()", "0,0,0,2"),
        ("[-4n % 2n, 0n % -3n, 5n % 7n, -5n % 7n].join()", "0,0,5,-5"),
        (
            "String(Object.is(-1n / 2n, 0n) && Object.is(-4n % 2n, 0n))",
            "true",
        ),
        (
            "var x = 2n ** 128n + 5n; [x / 2n ** 64n, x % 2n ** 64n].join()",
            "18446744073709551616,5",
        ),
        (
            "var x = -(2n ** 130n) - 7n; [x / (2n ** 65n), x % (2n ** 65n)].join()",
            "-36893488147419103232,-7",
        ),
        (
            "String(123456789012345678901234567890n / 987654321n)",
            "124999998873437499901",
        ),
        (
            "String(123456789012345678901234567890n % 987654321n)",
            "574845669",
        ),
    ]);
}

/// A zero divisor is a RangeError (6.1.6.2.5 and .6, step 1), whatever the dividend, through
/// the compound assignments too.
#[test]
fn division_and_remainder_by_zero_throw_a_range_error() {
    for source in [
        "1n / 0n",
        "1n % 0n",
        "0n / 0n",
        "0n % 0n",
        "-5n % 0n",
        "(2n ** 200n) / 0n",
        "var x = 3n; x /= 0n",
        "var x = 3n; x %= 0n",
    ] {
        both(source, throw("RangeError"));
    }
    both(
        "try { 1n / 0n; } catch (e) { e.message }",
        normal("\"Division by zero\""),
    );
}

/// BigInt::exponentiate (`#sec-numeric-types-bigint-exponentiate`): `0n ** 0n` is 1n, a
/// negative base keeps its sign for an odd exponent, a negative exponent is a RangeError for
/// every base, and `(-1n) ** (2n ** 64n)` is 1n at a cost of fewer than 1,000 steps for the whole
/// entry: the bounds and the cost of a base of −1, 0 or 1 are small constants whatever the
/// exponent's length.
#[test]
fn exponentiation_rules() {
    strings(&[
        ("[0n ** 0n, 5n ** 0n, 0n ** 7n, 1n ** 9n].join()", "1,1,0,1"),
        ("[(-2n) ** 3n, (-2n) ** 4n, 2n ** 10n].join()", "-8,16,1024"),
        ("String(2n ** 100n)", "1267650600228229401496703205376"),
        ("String(3n ** 2n ** 2n)", "81"),
        ("String((-1n) ** (2n ** 64n + 1n))", "-1"),
    ]);
    for source in [
        "(-2n) ** -1n",
        "0n ** -1n",
        "1n ** -1n",
        "var x = 2n; x **= -3n",
    ] {
        both(source, throw("RangeError"));
    }
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let (outcome, steps) = with_steps(&mut agent, &realm, "String((-1n) ** (2n ** 64n))");
    assert_eq!(outcome, normal("\"1\""));
    println!("(-1n) ** (2n ** 64n): {steps} steps");
    assert!(steps > 0, "{steps} steps");
    assert!(steps < 1_000, "{steps} steps");
}

/// The shifts (`#sec-numeric-types-bigint-leftShift`,
/// `#sec-numeric-types-bigint-signedRightShift`: a negative shift shifts the other way, a right
/// shift rounds toward −∞), `>>>` a TypeError (`#sec-numeric-types-bigint-unsignedRightShift`),
/// and the bitwise operators on the infinite two's complement (`#sec-bigintbitwiseop`, `~`
/// `#sec-numeric-types-bigint-bitwiseNOT`).
#[test]
fn shifts_and_bitwise_operators() {
    strings(&[
        (
            "[1n << 3n, 8n >> 2n, 8n << -2n, 8n >> -2n, 1n << -1n].join()",
            "8,2,2,32,0",
        ),
        (
            "[-5n >> 1n, -1n >> 100n, 5n >> 100n, -4n >> 1n].join()",
            "-3,-1,0,-2",
        ),
        ("String(1n << 64n)", "18446744073709551616"),
        ("String(-(1n << 64n) >> 63n)", "-2"),
        ("String(0n << 100000000000000000000n)", "0"),
        ("String(7n >> 100000000000000000000n)", "0"),
        ("[~0n, ~-1n, ~5n, ~-6n].join()", "-1,0,-6,5"),
        (
            "[-1n & 0xFFn, 5n & 3n, 5n | 3n, 5n ^ 3n].join()",
            "255,1,7,6",
        ),
        (
            "[-5n | 3n, -5n ^ 3n, -5n & -3n, -5n | -3n].join()",
            "-5,-8,-7,-1",
        ),
        ("String((2n ** 64n) | 1n)", "18446744073709551617"),
        ("String(-(2n ** 64n) & (2n ** 64n))", "18446744073709551616"),
        ("String(~(2n ** 64n))", "-18446744073709551617"),
        ("typeof ~1n", "bigint"),
    ]);
    for source in ["1n >>> 0n", "-1n >>> 1n", "var x = 1n; x >>>= 1n"] {
        both(source, throw("TypeError"));
    }
}

/// `++` and `--` add and subtract 1n (`#sec-postfix-increment-operator` and beside it): the
/// postfix forms answer the old value; every compound assignment applies its BigInt operation.
#[test]
fn increment_decrement_and_compound_assignment() {
    strings(&[
        ("var x = 5n; var y = x++; [y, x].join()", "5,6"),
        ("var x = 5n; var y = ++x; [y, x].join()", "6,6"),
        ("var x = 5n; var y = x--; [y, x].join()", "5,4"),
        ("var x = 5n; var y = --x; [y, x].join()", "4,4"),
        ("var x = 0n; x--; String(x)", "-1"),
        ("var x = -1n; x++; String(Object.is(x, 0n))", "true"),
        (
            "var x = 18446744073709551615n; x++; String(x)",
            "18446744073709551616",
        ),
        ("var o = { p: 1n }; o.p++; ++o.p; String(o.p)", "3"),
        ("var x = 3n; x **= 2n; String(x)", "9"),
        ("var x = 9n; x >>= 1n; String(x)", "4"),
        (
            "var x = 10n, r = []; x += 5n; r.push(x); x -= 20n; r.push(x); x *= -3n; r.push(x); \
             x /= 4n; r.push(x); x %= 3n; r.push(x); x <<= 4n; r.push(x); x &= 0x30n; r.push(x); \
             x |= 1n; r.push(x); x ^= 0xFFn; r.push(x); r.join()",
            "15,-5,15,3,0,0,0,1,254",
        ),
    ]);
    for source in ["var x = 1n; x += 1", "var x = 1; x *= 2n"] {
        both(source, throw("TypeError"));
    }
}

/// A BigInt beside a Number (or any value whose ToNumeric is a Number) is a TypeError for every
/// operator, in either order (step 5 of ApplyStringOrNumericBinaryOperator), but `+` with a
/// String, which concatenates through ToString. An object whose `valueOf` answers a BigInt is
/// a BigInt operand, on either side; the left one's BigInt, made by its `valueOf`, outlives the
/// right one's `valueOf`, which allocates (a collection at every safe point frees a value no root
/// holds).
#[test]
fn mixing_a_bigint_and_a_number_throws_a_type_error() {
    // One script for every operator and form, in one agent (the rule does not depend on strict
    // mode; with a collection at every safe point an agent per form read 2.5 CPU seconds): the
    // name of each error, or "none", in order, and the message of the first.
    let mut source = String::from(
        "var r = [];\n\
         function t(f) { try { f(); r.push(\"none\"); } catch (e) { r.push(e.name); } }\n",
    );
    let mut forms = Vec::new();
    for operator in [
        "+", "-", "*", "/", "%", "**", "<<", ">>", ">>>", "&", "|", "^",
    ] {
        forms.push(format!("1n {operator} 1"));
        forms.push(format!("1 {operator} 1n"));
        forms.push(format!("var x = 1n; x {operator}= 1"));
    }
    for operator in ["+", "-", ">>>"] {
        forms.push(format!("2n {operator} undefined"));
        forms.push(format!("null {operator} 2n"));
    }
    for form in ["1n * \"2\"", "true + 1n", "1n - \"1\""] {
        forms.push(form.to_string());
    }
    for form in &forms {
        source.push_str(&format!("t(function () {{ {form}; }});\n"));
    }
    source.push_str(
        "try { 1n + 1; } catch (e) { r.push(e.message.indexOf(\"Cannot mix BigInt\") >= 0); }\n\
         r.join()",
    );
    let expected = format!("{},true", vec!["TypeError"; forms.len()].join(","));
    assert_eq!(
        run(limits(), &source),
        Outcome::Normal(format!("\"{expected}\""))
    );
    assert_eq!(
        run(
            limits(),
            "[1n + \"a\", \"a\" + 1n, -12n + \"\", (function () { var s = \"x\"; s += 2n; return s; })(), \
             ({ valueOf() { return 2n; } }) + 1n, \
             ({ valueOf() { return 5n * 5n; } }) * ({ valueOf() { var a = []; \
             for (var i = 0; i < 20; i++) a.push({ i: i }); return 2n; } }), \
             ({ valueOf() { return 6n * 7n; } }) - ({ valueOf() { var a = []; \
             for (var i = 0; i < 20; i++) a.push([i]); return 2n; } })].join()"
        ),
        normal("\"1a,a1,-12,x2,3,50,40\"")
    );
}

/// `bigint_bits` 64: `2n ** 63n` has 64 bits and is made. `2n ** 63n + 2n ** 63n` has the bounds
/// (64, 65), so the lower bound passes the limit, and its exact length, 65, throws the
/// RangeError, whose message names `bigint_bits`; `2n ** 63n + 1n` has the same bounds and an
/// exact length of 64, and is made.
#[test]
fn a_result_over_bigint_bits_by_its_exact_length() {
    assert_eq!(
        run(with_bits(64), "String(2n ** 63n)"),
        normal("\"9223372036854775808\"")
    );
    assert_eq!(
        run(with_bits(64), "2n ** 63n + 2n ** 63n"),
        throw("RangeError")
    );
    assert_eq!(
        run(
            with_bits(64),
            "try { 2n ** 63n + 2n ** 63n; } catch (e) { e.message.indexOf(\"bigint_bits\") >= 0 }"
        ),
        normal("true")
    );
    assert_eq!(
        run(with_bits(64), "String(2n ** 63n + 1n)"),
        normal("\"9223372036854775809\"")
    );
    assert_eq!(run(with_bits(64), "(2n ** 63n) * 2n"), throw("RangeError"));
    assert_eq!(
        run(with_bits(64), "String(-(2n ** 63n) - (2n ** 63n - 1n))"),
        normal("\"-18446744073709551615\"")
    );
    assert_eq!(
        run(with_bits(64), "-(2n ** 63n) - 2n ** 63n"),
        throw("RangeError")
    );
    assert_eq!(run(with_bits(64), "1n << 64n"), throw("RangeError"));
    assert_eq!(
        run(with_bits(64), "String(~(2n ** 63n))"),
        normal("\"-9223372036854775809\"")
    );
    assert_eq!(
        run(with_bits(64), "~18446744073709551615n"),
        throw("RangeError")
    );
}

/// The epic's acceptance item 6: with `bigint_bits` 2^30, `steps_per_entry` 2^40 and
/// `memory_bytes` the reading after the realm plus 1 MiB, `2n ** (2n ** 24n)` passes the limit
/// (`pow_bits` (16,777,217, 33,554,432)) and its steps (`pow_cost`, below 2^38, charged and
/// read in `last_entry_steps()`), and its memory charge, at least the result's 262,145 limbs,
/// does not fit the 1 MiB left: `Terminated(MemoryBudget)` before anything is computed, and
/// `heap_bytes()` read after it is at most the budget. Without the temporary's charge the
/// power would be computed before its record is refused, which this test would read only as
/// a run past the 60 s kill, so [`the_temporary_of_a_product_is_charged`] runs first and
/// fails by its assertion.
#[test]
fn a_result_within_bigint_bits_but_over_the_memory_budget_ends_in_memory_budget() {
    the_temporary_of_a_product_is_charged();
    let mut agent = agent_with(limits()).unwrap();
    let _realm = realm(&mut agent);
    let after_realm = agent.heap_bytes().unwrap();
    let budget = after_realm + (1 << 20);
    let limits = Limits {
        bigint_bits: 1 << 30,
        steps_per_entry: 1 << 40,
        memory_bytes: budget,
        ..limits()
    };
    let base = swell_num::bigint::BigInt::from_u64(2).unwrap();
    let exponent = swell_num::bigint::BigInt::from_u64(1 << 24).unwrap();
    let bits = swell_num::bigint::pow_bits(&base, &exponent);
    let cost = swell_num::bigint::pow_cost(&base, &exponent);
    println!("pow_bits {bits:?}, pow_cost {cost:?}");
    assert_eq!(bits, (16_777_217, 33_554_432));
    assert!(cost.limb_ops < 1 << 38, "{cost:?}");
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "2n ** (2n ** 24n)"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    let steps = agent.last_entry_steps().unwrap();
    let heap = agent.heap_bytes().unwrap();
    println!("steps {steps}, heap_bytes {heap} of a budget of {budget}");
    assert!(
        steps >= cost.limb_ops,
        "{steps} steps, {} charged",
        cost.limb_ops
    );
    assert!(heap <= budget, "{heap} of {budget}");
    assert_eq!(
        eval_text(&mut agent, &realm, "String(2n ** 10n)"),
        normal("\"1024\"")
    );
}

/// The temporary of an operation is charged while its record is made: the product of two
/// BigInts of 2,000 limbs holds `mul_cost(2000, 2000)` of scratch and result limbs, 8 bytes
/// each, while its record of 4,000 limbs is charged. With a budget of the reading before (read
/// by a first agent), the record's limbs, the temporary and 4 KiB, the product is made; with
/// half the temporary in place of all of it and no 4 KiB, the run ends in
/// `Terminated(MemoryBudget)`, which the record alone would not reach.
fn the_temporary_of_a_product_is_charged() {
    // The operands, 2^128,000 − 1 of 2,000 limbs, are made at run time and not from a literal:
    // the parse and compile of a literal of 32,000 digits peak far above what they keep, which
    // a budget a few dozen KiB above the reading does not hold.
    let setup = "var a = (1n << 128000n) - 1n, b = a, c = null; 1";
    let roomy = Limits {
        steps_per_entry: 1 << 26,
        ..limits()
    };
    let cost = swell_num::bigint::mul_cost(LONG as u64, LONG as u64);
    let temporary = (cost.scratch_limbs + cost.result_limbs) * 8;
    // An agent of `memory_bytes` `room`: its reading before the product, what the product
    // added to it, and the product's outcome.
    let at = |room: u64| -> (u64, u64, Outcome) {
        let mut agent = agent_with(Limits {
            memory_bytes: room,
            ..roomy
        })
        .unwrap();
        let realm = realm(&mut agent);
        assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
        let before = agent.heap_bytes().unwrap();
        let outcome = eval_text(&mut agent, &realm, "c = a * b; 1");
        // After a refusal a collection may leave the reading below `before`.
        let grown = agent.heap_bytes().unwrap().saturating_sub(before);
        (before, grown, outcome)
    };
    // The record's limbs: the product's buffer of 2,000 + 2,000 limbs. The growth of the
    // reading is not the measure, since with a collection at every safe point it is net of
    // what the entry's collections freed.
    let record = cost.result_limbs * 8;
    let (before, grown, outcome) = at(roomy.memory_bytes);
    assert_eq!(outcome, normal("1"));
    println!(
        "heap_bytes {before} before the product, {grown} more after it; its record's limbs {record}, its temporary {temporary} ({cost:?})"
    );
    // The entry peaks near the reading, the record's limbs and the temporary: by a search over
    // the room, the smallest room the product is made in was the reading plus 129,586 bytes in
    // the default mode, 1,618 more than 32,000 + 95,968 (the script's record and the BigInt
    // record's slot among them), and plus 127,743 with a collection at every safe point.
    assert_eq!(at(before + record + temporary + 4_096).2, normal("1"));
    assert_eq!(
        at(before + record + temporary / 2).2,
        Outcome::Terminated(Termination::MemoryBudget)
    );
}

/// `bigint_bits`, `steps_per_entry` and `memory_bytes` all `u64::MAX`: `1n << 2^63` passes every
/// limit and charge, and its result's 2^57 + 1 limbs are asked of the allocator, which refuses
/// them (more than the user address space of a 64-bit target), so nothing is mapped and the
/// answer is the same at every run: `Terminated(MemoryBudget)`. The temporary's charge is given
/// back: the agent's reading after is within a MiB of the reading before, and it answers the
/// next entry.
#[test]
fn a_reservation_the_allocator_refuses_ends_in_memory_budget() {
    let limits = Limits {
        bigint_bits: u64::MAX,
        steps_per_entry: u64::MAX,
        memory_bytes: u64::MAX,
        ..limits()
    };
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "1n << 9223372036854775808n"),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    let steps = agent.last_entry_steps().unwrap();
    let after = agent.heap_bytes().unwrap();
    println!("steps {steps}, heap_bytes {before} before, {after} after");
    assert!(steps > 1 << 57, "{steps} steps");
    assert!(after < before + (1 << 20), "{after} after, {before} before");
    assert_eq!(
        eval_text(&mut agent, &realm, "String(1n << 3n)"),
        normal("\"8\"")
    );
}

/// The limbs of each operand of the long products.
const LONG: usize = 2_000;

/// An agent of `limits` whose globals `a` and `b` hold one BigInt of `limbs` limbs, made from a
/// `0x` literal in its first entry.
fn agent_with_operands(limits: Limits, limbs: usize) -> (swell::Agent<TestHost>, swell::Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!("var a = {}, b = a; 1", hex_literal(limbs))
        ),
        normal("1")
    );
    (agent, realm)
}

/// A control run: two agents made alike, whose first entry binds two BigInts of 1 limb in one
/// and of 2,000 limbs in the other, and whose second entry multiplies them. The steps of the two
/// second entries differ by at least 100,000 (Karatsuba over 2,000 limbs performs at least
/// 2,000^(log2 3), about 171,000, single-limb products, the product of 1 by 1 at most 66 steps),
/// and by exactly the difference of `mul_cost(2000, 2000)` and `mul_cost(1, 1)`, which is printed.
#[test]
fn a_long_multiplication_is_charged_per_limb_operation() {
    let roomy = Limits {
        steps_per_entry: 1 << 30,
        ..limits()
    };
    let mut steps = Vec::new();
    for limbs in [1, LONG] {
        let (mut agent, realm) = agent_with_operands(roomy, limbs);
        let (outcome, spent) = with_steps(&mut agent, &realm, "var c = a * b; 1");
        assert_eq!(outcome, normal("1"));
        steps.push(spent);
    }
    let long = swell_num::bigint::mul_cost(LONG as u64, LONG as u64).limb_ops;
    let short = swell_num::bigint::mul_cost(1, 1).limb_ops;
    println!(
        "steps of the product: 1 limb {}, {LONG} limbs {}; mul_cost {short} and {long}, difference {}",
        steps[0],
        steps[1],
        long - short
    );
    assert!(steps[1] - steps[0] >= 100_000, "{steps:?}");
    assert_eq!(steps[1] - steps[0], long - short, "{steps:?}");
}

/// With `steps_per_entry` 10,000 the product of two BigInts of 2,000 limbs ends in
/// `Terminated(StepBudget)` with `last_entry_steps()` at most 10,000, before it computes: the
/// entry's memory reading did not grow by the product's 32,000 bytes (`heap_bytes()` after the
/// run is below the reading before plus 16,000). `~` of one of them is charged its
/// `bitwise_cost`, 2,001 steps: four fit the budget, five end in `Terminated(StepBudget)`.
#[test]
fn a_long_operation_ends_at_the_step_budget_before_it_computes() {
    let tight = Limits {
        steps_per_entry: 10_000,
        ..limits()
    };
    let (mut agent, realm) = agent_with_operands(tight, LONG);
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "var c = a * b; 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
    let steps = agent.last_entry_steps().unwrap();
    let after = agent.heap_bytes().unwrap();
    println!("steps {steps}, heap_bytes {before} before, {after} after");
    assert!(steps <= 10_000, "{steps}");
    assert!(after < before + 16_000, "{after} after, {before} before");
    assert_eq!(
        swell_num::bigint::bitwise_cost(LONG as u64, 0).limb_ops,
        2_001
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "for (var i = 0; i < 4; i++) c = ~a; 1"),
        normal("1")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "for (var i = 0; i < 5; i++) c = ~a; 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

thread_local! {
    /// The handle `interrupt_now` sets.
    static HANDLE: Cell<Option<InterruptHandle>> = const { Cell::new(None) };
}

/// A host function that sets its agent's interrupt flag, counting its calls.
fn interrupt_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().count += 1;
    HANDLE.with(|slot| {
        if let Some(handle) = slot.take() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// A loop of BigInt products that calls a host function at its 20th iteration, which sets the
/// interrupt: the run ends in `Terminated(Interrupted)` there, and no product after it is made.
#[test]
fn an_interrupt_ends_a_loop_of_bigint_operations() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "stop", 0, interrupt_now, false);
    HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var x = 1n, i = 0; for (; i < 1000; i++) { if (i === 20) stop(); x = x * 3n; }"
        ),
        Outcome::Terminated(Termination::Interrupted)
    );
    assert_eq!(agent.host().count, 1);
    assert_eq!(
        eval_text(&mut agent, &realm, "[i, x === 3n ** 20n].join()"),
        normal("\"20,true\"")
    );
}

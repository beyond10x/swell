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

/// A power whose lower bound fits `bigint_bits` and whose exact length does not: with
/// `bigint_bits` 64, `3n ** 41n` has the lower bound 42 (`pow_bits`, below the result by the
/// exponent's size in bits) and a result of 65 bits, so it is computed and its record is
/// refused by its exact length, a RangeError, after its steps and its temporary were charged.
/// The temporary is given back then, to the byte: the loop of throws, run three times with a
/// collection after each, leaves `heap_bytes()` exactly where the second run left it, so a
/// temporary of a few bytes kept by any throw of the third run fails it. The first run is not
/// compared. 2,000 throws a run, 34 with a collection at every safe point: there the third run
/// holds the hundredth throw of the test (throws 68 to 101), so a temporary kept by one throw
/// in a hundred is in it.
#[test]
fn a_power_over_the_limit_by_its_exact_length_throws_and_gives_back_its_temporary() {
    use swell_num::bigint::{BigInt, pow_bits};
    let (lower, _) = pow_bits(
        &BigInt::from_u64(3).unwrap(),
        &BigInt::from_u64(41).unwrap(),
    );
    assert!(lower <= 64, "lower bound {lower}");
    let n = if cfg!(feature = "collect-every-safe-point") {
        34
    } else {
        2_000
    };
    let mut agent = agent_with(with_bits(64)).unwrap();
    let realm = realm(&mut agent);
    let source = format!(
        "var thrown = 0; for (var i = 0; i < {n}; i++) {{ try {{ 3n ** 41n; }} \
         catch (e) {{ if (e instanceof RangeError) thrown++; }} }} thrown"
    );
    let mut readings = Vec::new();
    for _ in 0..3 {
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Normal(n.to_string())
        );
        agent.collect().unwrap();
        readings.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(readings[2], readings[1], "{readings:?}");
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
    // The entry runs once before the reading, and a collection follows: a growth of an arena or
    // a table that the entry's parse or run takes, which the realm's size puts at one entry
    // (tens of KiB), is in the reading before the run that is measured, and the run that is
    // measured takes the slots the first run freed.
    assert_eq!(
        eval_text(&mut agent, &realm, "var c = a * b; 1"),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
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

/// The literals of the edges of a limb and of the sign: 2^63 − 1, 2^63, 2^64 − 1, 2^64,
/// 2^64 + 1, 2^127 and 2^128.
const EDGES: &str = "var A = 9223372036854775807n, B = 9223372036854775808n, \
     C = 18446744073709551615n, D = 18446744073709551616n, E = 18446744073709551617n, \
     F = 170141183460469231731687303715884105728n, \
     G = 340282366920938463463374607431768211456n;\n";

/// Each `(expression, decimal)` of `checks` is a BigInt whose String is the decimal, all in one
/// script; a mismatch names the expressions.
fn edge_values(checks: &[(&str, &str)]) {
    let mut source = String::from(EDGES);
    source.push_str(
        "var bad = [];\n\
         function c(i, v, want) { if (typeof v !== \"bigint\" || String(v) !== want) \
         bad.push(i + \"=\" + String(v)); }\n",
    );
    for (i, (expression, want)) in checks.iter().enumerate() {
        source.push_str(&format!("c({i}, {expression}, \"{want}\");\n"));
    }
    source.push_str("bad.length ? bad.join(\" \") : \"ok\"");
    let outcome = run(limits(), &source);
    let listed: Vec<String> = checks
        .iter()
        .enumerate()
        .map(|(i, (e, w))| format!("{i}: {e} = {w}"))
        .collect();
    assert_eq!(outcome, normal("\"ok\""), "{}", listed.join("\n"));
}

/// Each `(source, name)` of `forms` throws an error of that name, all in one script.
fn edge_errors(forms: &[(&str, &str)]) {
    let mut source = String::from(EDGES);
    source.push_str(
        "var bad = [];\n\
         function t(i, f, want) { try { var v = f(); bad.push(i + \":none:\" + String(v)); } \
         catch (e) { if (e.name !== want) bad.push(i + \":\" + e.name); } }\n",
    );
    for (i, (form, want)) in forms.iter().enumerate() {
        source.push_str(&format!(
            "t({i}, function () {{ return {form}; }}, \"{want}\");\n"
        ));
    }
    source.push_str("bad.length ? bad.join(\" \") : \"ok\"");
    assert_eq!(run(limits(), &source), normal("\"ok\""), "{forms:?}");
}

/// `+ - * / %` and their compound assignments at the edges of a limb and of the sign, the
/// expected values written as literals: division truncates toward zero and the remainder
/// takes the dividend's sign in all four sign pairs, past one limb too.
#[test]
fn add_sub_mul_div_rem_at_the_edges_of_a_limb_and_of_the_sign() {
    edge_values(&[
        ("C + 1n", "18446744073709551616"),
        ("-C - 1n", "-18446744073709551616"),
        ("D - 1n", "18446744073709551615"),
        ("-D + 1n", "-18446744073709551615"),
        ("A + 1n", "9223372036854775808"),
        ("B - 1n", "9223372036854775807"),
        ("-B - 1n", "-9223372036854775809"),
        ("F + F", "340282366920938463463374607431768211456"),
        ("G - 1n", "340282366920938463463374607431768211455"),
        ("G - G", "0"),
        ("C + E", "36893488147419103232"),
        ("C - E", "-2"),
        ("-C - -E", "2"),
        ("E + -C", "2"),
        ("-E + C", "-2"),
        ("0n - C", "-18446744073709551615"),
        ("C * C", "340282366920938463426481119284349108225"),
        ("D * D", "340282366920938463463374607431768211456"),
        ("-D * D", "-340282366920938463463374607431768211456"),
        ("-D * -D", "340282366920938463463374607431768211456"),
        ("E * E", "340282366920938463500268095579187314689"),
        ("B * B", "85070591730234615865843651857942052864"),
        ("-B * B", "-85070591730234615865843651857942052864"),
        ("-A * 0n", "0"),
        ("0n * -A", "0"),
        ("C * -1n", "-18446744073709551615"),
        ("-F * -2n", "340282366920938463463374607431768211456"),
        ("G / D", "18446744073709551616"),
        ("G % D", "0"),
        ("G / -D", "-18446744073709551616"),
        ("-G / D", "-18446744073709551616"),
        ("-G / -D", "18446744073709551616"),
        ("(G + 1n) / D", "18446744073709551616"),
        ("(G + 1n) % D", "1"),
        ("-(G + 1n) / D", "-18446744073709551616"),
        ("-(G + 1n) % D", "-1"),
        ("(G + 1n) / -D", "-18446744073709551616"),
        ("(G + 1n) % -D", "1"),
        ("-(G + 1n) / -D", "18446744073709551616"),
        ("-(G + 1n) % -D", "-1"),
        ("C / A", "2"),
        ("C % A", "1"),
        ("-C / A", "-2"),
        ("-C % A", "-1"),
        ("C / -A", "-2"),
        ("C % -A", "1"),
        ("-C / -A", "2"),
        ("-C % -A", "-1"),
        ("D / B", "2"),
        ("D % B", "0"),
        ("A / B", "0"),
        ("A % B", "9223372036854775807"),
        ("-A % B", "-9223372036854775807"),
        ("A / -B", "0"),
        ("E / C", "1"),
        ("E % C", "2"),
        ("-E / C", "-1"),
        ("-E % C", "-2"),
        ("(G - 1n) / C", "18446744073709551617"),
        ("(G - 1n) % C", "0"),
        ("G / C", "18446744073709551617"),
        ("G % C", "1"),
        ("G / E", "18446744073709551615"),
        ("G % E", "1"),
        ("-G % E", "-1"),
        ("-G / E", "-18446744073709551615"),
        ("1n / -1n", "-1"),
        ("-1n % 1n", "0"),
        ("C * C / C", "18446744073709551615"),
        ("(C * C + A) % C", "9223372036854775807"),
        ("(C * C + A) / C", "18446744073709551615"),
        ("-(C * C + A) / C", "-18446744073709551615"),
        ("-(C * C + A) % C", "-9223372036854775807"),
        (
            "(function () { var x = C; x += 1n; return x; })()",
            "18446744073709551616",
        ),
        (
            "(function () { var x = -C; x -= 1n; return x; })()",
            "-18446744073709551616",
        ),
        (
            "(function () { var x = D; x *= D; return x; })()",
            "340282366920938463463374607431768211456",
        ),
        (
            "(function () { var x = -(G + 1n); x /= D; return x; })()",
            "-18446744073709551616",
        ),
        (
            "(function () { var x = -(G + 1n); x %= -D; return x; })()",
            "-1",
        ),
    ]);
}

/// `** << >> & | ^ ~` and their compound assignments at the edges: a negative shift count
/// turns the shift around, a right shift rounds toward −∞ and past the length gives 0n or −1n
/// (also by a count longer than 64 bits), the bitwise operators work on the infinite two's
/// complement; a negative exponent is a RangeError for every base, `>>>` a TypeError.
#[test]
fn powers_shifts_and_bitwise_at_the_edges() {
    edge_values(&[
        ("0n ** 0n", "1"),
        ("C ** 0n", "1"),
        ("(-C) ** 0n", "1"),
        ("0n ** 5n", "0"),
        ("(-2n) ** 3n", "-8"),
        ("D ** 2n", "340282366920938463463374607431768211456"),
        ("(-D) ** 2n", "340282366920938463463374607431768211456"),
        (
            "(-D) ** 3n",
            "-6277101735386680763835789423207666416102355444464034512896",
        ),
        ("2n ** 64n", "18446744073709551616"),
        ("2n ** 127n", "170141183460469231731687303715884105728"),
        ("(-2n) ** 127n", "-170141183460469231731687303715884105728"),
        ("3n ** 40n", "12157665459056928801"),
        ("C ** 1n", "18446744073709551615"),
        ("(-C) ** 1n", "-18446744073709551615"),
        ("0n ** D", "0"),
        ("1n ** D", "1"),
        ("(-1n) ** E", "-1"),
        ("(-1n) ** D", "1"),
        ("1n << 63n", "9223372036854775808"),
        ("1n << 64n", "18446744073709551616"),
        ("1n << 65n", "36893488147419103232"),
        ("1n << 128n", "340282366920938463463374607431768211456"),
        ("D >> 64n", "1"),
        ("D >> 65n", "0"),
        ("D >> 63n", "2"),
        ("-D >> 64n", "-1"),
        ("-D >> 65n", "-1"),
        ("-D >> 63n", "-2"),
        ("-E >> 64n", "-2"),
        ("-E >> 1n", "-9223372036854775809"),
        ("C >> 63n", "1"),
        ("-C >> 63n", "-2"),
        ("-C >> 64n", "-1"),
        ("G >> 128n", "1"),
        ("G >> 127n", "2"),
        ("-G >> 128n", "-1"),
        ("-(G + 1n) >> 128n", "-2"),
        ("-G >> 129n", "-1"),
        ("(G - 1n) >> 64n", "18446744073709551615"),
        ("-(G - 1n) >> 64n", "-18446744073709551616"),
        ("-A >> 62n", "-2"),
        ("-B >> 63n", "-1"),
        ("-B >> 62n", "-2"),
        ("D << -64n", "1"),
        ("-D << -65n", "-1"),
        ("-E << -64n", "-2"),
        ("1n >> -63n", "9223372036854775808"),
        ("D >> -64n", "340282366920938463463374607431768211456"),
        ("-1n >> 1n", "-1"),
        ("-5n >> 1n", "-3"),
        ("(-1n) << 0n", "-1"),
        ("C >> 0n", "18446744073709551615"),
        ("C << 1n", "36893488147419103230"),
        ("C >> -1n", "36893488147419103230"),
        ("-1n << 64n", "-18446744073709551616"),
        ("0n >> -5n", "0"),
        ("-7n >> D", "-1"),
        ("-7n << -D", "-1"),
        ("7n << -D", "0"),
        ("-1n & C", "18446744073709551615"),
        ("-1n | C", "-1"),
        ("-1n ^ C", "-18446744073709551616"),
        ("-D & C", "0"),
        ("-D | C", "-1"),
        ("-D ^ C", "-1"),
        ("-C & D", "18446744073709551616"),
        ("-C & C", "1"),
        ("-C ^ C", "-2"),
        ("-C | C", "-1"),
        ("B & A", "0"),
        ("B | A", "18446744073709551615"),
        ("B ^ A", "18446744073709551615"),
        ("-B & -A", "-9223372036854775808"),
        ("-B | -A", "-9223372036854775807"),
        ("-B ^ -A", "1"),
        ("G & -G", "340282366920938463463374607431768211456"),
        ("-G & (G - 1n)", "0"),
        ("-G | (G - 1n)", "-1"),
        ("F ^ -F", "-340282366920938463463374607431768211456"),
        ("-1n ^ -1n", "0"),
        ("-E & E", "1"),
        ("-E | E", "-1"),
        ("-E ^ E", "-2"),
        ("~A", "-9223372036854775808"),
        ("~-B", "9223372036854775807"),
        ("~C", "-18446744073709551616"),
        ("~-D", "18446744073709551615"),
        ("~G", "-340282366920938463463374607431768211457"),
        ("~-G", "340282366920938463463374607431768211455"),
        ("~E", "-18446744073709551618"),
        ("~-E", "18446744073709551616"),
        (
            "(function () { var x = -D; x **= 3n; return x; })()",
            "-6277101735386680763835789423207666416102355444464034512896",
        ),
        (
            "(function () { var x = -1n; x <<= 64n; return x; })()",
            "-18446744073709551616",
        ),
        ("(function () { var x = -E; x >>= 64n; return x; })()", "-2"),
        ("(function () { var x = -D; x &= C; return x; })()", "0"),
        ("(function () { var x = -D; x |= C; return x; })()", "-1"),
        (
            "(function () { var x = F; x ^= -F; return x; })()",
            "-340282366920938463463374607431768211456",
        ),
    ]);
    edge_errors(&[
        ("2n ** -1n", "RangeError"),
        ("1n ** -1n", "RangeError"),
        ("0n ** -1n", "RangeError"),
        ("(-1n) ** -1n", "RangeError"),
        ("2n ** -D", "RangeError"),
        ("0n ** -D", "RangeError"),
        ("C ** -C", "RangeError"),
        ("C / 0n", "RangeError"),
        ("-G % 0n", "RangeError"),
        ("D >>> 0n", "TypeError"),
        ("-D >>> -1n", "TypeError"),
        (
            "(function () { var x = C; x >>>= 1n; return x; })()",
            "TypeError",
        ),
    ]);
}

/// Identities of the integers over every pair of edge values (fewer with a collection at every
/// safe point): `~x === -x - 1n`, `x << 1n === x * 2n`, `(x >> 1n) * 2n + (x & 1n) === x`,
/// `(x & y) + (x | y) === x + y`, `x ^ y === (x | y) - (x & y)`, `x - y === x + -y`,
/// `x * y === y * x`, and for y ≠ 0n `(x / y) * y + x % y === x` with the remainder 0n or of
/// the dividend's sign and below the divisor (`(x % y) / y === 0n`).
#[test]
fn identities_hold_for_every_pair_of_edge_values() {
    let set = if cfg!(feature = "collect-every-safe-point") {
        "[0n, -1n, C, -D, -G]"
    } else {
        "[0n, 1n, -1n, A, -A, B, -B, C, -C, D, -D, E, -E, F, -F, G, -G]"
    };
    let source = format!(
        "{EDGES}var V = {set}, bad = [];\n\
         function neg(v) {{ return String(v)[0] === \"-\"; }}\n\
         for (var i = 0; i < V.length; i++) {{\n\
           var x = V[i];\n\
           if (~x !== -x - 1n) bad.push(\"not \" + x);\n\
           if ((x << 1n) !== x * 2n) bad.push(\"shl \" + x);\n\
           if ((x >> 1n) * 2n + (x & 1n) !== x) bad.push(\"shr \" + x);\n\
           if ((x << -1n) !== (x >> 1n)) bad.push(\"neg-shift \" + x);\n\
           for (var j = 0; j < V.length; j++) {{\n\
             var y = V[j];\n\
             if ((x & y) + (x | y) !== x + y) bad.push(\"and-or \" + x + \" \" + y);\n\
             if ((x ^ y) !== (x | y) - (x & y)) bad.push(\"xor \" + x + \" \" + y);\n\
             if (x - y !== x + -y) bad.push(\"sub \" + x + \" \" + y);\n\
             if (x * y !== y * x) bad.push(\"mul \" + x + \" \" + y);\n\
             if (y !== 0n) {{\n\
               var q = x / y, r = x % y;\n\
               if (q * y + r !== x) bad.push(\"div \" + x + \" \" + y);\n\
               if (r !== 0n && neg(r) !== neg(x)) bad.push(\"rem-sign \" + x + \" \" + y);\n\
               if (r / y !== 0n) bad.push(\"rem-size \" + x + \" \" + y);\n\
             }}\n\
           }}\n\
         }}\n\
         bad.length ? bad.slice(0, 8).join(\"; \") : \"ok\""
    );
    assert_eq!(run(limits(), &source), normal("\"ok\""));
}

/// The two operands are converted before the TypeError of mixing (left `valueOf`, then right,
/// then the error), a throw in a `valueOf` wins, a BigInt from `valueOf` on either side is a
/// BigInt operand, `+` with a String or an object whose primitive is a String concatenates,
/// and `undefined`, `null`, `true` and a Symbol beside a BigInt are TypeErrors.
#[test]
fn mixing_converts_both_operands_before_the_type_error() {
    let source = r#"
var r = [], log = [];
function t(f) { try { r.push(String(f())); } catch (e) { r.push(typeof e === "object" ? e.name : "thrown " + String(e)); } }
t(function () { return 1n * { valueOf() { return 3n; } }; });
t(function () { return { valueOf() { return 3n; } } - 1n; });
t(function () { return ({ valueOf() { log.push("l"); return 1n; } }) - ({ valueOf() { log.push("r"); return 1; } }); });
t(function () { return ({ valueOf() { log.push("l2"); return 1; } }) ** ({ valueOf() { log.push("r2"); return 1n; } }); });
t(function () { return 1n + { valueOf() { throw 7; } }; });
t(function () { return { valueOf() { throw 8; } } * 1n; });
t(function () { return 1n + undefined; });
t(function () { return 1n + null; });
t(function () { return 1n + true; });
t(function () { return 1n + Symbol(); });
t(function () { return Symbol() + 1n; });
t(function () { return 1n + "a"; });
t(function () { return "a" + 1n; });
t(function () { return 1n + { toString() { return "s"; }, valueOf: undefined }; });
t(function () { return -(-1n); });
t(function () { return 1n + [2n]; });
t(function () { return 2n * [3n]; });
t(function () { var x = 1n; x -= { valueOf() { log.push("c"); return 1; } }; return x; });
r.join() + "|" + log.join()
"#;
    assert_eq!(
        run(limits(), source),
        normal(
            "\"3,2,TypeError,TypeError,thrown 7,thrown 8,TypeError,TypeError,TypeError,TypeError,\
             TypeError,1a,a1,1s,1,12,TypeError,TypeError|l,r,l2,r2,c\""
        )
    );
}

/// `++` and `--` on references: a property with a getter and a setter (postfix answers the old
/// BigInt, the setter gets a BigInt), a `const` (the `valueOf` runs, then the TypeError), a
/// frozen object's property in strict code, and an object whose `valueOf` answers a BigInt.
#[test]
fn increment_and_decrement_on_references() {
    let source = r#"
var r = [], log = [];
var o = { v: 5n, get p() { log.push("get"); return this.v; }, set p(x) { log.push("set " + typeof x); this.v = x; } };
var a = o.p++; r.push([a, typeof a, o.v].join());
var b = ++o.p; r.push([b, o.v].join());
var c = o.p--; r.push([c, o.v].join());
var d = --o.p; r.push([d, o.v].join());
r.push((function () { const k = { valueOf() { log.push("v"); return 1n; } }; try { k++; } catch (e) { return e.name; } return "none"; })());
r.push((function () { "use strict"; var f = Object.freeze({ p: 1n }); try { f.p++; } catch (e) { return e.name + String(f.p); } return "none"; })());
r.push((function () { var x = { valueOf() { return 5n; } }; var y = x++; return [typeof y, y, typeof x, x].join(); })());
r.push((function () { var x = { valueOf() { return 5n; } }; var y = x--; return [y, x].join(); })());
r.push((function () { var x = { valueOf() { return 5n; } }; return --x; })());
r.push((function () { var x = 18446744073709551615n; return ++x; })());
r.push((function () { var x = -18446744073709551616n; return --x; })());
r.push((function () { var x = 0n; --x; --x; return x; })());
r.join(";") + "|" + log.join()
"#;
    assert_eq!(
        run(limits(), source),
        normal(
            "\"5,bigint,6;7,7;7,6;5,5;TypeError;TypeError1;bigint,5,bigint,6;5,4;4;\
             18446744073709551616;-18446744073709551617;-2|get,set bigint,get,set bigint,\
             get,set bigint,get,set bigint,v\""
        )
    );
}

/// `bigint_bits` 64, for every operator that can grow a value: a result of 64 bits is made and
/// one of 65 bits is the RangeError; an operand above the limit (a literal) whose result fits is
/// not refused; a product of lengths 32 + 33 (lower bound 64) that fits is made. With
/// `bigint_bits` 1, `3n - 2n` and `2n ^ 3n` (1n) are made.
#[test]
fn each_growing_operator_at_bigint_bits_64() {
    let range = || throw("RangeError");
    let cases: &[(u64, &str, Outcome)] = &[
        (
            64,
            "String(18446744073709551614n + 1n)",
            normal("\"18446744073709551615\""),
        ),
        (64, "18446744073709551615n + 1n", range()),
        (
            64,
            "String(-18446744073709551614n - 1n)",
            normal("\"-18446744073709551615\""),
        ),
        (64, "-18446744073709551615n - 1n", range()),
        (
            64,
            "String(0n - 18446744073709551615n)",
            normal("\"-18446744073709551615\""),
        ),
        (
            64,
            "String(4294967296n * 4294967295n)",
            normal("\"18446744069414584320\""),
        ),
        (
            64,
            "String(-4294967296n * 4294967295n)",
            normal("\"-18446744069414584320\""),
        ),
        (64, "4294967296n * 4294967296n", range()),
        (
            64,
            "String(2147483648n * 4294967296n)",
            normal("\"9223372036854775808\""),
        ),
        (64, "String(2n ** 63n)", normal("\"9223372036854775808\"")),
        (64, "2n ** 64n", range()),
        (64, "String(3n ** 40n)", normal("\"12157665459056928801\"")),
        (64, "3n ** 41n", range()),
        (
            64,
            "String((-2n) ** 63n)",
            normal("\"-9223372036854775808\""),
        ),
        (
            64,
            "String(4294967295n ** 2n)",
            normal("\"18446744065119617025\""),
        ),
        (64, "4294967296n ** 2n", range()),
        (64, "String(1n << 63n)", normal("\"9223372036854775808\"")),
        (64, "1n << 64n", range()),
        (64, "String(-1n << 63n)", normal("\"-9223372036854775808\"")),
        (
            64,
            "String(9223372036854775807n << 1n)",
            normal("\"18446744073709551614\""),
        ),
        (64, "9223372036854775808n << 1n", range()),
        (
            64,
            "String(~9223372036854775807n)",
            normal("\"-9223372036854775808\""),
        ),
        (64, "~18446744073709551615n", range()),
        (
            64,
            "String(~-18446744073709551615n)",
            normal("\"18446744073709551614\""),
        ),
        (64, "~18446744073709551616n", range()),
        (
            64,
            "String(18446744073709551616n - 1n)",
            normal("\"18446744073709551615\""),
        ),
        (
            64,
            "String(18446744073709551616n >> 1n)",
            normal("\"9223372036854775808\""),
        ),
        (
            64,
            "String(18446744073709551616n / 2n)",
            normal("\"9223372036854775808\""),
        ),
        (
            64,
            "String(18446744073709551616n & 18446744073709551615n)",
            normal("\"0\""),
        ),
        (
            64,
            "String(18446744073709551617n % 18446744073709551616n)",
            normal("\"1\""),
        ),
        (
            64,
            "String(18446744073709551616n ^ 18446744073709551617n)",
            normal("\"1\""),
        ),
        (64, "18446744073709551616n | 1n", range()),
        (64, "-1n & 18446744073709551616n", range()),
        (
            64,
            "String(-18446744073709551615n | 18446744073709551616n)",
            normal("\"-18446744073709551615\""),
        ),
        (64, "String(18446744073709551616n ** 0n)", normal("\"1\"")),
        (64, "18446744073709551616n ** 1n", range()),
        (
            64,
            "var x = 18446744073709551614n; x++; String(x)",
            normal("\"18446744073709551615\""),
        ),
        (64, "var x = 18446744073709551615n; x++", range()),
        (
            64,
            "var x = -18446744073709551614n; x--; String(x)",
            normal("\"-18446744073709551615\""),
        ),
        (64, "var x = -18446744073709551615n; x--", range()),
        (
            64,
            "var x = 18446744073709551616n; x--; String(x)",
            normal("\"18446744073709551615\""),
        ),
        (1, "String(3n - 2n)", normal("\"1\"")),
        (1, "String(2n ^ 3n)", normal("\"1\"")),
    ];
    let mut bad = Vec::new();
    for (bits, source, expected) in cases {
        let got = run(with_bits(*bits), source);
        if &got != expected {
            bad.push(format!(
                "bits {bits}: {source}: {got:?}, expected {expected:?}"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `bigint_bits` 64 and operands of 2,000 limbs (a literal, which is not limited): every
/// operator whose lower bound passes the limit throws the RangeError before it charges its
/// steps (the entry spends fewer than 100) or makes its record (the reading grows by less than
/// the 16,000 bytes of a result).
#[test]
fn a_long_result_over_the_limit_is_refused_before_any_charge() {
    let (mut agent, realm) = agent_with_operands(with_bits(64), LONG);
    let mut bad = Vec::new();
    let forms = [
        "a + b",
        "a + 1n",
        "a - (-1n)",
        "a * b",
        "a * 2n",
        "a ** 2n",
        "a << 1n",
        "~a",
        "a / 1n",
        "a >> 1n",
        "a & b",
        "a | 1n",
        "a ^ 1n",
        "c = a; c++",
    ];
    let source = |form: &str| format!("var c; try {{ {form}; \"none\"; }} catch (e) {{ e.name }}");
    // The first run of each form in a fresh agent keeps nothing: the loop below runs every form
    // once before its readings, so a charge made once per agent at the first refusal is in the
    // readings there, and the 16,000 bytes of its bound would hold it as well. Here each form is
    // parsed first, and the live reading (which leaves the room of an arena out) after a
    // collection is the same before and after its run.
    {
        let (mut fresh, fresh_realm) = agent_with_operands(with_bits(64), LONG);
        assert_eq!(eval_text(&mut fresh, &fresh_realm, "var c; 1"), normal("1"));
        let scripts: Vec<_> = forms
            .iter()
            .map(|form| support::script::parse(&mut fresh, &fresh_realm, &source(form)))
            .collect();
        for (form, script) in forms.iter().zip(&scripts) {
            assert!(matches!(fresh.collect(), Ok(swell::Outcome::Normal(_))));
            let before = fresh.live_bytes().unwrap();
            let outcome = fresh.evaluate_script(script).unwrap();
            assert!(matches!(outcome, swell::Outcome::Normal(_)), "{form}");
            assert!(matches!(fresh.collect(), Ok(swell::Outcome::Normal(_))));
            assert_eq!(
                fresh.live_bytes().unwrap(),
                before,
                "{form}: the first run keeps bytes"
            );
        }
    }
    // Every form once before the readings, and a collection before each measured entry: a
    // growth of an arena or a table that an entry takes (tens of KiB where the realm's size puts
    // one) is in the readings before the first measured entry, and each measured entry takes
    // slots the collection freed, at most as many as the same entry took in this round. With
    // one collection before all of them, the records the fourteen entries left (about 2.5 KB
    // each) met a doubling of an arena at the last form (59,510 bytes at 517 places, with no
    // host function of `task test-realm-sizes`).
    for form in &forms {
        eval_text(&mut agent, &realm, &source(form));
    }
    for form in forms {
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        let before = agent.heap_bytes().unwrap();
        let (outcome, steps) = with_steps(&mut agent, &realm, &source(form));
        let after = agent.heap_bytes().unwrap();
        if outcome != normal("\"RangeError\"") || steps >= 100 || after >= before + 16_000 {
            bad.push(format!(
                "{form}: {outcome:?}, {steps} steps, {before} -> {after}"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `bigint_bits` `u64::MAX`: no bound or cost overflows (the dev profile checks overflow). With
/// the test step budget a power of a 64-bit or longer exponent and a shift by 2^64 − 1 or more
/// end in `Terminated(StepBudget)`; right shifts by such counts and the bases 0, 1, −1 answer.
/// With every limit `u64::MAX` the same powers and shifts end in `Terminated(MemoryBudget)` and
/// the agent answers the next entry.
#[test]
fn bound_arithmetic_at_the_largest_limits() {
    let largest = with_bits(u64::MAX);
    let mut agent = agent_with(largest).unwrap();
    let first = realm(&mut agent);
    let steps = Outcome::Terminated(Termination::StepBudget);
    let cases: &[(&str, Outcome)] = &[
        ("2n ** 18446744073709551615n", steps.clone()),
        ("3n ** (2n ** 64n)", steps.clone()),
        ("1n << 18446744073709551615n", steps.clone()),
        ("1n << (2n ** 64n)", steps.clone()),
        ("(2n ** 64n) << 18446744073709551615n", steps.clone()),
        ("String(-1n >> 18446744073709551615n)", normal("\"-1\"")),
        ("String(1n << -(2n ** 70n))", normal("\"0\"")),
        ("String(-5n << -(2n ** 70n))", normal("\"-1\"")),
        (
            "String(0n ** (2n ** 64n) + 0n << (2n ** 64n))",
            normal("\"0\""),
        ),
        ("String((-1n) ** (2n ** 70n + 1n))", normal("\"-1\"")),
        (
            "try { 2n ** -(2n ** 64n); } catch (e) { e.name }",
            normal("\"RangeError\""),
        ),
        (
            "String(18446744073709551615n ** 2n)",
            normal("\"340282366920938463426481119284349108225\""),
        ),
    ];
    let mut bad = Vec::new();
    for (source, expected) in cases {
        let got = eval_text(&mut agent, &first, source);
        if &got != expected {
            bad.push(format!("{source}: {got:?}, expected {expected:?}"));
        }
    }
    let all = Limits {
        bigint_bits: u64::MAX,
        steps_per_entry: u64::MAX,
        memory_bytes: u64::MAX,
        ..limits()
    };
    let mut agent = agent_with(all).unwrap();
    let realm = realm(&mut agent);
    for source in [
        "2n ** 18446744073709551615n",
        "3n ** (2n ** 64n)",
        "1n << 18446744073709551615n",
        "(2n ** 64n) << 18446744073709551615n",
    ] {
        let got = eval_text(&mut agent, &realm, source);
        if got != Outcome::Terminated(Termination::MemoryBudget) {
            bad.push(format!("all limits largest: {source}: {got:?}"));
        }
        let next = eval_text(&mut agent, &realm, "String(1n << 3n)");
        if next != normal("\"8\"") {
            bad.push(format!("after {source}: {next:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Every operator is charged its own cost: the steps of an entry on operands of 2,000 limbs less
/// those of the same entry on operands of one limb equal the difference of the operator's
/// `<op>_cost` (`+ - * / % ** << >> & | ^`, `~`, `++` and `--`).
#[test]
fn each_operator_is_charged_its_own_cost() {
    use swell_num::bigint::{
        BigInt, add_cost, bitwise_cost, div_cost, mul_cost, pow_cost, rem_cost, shift_cost,
        sub_cost,
    };
    let roomy = Limits {
        steps_per_entry: 1 << 30,
        ..limits()
    };
    let value = |limbs: usize| {
        let mut digits = vec![u64::MAX; limbs - 1];
        digits.push(0x1fff_ffff_ffff_ffff);
        BigInt::from_limbs(&digits, false).unwrap()
    };
    let two = BigInt::from_u64(2).unwrap();
    let sixty_four = BigInt::from_u64(64).unwrap();
    let cost = |form: &str, limbs: usize| -> u64 {
        let n = limbs as u64;
        let v = value(limbs);
        match form {
            "a + b" => add_cost(n, n).limb_ops,
            "a - b" => sub_cost(n, n).limb_ops,
            "a * b" => mul_cost(n, n).limb_ops,
            "a / b" => div_cost(n, n).limb_ops,
            "a % b" => rem_cost(n, n).limb_ops,
            "a / 7n" => div_cost(n, 1).limb_ops,
            "a ** 2n" => pow_cost(&v, &two).limb_ops,
            "a << 64n" => shift_cost(&v, &sixty_four, true).limb_ops,
            "a >> 64n" => shift_cost(&v, &sixty_four, false).limb_ops,
            "a & b" | "a | b" | "a ^ b" => bitwise_cost(n, n).limb_ops,
            "~a" => bitwise_cost(n, 0).limb_ops,
            "c = a, c++" => add_cost(n, 1).limb_ops,
            "c = a, c--" => sub_cost(n, 1).limb_ops,
            _ => unreachable!(),
        }
    };
    let forms = [
        "a + b",
        "a - b",
        "a * b",
        "a / b",
        "a % b",
        "a / 7n",
        "a ** 2n",
        "a << 64n",
        "a >> 64n",
        "a & b",
        "a | b",
        "a ^ b",
        "~a",
        "c = a, c++",
        "c = a, c--",
    ];
    let mut steps = [Vec::new(), Vec::new()];
    for (k, limbs) in [1, LONG].into_iter().enumerate() {
        let (mut agent, realm) = agent_with_operands(roomy, limbs);
        for form in forms {
            let (outcome, spent) =
                with_steps(&mut agent, &realm, &format!("var c; c = ({form}); 1"));
            assert_eq!(outcome, normal("1"), "{form} at {limbs} limbs");
            steps[k].push(spent);
        }
    }
    let mut bad = Vec::new();
    for (i, form) in forms.iter().enumerate() {
        let measured = steps[1][i] - steps[0][i];
        let expected = cost(form, LONG) - cost(form, 1);
        if measured != expected {
            bad.push(format!(
                "{form}: {measured} steps more, cost {expected} more"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The temporary of `~` is charged while its record is made, as that of a product is
/// ([`the_temporary_of_a_product_is_charged`]): `~a` of 2,000 limbs holds `bitwise_cost(2000,
/// 0)` result limbs, 8 bytes each, while its record is charged. With a budget of
/// the reading before, the record, the temporary and 4 KiB, it is made; with half the
/// temporary and no 4 KiB, the run ends in `Terminated(MemoryBudget)`.
#[test]
fn the_temporary_of_not_is_charged() {
    // The operand, 2^127,999 of 2,000 limbs, made by one shift: its setup peaks at the shift's
    // record and temporary, below the room of the entry of `~` (the reading with the operand,
    // its record and half its temporary), also where every safe point collects.
    let setup = "var a = 1n << 127999n, c = null; 1";
    let roomy = Limits {
        steps_per_entry: 1 << 26,
        ..limits()
    };
    let cost = swell_num::bigint::bitwise_cost(LONG as u64, 0);
    let temporary = (cost.scratch_limbs + cost.result_limbs) * 8;
    let record = cost.result_limbs * 8;
    let at = |room: u64| -> (u64, Outcome) {
        let mut agent = agent_with(Limits {
            memory_bytes: room,
            ..roomy
        })
        .unwrap();
        let realm = realm(&mut agent);
        assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
        let before = agent.heap_bytes().unwrap();
        (before, eval_text(&mut agent, &realm, "c = ~a; 1"))
    };
    let (before, outcome) = at(roomy.memory_bytes);
    assert_eq!(outcome, normal("1"));
    println!("~a: heap_bytes {before}, record {record}, temporary {temporary}");
    assert_eq!(at(before + record + temporary + 4_096).1, normal("1"));
    assert_eq!(
        at(before + record + temporary / 2).1,
        Outcome::Terminated(Termination::MemoryBudget)
    );
}

/// With a collection at every safe point: both operands of each operator made by `valueOf`
/// and held by nothing else (the right one's `valueOf` allocates), the left operand of a
/// compound assignment on a property whose getter allocates, and the old value of `x++` made
/// by `valueOf`. The chain and the flat sum are
/// [`a_chain_and_a_flat_sum_of_operations_survive_a_collection`]: together the two read 1.96
/// CPU seconds with a collection at every safe point.
#[test]
fn operands_held_only_by_the_operation_survive_a_collection() {
    let mut source = String::from(
        "var r = [];\n\
         function alloc() { var a = []; for (var i = 0; i < 5; i++) a.push({ i: i }); return a; }\n",
    );
    for operator in ["+", "-", "*", "/", "%", "**", "<<", ">>", "&", "|", "^"] {
        source.push_str(&format!(
            "r.push(String(({{ valueOf() {{ return 6n * 7n; }} }}) {operator} \
             ({{ valueOf() {{ alloc(); return 5n * 1n; }} }})));\n"
        ));
    }
    source.push_str(
        "var o = { get p() { alloc(); return 6n * 7n; }, set p(v) { this.v = v; } };\n\
         o.p += 5n * 1n; r.push(String(o.v));\n\
         o.p -= { valueOf() { alloc(); return 2n * 1n; } }; r.push(String(o.v));\n\
         r.push((function () { var x = { valueOf() { return 6n * 7n; } }; return [x++, (alloc(), 0), x++].join(); })());\n\
         r.join()",
    );
    assert_eq!(
        run(limits(), &source),
        normal("\"47,37,210,8,2,130691232,1344,1,0,47,47,47,40,42,0,43\"")
    );
}

/// With a collection at every safe point: a chain of operations each on the result of the one
/// before, and a flat sum of 500 terms (one of 1,000 is past `parser_nesting` 1,000).
#[test]
fn a_chain_and_a_flat_sum_of_operations_survive_a_collection() {
    let mut source = String::from("var r = [];\n");
    let iterations: u64 = if cfg!(feature = "collect-every-safe-point") {
        50
    } else {
        1_000
    };
    let mut x: u64 = 1;
    for _ in 0..iterations {
        x = (x * 3 + 1) % 1_000_000_007;
    }
    source.push_str(&format!(
        "var x = 1n; for (var i = 0; i < {iterations}; i++) x = (x * 3n + 1n) % 1000000007n;\n\
         r.push(String(x));\n"
    ));
    let terms = if cfg!(feature = "collect-every-safe-point") {
        100
    } else {
        500
    };
    source.push_str(&format!(
        "r.push(String(1n{}));\nr.join()",
        " + 1n".repeat(terms - 1)
    ));
    assert_eq!(
        run(limits(), &source),
        Outcome::Normal(format!("\"{x},{terms}\""))
    );
}

/// A loop of BigInt operations holds nothing after it: run three times, each followed by a
/// collection, the third leaves `heap_bytes()` and `live_bytes()` exactly where the second left
/// them (a charge of a temporary that was not given back would stay in `heap_bytes()`, 16 bytes
/// or more an operation). The first run is not compared: in the default mode the BigInt arena grows
/// once more in the second run (by 4 MiB at 10,000 iterations; the reading is the same from
/// the second run to the fifth), and an arena's capacity stays charged. 2,000
/// iterations, 20 with a collection at every safe point: 10,000 and 100 read 2.2 and 4.6 CPU
/// seconds.
#[test]
fn a_loop_of_operations_leaves_no_charge() {
    let n = if cfg!(feature = "collect-every-safe-point") {
        20
    } else {
        2_000
    };
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let source = format!(
        "var x = 0n; for (var i = 0; i < {n}; i++) {{ x = x + 1n; x = ~x; x = -x; x++; x = x * 1n; }} \
         String(x === {}n)",
        3 * n
    );
    let mut readings = Vec::new();
    for _ in 0..3 {
        assert_eq!(eval_text(&mut agent, &realm, &source), normal("\"true\""));
        agent.collect().unwrap();
        readings.push((agent.heap_bytes().unwrap(), agent.live_bytes().unwrap()));
    }
    assert_eq!(readings[2], readings[1], "{readings:?}");
}

/// A Number through `~`, `++` and `--` answers as before the BigInt arms: NaN, −0, 2^31, 2^32,
/// 2^53, a fraction, an infinity, a String, `null`, `undefined` and an object.
#[test]
fn numbers_through_bit_not_and_increment() {
    strings(&[
        (
            "[~NaN, ~-0, ~2147483648, ~4294967296, ~9007199254740992, ~1.5, ~-1.5, ~Infinity, \
             ~\"5\", ~{ valueOf() { return 3; } }, ~null, ~undefined].join()",
            "-1,-1,2147483647,-1,-1,-2,0,-1,-6,-4,-1,-1",
        ),
        (
            "var r = [], x;\n\
             x = -0; x++; r.push(x); x = -0; x--; r.push(x);\n\
             x = \"5\"; var y = x++; r.push(typeof y, y, x);\n\
             x = NaN; x++; r.push(x);\n\
             x = 9007199254740992; x++; r.push(x === 9007199254740992);\n\
             x = { valueOf() { return 3; } }; y = x--; r.push(y, x);\n\
             x = \"a\"; x++; r.push(x); x = null; y = x++; r.push(y, x); x = undefined; x--; r.push(x);\n\
             x = 2147483647; x++; r.push(x); x = 1.5; --x; r.push(x);\n\
             r.join()",
            "1,-1,number,5,6,NaN,true,3,2,NaN,0,1,NaN,2147483648,0.5",
        ),
    ]);
}

/// The sources the shared test `bigint_values::no_script_with_a_bigint_reaches_an_engine_fault`
/// gives this story end in the specification's answer or error, not only in no fault.
#[test]
fn the_shared_sources_of_this_story_answer_the_specification() {
    let cases = [
        ("1n | 0", "TypeError"),
        ("1n + 1n", "bigint 2"),
        ("1n + 1", "TypeError"),
        ("1n - 1n", "bigint 0"),
        ("1n * 2n", "bigint 2"),
        ("1n / 1n", "bigint 1"),
        ("1n % 1n", "bigint 0"),
        ("1n ** 1n", "bigint 1"),
        ("1n << 1n", "bigint 2"),
        ("1n >> 1n", "bigint 0"),
        ("1n >>> 1n", "TypeError"),
        ("1n & 1n", "bigint 1"),
        ("1n ^ 1n", "bigint 0"),
        ("~1n", "bigint -2"),
        ("var x = 1n; x++", "bigint 1"),
        ("var x = 1n; ++x", "bigint 2"),
        ("var x = 1n; x--", "bigint 1"),
        ("var x = 1n; x += 1n", "bigint 2"),
    ];
    let mut source = String::from(
        "var r = [];\n\
         function t(s) { try { var v = eval(s); r.push(typeof v + \" \" + String(v)); } \
         catch (e) { r.push(e.name); } }\n",
    );
    for (form, _) in cases {
        source.push_str(&format!("t(\"{form}\");\n"));
    }
    source.push_str("r.join()");
    let expected: Vec<&str> = cases.iter().map(|(_, answer)| *answer).collect();
    assert_eq!(
        run(limits(), &source),
        Outcome::Normal(format!("\"{}\"", expected.join(",")))
    );
}

/// Postfix and prefix `++` and `--` of a BigInt on every kind of reference, where the BigInt arm
/// of `increment` meets the compiler's code: a closure variable, a local, a property and an
/// element with a getter and a setter that log, a `super` property and a private field. The
/// postfix forms answer the old BigInt, each getter runs once and each setter gets the new
/// BigInt.
#[test]
fn postfix_and_prefix_on_every_kind_of_reference() {
    let source = r#"
var log = [], r = [];
function mk() { var v = 5n; return [function () { return v++; }, function () { return v--; }, function () { return v; }]; }
var f = mk(); r.push([f[0](), f[0](), f[1](), f[2]()].join());
var x = 5n; r.push([x++, x--, ++x, --x, x, typeof x++, x].join());
var o = { v: 5n, get p() { log.push("g"); return this.v; }, set p(w) { log.push("s" + w); this.v = w; } };
r.push([o.p++, o.p--, typeof o.p++, o.v].join());
var e = { v: 5n };
Object.defineProperty(e, "0", { get() { log.push("G"); return this.v; }, set(w) { log.push("S" + w); this.v = w; } });
r.push([e[0]++, e[0]--, e.v].join());
class P { constructor() { this.v = 5n; } get p() { log.push("h"); return this.v; } set p(w) { log.push("t" + w); this.v = w; } }
class Q extends P { m() { return [super.p++, super.p--, typeof super.p--, this.v].join(); } }
r.push(new Q().m());
class K { #f = 5n; m() { return [this.#f++, this.#f--, ++this.#f, typeof this.#f--, this.#f].join(); } }
r.push(new K().m());
r.join(";") + "|" + log.join()
"#;
    assert_eq!(
        run(limits(), source),
        normal(
            "\"5,6,7,6;5,6,6,5,5,bigint,6;5,6,bigint,6;5,6,5;5,6,bigint,4;5,6,6,bigint,5|\
             g,s6,g,s5,g,s6,G,S6,G,S5,h,t6,h,t5,h,t4\""
        )
    );
}

/// The compound assignments `**= <<= >>= &= |= ^= %= >>>=` of a BigInt on every kind of
/// reference (a local, a closure variable, a property and an element with a getter and a setter
/// that log, a `super` property, a private field), with the right operand an object whose
/// `valueOf` logs and throws: the getter runs, then the `valueOf`, its throw propagates and no
/// setter runs. With a `valueOf` that answers 3n the operation's value is stored; `>>>=` throws
/// its TypeError after the right operand's `valueOf` ran and stores nothing.
#[test]
fn compound_assignments_on_every_kind_of_reference() {
    let operators: &[(&str, &str)] = if cfg!(feature = "collect-every-safe-point") {
        &[("%", "2"), (">>>", "")]
    } else {
        &[
            ("**", "125"),
            ("<<", "40"),
            (">>", "0"),
            ("&", "1"),
            ("|", "7"),
            ("^", "6"),
            ("%", "2"),
            (">>>", ""),
        ]
    };
    // (template, whether a getter and a setter log)
    let kinds: &[(&str, bool)] = &[
        (
            "var x = 5n; try { x OP= RHS; } catch (e) { C(e); } return String(x);",
            false,
        ),
        (
            "var x = 5n; var g = function () { x OP= RHS; }; try { g(); } catch (e) { C(e); } \
             return String(x);",
            false,
        ),
        (
            "var o = new P(); try { o.p OP= RHS; } catch (e) { C(e); } return String(o.v);",
            true,
        ),
        (
            "var o = { v: 5n }; Object.defineProperty(o, \"0\", { get() { log.push(\"g\"); \
             return this.v; }, set(w) { log.push(\"s\"); this.v = w; } }); \
             try { o[0] OP= RHS; } catch (e) { C(e); } return String(o.v);",
            true,
        ),
        (
            "class S extends P { m() { super.p OP= RHS; } } var o = new S(); \
             try { o.m(); } catch (e) { C(e); } return String(o.v);",
            true,
        ),
        (
            "class K { #f = 5n; m() { this.#f OP= RHS; } f() { return this.#f; } } \
             var k = new K(); try { k.m(); } catch (e) { C(e); } return String(k.f());",
            false,
        ),
    ];
    let mut source = String::from(
        "var r = [], log = [];\n\
         function T(f) { log = []; var back; try { back = f(); } catch (e) { back = \"out:\" + e; } \
         r.push(back + \"|\" + log.join()); }\n\
         function C(e) { log.push(\"c:\" + (typeof e === \"object\" ? e.name : e)); }\n\
         function R() { return { valueOf() { log.push(\"v\"); throw \"boom\"; } }; }\n\
         function Q() { return { valueOf() { log.push(\"v\"); return 3n; } }; }\n\
         class P { constructor() { this.v = 5n; } get p() { log.push(\"g\"); return this.v; } \
         set p(w) { log.push(\"s\"); this.v = w; } }\n",
    );
    let mut expected = Vec::new();
    for &(operator, value) in operators {
        for &(template, logs) in kinds {
            for rhs in ["R()", "Q()"] {
                let body = template.replace("OP", operator).replace("RHS", rhs);
                source.push_str(&format!("T(function () {{ {body} }});\n"));
                let get = if logs { "g," } else { "" };
                expected.push(match (rhs, operator) {
                    ("R()", _) => format!("5|{get}v,c:boom"),
                    (_, ">>>") => format!("5|{get}v,c:TypeError"),
                    _ if logs => format!("{value}|g,v,s"),
                    _ => format!("{value}|v"),
                });
            }
        }
    }
    source.push_str("r.join(\";\")");
    let got = run(limits(), &source);
    let want = Outcome::Normal(format!("\"{}\"", expected.join(";")));
    if got != want {
        let text = format!("{got:?}");
        let lines: Vec<&str> = text.split(';').collect();
        let wrong: Vec<String> = expected
            .iter()
            .enumerate()
            .filter(|(i, e)| lines.get(*i).is_none_or(|l| !l.contains(e.as_str())))
            .map(|(i, e)| format!("{i}: want {e}, got {:?}", lines.get(i)))
            .collect();
        panic!("{}\n{text}", wrong.join("\n"));
    }
}

/// The logical assignments with a BigInt: 0n is falsy and not nullish, 1n is truthy, and the
/// right operand is stored only where the operator says.
#[test]
fn logical_assignments_with_a_bigint() {
    strings(&[(
        "[(function () { var a = 0n; a ||= 1n; return a; })(), \
          (function () { var a = 1n; a ||= 2n; return a; })(), \
          (function () { var a = 0n; a ??= 1n; return a; })(), \
          (function () { var a = null; a ??= 1n; return a; })(), \
          (function () { var a = 1n; a &&= 2n; return a; })(), \
          (function () { var a = 0n; a &&= 2n; return a; })()].join()",
        "1,1,0,1,2,0",
    )]);
}

/// Shifts and powers by counts that do not fit 64 bits, and by a count of `bigint_bits` and one
/// over (the test limits, 2^20): each answers the specification's value or the RangeError of
/// the limit, and the entry's steps show no long work (fewer than 1,000 where the error is
/// made and read, against the 16,385 of a shift to the limit).
#[test]
fn shifts_and_powers_by_counts_that_do_not_fit() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let catch = |form: &str| {
        format!(
            "try {{ {form}; \"none\"; }} catch (e) {{ e.message.indexOf(\"bigint_bits\") >= 0 ? \
             \"limit\" : e.name }}"
        )
    };
    let cases: Vec<(String, &str, u64)> = vec![
        ("String(1n >> (2n ** 64n))".to_string(), "\"0\"", 200),
        ("String(-1n >> (2n ** 64n))".to_string(), "\"-1\"", 200),
        ("String(0n << (2n ** 64n))".to_string(), "\"0\"", 200),
        ("String(1n << -(2n ** 64n))".to_string(), "\"0\"", 200),
        ("String(-1n << -(2n ** 64n))".to_string(), "\"-1\"", 200),
        ("String(0n ** 0n)".to_string(), "\"1\"", 200),
        ("String(0n ** (2n ** 64n))".to_string(), "\"0\"", 200),
        ("String(1n ** (2n ** 64n))".to_string(), "\"1\"", 200),
        (
            "String((-1n) ** (2n ** 64n + 1n))".to_string(),
            "\"-1\"",
            200,
        ),
        (catch("1n << (2n ** 64n)"), "\"limit\"", 1_000),
        (catch("2n ** (2n ** 64n)"), "\"limit\"", 1_000),
        (catch("1n << 1048576n"), "\"limit\"", 1_000),
        (catch("1n << 1048577n"), "\"limit\"", 1_000),
        (catch("(-1n) >> -1048576n"), "\"limit\"", 1_000),
        ("typeof (1n << 1048575n)".to_string(), "\"bigint\"", 20_000),
    ];
    let mut bad = Vec::new();
    for (source, expected, most) in &cases {
        let (outcome, steps) = with_steps(&mut agent, &realm, source);
        if outcome != Outcome::Normal(expected.to_string()) || steps >= *most {
            bad.push(format!("{source}: {outcome:?}, {steps} steps"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The lower bounds of `*` and `<<` at a limit, and `>>>` before any limit: with `bigint_bits`
/// 200,000 a product of two values of 127,997 bits (lower bound 255,993) throws before its
/// charge; with 64 a left shift by a negative count is a right shift whose result fits, while
/// the right shift by that count does not; `>>>` of a value over the limit, and at
/// `bigint_bits` 0, is the TypeError, not the RangeError.
#[test]
fn lower_bounds_of_multiply_and_shift_and_unsigned_shift_first() {
    let (mut agent, realm) = agent_with_operands(with_bits(200_000), LONG);
    let (outcome, steps) = with_steps(
        &mut agent,
        &realm,
        "try { a * b; \"none\" } catch (e) { e.name }",
    );
    assert_eq!(outcome, normal("\"RangeError\""));
    assert!(steps < 100, "{steps} steps");
    let cases: &[(u64, &str, Outcome)] = &[
        (
            64,
            "String(18446744073709551615n << -1n)",
            normal("\"9223372036854775807\""),
        ),
        (
            64,
            "String(18446744073709551616n << -1n)",
            normal("\"9223372036854775808\""),
        ),
        (64, "18446744073709551615n >> -1n", throw("RangeError")),
        (64, "18446744073709551616n >>> 0n", throw("TypeError")),
        (0, "1n >>> 0n", throw("TypeError")),
        (0, "0n >>> 0n", throw("TypeError")),
    ];
    let mut bad = Vec::new();
    for (bits, source, expected) in cases {
        let got = run(with_bits(*bits), source);
        if &got != expected {
            bad.push(format!("bits {bits}: {source}: {got:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A zero divisor is found after the right operand is converted: its `valueOf` runs (after the
/// left one's), then the RangeError, for `/`, `%`, `/=` and `%=`.
#[test]
fn division_by_zero_after_the_right_operand_is_converted() {
    let source = r#"
var log = [];
function t(f) { try { f(); log.push("none"); } catch (e) { log.push(e.name); } }
t(function () { return 1n / { valueOf() { log.push("v"); return 0n; } }; });
t(function () { return 1n % { valueOf() { log.push("v"); return 0n; } }; });
t(function () { var x = 1n; x /= { valueOf() { log.push("v"); return 0n; } }; });
t(function () { var x = 1n; x %= { valueOf() { log.push("v"); return 0n; } }; });
t(function () { return { valueOf() { log.push("l"); return 0n; } } / { valueOf() { log.push("v"); return 0n; } }; });
log.join()
"#;
    assert_eq!(
        run(limits(), source),
        normal("\"v,RangeError,v,RangeError,v,RangeError,v,RangeError,l,v,RangeError\"")
    );
}

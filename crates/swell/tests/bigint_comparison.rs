//! BigInts in the relational operators and in loose equality: IsLessThan
//! (`#sec-islessthan`, a String against a BigInt through StringToBigInt, a BigInt against a
//! BigInt, a BigInt against a Number exactly, NaN and the infinities) and IsLooselyEqual
//! (`#sec-islooselyequal`, a BigInt against a String through StringToBigInt, against a Number
//! by its mathematical value, against a Boolean through ToNumber, against an Object through
//! ToPrimitive), with the steps a comparison charges and the host's `bigint_bits` over the
//! temporary of StringToBigInt (`#sec-stringtobigint`; `docs/design/host-interface.md`,
//! decision 3). The expected values are literals: no operator of another story. Run also with
//! the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm};
use support::script::{Outcome, eval_text, run_both};
use swell::Limits;
use swell_num::bigint::from_radix_digits_cost;

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// `source` as written and in strict mode both answer `expected`.
fn both(source: &str, expected: Outcome) {
    let (sloppy, strict) = run_both(source);
    assert_eq!(sloppy, expected, "{source}");
    assert_eq!(strict, expected, "strict: {source}");
}

/// Each source answers `true` and `false` as the table says, as written and in strict mode:
/// the rows are one script per mode, an array of the sources joined, so that the table makes
/// two agents and not two per row. If the script answers otherwise, each row runs alone, so
/// the first wrong row names itself.
fn table(rows: &[(&str, bool)]) {
    let answer = |answer: bool| if answer { "true" } else { "false" };
    let sources: Vec<String> = rows
        .iter()
        .map(|(source, _)| format!("({source})"))
        .collect();
    let answers: Vec<&str> = rows.iter().map(|&(_, a)| answer(a)).collect();
    let script = format!("[{}].join()", sources.join(",\n"));
    let expected = normal(&format!("\"{}\"", answers.join(",")));
    let (sloppy, strict) = run_both(&script);
    if sloppy != expected || strict != expected {
        for &(source, a) in rows {
            both(source, normal(answer(a)));
        }
        panic!("the joined table answered {sloppy:?} and {strict:?}, not {expected:?}");
    }
}

/// The steps of each entry of `compares` (the source and its outcome), run one after another
/// in one agent of [`limits`] after the entry `setup`, which answers 1.
fn steps_of(setup: &str, compares: &[(&str, &str)]) -> Vec<u64> {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    compares
        .iter()
        .map(|&(source, answer)| {
            assert_eq!(
                eval_text(&mut agent, &realm, source),
                normal(answer),
                "{source}"
            );
            agent.last_entry_steps().unwrap()
        })
        .collect()
}

/// A hexadecimal text of exactly `limbs` limbs, top digit 1, with no `n`.
fn hex(limbs: usize) -> String {
    format!("0x1{}", "f".repeat(limbs * 16 - 1))
}

/// IsLessThan of two BigInts (BigInt::lessThan) and of a BigInt and a Number, exactly
/// (`#sec-islessthan`, the steps after ToNumeric): literals and Numbers only.
#[test]
fn relational_operators_on_bigints_and_numbers() {
    table(&[
        ("1n < 2n", true),
        ("2n < 1n", false),
        ("1n < 1n", false),
        ("-1n < 1n", true),
        ("1n > -1n", true),
        ("2n >= 2n", true),
        ("2n <= 1n", false),
        ("18446744073709551616n > 18446744073709551615n", true),
        ("-18446744073709551616n < -18446744073709551615n", true),
        ("9007199254740993n > 9007199254740992", true),
        ("9007199254740992 < 9007199254740993n", true),
        ("9007199254740993n < 9007199254740994", true),
        ("9007199254740992n >= 9007199254740992", true),
        ("9007199254740992n > 9007199254740992", false),
        ("-1n < -0", true),
        ("0n <= -0", true),
        ("0n < -0", false),
        ("0n >= 0", true),
        ("1n >= 1", true),
        ("1n > 0.5", true),
        ("1n < 1.5", true),
        ("1.5 > 1n", true),
        ("-1n > -1.5", true),
        ("0n < 5e-324", true),
        ("0n > -5e-324", true),
        ("1n <= 0.9999999999999999", false),
    ]);
}

/// IsLessThan answers undefined for NaN, so every relational operator answers false; ±∞ are
/// above and below every BigInt, also one of 401 decimal digits (more than 1,024 bits).
#[test]
fn comparisons_with_nan_and_the_infinities() {
    let long = format!("1{}", "0".repeat(400));
    table(&[
        ("1n < NaN", false),
        ("1n > NaN", false),
        ("1n <= NaN", false),
        ("1n >= NaN", false),
        ("NaN < 1n", false),
        ("NaN > 1n", false),
        ("NaN <= 1n", false),
        ("NaN >= 1n", false),
        ("1n < Infinity", true),
        ("1n > Infinity", false),
        ("Infinity > 1n", true),
        ("-Infinity < 1n", true),
        ("1n > -Infinity", true),
        ("1n <= -Infinity", false),
        (&format!("-Infinity < -{long}n"), true),
        (&format!("-{long}n > -Infinity"), true),
        (&format!("Infinity > {long}n"), true),
        (&format!("{long}n < Infinity"), true),
        (&format!("{long}n > 1.7976931348623157e308"), true),
        (&format!("-{long}n < -1.7976931348623157e308"), true),
        (&format!("1.7976931348623157e308 < {long}n"), true),
    ]);
}

/// A String against a BigInt in IsLessThan, either way, through StringToBigInt: a String that
/// is no StringIntegerLiteral is undefined, so `<` and `>=` both answer false. The temporary is
/// limited by `bigint_bits` before it is computed: with 1,000, a String of 400,000 decimal
/// digits compared with `1n` throws a RangeError whose message names `bigint_bits` (by `<` and
/// by `==`, which share StringToBigInt), while a short String still compares, the leading zeros
/// do not count, and a long String that is no StringIntegerLiteral answers undefined first.
#[test]
fn relational_operators_with_strings() {
    table(&[
        ("\"1\" < 2n", true),
        ("2n > \"1\"", true),
        ("\"2\" < 1n", false),
        ("\"0x10\" > 15n", true),
        ("15n < \"0x10\"", true),
        ("\"0x10\" > 16n", false),
        ("\"0b11\" >= 3n", true),
        ("\"0o17\" <= 15n", true),
        ("\" -5 \" < -4n", true),
        ("\"\" <= 0n", true),
        ("\"\" < 0n", false),
        ("\"18446744073709551616\" > 18446744073709551615n", true),
        ("\"1.5\" < 2n", false),
        ("\"1.5\" >= 2n", false),
        ("2n > \"1.5\"", false),
        ("2n <= \"1.5\"", false),
        ("\"x\" >= 0n", false),
        ("\"x\" < 0n", false),
        ("0n <= \"x\"", false),
        ("0n > \"x\"", false),
        ("\"1n\" < 2n", false),
        ("\"1n\" >= 2n", false),
        ("\"-0x1\" < 2n", false),
        ("\"-0x1\" >= 2n", false),
        ("\"1e3\" < 2000n", false),
        ("\"1e3\" >= 2000n", false),
        ("\"Infinity\" > 1n", false),
        ("\"Infinity\" <= 1n", false),
    ]);
    let small = Limits {
        steps_per_entry: 4_000_000,
        bigint_bits: 1_000,
        ..limits()
    };
    // One agent, an entry per source.
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    let named = "e instanceof RangeError && e.message.indexOf(\"bigint_bits\") >= 0";
    for (source, answer) in [
        (
            format!("try {{ \"1\".repeat(400000) < 1n; \"no throw\"; }} catch (e) {{ {named}; }}"),
            "true",
        ),
        (
            format!("try {{ 1n == \"1\".repeat(400000); \"no throw\"; }} catch (e) {{ {named}; }}"),
            "true",
        ),
        ("\"1\" < 2n".to_string(), "true"),
        ("\"0\".repeat(400000) + \"1\" < 2n".to_string(), "true"),
        ("\"1\".repeat(400000) + \"x\" < 1n".to_string(), "false"),
        ("\"1\".repeat(400000) + \"x\" >= 1n".to_string(), "false"),
        ("1n == \"1\".repeat(400000) + \"x\"".to_string(), "false"),
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            normal(answer),
            "{source}"
        );
    }
}

/// IsLooselyEqual of a BigInt and every other type: a String through StringToBigInt (a String
/// that is no StringIntegerLiteral is not equal), a Number by its mathematical value (NaN and
/// ±∞ are not equal), a Boolean through ToNumber, an Object through ToPrimitive, and nothing
/// else equal.
#[test]
fn loose_equality_across_types() {
    table(&[
        ("1n == 1", true),
        ("1 == 1n", true),
        ("1n != 1", false),
        ("1n == true", true),
        ("true == 1n", true),
        ("0n == false", true),
        ("2n == true", false),
        ("0n == \"\"", true),
        ("\"\" == 0n", true),
        ("1n == \"1\"", true),
        ("\"1\" == 1n", true),
        ("1n == \"0x1\"", true),
        ("1n == \" 1 \"", true),
        ("-1n == \"-1\"", true),
        ("1n != \"1n\"", true),
        ("\"1n\" != 1n", true),
        ("1n == \"1.0\"", false),
        ("1n == \"x\"", false),
        ("1n == { valueOf() { return 1n; } }", true),
        ("({ valueOf() { return 1n; } }) == 1n", true),
        ("1n == { valueOf() { return 1; } }", true),
        ("1n == { toString() { return \"1\"; } }", true),
        ("1n != Symbol()", true),
        ("Symbol() != 1n", true),
        ("1n != undefined", true),
        ("null != 0n", true),
        ("9007199254740993n != 9007199254740992", true),
        ("9007199254740992n == 9007199254740992", true),
        ("0n == -0", true),
        ("1n == 1.5", false),
        ("1n == NaN", false),
        ("NaN == 1n", false),
        ("1n == Infinity", false),
        ("-Infinity == -1n", false),
        ("18446744073709551616n == 18446744073709551616", true),
        ("18446744073709551616n == \"18446744073709551616\"", true),
        ("18446744073709551617n == \"18446744073709551616\"", false),
    ]);
}

/// A control run: two agents made alike, one binding two equal BigInts of one limb (16
/// hexadecimal digits) and the other of 10,000 limbs (160,000 digits), each from a literal of
/// its own. `a < b` costs 9,999 steps more in the second agent, a step per limb read past the
/// first, charged before they are read; `a > 1.5` costs 15 more (the limbs `cmp_f64_cost` reads
/// of a value of 16 limbs or more, past the first). In a third agent, whose `a` has 1,000 limbs,
/// the BigInt of a String of the same value is compared with `a` for 999 steps more than with
/// `1n`, whose length tells the answer, by `==` and by `<=`.
#[test]
fn a_comparison_of_long_bigints_is_charged_per_limb() {
    let setup = |limbs: usize| {
        let text = hex(limbs);
        format!("var a = {text}n, b = {text}n, c = 1n, s = \"{text}\"; 1")
    };
    let compares = [("a < b", "false"), ("a > 1.5", "true")];
    let short = steps_of(&setup(1), &compares);
    let long = steps_of(&setup(10_000), &compares);
    println!("steps of {compares:?}: one limb {short:?}, 10,000 limbs {long:?}");
    assert_eq!(long[0] - short[0], 9_999, "a < b");
    assert_eq!(long[1] - short[1], 15, "a > 1.5");
    let strings = [
        ("a == s", "true"),
        ("c == s", "false"),
        ("a <= s", "true"),
        ("c <= s", "true"),
    ];
    let with_strings = steps_of(&setup(1_000), &strings);
    println!("steps of {strings:?}, 1,000 limbs: {with_strings:?}");
    assert_eq!(
        with_strings[0] - with_strings[1],
        999,
        "a == s against c == s"
    );
    assert_eq!(
        with_strings[2] - with_strings[3],
        999,
        "a <= s against c <= s"
    );
}

/// The same form: `s < 1n` with `s` a String of 10,000 digits costs at least 9,999 steps more
/// than with a String of 1 digit, a step per code unit read; with 9,999 leading zeros before the
/// one digit exactly 9,999 more (the conversion of one significant digit costs the same), and
/// the 10,000 significant digits cost the limb operations of `from_radix_digits_cost` more than
/// that.
#[test]
fn a_string_compared_with_a_bigint_charges_per_code_unit() {
    let compare = [("s < 1n", "false")];
    let one = steps_of("var s = \"1\"; 1", &compare)[0];
    let digits = steps_of("var s = \"1\".repeat(10000); 1", &compare)[0];
    let zeros = steps_of("var s = \"0\".repeat(9999) + \"1\"; 1", &compare)[0];
    let ops = |n: u64| from_radix_digits_cost(n, 10).limb_ops;
    println!(
        "steps of s < 1n: 1 digit {one}, 10,000 digits {digits}, 9,999 zeros and 1 digit {zeros}; limb operations {} and {}",
        ops(10_000),
        ops(1)
    );
    assert!(digits - one >= 9_999, "{digits} - {one}");
    assert_eq!(zeros - one, 9_999);
    assert_eq!(digits - zeros, ops(10_000) - ops(1));
}

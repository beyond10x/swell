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

/// BigInt::lessThan at the edges of a limb (2^63, 2^64 - 1, 2^64, 2^64 + 1, 2^128,
/// 2^128 + 1 and their negatives), across signs and lengths, and -0n.
#[test]
fn bigint_orders_at_limb_edges() {
    table(&[
        ("9223372036854775808n > 9223372036854775807n", true),
        ("-9223372036854775808n < -9223372036854775807n", true),
        ("18446744073709551615n < 18446744073709551616n", true),
        ("18446744073709551617n > 18446744073709551616n", true),
        ("18446744073709551616n >= 18446744073709551616n", true),
        ("18446744073709551616n <= 18446744073709551616n", true),
        ("18446744073709551616n < 18446744073709551616n", false),
        ("18446744073709551616n > 18446744073709551616n", false),
        ("-18446744073709551616n < 1n", true),
        ("-1n < 18446744073709551616n", true),
        ("0n > -18446744073709551616n", true),
        ("-18446744073709551616n > -18446744073709551617n", true),
        (
            "340282366920938463463374607431768211456n > 340282366920938463463374607431768211455n",
            true,
        ),
        (
            "-340282366920938463463374607431768211456n < -340282366920938463463374607431768211455n",
            true,
        ),
        (
            "340282366920938463463374607431768211457n > 340282366920938463463374607431768211456n",
            true,
        ),
        (
            "-340282366920938463463374607431768211457n < -340282366920938463463374607431768211456n",
            true,
        ),
        (
            "340282366920938463463374607431768211456n > 18446744073709551617n",
            true,
        ),
        (
            "-340282366920938463463374607431768211456n < -18446744073709551617n",
            true,
        ),
        ("0n <= -0n", true),
        ("-0n >= 0n", true),
        ("0n < -0n", false),
        ("-0n < 0n", false),
    ]);
}

/// A BigInt against a Number exactly, in every operator and both orders: the
/// integers a Number cannot hold around 2^53, 2^63, 2^64 and 2^128, fractions on both sides,
/// the signed zeros, `Number.MIN_VALUE` and `Number.MAX_VALUE` against its exact BigInt and
/// 2^1024.
#[test]
fn bigint_against_numbers_exactly() {
    let max = "179769313486231570814527423731704356798070567525844996598917476803157260780028538760589558632766878171540458953514382464234321326889464182768467546703537516986049910576551282076245490090389328944075868508455133942304583236903222948165808559332123348274797826204144723168738177180919299881250404026184124858368";
    let above = "179769313486231570814527423731704356798070567525844996598917476803157260780028538760589558632766878171540458953514382464234321326889464182768467546703537516986049910576551282076245490090389328944075868508455133942304583236903222948165808559332123348274797826204144723168738177180919299881250404026184124858369";
    let below = "179769313486231570814527423731704356798070567525844996598917476803157260780028538760589558632766878171540458953514382464234321326889464182768467546703537516986049910576551282076245490090389328944075868508455133942304583236903222948165808559332123348274797826204144723168738177180919299881250404026184124858367";
    let two_1024 = "179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137216";
    let rows: Vec<(String, bool)> =
        vec![
        ("9007199254740993n < 9007199254740994".into(), true),
        ("9007199254740993n > 9007199254740992".into(), true),
        ("9007199254740993n <= 9007199254740992".into(), false),
        ("9007199254740993n >= 9007199254740994".into(), false),
        ("9007199254740993n == 9007199254740992".into(), false),
        ("9007199254740993n == 9007199254740994".into(), false),
        ("9007199254740994 > 9007199254740993n".into(), true),
        ("-9007199254740993n < -9007199254740992".into(), true),
        ("-9007199254740993n > -9007199254740994".into(), true),
        ("-9007199254740993n == -9007199254740992".into(), false),
        ("-9007199254740992 > -9007199254740993n".into(), true),
        ("9223372036854775807n < 9223372036854775807".into(), true),
        ("9223372036854775808n == 9223372036854775808".into(), true),
        ("9223372036854775807n == 9223372036854775807".into(), false),
        ("18446744073709551615n < 18446744073709551616".into(), true),
        ("18446744073709551615n == 18446744073709551615".into(), false),
        ("18446744073709551617n > 18446744073709551616".into(), true),
        ("18446744073709551617n == 18446744073709551616".into(), false),
        ("18446744073709551615n > 18446744073709549568".into(), true),
        ("-18446744073709551617n < -18446744073709551616".into(), true),
        ("-18446744073709551616 == -18446744073709551616n".into(), true),
        (
            "340282366920938463463374607431768211456n == 340282366920938463463374607431768211456"
                .into(),
            true,
        ),
        (
            "340282366920938463463374607431768211455n < 340282366920938463463374607431768211456"
                .into(),
            true,
        ),
        (
            "340282366920938463463374607431768211455n == 340282366920938463463374607431768211456"
                .into(),
            false,
        ),
        ("4503599627370495n < 4503599627370495.5".into(), true),
        ("4503599627370496n > 4503599627370495.5".into(), true),
        ("4503599627370495n == 4503599627370495.5".into(), false),
        ("-4503599627370495n > -4503599627370495.5".into(), true),
        ("-4503599627370496n < -4503599627370495.5".into(), true),
        ("-1n < -0.5".into(), true),
        ("-1n > -1.5".into(), true),
        ("-2n < -1.5".into(), true),
        ("2n > 1.5".into(), true),
        ("0n > -0.5".into(), true),
        ("0n < 0.5".into(), true),
        ("-0.5 < 0n".into(), true),
        ("0.5 > 0n".into(), true),
        ("1n > 0.9999999999999999".into(), true),
        ("1n < 1.0000000000000002".into(), true),
        ("0n == -0".into(), true),
        ("-0 == 0n".into(), true),
        ("-0 <= 0n".into(), true),
        ("-0 >= 0n".into(), true),
        ("-0 < 0n".into(), false),
        ("0n > -0".into(), false),
        ("-0n == 0".into(), true),
        ("0n < Number.MIN_VALUE".into(), true),
        ("0n > -Number.MIN_VALUE".into(), true),
        ("1n > Number.MIN_VALUE".into(), true),
        ("-1n < -Number.MIN_VALUE".into(), true),
        ("-1n > -Number.MIN_VALUE".into(), false),
        ("0n == Number.MIN_VALUE".into(), false),
        (format!("{max}n == Number.MAX_VALUE"), true),
        (format!("Number.MAX_VALUE == {max}n"), true),
        (format!("-{max}n == -Number.MAX_VALUE"), true),
        (format!("{max}n <= Number.MAX_VALUE"), true),
        (format!("{max}n < Number.MAX_VALUE"), false),
        (format!("{above}n > Number.MAX_VALUE"), true),
        (format!("{above}n == Number.MAX_VALUE"), false),
        (format!("{below}n < Number.MAX_VALUE"), true),
        (format!("-{below}n > -Number.MAX_VALUE"), true),
        (format!("{two_1024}n > Number.MAX_VALUE"), true),
        (format!("-{two_1024}n < -Number.MAX_VALUE"), true),
        (format!("{two_1024}n < Infinity"), true),
        (format!("{two_1024}n == Infinity"), false),
    ];
    let rows: Vec<(&str, bool)> = rows.iter().map(|(s, a)| (s.as_str(), *a)).collect();
    table(&rows);
}

/// NaN and both infinities in every relational operator and in `==` and `!=`.
#[test]
fn nan_and_infinities_in_every_operator() {
    table(&[
        ("1n >= Infinity", false),
        ("1n <= Infinity", true),
        ("Infinity >= 1n", true),
        ("Infinity <= 1n", false),
        ("-Infinity <= -1n", true),
        ("-Infinity >= -1n", false),
        ("-Infinity < 0n", true),
        ("0n < Infinity", true),
        ("1n != Infinity", true),
        ("1n == -Infinity", false),
        ("Infinity == 1n", false),
        ("1n != NaN", true),
        ("NaN != 1n", true),
        ("0n == NaN", false),
        ("0n < NaN", false),
        ("0n >= NaN", false),
        ("NaN <= 0n", false),
        ("NaN >= 0n", false),
    ]);
}

/// A BigInt against Booleans, `null`, `undefined`, a Symbol and objects through
/// ToPrimitive, both ways.
#[test]
fn bigint_against_other_types() {
    let threw = |source: &str, error: &str| {
        format!(
            "(function () {{ try {{ {source}; return false; }} catch (e) {{ return e instanceof {error}; }} }})()"
        )
    };
    let rows: Vec<(String, bool)> = vec![
        ("1n < true".into(), false),
        ("1n <= true".into(), true),
        ("0n < true".into(), true),
        ("false < 1n".into(), true),
        ("true >= 1n".into(), true),
        ("2n > true".into(), true),
        ("false == 0n".into(), true),
        ("null < 1n".into(), true),
        ("null >= 0n".into(), true),
        ("null <= 0n".into(), true),
        ("-1n < null".into(), true),
        ("null == 0n".into(), false),
        ("0n == null".into(), false),
        ("0n != null".into(), true),
        ("undefined < 1n".into(), false),
        ("undefined >= 1n".into(), false),
        ("1n <= undefined".into(), false),
        ("1n > undefined".into(), false),
        ("undefined == 0n".into(), false),
        ("1n == Symbol()".into(), false),
        ("Symbol.iterator != 0n".into(), true),
        (threw("1n < Symbol()", "TypeError"), true),
        (threw("Symbol() >= 1n", "TypeError"), true),
        (threw("1n > Symbol.iterator", "TypeError"), true),
        ("({ valueOf() { return 2n; } }) > 1n".into(), true),
        (
            "({ [Symbol.toPrimitive]() { return 2n; } }) > \"1\"".into(),
            true,
        ),
        (
            "\"3\" > { [Symbol.toPrimitive]() { return 2n; } }".into(),
            true,
        ),
        ("({ valueOf() { return \"2\"; } }) > 1n".into(), true),
        ("1n < { valueOf() { return 1.5; } }".into(), true),
        (
            "({ valueOf() { return 1n; }, toString() { return \"5\"; } }) < 2n".into(),
            true,
        ),
        (
            "1n == { valueOf() { return 1n; }, toString() { return \"5\"; } }".into(),
            true,
        ),
        ("1n == { valueOf() { return \"0x1\"; } }".into(), true),
        ("({ valueOf() { return \"0x1\"; } }) == 1n".into(), true),
        ("1n == { valueOf() { return Symbol(); } }".into(), false),
        ("0n == []".into(), true),
        ("[] == 0n".into(), true),
        ("0n == [0]".into(), true),
        ("1n == [1]".into(), true),
        ("1n == [2]".into(), false),
        (
            threw(
                "1n == { valueOf() { return {}; }, toString() { return {}; } }",
                "TypeError",
            ),
            true,
        ),
        (
            threw(
                "({ valueOf() { throw new RangeError(); } }) < 1n",
                "RangeError",
            ),
            true,
        ),
    ];
    let rows: Vec<(&str, bool)> = rows.iter().map(|(s, a)| (s.as_str(), *a)).collect();
    table(&rows);
}

/// The order of the two ToPrimitive calls of IsLessThan (LeftFirst) with a BigInt
/// from `valueOf`, observed by its side effects, and a throw in the second stopping the rest.
#[test]
fn left_first_with_bigints() {
    both(
        "var log = \"\"; \
         function v(n, r) { return { valueOf() { log += n; return r; } }; } \
         var a = v(\"a\", 1n), b = v(\"b\", \"2\"); \
         [a < b, a > b, a <= b, a >= b, a == b].join() + \":\" + log",
        normal("\"true,false,true,false,false:abababab\""),
    );
    both(
        "var log = \"\"; \
         var a = { valueOf() { log += \"a\"; return 1n; } }; \
         var b = { valueOf() { log += \"b\"; throw 7; } }; \
         try { a < b; } catch (e) { log += e; } \
         try { b < a; } catch (e) { log += e; } \
         try { a > b; } catch (e) { log += e; } \
         try { b >= a; } catch (e) { log += e; } \
         log",
        normal("\"ab7b7ab7b7\""),
    );
}

/// StringToBigInt (`#sec-stringtobigint`, StringIntegerLiteral) through `==` and
/// `<` in both orders: every white space and line terminator the grammar lists at either end,
/// the radix prefixes in both cases, the signs, and every form that is no literal.
#[test]
fn string_to_bigint_grammar() {
    let rows: &[(&str, bool)] = &[
        (
            r#"0n == "\t\n\v\f\r \u00a0\ufeff\u1680\u2000\u200a\u2028\u2029\u202f\u205f\u3000""#,
            true,
        ),
        (r#""  " == 0n"#, true),
        (r#"1n == "\ufeff\u00a01\u2028\u2029""#, true),
        (r#"1n == "\u180e1""#, false),
        (r#"1n == "1\u200b""#, false),
        (r#""0x10" == 16n"#, true),
        (r#""0X10" == 16n"#, true),
        (r#""0o7" == 7n"#, true),
        (r#""0O7" == 7n"#, true),
        (r#""0b1" == 1n"#, true),
        (r#""0B1" == 1n"#, true),
        (r#""0xAbC" == 2748n"#, true),
        (r#""0x" == 0n"#, false),
        (r#""0X" == 0n"#, false),
        (r#""0b" == 0n"#, false),
        (r#""0o" == 0n"#, false),
        (r#""-0x1" == -1n"#, false),
        (r#""+0x1" == 1n"#, false),
        (r#""-1" == -1n"#, true),
        (r#""+1" == 1n"#, true),
        (r#""-0" == 0n"#, true),
        (r#""+0" == 0n"#, true),
        (r#""-" == 0n"#, false),
        (r#""+" == 0n"#, false),
        (r#""1_0" == 10n"#, false),
        (r#""1n" == 1n"#, false),
        (r#""1.0" == 1n"#, false),
        (r#""1." == 1n"#, false),
        (r#"".1" == 0n"#, false),
        (r#""1e3" == 1000n"#, false),
        (r#""Infinity" == 1n"#, false),
        (r#""-Infinity" == -1n"#, false),
        (r#""0x1g" == 1n"#, false),
        (r#""0b2" == 2n"#, false),
        (r#""0o8" == 8n"#, false),
        (r#""00" == 0n"#, true),
        (r#""007" == 7n"#, true),
        (r#""0x007" == 7n"#, true),
        (r#""- 1" == -1n"#, false),
        (r#""1 1" == 11n"#, false),
        (r#""\ud800" == 0n"#, false),
        (r#""1\udc00" == 1n"#, false),
        (r#""\uff10" == 0n"#, false),
        (r#""0b-1" == -1n"#, false),
        (r#""--1" == 1n"#, false),
        (r#""+-1" == -1n"#, false),
        (r#""0x+1" == 1n"#, false),
        (r#"" 0x1 " == 1n"#, true),
        (r#""\n-12\n" == -12n"#, true),
        (r#""0xffffffffffffffff" == 18446744073709551615n"#, true),
        (r#""0x10000000000000000" == 18446744073709551616n"#, true),
        (r#""-18446744073709551617" == -18446744073709551617n"#, true),
        (r#""-18446744073709551617" < -18446744073709551616n"#, true),
        (r#"-18446744073709551616n > "-18446744073709551617""#, true),
        (r#"16n == "0x10""#, true),
        (r#"0n == "-0""#, true),
        (r#""0x" < 1n"#, false),
        (r#""0x" >= 1n"#, false),
        (r#""1_0" > 1n"#, false),
        (r#""1_0" <= 1n"#, false),
        (r#"1n < "\ud800""#, false),
        (r#"1n >= "\ud800""#, false),
        (r#""-" <= 0n"#, false),
        (r#""-" > 0n"#, false),
        (r#""0".repeat(100000) + "1" == 1n"#, true),
        (r#"1n < "0".repeat(100000) + "2""#, true),
        (r#""\u3000-7\u3000" < -6n"#, true),
    ];
    table(rows);
}

/// A BigInt that only an operand holds survives the `valueOf` call of the other
/// operand, which allocates (a collection at every safe point in the collect mode).
#[test]
fn a_fresh_bigint_operand_survives_value_of() {
    both(
        "var o = { valueOf() { var g = []; \
           for (var i = 0; i < 2; i++) { g.push({ i: i }); } return -(-1n); } }; \
         [o < -5n, o > -5n, o == -5n, -5n < o, o <= -18446744073709551616n, \
          o >= \"-1\" + \"0\", o < \"1\" + \"8446744073709551616\"].join()",
        normal("\"false,true,false,true,false,true,true\""),
    );
}

/// A `valueOf` that ends the run by the step budget in the middle of `x < y`, and
/// one that recurses through a comparison to the frame limit: neither faults, and the agent
/// runs a second script after each.
#[test]
fn a_comparison_ended_from_value_of_leaves_the_agent_usable() {
    let mut agent = agent_with(Limits {
        steps_per_entry: 300,
        reentry_depth: 16,
        ..limits()
    })
    .unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var o = { valueOf() { for (;;) {} } }; o < 1n"
        ),
        Outcome::Terminated(swell::Termination::StepBudget)
    );
    assert_eq!(eval_text(&mut agent, &realm, "\"1\" < 2n"), normal("true"));
    let deep = eval_text(
        &mut agent,
        &realm,
        "var p = { valueOf() { return p < \"1\" ? 0n : 2n; } }; p < 1n",
    );
    assert!(
        !matches!(deep, Outcome::Terminated(swell::Termination::EngineFault)),
        "{deep:?}"
    );
    assert_eq!(eval_text(&mut agent, &realm, "1n == \"1\""), normal("true"));
}

/// The entries of `rows` in one agent with `bigint_bits` `bits`, each answering as the row says;
/// `over(source)` answers `true` when `source` throws the RangeError that names `bigint_bits`.
fn bits_rows(bits: u64, rows: &[(String, &str)]) {
    let mut agent = agent_with(Limits {
        bigint_bits: bits,
        ..limits()
    })
    .unwrap();
    let realm = realm(&mut agent);
    for (source, answer) in rows {
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            normal(answer),
            "bigint_bits {bits}: {source}"
        );
    }
}

/// A source that answers `true` when `source` throws the RangeError naming `bigint_bits`, and
/// `"no throw"` when it does not throw.
fn over(source: &str) -> String {
    let named = "e instanceof RangeError && e.message.indexOf(\"bigint_bits\") >= 0";
    format!("try {{ {source}; \"no throw\"; }} catch (e) {{ {named}; }}")
}

/// `bigint_bits` over the temporary of StringToBigInt, the lower bound in every
/// radix. With 1,000: 2^996 (997 bits), 2^1000 - 1 and 10^300 (997 bits, whose upper bound is
/// 1,024) answer; 2^1000 (1,001 bits) throws in radix 2 and 16, where the lower bound is
/// exact. With 0, only 0n converts and a String that is no literal still answers first.
#[test]
fn bigint_bits_lower_bound_in_every_radix() {
    bits_rows(
        1_000,
        &[
            ("\"0x1\" + \"0\".repeat(249) > 1n".to_string(), "true"),
            ("\"0x\" + \"f\".repeat(250) > 1n".to_string(), "true"),
            ("\"0b1\" + \"0\".repeat(996) > 1n".to_string(), "true"),
            ("\"0o1\" + \"0\".repeat(332) > 1n".to_string(), "true"),
            ("\"1\" + \"0\".repeat(300) > 1n".to_string(), "true"),
            (over("\"0x1\" + \"0\".repeat(250) > 1n"), "true"),
            (over("\"0b1\" + \"0\".repeat(1000) > 1n"), "true"),
            ("\"1\".repeat(400) + \"x\" == 1n".to_string(), "false"),
        ],
    );
    bits_rows(
        0,
        &[
            ("\"0\" == 0n".to_string(), "true"),
            ("\"\" == 0n".to_string(), "true"),
            ("\"-0\" == 0n".to_string(), "true"),
            ("\"0x000\" < 1n".to_string(), "true"),
            ("\"x\" == 0n".to_string(), "false"),
            (over("\"1\" == 0n"), "true"),
            (over("\"0b1\" < 0n"), "true"),
        ],
    );
}

/// The limit `bigint_bits` is the bit length of a BigInt converted at run time
/// (`docs/design/host-interface.md`, the table of limits); the engine compares the lower bound
/// of an operation's result before it computes "and compares the exact length after"
/// (`docs/design/engine.md`, decision 6). With 1,000, 10^302 (1,004 bits, lower bound 997),
/// 10^302 - 1 (1,004 bits) and 2 * 8^333 (1,001 bits, lower bound 1,000) are over the limit,
/// so each conversion throws the RangeError, as a record of the same value would; 10^301 and
/// 10^301 - 1 (1,000 bits each) and 8^333 (2^999, 1,000 bits) are at the limit and answer.
#[test]
fn the_converted_temporary_is_limited_by_its_exact_length() {
    bits_rows(
        1_000,
        &[
            (over("\"1\" + \"0\".repeat(302) > 1n"), "true"),
            (over("1n == \"9\".repeat(302)"), "true"),
            (over("\"0o2\" + \"0\".repeat(333) > 1n"), "true"),
            ("\"1\" + \"0\".repeat(301) > 1n".to_string(), "true"),
            ("1n == \"9\".repeat(301)".to_string(), "false"),
            ("\"0o1\" + \"0\".repeat(333) > 1n".to_string(), "true"),
        ],
    );
}

/// 2^1000 (1,001 bits) and 2^1000 - 1 (1,000 bits) in decimal: 302 digits each, whose lower
/// bound (997) is under 1,000, so the exact length decides.
const P1000: &str = "10715086071862673209484250490600018105614048117055336074437503883703510511249361224931983788156958581275946729175531468251871452856923140435984577574698574803934567774824230985421074605062371141877954182153046474983581941267398767559165543946077062914571196477686542167660429831652624386837205668069376";
const P1000_LESS_1: &str = "10715086071862673209484250490600018105614048117055336074437503883703510511249361224931983788156958581275946729175531468251871452856923140435984577574698574803934567774824230985421074605062371141877954182153046474983581941267398767559165543946077062914571196477686542167660429831652624386837205668069375";

/// The exact length at its edge, with `bigint_bits` 1,000 (and 999 for
/// radix 16, where 250 digits reach 1,000 bits at most): a value of the limit's bits answers,
/// one of a bit more throws, in radix 2, 8, 10 and 16, with a sign, with leading zeros and
/// with white space around the digits, in every operator that converts a String and both
/// operand orders. The RangeError of the exact length is the one of the lower bound (one
/// constructor, one message). A String that is no literal and longer than the limit is still
/// undefined to `<` and not equal, with no throw. With `bigint_bits` `u64::MAX` (no maximum is
/// refused by `Agent::new`) a long String compares.
#[test]
fn the_exact_length_at_its_edge() {
    let (over_text, at_text) = (P1000, P1000_LESS_1);
    let setup = format!("var S = \"{over_text}\", T = \"{at_text}\"; 1");
    let mut rows: Vec<(String, &str)> = vec![
        (setup, "1"),
        ("\"0b1\" + \"0\".repeat(999) > 1n".into(), "true"),
        (over("\"0b1\" + \"0\".repeat(1000) > 1n"), "true"),
        ("\"0o1\" + \"0\".repeat(333) > 1n".into(), "true"),
        ("\"0o7\" + \"7\".repeat(332) > 1n".into(), "true"),
        (over("\"0o2\" + \"0\".repeat(333) > 1n"), "true"),
        (over("\"0O1\" + \"0\".repeat(334) > 1n"), "true"),
        ("T > 1n".into(), "true"),
        (over("S > 1n"), "true"),
        ("\"-\" + T < -1n".into(), "true"),
        (over("\"-\" + S < -1n"), "true"),
        (over("-1n == \"-\" + S"), "true"),
        ("\"+\" + T > 1n".into(), "true"),
        (over("\"+\" + S > 1n"), "true"),
        ("\"000\" + T > 1n".into(), "true"),
        (over("\"000\" + S > 1n"), "true"),
        (
            "\" \\n\\u3000\" + T + \"\\ufeff\\u2028\" > 1n".into(),
            "true",
        ),
        (
            over("\" \\n\\u3000\" + S + \"\\ufeff\\u2028\" > 1n"),
            "true",
        ),
        (over("\"\\t-000\" + S + \"\\u00a0\" > 1n"), "true"),
        (
            "[T < 1n, 1n < T, T > 1n, 1n > T, T <= 1n, 1n <= T, T >= 1n, 1n >= T, \
              T == 1n, 1n == T, T != 1n, 1n != T].join()"
                .into(),
            "\"false,true,true,false,false,true,true,false,false,false,true,true\"",
        ),
        (
            "var thrown = 0; \
             [function () { return S < 1n; }, function () { return 1n < S; }, \
              function () { return S > 1n; }, function () { return 1n > S; }, \
              function () { return S <= 1n; }, function () { return 1n <= S; }, \
              function () { return S >= 1n; }, function () { return 1n >= S; }, \
              function () { return S == 1n; }, function () { return 1n == S; }, \
              function () { return S != 1n; }, function () { return 1n != S; }] \
             .forEach(function (f) { try { f(); } catch (e) { \
               if (e instanceof RangeError && e.message.indexOf(\"bigint_bits\") >= 0) \
               { thrown++; } } }); thrown"
                .into(),
            "12",
        ),
        (
            "var exact, lower; \
             try { S < 1n; } catch (e) { exact = e; } \
             try { \"1\".repeat(400) < 1n; } catch (e) { lower = e; } \
             [exact.constructor === RangeError, lower.constructor === RangeError, \
              Object.getPrototypeOf(exact) === Object.getPrototypeOf(lower), \
              exact.message === lower.message].join()"
                .into(),
            "\"true,true,true,true\"",
        ),
        (
            "var U = S + \"x\"; [U < 1n, U >= 1n, 1n > U, 1n <= U, U == 1n, 1n != U].join()".into(),
            "\"false,false,false,false,false,true\"",
        ),
        (
            "var V = \"9\".repeat(302) + \"_\"; [V < 1n, V >= 1n, V == 1n].join()".into(),
            "\"false,false,false\"",
        ),
    ];
    bits_rows(1_000, &rows);
    rows.clear();
    rows.push(("\"0x8\" + \"0\".repeat(248) > 1n".into(), "true"));
    rows.push(("\"0x7\" + \"f\".repeat(249) > 1n".into(), "true"));
    rows.push((over("\"0x8\" + \"0\".repeat(249) > 1n"), "true"));
    rows.push((over("\"0X000\" + \"8\" + \"0\".repeat(249) == 1n"), "true"));
    rows.push((over("1n != \" 0xF\" + \"f\".repeat(249) + \" \""), "true"));
    bits_rows(999, &rows);
    bits_rows(
        u64::MAX,
        &[
            (format!("\"{over_text}\" > 1n"), "true"),
            ("\"7\".repeat(20000) > 1n".to_string(), "true"),
        ],
    );
}

/// The bytes live after the RangeError of the exact length are those after
/// the RangeError of the lower bound, and after an answer: three entries of one length, each
/// followed by a collection, read one `live_bytes()` and one `heap_bytes()` (a charge of the
/// temporary kept after the throw would show in the second); the agent answers after each.
#[test]
fn the_exact_length_leaves_no_bytes_live() {
    let mut agent = agent_with(Limits {
        bigint_bits: 1_000,
        ..limits()
    })
    .unwrap();
    let realm = realm(&mut agent);
    let setup = format!(
        "var S = \"{P1000}\", T = \"{P1000_LESS_1}\", L = \"1\".repeat(400); \
         function f1() {{ try {{ L < 1n; }} catch (e) {{ return 1; }} return 0; }} \
         function f2() {{ try {{ S < 1n; }} catch (e) {{ return 1; }} return 0; }} \
         function f3() {{ return T > 1n ? 1 : 0; }} 1"
    );
    assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
    let mut live = |source: &str| {
        assert_eq!(
            eval_text(&mut agent, &realm, source),
            normal("1"),
            "{source}"
        );
        agent.collect().unwrap();
        (agent.live_bytes().unwrap(), agent.heap_bytes().unwrap())
    };
    // Each function once first: whatever its first call makes stays alike in every reading.
    live("f1()");
    live("f2()");
    live("f3()");
    let lower = live("f1()");
    let exact = live("f2()");
    let answer = live("f3()");
    let again = live("f2()");
    assert_eq!(
        (exact, answer, again),
        (lower, lower, lower),
        "live and charged bytes after the lower bound's RangeError, the exact length's, an answer, the exact length's"
    );
}

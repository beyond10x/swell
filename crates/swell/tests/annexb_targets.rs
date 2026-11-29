//! Two web-compatibility forms of Annex B in non-strict code: a call as an assignment, update or
//! loop target (`#sec-runtime-errors-for-function-call-assignment-targets`: the call is
//! evaluated, then a `ReferenceError` is thrown where the reference would be put, and the right
//! side is never evaluated) and the initializer of a `var` in a for-in head
//! (`#sec-initializers-in-forin-statement-heads`: evaluated and assigned once, before the head's
//! expression). Written by `story:annexb-for-in-initializer-and-call-targets`. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, limits, realm};
use support::script::{Outcome, describe, eval, run};

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// The steps of the entry that evaluates `source` in a fresh agent and realm.
fn steps_of(source: &str) -> u64 {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let completion = eval(&mut agent, &realm, source);
    let steps = agent.last_entry_steps().unwrap();
    let outcome = describe(&mut agent, &realm, completion);
    assert!(
        matches!(outcome, Outcome::Normal(_)),
        "{source}: {outcome:?}"
    );
    steps
}

/// A script that runs `target` in a `try` after the declarations of `f`, which counts one in
/// `n`, and `g`, which counts ten: the answer is whether a `ReferenceError` was caught and the
/// count.
fn probe(target: &str) -> String {
    format!(
        "var n = 0; function f() {{ n += 1; return {{}}; }} function g() {{ n += 10; return 1; }} \
         var r; try {{ {target} }} catch (e) {{ r = e instanceof ReferenceError; }} r + \":\" + n"
    )
}

/// `#sec-runtime-errors-for-function-call-assignment-targets`: `f() = g()`, `f() += g()`, the
/// two updates before and after, and a for-in or for-of whose head is a call each call `f` once,
/// throw a `ReferenceError`, and never call `g`; a loop over nothing never evaluates its head's
/// call. The throw is a step of its own, and the right side, which the code holds but never
/// reaches, spends none.
#[test]
fn a_call_target_throws_a_reference_error_without_evaluating_the_right_side() {
    for target in [
        "f() = g();",
        "f() += g();",
        "f()++;",
        "++f();",
        "f()--;",
        "--f();",
        "for (f() in { a: 1, b: 2 }) g();",
        "for (f() of [1, 2]) g();",
        "(f()) = g();",
    ] {
        let outcome = run(limits(), &probe(target));
        assert_eq!(outcome, normal("\"true:1\""), "{target}");
    }
    for target in ["for (f() in {}) g();", "for (f() of []) g();"] {
        let outcome = run(limits(), &probe(target));
        assert_eq!(outcome, normal("\"undefined:0\""), "{target}");
    }
    let declarations = "function f() { return {}; } function g() { return 1; } ";
    let ignored = steps_of(&format!(
        "{declarations}try {{ f() = g(); }} catch (e) {{}}"
    ));
    let plain = steps_of(&format!("{declarations}try {{ f() = 1; }} catch (e) {{}}"));
    let called = steps_of(&format!("{declarations}try {{ f(); }} catch (e) {{}}"));
    println!("steps: f() = g() {ignored}, f() = 1 {plain}, f() {called}");
    assert_eq!(ignored, plain, "the right side was evaluated");
    assert!(ignored > called, "the throw was not charged a step");
}

/// `#sec-initializers-in-forin-statement-heads`: `function t() { for (var a = 7 in {}) {} return
/// a; }` answers 7 with the `var` hoisted (read above the loop it is `undefined`), the
/// initializer is evaluated once for a loop of three keys and before the head's expression, an
/// anonymous function in it takes the name of the `var`, and a script's `var` is a property of
/// the global object. Strict code, a `let` and a pattern keep their early errors.
#[test]
fn a_for_in_initializer_var_is_hoisted_and_assigned_once() {
    for (source, expected) in [
        (
            "function t() { for (var a = 7 in {}) {} return a; } t()",
            "7",
        ),
        (
            "function t() { var before = a; for (var a = 7 in {}) {} return before; } t()",
            "undefined",
        ),
        (
            "function t() { var n = 0; for (var a = (n++, 1) in { x: 0, y: 0, z: 0 }) {} \
             return n; } t()",
            "1",
        ),
        (
            "function t() { var seen; for (var a = 5 in seen = a, {}) {} return seen; } t()",
            "5",
        ),
        (
            "function t() { for (var h = function () {} in {}) {} return h.name; } t()",
            "\"h\"",
        ),
        (
            "for (var g = 3 in {}) {} g + \":\" + Object.getOwnPropertyNames(globalThis).includes(\"g\")",
            "\"3:true\"",
        ),
        (
            "function t() { for (var a = 7 in { k: 0 }) {} return a; } t()",
            "\"k\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
    for source in [
        "\"use strict\"; for (var a = 0 in {}) {}",
        "for (let a = 0 in {}) {}",
        "for (var [a] = 0 in {}) {}",
        "for (var a = 0 of []) {}",
    ] {
        assert!(
            matches!(run(limits(), source), Outcome::Errors(_)),
            "{source}"
        );
    }
}

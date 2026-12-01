//! The tables of `story:annexb-function-code-hoisting` (B.3.2.1, B.3.2.4, function code): each
//! test runs a table of scripts, each in a fresh agent, and lists every script whose answer is
//! not the one the steps of `#sec-web-compat-functiondeclarationinstantiation` give, so one run
//! shows all of them. The three tests of `block_functions.rs` hold the behaviour by the case;
//! these hold the candidate rule, the time and the place of the store, `with` and `arguments`.
#![cfg(test)]

use crate::support;

use support::host::limits;
use support::script::{Outcome, run};

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// `function f() { <body> } f()` for each row, as written (sloppy).
fn in_function(rows: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (body, expected) in rows {
        let source = format!("function f() {{ {body} }} f()");
        let got = run(limits(), &source);
        if got != normal(expected) {
            wrong.push(format!("{source}\n    expected {expected}, got {got:?}"));
        }
    }
    wrong
}

fn whole(rows: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (source, expected) in rows {
        let got = run(limits(), source);
        if got != normal(expected) {
            wrong.push(format!("{source}\n    expected {expected}, got {got:?}"));
        }
    }
    wrong
}

fn report(wrong: Vec<String>) {
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Item 1(a): a `with` body between the block and the function. The draft stores into the
/// function's VariableEnvironment, so no `with` object takes the store.
#[test]
fn a_with_body_between_the_block_and_the_var_does_not_take_the_store() {
    report(in_function(&[
        (
            "with ({}) { { function g() { return 1; } } } return typeof g;",
            "\"function\"",
        ),
        (
            "var o = { g: 0 }; with (o) { { function g() { return 1; } } } \
             return typeof g + \",\" + o.g;",
            "\"function,0\"",
        ),
        (
            "with ({}) { with ({ g: 0 }) { { function g() { return 1; } } } } return typeof g;",
            "\"function\"",
        ),
        (
            "{ function g() { return 1; } with ({}) { } } return typeof g;",
            "\"function\"",
        ),
        (
            "{ function g() { return 1; } with ({ h: 1 }) { h; } } return typeof g;",
            "\"function\"",
        ),
        (
            "var log = 0; var o = { set g(v) { log++; }, get g() { return 5; } }; \
             with (o) { { function g() {} } } return log + \",\" + typeof g;",
            "\"0,function\"",
        ),
    ]));
}

/// Item 1(b): `arguments`. test262's pinned `block-decl-func-skip-arguments.js` keeps the
/// arguments object when one is made; the draft's steps still store at the evaluation when no
/// arguments object is bound, and create the binding for an arrow function.
#[test]
fn a_block_function_named_arguments_stores_where_the_draft_says() {
    report(in_function(&[
        // test262 pin: the arguments object stays.
        (
            "{ function arguments() {} } return typeof arguments;",
            "\"object\"",
        ),
        (
            "var r = typeof arguments; { function arguments() {} } return r;",
            "\"object\"",
        ),
        (
            "var arguments; { function arguments() {} } return typeof arguments;",
            "\"object\"",
        ),
        // The draft: no arguments object (the body declares `arguments` as a function), the
        // var exists (a VarDeclaredName), and the evaluation stores into it.
        (
            "{ function arguments() { return 1; } } function arguments() { return 2; } \
             return arguments();",
            "1",
        ),
    ]));
    report(whole(&[
        (
            "function f(arguments) { { function arguments() {} } return typeof arguments; } f(1)",
            "\"number\"",
        ),
        (
            "function f(a = 1) { { function arguments() {} } return typeof arguments; } f()",
            "\"object\"",
        ),
        (
            "function f(...a) { { function arguments() {} } return typeof arguments; } f()",
            "\"object\"",
        ),
    ]));
}

/// A named deviation (`for-coordinator.md`, the omission line for
/// `sec-web-compat-functiondeclarationinstantiation`): an arrow function has no binding
/// `arguments`, and step 29.a.ii.1.a.i.2 of the draft, "Perform ! varEnv.CreateMutableBinding(F,
/// false)" is skipped for F `arguments`, but "When the FunctionDeclaration f is evaluated",
/// `funcEnv.SetMutableBinding(F, fobj, false)` would make the binding in the arrow's own
/// environment; names are resolved ahead of the run, so the store is not made and the
/// `arguments` the arrow reads is the enclosing function's (here the object, where the draft
/// answers the function).
#[test]
fn a_block_function_named_arguments_in_an_arrow_function_is_not_stored() {
    report(in_function(&[
        (
            "var h = () => { { function arguments() {} } return typeof arguments; }; return h();",
            "\"object\"",
        ),
        (
            "var h = () => { { function arguments() { return 1; } } \
             function arguments() { return 2; } return arguments(); }; return h();",
            "1",
        ),
    ]));
}

/// The hops of the store: a `var` of function code that a closure captures (so it lives in an
/// environment record), with a `try`, a `catch`, a loop and blocks with captured bindings between
/// the block and the function; a store a hop short writes another scope's slot.
#[test]
fn a_captured_var_is_stored_across_three_scopes_and_more() {
    report(in_function(&[
        (
            "var peek = () => typeof g; { let a = 1; { let b = 2; { let c = 3; \
             { function g() { return a + b + c; } } } } } return peek() + g();",
            "\"function6\"",
        ),
        (
            "var peek = () => g; { let a = 1; { let b = 2; { let c = 3; \
             { function g() { return a + b + c; } } } } } return peek()();",
            "6",
        ),
        (
            "var peek = () => typeof g; try { throw 1; } catch (e) { \
             for (let i = 0; i < 1; i++) { { let k = 1; { function g() { return k; } } } } } \
             return peek() + typeof g + g();",
            "\"functionfunction1\"",
        ),
        (
            "var u = 7, peek = () => [typeof g, u].join(); { let a = 1; { let b = 2; \
             { function g() { return a + b; } } } } return peek() + g();",
            "\"function,73\"",
        ),
    ]));
}

/// The place of the store (B.3.2.1): `with`, `arguments`, hops and the candidate rule.
#[test]
fn the_candidate_rule_holds_in_function_code() {
    report(in_function(&[
        ("{ function g() {} } return typeof g;", "\"function\""),
        (
            "var r = typeof g; { function g() {} } return r;",
            "\"undefined\"",
        ),
        (
            "var r; { r = typeof g; function g() {} } return r;",
            "\"function\"",
        ),
        (
            "{ let g = 1; { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "{ const g = 1; { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "{ class g {} { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "let g = 1; { function g() {} } return typeof g;",
            "\"number\"",
        ),
        (
            "const g = 1; { function g() {} } return typeof g;",
            "\"number\"",
        ),
        (
            "class g { static m() {} } { function g() {} } return typeof g.m;",
            "\"function\"",
        ),
        (
            "{ let g = 1; } { function g() {} } return typeof g;",
            "\"function\"",
        ),
        (
            "try { throw 1; } catch (g) { { function g() {} } } return typeof g;",
            "\"function\"",
        ),
        (
            "var r; try { throw 1; } catch (g) { { function g() {} } r = typeof g; } \
             return r + \",\" + typeof g;",
            "\"number,function\"",
        ),
        (
            "try { throw {}; } catch ({ g }) { { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "for (let g = 0; g < 1; g++) { { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "for (var g = 0; g < 1; g++) { { function g() {} } } return typeof g;",
            "\"number\"",
        ),
        (
            "for (const g of [1]) { { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "for (let g in { a: 1 }) { { function g() {} } } return typeof g;",
            "\"undefined\"",
        ),
        (
            "var g = 1; { function g() {} } return typeof g;",
            "\"function\"",
        ),
        (
            "function g() { return 1; } { function g() { return 2; } } return g();",
            "2",
        ),
        (
            "var g; function g() { return 1; } { function g() { return 2; } } return g();",
            "2",
        ),
        (
            "var r = []; { function g() { return 1; } } r.push(g()); \
             { function g() { return 2; } } r.push(g()); return r.join();",
            "\"1,2\"",
        ),
        (
            "var r = []; { function g() { return 1; } { function g() { return 2; } \
             r.push(g()); } r.push(g()); } r.push(g()); return r.join();",
            "\"2,1,1\"",
        ),
        (
            "switch (0) { case 0: function g() { return 1; } } return typeof g;",
            "\"function\"",
        ),
        ("if (true) function g() {} return typeof g;", "\"function\""),
        (
            "if (false) function g() {} return typeof g;",
            "\"undefined\"",
        ),
        (
            "if (false) function g() {} else function g() {} return typeof g;",
            "\"function\"",
        ),
        (
            "for (var i = 0; i < 1; i++) { function g() {} } return typeof g;",
            "\"function\"",
        ),
        (
            "try { function g() {} } catch (e) {} return typeof g;",
            "\"function\"",
        ),
        (
            "try { throw 1; } catch (e) { function g() {} } return typeof g;",
            "\"function\"",
        ),
        (
            "try {} finally { function g() {} } return typeof g;",
            "\"function\"",
        ),
        ("{ function* g() {} } return typeof g;", "\"undefined\""),
        (
            "{ async function g() {} } return typeof g;",
            "\"undefined\"",
        ),
        ("{ class g {} } return typeof g;", "\"undefined\""),
        (
            "var h = () => { { function g() {} } return typeof g; }; return h();",
            "\"function\"",
        ),
        (
            "return ({ m() { { function g() {} } return typeof g; } }).m();",
            "\"function\"",
        ),
        (
            "return ({ get m() { { function g() {} } return typeof g; } }).m;",
            "\"function\"",
        ),
        (
            "class C { constructor() { { function g() {} } this.t = typeof g; } } \
             return new C().t;",
            "\"undefined\"",
        ),
        (
            "function* h() { { function g() {} } yield typeof g; } return h().next().value;",
            "\"function\"",
        ),
        (
            "var out; async function h() { { function g() {} } out = typeof g; } h(); \
             return out;",
            "\"function\"",
        ),
        (
            "function h() { { function g() {} } return typeof g; } return h() + \",\" + typeof g;",
            "\"function,undefined\"",
        ),
        (
            "\"use strict\"; { function g() {} } return typeof g;",
            "\"undefined\"",
        ),
        (
            "{ function g() {} } return eval(\"typeof g\");",
            "\"function\"",
        ),
        (
            "{ function g() {} } eval(\"\"); return typeof g;",
            "\"function\"",
        ),
        (
            "eval(\"var q = 1\"); { function g() {} } return typeof g;",
            "\"function\"",
        ),
        (
            "{ function g() {} } eval(\"var g2 = 1\"); return typeof g + typeof g2;",
            "\"functionnumber\"",
        ),
    ]));
    report(whole(&[
        (
            "function f(g) { { function g() {} } return typeof g; } f(1)",
            "\"number\"",
        ),
        (
            "function f({ g }) { { function g() {} } return typeof g; } f({ g: 1 })",
            "\"number\"",
        ),
        (
            "function f(...g) { { function g() {} } return typeof g; } f(1)",
            "\"object\"",
        ),
        (
            "function f(a = () => typeof g) { { function g() {} } return a() + \",\" + typeof g; } \
             f()",
            "\"undefined,function\"",
        ),
        (
            "function f(a = eval(\"1\")) { { function g() {} } return typeof g; } f()",
            "\"function\"",
        ),
        (
            "function f(a = 1) { { function g() {} } { function g() { return 2; } } return g(); } f()",
            "2",
        ),
    ]));
}

/// Item 3: the time of the store, hops, duplicates.
#[test]
fn the_store_happens_where_the_declaration_is_evaluated() {
    let wrong = in_function(&[
        ("{ g = 1; function g() {} } return typeof g;", "\"number\""),
        (
            "var fs = []; for (var i = 0; i < 2; i++) { fs.push(g); function g() { return i; } } \
             return String(g === fs[1] && g !== fs[0]);",
            "\"true\"",
        ),
        (
            "L: { break L; function g() {} } return typeof g;",
            "\"undefined\"",
        ),
        (
            "var peek = () => typeof g; try { throw 1; } catch (e) { \
             for (let i = 0; i < 1; i++) { { let k = 1; { function g() { return k; } } } } } \
             return peek() + typeof g + g();",
            "\"functionfunction1\"",
        ),
        (
            "var peek = () => typeof g; { let a = 1; { let b = 2; { let c = 3; \
             { function g() { return a + b + c; } } } } } return peek() + g();",
            "\"function6\"",
        ),
        (
            "var r = []; { r.push(g()); function g() { return 1; } r.push(g()); \
             function g() { return 2; } r.push(g()); } return r.join() + \",\" + g();",
            "\"2,2,2,2\"",
        ),
        (
            "var r = []; { function g() { return 1; } function g() { return 2; } \
             function g() { return 3; } } return g();",
            "3",
        ),
        (
            "switch (1) { case 0: function g() { return 1; } case 1: function g() { return 2; } } \
             return g();",
            "2",
        ),
        (
            "var peek = () => g; { function g() { return 1; } function g() { return 2; } } \
             return peek()();",
            "2",
        ),
        (
            "var r = typeof g; with ({ g: 1 }) { r += typeof g; { function g() {} } r += typeof g; } \
             return r + typeof g;",
            "\"undefinednumbernumberfunction\"",
        ),
        (
            "var h = function g() { { function g() { return 1; } } return typeof g; }; return h();",
            "\"function\"",
        ),
        (
            "var h = function g() { return typeof g; }; return h();",
            "\"function\"",
        ),
    ]);
    let mut wrong = wrong;
    let errors = |source: &str| matches!(run(limits(), source), Outcome::Errors(_));
    for source in [
        "function f() { 'use strict'; { function g() {} function g() {} } }",
        "function f() { { function g() {} let g; } }",
        "function f() { { function* g() {} function g() {} } }",
        "function f() { switch (0) { case 0: function g() {} default: let g; } }",
        "function f() { { function g() {} function g() {} var g; } }",
        "function f() { { function g() {} function g() {} class g {} } }",
        "function f() { { function g() {} function* g() {} function g() {} } }",
        "function f() { { let g; function g() {} function g() {} } }",
        "function f() { try {} catch (g) { function g() {} } }",
        "function f() { try {} catch (g) { { function g() {} function g() {} } function g() {} } }",
        "function f() { { async function g() {} function g() {} } }",
    ] {
        if !errors(source) {
            wrong.push(format!("{source}\n    expected a SyntaxError"));
        }
    }
    for source in [
        "function f() { switch (0) { case 0: function g() {} default: function g() {} } }",
        "function f() { try {} catch (e) { { function g() {} function g() {} } } }",
        "function f() { try { function g() {} function g() {} } finally { function g() {} } }",
        "function f() { if (1) function g() {} else function g() {} }",
        "function f() { { function g() {} function g() {} function g() {} } }",
    ] {
        if errors(source) {
            wrong.push(format!("{source}\n    expected no error"));
        }
    }
    report(wrong);
}

/// The steps of a loop that enters a block function 300 times in function code (a count that keeps
/// the test under 2 CPU seconds with a collection at every safe point): with the copy (sloppy)
/// against the same loop in strict code, where the block function has no copy, and against the
/// same loop with no block function. Counts of steps, no time.
#[test]
fn the_copy_in_a_loop_costs_three_steps_for_each_entry() {
    use support::host::{agent_with, realm};
    use support::script::eval;
    let mut steps = Vec::new();
    for (directive, body) in [
        ("", "function g() {}"),
        ("'use strict';", "function g() {}"),
        ("", ""),
    ] {
        let mut agent = agent_with(limits()).unwrap();
        let realm = realm(&mut agent);
        let source = format!(
            "function f() {{ {directive} for (var i = 0; i < 300; i++) {{ {body} }} }} f()"
        );
        let _ = eval(&mut agent, &realm, &source);
        steps.push(agent.last_entry_steps().unwrap());
    }
    assert_eq!(steps[0] - steps[1], 898, "{steps:?}");
    assert_eq!(steps[0] - steps[2], 1_800, "{steps:?}");
}

/// Item 4: script and `Function` code on this head: the answers of the base, but for the first,
/// second and fourth script entries, which are those of `story:annexb-global-code-hoisting`
/// (B.3.2.2): a Block function of a non-strict script gets a `var` of the global object, also
/// over a `var` of the same name, and over a property the script itself redefines to a value
/// after the instantiation made it (it stays writable, so the store takes). The three eval answers are those of `story:annexb-eval-code-hoisting`
/// (B.3.2.3): a Block function of non-strict eval code, direct or indirect, gets a `var` of the
/// eval's VariableEnvironment.
#[test]
fn script_eval_and_function_constructor_code_answer_as_before() {
    report(whole(&[
        ("{ function g() {} } typeof g", "\"function\""),
        ("var g; { function g() {} } typeof g", "\"function\""),
        ("let g; { function g() {} } typeof g", "\"undefined\""),
        (
            "Object.defineProperty(globalThis, 'g', { value: 1 }); { function g() {} } typeof g",
            "\"function\"",
        ),
        (
            "Function(\"{ function g() { return 1; } } return typeof g\")()",
            "\"function\"",
        ),
        (
            "Function(\"g\", \"{ function g() { return 1; } } return typeof g\")(1)",
            "\"number\"",
        ),
        (
            "Function(\"with ({}) { { function g() {} } } return typeof g\")()",
            "\"function\"",
        ),
        (
            "function f() { eval(\"{ function g() {} }\"); return typeof g; } f()",
            "\"function\"",
        ),
        (
            "(0, eval)(\"{ function g() {} }\"); typeof g",
            "\"function\"",
        ),
        (
            "function f() { eval(\"var g; { function g() {} }\"); return typeof g; } f()",
            "\"function\"",
        ),
        (
            "function f() { { function g() {} } return eval(\"typeof g\"); } f()",
            "\"function\"",
        ),
    ]));
}

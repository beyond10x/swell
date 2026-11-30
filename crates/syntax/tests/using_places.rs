//! Adversary cases for the `using` and `await using` declarations of the parser: what each source
//! answers is written as a literal below, from the grammar and the early errors of the
//! specification (`#sec-let-and-const-declarations`, `#sec-for-in-and-for-of-statements`,
//! `#sec-switch-statement-static-semantics-early-errors`,
//! `#sec-scripts-static-semantics-early-errors`).

use swell_syntax::ledger::{Ledger, Stop};
use swell_syntax::{
    Failure, ParseOptions, SyntaxError, parse_dynamic_async_function, parse_dynamic_function,
    parse_eval, parse_eval_with, parse_module, parse_module_with, parse_script, parse_script_with,
};

const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn options() -> ParseOptions {
    ParseOptions { max_nesting: LIMIT }
}

/// `ok`, `held`, or `err: <first message>`.
fn answer<T>(result: Result<T, Vec<SyntaxError>>) -> String {
    match result {
        Ok(_) => "ok".to_string(),
        Err(errors) => {
            let first = errors
                .first()
                .map(|e| e.message.clone())
                .unwrap_or_default();
            if first.contains("is not supported before slice") {
                "held".to_string()
            } else {
                format!("err: {first}")
            }
        }
    }
}

fn script(text: &str) -> String {
    answer(parse_script(&units(text), options()))
}

fn strict(text: &str) -> String {
    answer(parse_script(
        &units(&format!("\"use strict\";\n{text}")),
        options(),
    ))
}

fn module(text: &str) -> String {
    answer(parse_module(&units(text), options()))
}

fn eval(text: &str) -> String {
    answer(parse_eval(&units(text), false, options()))
}

fn matches_expected(got: &str, expected: &str) -> bool {
    match expected {
        "ok" | "held" => got == expected,
        "err" => got.starts_with("err"),
        other => got == other,
    }
}

fn check(entry: fn(&str) -> String, cases: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (text, expected) in cases {
        let got = entry(text);
        if !matches_expected(&got, expected) {
            wrong.push(format!("{text:?}: expected {expected}, got {got}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Attack 1: every place the grammar allows a using declaration holds it.
#[test]
fn every_place_holds() {
    check(
        script,
        &[
            ("{ using x = null; }", "held"),
            ("function f(){ using x = null; }", "held"),
            ("var f = () => { using x = null; }", "held"),
            ("class C { static { using x = null; } }", "held"),
            ("class C { m(){ using x = null; } }", "held"),
            ("class C { static m(){ using x = null; } }", "held"),
            ("class C { get a(){ using x = null; return 1; } }", "held"),
            ("class C { constructor(){ using x = null; } }", "held"),
            ("({ m(){ using x = null; } })", "held"),
            ("function* g(){ using x = null; }", "held"),
            ("async function f(){ using x = null; }", "held"),
            ("async function* g(){ using x = null; }", "held"),
            ("async function f(){ await using x = null; }", "held"),
            ("async function* g(){ await using x = null; }", "held"),
            ("var f = async () => { await using x = null; }", "held"),
            ("var f = async () => { using x = null; }", "held"),
            ("for (using x = null;;) break;", "held"),
            ("for (using x of []) ;", "held"),
            ("for (using x of [], []) ;", "err"),
            ("async function f(){ for await (using x of []) ; }", "held"),
            (
                "async function f(){ for await (await using x of []) ; }",
                "held",
            ),
            ("async function f(){ for (await using x of []) ; }", "held"),
            (
                "async function f(){ for (await using x = null;;) break; }",
                "held",
            ),
            ("switch (0) { case 0: { using x = null; } }", "held"),
            ("switch (0) { default: { using x = null; } }", "held"),
            (
                "switch (0) { case 0: function f(){ using x = null; } }",
                "held",
            ),
            ("switch (0) { case 0: } { using x = null; }", "held"),
            (
                "function f(){ switch (0) { case 0: } using x = null; }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: default: } using x = null; }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: function g(){} } using x = null; }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: class K{} } { using x = null; } }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: class K{} } using x = null; }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: var q; } using x = null; }",
                "held",
            ),
            (
                "switch (0) { case 0: } function f(){ using x = null; }",
                "held",
            ),
            (
                "switch (0) { case 0: using x = null; }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "switch (0) { default: using x = null; }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "function f(){ switch (0) { case 0: f(); using x = null; } }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "function f(){ switch (0) { case 0: case 1: using x = null; } }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "function f(){ switch (0) { case 0: { } using x = null; } }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "async function f(){ switch (0) { case 0: await using x = null; } }",
                "err: an await using declaration is not allowed directly in a case or default clause",
            ),
            (
                "function f(){ switch (0) { case 0: switch (1) { case 1: } using x = null; } }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "function f(){ switch (0) { case 0: switch (1) { case 1: { using y = null; } } } }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: switch (1) { case 1: } } using x = null; }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: if (1) {} using x = null; } }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "function f(){ switch (0) { case 0: L: { } } using x = null; }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: x = () => { using y = null; }; } }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: x = function(){ using y = null; }; } }",
                "held",
            ),
            (
                "function f(){ switch (0) { case 0: x = class { static { using y = null; } }; } }",
                "held",
            ),
        ],
    );
}

/// Attack 2: the top level of a script.
#[test]
fn script_top() {
    check(
        script,
        &[
            (
                "using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            (
                "1; using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            (
                "'a'; using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            (
                "'a'; 'b'; using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            (
                "function f(){} using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            (
                "{} using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            (
                ";using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            ("{ using y = null; } using x = null;", "err"),
            ("if (1) { using y = null; }", "held"),
            ("class C {} using x = null;", "err"),
            ("var u; var v;\nusing x = null", "err"),
            ("function f(){ using y = null; } using x = null;", "err"),
            ("await using x = null;", "err"),
            ("async function f(){} await using x = null;", "err"),
            ("us\\u0069ng x = null;", "err"),
            ("function f(){ us\\u0069ng x = null; }", "err"),
            ("async function f(){ await us\\u0069ng x = null; }", "err"),
            ("async function f(){ \\u0061wait using x = null; }", "err"),
        ],
    );
    // a hold of a earlier statement does not hide an early error of a later one
    check(
        script,
        &[
            (
                "{ using y = null; }\nusing x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            ("{ using y = null; using y = null; }", "err"),
        ],
    );
}

/// Attack 2 in strict code and eval code, `Function` bodies and modules.
#[test]
fn other_entries() {
    check(
        strict,
        &[
            (
                "using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            ("{ using x = null; }", "held"),
            ("function f(){ using x = null; }", "held"),
            ("var using; using = 1; using\nx = 2; using[0] = 1;", "ok"),
            ("var using; for (using of []) ;", "ok"),
        ],
    );
    check(
        eval,
        &[
            (
                "using x = null;",
                "err: a using declaration is not allowed at the top level of a script",
            ),
            ("1; using x = null;", "err"),
            ("{ using x = null; }", "held"),
            ("function f(){ using x = null; }", "held"),
            ("var using; using\nx", "ok"),
            ("async function f(){ await using x = null; }", "held"),
        ],
    );
    check(
        module,
        &[
            ("using x = null;", "held"),
            ("1; using x = null;", "held"),
            ("{ using x = null; }", "held"),
            ("await using x = null;", "held"),
            ("function f(){ await using x = null; }", "err"),
            ("async function f(){ await using x = null; }", "held"),
            ("for (using x of []) ;", "held"),
            ("for (await using x of []) ;", "held"),
            ("for await (using x of []) ;", "held"),
            ("for await (await using x of []) ;", "held"),
            ("export using x = null;", "err"),
            ("export await using x = null;", "err"),
            ("using await = null;", "err"),
            ("using yield = null;", "err"),
            ("using let = null;", "err"),
            ("await using await = null;", "err"),
            (
                "switch (0) { case 0: using x = null; }",
                "err: a using declaration is not allowed directly in a case or default clause",
            ),
            (
                "switch (0) { case 0: await using x = null; }",
                "err: an await using declaration is not allowed directly in a case or default clause",
            ),
            ("using x = null; using x = null;", "err"),
            ("var using; using\nx", "ok"),
            ("var using; using[0] = 1;", "ok"),
            ("var using; using in {};", "ok"),
            ("var of; for (using of of [0]) ;", "ok"),
        ],
    );
    let mut wrong = Vec::new();
    let body = units;
    for (kind, text, expected) in [
        ("function", "using x = null;", "held"),
        ("function", "await using x = null;", "err"),
        ("function", "{ using x = null; }", "held"),
        ("function", "switch (0) { case 0: using x = null; }", "err"),
        ("function", "return; using x = null;", "held"),
        ("async", "await using x = null;", "held"),
        ("async", "using x = null;", "held"),
        ("async", "using x;", "err"),
    ] {
        let params: Vec<u16> = Vec::new();
        let got = match kind {
            "function" => answer(parse_dynamic_function(&params, &body(text), options())),
            _ => answer(parse_dynamic_async_function(
                &params,
                &body(text),
                options(),
            )),
        };
        if !matches_expected(&got, expected) {
            wrong.push(format!("{kind} {text:?}: expected {expected}, got {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Attack 3 and 5: names, and tokens read under the other goal.
#[test]
fn names_and_goals() {
    let ok: &[(&str, &str)] = &[
        ("using = 1", "ok"),
        ("using\nx = 1", "ok"),
        ("using\n{}", "ok"),
        ("var using, o, C, x, a, b; using[0] = 1", "ok"),
        ("using.x", "ok"),
        ("using in o", "ok"),
        ("using instanceof C", "ok"),
        ("using(x)", "ok"),
        ("using`t`", "ok"),
        ("using ? a : b", "ok"),
        ("using => 1", "ok"),
        ("async using => 1", "ok"),
        ("var using", "ok"),
        ("let using", "ok"),
        ("function using() {}", "ok"),
        ("({ using })", "ok"),
        ("class C { using = 1; using() {} }", "ok"),
        ("L: using;", "ok"),
        ("for (using in o) ;", "ok"),
        ("for (using of o) ;", "ok"),
        ("for (using.x of o) ;", "ok"),
        ("for (using;;) ;", "ok"),
        ("for (using of of [0,1,2]) ;", "ok"),
        ("for (using\nof []) ;", "ok"),
        ("for (using of /a/g) ;", "ok"),
        ("for (using of /'/) ;", "ok"),
        ("for (using of /a/g.test(s) ? [] : []) ;", "ok"),
        ("for (using of `a${b}c`) ;", "ok"),
        ("for (using of 'a') ;", "ok"),
        ("for (using of 12345678901234567890n) ;", "ok"),
        ("for (using of\n[]) ;", "ok"),
        ("for (using /*\n*/ of []) ;", "ok"),
        ("using\n/a/g.test(s)", "ok"),
        ("using /a/g.test(s)", "ok"),
        ("x = using\n/a/g", "ok"),
        ("using /*\n*/ x = null;", "ok"),
        ("using // c\n x = null;", "ok"),
        ("await\nusing x = null", "err"),
        ("await using x = null", "err"),
        ("await using\nx", "err"),
        ("var await, using; await\nusing\nx", "ok"),
        ("var await, using; await\nusing", "ok"),
        ("var await, using; await using", "err"),
        ("var await, using; await / using", "ok"),
        ("var await = 1, using = 2; x = await / using / 2", "ok"),
        ("var using; { using\n[x] = 1 }", "ok"),
        ("{ using\nx = null; }", "ok"),
        ("{ using /*\n*/ x = null; }", "ok"),
        ("{ using x = null; }", "held"),
        ("{ using \\u0061 = null; }", "held"),
        ("{ using of = null; }", "held"),
        ("{ using yield = null; }", "held"),
        ("{ using await = null; }", "held"),
        ("{ using async = null; }", "held"),
        ("{ using static = null; }", "held"),
        ("{ using let = null; }", "err"),
        ("{ using x; }", "err"),
        ("{ using x = 1, y; }", "err"),
        ("{ using [] = null; }", "err"),
        ("var using, x; { using [x] = null; }", "ok"),
        ("{ using {} = null; }", "err"),
        ("{ using x = null, [] = null; }", "err"),
        ("{ using x = null, {} = null; }", "err"),
        ("{ using x = null, [y] = null; }", "err"),
        ("{ using [x] = null, y = 1; }", "ok"),
        ("function* g(){ { using yield = null; } }", "err"),
        ("async function f(){ { using await = null; } }", "err"),
        ("async function f(){ x = await using / 2; }", "ok"),
        (
            "async function f(){ var using; x = await using / 2; }",
            "ok",
        ),
        ("async function f(){ await using\n/a/g }", "ok"),
        ("async function f(){ await using /a/g.test(x) }", "ok"),
        ("async function f(){ await using\nx }", "ok"),
        ("async function f(){ await using\nx = null }", "ok"),
        ("async function f(){ await using /*\n*/ x = null }", "ok"),
        ("async function f(){ await /*\n*/ using x = null }", "err"),
        ("async function f(){ `${await using}` }", "ok"),
        ("async function f(){ `${await using}${await using}` }", "ok"),
        ("async function f(){ `${await using /2/ 1}` }", "ok"),
        ("async function f(){ await using", "err"),
        ("async function f(){ await using }", "ok"),
        ("async function f(){ x = { a: await using } }", "ok"),
        ("async function f(){ await using @ }", "err"),
        ("async function f(){ await using in o }", "ok"),
        ("async function f(){ await using instanceof o }", "ok"),
        ("async function f(){ await using ? 1 : 2 }", "ok"),
        ("async function f(){ await using(x) }", "ok"),
        ("async function f(){ await using`t` }", "ok"),
        ("async function f(){ await using.x }", "ok"),
        ("async function f(){ await using[0] }", "ok"),
        ("async function f(){ await using, 1 }", "ok"),
        ("async function f(){ await using; }", "ok"),
        ("async function f(){ await using => 1 }", "err"),
        ("async function f(){ await using 1 }", "err"),
        ("async function f(){ await using = 1 }", "err"),
        ("async function f(){ await using x }", "err"),
        ("async function f(){ await us\\u0069ng x = null }", "err"),
        ("async function f(){ await using \\u0078 = null }", "held"),
        ("async function f(){ await using of = null }", "held"),
        ("async function f(){ await using yield = null }", "held"),
        ("async function f(){ await using async = null }", "held"),
        ("async function f(){ for (await using of of []) ; }", "held"),
        (
            "async function f(){ for (await using of = null;;) break; }",
            "held",
        ),
        ("async function f(){ for (await using of []) ; }", "err"),
        ("async function f(){ for (await using\nof []) ; }", "err"),
        ("async function f(){ for (await using in o) ; }", "err"),
        ("async function f(){ for (await using;;) break; }", "ok"),
        ("async function f(){ for (await\nusing x of o) ; }", "err"),
        ("async function f(){ for (await using x in o) ; }", "err"),
        ("async function f(){ for (await using x of o, p) ; }", "err"),
        ("async function f(){ for await (using x of o, p) ; }", "err"),
        ("async function f(){ for await (using x in o) ; }", "err"),
        ("async function f(){ for await (using of of [0]) ; }", "ok"),
        ("async function f(){ for await (using of []) ; }", "ok"),
        ("async function f(){ for await (using\nx of []) ; }", "err"),
        (
            "async function f(){ for await (await using of of []) ; }",
            "held",
        ),
        ("for (using of = null;;) break;", "held"),
        ("for (using of, y = null;;) break;", "err"),
        ("for (using of;;) break;", "err"),
        ("for (using x of o) ;", "held"),
        ("for (using\nx of o) ;", "err"),
        ("for (using x in o) ;", "err"),
        ("for (using x of o, p) ;", "err"),
        ("for (using x = 1 of o) ;", "err"),
        ("for (using x, y of o) ;", "err"),
        ("for (using x;;) break;", "err"),
        ("for (using x = 1, y;;) break;", "err"),
        ("for (using x = 1, y = 2;;) break;", "held"),
        ("for (using [x] of []) ;", "ok"),
        ("var using; for (using[0] of []) ;", "ok"),
        ("for (using [] of []) ;", "err"),
        ("for (using {} of []) ;", "err"),
        ("for (using x = 1 in o) ;", "err"),
        ("for (using let of o) ;", "err"),
        ("for (using let = 1;;) break;", "err"),
        ("for (using yield of o) ;", "held"),
        ("for (using of of of) ;", "err"),
        ("for (using of in o) ;", "err"),
        ("for (using of instanceof o;;) break;", "err"),
        ("for (using of /a/;;) break;", "err"),
        ("for (using of ? 1 : 2;;) break;", "err"),
    ];
    check(script, ok);
}

/// Attack 6: scope and place errors.
#[test]
fn early_errors() {
    check(
        script,
        &[
            ("{ using x = null; using x = null; }", "err"),
            ("{ using x = null; var x; }", "err"),
            ("{ var x; using x = null; }", "err"),
            ("{ using x = null; let x; }", "err"),
            ("{ using x = null; const x = 1; }", "err"),
            ("{ using x = null; function x(){} }", "err"),
            ("{ function x(){} using x = null; }", "err"),
            ("{ using x = null; class x {} }", "err"),
            ("{ using x = null, x = null; }", "err"),
            ("{ using x = null; { var x; } }", "err"),
            ("{ using x = null; { using x = null; } }", "held"),
            ("function f(x){ using x = null; }", "err"),
            ("function f(){ using x = null; var x; }", "err"),
            ("function f(){ using x = null; function x(){} }", "err"),
            ("function f(){ var x; { using x = null; } }", "held"),
            ("try {} catch (x) { using x = null; }", "err"),
            ("try {} catch (x) { { using x = null; } }", "held"),
            ("try {} catch ({x}) { using x = null; }", "err"),
            (
                "try { using x = null; } finally { using x = null; }",
                "held",
            ),
            (
                "if (1) using x = null;",
                "err: a using declaration is not allowed here",
            ),
            (
                "while (0) using x = null;",
                "err: a using declaration is not allowed here",
            ),
            ("do using x = null; while (0)", "err"),
            ("for (;;) using x = null;", "err"),
            ("for (var i in o) using x = null;", "err"),
            ("for (var i of o) using x = null;", "err"),
            ("with (o) using x = null;", "err"),
            (
                "L: using x = null;",
                "err: a using declaration is not allowed here",
            ),
            ("L: M: using x = null;", "err"),
            ("{ L: using x = null; }", "err"),
            ("if (1) ; else using x = null;", "err"),
            ("if (1) using\nx = null;", "ok"),
            ("var f = () => using x = null;", "err"),
            (
                "async function f(){ if (1) await using x = null; }",
                "err: an await using declaration is not allowed here",
            ),
            ("async function f(){ L: await using x = null; }", "err"),
            (
                "async function f(){ while (0) await using x = null; }",
                "err",
            ),
            (
                "async function f(){ await using x; }",
                "err: missing initializer in an await using declaration",
            ),
            ("async function f(){ await using x = 1, y; }", "err"),
            (
                "{ using x; }",
                "err: missing initializer in a using declaration",
            ),
            (
                "{ using x = 1, y; }",
                "err: missing initializer in a using declaration",
            ),
            ("async function f(){ await using let = null; }", "err"),
            (
                "function f(){ await using x = null; }",
                "err: an await using declaration needs an async function or a module",
            ),
            (
                "async function f(){ function g(){ await using x = null; } }",
                "err: an await using declaration needs an async function or a module",
            ),
            (
                "async function f(){ class C { static { await using x = null; } } }",
                "err",
            ),
            ("class C { static { await using x = null; } }", "err"),
            ("async function f(a = await using x = null){}", "err"),
            (
                "async function f(){ var g = function(){ await using x = null; } }",
                "err",
            ),
            (
                "async function f(){ var g = () => { await using x = null; } }",
                "err",
            ),
            (
                "async function f(){ var g = async () => { await using x = null; } }",
                "held",
            ),
            (
                "async function f(){ var g = async function(){ await using x = null; } }",
                "held",
            ),
            (
                "async function f(){ var g = { m(){ await using x = null; } } }",
                "err",
            ),
            (
                "async function f(){ var g = { async m(){ await using x = null; } } }",
                "held",
            ),
            ("function f(){ await using x = null; }", "err"),
            ("function* g(){ await using x = null; }", "err"),
            ("{ await using x = null; }", "err"),
            ("{ using x = null; } { using x = null; }", "held"),
            ("{ using x = null; } var x;", "held"),
            (
                "{ using a = null; using b = null; using c = null; }",
                "held",
            ),
            ("{ 1; using a = null; }", "held"),
            ("{ using a = null }", "held"),
            ("{ using a = null\n}", "held"),
            ("{ using a = null using b = null }", "err"),
            ("{ using a = null\nusing b = null }", "held"),
            ("{ using a = 1,\nb = 2 }", "held"),
        ],
    );
}

/// A ledger that holds what it is charged, refusing the charge numbered `refuse_at` (from 1).
#[derive(Default, Debug)]
struct Counting {
    charges: usize,
    charged: usize,
    credited: usize,
    refuse_at: Option<usize>,
}

impl Counting {
    fn held(&self) -> usize {
        self.charged.saturating_sub(self.credited)
    }
}

impl Ledger for Counting {
    fn charge(&mut self, bytes: usize) -> Result<(), Stop> {
        self.charges += 1;
        if self.refuse_at == Some(self.charges) {
            return Err(Stop::OverBudget);
        }
        self.charged += bytes;
        Ok(())
    }

    fn credit(&mut self, bytes: usize) {
        self.credited += bytes;
    }

    fn poll(&mut self) -> Result<(), Stop> {
        Ok(())
    }
}

fn long_name() -> String {
    "n".repeat(300)
}

/// Attack 4: the counter returns to its start on every end of a parse, with a long token in the
/// second peeked place.
#[test]
fn second_peeked_token_is_credited() {
    let name = long_name();
    let text = "x".repeat(300);
    let sources: Vec<(String, bool)> = vec![
        (
            format!("async function f(){{ await using {name} = null; }}"),
            true,
        ),
        (format!("async function f(){{ await using {name} }}"), false),
        (
            format!(
                "async function f(){{ await using {name} = null; await using {name}2 = null; }}"
            ),
            true,
        ),
        (format!("async function f(){{ await using {name}"), false),
        (
            format!("async function f(){{ await using '{text}' }}"),
            false,
        ),
        (
            format!("async function f(){{ await using `{text}` }}"),
            false,
        ),
        (
            format!("async function f(){{ await using {text}n }}"),
            false,
        ),
        (
            format!("async function f(){{ await using 0x{text}n }}"),
            false,
        ),
        (
            format!("async function f(){{ x = `${{await using}}{text}` }}"),
            false,
        ),
        (
            format!("async function f(){{ x = `${{await using /2/ {name}}}{text}` }}"),
            false,
        ),
        (format!("for (using of '{text}') ;"), false),
        (format!("for (using of `{text}`) ;"), false),
        (format!("for (using of {name}) ;"), false),
        (format!("for (using of {name} = 1;;) break;"), false),
        (format!("for (using of {text}n) ;"), false),
        (format!("for (using of = {name};;) break;"), false),
        (format!("for (using of '{text}'"), false),
        (format!("for (using of `{text}${{x}}{text}`) ;"), false),
        (format!("for (using of /{name}/g) ;"), false),
        (format!("var of; for (using of of '{text}') ;"), false),
        (format!("{{ using of = '{text}'; }}"), true),
        (format!("{{ using of = '{text}'; using of = 1; }}"), true),
        (format!("for (using of '{text}', '{text}');"), false),
    ];
    let mut wrong = Vec::new();
    for (source, _) in &sources {
        let units = units(source);
        let mut ledger = Counting::default();
        let first = parse_script_with(&units, options(), &mut ledger);
        let charges = ledger.charges;
        match &first {
            Ok(script) => {
                if ledger.held() != script.charged {
                    wrong.push(format!(
                        "{source:.60}: held {} against charged {}",
                        ledger.held(),
                        script.charged
                    ));
                }
                if script.charged != script.capacity_bytes() {
                    wrong.push(format!(
                        "{source:.60}: charged {} against capacity {}",
                        script.charged,
                        script.capacity_bytes()
                    ));
                }
            }
            Err(_) => {
                if ledger.held() != 0 {
                    wrong.push(format!("{source:.60}: error leaves {}", ledger.held()));
                }
            }
        }
        let failed = first.is_err();
        drop(first);
        if failed && ledger.held() != 0 {
            wrong.push(format!("{source:.60}: after drop {}", ledger.held()));
        }
        for refuse_at in 1..=charges {
            let mut ledger = Counting {
                refuse_at: Some(refuse_at),
                ..Counting::default()
            };
            let got = parse_script_with(&units, options(), &mut ledger);
            if !matches!(got, Err(Failure::Stopped(Stop::OverBudget))) {
                wrong.push(format!(
                    "{source:.60}: refuse {refuse_at}/{charges}: {got:?}"
                ));
                break;
            }
            if ledger.held() != 0 {
                wrong.push(format!(
                    "{source:.60}: refuse {refuse_at}/{charges}: leaves {}",
                    ledger.held()
                ));
                break;
            }
        }
    }
    // modules
    for source in [
        format!("await using {name} = null;"),
        format!("{{ using {name} = '{text}'; }}"),
        format!("for (using of '{text}') ;"),
        format!("for (await using of of '{text}') ;"),
        format!("await using {name}"),
    ] {
        let units = units(&source);
        let mut ledger = Counting::default();
        let first = parse_module_with(&units, options(), &mut ledger);
        let charges = ledger.charges;
        let failed = first.is_err();
        drop(first);
        if failed && ledger.held() != 0 {
            wrong.push(format!("module {source:.60}: after {}", ledger.held()));
        }
        for refuse_at in 1..=charges {
            let mut ledger = Counting {
                refuse_at: Some(refuse_at),
                ..Counting::default()
            };
            let got = parse_module_with(&units, options(), &mut ledger);
            if !matches!(got, Err(Failure::Stopped(Stop::OverBudget))) {
                wrong.push(format!(
                    "module {source:.60}: refuse {refuse_at}/{charges}: {got:?}"
                ));
                break;
            }
            if ledger.held() != 0 {
                wrong.push(format!(
                    "module {source:.60}: refuse {refuse_at}/{charges}: leaves {}",
                    ledger.held()
                ));
                break;
            }
        }
    }
    // eval
    for source in [
        format!("{{ using {name} = null; }}"),
        format!("for (using of '{text}') ;"),
    ] {
        let units = units(&source);
        let mut ledger = Counting::default();
        let first = parse_eval_with(&units, false, options(), &mut ledger);
        let failed = first.is_err();
        drop(first);
        if failed && ledger.held() != 0 {
            wrong.push(format!("eval {source:.60}: after {}", ledger.held()));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

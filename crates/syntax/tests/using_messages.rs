//! The messages and places of the `using` and `await using` declarations: exact messages and
//! positions of the hold, names in strict code, line terminators other than U+000A, the binding
//! patterns right after `using`.

use swell_syntax::{ParseOptions, SyntaxError, parse_module, parse_script};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn options() -> ParseOptions {
    ParseOptions { max_nesting: 1000 }
}

fn first(result: Result<impl Sized, Vec<SyntaxError>>) -> String {
    match result {
        Ok(_) => "ok".to_string(),
        Err(errors) => errors
            .first()
            .map(|e| format!("{} @{}:{}", e.message, e.line, e.column))
            .unwrap_or_default(),
    }
}

fn script(text: &str) -> String {
    first(parse_script(&units(text), options()))
}

fn strict(text: &str) -> String {
    script(&format!("\"use strict\";\n{text}"))
}

fn check(entry: fn(&str) -> String, cases: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (text, expected) in cases {
        let got = entry(text);
        let fits = if expected.ends_with('*') {
            got.starts_with(expected.trim_end_matches('*'))
        } else {
            got == *expected
        };
        if !fits {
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

/// The hold names the first construct of the source, at its first token; an early error or a
/// grammar error after it is answered instead of the hold.
#[test]
fn hold_message_and_place() {
    check(
        script,
        &[
            (
                "{\n  using a = null;\n}",
                "using declaration is not supported before slice 15 @2:3",
            ),
            (
                "async function f() {\n  await using a = null;\n}",
                "await using declaration is not supported before slice 15 @2:3",
            ),
            (
                "async function f() { using a = null; await using b = null; }",
                "using declaration is not supported before slice 15 @1:22",
            ),
            (
                "async function f() { await using a = null; using b = null; }",
                "await using declaration is not supported before slice 15 @1:22",
            ),
            (
                "for (using x of []) ;",
                "using declaration is not supported before slice 15 @1:6",
            ),
            (
                "for (using x = null;;) break;",
                "using declaration is not supported before slice 15 @1:6",
            ),
            (
                "async function f() { for await (await using x of []) ; }",
                "await using declaration is not supported before slice 15 @1:33",
            ),
            (
                "async function f() { for (await using x = null;;) break; }",
                "await using declaration is not supported before slice 15 @1:27",
            ),
            (
                "{ using a = null; } { using b; }",
                "missing initializer in a using declaration*",
            ),
            ("{ using a = null; } @", "unexpected*"),
            ("{ using a = null; } var", "unexpected*"),
            (
                "{ using a = null; using a = null; }",
                "duplicate lexical declaration of a*",
            ),
        ],
    );
}

/// Binding names in strict code and in code where the name is reserved.
#[test]
fn binding_names() {
    check(
        script,
        &[
            (
                "{ using eval = null; }",
                "using declaration is not supported*",
            ),
            (
                "{ using arguments = null; }",
                "using declaration is not supported*",
            ),
            ("function* g() { { using yield = null; } }", "*"),
        ],
    );
    check(
        strict,
        &[
            ("{ using eval = null; }", "*"),
            ("{ using arguments = null; }", "*"),
            ("{ using static = null; }", "*"),
            ("{ using implements = null; }", "*"),
            ("{ using yield = null; }", "*"),
            ("{ using let = null; }", "*"),
            (
                "{ using await = null; }",
                "using declaration is not supported*",
            ),
            (
                "{ using of = null; }",
                "using declaration is not supported*",
            ),
            (
                "{ using async = null; }",
                "using declaration is not supported*",
            ),
        ],
    );
    // the starred answers above must be errors that are not the hold
    for text in [
        "{ using eval = null; }",
        "{ using arguments = null; }",
        "{ using static = null; }",
        "{ using implements = null; }",
        "{ using yield = null; }",
        "{ using let = null; }",
    ] {
        let got = strict(text);
        assert!(
            got != "ok" && !got.contains("not supported before slice"),
            "{text:?} in strict code: {got}"
        );
    }
}

/// A line terminator is U+000A, U+000D, U+2028 or U+2029, and a multi-line comment holding one
/// is one too: no declaration across it.
#[test]
fn line_terminators() {
    check(
        script,
        &[
            ("var using, x; using\u{2028}x = 1", "ok"),
            ("var using, x; using\u{2029}x = 1", "ok"),
            ("var using, x; using\rx = 1", "ok"),
            ("var using, x; using\r\nx = 1", "ok"),
            ("var using, x; using/*\u{2028}*/x = 1", "ok"),
            (
                "{ using\u{00a0}x = null; }",
                "using declaration is not supported*",
            ),
            (
                "{ using\u{2003}x = null; }",
                "using declaration is not supported*",
            ),
            (
                "{ using/**/x = null; }",
                "using declaration is not supported*",
            ),
            (
                "async function f() { var using, x; await using\u{2028}x = 1 }",
                "ok",
            ),
            (
                "async function f() { await\u{2028}using x = 1 }",
                "unexpected*",
            ),
            (
                "async function f() { await using\u{00a0}x = null }",
                "await using declaration is not supported*",
            ),
            (
                "for (using of\u{2028}= 1;;) break;",
                "using declaration is not supported*",
            ),
            ("for (using\u{2028}of []) ;", "ok"),
        ],
    );
}

/// The first binding after `using` is a name only: a pattern is its own error, and a `[` is an
/// element access.
#[test]
fn pattern_after_using() {
    check(
        script,
        &[
            (
                "{ using {} = null; }",
                "a using declaration cannot bind a pattern*",
            ),
            (
                "{ using {a} = null; }",
                "a using declaration cannot bind a pattern*",
            ),
            (
                "for (using {} of []) ;",
                "a using declaration cannot bind a pattern*",
            ),
            (
                "for (using {a} = null;;) break;",
                "a using declaration cannot bind a pattern*",
            ),
            (
                "async function f() { await using {} = null; }",
                "an await using declaration cannot bind a pattern*",
            ),
            (
                "async function f() { for (await using {} of []) ; }",
                "an await using declaration cannot bind a pattern*",
            ),
            (
                "async function f() { await using x = null, {} = null; }",
                "an await using declaration cannot bind a pattern*",
            ),
            (
                "{ using x = null, {} = null; }",
                "a using declaration cannot bind a pattern*",
            ),
            (
                "{ using x = null, [] = null; }",
                "a using declaration cannot bind a pattern*",
            ),
            ("var using, x; { using[x] = null; }", "ok"),
            ("var using; { using[] = null; }", "unexpected*"),
            ("var using, x; for (using[x] of []) ;", "ok"),
        ],
    );
}

/// `for (using ...)` heads that name `of`, `using` and escapes.
#[test]
fn for_heads() {
    check(
        script,
        &[
            (
                "for (using using of []) ;",
                "using declaration is not supported*",
            ),
            (
                "for (using x of using) ;",
                "using declaration is not supported*",
            ),
            (
                "for (using \\u006ff of []) ;",
                "using declaration is not supported*",
            ),
            ("for (us\\u0069ng of of [0]) ;", "ok"),
            ("for (us\\u0069ng x of []) ;", "unexpected*"),
            (
                "for (using await of []) ;",
                "using declaration is not supported*",
            ),
            ("async function f() { for (using await of []) ; }", "*"),
            (
                "for (using x of []) using y = null;",
                "a using declaration is not allowed here*",
            ),
            (
                "for (using x of []) { using x = null; }",
                "using declaration is not supported*",
            ),
            ("for (using x of []) { var x; }", "*"),
            (
                "for (using x of []) { let x; }",
                "using declaration is not supported*",
            ),
            ("for (using x = null;;) { var x; }", "*"),
            ("for (using x = null, y = null;;) { var y; }", "*"),
        ],
    );
    let got = script("for (using x of []) { var x; }");
    assert!(
        got != "ok" && !got.contains("not supported before slice"),
        "var of a head name: {got}"
    );
    let got = script("for (using x = null;;) { var x; }");
    assert!(
        got != "ok" && !got.contains("not supported before slice"),
        "var of a head name: {got}"
    );
}

/// Module code: the same declarations.
#[test]
fn module_entries() {
    let m = |text: &str| first(parse_module(&units(text), options()));
    for (text, expected) in [
        (
            "using x = null;",
            "using declaration is not supported before slice 15 @1:1",
        ),
        (
            "await using x = null;",
            "await using declaration is not supported before slice 15 @1:1",
        ),
        (
            "export default 1;\nawait using x = null;",
            "await using declaration is not supported before slice 15 @2:1",
        ),
        (
            "{ await using x = null; using y; }",
            "missing initializer in a using declaration",
        ),
        ("export var using;", "ok"),
        ("var using; export { using };", "ok"),
        ("export function using() {}", "ok"),
    ] {
        let got = m(text);
        assert!(got.starts_with(expected), "{text:?}: {got}");
    }
}

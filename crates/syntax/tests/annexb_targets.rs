//! Which sources parse, and what the parse holds, for the two forms of
//! `story:annexb-for-in-initializer-and-call-targets`: a call as an assignment, update or loop
//! target and the initializer of a for-in head (`#sec-runtime-errors-for-function-call-assignment-targets`,
//! `#sec-initializers-in-forin-statement-heads`).
#![cfg(test)]

/// Which sources parse.
mod parses {

    use swell_syntax::{
        EvalContext, ParseOptions, parse_dynamic_function, parse_eval, parse_module, parse_script,
    };

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn script(text: &str) -> Result<(), String> {
        parse_script(&units(text), ParseOptions { max_nesting: 1000 })
            .map(|_| ())
            .map_err(|e| {
                format!(
                    "{:?}",
                    e.iter().map(|e| e.message.clone()).collect::<Vec<_>>()
                )
            })
    }

    fn strict(text: &str) -> Result<(), String> {
        script(&format!("\"use strict\";\n{text}"))
    }

    /// Sources of non-strict code that must parse; the same text with a prologue must not.
    const CALL_OK_SLOPPY_ONLY: &[&str] = &[
        "f() = 1;",
        "f() += 1;",
        "f() -= 1; f() *= 1; f() /= 1; f() %= 1; f() **= 2; f() <<= 1; f() >>= 1; f() >>>= 1;",
        "f() &= 1; f() |= 1; f() ^= 1;",
        "f()++;",
        "f()--;",
        "++f();",
        "--f();",
        "(f()) = 1;",
        "((f())) = 1;",
        "(f())++;",
        "++(f());",
        "(f()) += 1;",
        "f()() = 1;",
        "a.b() = 1;",
        "a[0]() = 1;",
        "a.b.c(1, 2)++;",
        "async() = 1;",
        "async(1) = 1;",
        "f(...a) = 1;",
        "f(function () {}) = 1;",
        "(async () => {})() = 1;",
        "(function () {})() = 1;",
        "f() = g() = 1;",
        "x = f() = 1;",
        "f().x = f() = 1;",
        "eval('1') = 1;",
        "function g() { new.target() = 1; }",
        "function g() { f() = 1; }",
        "function* g() { f(yield) = 1; }",
        "async function g() { f(await 1) = 1; }",
        "async function g() { for await (f() of x); }",
        "for (f() in x);",
        "for (f() of x);",
        "for ((f()) of x);",
        "for ((f()) in x);",
        "for (async() of x);",
        "for (f()() in x);",
        "typeof (f() = 1);",
        "() => f() = 1;",
        "(a = f() = 1) => 0;",
        "function g(a = f() = 1) {}",
        "({ m() { f() = 1; } });",
        "({ get m() { return f()++; } });",
        "function g() { f() = 1; function h() { 'use strict'; } }",
        "function g() { f() = 1; 'use strict'; }",
        "with (o) f() = 1;",
        "L: f() = 1;",
        "f() = 1, g() = 2;",
        "if (f() = 1) ;",
        "f(f() = 1);",
        "[a = f() = 1] = [];",
        "({ a = f() = 1 } = {});",
        "var v = f() = 1;",
        "var v = [f() = 1];",
        "x ||= f() = 1;",
    ];

    /// Parse in both modes, and the strict text is an error.
    const CALL_OK_BOTH: &[&str] = &[
        "f().x = 1;",
        "f()[0] = 1;",
        "f().x++;",
        "f().x += 1;",
        "(f()).x = 1;",
        "f().x ||= 1;",
        "delete f();",
        "f() == 1;",
        "f() < 1;",
        "[f().x] = [];",
        "({ a: f().x } = {});",
        "for (f().x in x);",
        "for (f().x of x);",
        "for ([f().x] of x);",
        "x = f();",
    ];

    /// Error in both modes.
    const CALL_ERR_BOTH: &[&str] = &[
        "f() &&= 1;",
        "f() ||= 1;",
        "f() ??= 1;",
        "(f()) &&= 1;",
        "(f()) ??= 1;",
        "async() ||= 1;",
        "f?.() = 1;",
        "f?.()++;",
        "++f?.();",
        "f?.() += 1;",
        "a?.b() = 1;",
        "a?.b().c() = 1;",
        "a?.b()++;",
        "(a?.b()) = 1;",
        "(a?.b())++;",
        "a?.b = 1;",
        "for (a?.b() in x);",
        "for (f?.() of x);",
        "for (a?.b() of x);",
        "f()`x` = 1;",
        "f()`x`++;",
        "(f()`x`) = 1;",
        "for (f()`x` in x);",
        "import(x) = 1;",
        "import(x)++;",
        "for (import(x) of y);",
        "new f() = 1;",
        "new f = 1;",
        "new f()++;",
        "new f() += 1;",
        "++new f();",
        "(new f()) = 1;",
        "new (f()) = 1;",
        "for (new f() in x);",
        "for (new f() of x);",
        "(f(), g()) = 1;",
        "(f(), g())++;",
        "for ((f(), g()) in x);",
        "[f()] = [];",
        "[(f())] = [];",
        "[...f()] = [];",
        "[f() = 1] = [];",
        "[[f()]] = [];",
        "({ a: f() } = {});",
        "({ a: (f()) } = {});",
        "({ a: f() = 1 } = {});",
        "({ ...f() } = {});",
        "for ([f()] of x);",
        "for ([f()] in x);",
        "for ({ a: f() } of x);",
        "for ({ a: f() } in x);",
        "for ([...f()] of x);",
        "for (f() = 1 in x);",
        "for (var f() in x);",
        "(f()) => 0;",
        "(f() = 1) => 0;",
        "(a, f()) => 0;",
        "async (f()) => 0;",
        "([f()]) => 0;",
        "({ a: f() }) => 0;",
        "function g(f()) {}",
        "f() = ;",
        "f()++ ++;",
        "f() => 0;",
        "1 = 1;",
        "this = 1;",
        "x?.y = 1;",
        "-f() = 1;",
        "a ? f() : g() = 1 ? 2 : 3 = 4;",
        "f() + 1 = 1;",
        "f() ? 1 : 2 = 1;",
    ];

    /// Strict-mode contexts inside non-strict text: error.
    const CALL_ERR_NESTED_STRICT: &[&str] = &[
        "function g() { 'use strict'; f() = 1; }",
        "function g() { 'use strict'; f()++; }",
        "function g() { 'use strict'; for (f() in x); }",
        "function g() { 'use strict'; for (f() of x); }",
        "function g() { 'use strict'; return () => f() = 1; }",
        "function g() { 'use strict'; function h() { f() = 1; } }",
        "function g() { 'use strict'; { { f() = 1; } } }",
        "() => { 'use strict'; f() = 1; }",
        "async () => { 'use strict'; f() = 1; }",
        "({ m() { 'use strict'; f() = 1; } });",
        "({ get m() { 'use strict'; return f()++; } });",
        "({ *m() { 'use strict'; f() = 1; } });",
        "(function () { 'use strict'; f() = 1; });",
        "(function* () { 'use strict'; f() = 1; });",
        "(async function* () { 'use strict'; for await (f() of x); });",
        "function g(a = f() = 1) { 'use strict'; }",
        "(a = f() = 1) => { 'use strict'; };",
        "class C { m() { f() = 1; } }",
        "class C { static m() { f() = 1; } }",
        "class C { constructor() { f() = 1; } }",
        "class C { x = f() = 1; }",
        "class C { static x = f() = 1; }",
        "class C { static { f() = 1; } }",
        "class C { [f() = 1]() {} }",
        "class C { [f() = 1] = 1; }",
        "class C extends (f() = 1) {}",
        "(class extends (f() = 1) {});",
        "class C { m(a = f() = 1) {} }",
        "class C { get x() { return f()++; } }",
        "class C { #p = 1; m() { f() = 1; } }",
        "function g() { 'use strict'; f() = 1; } f() = 1;",
        "f() = 1; function g() { 'use strict'; f() = 1; }",
    ];

    fn report(failures: Vec<String>) {
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn call_targets_sloppy_only_parse_and_strict_fails() {
        let mut failures = Vec::new();
        for s in CALL_OK_SLOPPY_ONLY {
            if let Err(e) = script(s) {
                failures.push(format!("sloppy should parse: {s}: {e}"));
            }
            if strict(s).is_ok() {
                failures.push(format!("strict should fail: {s}"));
            }
        }
        report(failures);
    }

    #[test]
    fn call_targets_valid_in_both() {
        let mut failures = Vec::new();
        for s in CALL_OK_BOTH {
            if let Err(e) = script(s) {
                failures.push(format!("sloppy should parse: {s}: {e}"));
            }
            if let Err(e) = strict(s) {
                failures.push(format!("strict should parse: {s}: {e}"));
            }
        }
        report(failures);
    }

    #[test]
    fn call_targets_error_in_both() {
        let mut failures = Vec::new();
        for s in CALL_ERR_BOTH {
            if script(s).is_ok() {
                failures.push(format!("sloppy should fail: {s}"));
            }
            if strict(s).is_ok() {
                failures.push(format!("strict should fail: {s}"));
            }
        }
        report(failures);
    }

    #[test]
    fn call_targets_error_when_strictness_comes_from_inside() {
        let mut failures = Vec::new();
        for s in CALL_ERR_NESTED_STRICT {
            if script(s).is_ok() {
                failures.push(format!("should fail: {s}"));
            }
        }
        report(failures);
    }

    #[test]
    fn call_targets_module_eval_and_dynamic_function() {
        let options = ParseOptions { max_nesting: 1000 };
        let mut failures = Vec::new();
        for s in [
            "f() = 1;",
            "f()++;",
            "for (f() of x);",
            "for (f() in x);",
            "f() += 1;",
        ] {
            if parse_module(&units(s), options).is_ok() {
                failures.push(format!("module should fail: {s}"));
            }
            if parse_eval(&units(s), EvalContext::from(true), options).is_ok() {
                failures.push(format!("strict-caller eval should fail: {s}"));
            }
            if let Err(e) = parse_eval(&units(s), EvalContext::from(false), options) {
                failures.push(format!("sloppy eval should parse: {s}: {e:?}"));
            }
            if parse_eval(
                &units(&format!("'use strict'; {s}")),
                EvalContext::from(false),
                options,
            )
            .is_ok()
            {
                failures.push(format!("eval with own directive should fail: {s}"));
            }
            if let Err(e) = parse_dynamic_function(&[], &units(s), options) {
                failures.push(format!("Function body should parse: {s}: {e:?}"));
            }
            if parse_dynamic_function(&[], &units(&format!("'use strict'; {s}")), options).is_ok() {
                failures.push(format!("Function body with directive should fail: {s}"));
            }
        }
        report(failures);
    }

    /// Sloppy parses; strict (any for-in initializer) is an error.
    const INIT_OK_SLOPPY: &[&str] = &[
        "for (var a = 0 in {});",
        "for (var a = (0 in {}) in {});",
        "for (var a = b in c, d);",
        "for (var a = function () {} in {});",
        "for (var a = () => {} in {});",
        "for (var a = x => x in {});",
        "for (var a = (x, y) => x in {});",
        "for (var a = async () => {} in {});",
        "for (var a = class {} in {});",
        "for (var a = [0 in {}] in {});",
        "for (var a = { b: 0 in {} } in {});",
        "for (var a = f(0 in {}) in {});",
        "for (var a = `${0 in {}}` in {});",
        "for (var a = (b, c) in {});",
        "for (var yield = 0 in {});",
        "for (var a = yield in {});",
        "for (var let = 0 in {});",
        "for (var eval = 0 in {});",
        "for (var arguments = 0 in {});",
        "for (var async = 0 in {});",
        "for (var of = 0 in {});",
        "for (var \\u0061 = 0 in {});",
        "function* g() { for (var a = yield in {}); }",
        "function* g() { for (var a = yield 1 in {}); }",
        "async function g() { for (var a = await 1 in {}); }",
        "L: for (var a = 0 in {});",
        "for (var a = 0 in {}) ;",
        "for (var a = 0 in {}) { let a; }",
        "for (var a = 0 in {}) var a;",
        "var a; for (var a = 0 in {});",
        "for (var a = 0 in {}) for (var a = 1 in {});",
        "try {} catch (e) { for (var e = 0 in {}); }",
        "for (var a = 1 in {}) break;",
        "x: for (var a = 1 in {}) continue x;",
        "if (1) for (var a = 0 in {});",
        "while (0) for (var a = 0 in {});",
        "function f() { for (var a = 0 in {}); }",
        "({ m() { for (var a = 0 in {}); } });",
        "() => { for (var a = 0 in {}); };",
    ];

    const INIT_ERR_BOTH: &[&str] = &[
        "for (var a = 0, b in {});",
        "for (var a, b = 0 in {});",
        "for (var a = 0, b = 1 in {});",
        "for (var [a] = 0 in {});",
        "for (var {a} = 0 in {});",
        "for (var [a] = [] in {});",
        "for (let a = 0 in {});",
        "for (const a = 0 in {});",
        "for (using a = 0 in {});",
        "for (await using a = 0 in {});",
        "async function g() { for (await using a = 0 in {}); }",
        "for (var a = 0 of []);",
        "for (var [a] = 0 of []);",
        "for (let a = 0 of []);",
        "async function g() { for await (var a = 0 of []); }",
        "for (var a = in {});",
        "for (var a = 0 in);",
        "for (a = 0 in {});",
        "for ((a) = 0 in {});",
        "for (a.b = 0 in {});",
        "for (var a.b = 0 in {});",
        "for (var a = 0 in {}) let a;",
        "let a; for (var a = 0 in {});",
        "for (var a = 0 in {}) {} let a;",
        "const a = 1; for (var a = 0 in {});",
        "{ let a; for (var a = 0 in {}); }",
        "{ let a; { for (var a = 0 in {}); } }",
        "for (let a;;) { for (var a = 0 in {}); }",
        "for (let a of []) { for (var a = 0 in {}); }",
        "function g(a) { let a; }",
        "function g() { let a; for (var a = 0 in {}); }",
        "class C { m() { for (var a = 0 in {}); } }",
        "class C { static { for (var a = 0 in {}); } }",
        "class C { x = () => { for (var a = 0 in {}); }; }",
        "for (var a = 0 in {}) function* g() {}",
        "for (var a = 0 in {}) class C {}",
        "for (var a = 0 in {}) let [b] = 0;",
        "try {} catch (e) { for (var e = 0 of []); }",
        "try {} catch ([e]) { for (var e = 0 in {}); }",
        "try {} catch ({ e }) { for (var e in {}); }",
        "for (var a = 0 in {}) { var a; let b; var b; }",
        "function* g() { for (var yield = 0 in {}); }",
        "async function g() { for (var await = 0 in {}); }",
        "for (var a = await 1 in {});",
    ];

    #[test]
    fn for_in_initializer_sloppy_only() {
        let mut failures = Vec::new();
        for s in INIT_OK_SLOPPY {
            if let Err(e) = script(s) {
                failures.push(format!("sloppy should parse: {s}: {e}"));
            }
            if strict(s).is_ok() {
                failures.push(format!("strict should fail: {s}"));
            }
        }
        report(failures);
    }

    #[test]
    fn for_in_initializer_errors() {
        let mut failures = Vec::new();
        for s in INIT_ERR_BOTH {
            if script(s).is_ok() {
                failures.push(format!("sloppy should fail: {s}"));
            }
            if strict(s).is_ok() {
                failures.push(format!("strict should fail: {s}"));
            }
        }
        report(failures);
    }

    /// Redeclaration conflicts of the `var` of an initializer head are those of a plain `var`:
    /// each source here gives the same answer with `= 0` as without.
    #[test]
    fn for_in_initializer_declaration_conflicts_match_a_plain_var() {
        let shapes = [
            "{ function a() {} for (var a@ in {}); }",
            "{ function a() {} } for (var a@ in {});",
            "switch (1) { case 1: let a; case 2: for (var a@ in {}); }",
            "switch (1) { case 1: function a() {} case 2: for (var a@ in {}); }",
            "function g(a) { for (var a@ in {}); }",
            "function g() { for (var a@ in {}); let a; }",
            "function g() { let a; for (var a@ in {}); }",
            "function g() { for (var a@ in {}); function a() {} }",
            "label: function a() {} for (var a@ in {});",
            "for (var a@ in {}); class a {}",
            "class a {} for (var a@ in {});",
            "for (var a@ in {}); const a = 1;",
            "try {} catch (a) { for (var a@ in {}); }",
            "try {} catch (a) { { for (var a@ in {}); } }",
            "try {} catch (a) { let b; for (var a@ in {}); }",
            "try {} catch (a) { function b() {} for (var a@ in {}); }",
            "try {} catch ([a]) { for (var a@ in {}); }",
            "try {} catch (a) { for (let a of []) { for (var a@ in {}); } }",
            "for (let a of []) { for (var a@ in {}); }",
            "for (let a in {}) { for (var a@ in {}); }",
            "for (let a;;) { for (var a@ in {}); break; }",
            "(a) => { for (var a@ in {}); }",
            "(a = 1) => { for (var a@ in {}); }",
            "function g(a, b = () => a) { for (var a@ in {}); }",
            "function g() { for (var arguments@ in {}); }",
            "function a() { for (var a@ in {}); }",
            "(function a() { for (var a@ in {}); });",
            "{ let a; { var b; for (var a@ in {}); } }",
            "{ { for (var a@ in {}); } let a; }",
            "var a; for (var a@ in {}); var a;",
            "function g() { { function a() {} } for (var a@ in {}); }",
            "function g() { if (1) function a() {} for (var a@ in {}); }",
        ];
        let mut failures = Vec::new();
        for shape in shapes {
            let plain = shape.replace('@', "");
            let init = shape.replace('@', " = 0");
            let (p, i) = (script(&plain), script(&init));
            if p.is_ok() != i.is_ok() {
                failures.push(format!("{shape}: plain {p:?}, with initializer {i:?}"));
            } else if let (Err(p), Err(i)) = (&p, &i)
                && p != i
            {
                failures.push(format!("{shape}: messages differ: {p} vs {i}"));
            }
        }
        report(failures);
    }

    /// The initializer is walked for early errors like any expression: an error inside it is an
    /// error (the walk of `Stmt::children` reaches it).
    #[test]
    fn for_in_initializer_is_checked_for_early_errors() {
        let inits = [
            "(1 = 2)",
            "(a?.b = 1)",
            "function () { let x; let x; }",
            "function () { break; }",
            "function () { return await; 'use strict'; }",
            "function () { 'use strict'; with (a) ; }",
            "function (a, a) { 'use strict'; }",
            "class { constructor() {} constructor() {} }",
            "class { m() { super(); } }",
            "/(/",
            "({ __proto__: 1, __proto__: 2 })",
            "({ a = 1 })",
            "[...a, b] = []",
            "(f()`x` = 1)",
            "(new.target)",
            "(super.x)",
            "(() => { continue; })",
            "delete a",
            "`\\u{110000}`",
            "(async () => { await 1; yield; 'use strict'; })",
        ];
        let mut failures = Vec::new();
        for init in inits {
            let source = format!("for (var a = {init} in {{}}) ;");
            // The same expression as a plain statement is the reference: where that is an error, the
            // head must be one too.
            let alone = format!("({init});");
            let alone_is_error = script(&alone).is_err() && !init.starts_with("delete");
            let in_head = script(&source);
            if alone_is_error && in_head.is_ok() {
                failures.push(format!("{source}: parses, but `{alone}` is an error"));
            }
        }
        // Sources whose error is certain.
        for source in [
            "for (var a = (1 = 2) in {}) ;",
            "for (var a = function () { let x; let x; } in {}) ;",
            "for (var a = function () { break; } in {}) ;",
            "for (var a = /(/ in {}) ;",
            "for (var a = ({ __proto__: 1, __proto__: 2 }) in {}) ;",
            "for (var a = ({ b = 1 }) in {}) ;",
            "for (var a = class { constructor() {} constructor() {} } in {}) ;",
            "for (var a = (() => { continue; }) in {}) ;",
            "for (var a = (b?.c = 1) in {}) ;",
            "for (var a = (new.target) in {}) ;",
        ] {
            if script(source).is_ok() {
                failures.push(format!("{source}: parses"));
            }
        }
        report(failures);
    }

    /// The strict-mode fixtures that gained a `"use strict";` directive name a position: the error
    /// stands at the call (line and column of its first code unit), and the message is unchanged.
    #[test]
    fn strict_call_target_errors_stand_at_the_call() {
        let mut failures = Vec::new();
        for (text, needle) in [
            ("// c\n\"use strict\";\nf() = 1;\n", "f() = 1"),
            ("// c\n\"use strict\";\nf()++;\n", "f()++"),
            ("// c\n\"use strict\";\n++f();\n", "f();"),
            ("// c\n\"use strict\";\nfor (f() of o) {}\n", "f() of"),
            ("// c\n\"use strict\";\nfor (f() in o) {}\n", "f() in"),
            (
                "// c\nasync function f(o) { \"use strict\"; for await (f() of o) ; }\n",
                "f() of",
            ),
            ("// c\nf() ??= 1;\n", "f() ??="),
            ("// c\nf?.() = 1;\n", "f?.()"),
            ("// c\nnew f() = 1;\n", "new f()"),
        ] {
            let at = text.find(needle).unwrap();
            let before = &text[..at];
            let line = before.matches('\n').count() as u32 + 1;
            let column = before.rsplit('\n').next().unwrap().encode_utf16().count() as u32 + 1;
            match parse_script(&units(text), ParseOptions { max_nesting: 1000 }) {
                Ok(_) => failures.push(format!("{text:?}: parses")),
                Err(errors) => {
                    let e = &errors[0];
                    if (e.line, e.column) != (line, column)
                        || e.message != "invalid assignment target"
                    {
                        failures.push(format!(
                            "{text:?}: at {}:{} {:?}, expected {line}:{column}",
                            e.line, e.column, e.message
                        ));
                    }
                }
            }
        }
        report(failures);
    }

    #[test]
    fn for_in_initializer_module_and_eval() {
        let options = ParseOptions { max_nesting: 1000 };
        let s = "for (var a = 0 in {});";
        assert!(parse_module(&units(s), options).is_err());
        assert!(parse_eval(&units(s), EvalContext::from(true), options).is_err());
        assert!(parse_eval(&units(s), EvalContext::from(false), options).is_ok());
        assert!(
            parse_eval(
                &units(&format!("'use strict'; {s}")),
                EvalContext::from(false),
                options
            )
            .is_err()
        );
        assert!(parse_dynamic_function(&[], &units(s), options).is_ok());
        assert!(
            parse_dynamic_function(&[], &units(&format!("'use strict'; {s}")), options).is_err()
        );
    }
}

/// The ledger of a parse whose for-in heads carry an initializer.
mod ledger {

    use swell_syntax::ledger::{Ledger, Stop};
    use swell_syntax::{Failure, ParseOptions, parse_script_with};

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[derive(Debug, Default)]
    struct Counting {
        charges: usize,
        charged: usize,
        credited: usize,
        refuse_at: Option<usize>,
        limit: Option<usize>,
        peak: usize,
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
            if let Some(limit) = self.limit
                && self.held() + bytes > limit
            {
                return Err(Stop::OverBudget);
            }
            self.charged += bytes;
            self.peak = self.peak.max(self.held());
            Ok(())
        }

        fn credit(&mut self, bytes: usize) {
            self.credited += bytes;
        }

        fn poll(&mut self) -> Result<(), Stop> {
            Ok(())
        }
    }

    /// The ledger holds exactly the tree of a parse that ends, nothing once the tree is dropped, and
    /// nothing after any charge is refused, for sources with initializers, without, and mixed.
    #[test]
    fn for_in_initializer_ledger_is_exact() {
        let options = ParseOptions { max_nesting: 1000 };
        let init = "for (var a = 0 in {}) ; for (var b = function () {} in {}) ; for (var c = [1, 2, 3] in {x: 1}) { var d; }";
        let plain = "for (var a in {}) ; for (var b in {}) ; for (var c in {x: 1}) { var d; }";
        let many_init = "for (var a = 0 in {}) ;".repeat(300);
        let many_plain = "for (var a in {}) ;".repeat(300);
        let errors = "for (var a = 0 in {}) ; for (var [b] = 0 in {}) ;";
        let errors2 = "for (var a = 0 in {}) ; for (var b = 0 of []) ;";
        let errors3 = "for (var a = 0 in {}) ; for (let b = 0 in {}) ;";
        let errors4 = "for (var a = 0 in {}) ; for (var b = 1, c in {}) ;";
        let errors5 = "'use strict'; for (var a = 0 in {}) ;";
        let mut failures = Vec::new();
        for (name, text) in [
            ("init", init.to_string()),
            ("plain", plain.to_string()),
            ("many_init", many_init.clone()),
            ("many_plain", many_plain.clone()),
            ("errors", errors.to_string()),
            ("errors2", errors2.to_string()),
            ("errors3", errors3.to_string()),
            ("errors4", errors4.to_string()),
            ("errors5", errors5.to_string()),
        ] {
            let source = units(&text);
            let mut ledger = Counting::default();
            let answer = parse_script_with(&source, options, &mut ledger);
            let ok = answer.is_ok();
            let need;
            match answer {
                Ok(script) => {
                    if ledger.held() != script.charged {
                        failures.push(format!(
                            "{name}: held {} != charged {}",
                            ledger.held(),
                            script.charged
                        ));
                    }
                    if script.charged != script.capacity_bytes() {
                        failures.push(format!(
                            "{name}: charged {} != capacity {}",
                            script.charged,
                            script.capacity_bytes()
                        ));
                    }
                    need = ledger.peak;
                    drop(script);
                }
                Err(f) => {
                    drop(f);
                    need = ledger.peak;
                    if ledger.held() != 0 {
                        failures.push(format!("{name}: error leaves {} held", ledger.held()));
                    }
                }
            }
            println!(
                "{name}: ok {ok} charges {} charged {} need {need}",
                ledger.charges, ledger.charged
            );
            let total = ledger.charges;
            let step = (total / 150).max(1);
            let mut n = 1;
            while n <= total {
                let mut l = Counting {
                    refuse_at: Some(n),
                    ..Counting::default()
                };
                let a = parse_script_with(&source, options, &mut l);
                let stopped = matches!(a, Err(Failure::Stopped(Stop::OverBudget)));
                drop(a);
                if !stopped {
                    failures.push(format!("{name}: charge {n}/{total} refused did not stop"));
                }
                if l.held() != 0 {
                    failures.push(format!(
                        "{name}: charge {n}/{total} refused leaves {} held",
                        l.held()
                    ));
                }
                n += step;
            }
            if ok {
                let mut l = Counting {
                    limit: Some(need - 1),
                    ..Counting::default()
                };
                let a = parse_script_with(&source, options, &mut l);
                let stopped = matches!(a, Err(Failure::Stopped(Stop::OverBudget)));
                drop(a);
                if !stopped {
                    failures.push(format!("{name}: a budget one under the need did not stop"));
                }
                if l.held() != 0 {
                    failures.push(format!("{name}: budget stop leaves {} held", l.held()));
                }
                let mut l = Counting {
                    limit: Some(need),
                    ..Counting::default()
                };
                let a = parse_script_with(&source, options, &mut l);
                if a.is_err() {
                    failures.push(format!("{name}: a budget equal to the need stopped"));
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    /// The bytes of n initializer loops are those of n plain loops plus a bounded share per loop.
    #[test]
    fn for_in_initializer_bytes_grow_linearly_and_match_plain() {
        let options = ParseOptions { max_nesting: 1000 };
        let measure = |text: &str| {
            let mut l = Counting::default();
            let s = parse_script_with(&units(text), options, &mut l).unwrap();
            s.charged
        };
        let i1 = measure(&"for (var a = 0 in {}) ;".repeat(100));
        let i2 = measure(&"for (var a = 0 in {}) ;".repeat(400));
        let p1 = measure(&"for (var a in {}) ;".repeat(100));
        let p2 = measure(&"for (var a in {}) ;".repeat(400));
        println!("init {i1} {i2}, plain {p1} {p2}");
        let per_init = (i2 - i1) / 300;
        let per_plain = (p2 - p1) / 300;
        assert!(per_init >= per_plain, "{per_init} < {per_plain}");
        assert!(per_init <= per_plain + 256, "{per_init} vs {per_plain}");
    }
}

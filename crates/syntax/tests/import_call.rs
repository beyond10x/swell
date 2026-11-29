//! `import(...)` and `import.meta` (`story:import-call-and-import-meta-syntax`): ImportCall
//! (`#sec-import-calls`), `import ( AssignmentExpression ,opt )` and `import (
//! AssignmentExpression , AssignmentExpression ,opt )`, and ImportMeta (`#sec-meta-properties`),
//! with their early errors: ImportMeta outside the Module goal
//! (`#sec-left-hand-side-expressions-static-semantics-early-errors`), neither a valid
//! assignment target (`#sec-static-semantics-assignmenttargettype`), `import` and `meta` written
//! with an escape (`#sec-keywords-and-reserved-words`). Both constructs were held until the
//! stories that run them (`import.meta` until `story:import-meta`, the ImportCall until
//! `story:dynamic-import`); where a test read the refusal of the ImportCall, the source parses
//! now, and the test reads [`PARSED_AT`].

use swell_syntax::{
    EvalContext, MessageKind, ParseOptions, SyntaxError, message_kind,
    parse_dynamic_async_function, parse_dynamic_async_generator_function, parse_dynamic_function,
    parse_dynamic_generator_function, parse_eval, parse_module, parse_script,
};

const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn options() -> ParseOptions {
    ParseOptions { max_nesting: LIMIT }
}

/// The first message of `answer`, each of whose errors must be a grammar or early error (no
/// refusal, no limit) at a line and column from 1; otherwise what went wrong. `what` names the
/// source in the answer.
fn first_error<T>(what: &str, answer: Result<T, Vec<SyntaxError>>) -> Result<String, String> {
    let errors = match answer {
        Ok(_) => return Err(format!("{what}: parsed")),
        Err(errors) => errors,
    };
    let wrong = errors
        .iter()
        .find(|e| message_kind(&e.message) != MessageKind::Grammar || e.line < 1 || e.column < 1);
    if let Some(e) = wrong {
        return Err(format!("{what}: not a grammar or early error: {e:?}"));
    }
    errors
        .first()
        .map(|e| e.message.clone())
        .ok_or_else(|| format!("{what}: no error"))
}

/// The first error of `text` as a Script.
fn script_error(text: &str) -> Result<String, String> {
    first_error(
        &format!("script {text:?}"),
        parse_script(&units(text), options()),
    )
}

/// The first error of `text` as a module.
fn module_error(text: &str) -> Result<String, String> {
    first_error(
        &format!("module {text:?}"),
        parse_module(&units(text), options()),
    )
}

/// The first error of `answer` as `(message, line, column)`, or `"parsed"` with 0 and 0: the
/// answer whatever its kind, a held refusal included.
fn first_answer<T>(answer: Result<T, Vec<SyntaxError>>) -> (String, u32, u32) {
    match answer {
        Ok(_) => ("parsed".to_string(), 0, 0),
        Err(errors) => errors
            .first()
            .map(|e| (e.message.clone(), e.line, e.column))
            .unwrap_or_else(|| ("no error".to_string(), 0, 0)),
    }
}

/// An expected first error: (message, line, column).
type Answer = (&'static str, u32, u32);

const INVALID_TARGET: &str = "invalid assignment target";
const INVALID_PATTERN_TARGET: &str = "invalid destructuring assignment target";
const META_OUTSIDE_MODULE: &str = "import.meta outside a module";
const PARSED: &str = "parsed";
/// The answer of a source that parses, as [`first_answer`] writes it.
const PARSED_AT: Answer = (PARSED, 0, 0);
const NESTING_100: &str = "nesting deeper than parser_nesting (100)";

/// A source with an `import(...)` and an early error or a grammar error beside it answers that
/// error, never the refusal the call holds: a held construct is refused only when the source has
/// no error (`docs/design/engine.md`, section 12, "A part before its slice"). On the base the
/// parse stopped at the `import` with the refusal.
#[test]
fn an_early_error_beside_an_import_call_is_reported() {
    for (text, message) in [
        (
            "import(\"a\");\nlet x; let x;",
            "duplicate lexical declaration of x",
        ),
        (
            "let x; let x;\nimport(\"a\");",
            "duplicate lexical declaration of x",
        ),
        (
            "x = import(\"a\", { with: { type: \"json\" } },);\nnew.target;",
            "new.target outside a function",
        ),
        ("f(import(\"a\"));\n)", "unexpected token )"),
        (
            "\"use strict\";\nimport(x);\nvar eval;",
            "eval may not be bound in strict mode code",
        ),
        (
            "function f() { return import(a).then(b); }\nbreak;",
            "break outside of a loop or switch",
        ),
    ] {
        assert_eq!(script_error(text), Ok(message.to_string()), "{text:?}");
    }
    for (text, message) in [
        (
            "import(\"a\");\nlet x; let x;",
            "duplicate lexical declaration of x",
        ),
        (
            "x = import.meta;\nlet x; let x;",
            "duplicate lexical declaration of x",
        ),
        ("export default import.meta;\n)", "unexpected token )"),
    ] {
        assert_eq!(module_error(text), Ok(message.to_string()), "{text:?}");
    }
}

/// An ImportCall is no valid assignment target (`#sec-static-semantics-assignmenttargettype`):
/// not on the left of `=` or a compound assignment, not the operand of `++` or `--`, not the
/// head of a for-in or for-of, not a target of a destructuring assignment; in a Script and in a
/// module alike.
#[test]
fn import_call_is_no_assignment_or_update_target() {
    let cases = [
        ("import(x)++;", INVALID_TARGET),
        ("--import(x);", INVALID_TARGET),
        ("import(x) = 1;", INVALID_TARGET),
        ("import(x, y) += 1;", INVALID_TARGET),
        ("for (import(x) of y);", INVALID_TARGET),
        ("for (import(x) in y);", INVALID_TARGET),
        ("[import(x)] = y;", INVALID_PATTERN_TARGET),
        ("({ a: import(x) } = y);", INVALID_PATTERN_TARGET),
        ("[...import(x)] = y;", INVALID_PATTERN_TARGET),
    ];
    for (text, message) in cases {
        assert_eq!(script_error(text), Ok(message.to_string()), "{text:?}");
        assert_eq!(module_error(text), Ok(message.to_string()), "{text:?}");
    }
}

/// An ImportCall is a CallExpression and no MemberExpression, so `new import(x)` is no
/// expression of the grammar; `import` followed by neither `(` nor `.`, and `import.` followed
/// by anything but `meta`, is a grammar error; so are an ImportCall with no argument, with a
/// spread argument or with a third argument (`#sec-import-calls`).
#[test]
fn new_import_and_bare_import_are_syntax_errors() {
    for (text, message) in [
        ("new import(\"a\");", "import call after new"),
        ("x = new import(\"a\", {});", "import call after new"),
        ("x = new new import(\"a\");", "import call after new"),
        ("x = import;", "unexpected token import"),
        ("x = import + 1;", "unexpected token import"),
        ("x = import?.(\"a\");", "unexpected token import"),
        ("x = import.foo;", "unexpected token foo"),
        ("x = import();", "import call with no argument"),
        ("x = import(,);", "unexpected token ,"),
        ("x = import(...a);", "spread argument in an import call"),
        ("x = import(a, ...b);", "spread argument in an import call"),
        (
            "x = import(a, b, c);",
            "import call with more than two arguments",
        ),
        (
            "x = import(a, b, ...c);",
            "import call with more than two arguments",
        ),
        ("x = import(a b);", "unexpected token b"),
    ] {
        assert_eq!(script_error(text), Ok(message.to_string()), "{text:?}");
        assert_eq!(module_error(text), Ok(message.to_string()), "{text:?}");
    }
}

/// In a module, ImportMeta is no valid assignment target either
/// (`#sec-static-semantics-assignmenttargettype`), in parentheses or not.
#[test]
fn import_meta_is_no_assignment_target_in_a_module() {
    for (text, message) in [
        ("import.meta = 1;", INVALID_TARGET),
        ("(import.meta) = 1;", INVALID_TARGET),
        ("import.meta += 1;", INVALID_TARGET),
        ("import.meta ??= 1;", INVALID_TARGET),
        ("import.meta++;", INVALID_TARGET),
        ("--import.meta;", INVALID_TARGET),
        ("for (import.meta of y);", INVALID_TARGET),
        ("for (import.meta in y);", INVALID_TARGET),
        ("[import.meta] = y;", INVALID_PATTERN_TARGET),
        ("({ a: import.meta } = y);", INVALID_PATTERN_TARGET),
        (
            "function f() { [...import.meta] = y; }",
            INVALID_PATTERN_TARGET,
        ),
    ] {
        assert_eq!(module_error(text), Ok(message.to_string()), "{text:?}");
    }
}

/// `import` and `meta` are written without an escape (`#sec-keywords-and-reserved-words`): an
/// `import` with an escape is an identifier that spells a reserved word, and an escaped `meta`
/// after `import.` is the early error of the same rule.
#[test]
fn escaped_import_and_escaped_meta_are_syntax_errors() {
    let import = "keyword import must not contain escaped characters";
    let meta = "keyword meta must not contain escaped characters";
    for (text, message) in [
        ("im\\u0070ort(\"a\");", import),
        ("x = \\u{69}mport(\"a\");", import),
        ("x = im\\u0070ort.meta;", import),
        ("x = import.m\\u0065ta;", meta),
        ("import.\\u{6d}eta;", meta),
    ] {
        assert_eq!(module_error(text), Ok(message.to_string()), "{text:?}");
    }
    for (text, message) in [
        ("im\\u0070ort(\"a\");", import),
        ("x = \\u{69}mport(\"a\");", import),
        ("x = import.m\\u0065ta;", meta),
    ] {
        assert_eq!(script_error(text), Ok(message.to_string()), "{text:?}");
    }
}

/// ImportMeta outside the Module goal is a SyntaxError
/// (`#sec-left-hand-side-expressions-static-semantics-early-errors`): eval code is parsed as a
/// Script (`#sec-performeval`, step 12.a), under each of PerformEval's flags and from a strict
/// caller too, and so is the body of a `Function` (`#sec-createdynamicfunction`) and a Script.
#[test]
fn import_meta_in_eval_code_of_a_script_is_a_syntax_error() {
    let message = Ok(META_OUTSIDE_MODULE.to_string());
    let contexts = [
        EvalContext::from(false),
        EvalContext::from(true),
        EvalContext {
            in_function: true,
            ..EvalContext::from(false)
        },
        EvalContext {
            in_function: true,
            in_method: true,
            in_derived_constructor: true,
            ..EvalContext::from(false)
        },
    ];
    for text in [
        "import.meta;",
        "x = import.meta.url;",
        "() => import.meta;",
        "function f() { return import.meta; }",
    ] {
        for context in contexts {
            let answer = parse_eval(&units(text), context, options());
            assert_eq!(
                first_error(&format!("eval {text:?} {context:?}"), answer),
                message,
                "{text:?} {context:?}"
            );
        }
        let answer = parse_dynamic_function(&[], &units(text), options());
        assert_eq!(
            first_error(&format!("function body {text:?}"), answer),
            message
        );
        assert_eq!(script_error(text), message, "{text:?}");
    }
}

/// The grammar of ImportCall and ImportMeta against the draft's productions, in a Script and a
/// module: what parses (held before `story:dynamic-import`) and the grammar errors; the
/// arguments are `AssignmentExpression[+In]`, so `in` stands inside them in a `for` head.
#[test]
fn import_call_and_import_meta_grammar_in_both_goals() {
    // (source, script answer, module answer); each answer (message, line, column).
    let cases: &[(&str, Answer, Answer)] = &[
        ("import(a,);", PARSED_AT, PARSED_AT),
        ("import(a, b,);", PARSED_AT, PARSED_AT),
        ("import(a,\n);", PARSED_AT, PARSED_AT),
        ("import(a = b);", PARSED_AT, PARSED_AT),
        ("for (import(a in b);;);", PARSED_AT, PARSED_AT),
        ("for (x = import(a, b in c);;);", PARSED_AT, PARSED_AT),
        (
            "function* g() { import(yield a, yield b); }",
            PARSED_AT,
            PARSED_AT,
        ),
        (
            "import(yield);",
            PARSED_AT,
            ("yield is a reserved word in strict mode code", 1, 8),
        ),
        (
            "async function f() { import(await x); }",
            PARSED_AT,
            PARSED_AT,
        ),
        ("import(await x);", ("unexpected token x", 1, 14), PARSED_AT),
        ("import\n(a);", PARSED_AT, PARSED_AT),
        ("x\nimport(a);", PARSED_AT, PARSED_AT),
        ("import(a)(b)`t`[c]?.d;", PARSED_AT, PARSED_AT),
        ("new (import(a));", PARSED_AT, PARSED_AT),
        ("(a = import(b)) => 0;", PARSED_AT, PARSED_AT),
        ("async (a = import(b)) => 0;", PARSED_AT, PARSED_AT),
        ("[a = import(b)] = c;", PARSED_AT, PARSED_AT),
        ("class C extends import(a) {}", PARSED_AT, PARSED_AT),
        ("import(a, import(b, import(c)));", PARSED_AT, PARSED_AT),
        (
            "a?.import(b); x.import(a); ({ import(a) {} });",
            ("parsed", 0, 0),
            ("parsed", 0, 0),
        ),
        (
            "class C { import(a) {} static import(b) {} }",
            ("parsed", 0, 0),
            ("parsed", 0, 0),
        ),
        (
            "import(a,,);",
            ("unexpected token ,", 1, 10),
            ("unexpected token ,", 1, 10),
        ),
        (
            "(import(a)) => 0;",
            ("unexpected token =>", 1, 13),
            ("unexpected token =>", 1, 13),
        ),
        (
            "async (import(a)) => 0;",
            ("unexpected token =>", 1, 19),
            ("unexpected token =>", 1, 19),
        ),
        (
            "import(a) => 0;",
            ("unexpected token =>", 1, 11),
            ("unexpected token =>", 1, 11),
        ),
        (
            "(import(a)) = b;",
            ("invalid assignment target", 1, 2),
            ("invalid assignment target", 1, 2),
        ),
        (
            "import(a)?.x = 1;",
            ("invalid assignment target", 1, 1),
            ("invalid assignment target", 1, 1),
        ),
        (
            "new\nimport(a);",
            ("import call after new", 2, 1),
            ("import call after new", 2, 1),
        ),
        (
            "new import;",
            ("unexpected token import", 1, 5),
            ("unexpected token import", 1, 5),
        ),
        (
            "new import.meta();",
            (META_OUTSIDE_MODULE, 1, 5),
            ("parsed", 0, 0),
        ),
        (
            "import\n.\nmeta;",
            (META_OUTSIDE_MODULE, 1, 1),
            ("parsed", 0, 0),
        ),
        (
            "import /* c */ . /* c */ meta.x`t`;",
            (META_OUTSIDE_MODULE, 1, 1),
            ("parsed", 0, 0),
        ),
        (
            "impor\\u{74}(a);",
            ("keyword import must not contain escaped characters", 1, 1),
            ("keyword import must not contain escaped characters", 1, 1),
        ),
        (
            "import.met\\u{61};",
            ("keyword meta must not contain escaped characters", 1, 8),
            ("keyword meta must not contain escaped characters", 1, 8),
        ),
        (
            "(import.meta) = 1;",
            (META_OUTSIDE_MODULE, 1, 2),
            ("invalid assignment target", 1, 2),
        ),
    ];
    for (text, script, module) in cases {
        let s = first_answer(parse_script(&units(text), options()));
        let m = first_answer(parse_module(&units(text), options()));
        assert_eq!((s.0.as_str(), s.1, s.2), *script, "script {text:?}");
        assert_eq!((m.0.as_str(), m.1, m.2), *module, "module {text:?}");
    }
}

/// The early errors the walk of the tree finds (`early.rs`: a CoverInitializedName, a legacy
/// octal literal in strict mode code, an undeclared private name) inside either argument of an
/// ImportCall are reported, not the hold: the walk visits the specifier and the options.
#[test]
fn early_errors_inside_either_argument_are_reported() {
    let cases: &[(&str, &str)] = &[
        (
            "import({ b = 1 });",
            "invalid shorthand property initializer",
        ),
        (
            "import(\"a\", { b = 1 });",
            "invalid shorthand property initializer",
        ),
        (
            "\"use strict\"; import(010);",
            "legacy octal literal in strict mode code",
        ),
        (
            "\"use strict\"; import(\"a\", 010);",
            "legacy octal literal in strict mode code",
        ),
        (
            "\"use strict\"; import(\"a\", 010,);",
            "legacy octal literal in strict mode code",
        ),
        (
            "class C { m() { import(\"a\", this.#x); } }",
            "private name #x is not declared in an enclosing class",
        ),
    ];
    for (text, message) in cases {
        assert_eq!(script_error(text), Ok(message.to_string()), "{text:?}");
    }
    for (text, message) in [
        (
            "import(\"a\", 010);",
            "legacy octal literal in strict mode code",
        ),
        (
            "x = import.meta; import(\"a\", { b = 1 });",
            "invalid shorthand property initializer",
        ),
    ] {
        assert_eq!(module_error(text), Ok(message.to_string()), "{text:?}");
    }
}

/// The sources that answered the hold of the ImportCall, the first held construct, parse since
/// `story:dynamic-import`, also inside a function never called; an error before or after the
/// call is answered.
#[test]
fn the_first_hold_of_a_module_is_answered() {
    let cases: &[(&str, Answer)] = &[
        ("import(\"a\"); import.meta;", PARSED_AT),
        ("import.meta; import(\"a\");", PARSED_AT),
        ("await import(\"a\");", PARSED_AT),
        ("import(await a);", PARSED_AT),
        ("import * as ns from \"m\"; import(\"a\");", PARSED_AT),
        (
            "export * as ns from \"m\"; export default import.meta;",
            ("parsed", 0, 0),
        ),
        ("function never() { import(\"a\"); }", PARSED_AT),
        ("function never() { import.meta; }", ("parsed", 0, 0)),
        (
            "import(\"a\"); import.meta.x = 1; break;",
            ("break outside of a loop or switch", 1, 33),
        ),
        (
            "break; import.meta;",
            ("break outside of a loop or switch", 1, 1),
        ),
    ];
    for (text, answer) in cases {
        let m = first_answer(parse_module(&units(text), options()));
        assert_eq!((m.0.as_str(), m.1, m.2), *answer, "module {text:?}");
    }
}

/// Eval code: an error of PerformEval's flags (ContainsArguments with inClassFieldInitializer,
/// AllPrivateIdentifiersValid) is answered with an `import()` before it or after it, which
/// parses alone (held before `story:dynamic-import`).
#[test]
fn eval_code_errors_win_over_the_held_import_call() {
    let field = EvalContext {
        in_function: true,
        in_method: true,
        in_class_field_initializer: true,
        ..EvalContext::from(false)
    };
    for (text, context, message) in [
        (
            "x = arguments; import(\"a\");",
            field,
            "arguments in eval code in a class field initializer",
        ),
        (
            "import(\"a\"); x = arguments;",
            field,
            "arguments in eval code in a class field initializer",
        ),
        (
            "import(\"a\", arguments);",
            field,
            "arguments in eval code in a class field initializer",
        ),
        (
            "import(\"a\"); a.#x;",
            EvalContext::from(false),
            "private name #x is not declared in an enclosing class",
        ),
    ] {
        let answer = parse_eval(&units(text), context, options());
        assert_eq!(first_answer(answer).0, message, "{text:?} {context:?}");
    }
    let names = EvalContext {
        private_names: &["#x"],
        ..EvalContext::from(false)
    };
    let answer = parse_eval(&units("import(\"a\"); a.#x;"), names, options());
    assert_eq!(first_answer(answer), (PARSED.to_string(), 0, 0));
}

/// The nesting limit: each ImportCall takes its levels and gives them back, so many calls one
/// after another stay within a small limit; nested calls past the limit, in either argument,
/// fail with the nesting error alone.
#[test]
fn import_calls_give_back_their_nesting_levels() {
    let limited = |n| ParseOptions { max_nesting: n };
    let siblings = "import(a, b);\n".repeat(2_000);
    let answer = parse_script(&units(&siblings), limited(40));
    assert_eq!(first_answer(answer), (PARSED.to_string(), 0, 0));
    for (open, close) in [("import(", ")"), ("import(0, ", ")")] {
        let deep = format!("{}0{}", open.repeat(5_000), close.repeat(5_000));
        let errors = parse_script(&units(&deep), limited(1_000))
            .err()
            .unwrap_or_default();
        assert_eq!(errors.len(), 1, "{open}");
        assert_eq!(
            errors[0].message, "nesting deeper than parser_nesting (1000)",
            "{open}"
        );
        let shallow = format!("{}0{}", open.repeat(50), close.repeat(50));
        let answer = parse_script(&units(&shallow), limited(1_000));
        assert_eq!(first_answer(answer), (PARSED.to_string(), 0, 0), "{open}");
    }
}

/// An ImportCall is an entry of the depth counter of its own: one nesting level of `import(`
/// (or `import(0, `) enters `assignment`, `binary`, `unary`, `left_hand_side`,
/// `member_or_new`, `primary` and `import_call`, 7 levels, since the ImportCall is parsed as a
/// primary expression inside `member_or_new`. One level of `f(` enters 6: `assignment`,
/// `binary`, `unary`, `left_hand_side`, `call_rest` and `arguments` (`member_or_new` and
/// `primary` of the callee `f` have left before `left_hand_side` calls `call_rest`). Around the
/// nest, an expression statement enters `script`, `body`, `statement`, `expression_statement`
/// and `expression`, 5, and the innermost `0` enters `assignment` to `primary`, 6. So `n`
/// levels of `import(` reach depth 11 + 7 n: at `parser_nesting` 100, 12 levels (95) are
/// admitted and 13 (102) refused, in either argument; `n` levels of `f(` reach 11 + 6 n, 14
/// (95) admitted and 15 (101) refused. Without the entry of `import_call` a level of `import(`
/// would take 6, as one of `f(`, and 14 would be admitted.
#[test]
fn import_call_nesting_is_refused_at_its_depth() {
    let limited = ParseOptions { max_nesting: 100 };
    let nest = |open: &str, n: usize| format!("{}0{};", open.repeat(n), ")".repeat(n));
    for (open, admitted, deepest) in [
        ("import(", PARSED, 12),
        ("import(0, ", PARSED, 12),
        ("f(", "parsed", 14),
    ] {
        let at = first_answer(parse_script(&units(&nest(open, deepest)), limited));
        assert_eq!(at.0, admitted, "{open:?} {deepest} levels");
        let past = first_answer(parse_script(&units(&nest(open, deepest + 1)), limited));
        assert_eq!(past.0, NESTING_100, "{open:?} {} levels", deepest + 1);
    }
}

/// A nest that mixes `import(`, `import(0, ` and `f(` is refused at the depth the two counts of
/// `import_call_nesting_is_refused_at_its_depth` give together: 11 + 7 per `import(` (either
/// position) + 6 per `f(`, refused when it passes `parser_nesting` 100.
#[test]
fn mixed_nest_is_refused_at_the_summed_depth() {
    let limited = ParseOptions { max_nesting: 100 };
    let alternate = |first: &str, second: &str, n: usize| {
        let opens: String = (0..n)
            .map(|i| if i % 2 == 0 { first } else { second })
            .collect();
        format!("{opens}0{};", ")".repeat(n))
    };
    let prefix = |a: usize, b: usize| {
        format!(
            "{}{}0{};",
            "import(".repeat(a),
            "f(".repeat(b),
            ")".repeat(a + b)
        )
    };
    let cases: Vec<(String, usize)> = vec![
        (prefix(5, 9), 100),
        (prefix(6, 8), 101),
        (prefix(1, 13), 96),
        (prefix(1, 14), 102),
        (prefix(2, 12), 97),
        (prefix(3, 11), 98),
        (prefix(4, 10), 99),
        (alternate("import(", "f(", 13), 96),
        (alternate("import(", "f(", 14), 102),
        (alternate("f(", "import(", 13), 95),
        (alternate("f(", "import(", 14), 102),
        (alternate("import(0, ", "f(", 13), 96),
        (alternate("f(", "import(0, ", 14), 102),
        (alternate("import(", "import(0, ", 12), 95),
        (alternate("import(0, ", "import(", 13), 102),
    ];
    for (text, depth) in cases {
        let answer = first_answer(parse_script(&units(&text), limited));
        if depth > 100 {
            assert_eq!(answer.0, NESTING_100, "{text} (depth {depth})");
        } else {
            assert_eq!(answer.0, PARSED, "{text} (depth {depth})");
        }
    }
}

/// ImportMeta is no part of a FunctionBody or FormalParameters
/// (`#sec-left-hand-side-expressions-static-semantics-early-errors`): the parameters and the
/// body of each kind of dynamic function (`#sec-createdynamicfunction`: `Function`,
/// `%GeneratorFunction%`, `%AsyncFunction%`, `%AsyncGeneratorFunction%`) answer the SyntaxError.
#[test]
fn import_meta_in_every_dynamic_function_is_a_syntax_error() {
    type Entry = fn(&[u16], &[u16], ParseOptions) -> Result<swell_syntax::Script, Vec<SyntaxError>>;
    let entries: [(&str, Entry); 4] = [
        ("function", parse_dynamic_function),
        ("generator", parse_dynamic_generator_function),
        ("async", parse_dynamic_async_function),
        ("async generator", parse_dynamic_async_generator_function),
    ];
    let message = Ok(META_OUTSIDE_MODULE.to_string());
    for (kind, entry) in entries {
        for (parameters, body) in [
            ("", "import.meta;"),
            ("", "return () => import.meta.url;"),
            ("a = import.meta", ""),
            ("a, { b } = import.meta", "return a;"),
        ] {
            let answer = entry(&units(parameters), &units(body), options());
            let what = format!("{kind} ({parameters}) {{{body}}}");
            assert_eq!(first_error(&what, answer), message, "{what}");
        }
    }
}

/// With the hold gone, the forms of ImportCall the grammar
/// accepts parse as a Script and as a Module, and the forms it does not are grammar errors in
/// both goals.
#[test]
fn import_call_forms_after_the_hold() {
    let accepted = [
        "import(x)",
        "import(x,)",
        "import(x, y)",
        "import(x, y,)",
        "new (import(x))",
        "import(x).then()",
        "import(x)\n(y)",
        "import(x);",
        "for (import(a in b); ; ) break;",
        "for (var v = import(a in b); ; ) break;",
        "async function f() { await import(x); }",
        "x = import(x) || import(y, { with: { type: 'json' } });",
    ];
    for text in accepted {
        assert!(
            parse_script(&units(text), options()).is_ok(),
            "script {text:?}: {:?}",
            script_error(text)
        );
        assert!(
            parse_module(&units(text), options()).is_ok(),
            "module {text:?}: {:?}",
            module_error(text)
        );
    }
    for text in ["await import(x);", "import('a').then(); import x from 'y';"] {
        assert!(
            parse_module(&units(text), options()).is_ok(),
            "module {text:?}: {:?}",
            module_error(text)
        );
    }
    let refused = [
        "import()",
        "import(...x)",
        "import(x, y, z)",
        "new import(x)",
        "import(x) = 1",
        "import?.(x)",
        "import(x)++",
        "typeof import",
        "import",
        "import(x,,)",
        "import(,x)",
    ];
    for text in refused {
        assert!(
            script_error(text).is_ok(),
            "script {text:?}: {:?}",
            script_error(text)
        );
        assert!(
            module_error(text).is_ok(),
            "module {text:?}: {:?}",
            module_error(text)
        );
    }
}

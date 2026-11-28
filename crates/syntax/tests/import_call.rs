//! `import(...)` and `import.meta` (`story:import-call-and-import-meta-syntax`): ImportCall
//! (`#sec-import-calls`), `import ( AssignmentExpression ,opt )` and `import (
//! AssignmentExpression , AssignmentExpression ,opt )`, and ImportMeta (`#sec-meta-properties`),
//! with their early errors: ImportMeta outside the Module goal
//! (`#sec-left-hand-side-expressions-static-semantics-early-errors`), neither a valid
//! assignment target (`#sec-static-semantics-assignmenttargettype`), `import` and `meta` written
//! with an escape (`#sec-keywords-and-reserved-words`). Both constructs are held until the
//! stories that run them; the holds are shown by the sources of `tests/sources/held/` alone, so
//! every test here reads an error that stays an error once a hold is lifted, and lifting a hold
//! changes no test of this module.

use swell_syntax::{
    EvalContext, MessageKind, ParseOptions, SyntaxError, message_kind, parse_dynamic_function,
    parse_eval, parse_module, parse_script,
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

const INVALID_TARGET: &str = "invalid assignment target";
const INVALID_PATTERN_TARGET: &str = "invalid destructuring assignment target";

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
    let message = Ok("import.meta outside a module".to_string());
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

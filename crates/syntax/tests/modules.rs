//! The Module goal (`#sec-modules`): `swell_syntax::parse_module`, the forms of ImportDeclaration
//! and ExportDeclaration (`#sec-imports`, `#sec-exports`) with their attributes and string names,
//! the lists of ParseModule (`#sec-parsemodule`: ModuleRequests, ImportEntries and the three
//! lists of export entries, with the records of `#sec-modulerequest-record`,
//! `#sec-importentry-record` and `#sec-exportentry-record`), the early errors of a module
//! (`#sec-module-semantics-static-semantics-early-errors`,
//! `#sec-imports-static-semantics-early-errors`, `#sec-exports-static-semantics-early-errors`),
//! the strictness of the goal (`#sec-strict-mode-code`), `await` as a reserved word of it
//! (`#sec-keywords-and-reserved-words`), HTML-like comments, which the goal does not have
//! (`#sec-html-like-comments`), and `import` and `export` in a Script. The two constructs this
//! story holds (a namespace import and top-level `await`) are shown by the held sources of
//! `tests/sources/held/`, not here, so that lifting a hold changes no test of this module.

use swell_syntax::ast::{
    BinaryOp, ExportEntry, ExportImportName, Expr, ImportAttribute, ImportEntry, ImportName,
    ModuleRequest, Stmt, UnaryOp, UpdateOp,
};
use swell_syntax::{
    MessageKind, Module, ParseOptions, SyntaxError, message_kind, parse_module, parse_script,
};

const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn module(text: &str) -> Result<Module, Vec<SyntaxError>> {
    parse_module(&units(text), ParseOptions { max_nesting: LIMIT })
}

/// The module `text`, or what keeps it from parsing.
fn parsed(text: &str) -> Result<Module, String> {
    module(text).map_err(|errors| format!("{text:?}: {errors:?}"))
}

/// The first message of the errors of the module `text`, each of which must be a grammar or
/// early error (no refusal, no limit) at a line and column from 1; otherwise what went wrong.
fn early_error(text: &str) -> Result<String, String> {
    let errors = match module(text) {
        Ok(_) => return Err(format!("{text:?} parsed as a module")),
        Err(errors) => errors,
    };
    let wrong = errors
        .iter()
        .find(|e| message_kind(&e.message) != MessageKind::Grammar || e.line < 1 || e.column < 1);
    if let Some(e) = wrong {
        return Err(format!("{text:?}: not a grammar or early error: {e:?}"));
    }
    errors
        .first()
        .map(|e| e.message.clone())
        .ok_or_else(|| format!("{text:?}: no error"))
}

fn request(specifier: &str, attributes: &[(&str, &str)]) -> ModuleRequest {
    ModuleRequest {
        specifier: units(specifier),
        attributes: attributes
            .iter()
            .map(|(key, value)| ImportAttribute {
                key: units(key),
                value: units(value),
            })
            .collect(),
    }
}

fn import(module_request: usize, import_name: Option<&str>, local_name: &str) -> ImportEntry {
    ImportEntry {
        module_request,
        import_name: match import_name {
            Some(name) => ImportName::Name(name.to_string()),
            None => ImportName::Namespace,
        },
        local_name: local_name.to_string(),
    }
}

/// An ExportEntry Record of a local binding: [[ModuleRequest]] and [[ImportName]] null.
fn local(export_name: &str, local_name: &str) -> ExportEntry {
    ExportEntry {
        export_name: Some(export_name.to_string()),
        module_request: None,
        import_name: None,
        local_name: Some(local_name.to_string()),
    }
}

/// An ExportEntry Record of a name another module exports: [[LocalName]] null.
fn indirect(export_name: &str, module_request: usize, import_name: &str) -> ExportEntry {
    ExportEntry {
        export_name: Some(export_name.to_string()),
        module_request: Some(module_request),
        import_name: Some(ExportImportName::Name(import_name.to_string())),
        local_name: None,
    }
}

#[test]
fn import_default_named_and_side_effect_forms_yield_their_entries() {
    let m = parsed(concat!(
        "import d from \"a\";\n",
        "import { x, y as z, \"s t\" as w, default as dd, } from \"b\";\n",
        "import d2, { q } from \"a\";\n",
        "import \"c\";\n",
        "import {} from \"e\";\n",
    ))
    .unwrap();
    // ModuleRequests: each request once, in the order of its first declaration
    // (`#sec-static-semantics-modulerequests`), a side-effect import and an empty clause too.
    assert_eq!(
        m.requests,
        vec![
            request("a", &[]),
            request("b", &[]),
            request("c", &[]),
            request("e", &[])
        ]
    );
    // ImportEntries (`#sec-static-semantics-importentries`), Table "Import Forms Mappings to
    // ImportEntry Records" of `#sec-importentry-record`.
    assert_eq!(
        m.import_entries,
        vec![
            import(0, Some("default"), "d"),
            import(1, Some("x"), "x"),
            import(1, Some("y"), "z"),
            import(1, Some("s t"), "w"),
            import(1, Some("default"), "dd"),
            import(0, Some("default"), "d2"),
            import(0, Some("q"), "q"),
        ]
    );
    assert!(m.local_export_entries.is_empty());
    assert!(m.indirect_export_entries.is_empty());
    assert!(m.star_export_entries.is_empty());
    assert!(!m.top_level_await);
    assert_eq!(m.items.len(), 5);
    // What the parse charged is what the tree holds: the items, the lists and the arenas.
    assert_eq!(m.charged, m.capacity_bytes());
}

#[test]
fn import_with_attributes_yields_the_request_with_its_attributes() {
    let m = parsed(concat!(
        "import a from \"m\" with { \"x-y\": \"1\", type: \"json\" };\n",
        "import b from \"m\" with { type: \"json\", \"x-y\": \"1\", };\n",
        "import c from \"m\";\n",
        "import d from \"m\" with {};\n",
        "import \"m\" with { type: \"css\" };\n",
        "export { v } from \"m\" with { type: \"json\", \"x-y\": \"1\" };\n",
    ))
    .unwrap();
    // WithClauseToAttributes sorts the attributes by key (`#sec-withclausetoattributes`), and
    // ModuleRequestsEqual compares the specifier and the attributes as a set
    // (`#sec-modulerequestsequal`): the first two declarations and the last make one request,
    // and an empty `with {}` is the request without attributes.
    assert_eq!(
        m.requests,
        vec![
            request("m", &[("type", "json"), ("x-y", "1")]),
            request("m", &[]),
            request("m", &[("type", "css")]),
        ]
    );
    assert_eq!(
        m.import_entries,
        vec![
            import(0, Some("default"), "a"),
            import(0, Some("default"), "b"),
            import(1, Some("default"), "c"),
            import(1, Some("default"), "d"),
        ]
    );
    assert_eq!(m.indirect_export_entries, vec![indirect("v", 0, "v")]);
    assert_eq!(m.charged, m.capacity_bytes());
}

#[test]
fn duplicate_attribute_key_is_a_syntax_error() {
    for (text, key) in [
        (
            "import a from \"m\" with { type: \"json\", type: \"css\" };",
            "type",
        ),
        (
            "import a from \"m\" with { type: \"json\", \"type\": \"json\" };",
            "type",
        ),
        ("import \"m\" with { \"k\": \"1\", k: \"2\" };", "k"),
        (
            "export * from \"m\" with { a: \"1\", b: \"2\", a: \"3\" };",
            "a",
        ),
    ] {
        assert_eq!(
            early_error(text).unwrap(),
            format!("duplicate import attribute key {key}"),
            "{text:?}"
        );
    }
    // Keys that differ only in case are two keys.
    let m = parsed("import a from \"m\" with { type: \"json\", Type: \"css\" };").unwrap();
    assert_eq!(
        m.requests,
        vec![request("m", &[("Type", "css"), ("type", "json")])]
    );
}

#[test]
fn export_declarations_yield_local_entries() {
    let m = parsed(concat!(
        "export var v1, [v2] = [1];\n",
        "export let l = 1;\n",
        "export const c = 2;\n",
        "export function f() {}\n",
        "export async function af() {}\n",
        "export function* g() {}\n",
        "export async function* ag() {}\n",
        "export class C {}\n",
    ))
    .unwrap();
    assert_eq!(
        m.local_export_entries,
        ["v1", "v2", "l", "c", "f", "af", "g", "ag", "C"]
            .iter()
            .map(|n| local(n, n))
            .collect::<Vec<_>>()
    );
    assert!(m.requests.is_empty());
    assert!(m.indirect_export_entries.is_empty());
    assert!(m.star_export_entries.is_empty());
    // Every declaration is a statement of the module's body, for the walks after the parse.
    assert_eq!(m.body.len(), 8);
}

#[test]
fn export_default_forms_bind_default() {
    for (text, local_name) in [
        ("export default function f() {}", "f"),
        ("export default function () {}", "*default*"),
        ("export default async function af() {}", "af"),
        ("export default async function () {}", "*default*"),
        ("export default function* g() {}", "g"),
        ("export default function* () {}", "*default*"),
        ("export default class K {}", "K"),
        ("export default class {}", "*default*"),
        ("export default class extends Object {}", "*default*"),
        ("export default 1 + 2;", "*default*"),
        ("export default (function () {});", "*default*"),
        ("export default async\nfunction f() {}", "*default*"),
    ] {
        let m = parsed(text).unwrap();
        assert_eq!(
            m.local_export_entries,
            vec![local("default", local_name)],
            "{text:?}"
        );
    }
    // A named default declaration binds its name in the module.
    assert_eq!(
        early_error("export default function f() {}\nlet f;").unwrap(),
        "duplicate lexical declaration of f"
    );
}

#[test]
fn export_named_and_from_forms_yield_indirect_entries() {
    let m = parsed(concat!(
        "import { a, b as bb } from \"x\";\n",
        "var loc;\n",
        "export { loc, loc as \"str name\", a, bb as cc };\n",
        "export { p, q as r, \"s t\" as u, default, } from \"y\";\n",
        "export {};\n",
    ))
    .unwrap();
    assert_eq!(m.requests, vec![request("x", &[]), request("y", &[])]);
    assert_eq!(
        m.local_export_entries,
        vec![local("loc", "loc"), local("str name", "loc")]
    );
    // An exported import is rewritten as a re-export of the module it came from
    // (`#sec-parsemodule`, step 10.a.ii).
    assert_eq!(
        m.indirect_export_entries,
        vec![
            indirect("a", 0, "a"),
            indirect("cc", 0, "b"),
            indirect("p", 1, "p"),
            indirect("r", 1, "q"),
            indirect("u", 1, "s t"),
            indirect("default", 1, "default"),
        ]
    );
    assert!(m.star_export_entries.is_empty());
}

#[test]
fn export_star_from_yields_a_star_entry() {
    let m = parsed("export * from \"a\";\nexport * from \"b\" with { type: \"json\" };\n").unwrap();
    assert_eq!(
        m.requests,
        vec![request("a", &[]), request("b", &[("type", "json")])]
    );
    assert_eq!(
        m.star_export_entries,
        (0..2)
            .map(|r| ExportEntry {
                export_name: None,
                module_request: Some(r),
                import_name: Some(ExportImportName::AllButDefault),
                local_name: None,
            })
            .collect::<Vec<_>>()
    );
    assert!(m.local_export_entries.is_empty());
    assert!(m.indirect_export_entries.is_empty());
}

#[test]
fn string_export_names_must_be_well_formed() {
    // `#sec-module-semantics-static-semantics-early-errors`, ModuleExportName : StringLiteral:
    // IsStringWellFormedUnicode of its SV.
    for text in [
        "var a;\nexport { a as \"\\uD800\" };",
        "import { \"\\uDC00\" as b } from \"m\";",
        "export { \"\\uD800\\uD800\" as x } from \"m\";",
        "export { x as \"a\\uDFFFb\" } from \"m\";",
    ] {
        assert_eq!(
            early_error(text).unwrap(),
            "module export name is not well-formed Unicode",
            "{text:?}"
        );
    }
    // A surrogate pair is well-formed.
    let m = parsed("var a;\nexport { a as \"\\uD83D\\uDE00\" };").unwrap();
    assert_eq!(m.local_export_entries, vec![local("\u{1F600}", "a")]);
}

#[test]
fn duplicate_export_names_are_a_syntax_error() {
    for (text, name) in [
        ("var a, b;\nexport { a, b as a };", "a"),
        ("export default 1;\nexport default 2;", "default"),
        (
            "export default function () {}\nexport default class {}",
            "default",
        ),
        ("var a;\nexport { a as \"x\" };\nexport { a as x };", "x"),
        (
            "export { x } from \"a\";\nexport { y as x } from \"b\";",
            "x",
        ),
        ("export var v;\nexport { v };", "v"),
        ("export function f() {}\nexport { f };", "f"),
    ] {
        assert_eq!(
            early_error(text).unwrap(),
            format!("duplicate export name {name}"),
            "{text:?}"
        );
    }
    // `export *` exports no name of its own.
    parsed("export * from \"m\";\nexport * from \"m\";").unwrap();
}

#[test]
fn an_exported_name_that_is_not_declared_is_a_syntax_error() {
    for (text, name) in [
        ("export { a };", "a"),
        ("export { a as b };", "a"),
        ("function f() { var a; }\nexport { a };", "a"),
        ("{ let a; }\nexport { a };", "a"),
        ("{ function a() {} }\nexport { a };", "a"),
    ] {
        assert_eq!(
            early_error(text).unwrap(),
            format!("exported binding {name} is not declared in the module"),
            "{text:?}"
        );
    }
    // ExportedBindings are looked up in the VarDeclaredNames and LexicallyDeclaredNames of the
    // whole module, before or after the export.
    for text in [
        "export { a };\nvar a;",
        "{ var a; }\nexport { a };",
        "for (var a of []) {}\nexport { a };",
        "import { a } from \"m\";\nexport { a };",
        "export { f, C, l };\nfunction f() {}\nclass C {}\nlet l;",
    ] {
        parsed(text).unwrap();
    }
    // ReferencedBindings of NamedExports without a FromClause
    // (`#sec-exports-static-semantics-early-errors`): no string, no reserved word.
    assert_eq!(
        early_error("var a;\nexport { \"a\" };").unwrap(),
        "a string literal may not name a local binding in an export"
    );
    for word in ["if", "default", "await", "yield", "let", "static", "enum"] {
        assert_eq!(
            early_error(&format!("export {{ {word} }};")).unwrap(),
            format!("exported binding {word} is a reserved word"),
            "{word}"
        );
    }
}

#[test]
fn import_bindings_clash_with_lexical_and_var_declarations() {
    for (text, message) in [
        (
            "import a from \"m\";\nlet a;",
            "duplicate lexical declaration of a",
        ),
        (
            "import a from \"m\";\nvar a;",
            "lexical declaration of a conflicts with a var or function declaration",
        ),
        (
            "import a from \"m\";\n{ var a; }",
            "lexical declaration of a conflicts with a var or function declaration",
        ),
        (
            "import a from \"m\";\nfunction a() {}",
            "duplicate lexical declaration of a",
        ),
        (
            "import a from \"m\";\nclass a {}",
            "duplicate lexical declaration of a",
        ),
        (
            "import { a, b as a } from \"m\";",
            "duplicate lexical declaration of a",
        ),
        (
            "import a, { a } from \"m\";",
            "duplicate lexical declaration of a",
        ),
        (
            "import a from \"m\";\nimport { b as a } from \"n\";",
            "duplicate lexical declaration of a",
        ),
        // At the top level of a module a function declaration is lexical (`#sec-modules`,
        // LexicallyDeclaredNames of ModuleItem, Note 3).
        (
            "function f() {}\nvar f;",
            "lexical declaration of f conflicts with a var or function declaration",
        ),
        (
            "function f() {}\nfunction f() {}",
            "duplicate lexical declaration of f",
        ),
        (
            "export function f() {}\nvar f;",
            "lexical declaration of f conflicts with a var or function declaration",
        ),
        (
            "import eval from \"m\";",
            "eval may not be bound in strict mode code",
        ),
        (
            "import { a as arguments } from \"m\";",
            "arguments may not be bound in strict mode code",
        ),
    ] {
        assert_eq!(early_error(text).unwrap(), message, "{text:?}");
    }
    // A Script declares a function twice, or a function and a var of its name.
    for text in [
        "function f() {}\nvar f;",
        "function f() {}\nfunction f() {}",
    ] {
        assert!(
            parse_script(&units(text), ParseOptions { max_nesting: LIMIT }).is_ok(),
            "{text:?}"
        );
    }
    // A function's own var is no clash, nor is a name of a block of its own.
    parsed("import a from \"m\";\nfunction g() { var a; }\n{ let a; }").unwrap();
}

#[test]
fn await_is_no_identifier_in_a_module() {
    for text in [
        "var await;",
        "let await = 1;",
        "function await() {}",
        "function f(await) {}",
        "function f() { await; }",
        "function f() { var await; }",
        "function f() { aw\\u0061it; }",
        "await: ;",
        "class await {}",
        "import await from \"m\";",
        "import { x as await } from \"m\";",
        "x = () => await;",
    ] {
        assert_eq!(
            early_error(text).unwrap(),
            "await may not be an identifier in a module",
            "{text:?}"
        );
    }
    // An IdentifierName is not an identifier: property names and import names stand.
    parsed("var o = { await: 1 };\no.await;\nimport { await as x } from \"m\";").unwrap();
    // In a Script `await` outside an `async` function is an identifier.
    assert!(parse_script(&units("var await;"), ParseOptions { max_nesting: LIMIT }).is_ok());
}

#[test]
fn html_like_comment_is_no_comment_in_a_module() {
    // `#sec-html-like-comments`: the extension holds for a Script only; in a module `<!--` is
    // the punctuators `<`, `!`, `--`.
    let m = parsed("a <!-- b").unwrap();
    let [statement] = m.body.as_slice() else {
        panic!("{:?}", m.body);
    };
    let expr = |id| m.ast.expr(id).map(|n| &n.expr);
    let Some(Stmt::Expression(e)) = m.ast.stmt(*statement).map(|n| &n.stmt) else {
        panic!("not an expression statement");
    };
    let Some(Expr::Binary {
        op: BinaryOp::Lt,
        left,
        right,
    }) = expr(*e)
    else {
        panic!("{:?}", expr(*e));
    };
    assert_eq!(expr(*left), Some(&Expr::Identifier("a".to_string())));
    let Some(Expr::Unary {
        op: UnaryOp::Not,
        operand,
    }) = expr(*right)
    else {
        panic!("{:?}", expr(*right));
    };
    let Some(Expr::Update {
        op: UpdateOp::Decrement,
        prefix: true,
        operand,
    }) = expr(*operand)
    else {
        panic!("{:?}", expr(*operand));
    };
    assert_eq!(expr(*operand), Some(&Expr::Identifier("b".to_string())));
    // `-->` at the start of a line is `--` and `>`, which no expression takes there.
    let close = "x = 1;\n--> 0";
    early_error(close).unwrap();
    // In a Script both are still the refusal of slice 18.
    for text in ["a <!-- b", close] {
        let errors = parse_script(&units(text), ParseOptions { max_nesting: LIMIT })
            .err()
            .unwrap_or_else(|| panic!("{text:?} parsed as a script"));
        assert_eq!(
            message_kind(&errors[0].message),
            MessageKind::Refusal { slice: 18 },
            "{text:?}"
        );
    }
}

#[test]
fn a_module_is_strict() {
    for (text, message) in [
        ("with (a) {}", "with statement in strict mode code"),
        ("x = 010;", "legacy octal literal in strict mode code"),
        ("eval = 1;", "eval may not be assigned in strict mode code"),
        (
            "function f(a, a) {}",
            "duplicate parameter name a in strict mode code",
        ),
        ("var let = 1;", "let is a reserved word in strict mode code"),
        ("return;", "return outside of a function"),
    ] {
        assert_eq!(early_error(text).unwrap(), message, "{text:?}");
    }
    // The same sources are scripts without a Use Strict Directive, but `return`.
    for text in [
        "with (a) {}",
        "x = 010;",
        "eval = 1;",
        "function f(a, a) {}",
    ] {
        assert!(
            parse_script(&units(text), ParseOptions { max_nesting: LIMIT }).is_ok(),
            "{text:?}"
        );
    }
}

#[test]
fn export_and_import_in_a_script_are_syntax_errors() {
    let script = |text: &str| parse_script(&units(text), ParseOptions { max_nesting: LIMIT });
    for (text, message) in [
        (
            "export var a = 1;",
            "export declaration outside the top level of a module",
        ),
        (
            "export default 1;",
            "export declaration outside the top level of a module",
        ),
        (
            "import a from \"a\";",
            "import declaration outside the top level of a module",
        ),
        (
            "import \"a\";",
            "import declaration outside the top level of a module",
        ),
        (
            "import { a } from \"a\";",
            "import declaration outside the top level of a module",
        ),
    ] {
        let errors = script(text)
            .err()
            .unwrap_or_else(|| panic!("{text:?} parsed as a script"));
        assert_eq!(errors.len(), 1, "{text:?}: {errors:?}");
        assert_eq!(errors[0].message, message, "{text:?}");
        assert_eq!(message_kind(message), MessageKind::Grammar);
    }
    // Inside a module they stand only at its top level.
    for (text, message) in [
        (
            "{ export var a = 1; }",
            "export declaration outside the top level of a module",
        ),
        (
            "function f() { import a from \"a\"; }",
            "import declaration outside the top level of a module",
        ),
    ] {
        assert_eq!(early_error(text).unwrap(), message, "{text:?}");
    }
    // `import.meta` and `import()` stay refused (`story:import-call-and-import-meta-syntax`).
    for (text, construct) in [
        ("x = import.meta;", "import.meta"),
        ("import(\"a\");", "dynamic import"),
    ] {
        let expected = vec![format!("{construct} is not supported before slice 11")];
        for answer in [script(text).err(), module(text).err()] {
            let errors = answer.unwrap_or_else(|| panic!("{text:?} parsed"));
            let messages: Vec<String> = errors.into_iter().map(|e| e.message).collect();
            assert_eq!(messages, expected, "{text:?}");
        }
    }
}

#[test]
fn parse_module_reaches_parser_nesting() {
    // HOST-138's shape (`docs/design/host-interface.md`): `export default 0` with the `0`
    // inside 2,000 nested parentheses at `parser_nesting` 1,000.
    let text = format!(
        "export default {}0{};",
        "(".repeat(2_000),
        ")".repeat(2_000)
    );
    let errors = module(&text)
        .err()
        .unwrap_or_else(|| panic!("the nesting parsed"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("parser_nesting"), "{errors:?}");
    assert_eq!(
        message_kind(&errors[0].message),
        MessageKind::Nesting { limit: LIMIT }
    );
}

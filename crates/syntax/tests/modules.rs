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
    // `import.meta` in a Script is a SyntaxError (`story:import-call-and-import-meta-syntax`);
    // the holds of `import.meta` and `import()` are shown by the held sources.
    let errors = script("x = import.meta;")
        .err()
        .unwrap_or_else(|| panic!("import.meta parsed as a script"));
    let messages: Vec<String> = errors.into_iter().map(|e| e.message).collect();
    assert_eq!(messages, vec!["import.meta outside a module".to_string()]);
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

/// The messages of the errors of the module `text`, or a note that it parsed.
fn messages_of(text: &str) -> Result<Vec<String>, String> {
    match module(text) {
        Ok(_) => Err(format!("{text:?} parsed as a module")),
        Err(errors) => Ok(errors.into_iter().map(|e| e.message).collect()),
    }
}

/// The module `text` as UTF-16 with the code unit `unit` put where `?` stands.
fn units_with(text: &str, unit: u16) -> Vec<u16> {
    text.encode_utf16()
        .map(|u| if u == u16::from(b'?') { unit } else { u })
        .collect()
}

#[test]
fn import_forms_yield_the_entries_of_the_draft() {
    let m = parsed(concat!(
        "import a, { b as c, default as d, \"s\" as e } from \"m\";\n",
        "import {} from \"n\";\n",
        "import \"m\";\n",
        "import \"o\" with {};\n",
        "export {} from \"p\";\n",
        "export {};\n",
        "import \"n\" with { type: \"json\" };\n",
        "import \"o\";\n",
    ))
    .unwrap();
    assert_eq!(
        m.requests,
        vec![
            request("m", &[]),
            request("n", &[]),
            request("o", &[]),
            request("p", &[]),
            request("n", &[("type", "json")]),
        ]
    );
    assert_eq!(
        m.import_entries,
        vec![
            import(0, Some("default"), "a"),
            import(0, Some("b"), "c"),
            import(0, Some("default"), "d"),
            import(0, Some("s"), "e"),
        ]
    );
    assert!(m.local_export_entries.is_empty());
    assert!(m.indirect_export_entries.is_empty());
    assert!(m.star_export_entries.is_empty());
}

#[test]
fn export_forms_yield_the_entries_of_the_draft() {
    let m = parsed(concat!(
        "var a;\n",
        "export { a as default, a as \"s\" };\n",
        "export { \"s\" as t, default as u } from \"m\";\n",
        "export { x } from \"n\";\n",
        "export * from \"m\";\n",
    ))
    .unwrap();
    assert_eq!(m.requests, vec![request("m", &[]), request("n", &[])]);
    assert_eq!(
        m.local_export_entries,
        vec![local("default", "a"), local("s", "a")]
    );
    assert_eq!(
        m.indirect_export_entries,
        vec![
            indirect("t", 0, "s"),
            indirect("u", 0, "default"),
            indirect("x", 1, "x")
        ]
    );
    assert_eq!(
        m.star_export_entries,
        vec![ExportEntry {
            export_name: None,
            module_request: Some(0),
            import_name: Some(ExportImportName::AllButDefault),
            local_name: None,
        }]
    );
    for text in [
        "export { default } from \"m\";",
        "export { default as default } from \"m\";",
    ] {
        let m = parsed(text).unwrap();
        assert_eq!(
            m.indirect_export_entries,
            vec![indirect("default", 0, "default")],
            "{text:?}"
        );
    }
}

#[test]
fn export_default_of_each_kind_binds_default() {
    for (text, local_name) in [
        ("export default async function* ag() {}", "ag"),
        ("export default async function* () {}", "*default*"),
        ("export default () => 1;", "*default*"),
        ("export default async () => 1;", "*default*"),
        ("export default (class {});", "*default*"),
        ("export default class { m(x) { return x; } }", "*default*"),
        ("export default function () { var y; }", "*default*"),
    ] {
        let m = parsed(text).unwrap();
        assert_eq!(
            m.local_export_entries,
            vec![local("default", local_name)],
            "{text:?}"
        );
    }
    // The tree of a nameless default declaration carries no name; that of a parenthesized
    // nameless function expression is an expression statement of a nameless function, which
    // the item marks as `export default` for NamedEvaluation.
    for text in [
        "export default function () {}",
        "export default async function* () {}",
    ] {
        let m = parsed(text).unwrap();
        let [
            swell_syntax::ast::ModuleItem::Export(
                swell_syntax::ast::ExportDeclaration::DefaultDeclaration { statement, .. },
            ),
        ] = m.items.as_slice()
        else {
            panic!("{text:?}: {:?}", m.items);
        };
        let Some(Stmt::FunctionDeclaration(f)) = m.ast.stmt(*statement).map(|n| &n.stmt) else {
            panic!("{text:?}: not a function declaration");
        };
        assert_eq!(
            m.ast.function(*f).map(|f| f.name.is_none()),
            Some(true),
            "{text:?}"
        );
    }
    let m = parsed("export default (function () {});").unwrap();
    let [
        swell_syntax::ast::ModuleItem::Export(
            swell_syntax::ast::ExportDeclaration::DefaultExpression { statement, .. },
        ),
    ] = m.items.as_slice()
    else {
        panic!("{:?}", m.items);
    };
    let Some(Stmt::Expression(e)) = m.ast.stmt(*statement).map(|n| &n.stmt) else {
        panic!("not an expression statement");
    };
    let Some(Expr::Function(f)) = m.ast.expr(*e).map(|n| &n.expr) else {
        panic!("not a function expression");
    };
    assert_eq!(m.ast.function(*f).map(|f| f.name.is_none()), Some(true));
}

#[test]
fn exported_patterns_export_every_bound_name() {
    let m = parsed(concat!(
        "var o = {}, p = [], q = { j: {} };\n",
        "export let { a, b: [c, ...d], ...e } = o;\n",
        "export const [f = 1, { g } = {}, , ...h] = p;\n",
        "export var { i = 2, j: { k } } = q;\n",
    ))
    .unwrap();
    assert_eq!(
        m.local_export_entries,
        ["a", "c", "d", "e", "f", "g", "h", "i", "k"]
            .iter()
            .map(|n| local(n, n))
            .collect::<Vec<_>>()
    );
}

#[test]
fn requests_are_kept_once_in_order_of_first_appearance() {
    let m = parsed(concat!(
        "import \"b\";\n",
        "import \"a\" with { x: \"1\", y: \"2\" };\n",
        "import \"b\" with { t: \"u\" };\n",
        "import \"a\" with { y: \"2\", x: \"1\" };\n",
        "export * from \"b\";\n",
        "import \"a\" with { x: \"1\" };\n",
        "export { z } from \"a\" with { y: \"2\", x: \"1\" };\n",
    ))
    .unwrap();
    assert_eq!(
        m.requests,
        vec![
            request("b", &[]),
            request("a", &[("x", "1"), ("y", "2")]),
            request("b", &[("t", "u")]),
            request("a", &[("x", "1")]),
        ]
    );
    assert_eq!(m.star_export_entries.len(), 1);
    assert_eq!(m.star_export_entries[0].module_request, Some(0));
    assert_eq!(m.indirect_export_entries, vec![indirect("z", 1, "z")]);
}

#[test]
fn duplicate_export_names_over_every_pair_of_forms() {
    for (text, name) in [
        ("var a;\nexport { a as \"a\" };\nexport { a };", "a"),
        (
            "export default 1;\nvar a;\nexport { a as default };",
            "default",
        ),
        (
            "var a;\nexport { a as \"default\" };\nexport default class {}",
            "default",
        ),
        ("export * as a from \"m\";\nvar a;\nexport { a };", "a"),
        (
            "export * as default from \"m\";\nexport default 1;",
            "default",
        ),
        ("export { a } from \"m\";\nexport let a = 1;", "a"),
        (
            "export { x as \"y\" } from \"m\";\nexport * as y from \"n\";",
            "y",
        ),
    ] {
        let messages = messages_of(text).unwrap();
        assert_eq!(
            messages.first(),
            Some(&format!("duplicate export name {name}")),
            "{text:?}: {messages:?}"
        );
    }
    parsed("var a;\nexport { a as b };\nexport { a as c };\nexport { a as \"d\" } ;").unwrap();
}

#[test]
fn exported_bindings_are_declared_at_the_module_level() {
    for text in [
        "class C { static { var a; } }\nexport { a };",
        "(() => { var a; });\nexport { a };",
        "try {} catch (a) {}\nexport { a };",
        "(class a {});\nexport { a };",
        "(function a() {});\nexport { a };",
        "a: ;\nexport { a };",
        "switch (0) { case 0: let a; }\nexport { a };",
        "for (let a of []) {}\nexport { a };",
        "export { eval };",
        "export { arguments };",
    ] {
        let messages = messages_of(text).unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.ends_with("is not declared in the module")),
            "{text:?}: {messages:?}"
        );
    }
    for text in [
        "var { a, b: [c] } = { b: [] };\nexport { a, c };",
        "if (1) var a;\nexport { a };",
        "try {} catch { var a; }\nexport { a };",
        "switch (0) { case 0: var a; }\nexport { a };",
        "for (var a in {}) {}\nexport { a };",
        "export default class a {}\nexport { a as b };",
        "export default function f() {}\nexport { f as g };",
        "label: var a;\nexport { a };",
        "while (0) { var a; }\nexport { a };",
    ] {
        parsed(text).unwrap();
    }
}

#[test]
fn await_is_no_identifier_anywhere_in_a_module() {
    for text in [
        "aw\\u0061it: ;",
        "var aw\\u0061it;",
        "aw\\u0061it 0;",
        "({ await });",
        "({ await } = {});",
        "(await) => 1;",
        "async (await) => 1;",
        "(a = await 0) => a;",
        "async (a = await 0) => a;",
        "({ a = await 0 }) => a;",
        "class C { static { await; } }",
        "class C { x = await 0; }",
        "function* g() { await: ; }",
    ] {
        assert!(
            early_error(text).is_ok(),
            "{text:?}: {:?}",
            early_error(text)
        );
    }
}

#[test]
fn reserved_words_as_import_bindings_and_export_names() {
    for text in [
        "import yield from \"m\";",
        "import let from \"m\";",
        "import static from \"m\";",
        "import implements from \"m\";",
        "import interface from \"m\";",
        "import package from \"m\";",
        "import private from \"m\";",
        "import protected from \"m\";",
        "import public from \"m\";",
        "import { x as yield } from \"m\";",
        "import { yield } from \"m\";",
        "import { if } from \"m\";",
        "import { x as enum } from \"m\";",
        "import { x as \\u0069f } from \"m\";",
        "import \\u0069f from \"m\";",
        "export { implements };",
        "export { interface };",
        "export { package };",
        "export { null };",
        "export { true };",
        "export { this };",
        "export { \\u0069f };",
    ] {
        assert!(
            early_error(text).is_ok(),
            "{text:?}: {:?}",
            early_error(text)
        );
    }
    let m = parsed(concat!(
        "import { yield as y, let as l, static as s, if as i, \"x\" as z } from \"m\";\n",
        "var v;\n",
        "export { v as yield, v as let, v as static, v as if, v as implements };\n",
        "export { if as if2, null } from \"n\";\n",
    ))
    .unwrap();
    assert_eq!(m.import_entries.len(), 5);
    assert_eq!(m.local_export_entries.len(), 5);
    assert_eq!(
        m.indirect_export_entries,
        vec![indirect("if2", 1, "if"), indirect("null", 1, "null")]
    );
}

#[test]
fn lone_surrogates_in_string_names_are_early_errors() {
    for text in [
        "export { x as \"?\" } from \"m\";",
        "import { \"?\" as b } from \"m\";",
        "var a;\nexport { a as \"a?\" };",
    ] {
        for unit in [0xD800u16, 0xDFFF] {
            let source = units_with(text, unit);
            let errors = parse_module(&source, ParseOptions { max_nesting: LIMIT })
                .err()
                .unwrap_or_else(|| panic!("{text:?} with {unit:#x} parsed"));
            assert_eq!(
                errors[0].message, "module export name is not well-formed Unicode",
                "{text:?} {unit:#x}"
            );
        }
    }
    // An early error is answered before a held construct.
    assert_eq!(
        messages_of("export * as \"\\uD800\" from \"m\";").unwrap(),
        vec!["module export name is not well-formed Unicode".to_string()]
    );
}

#[test]
fn module_top_level_rules() {
    for text in [
        "new.target;",
        "super.x;",
        "super();",
        "break;",
        "L: ;\nbreak L;",
        "L: for (;;) {}\ncontinue L;",
        "L: L: ;",
        "export default 1;\ncontinue;",
        "delete x;",
        "({ __proto__: 1, __proto__: 2 });",
        "\"\\07\"; \"use strict\";",
        "\"use strict\"; \"\\07\";",
        "x = 1;\n/*\n*/--> 0",
        "<!-- x",
        "this.#x;",
        "#x in {};",
        "class C { #x; }\nthis.#x;",
    ] {
        assert!(
            early_error(text).is_ok(),
            "{text:?}: {:?}",
            early_error(text)
        );
    }
    for text in [
        "L: { break L; }",
        "L: for (;;) { continue L; }",
        "L: ;\nL: ;",
        "#!/usr/bin/env swell\nexport default 1;",
        "var x, y;\nx\n<!-- y",
    ] {
        parsed(text).unwrap();
    }
}

#[test]
fn with_clause_forms() {
    for (text, key) in [
        ("import \"m\" with { \\u0061: \"1\", a: \"2\" };", "a"),
        ("import \"m\" with { \"\\u0061\": \"1\", a: \"2\" };", "a"),
    ] {
        assert_eq!(
            early_error(text).unwrap(),
            format!("duplicate import attribute key {key}"),
            "{text:?}"
        );
    }
    for text in [
        "import \"m\" with { type: json };",
        "import \"m\" with { type: 1 };",
        "import \"m\" with { type: `json` };",
        "import \"m\" with { , };",
        "import \"m\" with { type: \"json\",, };",
        "import a from \"m\" assert { type: \"json\" };",
        "import \"m\" w\\u0069th { type: \"json\" };",
        "import \"\\07\";",
        "import a from \"\\8\";",
        "import \"m\" with { type: \"\\07\" };",
        "import \"m\" with { \"\\9\": \"x\" };",
        "export * from \"\\01\";",
        "export { a } from \"\\01\";",
        "import \"m\" with { type: \"a\" + \"b\" };",
    ] {
        assert!(
            early_error(text).is_ok(),
            "{text:?}: {:?}",
            early_error(text)
        );
    }
    let m = parsed("import a from \"m\"\nwith { type: \"json\" };").unwrap();
    assert_eq!(m.requests, vec![request("m", &[("type", "json")])]);
    let m = parsed("import \"m\" with { if: \"x\", default: \"y\" };").unwrap();
    assert_eq!(
        m.requests,
        vec![request("m", &[("default", "y"), ("if", "x")])]
    );
}

#[test]
fn import_and_export_where_no_module_item_stands() {
    let options = ParseOptions { max_nesting: LIMIT };
    let script = |text: &str| parse_script(&units(text), options);
    for (text, message, line, column) in [
        (
            "function f() {\n  import a from \"a\";\n}",
            "import declaration outside the top level of a module",
            2,
            3,
        ),
        (
            "{ export var a; }",
            "export declaration outside the top level of a module",
            1,
            3,
        ),
        (
            "export default function () {}",
            "export declaration outside the top level of a module",
            1,
            1,
        ),
    ] {
        let errors = script(text)
            .err()
            .unwrap_or_else(|| panic!("{text:?} parsed"));
        assert_eq!(errors.len(), 1, "{text:?}: {errors:?}");
        assert_eq!(
            (errors[0].message.as_str(), errors[0].line, errors[0].column),
            (message, line, column),
            "{text:?}"
        );
    }
    for (text, message) in [
        (
            "import a from \"a\";",
            "import declaration outside the top level of a module",
        ),
        (
            "export default 1;",
            "export declaration outside the top level of a module",
        ),
    ] {
        for strict in [false, true] {
            let errors = swell_syntax::parse_eval(&units(text), strict, options)
                .err()
                .unwrap_or_else(|| panic!("eval {text:?} parsed"));
            assert_eq!(errors[0].message, message, "eval {text:?}");
        }
    }
    // A nameless function or class stands only after `export default`; the flag that admits
    // it is taken by that declaration and by no later one.
    for text in ["function () {}", "class {}"] {
        assert!(script(text).is_err(), "script {text:?}");
        assert!(early_error(text).is_ok(), "module {text:?}");
    }
    for text in [
        "export default function () {}\nfunction () {}",
        "export default class {}\nclass {}",
        "export default function () {}\n(function f(x = class {}) {});\nclass {}",
        "{ export default function () {} }",
        "if (1) export default class {}",
    ] {
        assert!(
            early_error(text).is_ok(),
            "module {text:?}: {:?}",
            early_error(text)
        );
    }
}

#[test]
fn holds_answer_after_every_error_and_in_source_order() {
    // The one hold left in a module (`story:dynamic-import` lifts it).
    let held = "dynamic import is not supported before slice 11".to_string();
    for text in [
        "import * as ns from \"m\";\nx = ;",
        "import * as ns from \"m\";\nlet a; let a;",
        "let a; let a;\nawait 0;",
        "await 0;\nlet a; let a;",
        "(a = await 0) => a;",
    ] {
        assert!(
            early_error(text).is_ok(),
            "{text:?}: {:?}",
            early_error(text)
        );
    }
    for (text, expected) in [
        (
            "await 0;\nimport * as ns from \"m\";\nimport(\"a\");",
            &held,
        ),
        (
            "import(\"a\");\nimport * as ns from \"m\";\nexport default await 0;",
            &held,
        ),
        ("export * as ns from \"m\";\nawait import(\"a\");", &held),
        ("import a, * as b from \"m\";\n{ import(\"a\"); }", &held),
    ] {
        assert_eq!(
            messages_of(text).unwrap(),
            vec![expected.clone()],
            "{text:?}"
        );
    }
    // Top-level `await` is no longer held (`story:top-level-await`): [[HasTLA]] is set.
    for text in [
        "{ await 0; }",
        "if (x) await 0;",
        "class C { [await 0]() {} }",
        "class C extends (await 0) {}",
        "({ [await 0]: 1 });",
        "`${await 0}`;",
        "export default await 0;",
        "for await (x of y);",
        "export const a = await 0;",
    ] {
        let m = parsed(text).unwrap();
        assert!(m.top_level_await, "{text:?}");
    }
    for text in [
        "async () => await 0;",
        "async function f() { for await (x of y); }",
        "(async function () { await 0; });",
        "class C { async m() { await 0; } }",
        "({ async m() { await 0; } });",
        "async (x = 1) => { await x; };",
        "export * as ns from \"m\";",
        "import a, * as b from \"m\";",
    ] {
        let m = parsed(text).unwrap();
        assert!(!m.top_level_await, "{text:?}");
    }
    assert!(early_error("function f() { for await (x of y); }").is_ok());
}

#[test]
fn nesting_limit_inside_import_and_export_forms() {
    for text in [
        format!(
            "export const a = {}0{};",
            "[".repeat(2_000),
            "]".repeat(2_000)
        ),
        format!(
            "export function f() {{ {}{} }}",
            "{".repeat(2_000),
            "}".repeat(2_000)
        ),
        format!(
            "export default class {{ m() {{ return {}0{}; }} }}",
            "(".repeat(2_000),
            ")".repeat(2_000)
        ),
    ] {
        let errors = module(&text)
            .err()
            .unwrap_or_else(|| panic!("the nesting parsed"));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            message_kind(&errors[0].message),
            MessageKind::Nesting { limit: LIMIT }
        );
    }
    // 10,000 module items are one level each.
    let text: String = (0..10_000).map(|i| format!("export var v{i};\n")).collect();
    let m = parsed(&text).unwrap();
    assert_eq!(m.local_export_entries.len(), 10_000);
}

/// A ledger that holds what it is charged, refusing a charge past `limit`.
struct HoldingLedger {
    held: usize,
    limit: usize,
}

impl swell_syntax::Ledger for HoldingLedger {
    fn charge(&mut self, bytes: usize) -> Result<(), swell_syntax::Stop> {
        if self.held.saturating_add(bytes) > self.limit {
            return Err(swell_syntax::Stop::OverBudget);
        }
        self.held += bytes;
        Ok(())
    }

    fn credit(&mut self, bytes: usize) {
        self.held = self.held.saturating_sub(bytes);
    }

    fn poll(&mut self) -> Result<(), swell_syntax::Stop> {
        Ok(())
    }
}

const CHARGED_SOURCES: [&str; 6] = [
    concat!(
        "import a, { b as c, default as d, \"s\" as e } from \"m\" with { type: \"json\" };\n",
        "import \"m\" with { type: \"json\" };\n",
        "import \"n\";\n",
        "export { a as \"x y\", c };\n",
        "export { \"s t\" as u, if as v } from \"n\" with { if: \"1\", default: \"2\" };\n",
        "export * from \"m\";\n",
        "export default class { m() {} }\n",
        "export let { f, g: [h] } = {};\n",
    ),
    "export default function () {}\nexport var q;\n",
    "export default (function () {});\nimport \"a\";\nimport \"a\";\nimport \"b\";\nimport \"a\";",
    "var v;\nexport { v as \"\\uD83D\\uDE00\" };\nexport { w as \"\\u00e9\" } from \"m\";",
    "import { x } from \"m\";\nexport { x as y, x as z };",
    "export var a;\nexport var a2;\nexport { a as b, a2 as c };",
];

/// What a parse of a module charges is what the module holds (`Module::charged` equals
/// `Module::capacity_bytes` and the ledger), and a parse that fails holds nothing.
#[test]
fn module_charges_balance() {
    let options = ParseOptions { max_nesting: LIMIT };
    // A namespace import and a top-level `await` parse since their stories of slice 11 and are
    // charged as the others.
    for text in CHARGED_SOURCES
        .into_iter()
        .chain(["import * as ns from \"m\";", "await 0;"])
    {
        let source = units(text);
        let mut ledger = HoldingLedger {
            held: 0,
            limit: usize::MAX,
        };
        let m = swell_syntax::parse_module_with(&source, options, &mut ledger)
            .unwrap_or_else(|e| panic!("{text:?}: {e:?}"));
        assert_eq!(m.charged, m.capacity_bytes(), "{text:?}");
        assert_eq!(ledger.held, m.charged, "{text:?}");
    }
    for text in [
        "import a from \"m\";\nlet a;",
        "export { a };",
        "import(\"a\");",
        "import \"m\" with { a: \"1\", a: \"2\" };",
        "var a;\nexport { a, a };",
    ] {
        let source = units(text);
        let mut ledger = HoldingLedger {
            held: 0,
            limit: usize::MAX,
        };
        assert!(swell_syntax::parse_module_with(&source, options, &mut ledger).is_err());
        assert_eq!(ledger.held, 0, "{text:?}");
    }
}

/// At every budget a parse of a module either answers the module, charged as above, or the
/// stop, holding nothing; it never panics.
#[test]
fn module_parse_stops_cleanly_at_every_budget() {
    let options = ParseOptions { max_nesting: LIMIT };
    for text in CHARGED_SOURCES {
        let source = units(text);
        let mut full = HoldingLedger {
            held: 0,
            limit: usize::MAX,
        };
        let needed = swell_syntax::parse_module_with(&source, options, &mut full)
            .map(|m| m.charged)
            .unwrap_or_else(|e| panic!("{text:?}: {e:?}"));
        let mut stops = 0;
        let step = (needed / 1_000).max(1);
        for limit in (0..needed.saturating_add(step)).step_by(step) {
            let mut ledger = HoldingLedger { held: 0, limit };
            match swell_syntax::parse_module_with(&source, options, &mut ledger) {
                Ok(m) => {
                    assert_eq!(m.charged, m.capacity_bytes(), "{text:?} at {limit}");
                    assert_eq!(ledger.held, m.charged, "{text:?} at {limit}");
                }
                Err(swell_syntax::Failure::Stopped(_)) => {
                    stops += 1;
                    assert_eq!(ledger.held, 0, "{text:?} at {limit}");
                }
                Err(other) => panic!("{text:?} at {limit}: {other:?}"),
            }
        }
        assert!(stops > 0, "{text:?}");
    }
}

/// Names written with escapes and outside ASCII are compared by their StringValue: in the
/// duplicate check of exported names, in the check that an exported binding is declared, and
/// in the entries.
#[test]
fn escaped_and_non_ascii_names_compare_by_string_value() {
    for (text, name) in [
        (
            "var a, c;\nexport { a as b };\nexport { c as \\u0062 };",
            "b",
        ),
        (
            "var a, c;\nexport { a as \"b\" };\nexport { c as \\u{62} };",
            "b",
        ),
        (
            "var a;\nexport { a as \\u0064efault };\nexport default 1;",
            "default",
        ),
        (
            "var \u{e9};\nexport { \u{e9} };\nexport { \u{e9} as \"\\u00e9\" };",
            "\u{e9}",
        ),
        (
            "var \\u00e9;\nexport { \u{e9} as x };\nexport { \u{e9} as \"x\" };",
            "x",
        ),
        (
            "var \u{102A7};\nexport { \u{102A7} };\nexport { \u{102A7} as \"\\uD800\\uDEA7\" };",
            "\u{102A7}",
        ),
        (
            "export { x as \u{e9} } from \"m\";\nexport * from \"n\";\nexport { y as \"\\xe9\" } from \"o\";",
            "\u{e9}",
        ),
    ] {
        let messages = messages_of(text).unwrap();
        assert_eq!(
            messages.first(),
            Some(&format!("duplicate export name {name}")),
            "{text:?}: {messages:?}"
        );
    }
    // A decomposed string is another name.
    parsed("var \u{e9}, e;\nexport { \u{e9} };\nexport { e as \"e\\u0301\" };").unwrap();
    // Declared after the escapes are read.
    for text in [
        "var a;\nexport { \\u0061 };",
        "var \\u0061;\nexport { a };",
        "var \u{e9};\nexport { \\u00e9 };",
        "let \\u{102A7};\nexport { \u{102A7} };",
        "import { \\u0061 } from \"m\";\nexport { a as b };",
    ] {
        parsed(text).unwrap();
    }
    for text in ["var \u{e9};\nexport { e };", "var e;\nexport { \u{e9} };"] {
        let messages = messages_of(text).unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.ends_with("is not declared in the module")),
            "{text:?}: {messages:?}"
        );
    }
    // The entries carry the StringValue.
    let m = parsed(concat!(
        "import { \"\\u00e9\" as \\u0061, \\u0062 as c, \u{e9}2 } from \"m\";\n",
        "var \u{e9}3;\n",
        "export { \u{e9}3 as \"\\u{102A7}\", a as \\u0064 };\n",
    ))
    .unwrap();
    assert_eq!(
        m.import_entries,
        vec![
            import(0, Some("\u{e9}"), "a"),
            import(0, Some("b"), "c"),
            import(0, Some("\u{e9}2"), "\u{e9}2"),
        ]
    );
    assert_eq!(m.local_export_entries, vec![local("\u{102A7}", "\u{e9}3")]);
    assert_eq!(m.indirect_export_entries, vec![indirect("d", 0, "\u{e9}")]);
    // Identical attribute keys after escapes.
    assert_eq!(
        early_error("import \"m\" with { \u{e9}: \"1\", \"\\u00e9\": \"2\" };").unwrap(),
        "duplicate import attribute key \u{e9}"
    );
}

/// An identifier that is a reserved word only once its escape is read: refused where a
/// binding or a referenced binding stands, admitted where an IdentifierName stands.
#[test]
fn escaped_reserved_words_in_each_specifier_position() {
    for text in [
        "import \\u0069f from \"m\";",
        "import { \\u0069f } from \"m\";",
        "import { x as \\u0069f } from \"m\";",
        "import { x as n\\u0065w } from \"m\";",
        "import \\u0061wait from \"m\";",
        "import { x as yi\\u0065ld } from \"m\";",
        "import { l\\u0065t } from \"m\";",
        "import { x as st\\u0061tic } from \"m\";",
        "import { x as \\u0065num } from \"m\";",
        "export { \\u0069f };",
        "export { \\u0069f as x };",
        "export { aw\\u0061it };",
        "export { n\\u0075ll as x };",
        "import * as \\u0069f from \"m\";",
    ] {
        assert!(
            early_error(text).is_ok(),
            "{text:?}: {:?}",
            early_error(text)
        );
    }
    let m = parsed(concat!(
        "import { \\u0069f as a, n\\u0065w as b, \\u0064efault as c } from \"m\";\n",
        "var v;\n",
        "export { v as \\u0069f, v as cl\\u0061ss };\n",
        "export { \\u0069f as d, aw\\u0061it } from \"n\";\n",
    ))
    .unwrap();
    assert_eq!(
        m.import_entries,
        vec![
            import(0, Some("if"), "a"),
            import(0, Some("new"), "b"),
            import(0, Some("default"), "c"),
        ]
    );
    assert_eq!(
        m.local_export_entries,
        vec![local("if", "v"), local("class", "v")]
    );
    assert_eq!(
        m.indirect_export_entries,
        vec![indirect("d", 1, "if"), indirect("await", 1, "await")]
    );
}

/// A ledger that holds what it is charged and answers `Interrupted` from its poll numbered
/// `interrupt_at`, or refuses a charge past `limit`.
struct PollLedger {
    held: usize,
    polls: usize,
    interrupt_at: Option<usize>,
    limit: usize,
}

impl PollLedger {
    fn new(interrupt_at: Option<usize>, limit: usize) -> PollLedger {
        PollLedger {
            held: 0,
            polls: 0,
            interrupt_at,
            limit,
        }
    }
}

impl swell_syntax::Ledger for PollLedger {
    fn charge(&mut self, bytes: usize) -> Result<(), swell_syntax::Stop> {
        if self.held.saturating_add(bytes) > self.limit {
            return Err(swell_syntax::Stop::OverBudget);
        }
        self.held += bytes;
        Ok(())
    }

    fn credit(&mut self, bytes: usize) {
        self.held = self.held.saturating_sub(bytes);
    }

    fn poll(&mut self) -> Result<(), swell_syntax::Stop> {
        self.polls += 1;
        if self.interrupt_at == Some(self.polls) {
            return Err(swell_syntax::Stop::Interrupted);
        }
        Ok(())
    }
}

/// Large modules of one form each, a module with early errors and one with held constructs.
fn stop_sources() -> Vec<(&'static str, String)> {
    let n = 500;
    let each = |f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    vec![
        (
            "imports",
            each(&|i| {
                format!(
                    "import a{i}, {{ b{i} as c{i}, \"s{i}\" as d{i} }} from \"m{}\" with {{ type: \"json\", k{i}: \"v\" }};\n",
                    i % 37
                )
            }),
        ),
        (
            "named exports",
            each(&|i| format!("var v{i};\nexport {{ v{i} as \"e{i}\", v{i} as w{i} }};\n")),
        ),
        (
            "re-exports",
            each(&|i| format!("export {{ x{i} as y{i} }} from \"m{}\";\n", i % 13)),
        ),
        (
            "star exports",
            each(&|i| format!("export * from \"m{i}\" with {{ k: \"{i}\" }};\n")),
        ),
        (
            "declarations",
            each(&|i| {
                format!(
                    "export let l{i} = {i};\nexport function f{i}() {{ return l{i}; }}\nexport class C{i} {{}}\n"
                )
            }) + "export default class {}\n",
        ),
        (
            "early errors",
            each(&|i| format!("var a{i};\nexport {{ a{i} as z }};\nexport {{ u{i} }};\n")),
        ),
        (
            "held",
            each(&|i| format!("import * as n{i} from \"m\";\nexport * as e{i} from \"m\";\n"))
                + "await 0;\n",
        ),
    ]
}

/// An interrupt at each poll of a parse of a module, the lexer's, the early errors', the
/// entries' and the scope analysis' alike, ends the parse with that stop: no module, no other
/// error, nothing held, no panic. A poll past the last one changes nothing.
#[test]
fn an_interrupt_at_every_poll_ends_a_module_parse_with_the_stop() {
    let options = ParseOptions { max_nesting: LIMIT };
    for (name, text) in stop_sources() {
        let source = units(&text);
        let mut full = PollLedger::new(None, usize::MAX);
        let unstopped = swell_syntax::parse_module_with(&source, options, &mut full);
        let polls = full.polls;
        assert!(polls >= 4, "{name}: {polls} polls");
        for at in 1..=polls {
            let mut ledger = PollLedger::new(Some(at), usize::MAX);
            let answer = swell_syntax::parse_module_with(&source, options, &mut ledger);
            assert_eq!(
                answer.err(),
                Some(swell_syntax::Failure::Stopped(
                    swell_syntax::Stop::Interrupted
                )),
                "{name}: interrupt at poll {at} of {polls}"
            );
            assert_eq!(ledger.held, 0, "{name}: interrupt at poll {at}");
        }
        let mut late = PollLedger::new(Some(polls + 1), usize::MAX);
        let answer = swell_syntax::parse_module_with(&source, options, &mut late);
        assert_eq!(answer.is_ok(), unstopped.is_ok(), "{name}");
        if let (Err(a), Err(b)) = (&answer, &unstopped) {
            assert_eq!(a, b, "{name}");
        }
    }
}

/// A budget stop anywhere in a parse of the large modules ends it with the stop, holding
/// nothing.
#[test]
fn a_budget_stop_ends_a_large_module_parse_with_the_stop() {
    let options = ParseOptions { max_nesting: LIMIT };
    for (name, text) in stop_sources() {
        let source = units(&text);
        let mut full = PollLedger::new(None, usize::MAX);
        let unstopped = swell_syntax::parse_module_with(&source, options, &mut full);
        let needed = match &unstopped {
            Ok(m) => m.charged,
            Err(_) => source.len().saturating_mul(16),
        };
        let step = (needed / 20).max(1);
        for limit in (0..needed).step_by(step) {
            let mut ledger = PollLedger::new(None, limit);
            match swell_syntax::parse_module_with(&source, options, &mut ledger) {
                Err(swell_syntax::Failure::Stopped(swell_syntax::Stop::OverBudget)) => {
                    assert_eq!(ledger.held, 0, "{name} at {limit}");
                }
                Ok(m) => assert_eq!(ledger.held, m.charged, "{name} at {limit}"),
                Err(other) => {
                    // Only a module whose unlimited parse fails may answer its errors.
                    assert_eq!(
                        Err(&other),
                        unstopped.as_ref().map(|_| ()),
                        "{name} at {limit}"
                    );
                    assert_eq!(ledger.held, 0, "{name} at {limit}");
                }
            }
        }
    }
}

/// What `Module::scope` gives the compiler, against the draft's VarDeclaredNames,
/// LexicallyDeclaredNames and the function declarations InitializeEnvironment instantiates
/// (`#sec-module-semantics`, `#sec-source-text-module-record-initialize-environment`): scope
/// analysis reads the module's body as a script's, so a top-level function declaration is a
/// var name there, an import binding and `*default*` are in none of its lists, and a nameless
/// default function is no function to instantiate. Each list of the draft is the scope's list
/// mended from the tree: the top-level function declarations of the body, the import entries
/// and the default export items.
#[test]
fn module_scope_against_the_draft_lists() {
    type Row = (
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let rows: [Row; 20] = [
        (
            "var a; let b; const c = 1; class D {}",
            &["a"],
            &["b", "c", "D"],
            &[],
        ),
        (
            "function f() {} function* g() {} async function h() {} async function* i() {}",
            &[],
            &["f", "g", "h", "i"],
            &["f", "g", "h", "i"],
        ),
        (
            "export var a, [b, { c }] = [{}];",
            &["a", "b", "c"],
            &[],
            &[],
        ),
        (
            "export let a = 1; export const b = 2; export class C {}",
            &[],
            &["a", "b", "C"],
            &[],
        ),
        ("export function f() {}", &[], &["f"], &["f"]),
        ("export default function f() {}", &[], &["f"], &["f"]),
        (
            "export default function () {}",
            &[],
            &["*default*"],
            &["*default*"],
        ),
        ("export default class K {}", &[], &["K"], &[]),
        ("export default class {}", &[], &["*default*"], &[]),
        ("export default 1 + 2;", &[], &["*default*"], &[]),
        ("export default (function () {});", &[], &["*default*"], &[]),
        ("import a, { b as c } from \"m\";", &[], &["a", "c"], &[]),
        (
            "import \"m\"; export { x } from \"m\"; export * from \"n\";",
            &[],
            &[],
            &[],
        ),
        (
            "{ var a; function inner() {} let z; } if (1) var b;",
            &["a", "b"],
            &[],
            &[],
        ),
        (
            "for (var i = 0; ;) break; for (var k in {}) ; for (var v of []) ; try {} catch (e) { var w; }",
            &["i", "k", "v", "w"],
            &[],
            &[],
        ),
        ("var x; export { x as y };", &["x"], &[], &[]),
        (
            "switch (0) { case 0: var s; let t; function u() {} }",
            &["s"],
            &[],
            &[],
        ),
        (
            "function f() { var inner; } var outer;",
            &["outer"],
            &["f"],
            &["f"],
        ),
        (
            "import d from \"m\"; export default d; var q;",
            &["q"],
            &["d", "*default*"],
            &[],
        ),
        (
            "export async function af() {} export default async function* () {}",
            &[],
            &["af", "*default*"],
            &["af", "*default*"],
        ),
    ];
    let sorted = |names: &[&str]| {
        let mut v: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        v.sort();
        v
    };
    for (text, var_names, lexical, functions) in rows {
        let m = parsed(text).unwrap();
        let fname = |f: swell_syntax::ast::FunctionId| {
            m.ast
                .function(f)
                .and_then(|f| f.name.as_ref())
                .map(|n| n.name.clone())
        };
        // The top-level function declarations of the body, named.
        let top_functions: Vec<String> = m
            .body
            .iter()
            .filter_map(|s| match m.ast.stmt(*s).map(|n| &n.stmt) {
                Some(Stmt::FunctionDeclaration(f)) => fname(*f),
                _ => None,
            })
            .collect();
        // `*default*`: an `export default` expression, or a nameless default declaration, and
        // whether that is a function.
        let mut default_binding = false;
        let mut default_function = false;
        for item in &m.items {
            let swell_syntax::ast::ModuleItem::Export(e) = item else {
                continue;
            };
            match e {
                swell_syntax::ast::ExportDeclaration::DefaultExpression { .. } => {
                    default_binding = true;
                }
                swell_syntax::ast::ExportDeclaration::DefaultDeclaration { statement, .. } => {
                    match m.ast.stmt(*statement).map(|n| &n.stmt) {
                        Some(Stmt::FunctionDeclaration(f)) if fname(*f).is_none() => {
                            default_binding = true;
                            default_function = true;
                        }
                        Some(Stmt::Class(c)) if c.name.is_none() => default_binding = true,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        let mut var_mended: Vec<String> = m
            .scope
            .var_names
            .iter()
            .filter(|n| !top_functions.contains(n))
            .cloned()
            .collect();
        var_mended.sort();
        assert_eq!(var_mended, sorted(var_names), "{text:?}: VarDeclaredNames");
        let mut lexical_mended: Vec<String> = m
            .scope
            .lexical
            .iter()
            .map(|l| l.name.name.clone())
            .collect();
        lexical_mended.extend(m.import_entries.iter().map(|e| e.local_name.clone()));
        lexical_mended.extend(top_functions.iter().cloned());
        if default_binding {
            lexical_mended.push("*default*".to_string());
        }
        lexical_mended.sort();
        assert_eq!(
            lexical_mended,
            sorted(lexical),
            "{text:?}: LexicallyDeclaredNames"
        );
        let mut functions_mended: Vec<String> =
            m.scope.functions.iter().filter_map(|f| fname(*f)).collect();
        if default_function {
            functions_mended.push("*default*".to_string());
        }
        functions_mended.sort();
        assert_eq!(
            functions_mended,
            sorted(functions),
            "{text:?}: functions to instantiate"
        );
        // Where the scope itself departs from the draft, as the compiler finds it.
        let mut raw_var: Vec<String> = m.scope.var_names.clone();
        raw_var.sort();
        let mut expected_raw_var = sorted(var_names);
        expected_raw_var.extend(top_functions.iter().cloned());
        expected_raw_var.sort();
        assert_eq!(raw_var, expected_raw_var, "{text:?}: the scope's var names");
    }
}

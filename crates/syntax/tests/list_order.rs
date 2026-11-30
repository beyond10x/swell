//! Cases of the unit `millions`: the walk of the early errors puts one statement of
//! the top list on its stack at a time (`Checker::walk`, `walk_stack`), and the statement node
//! and its boxes changed (`StmtNode` 56 bytes, `HeapBytes for Stmt`).
//!
//! The expected answers of `list_order.expected` are the base's `715be40c`: the file is
//! written by a run on the base with the marker file `tests/list_order.base` present, except
//! the entries 4, 28, 29 and 67 (each also padded), which the base refused as not supported
//! before slice 18 (a labelled function declaration, an HTML-like comment, a function declaration
//! as an `if` clause): they are the answers of the wave head `f76a26cc`, read for their order. A
//! run without the marker compares with the file, and fails when it is missing.

use std::path::PathBuf;

use swell_syntax::ast::{Stmt, StmtNode};
use swell_syntax::ledger::{Ledger, Stop};
use swell_syntax::{
    Failure, ParseOptions, SyntaxError, parse_dynamic_function, parse_dynamic_function_with,
    parse_eval, parse_eval_with, parse_module, parse_module_with, parse_script, parse_script_with,
};

const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn options() -> ParseOptions {
    ParseOptions { max_nesting: LIMIT }
}

fn show<T>(result: Result<T, Vec<SyntaxError>>) -> String {
    match result {
        Ok(_) => "ok".to_string(),
        Err(errors) => errors
            .iter()
            .map(|e| format!("{}:{} {}", e.line, e.column, e.message))
            .collect::<Vec<_>>()
            .join(" ;; "),
    }
}

/// `S` script, `T` strict script (a Use Strict Directive line first), `M` module, `E` eval code of
/// a non-strict caller, `F` the body of `new Function("", body)`.
fn answer(kind: &str, text: &str) -> String {
    match kind {
        "S" => show(parse_script(&units(text), options())),
        "T" => show(parse_script(
            &units(&format!("\"use strict\";\n{text}")),
            options(),
        )),
        "M" => show(parse_module(&units(text), options())),
        "E" => show(parse_eval(&units(text), false, options())),
        "F" => show(parse_dynamic_function(&units(""), &units(text), options())),
        other => format!("unknown kind {other}"),
    }
}

/// Sources with two or more early errors each, in different statements of one list or nested in
/// blocks, functions, classes, `switch` cases and modules.
const SOURCES: &[(&str, &str)] = &[
    ("S", "a: { break b; }\nc: ;\nbreak c;\ncontinue d;"),
    ("S", "x: x: ;\ny: { y: ; }\nbreak z;"),
    (
        "S",
        "a: while (0) { continue b; }\nb: { continue b; }\nbreak;",
    ),
    ("S", "a: { }\ncontinue a;\nb: ;\nbreak b;\nbreak q;"),
    ("S", "l: function f(){ break l; }\nl: ;\nbreak l;"),
    (
        "S",
        "lbl: { lbl2: while (1) { break lbl; } }\ncontinue lbl2;\nbreak lbl3;",
    ),
    ("S", "let a;\nlet a;\nvar a;\nlet b;\nvar b;"),
    ("S", "a;\nlet a;\nlet a = 1;\nfunction a(){}"),
    (
        "S",
        "{ function f(){} let f; }\n{ let g; function g(){} }\nlet h; let h;",
    ),
    (
        "S",
        "{ let x; { var x; } }\nvar y; let y;\n{ var z; let z; }",
    ),
    ("S", "function f(){ let a; let a; }\nlet b;\nlet b;"),
    (
        "S",
        "switch (0) { case 0: let a; case 1: let a; }\nlet q; let q;",
    ),
    (
        "S",
        "switch (0) { case 0: function f(){} case 1: let f; }\nlet z; var z;",
    ),
    ("S", "class C {}\nclass C {}\nlet C;"),
    (
        "S",
        "try {} catch (e) { let e; }\nlet r; let r;\ntry {} catch ([a,a]) {}",
    ),
    ("S", "for (let i;;) { var i; }\nlet k; let k;"),
    ("S", "for (let a of []) { let a; var a; }\nlet j; let j;"),
    ("T", "function f(a, a){}\nlet c; let c;"),
    ("S", "const a;\nconst b;\nlet c; let c;"),
    ("S", "let [x];\nlet {y};\nvar z;\nlet z;"),
    ("S", "\"use strict\";\nvar yield;\nwith (a) {}\ndelete a;"),
    (
        "S",
        "function f(){ \"use strict\"; var public; with (x) {} }\nvar interface;\nlet l; let l;",
    ),
    (
        "S",
        "function f(eval){ \"use strict\"; }\nfunction g(a, a){ \"use strict\"; }\nlet w; let w;",
    ),
    (
        "S",
        "\"a\"; \"use strict\"; 010;\nvar let = 1; let q; let q;",
    ),
    ("S", "\"use strict\"; \"\\01\";\nlet z; let z;"),
    (
        "S",
        "function f(){ \"\\01\"; \"use strict\"; }\nvar a; let a;",
    ),
    ("S", "function f(a = 1){ \"use strict\"; }\nlet z; let z;"),
    (
        "S",
        "({ a: 1, a: 2, __proto__: 1, __proto__: 2 });\nlet z; let z;",
    ),
    ("S", "let a;\n/* x */ --> hi\nlet a;\nlet b; let b;"),
    ("S", "x = 1 <!-- y\nlet a; let a;\n--> c\nlet a;"),
    ("M", "<!-- x\nlet a; let a;"),
    (
        "S",
        "class A { #x; #x; }\nclass B { m(){ this.#y; } }\nlet q; let q;",
    ),
    (
        "S",
        "class A { #x; }\nclass B { m(){ this.#x; } }\nclass C { #z; m(){ this.#w } }",
    ),
    (
        "S",
        "class A { constructor(){} constructor(){} }\nclass B extends A { m(){ super(); } }\nlet z; let z;",
    ),
    (
        "S",
        "function f(){ super.x; }\nclass B { m(){ super(); } }\nnew.target;\nlet q; let q;",
    ),
    (
        "S",
        "class A { static { await; } }\nclass B { static { return; } }\nclass C { static { arguments; } }",
    ),
    (
        "S",
        "class A { #a; static m(){ delete this.#a; } }\nclass B { #b; m(){ delete this?.#b; } }\nlet y; let y;",
    ),
    (
        "S",
        "class C { get #a(){} set #a(v){} get #a(){} }\nclass D { static #b; #b; }",
    ),
    (
        "S",
        "class C extends D { x = super(); }\nfunction g(){ new.target; }\nnew.target;\nlet z; let z;",
    ),
    ("E", "new.target;\nsuper.x;\nlet a; let a;"),
    ("E", "var a; let a;\nlet b; let b;"),
    (
        "S",
        "class A { m(){ class B { #p; } this.#p } }\nclass C { #q; }\nclass D { n(){ this.#q } }",
    ),
    (
        "S",
        "class A { static prototype(){} }\nclass B { constructor(){} get constructor(){} }\nlet z; let z;",
    ),
    (
        "S",
        "function* g(){ var yield; }\nfunction* h(a = yield){}\nlet z; let z;",
    ),
    (
        "S",
        "async function f(){ var await; }\nasync function g(a = await 1){}\nlet z; let z;",
    ),
    ("M", "await 1;\nvar await;\nlet a; let a;"),
    ("M", "export { x };\nexport { y };\nexport { x };\nlet y;"),
    ("M", "let a; let a;\nexport default 1;\nexport default 2;"),
    (
        "M",
        "export let a;\nexport { a };\nexport { b as a };\nimport { c } from 'x';\nimport { c } from 'y';",
    ),
    (
        "M",
        "import { a } from 'x';\nlet a;\nvar b; let b;\nexport { q };",
    ),
    (
        "M",
        "await 1;\nlet a; let a;\nfunction f(){ await 1; }\nimport.meta; new.target;",
    ),
    (
        "M",
        "export { a as \"\\uD800\" };\nexport { b as \"x\", c as \"x\" };\nlet b, c;",
    ),
    (
        "M",
        "function f(){} function f(){}\nvar f;\nexport { f };\nexport { f };",
    ),
    (
        "M",
        "with (a) {}\nlet z; let z;\nfunction f(){ with (b) {} }",
    ),
    ("M", "await using x = null;\nlet a; let a;"),
    ("M", "{ using x = null; }\nlet a; let a;\nvar b; let b;"),
    ("S", "using x = null;\nlet x;\nlet y; let y;"),
    (
        "S",
        "{ using a = null; using a = null; }\n{ using b; }\nlet c; let c;",
    ),
    (
        "S",
        "for (using x of []) { let x; }\nfor (using y = 1;;) break;\nlet z; let z;",
    ),
    ("S", "{ await using x = 1; }\nlet z; let z;"),
    (
        "S",
        "switch (0) { case 0: using x = null; case 1: let x; }\nvar z; let z;",
    ),
    ("S", "for (using of of []) ;\nlet z; let z;\nusing\nlet w;"),
    (
        "S",
        "for (let x, y of z) ;\nfor (var a = 1 of b) ;\nlet q; let q;",
    ),
    (
        "S",
        "for (let let of x) ;\nfor (let [a, a] of x) ;\nlet z; let z;",
    ),
    (
        "S",
        "for (let [a, a] = 1;;) ;\nfor (const a;;) ;\nfor (const [b] ;;) ;\nlet z; let z;",
    ),
    (
        "S",
        "try { } catch (e) { var e; for (var e of []); }\ntry {} catch ([f]) { var f; }\nlet z; let z;",
    ),
    ("S", "a: { b: { break a; continue b; } }\nlet z; let z;"),
    (
        "S",
        "if (1) function f(){}\nif (1) class C {}\nlet z; let z;",
    ),
    ("S", "while (1) function f(){}\nlet z; let z;"),
    (
        "S",
        "a: function* g(){}\nlabel: async function h(){}\nlet z; let z;",
    ),
    ("S", "0++;\n[a] = 1; ({a:1} = 2);\nlet z; let z;"),
    ("S", "/(?<a>x)(?<a>y)/;\n/\\k<q>(?<z>)/;\nlet z; let z;"),
    (
        "S",
        "function f(){ \"use strict\"; 010; }\n09;\n\"\\08\";\nlet z; let z;",
    ),
    ("S", "var a = 1n; 01n;\n1_0;\nlet z; let z;"),
    ("S", "function f(){ return; }\nreturn;\nlet z; let z;"),
    ("S", "({ get a(x){} });\n({ set a(){} });\nlet z; let z;"),
    (
        "S",
        "function f(){ break; }\nwhile (0) { function g(){ continue; } }\nlet z; let z;",
    ),
    ("F", "let a; let a;\nvar b;\nlet b;"),
    (
        "F",
        "\"use strict\"; var public; with (a) {}\nlet c; let c;",
    ),
    ("F", "super.x;\nnew.target;\nlet z; let z;"),
    (
        "S",
        "a: { function f(){ break a; } }\nb: { (function(){ continue b; }); }\nlet z; let z;",
    ),
    (
        "S",
        "x: { try { break x; } finally { continue x; } }\nlet z; let z;",
    ),
    (
        "S",
        "switch (0) { case 0: break; default: continue; default: }\nlet z; let z;",
    ),
    ("S", "let\nlet = 1;\nlet z; let z;"),
    (
        "S",
        "({ async *[Symbol.iterator](){ await; yield; } });\nlet z; let z;",
    ),
    (
        "S",
        "(a, a) => 1;\n(a, a = 1) => 2;\n(...a, b) => 1;\nlet z; let z;",
    ),
    (
        "S",
        "async (a = await 1) => 1;\n(a = yield) => 1;\nlet z; let z;",
    ),
    (
        "S",
        "function f(){ { let a; } { var a; } let b; { var b; } }\nlet c; { var c; }\nlet d; var d;",
    ),
    (
        "S",
        "{ function f(){} function f(){} }\n{ function g(){} var g; }\n{ async function h(){} function h(){} }",
    ),
    (
        "T",
        "{ function f(){} function f(){} }\nlet z; let z;\nfunction g(){ eval = 1; arguments = 2; }",
    ),
    (
        "S",
        "class A { static #a; static m(){ class B { n(){ A.#a; this.#b; } } } }\nlet z; let z;",
    ),
    (
        "S",
        "function f(){ try {} catch (e) { let e; } }\nfunction g(){ try {} catch (e) { var e; } }\nlet h; let h;",
    ),
    (
        "S",
        "var o = { m(){ super.x; super(); }, n: function(){ super.y; } };\nlet z; let z;",
    ),
    (
        "S",
        "function f(a, b = 1, a){}\nfunction g({a}, a){}\n(function(a, a){ \"use strict\"; });\nlet z; let z;",
    ),
    ("S", "for (0++; 1++; 2++) 3++;"),
    ("S", "for ((0++) in (1++)) 2++;\nlet z; let z;"),
    ("S", "try { 0++; } catch (e) { 1++; } finally { 2++; }"),
    (
        "S",
        "try { 0++; } catch ([a, a]) { 1++; } finally { let b; let b; }",
    ),
    ("S", "if (0++) 1++; else 2++;"),
    ("S", "while (0++) 1++;\ndo 2++; while (3++);"),
    (
        "S",
        "switch (0++) { case 1++: 2++; default: 3++; case 4++: 5++; }",
    ),
    ("S", "x: 0++;\ny: for (;0++;) 1++;"),
    ("S", "with (0++) 1++;"),
    ("S", "for (let a of 0++) 1++;\nfor (let [b, b] in 2++) 3++;"),
    ("S", "for (var a = 0++, b = 1++;;) 2++;"),
    ("S", "for (const a = 0++, b;;) 2++;"),
    (
        "S",
        "async function f(){ for await (let [a, a] of 0++) 1++; }",
    ),
    ("S", "a: b: c: { 0++; break d; }"),
    (
        "S",
        "for (;;) { function f(){ 0++ } let z; let z; for (let k in o) { break q; } }",
    ),
    ("M", "for (let a of 0++) { 1++; }\nexport { nope };"),
    (
        "S",
        "class C { static { for (;;) { 0++; } try {} catch { 1++ } } }",
    ),
    (
        "S",
        "function f(){ for (var i in 0++) try { 1++ } catch ([a,a]) { 2++ } }",
    ),
    ("S", "({ m(){ for (let a of 0++) a: { 1++; break b; } } })"),
    (
        "S",
        "for (let i = 0++, j = 1++; i < 2++; i++ + 3++) { let i; }",
    ),
    (
        "S",
        "for (let i of x) { var i; }\nfor (let j in y) { var j; }\nfor (let k;;) { var k; }",
    ),
    ("S", "do { 0++ } while (1++)\nfor (var x of 2++) 3++"),
    (
        "S",
        "a: for (let i of 0++) { b: for (var j in 1++) { continue a; continue c; break b; } }",
    ),
    (
        "S",
        "try { break a; } catch (e) { continue; } finally { break; }\nlet z; let z;",
    ),
    (
        "S",
        "l1: l2: l3: for (;;) { continue l1; continue l2; continue l4; }\nl3: ;",
    ),
];

/// The statements around a source: three before it and three after it, so that the list is longer
/// than the source's own and the errors have other lines.
fn padded(text: &str) -> String {
    format!(";\n{{}}\nvar _p;\n{text}\n;\n{{}}\nvar _q;\n")
}

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn answers() -> String {
    let mut lines = Vec::new();
    for (i, (kind, text)) in SOURCES.iter().enumerate() {
        lines.push(format!("{i}\t{kind}\t{}", answer(kind, text)));
        lines.push(format!("{i}p\t{kind}\t{}", answer(kind, &padded(text))));
    }
    lines.join("\n") + "\n"
}

/// The first error of each source, and every error after it, in the order of the base.
#[test]
fn early_errors_of_a_list_come_in_the_bases_order() {
    let got = answers();
    let dir = directory();
    if dir.join("list_order.base").exists() {
        assert!(std::fs::write(dir.join("list_order.expected"), &got).is_ok());
        return;
    }
    let expected = std::fs::read_to_string(dir.join("list_order.expected")).unwrap_or_default();
    assert!(!expected.is_empty(), "no list_order.expected");
    let mut wrong = Vec::new();
    let (mut e, mut g) = (expected.lines(), got.lines());
    loop {
        match (e.next(), g.next()) {
            (None, None) => break,
            (a, b) if a == b => {}
            (a, b) => wrong.push(format!("base {a:?}\n head {b:?}")),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The table is worth something only where a source has two errors or more: at least 60 sources
/// and 40 of them with a second error.
#[test]
fn the_table_of_sources_has_second_errors() {
    let mut multi = 0;
    for (kind, text) in SOURCES {
        if answer(kind, text).contains(" ;; ") {
            multi += 1;
        }
    }
    assert!(SOURCES.len() >= 60, "{} sources", SOURCES.len());
    assert!(
        multi >= 40,
        "{multi} of {} sources have two errors",
        SOURCES.len()
    );
}

/// The statement node is 56 bytes and the statement 32: a variant that grows it puts the flat
/// script of millions of blocks back over the budget.
#[test]
fn the_statement_node_is_56_bytes() {
    assert_eq!(size_of::<Stmt>(), 32);
    assert_eq!(size_of::<StmtNode>(), 56);
}

#[derive(Default)]
struct Counting {
    charges: usize,
    polls: usize,
    charged: usize,
    credited: usize,
    refuse_at: Option<usize>,
    interrupt_at: Option<usize>,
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
        self.polls += 1;
        if self.interrupt_at == Some(self.polls) {
            return Err(Stop::Interrupted);
        }
        Ok(())
    }
}

/// What one parse of `text` by `kind` charged: the verdict, the ledger and the bytes the tree
/// holds when it answers one (`charged` and `capacity_bytes`).
fn charged_parse(
    kind: &str,
    text: &str,
    ledger: &mut Counting,
) -> (String, Option<(usize, usize)>) {
    match kind {
        "S" | "T" => {
            let text = if kind == "T" {
                format!("\"use strict\";\n{text}")
            } else {
                text.to_string()
            };
            match parse_script_with(&units(&text), options(), ledger) {
                Ok(s) => ("ok".to_string(), Some((s.charged, s.capacity_bytes()))),
                Err(Failure::Stopped(stop)) => (format!("stopped {stop:?}"), None),
                Err(Failure::Errors(_)) => ("errors".to_string(), None),
            }
        }
        "M" => match parse_module_with(&units(text), options(), ledger) {
            Ok(m) => ("ok".to_string(), Some((m.charged, m.capacity_bytes()))),
            Err(Failure::Stopped(stop)) => (format!("stopped {stop:?}"), None),
            Err(Failure::Errors(_)) => ("errors".to_string(), None),
        },
        "E" => match parse_eval_with(&units(text), false, options(), ledger) {
            Ok(s) => ("ok".to_string(), Some((s.charged, s.capacity_bytes()))),
            Err(Failure::Stopped(stop)) => (format!("stopped {stop:?}"), None),
            Err(Failure::Errors(_)) => ("errors".to_string(), None),
        },
        _ => match parse_dynamic_function_with(&units(""), &units(text), options(), ledger) {
            Ok(s) => ("ok".to_string(), Some((s.charged, s.capacity_bytes()))),
            Err(Failure::Stopped(stop)) => (format!("stopped {stop:?}"), None),
            Err(Failure::Errors(_)) => ("errors".to_string(), None),
        },
    }
}

/// A ledger that refuses each charge in turn: through script, module, eval code and the function
/// constructor, every refusal answers `Stopped(OverBudget)` (and no early error of a later
/// statement), and what was charged is credited, to the byte.
#[test]
fn every_refusal_ends_in_a_stop_and_credits_everything() {
    let mut wrong = Vec::new();
    for (i, (kind, text)) in SOURCES.iter().enumerate() {
        for source in [text.to_string(), padded(text)] {
            let mut ledger = Counting::default();
            let (first, _) = charged_parse(kind, &source, &mut ledger);
            if first == "ok" {
                continue;
            }
            if ledger.charged != ledger.credited {
                wrong.push(format!(
                    "{i}{kind}: an end with {first} holds {} of {}",
                    ledger.charged - ledger.credited.min(ledger.charged),
                    ledger.charged
                ));
            }
            let charges = ledger.charges;
            for refuse_at in 1..=charges {
                let mut ledger = Counting {
                    refuse_at: Some(refuse_at),
                    ..Counting::default()
                };
                let (got, _) = charged_parse(kind, &source, &mut ledger);
                if got != "stopped OverBudget" {
                    wrong.push(format!("{i}{kind}: refuse {refuse_at}/{charges}: {got}"));
                    break;
                }
                if ledger.charged != ledger.credited {
                    wrong.push(format!(
                        "{i}{kind}: refuse {refuse_at}/{charges}: charged {} credited {}",
                        ledger.charged, ledger.credited
                    ));
                    break;
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A long list read by an interrupt at each poll: the walks poll once per 1,024 nodes, so a
/// source of 3,000 statements is polled in the early errors and in the scope walk; each
/// interrupt answers `Stopped(Interrupted)` and leaves nothing held.
#[test]
fn every_interrupt_in_a_long_list_ends_in_a_stop() {
    let mut body = String::new();
    for i in 0..1_500 {
        if i % 3 == 0 {
            body.push_str("{ ; }\n");
        } else if i % 3 == 1 {
            body.push_str("a: ;\n");
        } else {
            body.push_str("var v;\n");
        }
    }
    let mut wrong = Vec::new();
    for kind in ["S", "M", "E", "F"] {
        let mut ledger = Counting::default();
        let (first, _) = charged_parse(kind, &body, &mut ledger);
        assert_eq!(first, "ok", "{kind}");
        let polls = ledger.polls;
        assert!(polls >= 3, "{kind}: {polls} polls");
        for interrupt_at in 1..=polls {
            let mut ledger = Counting {
                interrupt_at: Some(interrupt_at),
                ..Counting::default()
            };
            let (got, _) = charged_parse(kind, &body, &mut ledger);
            if got != "stopped Interrupted" {
                wrong.push(format!("{kind}: interrupt {interrupt_at}/{polls}: {got}"));
            } else if ledger.charged != ledger.credited {
                wrong.push(format!(
                    "{kind}: interrupt {interrupt_at}/{polls}: charged {} credited {}",
                    ledger.charged, ledger.credited
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Statements of every boxed kind: the bytes a ledger holds for the tree, the bytes the tree's
/// `charged` names and the bytes `capacity_bytes` sums by a walk are one number. A box a
/// `HeapBytes` arm leaves out, or a credit the for-in conversion makes twice or not at all, makes
/// two of them differ.
const BOXED: &[(&str, &str)] = &[
    ("S", "for (;;) break;"),
    ("S", "for (var i = 0, j = 1; i < 1; i++) ;"),
    ("S", "for (let i = 0; i < 1; i++) { }"),
    ("S", "for (const [a, b] = [1, 2];;) break;"),
    ("S", "for (x in y) ;"),
    ("S", "for (var x in y) ;"),
    ("S", "for (let x in y) ;"),
    ("S", "for (const {x, y} of z) ;"),
    ("S", "for (var [x] of z) ;"),
    ("S", "for (a.b of z) ;"),
    ("S", "for (var x = 1 in {}) ;"),
    ("S", "for (x of y) for (z in w) for (;;) break;"),
    ("S", "async function f(){ for await (x of y) ; }"),
    ("S", "async function f(){ for await (let [x] of y) ; }"),
    ("S", "a: for (;;) { b: for (x in y) { continue a; } }"),
    ("S", "a: { break a; }"),
    ("S", "a: while (1) { continue a; }"),
    ("S", "while (1) { break; continue; }"),
    ("S", "long_label_name_here: { break long_label_name_here; }"),
    ("S", "try { } catch { }"),
    ("S", "try { } catch (e) { } finally { }"),
    ("S", "try { } finally { }"),
    ("S", "try { } catch ({a, b}) { let c; }"),
    ("S", "try { try { } finally { } } catch { for (;;) break; }"),
    ("S", "for (using x of []) ;"),
    ("S", "for (using x = null;;) break;"),
    ("S", "{ for (await using x of []) ; }"),
    ("S", "async function f(){ for (await using x of y) ; }"),
    (
        "S",
        "async function f(){ for await (await using x of y) ; }",
    ),
    ("S", "for (using of of []) ;"),
    (
        "S",
        "function f(){ for (var i = 0;;) { try { } catch (e) { x: for (k in o) break x; } } }",
    ),
    (
        "M",
        "for (let i = 0;;) break;\ntry {} catch {}\na: { break a; }\nfor (x in y);",
    ),
    ("M", "for await (x of y) ;"),
    ("E", "for (var x in y) a: { break a; }\ntry {} finally {}"),
    ("F", "for (let x of y) { try { } catch { } }"),
];

#[test]
fn charged_bytes_of_the_boxed_statements_are_the_trees() {
    let mut wrong = Vec::new();
    for (i, (kind, text)) in BOXED.iter().enumerate() {
        let mut ledger = Counting::default();
        let (verdict, bytes) = charged_parse(kind, text, &mut ledger);
        let held = ledger.charged.saturating_sub(ledger.credited);
        match bytes {
            Some((charged, capacity)) => {
                if charged != capacity || held != charged {
                    wrong.push(format!(
                        "{i} {text:.50}: held {held}, tree charged {charged}, capacity {capacity}"
                    ));
                }
            }
            None => {
                if ledger.charged != ledger.credited {
                    wrong.push(format!(
                        "{i} {text:.50}: {verdict} holds charged {} credited {}",
                        ledger.charged, ledger.credited
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The refusal sweep over the boxed kinds: each charge refused in turn credits everything.
#[test]
fn a_refusal_in_a_boxed_statement_credits_everything() {
    let mut wrong = Vec::new();
    for (i, (kind, text)) in BOXED.iter().enumerate() {
        let mut ledger = Counting::default();
        let _ = charged_parse(kind, text, &mut ledger);
        for refuse_at in 1..=ledger.charges {
            let mut ledger = Counting {
                refuse_at: Some(refuse_at),
                ..Counting::default()
            };
            let (got, _) = charged_parse(kind, text, &mut ledger);
            if got != "stopped OverBudget" || ledger.charged != ledger.credited {
                wrong.push(format!(
                    "{i} {text:.40}: refuse {refuse_at}: {got}, charged {} credited {}",
                    ledger.charged, ledger.credited
                ));
                break;
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

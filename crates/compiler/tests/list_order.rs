//! Cases of the unit `millions`: the compile step (`Compiler::run`) puts one statement
//! of the top list on the task stack at a time, and the resolver walks a list in place; the code
//! emitted for a source is the base's. The expected disassemblies are the answers of the base
//! `715be40c` (the files `tests/list_order/<name>.disasm`), written by a run on the base
//! with the marker file `tests/list_order/BASE` present.

use std::fmt::Write as _;
use std::path::PathBuf;

use swell_compiler::disasm::disassemble;
use swell_compiler::{compile_eval, compile_module, compile_script};
use swell_syntax::{ParseOptions, parse_eval, parse_module, parse_script};

const LIMIT: u32 = 1_000;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn options() -> ParseOptions {
    ParseOptions { max_nesting: LIMIT }
}

/// `(name, source)`: a name that starts with `eval-` is eval code of a non-strict caller, one that
/// starts with `module-` a module, every other a script.
const SOURCES: &[(&str, &str)] = &[
    (
        "eval-completion-from-the-first-of-many",
        "1;\n;\n;\n{}\n;\nvar a;\nif (0) ;\n;\n",
    ),
    (
        "eval-completion-from-the-middle",
        "1; 2; { 3; ; } ; ; 4; ;;; do { 5; break; } while (0); ;;; var b; ;\n",
    ),
    (
        "eval-completion-of-an-empty-block-after-a-value",
        "7; {} ; {} ; {;} ; if (1) {} ; try {} finally {} ; label: {} ;\n",
    ),
    (
        "eval-completion-through-a-loop-and-a-switch",
        "1; for (var i = 0; i < 3; i++) { i; if (i == 1) continue; ; } ; switch (2) { case 2: 9; ; break; case 3: 8; } ; ;;\n",
    ),
    (
        "eval-completion-through-try-finally",
        "1; try { 2; } finally { 3; } ; ; try { throw 1; } catch (e) { 4; } finally { 5; } ; ;;\n",
    ),
    (
        "eval-function-declarations-between-statements",
        "var r = []; r.push(f()); function f() { return 1; } ; r.push(g()); function g() { return 2; } ; { function h() { return 3; } } ; r;\n",
    ),
    (
        "labelled-block-broken-from-nested-try-finally",
        "var log = [];\na: { try { try { break a; } finally { log.push(1); } } finally { log.push(2); } log.push(3); }\nlog.push(4);\nb: { try { break b; } finally { log.push(5); } }\nc: { d: { try { break c; } finally { break d; } } log.push(6); }\nlog;\n",
    ),
    (
        "labelled-loops-in-a-list",
        "var n = 0;\na: for (;;) { b: for (;;) { n++; if (n > 2) break a; continue a; } }\nc: while (n < 5) { n++; continue c; }\nd: do { n++; if (n < 8) continue d; } while (n < 8);\nn;\n",
    ),
    (
        "switch-with-function-declarations-in-cases",
        "var out = [];\nswitch (1) { case 0: function f() { return 1; } case 1: function g() { return 2; } out.push(typeof f); default: out.push(g()); }\nswitch (0) { default: function k() {} case 5: { function q() {} } }\nout;\n",
    ),
    (
        "switch-with-let-in-cases-and-a-closure",
        "var fs = [];\nswitch (1) { case 0: let a = 1; case 1: let b = 2; fs.push(() => b); default: ; }\nfs.length;\n",
    ),
    (
        "module-top-level-await-between-declarations",
        "let a = 1;\nawait 0;\nexport let b = a + 1;\nawait Promise.resolve();\nexport function f() { return b; }\nvar c = await 3;\nexport { c };\nexport default a;\n",
    ),
    (
        "module-statements-after-imports-and-exports",
        "import { x } from 'm';\nexport { y };\nlet y = x;\n;\n{ let z = y; }\nexport const w = 1;\nclass K {}\nexport { K as L };\n;\n",
    ),
    (
        "strict-directive-in-the-middle-of-the-prologue",
        "'a'; 'use strict'; 'b';\nfunction f() { return this; }\nf();\nvar o = { m() { return this; } };\n;\n",
    ),
    (
        "function-with-a-long-body-and-a-tail-call",
        "function f(n) { ;\n ;\n { }\n if (n) return g(n - 1);\n ;\n return 0; }\nfunction g(n) { try { return f(n); } finally { ; } }\nf(3);\n",
    ),
    (
        "for-heads-with-closures-in-a-list",
        "var fs = [];\nfor (let i = 0; i < 2; i++) { fs.push(() => i); }\nfor (const k in { a: 1, b: 2 }) { fs.push(() => k); }\nfor (let [p, q] of [[1, 2]]) { fs.push(() => p + q); }\nfor (var v of [1]) ;\nfs.length;\n",
    ),
    (
        "try-catch-finally-with-lexical-lists",
        "var r;\ntry { let a = 1; r = a; } catch (e) { let b = 2; } finally { let c = 3; r += c; }\ntry { throw 1; } catch ({ message }) { let d = 4; } finally { ; }\nr;\n",
    ),
    (
        "class-bodies-and-static-blocks-in-a-list",
        "class C { static { var q = 1; ; { let z = q; } } m() { ; ; return 2; } static s = 3; #p = 4; get p() { return this.#p; } }\nclass D extends C { constructor() { super(); ; } }\nnew D().p;\n",
    ),
    (
        "with-and-labels-and-blocks",
        "var o = { a: 1 };\nwith (o) { ; { a; } l: { break l; } }\nx: y: { break x; }\no.a;\n",
    ),
    (
        "nested-functions-with-hoisted-declarations",
        "function outer() { ; return inner(); function inner() { { function deep() { return 1; } } return deep(); } }\nvar t = outer();\nfunction later() { ; }\nlater();\n",
    ),
    (
        "for-parts-in-order",
        "var log = [];\nfor (log.push('i'), log.push('j'); log.push('t') < 3; log.push('u')) log.push('b');\nfor (var i = log.push(1), j = log.push(2); i < 3; i++, j++) { log.push(i); }\nfor (let a = 0, b = 1; a < 2; a++) { let c = a + b; log.push(c); }\nfor (log.x in { p: 1 }) ;\nfor (var v of [1, 2]) log.push(v);\nfor (let [k, l] of [[1, 2]]) log.push(k + l);\nfor (const m in { q: 1 }) log.push(m);\nlog;\n",
    ),
    (
        "try-parts-and-labels-in-order",
        "var s = '';\nt: try { s += 'a'; break t; } catch (e) { s += 'b'; } finally { s += 'c'; }\ntry { throw 1; } catch (e) { s += 'd'; } \ntry { s += 'e'; } finally { s += 'f'; }\nu: try { try { s += 'g'; continue_never; } finally { s += 'h'; } } catch (e) { s += 'i'; break u; } finally { s += 'j'; }\ns;\n",
    ),
    (
        "declarations-in-every-list-kind",
        "let a = 1; const b = 2; var c = 3; class K {} function f() {} ; { let a2 = a; } ; switch (1) { case 1: let s = 1; } ; try { let t = 1; } catch { let u = 1; } finally { let v = 1; } ; (() => { let w = 1; ; })(); a + b + c;\n",
    ),
];

fn compile_source(name: &str, text: &str) -> Result<String, String> {
    if name.starts_with("eval-") {
        let script = parse_eval(&units(text), false, options())
            .map_err(|e| format!("{name}: parse: {e:?}"))?;
        let code = compile_eval(&script).map_err(|e| format!("{name}: compile: {e}"))?;
        Ok(disassemble(&code))
    } else if name.starts_with("module-") {
        let module =
            parse_module(&units(text), options()).map_err(|e| format!("{name}: parse: {e:?}"))?;
        let code = compile_module(&module).map_err(|e| format!("{name}: compile: {e}"))?;
        Ok(disassemble(&code))
    } else {
        let script =
            parse_script(&units(text), options()).map_err(|e| format!("{name}: parse: {e:?}"))?;
        let code = compile_script(&script).map_err(|e| format!("{name}: compile: {e}"))?;
        Ok(disassemble(&code))
    }
}

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("list_order")
}

/// Each source compiles to the disassembly the base wrote, byte for byte.
#[test]
fn compiled_code_of_a_list_is_the_bases() {
    let dir = directory();
    let base_run = dir.join("BASE").exists();
    let mut wrong = Vec::new();
    for (name, text) in SOURCES {
        let got = match compile_source(name, text) {
            Ok(got) => got,
            Err(e) => {
                wrong.push(e);
                continue;
            }
        };
        let file = dir.join(format!("{name}.disasm"));
        if base_run {
            if std::fs::write(&file, &got).is_err() {
                wrong.push(format!("{name}: cannot write {}", file.display()));
            }
            continue;
        }
        match std::fs::read_to_string(&file) {
            Ok(expected) => {
                if expected != got {
                    let mut at = String::new();
                    for (i, (a, b)) in expected.lines().zip(got.lines()).enumerate() {
                        if a != b {
                            let _ = write!(at, "line {}: base {a:?}, head {b:?}", i + 1);
                            break;
                        }
                    }
                    wrong.push(format!(
                        "{name}: differs from the base ({} against {} lines) {at}",
                        expected.lines().count(),
                        got.lines().count()
                    ));
                }
            }
            Err(_) => wrong.push(format!("{name}: no expected file {}", file.display())),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A ledger that remembers the most it held at once.
#[derive(Default)]
struct Peak {
    held: usize,
    peak: usize,
}

impl swell_syntax::ledger::Ledger for Peak {
    fn charge(&mut self, bytes: usize) -> Result<(), swell_syntax::ledger::Stop> {
        self.held += bytes;
        self.peak = self.peak.max(self.held);
        Ok(())
    }

    fn credit(&mut self, bytes: usize) {
        self.held = self.held.saturating_sub(bytes);
    }

    fn poll(&mut self) -> Result<(), swell_syntax::ledger::Stop> {
        Ok(())
    }
}

/// The most bytes the compile step of a flat script of 65,535 empty blocks holds at once, per
/// block, as `ledger::Ledger` sees it (the tree was parsed with no ledger, so only the resolver
/// and the compile step are in it). The resolver walks the top list in place, the compile step
/// puts one statement on its stack at a time: a whole-list push of either holds at least 16
/// bytes for each block more. The bound is what the head holds, to the byte of a block.
#[test]
fn the_compile_step_of_a_flat_list_holds_a_bounded_number_of_bytes() {
    let blocks = (1usize << 16) - 1;
    let text = "{}".repeat(blocks);
    let script = match parse_script(&units(&text), options()) {
        Ok(script) => script,
        Err(e) => panic!("{e:?}"),
    };
    let mut ledger = Peak::default();
    let code = swell_compiler::compile_script_with(&script, &mut ledger);
    assert!(code.is_ok());
    println!("compile step peak {} bytes", ledger.peak);
    assert!(
        ledger.peak <= PEAK_BYTES,
        "the compile step held {} bytes at once for {blocks} empty blocks ({} per block)",
        ledger.peak,
        ledger.peak / blocks
    );
}

/// The head holds 539 bytes at once for the 65,535 blocks (the walks keep one entry for the
/// list); a whole-list push of the resolver holds 1,048,923, 16 for each block.
const PEAK_BYTES: usize = 4_096;

/// Eval code of 700 statements with a value in the middle and empty statements around it: the
/// disassembly is the base's byte for byte.
#[test]
fn a_long_flat_list_compiles_to_the_bases_shape() {
    let dir = directory();
    let base_run = dir.join("BASE").exists();
    let mut text = String::new();
    for i in 0..300 {
        match i % 6 {
            0 => text.push_str("{}\n"),
            1 => text.push_str(";\n"),
            2 => text.push_str("var v;\n"),
            3 => text.push_str("{ let a; }\n"),
            4 => text.push_str("l: ;\n"),
            _ => text.push_str("if (0) ;\n"),
        }
    }
    text.push_str("42;\n");
    for _ in 0..200 {
        text.push_str(";\n{}\n");
    }
    let got = match compile_source("eval-long", &text) {
        Ok(got) => got,
        Err(e) => panic!("{e}"),
    };
    let file = dir.join("long-flat-list.disasm");
    if base_run {
        assert!(std::fs::write(&file, &got).is_ok());
        return;
    }
    let expected = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(!expected.is_empty(), "no expected file {}", file.display());
    assert_eq!(expected, got);
}

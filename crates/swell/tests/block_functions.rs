//! Function declarations in a Block and in the CaseBlock of a `switch`
//! (`#sec-blockdeclarationinstantiation`, `#sec-block-runtime-semantics-evaluation`,
//! `#sec-switch-statement-runtime-semantics-evaluation`): a lexical binding of that scope, made
//! with a new function object at each entry of the scope before its first statement, and no
//! `var` of the function, the script or the eval code (`docs/design/engine.md`, decision 3,
//! "Function declarations in a block"). Written by `story:block-function-declarations`. Run
//! also with the feature `collect-every-safe-point`.
//!
//! Annex B, B.3.2 (`#sec-block-level-function-declarations-web-legacy-compatibility-semantics`),
//! gives the function of a Block in non-strict code a `var` binding of the enclosing code as well
//! (item 4 of the design's section), in three parts: function code, which the tests of
//! [`a_non_strict_block_function_is_assigned_to_the_var_when_its_declaration_is_evaluated`] and
//! those after it run; script code, B.3.2.2, where a function of a Block gets a `var` of the
//! global object when GlobalDeclarationInstantiation allows it (the two last tests of the file,
//! and the whole of `block_functions_global.rs`); and eval code, which the tests from
//! [`a_block_function_in_eval_code_belongs_to_its_block`] on run, and which is built: a Block
//! function of non-strict eval code, direct or indirect, gets the `var` of B.3.2.3 in the
//! VariableEnvironment of the eval (the caller's, or the global one), unless a `let`, a `const`
//! or another Block function between the eval code and that environment holds the name, and
//! the record of a `catch` parameter, a name or a pattern, and the object record of a `with` are
//! passed over.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm};
use support::script::{Outcome, describe, eval, eval_text, run, run_both};
use swell::Termination;

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

fn thrown(name: &str) -> Outcome {
    Outcome::Throw(name.to_string())
}

/// `source` in sloppy and in strict mode answers `expected` in both.
fn both(source: &str, expected: &Outcome) {
    let (sloppy, strict) = run_both(source);
    assert_eq!(&sloppy, expected, "sloppy: {source}");
    assert_eq!(&strict, expected, "strict: {source}");
}

/// `#sec-blockdeclarationinstantiation`, step 3.d: every function of a Block is made and its
/// binding initialized before the Block's first statement, so it can be called above its
/// declaration: in a block of a script and of a function body, in a `try`, `catch` and `finally`
/// block, by itself (recursion) and by another function of the same block, and it sees the
/// block's `let` bindings and a direct `eval` in the block sees it.
#[test]
fn a_block_function_is_callable_before_its_declaration_in_the_block() {
    for (source, expected) in [
        ("var r; { r = f(); function f() { return 1; } } r", "1"),
        (
            "var r; { function fact(n) { return n <= 1 ? 1 : n * fact(n - 1); } r = fact(5); } r",
            "120",
        ),
        (
            "var r; { r = even(10); function even(n) { return n === 0 ? true : odd(n - 1); } \
             function odd(n) { return n === 0 ? false : even(n - 1); } } r",
            "true",
        ),
        (
            "var r; { let x = 2; r = f(); function f() { return x; } } r",
            "2",
        ),
        (
            "function g() { var out = []; { out.push(b()); function b() { return \"block\"; } } \
             try { out.push(t()); function t() { return \"try\"; } } catch (e) {} \
             try { throw 0; } catch (e) { out.push(c(e)); function c(x) { return \"catch\" + x; } } \
             try {} finally { out.push(z()); function z() { return \"finally\"; } } \
             return out.join(); } g()",
            "\"block,try,catch0,finally\"",
        ),
        (
            "function g() { { function f() { return 3; } return eval(\"f()\"); } } g()",
            "3",
        ),
        (
            "var r; { function f(a, b) {} r = [f.name, f.length, typeof f.prototype].join(); } r",
            "\"f,2,object\"",
        ),
    ] {
        both(source, &normal(expected));
    }
}

/// `#sec-block-runtime-semantics-evaluation`, step 4: after the Block the running execution
/// context's LexicalEnvironment is the one around it again, so a function the Block declared is
/// not visible after it: reading it throws a `ReferenceError`, `typeof` answers `"undefined"`,
/// an outer binding of the same name keeps its value, and the script's global object has no
/// property of that name; in a script, in a function body and after a `switch`. In non-strict
/// code B.3.2 gives the function a `var` binding as well (`docs/design/engine.md`, decision 3,
/// "Function declarations in a block", item 4): in a function body, where it is built, the
/// strict half and a name the body also declares with `let` keep the answers above, and the
/// non-strict half of the rest is the function (the script and eval code of the same
/// sources change with their own parts).
#[test]
fn a_block_function_is_not_visible_after_the_block() {
    for (source, sloppy_expected, strict_expected) in [
        (
            "{ function f() {} } f;",
            normal("object"),
            thrown("ReferenceError"),
        ),
        (
            "{ function f() {} } f();",
            normal("undefined"),
            thrown("ReferenceError"),
        ),
        (
            "switch (0) { case 0: function f() {} } f;",
            normal("object"),
            thrown("ReferenceError"),
        ),
    ] {
        let (sloppy, strict) = run_both(source);
        assert_eq!(sloppy, sloppy_expected, "sloppy: {source}");
        assert_eq!(strict, strict_expected, "strict: {source}");
    }
    let (sloppy, strict) = run_both("function g() { { function f() {} } return f; } g();");
    assert_eq!(sloppy, normal("object"));
    assert_eq!(strict, thrown("ReferenceError"));
    let (sloppy, strict) = run_both("function g() { { function f() {} } return typeof f; } g()");
    assert_eq!(sloppy, normal("\"function\""));
    assert_eq!(strict, normal("\"undefined\""));
    both(
        "function g() { let f = \"let\"; { function f() {} } return f; } g()",
        &normal("\"let\""),
    );
    both(
        "function g() { { function f() {} } let f = \"let\"; return f; } g()",
        &normal("\"let\""),
    );
    for (source, sloppy_expected, strict_expected) in [
        (
            "{ function f() {} } typeof f",
            "\"function\"",
            "\"undefined\"",
        ),
        (
            "function f() { return \"outer\"; } { function f() { return \"inner\"; } } f()",
            "\"inner\"",
            "\"outer\"",
        ),
        (
            "var f = \"outer\"; { function f() {} } f",
            "object",
            "\"outer\"",
        ),
        ("{ function f() {} } \"f\" in this", "true", "false"),
        (
            "var r; { function f() {} f = 1; r = typeof f; } r + typeof f",
            "\"numberfunction\"",
            "\"numberundefined\"",
        ),
        (
            "var r; { function f() {} globalThis.f = 3; r = typeof f; } r + typeof f",
            "\"functionnumber\"",
            "\"functionnumber\"",
        ),
    ] {
        let (sloppy, strict) = run_both(source);
        assert_eq!(sloppy, normal(sloppy_expected), "sloppy: {source}");
        assert_eq!(strict, normal(strict_expected), "strict: {source}");
    }
}

/// `#sec-blockdeclarationinstantiation`, step 3.d.iv: InstantiateFunctionObject runs at each
/// entry of the Block, so two iterations of a loop body, and two calls of a function whose body
/// holds the Block, give two objects that are not `===`; each closes over its own entry's
/// bindings.
#[test]
fn each_entry_of_a_block_makes_a_new_function_object() {
    for (source, expected) in [
        (
            "var fs = []; for (var i = 0; i < 2; i++) { fs[i] = f; function f() {} } \
             fs[0] !== fs[1] && typeof fs[0] === \"function\" && typeof fs[1] === \"function\"",
            "true",
        ),
        (
            "var fs = []; for (var i = 0; i < 3; i++) { let j = i; fs[i] = f; \
             function f() { return j; } } fs[0]() + \",\" + fs[1]() + \",\" + fs[2]()",
            "\"0,1,2\"",
        ),
        (
            "function g() { { return f; function f() {} } } g() !== g()",
            "true",
        ),
        (
            "var fs = []; for (var i = 0; i < 2; i++) { switch (i) { default: fs[i] = f; \
             function f() {} } } fs[0] !== fs[1]",
            "true",
        ),
    ] {
        both(source, &normal(expected));
    }
}

/// `#sec-switch-statement-runtime-semantics-evaluation`, steps 4 to 6: the CaseBlock is one
/// scope, entered after the discriminant is evaluated, whose functions are made before the first
/// clause's test; every clause sees the same object, a clause before the declaration can call it,
/// and the discriminant still sees the binding around the `switch`.
#[test]
fn a_case_clause_function_is_shared_by_every_clause() {
    for (source, expected) in [
        (
            "var seen = []; switch (1) { case 0: function f() {} case 1: seen.push(f); \
             default: seen.push(f); } seen[0] === seen[1] && typeof seen[0] === \"function\"",
            "true",
        ),
        (
            "var r; switch (0) { case 0: r = later(); break; case 1: \
             function later() { return \"later\"; } } r",
            "\"later\"",
        ),
        (
            "var r; switch (2) { case 0: function f() { return 0; } default: r = f(); } r",
            "0",
        ),
        (
            "let g = \"outer\"; var r = []; switch (typeof g) { case \"string\": \
             r.push(typeof g); function g() {} } r.push(g); r.join()",
            "\"function,outer\"",
        ),
        (
            "var r; switch (1) { case (r = typeof f, 1): function f() {} } r",
            "\"function\"",
        ),
    ] {
        both(source, &normal(expected));
    }
}

/// `#sec-performeval` and `#sec-evaldeclarationinstantiation`: a function of a Block of eval
/// code, direct or indirect, belongs to that Block, never to the record PerformEval makes, so
/// the Block's own binding is the Block's alone, and a `var` of the same name is the whole of
/// what the code outside it sees; a top-level function of eval code stays a `var` declaration
/// of it (decision 3, "Function declarations in a block", item 3): of the caller's variable
/// environment for non-strict direct eval code, of the global object for indirect eval code,
/// and of the eval code's own record for strict eval code. The `var` of a Block function is
/// the one of B.3.2.3 (`#sec-web-compat-evaldeclarationinstantiation`) and exists in non-strict
/// eval code only: a strict caller makes the direct eval code strict, and indirect eval code
/// is non-strict whatever its caller is.
#[test]
fn a_block_function_in_eval_code_belongs_to_its_block() {
    // A direct eval: the caller's strictness decides, so the strict half has no `var`.
    for (source, sloppy, strict) in [
        (
            "eval(\"{ function f() { return 1; } } typeof f\")",
            "\"function\"",
            "\"undefined\"",
        ),
        ("eval(\"{ function f() { return 1; } f(); }\")", "1", "1"),
        (
            "eval(\"{ function f() {} }\"); typeof f",
            "\"function\"",
            "\"undefined\"",
        ),
        (
            "function g() { eval(\"{ function f() {} }\"); return typeof f; } g()",
            "\"function\"",
            "\"undefined\"",
        ),
        (
            "eval(\"let a = 1; switch (a) { case 1: function f() { return a; } } typeof f\")",
            "\"function\"",
            "\"undefined\"",
        ),
        // The Block's binding is the Block's: an assignment to it before the declaration is
        // evaluated is what the `var` takes, one after it is not.
        (
            "eval(\"{ function f() { return 1; } f = 2; f; }\")",
            "2",
            "2",
        ),
        (
            "eval(\"{ function f() { return 1; } f = 2; } typeof f\")",
            "\"function\"",
            "\"undefined\"",
        ),
        (
            "eval(\"{ f = 2; function f() { return 1; } } typeof f\")",
            "\"number\"",
            "\"undefined\"",
        ),
    ] {
        let (sloppy_outcome, strict_outcome) = run_both(source);
        assert_eq!(sloppy_outcome, normal(sloppy), "sloppy: {source}");
        assert_eq!(strict_outcome, normal(strict), "strict: {source}");
    }
    // An indirect eval is non-strict in both halves, and so is its `var`.
    for (source, expected) in [
        (
            "(0, eval)(\"{ function f() {} } typeof f\")",
            "\"function\"",
        ),
        (
            "(0, eval)(\"{ function h() {} }\"); typeof h",
            "\"function\"",
        ),
        ("(0, eval)(\"function top2() { return 3; }\"); top2()", "3"),
        (
            "eval(\"'use strict'; function top3() {} { function inner() {} } \
             typeof top3 + typeof inner\")",
            "\"functionundefined\"",
        ),
    ] {
        both(source, &normal(expected));
    }
    // Non-strict direct eval code adds its top-level function to the caller's variable
    // environment, and a function of its Block a `var` there as well; the strict caller's eval
    // code is strict and keeps both to itself.
    let (sloppy, strict) = run_both(
        "function g() { eval(\"function top() { return 2; } { function inner() {} }\"); \
         return typeof top + typeof inner; } g()",
    );
    assert_eq!(sloppy, normal("\"functionfunction\""));
    assert_eq!(strict, normal("\"undefinedundefined\""));
}

/// The iterations of [`a_block_entered_in_a_loop_ends_at_the_memory_and_the_step_budget`]:
/// 4,000; 50 with the feature `collect-every-safe-point`, where every instruction collects the
/// whole heap, so the loop's cost grows with the square of its length.
const ITERATIONS: u32 = if cfg!(feature = "collect-every-safe-point") {
    50
} else {
    4_000
};

/// A loop of `n` iterations whose body is a Block that declares a function, each object kept in
/// an array (`declared` true), or the same loop whose Block declares nothing and keeps a Number
/// in its place (`declared` false); the script answers the array's length.
fn block_loop(n: u32, declared: bool) -> String {
    let body = if declared {
        "fs[i] = f; function f() { return i; }"
    } else {
        "fs[i] = 0;"
    };
    format!("var fs = []; for (var i = 0; i < {n}; i++) {{ {body} }} fs.length")
}

/// The outcome of `source` in a fresh agent with `limits`, the steps of its entry (read before
/// the outcome is described, which is an entry of its own) and the bytes the agent holds after
/// it, collected.
fn measured(limits: swell::Limits, source: &str) -> (Outcome, u64, u64) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let completion = eval(&mut agent, &realm, source);
    let steps = agent.last_entry_steps().unwrap();
    let outcome = describe(&mut agent, &realm, completion);
    agent.collect().unwrap();
    (outcome, steps, agent.heap_bytes().unwrap())
}

/// Decision 3, "Function declarations in a block", item 5: each function object a Block makes
/// is the closure instruction's allocation and step, at each entry. A loop of [`ITERATIONS`]
/// whose Block makes a function it keeps spends a step and holds more than 32 bytes an
/// iteration beyond the same loop whose Block declares nothing and keeps a Number. Each budget
/// is the reading of the loop of none of those iterations, measured on an agent with the test
/// limits, plus a room of half what the loop of [`ITERATIONS`] added to it: the loop then ends
/// in `Terminated(StepBudget)` and in `Terminated(MemoryBudget)`, never in a hang, while the
/// loop of none completes under the same budget.
#[test]
fn a_block_entered_in_a_loop_ends_at_the_memory_and_the_step_budget() {
    let n = u64::from(ITERATIONS);
    let count = normal(&ITERATIONS.to_string());
    let (none_outcome, none_steps, none_bytes) = measured(limits(), &block_loop(0, true));
    let (kept_outcome, kept_steps, kept_bytes) = measured(limits(), &block_loop(ITERATIONS, true));
    let (plain_outcome, plain_steps, plain_bytes) =
        measured(limits(), &block_loop(ITERATIONS, false));
    assert_eq!(none_outcome, normal("0"));
    assert_eq!(kept_outcome, count);
    assert_eq!(plain_outcome, count);
    println!(
        "n {n}: none {none_steps} steps {none_bytes} bytes; kept {kept_steps} steps \
         {kept_bytes} bytes; a Number kept {plain_steps} steps {plain_bytes} bytes"
    );
    assert!(
        kept_steps >= plain_steps + n,
        "{kept_steps} steps against {plain_steps}"
    );
    assert!(
        kept_bytes > plain_bytes + n * 32,
        "{kept_bytes} bytes against {plain_bytes}"
    );

    let step_room = (kept_steps - none_steps) / 2;
    let mut stepped = limits();
    stepped.steps_per_entry = none_steps + step_room;
    println!("step budget {} (room {step_room})", stepped.steps_per_entry);
    assert_eq!(
        run(stepped, &block_loop(ITERATIONS, true)),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(run(stepped, &block_loop(0, true)), normal("0"));

    let memory_room = (kept_bytes - none_bytes) / 2;
    let mut bounded = limits();
    bounded.memory_bytes = none_bytes + memory_room;
    println!(
        "memory budget {} (room {memory_room})",
        bounded.memory_bytes
    );
    assert_eq!(
        run(bounded, &block_loop(ITERATIONS, true)),
        Outcome::Terminated(Termination::MemoryBudget)
    );
    assert_eq!(run(bounded, &block_loop(0, true)), normal("0"));
}

/// A ledger with no bound that reads what it holds and its high-water mark.
#[derive(Default)]
struct HighWater {
    held: usize,
    high: usize,
}

impl swell_syntax::Ledger for HighWater {
    fn charge(&mut self, bytes: usize) -> Result<(), swell_syntax::Stop> {
        self.held += bytes;
        self.high = self.high.max(self.held);
        Ok(())
    }

    fn credit(&mut self, bytes: usize) {
        self.held -= bytes;
    }

    fn poll(&mut self) -> Result<(), swell_syntax::Stop> {
        Ok(())
    }
}

/// The frontend's ledger over the parse and compile of `text`: when the parse returns the
/// ledger holds exactly what the tree holds by capacity, and while the compile step runs its
/// high-water mark covers the tree and the code, after which it holds exactly both.
fn charged_as_read(text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut ledger = HighWater::default();
    let options = swell_syntax::ParseOptions { max_nesting: 100 };
    let Ok(tree) = swell_syntax::parse_script_with(&units, options, &mut ledger) else {
        panic!("the source did not parse");
    };
    assert_eq!(ledger.held, tree.capacity_bytes(), "held after the parse");
    assert_eq!(tree.charged, tree.capacity_bytes());
    ledger.high = ledger.held;
    let Ok(code) = swell_compiler::compile_script_with(&tree, &mut ledger) else {
        panic!("the source did not compile");
    };
    let held = tree.charged + code.charged;
    println!(
        "tree {} code {} high-water {}",
        tree.charged, code.charged, ledger.high
    );
    assert_eq!(code.charged, code.capacity_bytes());
    assert!(
        ledger.high >= held,
        "high-water {} below {held}",
        ledger.high
    );
    assert_eq!(ledger.held, held, "the compile step credited its scratch");
}

/// The declarations of [`many_block_functions_are_charged_as_they_are_read`]: 10,000, the full
/// count, in the lane `slow` (`SWELL_FULL_COUNTS=1`); 1,000 in the gate, in either mode. With
/// 10,000 the test took 6.8 s to 28.2 s with the feature `collect-every-safe-point` at a load
/// of 105 to 120 on 20 cores (cargo-nextest), and 1.52 CPU seconds alone in the default mode,
/// the costliest test of the gate's step `test` (measured on 2026-11-23). The test runs no
/// script, so the feature changes nothing it checks; 1,000 declarations still grow every list
/// of the parse and the compile step past its first capacity many times over, and each
/// assertion compares the ledger with what the lists hold at that size (a list that grew
/// uncharged leaves the ledger below it at any size).
fn declarations() -> usize {
    if std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1") {
        10_000
    } else {
        1_000
    }
}

/// The frontend's ledger over a script of [`declarations`] Blocks that each declare a
/// function, one Block that declares as many, and a `switch` of as many clauses that each
/// declare one: the tree, the early errors' frames, the scope records of the resolver and the
/// code that makes each function at the entry of its scope are charged as they grow.
#[test]
fn many_block_functions_are_charged_as_they_are_read() {
    let n = declarations();
    let blocks: Vec<String> = (0..n)
        .map(|i| format!("{{ function f{i}() {{ return {i}; }} }}"))
        .collect();
    let functions: Vec<String> = (0..n).map(|i| format!("function f{i}() {{}}")).collect();
    let clauses: Vec<String> = (0..n)
        .map(|i| format!("case {i}: function f{i}() {{ return f{i}; }}"))
        .collect();
    charged_as_read(&blocks.join("\n"));
    charged_as_read(&format!("{{ {} }}", functions.join(" ")));
    charged_as_read(&format!("switch (x) {{ {} }}", clauses.join(" ")));
}

/// Annex B.3.1 (`#sec-labelled-function-declarations`), non-strict code: a labelled function
/// declaration is the declaration of its level, so it is hoisted to the top of that level: of a
/// function body, of a block and of a script. In strict code it is a `SyntaxError`.
#[test]
fn a_labelled_function_declaration_is_hoisted_to_the_top_of_its_level() {
    for (source, expected) in [
        (
            "function t() { return f(); L: function f() { return 1; } } t()",
            "1",
        ),
        (
            "function t() { return f(); L: M: function f() { return 2; } } t()",
            "2",
        ),
        ("var r; { r = f(); L: function f() { return 3; } } r", "3"),
        ("var r = f(); L: function f() { return 4; } r", "4"),
        (
            "var r = typeof f; { L: function f() {} } r",
            "\"undefined\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
    let (_, strict) = run_both("L: function f() {}");
    assert_eq!(
        strict,
        Outcome::Errors(vec![
            "labelled function declaration in strict mode code (2:4)".to_string()
        ]),
    );
}

/// Completion values (`#sec-function-definitions-runtime-semantics-evaluation`,
/// `#sec-labelled-statements-runtime-semantics-labelledevaluation`): a function declaration, in an
/// `if` clause or labelled, has an empty completion, so a labelled one leaves the value of the
/// statement before it, and an `if` turns the empty completion of its clause into `undefined`.
#[test]
fn the_completion_value_of_an_if_clause_function_and_of_a_labelled_one() {
    for (source, expected) in [
        ("eval(\"1; if (true) function f() {}\")", "undefined"),
        ("eval(\"1; if (false) function f() {}\")", "undefined"),
        (
            "eval(\"1; if (false) ; else function f() {}\")",
            "undefined",
        ),
        ("eval(\"1; L: function f() {}\")", "1"),
        ("eval(\"1; L: M: function f() {}\")", "1"),
        ("eval(\"1; { function f() {} }\")", "1"),
        ("eval(\"1; L: { function f() {} }\")", "1"),
        ("eval(\"L: function f() {}\")", "undefined"),
        ("eval(\"2; do 3; while (false); L: function f() {}\")", "3"),
        ("1; if (true) function f() {}", "undefined"),
        ("1; L: function f() {}", "1"),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// The function of an `if` clause and of a label runs as any function of its level: a new
/// function object for each entry of its block, its own `toString`, a body that closes over the
/// block, and the same through `eval` and `Function`. In a script the function of an `if` clause
/// is a block function of the script, so `typeof f` after the clause is `"function"` (B.3.2.2).
/// A duplicate label and a labelled
/// function as the body of a loop are `SyntaxError`s through `eval` too.
#[test]
fn the_function_of_an_if_clause_and_of_a_label_runs_as_a_function_of_its_level() {
    for (source, expected) in [
        (
            "var r; if (true) function f() { return 1 } else function f() { return 2 } r = 7; r",
            "7",
        ),
        (
            "var r = 0; { let x = 5; if (true) function f() { return x } r = typeof f; } r",
            "\"function\"",
        ),
        (
            "L: function f() { return 1; } f.toString()",
            "\"function f() { return 1; }\"",
        ),
        ("L: M: function f() { return 1; } f()", "1"),
        (
            "var r = []; { L: function f() { r.push(1); } f(); f(); } r.length",
            "2",
        ),
        (
            "var r = 0; for (var i = 0; i < 3; i++) { L: function f() { r++; } f(); } r",
            "3",
        ),
        (
            "var a = []; for (var i = 0; i < 2; i++) { L: function f() {} a.push(f); } a[0] === a[1]",
            "false",
        ),
        (
            "Function(\"L: function f() { return 4 } return f()\")()",
            "4",
        ),
        ("eval(\"L: function f() { return 5 } f()\")", "5"),
        ("eval(\"if (true) function f() { return 6 }; 8\")", "8"),
        (
            "var r; try { eval(\"L: function f() {} L: { L: function g() {} }\"); r = 'no' } catch (e) { r = e.name } r",
            "\"SyntaxError\"",
        ),
        (
            "var r; try { eval(\"while (0) L: function f() {}\"); r = 'no' } catch (e) { r = e.name } r",
            "\"SyntaxError\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// B.3.2.1 (`#sec-web-compat-functiondeclarationinstantiation`), function code: a function
/// declaration of a Block in non-strict code that a `var` of its name would allow gets a `var`
/// binding of the function, `undefined` until the declaration is evaluated; when the
/// declaration is evaluated the value of the Block's binding is copied to it. The copy is the
/// binding's value at that place (an assignment to the Block's binding before it is copied, one
/// after it is not), reaches the `var` through a closure that holds it and past a `catch`
/// parameter of the same name, and is made for a function in a `switch` and in a nested Block.
#[test]
fn a_non_strict_block_function_is_assigned_to_the_var_when_its_declaration_is_evaluated() {
    for (source, expected) in [
        (
            "function g() { var peek = function() { return typeof f; }; var r = [peek()]; \
             { r.push(peek()); function f() {} r.push(peek()); } r.push(peek()); \
             return r.join(); } g()",
            "\"undefined,undefined,function,function\"",
        ),
        (
            "function g() { var inner; { function f() {} inner = f; } return inner === f; } g()",
            "true",
        ),
        (
            "function g() { { function f() {} f = 1; } return typeof f; } g()",
            "\"function\"",
        ),
        (
            "function g() { { f = 1; function f() {} } return typeof f; } g()",
            "\"number\"",
        ),
        (
            "function g() { var get = function() { return f; }; { function f() { return 4; } } \
             return get()(); } g()",
            "4",
        ),
        (
            "function g() { { let x = 1; { function f() { return x; } } } return f(); } g()",
            "1",
        ),
        (
            "function g() { var seen; try { throw 1; } catch (f) { { function f() {} } seen = f; } \
             return seen + \",\" + typeof f; } g()",
            "\"1,function\"",
        ),
        (
            "function g() { switch (0) { case 0: function f() { return 5; } } return f(); } g()",
            "5",
        ),
        (
            "function g() { if (true) function f() { return 6; } return f(); } g()",
            "6",
        ),
        (
            "function g() { var f = 7; { function f() {} } return typeof f; } g()",
            "\"function\"",
        ),
        (
            "function g(a = 1) { { function f() { return a; } } return f(); } g()",
            "1",
        ),
        (
            "var g = () => { { function f() { return 8; } } return f(); }; g()",
            "8",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// The static half of B.3.2.1's test: a function of a Block gets no `var` binding when a `var`
/// of its name would be an early error or the name is a parameter or `arguments`, so the name
/// outside the Block is the parameter, the `let` of an enclosing Block, the arguments object or
/// nothing (a `catch` parameter that is a pattern, a `for` head with `let`).
#[test]
fn a_block_function_does_not_hoist_over_a_parameter_a_let_an_arguments_or_a_pattern_catch() {
    for (source, expected) in [
        ("function g(f) { { function f() {} } return f; } g(5)", "5"),
        (
            "function g([f]) { { function f() {} } return f; } g([6])",
            "6",
        ),
        (
            "function g() { let f = 7; { function f() {} } return f; } g()",
            "7",
        ),
        (
            "function g() { { let f = 8; { function f() {} } } return typeof f; } g()",
            "\"undefined\"",
        ),
        (
            "function g() { { function arguments() {} } return typeof arguments; } g()",
            "\"object\"",
        ),
        (
            "function g() { try { throw {}; } catch ({ f }) { { function f() {} } } \
             return typeof f; } g()",
            "\"undefined\"",
        ),
        (
            "function g() { for (let f = 0; f < 1; f++) { function f() {} } return typeof f; } g()",
            "\"undefined\"",
        ),
        (
            "function g() { for (const f of [1]) { { function f() {} } } return typeof f; } g()",
            "\"undefined\"",
        ),
        (
            "function g() { { function f() {} function* h() {} } return typeof f + typeof h; } g()",
            "\"functionundefined\"",
        ),
        (
            "function g() { { async function f() {} } return typeof f; } g()",
            "\"undefined\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// B.3.2.4 (`#sec-block-level-function-declarations-web-legacy-compatibility-semantics`): in
/// non-strict code a Block or a `case` block may declare a function of one name more than once
/// when every declaration of the name there is a plain function declaration, and the last one
/// is the Block's binding; in strict code, and with a `var`, a `let`, a class, a generator or an
/// `async` function of the name, it stays a `SyntaxError`.
#[test]
fn a_block_may_declare_a_function_twice_in_non_strict_code_and_the_last_wins() {
    let errors = |source: &str| matches!(run(limits(), source), Outcome::Errors(_));
    for (source, expected) in [
        (
            "var r; { function f() { return 1; } function f() { return 2; } r = f(); } r",
            "2",
        ),
        (
            "function g() { { function f() { return 1; } function f() { return 2; } \
             return f(); } } g()",
            "2",
        ),
        (
            "function g() { { function f() { return 1; } function f() { return 2; } } \
             return f(); } g()",
            "2",
        ),
        (
            "var r; switch (0) { case 0: function f() { return 1; } r = f(); break; \
             case 1: function f() { return 2; } } r",
            "2",
        ),
        (
            "function g() { switch (1) { case 0: function f() { return 1; } default: \
             function f() { return 2; } } return f(); } g()",
            "2",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
    for source in [
        "{ function f() {} function f() {} }",
        "switch (0) { case 0: function f() {} default: function f() {} }",
        "function g() { { function f() {} function f() {} } }",
    ] {
        let (sloppy, strict) = run_both(source);
        assert!(
            matches!(sloppy, Outcome::Normal(_)) && matches!(strict, Outcome::Errors(_)),
            "{source}: {sloppy:?}, {strict:?}"
        );
    }
    for source in [
        "{ function f() {} var f; }",
        "{ var f; function f() {} }",
        "{ function f() {} let f; }",
        "{ function f() {} class f {} }",
        "{ function f() {} function* f() {} }",
        "{ function* f() {} function f() {} }",
        "{ function f() {} async function f() {} }",
        "switch (0) { case 0: function f() {} default: let f; }",
        "function g() { { function f() {} var f; } }",
    ] {
        assert!(errors(source), "{source}");
        assert!(errors(&format!("\"use strict\";\n{source}")), "{source}");
    }
}

// story:annexb-eval-code-hoisting: B.3.2.3, the `var` of a Block function in non-strict eval code.

/// B.3.2.3 (`#sec-web-compat-evaldeclarationinstantiation`) and B.3.4: the binding a Block
/// function of non-strict eval code gets is created by CreateGlobalVarBinding(F, true) or as a
/// deletable binding of the caller's record, so `delete` removes it and the name is gone; and
/// the record of a `catch` clause is not in the way: a `catch` parameter of the same name
/// keeps its own value inside the clause, and the `var` is the function's, seen after the
/// clause.
#[test]
fn an_eval_block_function_var_is_deletable_and_a_catch_parameter_does_not_stop_it() {
    for (source, expected) in [
        (
            "eval(\"{ function f() {} }\"); var before = typeof f; \
             var deleted = delete f; before + \",\" + deleted + \",\" + typeof f",
            "\"function,true,undefined\"",
        ),
        (
            "(0, eval)(\"{ function f() {} }\"); var before = typeof f; \
             var deleted = delete f; before + \",\" + deleted + \",\" + typeof f",
            "\"function,true,undefined\"",
        ),
        (
            "function g() { eval(\"{ function f() {} }\"); var before = typeof f; \
             var deleted = delete f; return before + \",\" + deleted + \",\" + typeof f; } g()",
            "\"function,true,undefined\"",
        ),
        (
            "function g() { var seen; try { throw 1; } catch (f) { \
             eval(\"{ function f() {} }\"); seen = f; } return seen + \",\" + typeof f; } g()",
            "\"1,function\"",
        ),
        (
            "var seen; try { throw 1; } catch (f) { eval(\"{ function f() {} }\"); seen = f; } \
             seen + \",\" + typeof f",
            "\"1,function\"",
        ),
        (
            "function g() { try { throw 1; } catch (f) { eval(\"{ function f() {} }\"); } \
             var deleted = delete f; return deleted + \",\" + typeof f; } g()",
            "\"true,undefined\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// B.3.2.3, the walk from the eval code's LexicalEnvironment to its VariableEnvironment: a
/// binding of any record between them (a caller's `let`, a Block function of the caller, the
/// parameters of an eval code that stands in a parameter initializer, whose record lies
/// inside the VariableEnvironment) makes `bindingExists` true, so the Block function of the
/// eval code gets no `var` and its Block binding is all there is, and throws nothing; the
/// global environment's `let` of the name does the same. An Object Environment Record of a
/// `with` statement is passed over, and a simple parameter lives in the VariableEnvironment,
/// which the walk does not reach: the `var` is that binding, so the parameter is the function
/// afterwards. The body of a function with parameter expressions has a VariableEnvironment of
/// its own, outside which the parameters lie: the walk of an eval code in that body ends
/// there and the `var` shadows the parameter.
#[test]
fn a_block_function_in_eval_code_does_not_hoist_over_a_caller_let_or_a_separate_parameter_record() {
    for (source, expected) in [
        (
            "function g() { let f = 1; eval(\"{ function f() { return 2; } }\"); \
             return typeof f; } g()",
            "\"number\"",
        ),
        (
            "function g() { { let f = 1; eval(\"{ function f() { return 2; } }\"); } \
             return typeof f; } g()",
            "\"undefined\"",
        ),
        (
            "let f = 1; eval(\"{ function f() { return 2; } }\"); typeof f",
            "\"number\"",
        ),
        (
            "let f = 1; (0, eval)(\"{ function f() { return 2; } f(); }\")",
            "2",
        ),
        (
            "let f = 1; eval(\"{ function f() { return 2; } }\"); \
             typeof this.f + (\"f\" in this)",
            "\"undefinedfalse\"",
        ),
        // A name the eval code declares itself gets no binding of this step, and its Block
        // function still copies to the one steps 17 and 18 make.
        (
            "function g() { eval(\"function f() { return 1; } { function f() { return 2; } }\"); \
             return f(); } g()",
            "2",
        ),
        (
            "eval(\"var f = 1; { function f() { return 2; } } typeof f\")",
            "\"function\"",
        ),
        (
            "function g() { { function f() { return 1; } \
             eval(\"{ function f() { return 2; } }\"); } return f(); } g()",
            "1",
        ),
        (
            "function g(f = 1, a = eval(\"{ function f() { return 2; } f(); }\")) { \
             return a + \",\" + f; } g()",
            "\"2,1\"",
        ),
        (
            "function g(f = 1, a = eval(\"{ function f() { return 2; } } typeof f\")) { \
             return a + \",\" + f; } g()",
            "\"number,1\"",
        ),
        (
            "function g(a = eval(\"0\"), f = 1) { eval(\"{ function f() { return 2; } }\"); \
             return typeof f; } g()",
            "\"function\"",
        ),
        (
            "function g() { with ({ f: 1 }) { eval(\"{ function f() { return 2; } }\"); } \
             return typeof f; } g()",
            "\"function\"",
        ),
        (
            "var o = { f: 1 }; with (o) { eval(\"{ function f() { return 2; } }\"); } \
             typeof f + o.f",
            "\"function1\"",
        ),
        (
            "function g(f) { eval(\"{ function f() { return 2; } }\"); return typeof f; } g(1)",
            "\"function\"",
        ),
        (
            "function g() { var f = 1; eval(\"{ function f() { return 2; } }\"); \
             return typeof f; } g()",
            "\"function\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
}

/// The Block functions of [`many_eval_block_functions_are_charged_a_step_each`]: 1,000 in the
/// gate; 100 with the feature `collect-every-safe-point`, where each step may collect.
const EVAL_BLOCKS: u32 = if cfg!(feature = "collect-every-safe-point") {
    100
} else {
    1_000
};

/// The declaration of a Block of [`many_eval_block_functions_are_charged_a_step_each`]: a
/// function, which gets a `var`, or a generator (the same 14 characters), which is no
/// candidate of B.3.2.3, so that two sources differ in nothing but whether their Blocks get
/// a `var`.
fn eval_declaration(hoisting: bool) -> &'static str {
    if hoisting {
        "function f(){}"
    } else {
        "function*f(){}"
    }
}

/// A script whose direct eval code holds [`EVAL_BLOCKS`] Blocks that declare `f` under an `if`
/// that is never taken, so that no Block runs and the instructions are the same with or
/// without a `var`.
fn eval_of_blocks(hoisting: bool) -> String {
    let block = format!("if(gone){{{}}}", eval_declaration(hoisting));
    format!(
        "var gone = 0; eval(\"{}\")",
        block.repeat(EVAL_BLOCKS as usize)
    )
}

/// A script whose direct eval code holds one such Block and stands in `depth` nested `with`
/// statements, whose records its walk passes over.
fn eval_under_withs(depth: u32, hoisting: bool) -> String {
    let open = "with(o){".repeat(depth as usize);
    let close = "}".repeat(depth as usize);
    format!(
        "var gone = 0; var o = {{}}; {open}eval(\"if(gone){{{}}}\"){close}",
        eval_declaration(hoisting)
    )
}

/// B.3.2.3 and decision 3, "Function declarations in a block", item 5: EvalDeclarationInstantiation
/// charges a step for each Block function it considers and a step for each record its walk
/// visits. An eval of [`EVAL_BLOCKS`] Blocks spends at least that many steps more than the
/// same eval code whose Blocks declare generators (no `var`), and a budget of half that room
/// ends the first in `Terminated(StepBudget)` while the second completes; an eval of one Block
/// under 50 `with` records spends at least 51 more.
#[test]
fn many_eval_block_functions_are_charged_a_step_each() {
    let n = u64::from(EVAL_BLOCKS);
    let (plain_outcome, plain_steps, _) = measured(limits(), &eval_of_blocks(false));
    let (hoisted_outcome, hoisted_steps, _) = measured(limits(), &eval_of_blocks(true));
    assert_eq!(plain_outcome, normal("undefined"));
    assert_eq!(hoisted_outcome, normal("undefined"));
    println!("{n} blocks: no var {plain_steps} steps; with a var {hoisted_steps} steps");
    assert!(
        hoisted_steps >= plain_steps + n,
        "{hoisted_steps} steps against {plain_steps}"
    );
    let mut stepped = limits();
    stepped.steps_per_entry = plain_steps + n / 2;
    assert_eq!(
        run(stepped, &eval_of_blocks(true)),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(run(stepped, &eval_of_blocks(false)), normal("undefined"));

    let (_, plain_steps, _) = measured(limits(), &eval_under_withs(50, false));
    let (hoisted_outcome, hoisted_steps, _) = measured(limits(), &eval_under_withs(50, true));
    assert_eq!(hoisted_outcome, normal("undefined"));
    println!("50 records: no var {plain_steps} steps; with a var {hoisted_steps} steps");
    assert!(
        hoisted_steps >= plain_steps + 51,
        "{hoisted_steps} steps against {plain_steps}"
    );
}

// story:annexb-eval-code-hoisting, the cases of its adversary pass: each step of B.3.2.3 in
// function, script and eval code, the order of the calls on the global object, the accounting
// when the hoisting ends early.

/// Each `(source, expected)`: the script answers the String `expected`; every mismatch is
/// listed, not only the first.
fn table_of_answers(cases: &[(&str, &str)]) {
    let mut bad = String::new();
    for (source, expected) in cases {
        let got = run(limits(), source);
        let want = normal(&format!("\"{expected}\""));
        if got != want {
            bad.push_str(&format!(
                "\n  source: {source}\n    want: {want:?}\n     got: {got:?}"
            ));
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

/// B.3.2.3 in function code, a direct and an indirect eval.
#[test]
fn function_code_answers() {
    table_of_answers(&[
        (
            r#"function g(){ var b = typeof f; eval("{ function f(){} }"); return b + ',' + typeof f } g()"#,
            "undefined,function",
        ),
        (
            r#"function g(){ eval("{ function f(){} }"); var d = delete f; var e; try { f; e = 'none' } catch (x) { e = x.name } return d + ',' + e } g()"#,
            "true,ReferenceError",
        ),
        (
            r#"function g(){ eval("if (0) { function f(){} }"); var r; try { r = typeof f; f; r += ',bound' } catch (x) { r += ',' + x.name } return r } g()"#,
            "undefined,bound",
        ),
        (
            r#"function g(){ return eval("var r; try { f; r = 'bound' } catch (e) { r = e.name } { function f(){} } r") } g()"#,
            "bound",
        ),
        (
            r#"function g(){ var f = 1; eval("var before = f; { function f(){ return 2 } }"); return before + ',' + typeof f } g()"#,
            "1,function",
        ),
        (
            r#"function g(f){ var b = f; eval("{ function f(){} }"); return b + ',' + typeof f } g(7)"#,
            "7,function",
        ),
        (
            r#"function g(){ eval("{ function arguments(){} }"); return typeof arguments } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("var f; { function f(){ return 2 } }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("function f(){ return 1 } { function f(){ return 2 } }"); return '' + f() } g()"#,
            "2",
        ),
        (
            r#"function g(){ eval("{ function f(){ return 1 } } { function f(){ return 2 } }"); return '' + f() } g()"#,
            "2",
        ),
        (
            r#"function g(){ eval("{ function f(){ return 1 } { function f(){ return 2 } } }"); return '' + f() } g()"#,
            "1",
        ),
        (
            r#"function g(){ eval("'use strict'; { function f(){} }"); return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ 'use strict'; eval("{ function f(){} }"); return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"new Function("eval('{ function f() {} }'); return typeof f")()"#,
            "function",
        ),
        (
            r#"function g(){ var f = 5; (0, eval)("{ function f(){} }"); return f + ',' + typeof globalThis.f } g()"#,
            "5,function",
        ),
        (
            r#"function* g(){ eval("{ function f(){} }"); yield typeof f } g().next().value"#,
            "function",
        ),
        (
            r#"function* g(a = 1){ eval("{ function f(){} }"); yield typeof f } g().next().value"#,
            "function",
        ),
        (
            r#"var r; (async function(){ eval("{ function f(){} }"); r = typeof f })(); r"#,
            "function",
        ),
        (
            r#"var o = { m(){ eval("{ function f(){} }"); return typeof f } }; o.m()"#,
            "function",
        ),
        (
            r#"class C { m(){ eval("{ function f(){} }"); return typeof f } } new C().m()"#,
            "undefined",
        ),
        (
            r#"class C { x = eval("{ function f(){} } typeof f") } new C().x"#,
            "undefined",
        ),
        (
            r#"var r; class C { static { eval("{ function f(){} }"); r = typeof f } } r"#,
            "undefined",
        ),
        (
            r#"function g(){ eval("eval('{ function f(){} }')"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("let f = 1; eval('{ function f(){} }')"); return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ eval("if (1) function f(){ return 1 }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("switch (1) { case 1: function f(){} }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("switch (0) { case 1: function f(){} }"); var r; try { f; r = 'bound' } catch (e) { r = e.name } return r + typeof f } g()"#,
            "boundundefined",
        ),
        (
            r#"function g(){ eval("{ function f(){ return 1 } } var f;"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("let f = 1; { function f(){} }"); return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"var h = function f(a){ if (a) return 'self'; eval("{ function f(a){ return 'inner' } }"); return f(1) }; h()"#,
            "inner",
        ),
    ]);
}

/// A binding the function already has is not made again, so it keeps its own kind: a
/// parameter or a `var` of a function is not deletable. A binding an earlier eval added is not
/// added twice either: `Agent::add_binding` appends without looking, so a second entry would
/// stay behind the first, and the name would still resolve after its `delete`.
#[test]
fn an_existing_binding_is_not_made_deletable() {
    table_of_answers(&[
        (
            r#"function g(){ eval("var f = 1"); eval("{ function f(){} }"); var d = delete f; var e; try { f; e = 'bound' } catch (x) { e = x.name } return d + ',' + e } g()"#,
            "true,ReferenceError",
        ),
        (
            r#"function g(){ eval("var f = 1"); eval("{ function f(){} }"); eval("{ function f(){} }"); var d = delete f; var e; try { f; e = 'bound' } catch (x) { e = x.name } return d + ',' + e } g()"#,
            "true,ReferenceError",
        ),
        (
            r#"function g(f){ eval("{ function f(){} }"); return delete f + ',' + typeof f } g(1)"#,
            "false,function",
        ),
        (
            r#"function g(){ var f; eval("{ function f(){} }"); return delete f + ',' + typeof f } g()"#,
            "false,function",
        ),
        (
            r#"function g(){ eval("var f; { function f(){} }"); return delete f + ',' + typeof f } g()"#,
            "true,undefined",
        ),
        (
            r#"function g(){ eval("function f(){} { function f(){} }"); return delete f + ',' + typeof f } g()"#,
            "true,undefined",
        ),
    ]);
}

/// B.3.2.3 at the top of a script: the global environment.
#[test]
fn global_code_answers() {
    table_of_answers(&[
        (
            r#"eval("{ function f(){} }"); var d = Object.getOwnPropertyDescriptor(globalThis, 'f'); [d.writable, d.enumerable, d.configurable, typeof d.value].join()"#,
            "true,true,true,function",
        ),
        (
            r#"let f = 1; eval("{ function f(){} }"); typeof f + ',' + ('f' in globalThis)"#,
            "number,false",
        ),
        (
            r#"const f = 1; eval("{ function f(){} }"); typeof f + ',' + ('f' in globalThis)"#,
            "number,false",
        ),
        (
            r#"class f {} eval("{ function f(){} }"); String(f).slice(0, 5) + ',' + ('f' in globalThis)"#,
            "class,false",
        ),
        (
            r#"Object.preventExtensions(globalThis); eval("{ function f(){} }"); typeof f + ',' + ('f' in globalThis)"#,
            "undefined,false",
        ),
        (
            r#"Object.defineProperty(globalThis, 'f', { value: 1, writable: true, enumerable: false, configurable: false }); eval("{ function f(){} }"); typeof f + ',' + Object.getOwnPropertyDescriptor(globalThis, 'f').enumerable"#,
            "function,false",
        ),
        (
            r#"Object.defineProperty(globalThis, 'f', { value: 1, writable: false, enumerable: false, configurable: false }); eval("{ function f(){} }"); typeof f"#,
            "number",
        ),
        (
            r#"Object.defineProperty(globalThis, 'f', { get(){ return 3 }, configurable: true, enumerable: true }); eval("{ function f(){} }"); typeof f"#,
            "number",
        ),
        (
            r#"Object.prototype.f = 1; eval("{ function f(){} }"); var d = Object.getOwnPropertyDescriptor(globalThis, 'f'); typeof d + ',' + typeof f"#,
            "object,function",
        ),
        (r#"(0, eval)("{ function f(){} }"); typeof f"#, "function"),
        (
            r#"let f = 1; (0, eval)("{ function f(){} }"); typeof f + ',' + ('f' in globalThis)"#,
            "number,false",
        ),
        (
            r#"{ let f = 1; eval("{ function f(){} }"); } typeof f"#,
            "undefined",
        ),
        (
            r#"{ class f {} eval("{ function f(){} }"); } typeof f"#,
            "undefined",
        ),
        (
            r#"var f = 1; eval("{ function f(){ return 2 } }"); typeof f"#,
            "function",
        ),
        (
            r#"eval("var f; { function f(){} }"); typeof f + ',' + delete globalThis.f"#,
            "function,true",
        ),
        (
            r#"eval("{ function f(){} }"); typeof f + ',' + delete globalThis.f + ',' + typeof f"#,
            "function,true,undefined",
        ),
    ]);
}

/// The Catch clause of B.3.2.3 is any record of a Catch clause ("If thisEnv is not the
/// Environment Record for a Catch clause"), a pattern parameter included, in the walk of
/// B.3.2.3 and in step 3 of EvalDeclarationInstantiation alike. A `let` of a Block inside the
/// clause is not that record and still stops the hoisting and still conflicts with a `var`.
#[test]
fn pattern_catch_parameters_are_passed_over() {
    table_of_answers(&[
        (
            r#"try { throw { f: 1 } } catch ({ f }) { eval("{ function f(){} }"); } typeof f"#,
            "function",
        ),
        (
            r#"try { throw [1] } catch ([f]) { eval("{ function f(){} }"); } typeof f"#,
            "function",
        ),
        (
            r#"function g(){ try { throw { f: 1 } } catch ({ f }) { eval("{ function f(){} }"); } return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ try { throw [1] } catch ([f]) { eval("{ function f(){} }"); } return typeof f } g()"#,
            "function",
        ),
        // The eval's `var` of a name the pattern binds is no conflict (step 3 passes over the
        // record of a Catch clause too) and is made in the VariableEnvironment; the assignment
        // of its initializer reaches the catch parameter, as for a parameter that is a name.
        (
            r#"try { throw { f: 1 } } catch ({ f }) { eval("var f"); } String('f' in globalThis)"#,
            "true",
        ),
        (
            r#"try { throw [1] } catch ([f]) { eval("var f"); } String('f' in globalThis)"#,
            "true",
        ),
        (
            r#"function g(){ var r; try { throw { f: 1 } } catch ({ f }) { eval("var f = 7"); r = f } return r + ',' + typeof f } g()"#,
            "7,undefined",
        ),
        (
            r#"function g(){ var r; try { throw { f: 1 } } catch (f) { eval("var f = 7"); r = f } return r + ',' + typeof f } g()"#,
            "7,undefined",
        ),
        // A `let` of the eval code, or a Block of the catch clause with a `let` of its own, is
        // another matter: the first is the eval's own record, the second stops the walk.
        (
            r#"function g(){ var r; try { throw { f: 1 } } catch ({ f }) { r = eval("let f = 2; typeof f") } return r + typeof f } g()"#,
            "numberundefined",
        ),
        (
            r#"function g(){ try { throw { f: 1 } } catch ({ f }) { { let f = 2; eval("{ function f(){} }"); } } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ var r; try { throw { f: 1 } } catch ({ f }) { { let f = 2; try { eval("var f") } catch (e) { r = e.name } } } return r } g()"#,
            "SyntaxError",
        ),
        (
            r#"var r; try { throw { f: 1 } } catch ({ f }) { { let f = 2; try { eval("var f") } catch (e) { r = e.name } } } r"#,
            "SyntaxError",
        ),
        // The eval code of a default value of the pattern runs while the record holds `f`
        // uninitialized; the record is still the Catch clause's.
        (
            r#"function g(){ try { throw {} } catch ({ f = eval("{ function f(){} } 1") }) { } return typeof f } g()"#,
            "function",
        ),
        (
            r#"try { throw {} } catch ({ f = eval("{ function f(){} } 1") }) { } typeof f"#,
            "function",
        ),
    ]);
}

/// The walk of B.3.2.3: records between the eval code and its VariableEnvironment.
#[test]
fn walk_answers() {
    table_of_answers(&[
        (
            r#"function g(){ { let f = 1; eval("{ function f(){} }"); } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ { const f = 1; eval("{ function f(){} }"); } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ { class f {} eval("{ function f(){} }"); } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ let f = 1; eval("{ function f(){} }"); return typeof f } g()"#,
            "number",
        ),
        (
            r#"function g(){ const f = 1; eval("{ function f(){} }"); return typeof f } g()"#,
            "number",
        ),
        (
            r#"function g(){ class f {} eval("{ function f(){} }"); return String(f).slice(0, 5) } g()"#,
            "class",
        ),
        (
            r#"function g(){ var r; for (let f = 0; f < 1; f++) { eval("{ function f(){} }"); r = typeof f } return r + ',' + typeof f } g()"#,
            "number,undefined",
        ),
        (
            r#"function g(){ var r; for (const f of [5]) { eval("{ function f(){} }"); r = typeof f } return r + ',' + typeof f } g()"#,
            "number,undefined",
        ),
        (
            r#"function g(){ var r; for (let f in { a: 1 }) { eval("{ function f(){} }"); r = typeof f } return r + ',' + typeof f } g()"#,
            "string,undefined",
        ),
        (
            r#"function g(){ switch (1) { case 1: let f = 1; eval("{ function f(){} }"); } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ with ({ f: 1 }) { eval("{ function f(){ return 2 } }"); } return typeof f } g()"#,
            "function",
        ),
        (
            r#"var o = { f: 1 }; function g(){ with (o) { eval("{ function f(){} }"); } return typeof f + ',' + o.f } g()"#,
            "function,1",
        ),
        (
            r#"var o = { f: 1 }; function g(){ var r; with (o) { r = eval("{ function f(){ return 2 } } typeof f"); } return r + ',' + typeof f } g()"#,
            "number,function",
        ),
        (
            r#"function g(){ var seen; try { throw 1 } catch (f) { eval("{ function f(){} }"); seen = f } return seen + ',' + typeof f } g()"#,
            "1,function",
        ),
        (
            r#"function g(){ var seen; try { throw 1 } catch (f) { (function(){ return f })(); eval("{ function f(){} }"); seen = f } return seen + ',' + typeof f } g()"#,
            "1,function",
        ),
        (
            r#"function g(){ { let f = 1; return (() => { eval("{ function f(){} }"); return typeof f })() } } g()"#,
            "function",
        ),
        (
            r#"function g(){ { let f = 1; return (function(){ eval("{ function f(){} }"); return typeof f })() } } g()"#,
            "function",
        ),
        (
            r#"function g(){ { let f = 1; { with ({}) { eval("{ function f(){} }"); } } } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ try { throw 1 } catch (f) { { let f = 2; eval("{ function f(){} }"); } } return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ try { throw 1 } catch (e) { { function f(){ return 1 } eval("{ function f(){ return 2 } }"); } } return '' + f() } g()"#,
            "1",
        ),
    ]);
}

/// Parameters, their initializers and the body's own VariableEnvironment.
#[test]
fn parameter_answers() {
    table_of_answers(&[
        (
            r#"function g(f = 1, a = eval("{ function f(){ return 2 } } typeof f")) { return a + ',' + f } g()"#,
            "number,1",
        ),
        (
            r#"function g(a = eval("{ function f(){} }")) { return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(a = eval("{ function f(){} }")) { var f; return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(a = eval("{ function f(){} }")) { let f = 2; return typeof f } g()"#,
            "number",
        ),
        (
            r#"function g(a = 0, f = 1) { eval("{ function f(){ return 2 } }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(a = 0, f = 1) { var f; eval("{ function f(){ return 2 } }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(a = 0, f = 1) { let b = 1; eval("{ function f(){ return 2 } }"); return typeof f + typeof b } g()"#,
            "functionnumber",
        ),
        (
            r#"function g(f = 1, a = () => f) { var f = 2; eval("{ function f(){ return 3 } }"); return a() + ',' + typeof f } g()"#,
            "1,function",
        ),
        (
            r#"function g(a = eval("var f = 1; { function f(){} } typeof f")) { return a } g()"#,
            "function",
        ),
    ]);
}

thread_local! {
    static TRAP_MODE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static TRAP_ARMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TRAP_HANDLE: std::cell::Cell<Option<swell::InterruptHandle>> =
        const { std::cell::Cell::new(None) };
}

/// The `[[IsExtensible]]` override of the global object of these cases: it counts its calls in
/// the host's `count`, asks for a collection at the next safe point, and in mode 1 throws a
/// String and in mode 2 sets the interrupt flag at its seventh call.
fn trap_is_extensible(
    cx: &mut swell::Cx<'_, support::host::TestHost>,
    _object: swell::ObjectRef,
) -> swell::Completion<bool> {
    cx.host_mut().count += 1;
    let n = cx.host_mut().count;
    if !cfg!(feature = "collect-every-safe-point") {
        cx.request_collection();
    }
    match TRAP_MODE.with(|m| m.get()) {
        1 if n == 7 && TRAP_ARMED.with(|a| a.get()) => Err(swell::Abrupt::Throw(
            swell::Value::String(cx.new_string("trap")?),
        )),
        2 if n == 7 && TRAP_ARMED.with(|a| a.get()) => {
            TRAP_HANDLE.with(|h| {
                if let Some(handle) = h.take() {
                    handle.interrupt();
                }
            });
            Ok(true)
        }
        _ => Ok(true),
    }
}

static TRAP: swell::Overrides<support::host::TestHost> = swell::Overrides {
    get_prototype_of: None,
    set_prototype_of: None,
    is_extensible: Some(trap_is_extensible),
    prevent_extensions: None,
    get_own_property: None,
    define_own_property: None,
    has_property: None,
    get: None,
    set: None,
    delete: None,
    own_property_keys: None,
};

fn host_with_trap() -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    host_with_trap_and(limits())
}

fn host_with_trap_and(
    limits: swell::Limits,
) -> (swell::Agent<support::host::TestHost>, swell::Realm) {
    let mut agent = agent_with(limits).unwrap();
    let mut setup = |cx: &mut swell::HookCx<'_, support::host::TestHost>,
                     realm: swell::RealmRef|
     -> swell::Completion<swell::GlobalObjects> {
        let global = cx
            .new_host_object(swell::HostObjectSpec {
                prototype: swell::Prototype::ObjectPrototypeOf(realm),
                brand: swell::Brand(15),
                data: None,
                error_kind: None,
                overrides: Some(&TRAP),
            })
            .unwrap()?;
        Ok(swell::GlobalObjects { global, this: None })
    };
    let created = support::host::create_realm(&mut agent, Some(&mut setup), None).unwrap();
    let swell::Outcome::Normal(realm) = created else {
        panic!("create_realm did not answer Normal");
    };
    support::script::define_function(&mut agent, &realm, "armTrap", 0, arm_trap, false);
    (agent, realm)
}

/// `armTrap()`: the host's count of the calls of the trap starts at 0.
fn arm_trap(
    cx: &mut swell::Cx<'_, support::host::TestHost>,
    _call: swell::HostCall<'_>,
) -> swell::Completion<swell::Value> {
    cx.host_mut().count = 0;
    TRAP_ARMED.with(|a| a.set(true));
    Ok(swell::Value::Undefined)
}

/// How many Block functions the cases of the traps of the global object declare: a collection at
/// every safe point makes each of them dear, so the build with the feature holds fewer. The
/// interrupt of the cases comes at the seventh call of the trap, within the first four.
const TRAPPED_BLOCKS: u32 = if cfg!(feature = "collect-every-safe-point") {
    10
} else {
    50
};

/// The source of the Block functions with names nothing else holds (`NN` of them): the eval
/// string is made at run time and dropped, and each global it binds is checked afterwards.
const TRAPPED_TEMPLATE: &str = r#"
var s = '';
for (var i = 0; i < NN; i++) s += '{ function nm' + i + 'xyz(){ return ' + i + ' } }';
var r = 'none';
for (var d = 0; d < NN; d++) delete globalThis['nm' + d + 'xyz'];
armTrap();
try { eval(s); } catch (e) { r = e }
s = null;
var ok = 0;
for (var j = 0; j < NN; j++) {
  var h = globalThis['nm' + j + 'xyz'];
  if (typeof h === 'function' && h() === j) ok++;
}
String(r) + ',' + ok
"#;

fn trapped_source() -> String {
    TRAPPED_TEMPLATE.replace("NN", &TRAPPED_BLOCKS.to_string())
}

/// A collection after every call of an internal method of the global object, which runs while
/// the vector of declared names is held: each name is bound and reads its function.
#[test]
fn the_declared_names_survive_a_collection_from_a_trap() {
    let (mut agent, realm) = host_with_trap();
    TRAP_MODE.with(|m| m.set(0));
    agent.host_mut().count = 0;
    let outcome = support::script::eval_text(&mut agent, &realm, &trapped_source());
    assert_eq!(outcome, normal(&format!("\"none,{TRAPPED_BLOCKS}\"")));
    assert_eq!(agent.state(), swell::AgentState::Alive);
}

/// The calls the engine makes of the `[[IsExtensible]]` of the global object, counted for the
/// source, against the draft's order: B.3.2.3 asks CanDeclareGlobalVar (steps 10) and
/// CreateGlobalVarBinding for a candidate the code does not declare, and only CanDeclareGlobalVar
/// for one it declares or an earlier candidate made.
fn extensible_calls(source: &str) -> u32 {
    let (mut agent, realm) = host_with_trap();
    TRAP_MODE.with(|m| m.set(0));
    agent.host_mut().count = 0;
    let outcome = support::script::eval_text(&mut agent, &realm, source);
    assert!(
        matches!(outcome, Outcome::Normal(_)),
        "{source}: {outcome:?}"
    );
    agent.host_mut().count
}

#[test]
fn the_global_object_is_asked_as_the_draft_orders() {
    let var = |names: &str| extensible_calls(&format!("eval(\"var {names}\")"));
    let one = var("f");
    let two = var("a, b");
    let function = extensible_calls(r#"eval("function f(){}")"#);
    println!("calls: var f {one}, var a, b {two}, function f {function}");
    let mut bad = String::new();
    for (source, expected) in [
        (r#"eval("if (0) { function f(){} }")"#, one),
        (
            r#"eval("if (0) { function f(){} } if (0) { function f(){} }")"#,
            one,
        ),
        (
            r#"eval("if (0) { function a(){} } if (0) { function b(){} }")"#,
            two,
        ),
        (r#"eval("var f; if (0) { function f(){} }")"#, one + 1),
        (
            r#"eval("function f(){} if (0) { function f(){} }")"#,
            function + 1,
        ),
    ] {
        let got = extensible_calls(source);
        println!("calls: {source} {got}");
        if got != expected {
            bad.push_str(&format!("\n  {source}: want {expected} calls, got {got}"));
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

/// An end of the eval in the middle of the hoisting that a trap of the global object makes (mode
/// 1: a throw of a String at the trap's seventh call; mode 2: the interrupt flag set there): the
/// agent goes on, and the bytes after two more of the same ends and a collection do not grow.
fn a_trap_ends_the_hoisting(mode: u32) {
    let (mut agent, realm) = host_with_trap();
    let source = trapped_source();
    TRAP_MODE.with(|m| m.set(0));
    let first = support::script::eval_text(&mut agent, &realm, &source);
    assert_eq!(first, normal(&format!("\"none,{TRAPPED_BLOCKS}\"")));
    TRAP_MODE.with(|m| m.set(mode));
    let mut bytes = Vec::new();
    for _ in 0..4 {
        agent.host_mut().count = 0;
        TRAP_ARMED.with(|a| a.set(false));
        TRAP_HANDLE.with(|h| h.set(Some(agent.interrupt_handle())));
        let outcome = support::script::eval_text(&mut agent, &realm, &source);
        if mode == 1 {
            let text = format!("{outcome:?}");
            assert!(text.starts_with("Normal(\"\\\"trap,"), "{text}");
        } else {
            assert_eq!(outcome, Outcome::Terminated(Termination::Interrupted));
            let count = agent.host_mut().count;
            assert!(
                count <= 8,
                "the hoisting went on after the interrupt: {count}"
            );
        }
        agent.collect().unwrap();
        bytes.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(bytes[2], bytes[3], "{bytes:?}");
    assert_eq!(bytes[1], bytes[2], "{bytes:?}");
    TRAP_MODE.with(|m| m.set(0));
    assert_eq!(
        support::script::eval_text(&mut agent, &realm, "1 + 1"),
        normal("2")
    );
}

#[test]
fn a_throw_from_a_trap_leaves_the_accounting_balanced() {
    a_trap_ends_the_hoisting(1);
}

#[test]
fn an_interrupt_from_a_trap_leaves_the_accounting_balanced() {
    a_trap_ends_the_hoisting(2);
}

/// Two earlier scripts: a `let` of the name stops the `var`, with no error.
#[test]
fn an_earlier_script_let_stops_the_var() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        support::script::eval_text(&mut agent, &realm, "let f = 1; 0"),
        normal("0")
    );
    assert_eq!(
        support::script::eval_text(
            &mut agent,
            &realm,
            r#"eval("{ function f(){ return 2 } } typeof f") + ',' + typeof f + ',' + ('f' in globalThis)"#
        ),
        normal("\"number,number,false\"")
    );
    assert_eq!(
        support::script::eval_text(
            &mut agent,
            &realm,
            r#"(0, eval)("{ function f(){ return 2 } }"); typeof f + ',' + ('f' in globalThis)"#
        ),
        normal("\"number,false\"")
    );
}

/// `declared` of many names compared with candidates: `n` Blocks of distinct
/// names in an eval of a function, against the same source whose Blocks declare generators.
fn function_eval(n: u32, hoisting: bool) -> String {
    let keyword = if hoisting { "function " } else { "function*" };
    let mut body = String::new();
    for k in 0..n {
        body.push_str(&format!("if(0){{{keyword}a{k}(){{}}}}"));
    }
    format!("function g(){{ eval(\"{body}\") }} g()")
}

fn extra_steps(n: u32) -> i64 {
    let (plain_outcome, plain, _) = measured(limits(), &function_eval(n, false));
    let (hoisted_outcome, hoisted, _) = measured(limits(), &function_eval(n, true));
    assert_eq!(plain_outcome, normal("undefined"));
    assert_eq!(hoisted_outcome, normal("undefined"));
    i64::try_from(hoisted).unwrap() - i64::try_from(plain).unwrap()
}

/// The comparison of a candidate with the names declared before is charged one step per name
/// past 8: for n distinct names, (n - 8) * (n - 9) / 2 steps, on top of the steps linear in n.
#[test]
fn the_comparison_steps_are_quadratic_as_charged() {
    // Three sizes, each twice the one before; a collection at every safe point makes the large
    // ones dear.
    let (n1, n2, n3) = if cfg!(feature = "collect-every-safe-point") {
        (20_u32, 40_u32, 80_u32)
    } else {
        (50, 100, 200)
    };
    let (d1, d2, d3) = (extra_steps(n1), extra_steps(n2), extra_steps(n3));
    let quad = |n: u32| (i64::from(n) - 8) * (i64::from(n) - 9) / 2;
    assert_eq!(d3 - 2 * d2, quad(n3) - 2 * quad(n2), "{d1} {d2} {d3}");
    assert_eq!(d2 - 2 * d1, quad(n2) - 2 * quad(n1), "{d1} {d2} {d3}");
    assert!(d2 >= i64::from(n2) + quad(n2), "{d2}");
}

/// An eval with no Block function that is a candidate costs what it cost before the hoisting
/// came: the instantiation asks nothing of the environments for it. The numbers are the steps of
/// the run on the code this story was built on; a change of another story that moves one of them
/// moves them all, and the merge of that story reads them again.
#[test]
fn an_eval_without_a_candidate_costs_what_it_cost_before() {
    for (source, expected) in [
        (r#"eval("1 + 1")"#, 20),
        (
            r#"function g(){ return eval('var x = 1; function h(){} x') } g()"#,
            57,
        ),
        (r#"eval("var a; function b(){} a")"#, 43),
        (r#"eval("{ function* gen(){} }")"#, 35),
    ] {
        let (outcome, steps, _) = measured(limits(), source);
        assert!(
            matches!(outcome, Outcome::Normal(_)),
            "{source}: {outcome:?}"
        );
        assert_eq!(steps, expected, "{source}");
    }
}

fn try_run(limits: swell::Limits, source: &str) -> Option<(Outcome, u64)> {
    let mut agent = agent_with(limits).ok()?;
    let realm = match support::host::create_realm(&mut agent, None, None) {
        Ok(swell::Outcome::Normal(realm)) => realm,
        _ => return None,
    };
    let outcome = support::script::eval_text(&mut agent, &realm, source);
    agent.collect().ok()?;
    let bytes = agent.heap_bytes().ok()?;
    Some((outcome, bytes))
}

const BUDGET_BLOCKS: u32 = if cfg!(feature = "collect-every-safe-point") {
    30
} else {
    150
};

/// A memory budget or a step budget that ends the eval in the middle of the hoisting: after
/// one collection the bytes are those after a run of the same code without Block functions
/// that its own budget ended (the hoisting's list and bits are credited), and the two runs that
/// complete keep the same bytes.
#[test]
fn a_budget_ending_the_hoisting_leaves_the_accounting_balanced() {
    let plain = function_eval(BUDGET_BLOCKS, false);
    let hoisted = function_eval(BUDGET_BLOCKS, true);
    let (done_outcome, done_bytes) = try_run(limits(), &hoisted).unwrap();
    assert_eq!(done_outcome, normal("undefined"));
    let (_, plain_done_bytes) = try_run(limits(), &plain).unwrap();
    assert_eq!(done_bytes, plain_done_bytes);

    // The least memory budget at which the plain run completes, to within 32 bytes.
    let completes = |source: &str, budget: u64| {
        let mut l = limits();
        l.memory_bytes = budget;
        matches!(try_run(l, source), Some((Outcome::Normal(_), _)))
    };
    let mut lo = done_bytes;
    let mut step = 256_u64;
    while !completes(&plain, done_bytes + step) {
        lo = done_bytes + step;
        step *= 2;
        assert!(step < 1 << 26);
    }
    let mut hi = done_bytes + step;
    while hi - lo > 32 {
        let mid = lo + (hi - lo) / 2;
        if completes(&plain, mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let plain_min = hi;
    let mut hoisted_min = plain_min;
    let mut step = 16_u64;
    while !completes(&hoisted, plain_min + step) {
        hoisted_min = plain_min + step;
        step *= 2;
        assert!(step < 1 << 26);
    }
    let mut hi = plain_min + step;
    let mut lo = hoisted_min;
    while hi - lo > 8 {
        let mid = lo + (hi - lo) / 2;
        if completes(&hoisted, mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let hoisted_min = hi;
    // The bytes after a run the plain code's own budget ended, which the hoisting leaves alone:
    // a run that ends has not made what a completed one keeps, so the reference is not the
    // completed run's.
    let mut l = limits();
    l.memory_bytes = plain_min - 64;
    let (outcome, ended_by_memory) = try_run(l, &plain).unwrap();
    assert_eq!(outcome, Outcome::Terminated(Termination::MemoryBudget));
    let mut terminated = 0;
    for extra in [0_u64, 8, 32, 64, 128, 256, 512, 1024, 2048] {
        if plain_min + extra >= hoisted_min {
            break;
        }
        let mut l = limits();
        l.memory_bytes = plain_min + extra;
        let (outcome, bytes) = try_run(l, &hoisted).unwrap();
        assert_eq!(
            outcome,
            Outcome::Terminated(Termination::MemoryBudget),
            "budget {}",
            plain_min + extra
        );
        assert_eq!(bytes, ended_by_memory, "budget {}", plain_min + extra);
        terminated += 1;
    }
    assert!(terminated > 0);

    // The steps.
    let (_, plain_steps, _) = measured(limits(), &plain);
    let (_, hoisted_steps, _) = measured(limits(), &hoisted);
    let room = hoisted_steps - plain_steps;
    let mut l = limits();
    l.steps_per_entry = plain_steps - 1;
    let (outcome, ended_by_steps) = try_run(l, &plain).unwrap();
    assert_eq!(outcome, Outcome::Terminated(Termination::StepBudget));
    for k in 1..8_u64 {
        let mut l = limits();
        l.steps_per_entry = plain_steps + room * k / 8;
        let (outcome, bytes) = try_run(l, &hoisted).unwrap();
        assert_eq!(
            outcome,
            Outcome::Terminated(Termination::StepBudget),
            "steps {}",
            l.steps_per_entry
        );
        assert_eq!(bytes, ended_by_steps, "steps {}", l.steps_per_entry);
    }
}

/// The Block function is inside a `with` or a `catch` of the eval code itself, which the walk
/// from the eval's own LexicalEnvironment never meets; the store goes to the VariableEnvironment.
/// A strict eval hoists nothing.
#[test]
fn a_with_or_catch_inside_the_eval_code_answers() {
    table_of_answers(&[
        (
            r#"function g(){ eval("with ({f:1}) { { function f(){ return 2 } } }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("try { throw 0 } catch (f) { { function f(){ return 2 } } }"); return typeof f } g()"#,
            "function",
        ),
        (
            r#"function g(){ eval("'use strict'; { function f(){} }"); return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"function g(){ 'use strict'; eval("{ function f(){} }"); return typeof f } g()"#,
            "undefined",
        ),
        (
            r#"eval("with ({f:1}) { { function f(){ return 2 } } }"); typeof f"#,
            "function",
        ),
        (
            r#"function g(){ eval("var f = 1"); eval("{ function f(){} }"); var d = delete f; return d + ',' + typeof f } g()"#,
            "true,undefined",
        ),
        (
            r#"function g(){ eval("var f = 1"); eval("{ function f(){} }"); eval("{ function f(){} }"); var d = delete f; return d + ',' + typeof f } g()"#,
            "true,undefined",
        ),
    ]);
}

// story:annexb-global-code-hoisting: B.3.2.2, block functions in script code.

/// The Blocks of [`many_global_block_functions_are_charged_a_step_each`]: 1,000; 40 with the
/// feature `collect-every-safe-point`.
const GLOBAL_BLOCKS: u64 = if cfg!(feature = "collect-every-safe-point") {
    40
} else {
    1_000
};

/// A script that throws at its first statement and holds `n` Blocks that each declare the
/// function `f`: nothing of its body runs, so the steps it spends are those of the parse, the
/// compile and GlobalDeclarationInstantiation.
fn global_blocks(n: u64) -> String {
    let blocks = "{ function f() {} }\n".repeat(usize::try_from(n).unwrap());
    format!("throw 0;\n{blocks}")
}

/// B.3.2.2 step 12: GlobalDeclarationInstantiation looks at each block function of the script
/// (`HasLexicalDeclaration`, `CanDeclareGlobalVar`), a step each, before the script runs. The
/// script of [`GLOBAL_BLOCKS`] Blocks spends at least one step a Block more than the script of
/// none; a budget between the steps of half of them and of all of them ends the script of all
/// in `Terminated(StepBudget)`, not a fault, and lets the script of half run to its `throw`.
#[test]
fn many_global_block_functions_are_charged_a_step_each() {
    let n = GLOBAL_BLOCKS;
    let (none_outcome, none_steps, _) = measured(limits(), &global_blocks(0));
    let (half_outcome, half_steps, _) = measured(limits(), &global_blocks(n / 2));
    let (all_outcome, all_steps, _) = measured(limits(), &global_blocks(n));
    for outcome in [&none_outcome, &half_outcome, &all_outcome] {
        assert_eq!(outcome, &thrown("0"));
    }
    println!("{n} blocks: none {none_steps} steps, half {half_steps}, all {all_steps}");
    assert!(
        all_steps >= none_steps + n,
        "{all_steps} steps against {none_steps}"
    );
    let mut bounded = limits();
    bounded.steps_per_entry = half_steps + (all_steps - half_steps) / 2;
    assert_eq!(
        run(bounded, &global_blocks(n)),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(run(bounded, &global_blocks(n / 2)), thrown("0"));
}

/// B.3.2.2 step 12.b: a block function whose name `CanDeclareGlobalVar` refuses is not hoisted
/// and throws nothing. After `Object.preventExtensions(globalThis)` a second script with a
/// block function runs: the block binding works inside the block, the global object has no
/// property of that name, and a name the global object already has (an own property that
/// `CanDeclareGlobalVar` accepts) is still assigned.
#[test]
fn a_block_function_on_a_global_object_that_cannot_take_a_var_is_not_hoisted() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let mut script = |source: &str| eval_text(&mut agent, &realm, source);
    assert_eq!(
        script("globalThis.kept = 0; Object.preventExtensions(globalThis); 0"),
        normal("0")
    );
    assert_eq!(script("{ function f() { return 1; } f() }"), normal("1"));
    assert_eq!(script("typeof f"), normal("\"undefined\""));
    assert_eq!(script("\"f\" in this"), normal("false"));
    assert_eq!(
        script("{ function kept() { return 2; } kept() } typeof kept"),
        normal("\"function\"")
    );
}

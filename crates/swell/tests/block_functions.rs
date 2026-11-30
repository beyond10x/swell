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
//! those after it run; script code, whose answers here are the strict ones until its part is
//! built; and eval code, likewise. Where a test names code of a part not yet built, its
//! non-strict answer is the strict one.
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
/// it is visible neither after the Block in the eval code nor in the code that called `eval`;
/// a top-level function of eval code stays a `var` declaration of it (decision 3, "Function
/// declarations in a block", item 3): of the caller's variable environment for non-strict
/// direct eval code, of the global object for indirect eval code, and of the eval code's own
/// record for strict eval code.
#[test]
fn a_block_function_in_eval_code_belongs_to_its_block() {
    for (source, expected) in [
        (
            "eval(\"{ function f() { return 1; } } typeof f\")",
            "\"undefined\"",
        ),
        ("eval(\"{ function f() { return 1; } f(); }\")", "1"),
        ("eval(\"{ function f() {} }\"); typeof f", "\"undefined\""),
        (
            "function g() { eval(\"{ function f() {} }\"); return typeof f; } g()",
            "\"undefined\"",
        ),
        (
            "(0, eval)(\"{ function f() {} } typeof f\")",
            "\"undefined\"",
        ),
        (
            "(0, eval)(\"{ function h() {} }\"); typeof h",
            "\"undefined\"",
        ),
        (
            "eval(\"let a = 1; switch (a) { case 1: function f() { return a; } } typeof f\")",
            "\"undefined\"",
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
    // environment; the strict caller's eval code is strict and keeps it.
    let (sloppy, strict) = run_both(
        "function g() { eval(\"function top() { return 2; } { function inner() {} }\"); \
         return typeof top + typeof inner; } g()",
    );
    assert_eq!(sloppy, normal("\"functionundefined\""));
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
/// block, and the same through `eval` and `Function`. The `var` binding of B.3.3 is a later story
/// for eval code; in a script the `if` clause's function is a block function of the script, so
/// `typeof f` after the clause is `"function"` (B.3.2.2). A duplicate label and a labelled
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

//! `using` declarations (ECMA-262 `#sec-let-and-const-declarations-runtime-semantics-evaluation`,
//! UsingDeclaration; `#sec-disposeresources`, `#sec-adddisposableresource`): the scope that holds
//! one is a `try` with a `finally` whose list is the operand-stack entry `Entry::Resources`
//! (`docs/design/engine.md`, section 3, "Explicit resource management"), and the exit of the
//! scope by any completion disposes the list in reverse order. The behaviour of the clauses is
//! held by test262; the tests here hold what it does not: the places of the scope (a loop head, a
//! `switch`, a function body, a module, a class static block), the termination rule HOST-283, the
//! tail rule (ruling 19), the charge of the list and the list of a suspended generator. Written
//! by `story:using-declarations-run`. Run also with the feature `collect-every-safe-point`.
//!
//! Each script compares its results with `===` and answers `true`.
#![cfg(test)]

use std::cell::RefCell;

use crate::modules;
use crate::support;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval_text, run, run_both};
use swell::{AgentState, Completion, Cx, HostCall, InterruptHandle, Termination, Value};

/// What a script that checks its own results answers.
fn passed() -> Outcome {
    Outcome::Normal("true".to_string())
}

/// `source` answers `true` as written and with a `"use strict";` prologue.
fn both_pass(source: &str) {
    assert_eq!(run_both(source), (passed(), passed()), "{source}");
}

/// The resources the scripts of the order tests make: `res(name, fail)` is an object whose
/// `@@dispose` method logs `name` and throws `name` when `fail` is set.
const PRELUDE: &str = "var log = []; \
    function res(name, fail) { return { [Symbol.dispose]() { log.push(name); if (fail) throw name; } }; } \
    function caught(f) { try { f(); } catch (e) { return e; } return 'none'; } \
    function suppressed(e, error, old) { \
        return e instanceof SuppressedError && e.error === error && e.suppressed === old; } ";

/// The `steps_per_entry` of the termination test: 20,000; 500 in the collect mode, where every
/// safe point collects the whole heap. The loop of the last method never ends, so any count
/// shows the rule.
const STEP_LIMIT: u64 = if cfg!(feature = "collect-every-safe-point") {
    500
} else {
    20_000
};

/// The passes of the loop of the credit test: 2,000; 16 in the collect mode, where every safe
/// point collects the whole heap (the run is then the check that the credits survive a
/// collection; the budget is checked in the default mode).
const PASSES: u32 = if cfg!(feature = "collect-every-safe-point") {
    16
} else {
    2_000
};

/// What the list of one pass may cost above the realm and the script: the room of the credit
/// test. One pass fits in it, the lists of all the passes uncredited do not.
const LIST_ROOM: u64 = 16 * 1_024;

/// What the script of the credit test needs above the realm: its text, its function and its
/// names.
const SCRIPT_ROOM: u64 = 48 * 1_024;

thread_local! {
    static INTERRUPT: RefCell<Option<InterruptHandle>> = const { RefCell::new(None) };
}

/// The host function `interrupt`: interrupts the running entry from inside it, on this thread.
fn interrupt(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    INTERRUPT.with(|slot| {
        if let Some(handle) = slot.borrow().as_ref() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// HOST-283: a block with three `using` bindings whose last declared method never ends. The
/// method runs first and the entry ends in a termination, no other method runs (a second entry
/// reads the global the two others would bump and finds 0), no `catch` or `finally` block of the
/// program ran (they would set `n` to 100 and 200), and the agent is alive for the next entry.
/// Both ways: the step budget ends the loop (and stays spent, so no later step runs), and an
/// interrupt raised by a host function inside the method, which ends only the step it meets, so
/// a method or a handler that ran after it would show in `n`; the method either goes on to loop
/// or returns at once after the interrupt.
#[test]
fn host_283_a_termination_in_a_using_scope_exit_runs_no_further_method() {
    let source = |tail: &str| {
        format!(
            "var n = 0; \
             try {{ \
                 {{ \
                     using a = {{ [Symbol.dispose]() {{ n++; }} }}; \
                     using b = {{ [Symbol.dispose]() {{ n++; }} }}; \
                     using c = {{ [Symbol.dispose]() {{ {tail} }} }}; \
                 }} \
             }} catch (e) {{ n = 100; }} finally {{ n = 200; }}"
        )
    };
    let mut small = limits();
    small.steps_per_entry = STEP_LIMIT;
    let mut agent = agent_with(small).unwrap();
    let first = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &first, &source("while (true) {}")),
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(agent.last_entry_steps(), Ok(STEP_LIMIT));
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        eval_text(&mut agent, &first, "n;"),
        Outcome::Normal("0".to_string())
    );

    for tail in ["interrupt(); while (true) {}", "interrupt();"] {
        let mut unbounded = limits();
        unbounded.steps_per_entry = u64::MAX;
        let mut agent = agent_with(unbounded).unwrap();
        let second = realm(&mut agent);
        define_function(&mut agent, &second, "interrupt", 0, interrupt, false);
        INTERRUPT.with(|slot| *slot.borrow_mut() = Some(agent.interrupt_handle()));
        assert_eq!(
            eval_text(&mut agent, &second, &source(tail)),
            Outcome::Terminated(Termination::Interrupted),
            "{tail}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
        assert_eq!(
            eval_text(&mut agent, &second, "n;"),
            Outcome::Normal("0".to_string()),
            "{tail}"
        );
        INTERRUPT.with(|slot| *slot.borrow_mut() = None);
    }
}

/// Ruling 19, 15.10.2 Note 3: `return f()` in a block with a `using` declaration is not a tail
/// call, since the disposal runs after the call returns. In strict code the log reads `f`, then
/// `dispose`, and `g()` answers the value of `f`; the same in a nested block, in a `for`-`of`
/// body and with two frames of depth only: the call of `f` from `g` needs a third, so it throws a
/// RangeError, and the disposal, which needs one too, throws a SuppressedError over it (a tail
/// call would have replaced `g`'s frame and needed none).
#[test]
fn a_return_of_a_call_in_a_block_with_using_is_not_a_tail_call() {
    let source = "\"use strict\"; var log = []; \
        function f() { log.push('f'); return 41; } \
        function r() { return { [Symbol.dispose]() { log.push('dispose'); } }; } \
        function g() { using x = r(); return f(); } \
        function h() { { using x = r(); { return f() + 1; } } } \
        function k() { for (const v of [1]) { using x = r(); return f(); } } \
        var a = g(); var la = log.join(); log = []; \
        var b = h(); var lb = log.join(); log = []; \
        var c = k(); var lc = log.join(); \
        la === 'f,dispose' && a === 41 && lb === 'f,dispose' && b === 42 && lc === 'f,dispose' && c === 41;";
    assert_eq!(run(limits(), source), passed());
    let mut limits = limits();
    limits.frame_depth = 2;
    let depth = "\"use strict\"; function f() { return 1; } \
        var o = { [Symbol.dispose]() {} }; \
        function g() { using x = o; return f(); } \
        var e; try { g(); } catch (x) { e = x instanceof SuppressedError && x.suppressed instanceof RangeError; } e;";
    assert_eq!(run(limits, depth), Outcome::Normal("true".to_string()));
}

/// A generator suspended at a `yield` inside a `using` scope: the script drops its other
/// references, a collection runs, and `return(5)` runs the method once and answers `{ value: 5,
/// done: true }`. The list is traced from the suspended frame: a collected method would be a
/// call of something else.
#[test]
fn a_suspended_generator_in_a_using_scope_disposes_on_return_and_survives_collect() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let setup = "var log = []; var it; \
        (function () { \
            function* g() { \
                using r = { [Symbol.dispose]() { log.push('d'); } }; \
                yield 1; log.push('after'); \
            } \
            it = g(); it.next(); \
        })();";
    assert_eq!(
        eval_text(&mut agent, &realm, setup),
        Outcome::Normal("undefined".to_string())
    );
    agent.collect().unwrap();
    agent.collect().unwrap();
    let after = "var r = it.return(5); var r2 = it.return(6); \
        log.join() === 'd' && r.value === 5 && r.done === true && r2.value === 6 && r2.done === true;";
    assert_eq!(eval_text(&mut agent, &realm, after), passed());
}

/// The charge of the list: a loop of [`PASSES`] passes, each a block with a `using` binding whose
/// method does nothing, left in turn by the end of the block, by `continue`, by `break` out of an
/// inner loop and by a throw caught in the pass. `memory_bytes` leaves [`LIST_ROOM`] above the
/// realm and the script: one pass fits, [`PASSES`] uncredited lists do not, so the run ends
/// normally and not in `MemoryBudget`. Each way out has its own credit (`truncate_stack` for
/// the throw, `held_bytes` for the jumps, the end of the scope for the normal exit).
///
/// An agent with no budget runs the same parsed script three times, with a collection after
/// each: `live_bytes()` after the second run and after the third are equal, so a list or a
/// charge that some way out of a pass never credits fails here at every size of the realm.
/// "The realm" is that agent's `heap_bytes()` before the first run, plus the free room the runs
/// grew in its arenas (`heap_bytes()` less `live_bytes()`, less the same before the first run):
/// the script's records grow an arena once where the realm leaves it full (114,688 bytes at 17
/// host functions of `task test-realm-sizes`, more than [`SCRIPT_ROOM`]). A byte a pass leaves
/// charged is in both readings and raises no base.
#[test]
fn a_loop_of_using_scopes_credits_the_list_at_every_exit() {
    let source = format!(
        "var o = {{ [Symbol.dispose]() {{}} }}, k = 0, i, w; \
         for (i = 0; i < {PASSES}; i++) {{ \
             w = i % 4; \
             if (w === 0) {{ using r = o; k++; }} \
             else if (w === 1) {{ using r = o; continue; }} \
             else if (w === 2) {{ for (;;) {{ using r = o; break; }} k++; }} \
             else {{ try {{ using r = o; throw 0; }} catch (e) {{ k++; }} }} \
         }} \
         k;"
    );
    let expected = (PASSES - PASSES / 4).to_string();
    let mut free = support::host::agent().unwrap();
    let free_realm = realm(&mut free);
    assert!(matches!(free.collect(), Ok(swell::Outcome::Normal(_))));
    let (empty, empty_live) = (free.heap_bytes().unwrap(), free.live_bytes().unwrap());
    let script = support::script::parse(&mut free, &free_realm, &source);
    let mut live = Vec::new();
    for _ in 0..3 {
        let outcome = free.evaluate_script(&script).unwrap();
        assert_eq!(
            support::script::describe(&mut free, &free_realm, outcome),
            Outcome::Normal(expected.clone())
        );
        assert!(matches!(free.collect(), Ok(swell::Outcome::Normal(_))));
        live.push(free.live_bytes().unwrap());
    }
    assert_eq!(
        live[1], live[2],
        "a run of the loop left bytes charged: {live:?}"
    );
    let grown = (free.heap_bytes().unwrap() - live[2]).saturating_sub(empty - empty_live);
    let mut limits = limits();
    limits.memory_bytes = empty + grown + SCRIPT_ROOM + LIST_ROOM;
    limits.steps_per_entry = 1 << 30;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        Outcome::Normal(expected)
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// A loop head: `for (using ...;;)` disposes once, when the loop ends, in reverse order of the
/// declarations, by every way out (the end of the loop, `break`, a throw of the body); a throw of
/// a method while the body's throw is pending is a SuppressedError with the method's error as
/// [[error]] and the body's as [[suppressed]]. `for (using x of ...)` disposes at the end of
/// each pass.
#[test]
fn using_in_a_loop_head_disposes_in_reverse_order_and_suppresses_errors() {
    let order = format!(
        "{PRELUDE} \
         var n = 0; \
         for (using a = res('a'), b = res('b'); n < 2; n++) {{ log.push('body' + n); }} \
         var l1 = log.join(); log = []; \
         for (using a = res('a'), b = res('b'); ; ) {{ log.push('body'); break; }} \
         var l2 = log.join(); log = []; \
         var e = caught(function () {{ \
             for (using a = res('a'), b = res('b'); ; ) {{ throw 'body'; }} }}); \
         var l3 = log.join(); log = []; \
         for (using x of [res('x1'), res('x2')]) {{ log.push('pass'); }} \
         var l4 = log.join(); log = []; \
         for (using x of [res('y1'), res('y2')]) {{ log.push('pass'); continue; }} \
         var l5 = log.join(); log = []; \
         for (using x of [res('z1'), res('z2')]) {{ log.push('pass'); break; }} \
         var l6 = log.join(); \
         l1 === 'body0,body1,b,a' && l2 === 'body,b,a' && e === 'body' && l3 === 'b,a' \
             && l4 === 'pass,x1,pass,x2' && l5 === 'pass,y1,pass,y2' && l6 === 'pass,z1';"
    );
    both_pass(&order);
    let thrown = format!(
        "{PRELUDE} \
         var e1 = caught(function () {{ \
             for (using a = res('a', true), b = res('b', true); false; ) {{}} }}); \
         var e2 = caught(function () {{ \
             for (using a = res('a', true), b = res('b'); ; ) {{ throw 'body'; }} }}); \
         var e3 = caught(function () {{ \
             for (using x of [res('x1', true), res('x2', true)]) {{ }} }}); \
         var e4 = caught(function () {{ \
             for (using x of [res('y', true)]) {{ throw 'body'; }} }}); \
         suppressed(e1, 'a', 'b') && suppressed(e2, 'a', 'body') \
             && e3 === 'x1' && suppressed(e4, 'y', 'body') && log.join() === 'b,a,b,a,x1,y';"
    );
    both_pass(&thrown);
}

/// The three blocks of a `try` statement: a `using` declaration in the block of the `try`, of the
/// `catch` or of the `finally` disposes when that block ends, by its end, by a throw (caught by
/// the `catch` after the disposal) and by a `return`; a throw of a method is the throw of the
/// block, over a pending one as a SuppressedError.
#[test]
fn using_in_the_blocks_of_a_try_statement_disposes_in_reverse_order_and_suppresses_errors() {
    let order = format!(
        "{PRELUDE} \
         try {{ using a = res('a'); using b = res('b'); log.push('t'); }} catch (e) {{ log.push('no'); }} \
         var l1 = log.join(); log = []; \
         try {{ using a = res('a'); throw 'x'; }} \
         catch (e) {{ using c = res('c'); log.push('catch ' + e); }} \
         var l2 = log.join(); log = []; \
         try {{ log.push('t'); }} finally {{ using a = res('a'); log.push('f'); }} \
         var l3 = log.join(); log = []; \
         var r4 = (function () {{ \
             try {{ return 'body'; }} finally {{ using a = res('a'); log.push('f'); }} }})(); \
         var l4 = log.join(); log = []; \
         var r5 = (function () {{ \
             try {{ using a = res('a'); return 'v'; }} finally {{ log.push('f'); }} }})(); \
         var l5 = log.join(); \
         l1 === 't,b,a' && l2 === 'a,catch x,c' && l3 === 't,f,a' && r4 === 'body' && l4 === 'f,a' \
             && r5 === 'v' && l5 === 'a,f';"
    );
    both_pass(&order);
    let thrown = format!(
        "{PRELUDE} \
         var e1 = caught(function () {{ \
             try {{ using a = res('a', true); throw 'body'; }} catch (e) {{ throw e; }} }}); \
         var e2 = caught(function () {{ \
             try {{ throw 'x'; }} catch (e) {{ using a = res('a', true); }} }}); \
         var e3 = caught(function () {{ \
             try {{ log.push('t'); }} finally {{ using a = res('a', true); }} }}); \
         suppressed(e1, 'a', 'body') && e2 === 'a' && e3 === 'a';"
    );
    both_pass(&thrown);
}

/// A `switch`: a block of a case holds the declarations (the parser refuses a `using` directly
/// in a case clause); the block is left by the end, by `break` with the discriminant on the
/// operand stack under it, by `return` and by a throw; the methods run in reverse order and a
/// throw of a method while another error is pending is a SuppressedError.
#[test]
fn using_in_a_switch_disposes_in_reverse_order_and_suppresses_errors() {
    let order = format!(
        "{PRELUDE} \
         switch (1) {{ case 1: {{ using a = res('a'); using b = res('b'); log.push('c1'); }} \
             case 2: log.push('c2'); }} \
         var l1 = log.join(); log = []; \
         switch (1) {{ case 1: {{ using a = res('a'); using b = res('b'); break; }} \
             case 2: log.push('c2'); }} \
         var l2 = log.join(); log = []; \
         function f(v) {{ switch (v) {{ default: {{ using a = res('a'); return 'r' + v; }} }} }} \
         var r = f(3); var l3 = log.join(); log = []; \
         for (var i = 0; i < 2; i++) {{ \
             switch (i) {{ case 0: {{ using a = res('a' + i); continue; }} \
                 case 1: {{ using a = res('a' + i); break; }} }} }} \
         var l4 = log.join(); \
         l1 === 'c1,b,a,c2' && l2 === 'b,a' && r === 'r3' && l3 === 'a' && l4 === 'a0,a1';"
    );
    both_pass(&order);
    let thrown = format!(
        "{PRELUDE} \
         var e1 = caught(function () {{ switch (1) {{ case 1: {{ \
             using a = res('a', true); using b = res('b', true); }} }} }}); \
         var e2 = caught(function () {{ switch (1) {{ case 1: {{ \
             using a = res('a', true); throw 'body'; }} }} }}); \
         var e3 = caught(function () {{ switch (1) {{ case 1: {{ \
             using a = res('a', true); using b = res('b'); break; }} }} }}); \
         suppressed(e1, 'a', 'b') && suppressed(e2, 'a', 'body') && e3 === 'a' \
             && log.join() === 'b,a,a,b,a';"
    );
    both_pass(&thrown);
}

/// The top of a function body (a function declaration, an arrow function and a generator are
/// all function bodies): the methods run in reverse order after the last statement and after a
/// `return`, which keeps its value; a throw of a method while another error is pending is a
/// SuppressedError; a throw of a method alone replaces a normal or a return completion.
#[test]
fn using_at_the_top_of_a_function_body_disposes_in_reverse_order_and_suppresses_errors() {
    let order = format!(
        "{PRELUDE} \
         function f() {{ using a = res('a'); using b = res('b'); log.push('body'); return 'r'; }} \
         var r1 = f(); var l1 = log.join(); log = []; \
         var g = () => {{ using a = res('a'); using b = res('b'); log.push('arrow'); }}; \
         var r2 = g(); var l2 = log.join(); log = []; \
         function* h() {{ using a = res('a'); using b = res('b'); yield 1; log.push('after'); return 7; }} \
         var it = h(); it.next(); var s = it.next(); var l3 = log.join(); log = []; \
         var m = {{ method() {{ using a = res('a'); return this === m; }} }}; \
         var r4 = m.method(); \
         r1 === 'r' && l1 === 'body,b,a' && r2 === undefined && l2 === 'arrow,b,a' \
             && s.value === 7 && s.done === true && l3 === 'after,b,a' && r4 === true \
             && log.join() === 'a';"
    );
    both_pass(&order);
    let thrown = format!(
        "{PRELUDE} \
         function f() {{ using a = res('a', true); using b = res('b', true); }} \
         function g() {{ using a = res('a', true); throw 'body'; }} \
         function h() {{ using a = res('a', true); return 'value'; }} \
         function i() {{ using a = res('a', true); using b = res('b'); using c = res('c', true); \
             throw 'body'; }} \
         var e1 = caught(f), e2 = caught(g), e3 = caught(h), e4 = caught(i); \
         suppressed(e1, 'a', 'b') && suppressed(e2, 'a', 'body') && e3 === 'a' \
             && e4 instanceof SuppressedError && suppressed(e4.suppressed, 'c', 'body') \
             && e4.error === 'a' && log.join() === 'b,a,a,a,c,b,a';"
    );
    both_pass(&thrown);
}

/// The top of a module: the methods run in reverse order after the last statement of the body,
/// the module's promise is fulfilled; a throw of a method while another error is pending
/// rejects it with a SuppressedError, and so does a throw of the body.
#[test]
fn using_at_the_top_of_a_module_disposes_in_reverse_order_and_suppresses_errors() {
    let (mut agent, realm) = modules::agent();
    modules::define_note(&mut agent, &realm);
    let root = modules::loaded(
        &mut agent,
        &realm,
        &[],
        "using a = { [Symbol.dispose]() { note('a'); } }; \
         using b = { [Symbol.dispose]() { note('b'); } }; \
         note('body');",
    );
    modules::link(&mut agent, &root);
    let evaluated = modules::evaluate(&mut agent, &root);
    assert_eq!(
        modules::promise(&mut agent, &realm, &evaluated),
        "Fulfilled(Undefined)"
    );
    assert_eq!(modules::loader(&mut agent).notes, ["body", "b", "a"]);

    let (mut agent, realm) = modules::agent();
    modules::define_note(&mut agent, &realm);
    let root = modules::loaded(
        &mut agent,
        &realm,
        &[],
        "using a = { [Symbol.dispose]() { note('a'); throw 1; } }; \
         using b = { [Symbol.dispose]() { note('b'); throw 2; } }; \
         note('body');",
    );
    modules::link(&mut agent, &root);
    let evaluated = modules::evaluate(&mut agent, &root);
    assert_eq!(
        modules::promise(&mut agent, &realm, &evaluated),
        "Rejected(SuppressedError)"
    );
    assert_eq!(modules::loader(&mut agent).notes, ["body", "b", "a"]);

    let (mut agent, realm) = modules::agent();
    modules::define_note(&mut agent, &realm);
    let root = modules::loaded(
        &mut agent,
        &realm,
        &[],
        "using a = { [Symbol.dispose]() { note('a'); throw 1; } }; throw new RangeError('body');",
    );
    modules::link(&mut agent, &root);
    let evaluated = modules::evaluate(&mut agent, &root);
    assert_eq!(
        modules::promise(&mut agent, &realm, &evaluated),
        "Rejected(SuppressedError)"
    );
    assert_eq!(modules::loader(&mut agent).notes, ["a"]);
}

/// A class static block: its declarations are those of a function body; the methods run in
/// reverse order after the last statement of the block, before the next static element, and a
/// throw of a method while another error is pending is a SuppressedError.
#[test]
fn using_in_a_class_static_block_disposes_in_reverse_order_and_suppresses_errors() {
    let order = format!(
        "{PRELUDE} \
         class C {{ \
             static {{ using a = res('a'); using b = res('b'); log.push('block'); }} \
             static x = log.push('field'); \
             static {{ using c = res('c'); log.push('second'); }} \
         }} \
         log.join() === 'block,b,a,field,second,c';"
    );
    both_pass(&order);
    let thrown = format!(
        "{PRELUDE} \
         var e1 = caught(function () {{ class C {{ \
             static {{ using a = res('a', true); using b = res('b', true); }} }} }}); \
         var e2 = caught(function () {{ class D {{ \
             static {{ using a = res('a', true); throw 'body'; }} }} }}); \
         var e3 = caught(function () {{ class E {{ \
             static {{ using a = res('a'); throw 'body'; }} static x = log.push('no'); }} }}); \
         suppressed(e1, 'a', 'b') && suppressed(e2, 'a', 'body') && e3 === 'body' \
             && log.join() === 'b,a,a,a';"
    );
    both_pass(&thrown);
}

/// The host function `gc`: asks for a collection, as the test262 host's `$262.gc` does.
fn gc(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// A collection at every safe point of the scopes of the tests above: `gc()` between the
/// declarations, inside each method and around it, with nested scopes, a throw, a generator, a
/// `for`-`of` head and a `return`. With the feature `collect-every-safe-point` every safe point
/// collects as well. The list, the resources in it and the values the disposal keeps are traced,
/// so the results are those of a run without a collection.
#[test]
fn a_collection_at_every_safe_point_changes_no_disposal() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gc", 0, gc, false);
    let source = format!(
        "{PRELUDE} \
         function mk(name, fail) {{ gc(); \
             return {{ [Symbol.dispose]() {{ gc(); log.push(name); gc(); if (fail) throw name; }} }}; }} \
         function f() {{ \
             using a = mk('a'); gc(); \
             {{ using b = mk('b', true); gc(); {{ using c = mk('c', true); gc(); }} }} }} \
         var e = caught(f); var l1 = log.join(); log = []; \
         function* g() {{ using a = mk('g1'); gc(); yield 1; gc(); using b = mk('g2'); gc(); return 7; }} \
         var it = g(); var first = it.next(); gc(); var last = it.next(); var l2 = log.join(); log = []; \
         for (using x of [mk('x1'), mk('x2')]) {{ gc(); log.push('pass'); }} \
         var l3 = log.join(); log = []; \
         function r() {{ using a = mk('ra'); using b = mk('rb'); gc(); return {{ v: 1 }}; }} \
         var rv = r(); var l4 = log.join(); \
         suppressed(e, 'b', 'c') && l1 === 'c,b,a' && first.value === 1 && first.done === false \
             && last.value === 7 && last.done === true && l2 === 'g2,g1' \
             && l3 === 'pass,x1,pass,x2' && rv.v === 1 && l4 === 'rb,ra';"
    );
    assert_eq!(eval_text(&mut agent, &realm, &source), passed());
    assert_eq!(agent.state(), AgentState::Alive);
}

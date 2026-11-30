//! The places and the exits of a scope that holds a `using` declaration beyond the cases of
//! `using_declarations.rs`: every way out of a scope, the values of completions, the declaration's
//! rules, the frame's stack at a throw, a collection while the list is off the stack, the heap
//! after each exit, the memory budget at each growth of the list, the tail rule and the site of an
//! uncaught throw. Each script collects the names of the checks that failed and answers `"ok"`
//! when none did. Written by `story:using-declarations-run`. Run also with the feature
//! `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::cell::Cell;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval_text, parse, run_both};
use swell::{
    Agent, AgentState, Completion, Cx, HostCall, Outcome as HostOutcome, Parsed, Realm, Source,
    Termination, Value,
};

/// What a script that lists its failed checks answers when none failed.
fn ok() -> Outcome {
    Outcome::Normal("\"ok\"".to_string())
}

/// `source` answers `"ok"` as written and with a `"use strict";` prologue.
fn both_ok(source: &str) {
    assert_eq!(run_both(source), (ok(), ok()), "{source}");
}

/// The helpers every script uses: `check(name, condition)` collects a failed name, `res(name,
/// fail)` makes a resource that logs `name` and throws `name` when `fail` is set, `take()` reads
/// and empties the log and `caught(f)` answers what `f` threw or `'none'`.
const PRELUDE: &str = "var log = []; var fails = []; \
    function check(name, condition) { if (!condition) fails.push(name); } \
    function res(name, fail) { return { [Symbol.dispose]() { log.push(name); if (fail) throw name; } }; } \
    function take() { var s = log.join(); log = []; return s; } \
    function caught(f) { try { f(); } catch (e) { return e; } return 'none'; } \
    function suppressed(e, error, old) { \
        return e instanceof SuppressedError && e.error === error && e.suppressed === old; } ";

/// The end of every script: the failed names, or `'ok'`.
const VERDICT: &str = " fails.join(' ') || 'ok';";

fn script(body: &str) -> String {
    format!("{PRELUDE}{body}{VERDICT}")
}

/// The host function `gc`: asks for a collection.
fn gc(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// Every way out of a scope, first half, as a log of the order: the end, `break` and `continue`
/// plain and labelled through two scopes, `return` (its value is read before the disposal),
/// `throw`, a nested `try` with a `finally`, a `try` over a scope.
#[test]
fn every_way_out_runs_the_methods_in_order() {
    both_ok(&script(
        "{ using a = res('a'); using b = res('b'); log.push('body'); } \
         check('end', take() === 'body,b,a'); \
         for (var i = 0; i < 3; i++) { using a = res('a' + i); if (i == 0) continue; if (i == 1) break; } \
         check('plain', take() === 'a0,a1'); \
         outer: for (var i = 0; i < 2; i++) { using o = res('o' + i); \
             for (var j = 0; j < 2; j++) { using n = res('n' + i + j); \
                 { using m = res('m'); if (j == 0) continue outer; } } } \
         check('labelled continue', take() === 'm,n00,o0,m,n10,o1'); \
         lbl: { using a = res('a'); { using b = res('b'); break lbl; } log.push('no'); } \
         check('labelled block', take() === 'b,a'); \
         outer2: for (;;) { using o = res('o'); for (;;) { using n = res('n'); break outer2; } } \
         check('labelled break', take() === 'n,o'); \
         function ret() { using a = res('a'); log.push('x'); return log.length; } \
         check('return value', ret() === 1 && take() === 'x,a'); \
         check('throw', caught(function () { using a = res('a'); throw 'body'; }) === 'body' && take() === 'a'); \
         function nest() { using a = res('a'); try { using b = res('b'); throw 'x'; } finally { log.push('fin'); } } \
         check('nested finally', caught(nest) === 'x' && take() === 'b,fin,a'); \
         function tf() { try { using a = res('a'); return 'v'; } finally { log.push('f'); } } \
         check('try over scope', tf() === 'v' && take() === 'a,f'); \
         function tf2() { try { using a = res('a'); throw 'e'; } catch (e) { log.push('c' + e); } finally { log.push('f'); } } \
         tf2(); check('try catch finally', take() === 'a,ce,f'); \
         function tf3() { try { using a = res('a', true); return 1; } finally { log.push('f'); } } \
         check('return replaced', caught(tf3) === 'a' && take() === 'a,f');",
    ));
}

/// Every way out of a scope, second half: generators (`return` and `throw` into a suspended
/// scope, a generator never resumed, a re-entered one), a `for`-`of` whose body throws (the
/// resource goes before the iterator's `return`), a `for` head (once, at the end of the
/// loop), a `switch` and a scope in a `case` block.
#[test]
fn every_way_out_of_generators_loops_and_switches_runs_the_methods_in_order() {
    both_ok(&script(
        "\
         function* g1() { using a = res('a'); yield 1; log.push('no'); } \
         var it = g1(); it.next(); var r = it.return(9); \
         check('gen return', r.value === 9 && r.done === true && take() === 'a'); \
         var it2 = g1(); it2.next(); \
         check('gen throw', caught(function () { it2.throw('t'); }) === 't' && take() === 'a'); \
         var it3 = g1(); it3.return(1); check('gen unstarted', take() === ''); \
         function* g2() { using a = res('a'); using b = res('b', true); yield 1; } \
         var it4 = g2(); it4.next(); \
         check('gen return throwing', caught(function () { it4.return(5); }) === 'b' && take() === 'b,a'); \
         (function () { var d = g1(); d.next(); })(); \
         check('gen dropped', take() === ''); \
         function iterable(fail) { return { [Symbol.iterator]() { var i = 0; \
             return { next() { return { done: i++ >= 3, value: res('x' + i, fail) }; }, \
                      return() { log.push('ret'); return {}; } }; } }; } \
         caught(function () { for (using x of iterable(false)) { throw 'body'; } }); \
         check('for-of throw', take() === 'x1,ret'); \
         for (using x of iterable(false)) { break; } check('for-of break', take() === 'x1,ret'); \
         for (using x of iterable(false)) { } check('for-of end', take() === 'x1,x2,x3'); \
         var e5 = caught(function () { for (using x of iterable(true)) { throw 'body'; } }); \
         check('for-of throw suppressed', suppressed(e5, 'x1', 'body') && take() === 'x1,ret'); \
         for (using x = res('h'); log.length < 3; ) { log.push('body'); } \
         check('for head once', take() === 'body,body,body,h'); \
         switch (1) { case 1: { using a = res('a'); break; } case 2: log.push('c2'); } \
         check('switch break', take() === 'a'); \
         switch (1) { case 0: break; default: { using a = res('a'); log.push('d'); } case 2: log.push('c2'); } \
         check('switch fall through', take() === 'd,a,c2'); \
         { using o = res('o'); switch (1) { case 1: { using a = res('a'); break; } } log.push('after'); } \
         check('scope over switch', take() === 'a,after,o'); \
         function* g3() { using a = res('a'); var x = yield 1; log.push('got' + x); using b = res('b'); yield 2; } \
         var it5 = g3(); it5.next(); it5.next('X'); var r5 = it5.return('R'); \
         check('gen second scope entry', r5.value === 'R' && take() === 'gotX,b,a'); \
         function* g4() { using a = res('a'); var it = this.self; try { it.next(); } catch (e) { log.push(e.name); } yield 1; } \
         var o4 = { self: null }; var it6 = g4.call(o4); o4.self = it6; it6.next(); \
         var d = { [Symbol.dispose]() { try { it7.next(); } catch (e) { log.push('re' + e.name); } } }; \
         function* g5() { using a = d; yield 1; } var it7 = g5(); it7.next(); it7.return(1); \
         check('reentrant generator', take() === 'TypeError,reTypeError');",
    ));
}

/// The value of a completion: each snippet with a `using` declaration answers what the same
/// snippet with a `let` answers, as the draft returns the completion of the block through
/// DisposeResources unchanged.
#[test]
fn completion_values_match_a_block_without_using_first_half() {
    completion_snippets(0, 9);
}

/// The second half of the snippets of the test above.
#[test]
fn completion_values_match_a_block_without_using_second_half() {
    completion_snippets(9, 17);
}

/// The snippets `from` to `to` of the table of the two tests above.
fn completion_snippets(from: u32, to: u32) {
    both_ok(&script(
        "var r = res('r'); \
         var snippets = ['{ 1; XX }', '{ XX 2; }', '1; { XX }', 'do { 1; { XX break; } } while (false)', \
             'l: { 3; { XX break l; } }', 'try { 4; { XX } } finally { 5; }', \
             'for (var i = 0; i < 2; i++) { i; XX }', 'switch (1) { case 1: 6; { XX } }', \
             'if (true) { 7; XX }', 'while (true) { 8; { XX break; } }', \
             'do { 9; { XX continue; } } while (false)', '10; { XX 11; { XX } }', \
             'for (var k of [1, 2]) { XX k; }', '12; for (var k of [1]) { XX break; }', \
             '13; try { XX } catch (e) { }', '14; try { throw 0; } catch (e) { XX 15; }', \
             'x: { 16; { XX { XX break x; } } }']; \
         snippets.slice(FROM_INDEX, TO_INDEX).forEach(function (s, n) { \
             var a = eval(s.split('XX').join('using x = r;')); log = []; \
             var b = eval(s.split('XX').join('let x = r;')); \
             check('completion ' + n + ' ' + a + ' ' + b, a === b); });",
    ).replace("FROM_INDEX", &from.to_string()).replace("TO_INDEX", &to.to_string()));
}

/// The completion of a scope left by `break`, `continue`, `return` and `throw` when a method
/// throws: a throw of a method after `break` replaces the break; two methods that throw chain;
/// `undefined` thrown is a throw.
#[test]
fn a_throwing_method_replaces_the_completion_of_the_scope() {
    both_ok(&script(
        "\
         var e1 = caught(function () { l: { using x = res('x', true); break l; } }); \
         check('break replaced', e1 === 'x'); \
         var e2 = caught(function () { for (;;) { using x = res('x', true); break; } }); \
         check('break replaced in loop', e2 === 'x'); \
         var e3 = caught(function () { for (var i = 0; i < 2; i++) { using x = res('x', true); continue; } }); \
         check('continue replaced', e3 === 'x'); \
         var e4 = caught(function () { using a = res('a', true); using b = res('b', true); }); \
         check('two throw', suppressed(e4, 'a', 'b')); log = []; \
         var u = { [Symbol.dispose]() { throw undefined; } }; \
         check('undefined thrown', caught(function () { using x = u; }) === undefined); \
         var e5 = caught(function () { using x = u; throw 'body'; }); \
         check('undefined over body', e5 instanceof SuppressedError && e5.error === undefined && e5.suppressed === 'body'); \
         var e6 = caught(function () { using x = res('x', true); throw undefined; }); \
         check('body undefined', e6 instanceof SuppressedError && e6.error === 'x' && e6.suppressed === undefined); \
         var e7 = caught(function () { using x = res('x', true); return 5; }); \
         check('return replaced', e7 === 'x'); log = []; \
         var e8 = caught(function () { using a = res('a', true); using b = res('b'); using c = res('c', true); \
             throw 'body'; }); \
         check('chain', e8 instanceof SuppressedError && e8.error === 'a' && suppressed(e8.suppressed, 'c', 'body') \
             && take() === 'c,b,a');",
    ));
}

/// The declaration: null and undefined add nothing; a value with no method is a TypeError at the
/// declaration and the resources before it go; the method is read once; the binding is dead in
/// the getter of the method that throws.
#[test]
fn the_declaration_follows_the_draft_first_half() {
    both_ok(&script(
        "{ using a = null; using b = undefined; } check('null', take() === ''); \
         var count = 0; \
         var obj = { get [Symbol.dispose]() { count++; return function () { log.push('d'); }; } }; \
         { using x = obj; check('binding is the value', x === obj); } \
         check('read once', count === 1 && take() === 'd'); \
         var seen = []; \
         { using x = { get [Symbol.dispose]() { try { x; seen.push('init'); } catch (e) { seen.push(e.name); } \
             return function () {}; } }; } \
         check('getter sees the dead zone ' + seen.join(), seen.join() === 'ReferenceError'); \
         function te(v) { return caught(function () { using a = res('a'); using b = v; log.push('no'); }); } \
         [1, 'str', {}, { [Symbol.dispose]: 5 }, { [Symbol.dispose]: undefined }, { [Symbol.dispose]: null }, \
          true, Symbol(), 10n, function () {}, [], { [Symbol.asyncDispose]() {} }].forEach(function (v, n) { \
             var e = te(v); check('type error ' + n, e instanceof TypeError && take() === 'a'); }); \
         function g() { throw 'g'; } \
         check('second declarator throws', caught(function () { using a = res('a'), b = g(); }) === 'g' && take() === 'a');",
    ));
}

/// The declaration, second half: the dead zone, a binding that is constant, the closure that
/// reads it after the disposal, the bodies a scope stands in (static block, arrow, constructors,
/// parameters, `eval`, `arguments`, a generator method).
#[test]
fn the_declaration_follows_the_draft_second_half() {
    both_ok(&script(
        "check('getter throws', caught(function () { using a = res('a'), \
             b = { get [Symbol.dispose]() { throw 'getter'; } }; }) === 'getter' && take() === 'a'); \
         check('dead zone', caught(function () { using x = x; }) instanceof ReferenceError); \
         check('dead zone disposes nothing', take() === ''); \
         check('not assignable', caught(function () { using x = res('x'); x = 1; }) instanceof TypeError && take() === 'x'); \
         var rd; { using x = res('x'); rd = function () { return x; }; } \
         check('closure after disposal', typeof rd() === 'object' && take() === 'x'); \
         class C { static { using a = res('a'); C.v = 1; this.w = 2; } } \
         check('static block', C.v === 1 && C.w === 2 && take() === 'a'); \
         var arrow = () => { using a = res('a'); return 3; }; check('arrow', arrow() === 3 && take() === 'a'); \
         function params(p = 1) { using a = res('a'); return p; } check('params', params() === 1 && take() === 'a'); \
         function ev() { using a = res('a'); return eval('var y = 5; y'); } check('eval var', ev() === 5 && take() === 'a'); \
         function ev2() { using a = res('a'); return eval('a === a') && eval('typeof a'); } \
         check('eval reads binding', ev2() === 'object' && take() === 'a'); \
         class P { constructor() { using a = res('a'); log.push('p'); } } new P(); \
         class Q extends P { constructor() { using b = res('b'); super(); log.push('q'); } } new Q(); \
         check('constructors', take() === 'p,a,p,a,q,b'); \
         function args() { using a = res('a'); return arguments.length; } check('arguments', args(1, 2, 3) === 3 && take() === 'a'); \
         var m = { *gen() { using a = res('a'); yield this === m; } }; \
         check('generator method', m.gen().next().value === true); log = [];",
    ));
}

/// Where `using` is a syntax error by the draft it still is one at run time, and where it is
/// allowed in a function body made at run time it works.
#[test]
fn using_still_refuses_its_wrong_places() {
    both_ok(&script(
        "function se(src) { try { (0, eval)(src); } catch (e) { return e.name; } return 'none'; } \
         ['using x = null;', 'switch (1) { case 1: using x = null; }', 'for (using x in {}) ;', \
          'if (1) using x = null;', 'l: using x = null;', 'while (0) using x = null;', \
          'for (using x of []) using y = null;', 'for (using x = 1, y;;) ;', '{ using x; }', \
          '{ using x = 1, x = 2; }'].forEach(function (s, n) { \
             check('refused ' + n + ' ' + s, se(s) === 'SyntaxError'); }); \
         check('eval direct top', caught(function () { eval('using x = null;'); }) instanceof SyntaxError); \
         check('eval block', se('{ using x = null; }') === 'none'); \
         check('eval function', se('(function () { using x = null; })()') === 'none'); \
         var f = new Function('log', 'using x = { [Symbol.dispose]() { log.push(1); } }; log.push(0);'); \
         var l = []; f(l); check('Function body', l.join() === '0,1');",
    ));
}

/// A throw from where the frame's stack is deep inside the scope: the following statements of
/// the frame run and read their locals, the iterator of a loop in the scope is closed before the
/// list goes. `WITH` is a `with` block in the sloppy run.
fn deep_script(with: &str) -> String {
    let body = "function thrower() { throw 'T'; } function id() { return arguments.length; } \
         function outer(i) { \
             var keep = 'k'; var r; var pre; \
             try { \
                 using a = res('a' + i); pre = 'p'; \
                 switch (i) { \
                     case 0: id(1, 2, thrower()); break; \
                     case 1: r = `${keep}${thrower()}`; break; \
                     case 2: for (var q of { [Symbol.iterator]() { return { \
                         next() { return { done: false, value: 1 }; }, \
                         return() { log.push('ret'); return {}; } }; } }) { thrower(); } break; \
                     case 3: r = { [keep]: 1, [thrower()]: 2 }; break; \
                     case 4: WITH break; \
                     case 5: var [d = thrower()] = []; break; \
                     case 6: r = [keep, [keep, [keep, thrower()]]]; break; \
                     case 7: r = keep + (keep + (thrower())); break; \
                     case 8: r = (function () { return keep; })(thrower()); break; \
                     case 9: for (var k in { a: 1, b: 2 }) { thrower(); } break; \
                     case 10: new id(1, thrower()); break; \
                     case 11: r = keep.concat(...[thrower()]); break; \
                     case 12: { let z = 1; { const y = 2; thrower(); } } break; \
                     case 13: r = [1, 2].map(function (v) { using b = res('b'); thrower(); }); break; \
                     case 14: r = { a: { b: [keep, { c: thrower() }] } }; break; \
                 } \
             } catch (e) { r = e; } \
             var local = [keep, pre, r].join('|'); \
             var after = local + '|' + take(); \
             return after; \
         } \
         for (var i = 0; i <= 14; i++) { \
             var expected = i === 2 ? 'k|p|T|ret,a2' : i === 13 ? 'k|p|T|b,a13' : 'k|p|T|a' + i; \
             var got = outer(i); check('deep ' + i + ' ' + got, got === expected); }";
    script(&body.replace("WITH", with))
}

#[test]
fn a_throw_from_a_deep_stack_leaves_the_frame_consistent_in_sloppy_code() {
    let sloppy = deep_script("with ({ w: 1 }) { thrower(); }");
    assert_eq!(
        support::script::run(limits(), &sloppy),
        ok(),
        "sloppy {sloppy}"
    );
}

/// The same in strict code, where `WITH` is a plain throw.
#[test]
fn a_throw_from_a_deep_stack_leaves_the_frame_consistent_in_strict_code() {
    let strict = format!("\"use strict\";\n{}", deep_script("thrower();"));
    assert_eq!(support::script::run(limits(), &strict), ok(), "strict");
}

/// An `await` inside a scope of an async function, a rejection through it and an async
/// generator returned at a `yield` inside it: the log, read by a later script after the jobs ran.
#[test]
fn a_scope_in_an_async_function_disposes_around_the_await() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let setup = script(
        "var out = []; \
         async function af() { using a = res('A'); await null; log.push('after'); using b = res('B'); await null; return 'r'; } \
         af().then(function (v) { out.push('af ' + v); }); \
         async function rej() { using a = res('R'); await Promise.reject('no'); log.push('unreached'); } \
         rej().then(function () { out.push('rej resolved'); }, function (e) { out.push('rej ' + e); }); \
         async function* ag() { using a = res('G'); yield 1; log.push('unreached2'); } \
         var gen = ag(); \
         gen.next().then(function () { return gen.return('ret'); }).then(function (v) { out.push('ag ' + v.value + v.done); }); \
         async function thr() { using a = res('T', true); using b = res('U'); await null; } \
         thr().then(function () { out.push('thr resolved'); }, function (e) { out.push('thr ' + e); }); \
         0;",
    );
    // the `0` and the verdict: the setup answers `"ok"` unless a check failed before the jobs
    assert_eq!(eval_text(&mut agent, &realm, &setup), ok());
    assert!(matches!(
        agent.perform_microtask_checkpoint().unwrap(),
        HostOutcome::Normal(_)
    ));
    let read = eval_text(
        &mut agent,
        &realm,
        "out.sort().join('|') + ' # ' + log.sort().join();",
    );
    assert_eq!(
        read,
        Outcome::Normal("\"af r|ag rettrue|rej no|thr T # A,B,G,R,T,U,after\"".to_string()),
        "{read:?}"
    );
}

/// The objects `churn` allocates per call, in the text of the script: 40; 4 in the collect mode.
const CHURN: &str = if cfg!(feature = "collect-every-safe-point") {
    "4"
} else {
    "40"
};

/// A collection while the list is out of the frame: three resources that only the scope
/// references (each object is made inline, its method closes over the only reference to a
/// marker); the first method to run asks for a collection and allocates; the later methods read
/// their markers. The same with the body's thrown object pending, and with methods that throw
/// objects, so that a SuppressedError chain is live across a collection.
#[test]
fn a_collection_while_the_list_is_off_the_stack_keeps_every_resource() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gc", 0, gc, false);
    let source = script(
        "function churn() { var a = []; for (var i = 0; i < CHURN; i++) a.push({ i: i, s: 'x' + i, arr: [i, i] }); return a.length; } \
         function mark(tag, force) { var m = { s: tag, arr: [1, 2, 3], nested: { s: tag + '!' } }; \
             return { [Symbol.dispose]() { if (force) { gc(); churn(); gc(); } \
                 log.push(m.s + m.arr.length + m.nested.s); } }; } \
         function plain() { \
             using a = mark('A', false); using b = mark('B', false); using c = mark('C', true); gc(); } \
         plain(); check('plain', take() === 'C3C!,B3B!,A3A!'); \
         function pending() { \
             using a = mark('A', false); using b = mark('B', false); using c = mark('C', true); \
             throw { tag: 'body', deep: { v: [1, 2] } }; } \
         var e1 = caught(pending); \
         check('pending', e1.tag === 'body' && e1.deep.v[1] === 2 && take() === 'C3C!,B3B!,A3A!'); \
         function thrower(name, force) { return { [Symbol.dispose]() { \
             if (force) { gc(); churn(); gc(); } log.push(name); throw { id: name, data: [name, name] }; } }; } \
         function chain() { using a = thrower('a', false); using b = thrower('b', true); using c = thrower('c', true); \
             throw { id: 'body' }; } \
         var e2 = caught(chain); \
         check('chain', e2 instanceof SuppressedError && e2.error.id === 'a' && e2.error.data[1] === 'a' \
             && e2.suppressed instanceof SuppressedError && e2.suppressed.error.id === 'b' \
             && e2.suppressed.suppressed instanceof SuppressedError && e2.suppressed.suppressed.error.id === 'c' \
             && e2.suppressed.suppressed.suppressed.id === 'body' && take() === 'c,b,a'); \
         function declaring() { \
             using a = mark('A', false); gc(); churn(); using b = mark('B', false); gc(); churn(); \
             using c = (gc(), mark('C', true)); gc(); } \
         declaring(); check('declaring', take() === 'C3C!,B3B!,A3A!'); \
         function* gen() { using a = mark('A', false); using b = mark('B', true); yield 1; gc(); yield 2; } \
         var it = gen(); it.next(); gc(); churn(); it.next(); gc(); churn(); it.return(0); \
         check('generator', take() === 'B3B!,A3A!');",
    )
    .replace("CHURN", CHURN);
    assert_eq!(eval_text(&mut agent, &realm, &source), ok());
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The heap after `call` has run equals the heap before it: the box and the list of every scope
/// are credited on every way out. The script is parsed and run once before the first reading.
fn heap_before_and_after(agent: &mut Agent<TestHost>, realm: &Realm, call: &str) -> (u64, u64) {
    let script = parse(agent, realm, call);
    drop(agent.evaluate_script(&script).unwrap());
    agent.collect().unwrap();
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{call}");
    drop(outcome);
    agent.collect().unwrap();
    agent.collect().unwrap();
    (before, agent.heap_bytes().unwrap())
}

/// The passes of the heap test: 400; 2 in the collect mode, where every safe point collects.
const PASSES: u32 = if cfg!(feature = "collect-every-safe-point") {
    2
} else {
    400
};

#[test]
fn the_heap_returns_after_every_way_out_of_a_scope() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    let setup = "var o = { [Symbol.dispose]() {} }; \
         function viaNormal(n) { for (var i = 0; i < n; i++) { { using a = o; } } return n; } \
         function viaBreak(n) { for (var i = 0; i < n; i++) { for (;;) { using a = o; break; } } return n; } \
         function viaContinue(n) { for (var i = 0; i < n; i++) { using a = o; continue; } return n; } \
         function viaReturn(n) { function f() { using a = o; return 1; } for (var i = 0; i < n; i++) f(); return n; } \
         function viaThrow(n) { for (var i = 0; i < n; i++) { try { using a = o; throw 0; } catch (e) {} } return n; } \
         function viaCallThrow(n) { function f() { using a = o; throw 0; } \
             for (var i = 0; i < n; i++) { try { f(); } catch (e) {} } return n; } \
         function viaGenReturn(n) { function* g() { using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); it.next(); it.return(0); } return n; } \
         function viaGenDropped(n) { function* g() { using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); it.next(); } return n; } \
         function viaGenDone(n) { function* g() { using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); it.next(); it.next(); } return n; } \
         function viaGenThrow(n) { function* g() { using a = o; yield 1; } \
             for (var i = 0; i < n; i++) { var it = g(); it.next(); try { it.throw(0); } catch (e) {} } return n; } \
         function viaMethodThrows(n) { var bad = { [Symbol.dispose]() { throw 1; } }; \
             for (var i = 0; i < n; i++) { try { using a = bad; using b = o; throw 2; } catch (e) {} } return n; } \
         function viaForHead(n) { for (var i = 0; i < n; i++) { for (using a = o, b = o; false; ) {} } return n; } \
         function viaForOf(n) { for (var i = 0; i < n; i++) { for (using a of [o, o]) { break; } } return n; } \
         function viaForOfThrow(n) { for (var i = 0; i < n; i++) { try { for (using a of [o, o]) { throw 0; } } catch (e) {} } return n; } \
         function viaMany(n) { for (var i = 0; i < n; i++) { using a = o, b = o, c = o, d = o, e = o; } return n; } \
         function viaSwitch(n) { for (var i = 0; i < n; i++) { switch (1) { case 1: { using a = o; break; } } } return n; } \
         function viaLabel(n) { for (var i = 0; i < n; i++) { l: { using a = o; { using b = o; break l; } } } return n; } \
         0;";
    drop(eval_text(&mut agent, &realm, setup));
    let mut wrong = Vec::new();
    for name in [
        "viaNormal",
        "viaBreak",
        "viaContinue",
        "viaReturn",
        "viaThrow",
        "viaCallThrow",
        "viaGenReturn",
        "viaGenDropped",
        "viaGenDone",
        "viaGenThrow",
        "viaMethodThrows",
        "viaForHead",
        "viaForOf",
        "viaForOfThrow",
        "viaMany",
        "viaSwitch",
        "viaLabel",
    ] {
        let (before, after) =
            heap_before_and_after(&mut agent, &realm, &format!("{name}({PASSES});"));
        if before != after {
            wrong.push(format!("{name}: {before} -> {after}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The yields of the generator test: 200; 8 in the collect mode.
const YIELDS: u32 = if cfg!(feature = "collect-every-safe-point") {
    8
} else {
    200
};

/// A generator that yields many times inside a scope, finished, returned, dropped or left to a
/// throw, holds the heap it held before: the box and the list of its scope are credited once.
#[test]
fn a_generator_that_yields_many_times_in_a_scope_credits_once() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    drop(eval_text(
        &mut agent,
        &realm,
        "var o = { [Symbol.dispose]() {} }; \
         function usingDone(n) { function* g() { using a = o; for (var i = 0; i < n; i++) yield i; } \
             for (var x of g()) {} return n; } \
         function plainDone(n) { function* g() { for (var i = 0; i < n; i++) yield i; } \
             for (var x of g()) {} return n; } \
         function finallyDone(n) { function* g() { try { for (var i = 0; i < n; i++) yield i; } finally {} } \
             for (var x of g()) {} return n; } \
         function usingDropped(n) { function* g() { using a = o; for (;;) yield 1; } \
             var it = g(); for (var i = 0; i < n; i++) it.next(); return n; } \
         function usingReturned(n) { function* g() { using a = o; for (;;) yield 1; } \
             var it = g(); for (var i = 0; i < n; i++) it.next(); it.return(0); return n; } \
         function usingBroken(n) { function* g() { using a = o; for (;;) yield 1; } \
             var k = 0; for (var x of g()) { if (++k >= n) break; } return n; } \
         function usingThrown(n) { function* g() { using a = o; for (;;) yield 1; } \
             var k = 0; try { for (var x of g()) { if (++k >= n) throw 0; } } catch (e) {} return n; } \
         0;",
    ));
    let mut wrong = Vec::new();
    for name in [
        "usingDone",
        "plainDone",
        "finallyDone",
        "usingDropped",
        "usingReturned",
        "usingBroken",
        "usingThrown",
    ] {
        let (before, after) =
            heap_before_and_after(&mut agent, &realm, &format!("{name}({YIELDS});"));
        if before != after {
            wrong.push(format!("{name}: {before} -> {after}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The step budgets of the resumption test: 1,000, 4,000 and 16,000; 100, 200 and 400 in the
/// collect mode.
const RESUME_STEPS: [u64; 3] = if cfg!(feature = "collect-every-safe-point") {
    [100, 200, 400]
} else {
    [1_000, 4_000, 16_000]
};

/// The step budget ends a run that resumes a generator, with a scope or without one, many times:
/// the heap after the termination and a collection is the heap after the first such run and
/// collection, for each budget, with and without the scope. The reading is that of the second of
/// two rounds: the first grows the arenas, whose capacity stays in `heap_bytes()` after a
/// collection (on the base `ae6c7cda` the same run without `using` reads 411,429 before and
/// 755,493 after, 16,000 steps), so a reading across the first round shows capacity and not a
/// leak. The frame of the generator and the list of its scope are credited by the termination.
#[test]
fn a_termination_after_many_resumptions_of_a_scope_generator_leaks_nothing() {
    let mut wrong = Vec::new();
    for (steps, using) in [
        (RESUME_STEPS[0], true),
        (RESUME_STEPS[1], true),
        (RESUME_STEPS[2], true),
        (RESUME_STEPS[2], false),
    ] {
        let mut small = limits();
        small.steps_per_entry = steps;
        let mut agent = agent_with(small).unwrap();
        let realm = realm(&mut agent);
        let scope = if using { "using a = o;" } else { "" };
        drop(eval_text(
            &mut agent,
            &realm,
            &format!(
                "var o = {{ [Symbol.dispose]() {{}} }}; \
                 function run() {{ function* g() {{ {scope} for (;;) {{ yield 1; }} }} \
                     var it = g(); for (;;) it.next(); }} 0;"
            ),
        ));
        let script = parse(&mut agent, &realm, "run();");
        let one = parse(&mut agent, &realm, "1;");
        let mut readings = Vec::new();
        for _round in 0..2 {
            let outcome = agent.evaluate_script(&script).unwrap();
            assert!(matches!(
                outcome,
                HostOutcome::Terminated(Termination::StepBudget)
            ));
            drop(outcome);
            agent.collect().unwrap();
            agent.collect().unwrap();
            readings.push(agent.heap_bytes().unwrap());
        }
        drop(agent.evaluate_script(&one).unwrap());
        agent.collect().unwrap();
        agent.collect().unwrap();
        readings.push(agent.heap_bytes().unwrap());
        if readings[1] != readings[0] || readings[2] != readings[0] {
            wrong.push(format!("{steps} steps, using {using}: {readings:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A termination with scopes live (in the body, and in a method) closes nothing and credits
/// everything: after a collection `live_bytes()` reads what it read before. `heap_bytes()` is
/// not compared: the run of `inLoopScopesDeep();` grew an arena (by 229,376 bytes) at 400 host
/// functions of `task test-realm-sizes`, and the arenas keep their capacity; a charge left
/// behind is in the live reading. Its claim is that nothing stays charged; the reuse of slots
/// is held by the tests that run inside `support::host::assert_the_runs_reuse_their_slots`.
#[test]
fn a_termination_inside_scopes_credits_their_lists() {
    let mut small = limits();
    small.steps_per_entry = if cfg!(feature = "collect-every-safe-point") {
        300
    } else {
        20_000
    };
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    drop(eval_text(
        &mut agent,
        &realm,
        "var o = { [Symbol.dispose]() {} }, spin = { [Symbol.dispose]() { for (;;) {} } }; \
         function inBody() { using a = o; using b = o; { using c = o; for (;;) {} } } \
         function inMethod() { using a = o; using b = spin; using c = o; } \
         function inGen() { function* g() { using a = o; for (;;) { yield 1; } } for (var x of g()) {} } \
         function inGenPlain() { function* g() { for (;;) { yield 1; } } for (var x of g()) {} } \
         function inGenFinally() { function* g() { try { for (;;) { yield 1; } } finally { } } for (var x of g()) {} } \
         function inGenBody() { function* g() { using a = o; yield 1; for (;;) {} } for (var x of g()) {} } \
         function inGenBodyPlain() { function* g() { yield 1; for (;;) {} } for (var x of g()) {} } \
         function inGenManual() { function* g() { using a = o; for (;;) { yield 1; } } var it = g(); for (;;) it.next(); } \
         function inGenScopes() { function* g() { for (;;) { { using a = o; } yield 1; } } for (var x of g()) {} } \
         function inLoopScopes() { for (;;) { using a = o; } } \
         function inLoopScopesDeep() { function f() { for (;;) { using a = o; } } f(); } \
         function inGenTwice() { function* g() { using a = o; yield 1; yield 2; for (;;) {} } var it = g(); it.next(); it.next(); it.next(); } \
         0;",
    ));
    let mut wrong = Vec::new();
    for call in [
        "inLoopScopes();",
        "inLoopScopesDeep();",
        "inGenTwice();",
        "inBody();",
        "inMethod();",
        "inGenBody();",
        "inGenBodyPlain();",
    ] {
        let script = parse(&mut agent, &realm, call);
        agent.collect().unwrap();
        agent.collect().unwrap();
        let before = agent.live_bytes().unwrap();
        let outcome = agent.evaluate_script(&script).unwrap();
        assert!(
            matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
            "{call}"
        );
        drop(outcome);
        assert_eq!(agent.state(), AgentState::Alive);
        agent.collect().unwrap();
        agent.collect().unwrap();
        let after = agent.live_bytes().unwrap();
        if before != after {
            wrong.push(format!("{call}: {before} -> {after}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The room of the recursion test over the realm: 512 KiB; 160 KiB in the collect mode.
const RECURSION_ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    160 * 1_024
} else {
    512 * 1_024
};

/// A recursion whose every frame holds a scope ends in the memory budget, with the heap within
/// it, and the heap after the termination and a collection is what it was.
#[test]
fn a_recursion_of_scopes_ends_in_the_memory_budget_and_credits_every_frame() {
    let mut probe = agent_with(limits()).unwrap();
    let probe_realm = realm(&mut probe);
    probe.collect().unwrap();
    let base = probe.heap_bytes().unwrap();
    drop(probe_realm);
    let mut small = limits();
    small.memory_bytes = base + RECURSION_ROOM;
    small.frame_depth = 1_000_000;
    small.steps_per_entry = 1 << 30;
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    drop(eval_text(
        &mut agent,
        &realm,
        "var o = { [Symbol.dispose]() {} }; function r(n) { using a = o; return r(n + 1) + 1; } 0;",
    ));
    let script = parse(&mut agent, &realm, "r(0);");
    agent.collect().unwrap();
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
        "ended in the memory budget"
    );
    drop(outcome);
    assert!(agent.heap_bytes().unwrap() <= base + RECURSION_ROOM);
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before);
}

/// The frame depth of the tail-call tests, and of the recursion that is no tail call: 64; 24 in
/// the collect mode, where each call collects the heap at every safe point.
const TAIL_DEPTH: u32 = if cfg!(feature = "collect-every-safe-point") {
    24
} else {
    64
};

/// The frame depth of the test of the tail calls after a scope, and its depth of recursion: 64
/// and 2,000; 12 and 16 in the collect mode (the depth of the recursion is past the frame
/// depth either way).
const TAIL_AFTER: (u32, u32) = if cfg!(feature = "collect-every-safe-point") {
    (12, 16)
} else {
    (64, 2_000)
};

/// Ruling 19: a `return f()` in a scope is no tail call (a recursion past the frame depth is a
/// RangeError, each frame's resource goes on the way out).
#[test]
fn a_return_of_a_call_in_a_scope_is_not_a_tail_call() {
    let mut small = limits();
    small.frame_depth = TAIL_DEPTH;
    small.steps_per_entry = 1 << 30;
    let blocked = "\"use strict\"; var entered = 0, disposed = 0; \
         var o = { [Symbol.dispose]() { disposed++; } }; \
         function f(n) { entered++; using x = o; if (n === 0) return 0; return f(n - 1); } \
         function inner(n) { entered++; { using x = o; if (n === 0) return 0; return inner(n - 1); } } \
         function deep(fn) { var e; try { fn(150); } catch (x) { e = x; } \
             while (e instanceof SuppressedError) e = e.error; return e; } \
         var e1 = deep(f), n1 = entered, d1 = disposed; entered = 0; disposed = 0; \
         var e2 = deep(inner), n2 = entered, d2 = disposed; \
         e1 instanceof RangeError && e2 instanceof RangeError && n1 > 10 && n1 - d1 <= 1 && d1 > 10 \
             && n2 > 10 && n2 - d2 <= 1;";
    assert_eq!(
        support::script::run(small, blocked),
        Outcome::Normal("true".to_string())
    );
}

/// Ruling 19: a `return f()` after the block of a scope (and after a `for` head and a `try`
/// that hold one) is a tail call again: a recursion past the frame depth ends in the value.
#[test]
fn a_return_of_a_call_after_a_scope_is_a_tail_call() {
    let mut small = limits();
    small.frame_depth = TAIL_AFTER.0;
    small.steps_per_entry = 1 << 30;
    let n = TAIL_AFTER.1;
    let after = format!(
        "\"use strict\"; var disposed = 0; var o = {{ [Symbol.dispose]() {{ disposed++; }} }}; \
         function g(n) {{ {{ using x = o; }} if (n === 0) return 'done'; return g(n - 1); }} \
         function h(n) {{ for (using x = o; false; ) {{}} if (n === 0) return 'done'; return h(n - 1); }} \
         function k(n) {{ try {{ using x = o; }} finally {{ }} if (n === 0) return 'done'; return k(n - 1); }} \
         g({n}) === 'done' && disposed === {a} && h({n}) === 'done' && disposed === {b} \
             && k({n}) === 'done' && disposed === {c};",
        a = n + 1,
        b = 2 * (n + 1),
        c = 3 * (n + 1)
    );
    assert_eq!(
        support::script::run(small, &after),
        Outcome::Normal("true".to_string())
    );
}

/// The site of an uncaught throw (`last_entry_error_site`) across a disposal (decision 13): a
/// throw the disposal lets stand keeps the site where it arose, the body's `throw` when no
/// method threw (even when a method threw and caught a value of its own, the same site a `try`
/// with an empty `finally` leaves) and the method's own `throw` when it threw with none pending;
/// the SuppressedError the disposal makes when a method throws over a pending throw is a new
/// throw and is sited at the scope that raises it, the span of the function or block.
#[test]
fn the_site_of_an_uncaught_throw_stands_across_a_disposal() {
    fn site(source: &str) -> Option<(u32, u32)> {
        let mut agent = agent_with(limits()).unwrap();
        let realm = realm(&mut agent);
        let Parsed::Parsed(script) = agent
            .parse_script(&realm, Source::Utf8(source), None)
            .unwrap()
        else {
            panic!("{source:?} did not parse");
        };
        assert!(
            matches!(agent.evaluate_script(&script), Ok(HostOutcome::Throw(_))),
            "{source:?} did not throw"
        );
        let site = agent.last_entry_error_site().unwrap()?;
        Some((site.line, site.column))
    }
    let clean = "var o = { [Symbol.dispose]() { try { throw 9; } catch (e) {} } };\n\
         function f() {\n  using a = o;\n  throw 1;\n}\nf();";
    let plain = "function f() {\n  try {\n    throw 1;\n  } finally {}\n}\nf();";
    let called = "var o = { [Symbol.dispose]() { g(); } };\n\
         function g() { try { throw 9; } catch (e) {} }\n\
         function f() {\n  using a = o;\n  throw 1;\n}\nf();";
    let plain_method = "var o = { [Symbol.dispose]() {} };\n\
         function f() {\n  using a = o;\n  throw 1;\n}\nf();";
    let block = "var o = { [Symbol.dispose]() {} };\n\
         function f() {\n  {\n    using a = o;\n    throw 1;\n  }\n}\nf();";
    let null_resource = "function f() {\n  using a = null;\n  throw 1;\n}\nf();";
    let plain_call = "var o = { m() {} };\nfunction f() {\n  try {\n    throw 1;\n  } finally { o.m(); }\n}\nf();";
    let over_body = "var o = { [Symbol.dispose]() {\n  throw 2;\n} };\nfunction f() {\n  using a = o;\n  throw 1;\n}\nf();";
    let alone =
        "var o = { [Symbol.dispose]() {\n  throw 2;\n} };\nfunction f() {\n  using a = o;\n}\nf();";
    let block_over = "var o = { [Symbol.dispose]() {\n  throw 2;\n} };\nfunction f() {\n  {\n    using a = o;\n    throw 1;\n  }\n}\nf();";
    let both_throw = "var o = { [Symbol.dispose]() {\n  throw 2;\n} };\nfunction f() {\n  using a = o;\n  using b = o;\n}\nf();";
    let mut wrong = Vec::new();
    for (name, source, expected) in [
        ("a null resource", null_resource, Some((3, 3))),
        ("a try with a call in its finally", plain_call, Some((4, 5))),
        ("a clean disposal", clean, Some((4, 3))),
        ("the same with a try", plain, Some((3, 5))),
        ("a method that calls", called, Some((5, 3))),
        ("an empty method", plain_method, Some((4, 3))),
        ("a block", block, Some((5, 5))),
        ("a method that throws, none pending", alone, Some((2, 3))),
        (
            "a method that throws, a throw pending",
            over_body,
            Some((4, 1)),
        ),
        ("the same in a block", block_over, Some((5, 3))),
        ("two methods that throw", both_throw, Some((4, 1))),
    ] {
        let got = site(source);
        if got != expected {
            wrong.push(format!("{name}: {got:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

thread_local! {
    /// The dispose methods that ran and the declarations that completed, in the sweep test.
    static RAN: Cell<u32> = const { Cell::new(0) };
    static DECLARED: Cell<u32> = const { Cell::new(0) };
}

/// The host function `bump`: a dispose method ran.
fn bump(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    RAN.with(|ran| ran.set(ran.get() + 1));
    Ok(Value::Undefined)
}

/// The host function `declared`: a declaration of the scope completed.
fn declared(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    DECLARED.with(|declared| declared.set(declared.get() + 1));
    Ok(Value::Undefined)
}

/// The resources of the scope of the sweep test.
const SWEPT: u32 = 20;

/// The step of the sweep over rooms, in bytes: 16; 512 in the collect mode, which collects the
/// whole heap at every safe point and keeps both ends of the sweep.
const SWEEP_STEP: u64 = if cfg!(feature = "collect-every-safe-point") {
    512
} else {
    16
};

/// What one entry of the sweep reads: the outcome of the run of the scope, the dispose methods
/// and the declarations of that run, and the heap after it, the two collections and the
/// give-back of the host's charge.
type Reading = (HostOutcome<Value>, u32, u32, u64);

/// The agent of the sweep: a realm that holds `bump` and `declared`, the function `run` of a
/// scope of [`SWEPT`] `using` declarations, and its call parsed.
struct Sweep {
    agent: Agent<TestHost>,
    realm: Realm,
    call: swell::Script,
}

impl Sweep {
    /// The agent, realm, function and call, or `None` when the budget refuses one.
    fn new() -> Option<Sweep> {
        let mut agent = agent_with(limits()).ok()?;
        let HostOutcome::Normal(realm) =
            support::host::create_realm(&mut agent, None, None).ok()?
        else {
            return None;
        };
        define_function(&mut agent, &realm, "bump", 0, bump, false);
        define_function(&mut agent, &realm, "declared", 0, declared, false);
        let declarations: String = (1..=SWEPT)
            .map(|i| format!("using r{i} = o; declared(); "))
            .collect();
        let source = format!(
            "var o = {{ [Symbol.dispose]() {{ bump(); }} }}; \
             function run() {{ {declarations} }}"
        );
        let mut parse = |text: &str| {
            let Parsed::Parsed(script) =
                agent.parse_script(&realm, Source::Utf8(text), None).ok()?
            else {
                return None;
            };
            Some(script)
        };
        let setup = parse(&source)?;
        let call = parse("run();")?;
        let HostOutcome::Normal(_) = agent.evaluate_script(&setup).ok()? else {
            return None;
        };
        Some(Sweep { agent, realm, call })
    }

    /// The function run once with exactly `room` bytes of the memory budget free (the host's
    /// charge, given back at the end) after the collections of the run before, and two
    /// collections after it. `None` when something outside the run is refused.
    fn run(&mut self, room: u64) -> Option<Reading> {
        let agent = &mut self.agent;
        let free = limits()
            .memory_bytes
            .checked_sub(agent.heap_bytes().ok()?)?;
        let leave = free.checked_sub(room)?;
        let held = agent
            .with_cx(&self.realm, |cx| cx.charge_host_bytes(leave))
            .ok()?
            .ok()?;
        RAN.with(|ran| ran.set(0));
        DECLARED.with(|declared| declared.set(0));
        let outcome = match agent.evaluate_script(&self.call).ok()? {
            HostOutcome::Normal(_) => HostOutcome::Normal(Value::Undefined),
            HostOutcome::Terminated(termination) => HostOutcome::Terminated(termination),
            HostOutcome::Throw(_) => return None,
        };
        let (ran, done) = (RAN.with(Cell::get), DECLARED.with(Cell::get));
        agent.collect().ok()?;
        agent.collect().ok()?;
        agent.credit_host_bytes(held).ok()?;
        Some((outcome, ran, done, agent.heap_bytes().ok()?))
    }
}

/// A memory budget that refuses the growth of the list of a scope at each of its first [`SWEPT`]
/// resources: after a run with room to spare (its heap is the reference), the sweep over rooms
/// (the memory budget left free, exact, by the host's charge), in steps of [`SWEEP_STEP`] from
/// none to the least that runs the scope to its end, ends the run in the memory-budget
/// termination at some resource or runs it through; a termination runs no dispose method (it
/// closes nothing), leaves the agent alive for the next run, and gives back what the run held:
/// the heap after the run, the collections and the give-back of the host's charge is the
/// reference. The test prints the declaration counts the refusals stand at and requires each of
/// 0 to [`SWEPT`] - 1 among them (the growth of the list from 0, at 16, and the room of each
/// push between; in the collect mode both ends, 0 and the disposal after the last), and all `using` declarations
/// to complete in the last run.
#[test]
fn a_memory_budget_that_refuses_the_list_at_each_growth_runs_no_method_and_leaks_nothing() {
    let mut sweep = Sweep::new().unwrap();
    // The first run grows the arenas, whose capacity stays in the heap: the reference is the second.
    sweep.run(16 * 1_024).unwrap();
    let Some((HostOutcome::Normal(_), SWEPT, SWEPT, reference)) = sweep.run(16 * 1_024) else {
        panic!("the scope does not run to its end with room to spare");
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut wrong = Vec::new();
    let mut finished = None;
    let mut room = 0;
    while room < 64 * 1_024 {
        match sweep.run(room) {
            Some((HostOutcome::Normal(_), ran, declared, after)) => {
                if (ran, declared, after) != (SWEPT, SWEPT, reference) {
                    wrong.push(format!("room {room}: normal run, {ran} {declared} {after}"));
                }
                finished = Some(room);
                break;
            }
            Some((HostOutcome::Terminated(Termination::MemoryBudget), ran, declared, after)) => {
                seen.insert(declared);
                if ran != 0 {
                    wrong.push(format!(
                        "room {room}: {declared} declared, {ran} methods ran"
                    ));
                }
                if after != reference {
                    wrong.push(format!(
                        "room {room}: heap {after}, after a run to its end {reference}"
                    ));
                }
            }
            Some((other, ..)) => wrong.push(format!("room {room}: {other:?}")),
            None => wrong.push(format!("room {room}: refused outside the runs")),
        }
        room += SWEEP_STEP;
    }
    println!("refusals at declaration counts {seen:?}; the run ends at room {finished:?}");
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(finished.is_some(), "no room ran the script to its end");
    let wanted: &[u32] = if cfg!(feature = "collect-every-safe-point") {
        &[0, SWEPT]
    } else {
        &[
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
        ]
    };
    for count in wanted {
        assert!(seen.contains(count), "no refusal at {count}: {seen:?}");
    }
}

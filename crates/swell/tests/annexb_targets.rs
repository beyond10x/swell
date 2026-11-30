//! Two web-compatibility forms of Annex B in non-strict code: a call as an assignment, update or
//! loop target (`#sec-runtime-errors-for-function-call-assignment-targets`: the call is
//! evaluated, then a `ReferenceError` is thrown where the reference would be put, and the right
//! side is never evaluated) and the initializer of a `var` in a for-in head
//! (`#sec-initializers-in-forin-statement-heads`: evaluated and assigned once, before the head's
//! expression). Written by `story:annexb-for-in-initializer-and-call-targets`. Run also with the
//! feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, limits, realm};
use support::script::{Outcome, describe, eval, run};

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// The steps of the entry that evaluates `source` in a fresh agent and realm.
fn steps_of(source: &str) -> u64 {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let completion = eval(&mut agent, &realm, source);
    let steps = agent.last_entry_steps().unwrap();
    let outcome = describe(&mut agent, &realm, completion);
    assert!(
        matches!(outcome, Outcome::Normal(_)),
        "{source}: {outcome:?}"
    );
    steps
}

/// A script that runs `target` in a `try` after the declarations of `f`, which counts one in
/// `n`, and `g`, which counts ten: the answer is whether a `ReferenceError` was caught and the
/// count.
fn probe(target: &str) -> String {
    format!(
        "var n = 0; function f() {{ n += 1; return {{}}; }} function g() {{ n += 10; return 1; }} \
         var r; try {{ {target} }} catch (e) {{ r = e instanceof ReferenceError; }} r + \":\" + n"
    )
}

/// `#sec-runtime-errors-for-function-call-assignment-targets`: `f() = g()`, `f() += g()`, the
/// two updates before and after, and a for-in or for-of whose head is a call each call `f` once,
/// throw a `ReferenceError`, and never call `g`; a loop over nothing never evaluates its head's
/// call. The throw is a step of its own, and the right side, which the code holds but never
/// reaches, spends none.
#[test]
fn a_call_target_throws_a_reference_error_without_evaluating_the_right_side() {
    for target in [
        "f() = g();",
        "f() += g();",
        "f() **= g();",
        "f()++;",
        "++f();",
        "f()--;",
        "--f();",
        "for (f() in { a: 1, b: 2 }) g();",
        "for (f() of [1, 2]) g();",
        "(f()) = g();",
    ] {
        let outcome = run(limits(), &probe(target));
        assert_eq!(outcome, normal("\"true:1\""), "{target}");
    }
    for target in ["for (f() in {}) g();", "for (f() of []) g();"] {
        let outcome = run(limits(), &probe(target));
        assert_eq!(outcome, normal("\"undefined:0\""), "{target}");
    }
    let declarations = "function f() { return {}; } function g() { return 1; } ";
    let ignored = steps_of(&format!(
        "{declarations}try {{ f() = g(); }} catch (e) {{}}"
    ));
    let plain = steps_of(&format!("{declarations}try {{ f() = 1; }} catch (e) {{}}"));
    let called = steps_of(&format!("{declarations}try {{ f(); }} catch (e) {{}}"));
    println!("steps: f() = g() {ignored}, f() = 1 {plain}, f() {called}");
    assert_eq!(ignored, plain, "the right side was evaluated");
    assert!(ignored > called, "the throw was not charged a step");
}

/// `#sec-initializers-in-forin-statement-heads`: `function t() { for (var a = 7 in {}) {} return
/// a; }` answers 7 with the `var` hoisted (read above the loop it is `undefined`), the
/// initializer is evaluated once for a loop of three keys and before the head's expression, an
/// anonymous function in it takes the name of the `var`, and a script's `var` is a property of
/// the global object. Strict code, a `let` and a pattern keep their early errors.
#[test]
fn a_for_in_initializer_var_is_hoisted_and_assigned_once() {
    for (source, expected) in [
        (
            "function t() { for (var a = 7 in {}) {} return a; } t()",
            "7",
        ),
        (
            "function t() { var before = a; for (var a = 7 in {}) {} return before; } t()",
            "undefined",
        ),
        (
            "function t() { var n = 0; for (var a = (n++, 1) in { x: 0, y: 0, z: 0 }) {} \
             return n; } t()",
            "1",
        ),
        (
            "function t() { var seen; for (var a = 5 in seen = a, {}) {} return seen; } t()",
            "5",
        ),
        (
            "function t() { for (var h = function () {} in {}) {} return h.name; } t()",
            "\"h\"",
        ),
        (
            "for (var g = 3 in {}) {} g + \":\" + Object.getOwnPropertyNames(globalThis).includes(\"g\")",
            "\"3:true\"",
        ),
        (
            "function t() { for (var a = 7 in { k: 0 }) {} return a; } t()",
            "\"k\"",
        ),
    ] {
        assert_eq!(run(limits(), source), normal(expected), "{source}");
    }
    for source in [
        "\"use strict\"; for (var a = 0 in {}) {}",
        "for (let a = 0 in {}) {}",
        "for (var [a] = 0 in {}) {}",
        "for (var a = 0 of []) {}",
    ] {
        assert!(
            matches!(run(limits(), source), Outcome::Errors(_)),
            "{source}"
        );
    }
}

/// What runs for a call as a target.
mod calls {

    use crate::support;

    use support::host::limits;
    use support::script::{Outcome, run};

    const PRELUDE: &str = "var log = []; \
    function f() { log.push('f'); return {}; } \
    function g() { log.push('g'); return 1; } \
    function thrower() { log.push('t'); throw new TypeError('own'); } \
    function t(fn) { try { fn(); return 'ok'; } catch (e) { \
        return (e.constructor === ReferenceError) ? 'RE' : (e.name || String(e)); } } ";

    fn quoted(s: &str) -> Outcome {
        Outcome::Normal(format!("{s:?}"))
    }

    /// The body in a function called through `t`, with the log after it.
    fn in_t(body: &str) -> String {
        format!("{PRELUDE} t(function () {{ {body} }}) + ':' + log.join('')")
    }

    const CALL_TARGETS: &[(&str, &str)] = &[
        ("f() = g();", "RE:f"),
        ("f() += g();", "RE:f"),
        ("f() -= g();", "RE:f"),
        ("f() **= g();", "RE:f"),
        ("f() >>>= g();", "RE:f"),
        ("f()++;", "RE:f"),
        ("++f();", "RE:f"),
        ("f()--;", "RE:f"),
        ("--f();", "RE:f"),
        ("var x = f()++;", "RE:f"),
        ("var x = ++f();", "RE:f"),
        ("var x = 1 + (f()++) + g();", "RE:f"),
        ("var x = [1, 2, f()++, g()];", "RE:f"),
        ("var x = { a: f()--, b: g() };", "RE:f"),
        ("g(f()++);", "RE:f"),
        ("var x = `${f()++}`;", "RE:f"),
        ("var o = {}; o[f()++] = g();", "RE:f"),
        ("var x = typeof (f() = 1);", "RE:f"),
        ("var x = typeof f()++;", "RE:f"),
        ("var x = (f() = 1) + g();", "RE:f"),
        ("g(f() = 1, 2);", "RE:f"),
        ("var a = 1; var x = a ? f() = 1 : 2;", "RE:f"),
        ("var a = 0; var x = a ? 2 : f()++;", "RE:f"),
        ("var a = 0; var x = a || (f() = 1);", "RE:f"),
        ("var a = 1; var x = a && f()++;", "RE:f"),
        ("var a = null; var x = a ?? (f() += 1);", "RE:f"),
        ("var x = (1, f() = 2, 3);", "RE:f"),
        ("var x = f() = g() = 3;", "RE:f"),
        ("if (f() = 1) g();", "RE:f"),
        ("for (var i = 0; i < 2; f()++) g();", "RE:gf"),
        ("switch (1) { case f()++: g(); }", "RE:f"),
        ("delete f();", "ok:f"),
        ("for (f() in { a: 1, b: 2 }) g();", "RE:f"),
        ("for (f() in {}) g();", "ok:"),
        ("for (f() in null) g();", "ok:"),
        ("for (f() in undefined) g();", "ok:"),
        ("for (f() of [1, 2]) g();", "RE:f"),
        ("for (f() of []) g();", "ok:"),
        ("for (f() of [1]) { break; }", "RE:f"),
        (
            "lbl: for (var i of [1, 2]) { for (f() of [1]) { continue lbl; } }",
            "RE:f",
        ),
        (
            "for (var i of [1, 2, 3]) { try { for (f() of [1, 2]) { g(); } } catch (e) { log.push('c'); } }",
            "ok:fcfcfc",
        ),
        (
            "for (var i of [1, 2]) { try { for (f() in { a: 1, b: 2 }) { g(); } } catch (e) { log.push('c'); } }",
            "ok:fcfc",
        ),
        (
            "for (var i = 0; i < 3; i++) { try { f()++; } catch (e) { log.push('c'); } }",
            "ok:fcfcfc",
        ),
        ("thrower() = g();", "TypeError:t"),
        ("thrower()++;", "TypeError:t"),
        ("thrower() += g();", "TypeError:t"),
        ("for (thrower() in { a: 1 }) ;", "TypeError:t"),
        ("for (thrower() of [1]) ;", "TypeError:t"),
        ("(function () { log.push('u'); })() = 1;", "RE:u"),
        ("f(...[log.push('a'), log.push('b')]) = 1;", "RE:abf"),
        ("f()() = 1;", "TypeError:f"),
        ("f().x = g();", "ok:fg"),
        ("f().x++;", "ok:f"),
        ("(f()) = g();", "RE:f"),
        ("((f()))++;", "RE:f"),
        ("++(f());", "RE:f"),
        ("with ({}) { f() = 1; }", "RE:f"),
        ("eval('log.push(\"e\")') = 1;", "RE:e"),
        ("eval('log.push(\"e\")')++;", "RE:e"),
        (
            "var q = 1; try { eval('q++') = 1; } catch (e) {} log.push(q);",
            "ok:2",
        ),
        (
            "try { eval('var zz = 5') = 1; } catch (e) {} log.push(typeof zz);",
            "ok:number",
        ),
        (
            "{ let q = 1; try { (() => ++q)() = 1; } catch (e) {} log.push(q); }",
            "ok:2",
        ),
        (
            "var q = 1; try { (function () { q += 10; })() += 1; } catch (e) {} log.push(q);",
            "ok:11",
        ),
        (
            "var q = 1; try { for ((() => { q++; return {}; })() in { a: 1, b: 2 }) ; } catch (e) {} log.push(q);",
            "ok:2",
        ),
        (
            "var q = 1; try { for ((() => { q++; return {}; })() of [1, 2]) ; } catch (e) {} log.push(q);",
            "ok:2",
        ),
        (
            "var o = { m() { log.push(this === o); return {}; } }; o.m() = 1;",
            "RE:true",
        ),
        (
            "var base = { m() { log.push('sm'); return {}; } }; \
         var d = { __proto__: base, k() { super.m() = 1; } }; d.k();",
            "RE:sm",
        ),
        (
            "var base = { m() { log.push('sm'); return {}; } }; \
         var d = { __proto__: base, k() { super.m()++; } }; d.k();",
            "RE:sm",
        ),
        (
            "function* gen() { try { f(yield 1) = 1; } catch (e) { yield (e.constructor === ReferenceError); } } \
         var it = gen(); it.next(); log.push(it.next(5).value);",
            "ok:ftrue",
        ),
        (
            "function* gen() { for (f() of [1]) {} } \
         try { gen().next(); } catch (e) { log.push(e.constructor === ReferenceError); }",
            "ok:ftrue",
        ),
        (
            "function* gen() { f() += yield 1; } \
         try { var it = gen(); it.next(); it.next(2); } catch (e) { log.push(e.constructor === ReferenceError); }",
            "ok:ftrue",
        ),
        (
            "function* gen() { var x = f()++ + (yield 1); } \
         try { var it = gen(); it.next(); it.next(2); } catch (e) { log.push(e.constructor === ReferenceError); }",
            "ok:ftrue",
        ),
        (
            "try { try { f()++; } finally { log.push('fin'); } } catch (e) { log.push('c'); }",
            "ok:ffinc",
        ),
        (
            "try { for (f() of [1]) { } } finally { log.push('fin'); }",
            "RE:ffin",
        ),
        (
            "var closed = 0; var it = { [Symbol.iterator]() { return { next() { return { value: 1, done: false }; }, \
         return() { closed++; return {}; } }; } }; \
         try { for (f() of it) g(); } catch (e) { log.push(e.constructor === ReferenceError); } log.push(closed);",
            "ok:ftrue1",
        ),
        (
            "var closed = 0; var it = { [Symbol.iterator]() { return { next() { return { value: 1, done: true }; }, \
         return() { closed++; return {}; } }; } }; \
         for (f() of it) g(); log.push(closed);",
            "ok:0",
        ),
        (
            "var closed = 0; var it = { [Symbol.iterator]() { return { next() { return { value: 1, done: false }; }, \
         return() { closed++; throw new RangeError('r'); } }; } }; \
         try { for (f() of it) g(); } catch (e) { log.push(e.constructor === ReferenceError); } log.push(closed);",
            "ok:ftrue1",
        ),
        (
            "var r = []; try { f() = 1; } catch (e) { r.push(e instanceof ReferenceError, typeof e.message, e.message.length > 0); } \
         log.push(r.join());",
            "ok:ftrue,string,true",
        ),
        (
            "log.push((function () { try { Function('f() = 1')(); return 'no'; } catch (e) { return e.constructor === ReferenceError; } })());",
            "ok:ftrue",
        ),
        (
            "log.push((function () { try { Function('f()++')(); return 'no'; } catch (e) { return e.constructor === ReferenceError; } })());",
            "ok:ftrue",
        ),
        (
            "log.push((function () { try { Function('\"use strict\"; f() = 1'); return 'no'; } catch (e) { return e.constructor === SyntaxError; } })());",
            "ok:true",
        ),
        (
            "log.push((function () { try { (0, eval)('f() = 1'); return 'no'; } catch (e) { return e.constructor === ReferenceError; } })());",
            "ok:ftrue",
        ),
        (
            "log.push((function () { 'use strict'; try { eval('f() = 1'); return 'no'; } catch (e) { return e.constructor === SyntaxError; } })());",
            "ok:true",
        ),
        (
            "log.push((function () { try { eval('\"use strict\"; f() = 1'); return 'no'; } catch (e) { return e.constructor === SyntaxError; } })());",
            "ok:true",
        ),
        (
            "log.push((function () { try { new Function('a = f() = 1', 'return a')(); return 'no'; } catch (e) { return e.constructor === ReferenceError; } })());",
            "ok:ftrue",
        ),
        (
            "async function a1() { f() = await 1; } async function a2() { for await (f() of [1]) {} } \
         async function a3() { f(await 1)++; } function* g3() { f() += yield; f()++; for (f() of [yield]) ; } \
         function h1() { var x = f()++ + (f() = class { static s = 1; }); return x; } \
         function h2() { return f() = function () { return arguments; }; } \
         log.push(t(h1), t(h2), t(function () { g3().next(); }), typeof a1(), typeof a2(), typeof a3());",
            "ok:ffffREREREobjectobjectobject",
        ),
    ];

    /// Await, `for await` and async generators with a call target and an initializer: the iterator
    /// is closed, the reference taken before an `await` survives it.
    #[test]
    fn async_call_targets_and_initializers() {
        use support::host::{agent, realm};
        use support::script::eval_text;
        let mut agent = agent().unwrap();
        let realm = realm(&mut agent);
        let source = "var log1 = [], log2 = [], log3 = [], log4 = [], log5 = [], log6 = []; \
        function f() { log1.push('f'); return {}; } \
        var it = { [Symbol.asyncIterator]() { return { next() { return Promise.resolve({ value: 1, done: false }); }, \
            return() { log1.push('ret'); return Promise.resolve({}); } }; } }; \
        (async function () { try { for await (f() of it) log1.push('body'); } \
            catch (e) { log1.push(e.constructor === ReferenceError); } log1.push('after'); })(); \
        (async function () { try { (function () { log2.push('g'); return {}; })(await 1) = 1; } \
            catch (e) { log2.push('c' + (e.constructor === ReferenceError)); } })(); \
        (async function () { var o = { a: 0 }; with (o) { for (var a = await 7 in {}) ; } \
            log3.push('w' + o.a + typeof a); })(); \
        (async function () { for (var a = await 2 in {}) ; log4.push('v' + a); })(); \
        (async function () { for await (f() of []) ; log5.push('empty'); })(); \
        async function* ag() { for (var a = yield 1 in {}) ; return a; } \
        var g = ag(); g.next().then(() => g.next(8)).then(r => log6.push('ag' + r.value));";
        match eval_text(&mut agent, &realm, source) {
            Outcome::Normal(_) => {}
            other => panic!("{other:?}"),
        }
        for _ in 0..4 {
            agent.perform_microtask_checkpoint().unwrap();
        }
        let log = eval_text(
            &mut agent,
            &realm,
            "[log1, log2, log3, log4, log5, log6].map(l => l.join()).join('|')",
        );
        assert_eq!(
            log,
            Outcome::Normal("\"f,ret,true,after|g,ctrue|w7undefined|v2|empty|ag8\"".to_string())
        );
    }

    fn call_targets_chunk(part: usize, parts: usize) {
        let mut failures = Vec::new();
        for (body, expected) in CALL_TARGETS.iter().skip(part).step_by(parts) {
            let source = in_t(body);
            let found = run(limits(), &source);
            if found != quoted(expected) {
                failures.push(format!(
                    "{body}\n    expected {expected:?}\n    found    {found:?}"
                ));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn call_targets_run_as_specified_part_0() {
        call_targets_chunk(0, 4);
    }

    #[test]
    fn call_targets_run_as_specified_part_1() {
        call_targets_chunk(1, 4);
    }

    #[test]
    fn call_targets_run_as_specified_part_2() {
        call_targets_chunk(2, 4);
    }

    #[test]
    fn call_targets_run_as_specified_part_3() {
        call_targets_chunk(3, 4);
    }
}

/// What the initializer of a for-in head does.
mod initializers {

    use crate::support;

    use support::host::limits;
    use support::script::{Outcome, run};

    /// An expected text: `#<raw>` is the text `show` writes, anything else is a String.
    fn expected(text: &str) -> Outcome {
        match text.strip_prefix('#') {
            Some(raw) => Outcome::Normal(raw.to_string()),
            None => Outcome::Normal(format!("{text:?}")),
        }
    }

    const CASES: &[(&str, &str)] = &[
        (
            "var o = { a: 'o' }; function t() { with (o) { for (var a = 'init' in {}) {} } return o.a + ':' + a; } t()",
            "init:undefined",
        ),
        (
            "var o = { a: 'o', get x() { delete this.a; return 'got'; } }; \
         function t() { with (o) { for (var a = x in {}) {} } return String(o.a) + ':' + a; } t()",
            "got:undefined",
        ),
        (
            "function t() { var n = 0; for (var a = (n++, 1) in {}) {} return n + ':' + a; } t()",
            "1:1",
        ),
        (
            "function t() { var n = 0; for (var a = (n++, 1) in { x: 0, y: 0, z: 0 }) {} return n + ':' + a; } t()",
            "1:z",
        ),
        (
            "function t() { for (var a = 5 in null) {} return String(a); } t()",
            "5",
        ),
        (
            "function t() { for (var a = 5 in undefined) {} return String(a); } t()",
            "5",
        ),
        (
            "function t() { var before = typeof a; for (var a = 1 in {}) {} return before; } t()",
            "undefined",
        ),
        (
            "for (var gg = 3 in {}) {} String(gg) + Object.getOwnPropertyDescriptor(globalThis, 'gg').configurable",
            "3false",
        ),
        (
            "function t() { eval('for (var a = 3 in {}) {}'); return String(a); } t()",
            "3",
        ),
        (
            "eval('for (var ge = 4 in {}) {}'); String(ge) + Object.getOwnPropertyDescriptor(globalThis, 'ge').configurable",
            "4true",
        ),
        (
            "function t() { for (var a = function () {} in {}) {} for (var b = (function () {}) in {}) {} \
         for (var c = (0, function () {}) in {}) {} for (var d = class {} in {}) {} \
         for (var e = () => 0 in {}) {} for (var h = async function () {} in {}) {} \
         for (var i = function* () {} in {}) {} \
         return [a.name, b.name, c.name === '', d.name, e.name, h.name, i.name].join(); } t()",
            "a,b,true,d,e,h,i",
        ),
        (
            "function t() { for (var k = class { static name() {} } in {}) {} return typeof k.name; } t()",
            "function",
        ),
        (
            "function t() { var r = []; for (var a = 'init' in { k1: 1, k2: 2 }) r.push(a); return r.join(); } t()",
            "k1,k2",
        ),
        (
            "function t() { var f1, f2; for (var a = (f1 = () => a, 1) in { k: 1 }) { f2 = () => a; } \
         return [f1() === f2(), f1()].join(); } t()",
            "true,k",
        ),
        (
            "function t() { var log = []; try { for (var a = (function () { throw 1; })() in (log.push('obj'), {})) {} } \
         catch (e) { log.push('c' + e); } return log.join(); } t()",
            "c1",
        ),
        (
            "function t() { var log = []; for (var a = log.push('init') in (log.push('obj'), {})) {} return log.join(); } t()",
            "init,obj",
        ),
        (
            "function t() { for (var a = typeof a in {}) {} return a; } t()",
            "undefined",
        ),
        (
            "function t() { for (var a = (a = 9, 5) in {}) {} return String(a); } t()",
            "5",
        ),
        (
            "function* g() { for (var a = yield 1 in {}) {} return a; } var it = g(); it.next(); \
         var r = it.next(7); r.value + ':' + r.done",
            "7:true",
        ),
        (
            "var o = { a: 0 }; function* g() { with (o) { for (var a = yield 1 in {}) {} } return String(o.a) + typeof a; } \
         var it = g(); it.next(); it.next(7).value",
            "7undefined",
        ),
        (
            "var o = { a: 0 }; var out = []; for (var i = 0; i < 3; i++) { try { with (o) { \
         for (var a = (function () { throw i; })() in {}) {} } } catch (e) { out.push(e); } } out.join()",
            "0,1,2",
        ),
        ("eval('1; for (var a = 2 in {}) ;')", "#undefined"),
        ("eval('1; for (var a = 2 in { k: 1 }) 5;')", "#5"),
        (
            "function t(a) { for (var a = 5 in {}) ; return String(a); } t(1)",
            "5",
        ),
        (
            "function t(a) { for (var a = 5 in {}) ; return String(arguments[0]); } t(1)",
            "5",
        ),
        (
            "function t(a, b = () => a) { for (var a = 5 in {}) ; return String(b()); } t(1)",
            "1",
        ),
        (
            "(function a() { for (var a = 5 in {}) ; return String(a); })()",
            "5",
        ),
        (
            "function t() { for (var arguments = 5 in {}) ; return String(arguments); } t()",
            "5",
        ),
        (
            "var out; (function () { try { throw 1; } catch (e) { for (var e = 2 in {}) ; out = String(e); } \
         out += typeof e; })(); out",
            "2undefined",
        ),
        (
            "var out; (function () { try { throw 1; } catch (e) { for (var e in { k: 1 }) ; out = String(e); } \
         out += typeof e; })(); out",
            "kundefined",
        ),
        (
            "function t() { let x = 1; { let y = 2; for (var a = x + y in {}) ; } return String(a); } t()",
            "3",
        ),
        (
            "function t() { let x = 1; { let y = 2; const c = () => x + y; for (var a = c() in {}) ; } return String(a); } t()",
            "3",
        ),
        (
            "function t() { { let y = 2; for (var a = y in { k: 1 }) { var h = () => a + y; } } return h(); } t()",
            "k2",
        ),
        (
            "function t() { eval('var a2 = 1'); for (var a2 = 5 in {}) ; return String(a2); } t()",
            "5",
        ),
        (
            "function t() { var r = []; for (var i in { x: 1, y: 2 }) for (var j = i in { p: 1 }) r.push(i + j); return r.join(); } t()",
            "xp,yp",
        ),
        (
            "function t() { var r = 0; outer: for (var i in { a: 1, b: 2 }) { for (var j = 0 in { x: 1, y: 2 }) { r++; continue outer; } } return String(r); } t()",
            "2",
        ),
        (
            "function t() { for (var a = 1 in { k: 1 }) { return String(a); } } t()",
            "k",
        ),
        (
            "function t() { var r = []; for (var n = 0; n < 3; n++) { for (var a = n in { p: 1, q: 2 }) { if (a === 'p') break; } r.push(a); } return r.join(); } t()",
            "p,p,p",
        ),
        (
            "Object.defineProperty(globalThis, 'nw', { value: 1, writable: false }); \
         for (var nw = 2 in {}) ; String(nw)",
            "1",
        ),
        (
            "var cnt = 0; (0, eval)('Object.defineProperty(globalThis, \"ac\", { set(v) { cnt += v; }, get() { return 0; }, configurable: true }); \
         for (var ac = 5 in {}) ;'); String(cnt)",
            "5",
        ),
        (
            "function t() { for (var a = ('k' in { k: 1 }) in {}) ; return String(a); } t()",
            "true",
        ),
        (
            "function t() { var r = []; for (var a = 1 in {}, { k: 1 }) r.push(a); return r.join(); } t()",
            "k",
        ),
        (
            "function t() { var r = []; for (var a = { k: 1 } in a) r.push(a); return r.join(); } t()",
            "k",
        ),
        (
            "function t() { try { for (var a = 3 in (function () { throw 1; })()) ; } catch (e) {} return String(a); } t()",
            "3",
        ),
        ("Function('for (var a = 1 in {}) ; return a')()", "#1"),
        (
            "function t() { var x = 5; for (var a = eval('x') in {}) ; return a + x; } String(t())",
            "10",
        ),
        (
            "function t() { for (var a = eval('var a = 9; 1') in {}) ; return String(a); } t()",
            "1",
        ),
        (
            "function t(p = eval('1')) { for (var b = 2 in {}) ; return String(b + p); } t()",
            "3",
        ),
        (
            "var t = () => { for (var a = eval('3') in {}) ; return String(a); }; t()",
            "3",
        ),
        (
            "function t() { var r = 0; L: for (var a = 0 in { x: 1, y: 2 }) { r++; continue L; } return String(r); } t()",
            "2",
        ),
        (
            "function t() { var r = 0; L: for (var a = 0 in { x: 1, y: 2 }) { r++; break L; } return String(r) + a; } t()",
            "1x",
        ),
        (
            "function t() { try { for (var a = b in {}) ; } catch (e) { return e.constructor === ReferenceError; } let b; } String(t())",
            "true",
        ),
        (
            "var out = []; function t() { out.push(typeof a); for (var a = 1 in { k: 1 }) out.push(a); out.push(a); } t(); out.join()",
            "undefined,k,k",
        ),
        (
            "var o = { m() { return this === o; } }; function t() { for (var a = o.m() in {}) ; return String(a); } t()",
            "true",
        ),
        (
            "function t() { for (var a = new.target in {}) ; return typeof a; } String(t())",
            "undefined",
        ),
        (
            "function t() { for (var a = this in {}) ; return String(a === this); } t.call({})",
            "true",
        ),
        (
            "function t() { for (var a = arguments.length in {}) ; return String(a); } t(1, 2, 3)",
            "3",
        ),
        (
            "try { Function('\"use strict\"; for (var a = 1 in {});'); 'no'; } catch (e) { String(e.constructor === SyntaxError); }",
            "true",
        ),
        (
            "var out = []; for (var p1 = 'a' in {}) ; for (var p1 of [1, 2]) out.push(p1); for (var p1 = 'z' in {}) ; out.push(p1); out.join()",
            "1,2,z",
        ),
        (
            "function t() { var r = []; for (var a = (r.push('i1'), 1) in { k: 1, l: 1 }) { for (var b = (r.push('i2'), 2) in { m: 1, n: 1 }) {} } return r.join(); } t()",
            "i1,i2,i2",
        ),
    ];

    /// A second script of the same realm: the `var` of an initializer head conflicts with an earlier
    /// `let` of the global scope exactly as a plain `var` does, and overwrites an earlier function.
    #[test]
    fn for_in_initializer_against_earlier_scripts_of_the_realm() {
        use support::host::{agent, realm};
        use support::script::eval_text;
        for (first, second, want_init, want_plain) in [
            (
                "let zz = 1;",
                "for (var zz@ in {}) ; 'ran'",
                Outcome::Throw("SyntaxError".to_string()),
                Outcome::Throw("SyntaxError".to_string()),
            ),
            (
                "const zz = 1;",
                "for (var zz@ in {}) ; 'ran'",
                Outcome::Throw("SyntaxError".to_string()),
                Outcome::Throw("SyntaxError".to_string()),
            ),
            (
                "class zz {}",
                "for (var zz@ in {}) ; 'ran'",
                Outcome::Throw("SyntaxError".to_string()),
                Outcome::Throw("SyntaxError".to_string()),
            ),
            (
                "function zz() {}",
                "for (var zz@ in {}) ; typeof zz",
                Outcome::Normal("\"number\"".to_string()),
                Outcome::Normal("\"function\"".to_string()),
            ),
            (
                "var zz = 'old';",
                "for (var zz@ in {}) ; typeof zz",
                Outcome::Normal("\"number\"".to_string()),
                Outcome::Normal("\"string\"".to_string()),
            ),
        ] {
            for (shape, want) in [("", want_plain), (" = 0", want_init)] {
                let mut agent = agent().unwrap();
                let realm = realm(&mut agent);
                let a = eval_text(&mut agent, &realm, first);
                let b = eval_text(&mut agent, &realm, &second.replace('@', shape));
                assert!(matches!(a, Outcome::Normal(_)), "{first}: {a:?}");
                assert_eq!(b, want, "{first} then {second} with {shape:?}");
            }
        }
    }

    #[test]
    fn for_in_initializer_runs_as_specified_part_0() {
        cases_chunk(0, 3);
    }

    #[test]
    fn for_in_initializer_runs_as_specified_part_1() {
        cases_chunk(1, 3);
    }

    #[test]
    fn for_in_initializer_runs_as_specified_part_2() {
        cases_chunk(2, 3);
    }

    fn cases_chunk(part: usize, parts: usize) {
        let mut failures = Vec::new();
        for (source, want) in CASES.iter().skip(part).step_by(parts) {
            let found = run(limits(), source);
            if found != expected(want) {
                failures.push(format!(
                    "{source}\n    expected {want:?}\n    found    {found:?}"
                ));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }
}

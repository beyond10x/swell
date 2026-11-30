//! Block functions in script code, B.3.2.2 (`#sec-web-compat-globaldeclarationinstantiation`,
//! `Agent::global_block_functions` in `script.rs`), beyond what the test262 part of
//! `story:annexb-global-code-hoisting` holds: the attributes and values of the binding, which
//! name gets one and which store runs, the steps of the draft read through a Proxy global (the
//! order of its traps, a throw or an interrupt at each of them, a script run from a trap), the
//! set of declared names under the collector and under each way a run ends, the step of each
//! top-level function, `var` name and entry, and the charge of the set to the memory budget. The
//! two tests of the story itself, `many_global_block_functions_are_charged_a_step_each` and
//! `a_block_function_on_a_global_object_that_cannot_take_a_var_is_not_hoisted`, are in
//! `block_functions.rs`. Run also with the feature `collect-every-safe-point` (the counts shrink
//! there).
#![cfg(test)]

use crate::support;

use std::cell::{Cell, RefCell};

use support::host::TestHost;
use support::host::{agent_with, get_object, global, limits, object, realm};
use support::script::{Outcome, define_function, eval_text};
use swell::{
    Agent, Completion, Cx, GlobalObjects, HookCx, HostCall, InterruptHandle,
    Outcome as HostOutcome, Parsed, Realm, RealmRef, Source, Termination, Value,
};

const COLLECT: bool = cfg!(feature = "collect-every-safe-point");

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

fn text(text: &str) -> Outcome {
    Outcome::Normal(format!("\"{text}\""))
}

/// `sources`, one script after the other, in one fresh agent and realm; the outcome of each.
fn scripts(sources: &[&str]) -> Vec<Outcome> {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    sources
        .iter()
        .map(|source| eval_text(&mut agent, &realm, source))
        .collect()
}

fn last(sources: &[&str]) -> Outcome {
    scripts(sources).pop().unwrap()
}

/// B.3.2.2 step 12.b.i-ii.1: the binding is `CreateGlobalVarBinding(F, false)`: a property that
/// is writable, enumerable and not configurable, `undefined` and `in` the global object before
/// the block runs; the value is the function once the declaration is evaluated.
#[test]
fn attributes_and_values_of_a_hoisted_block_function() {
    assert_eq!(
        last(&[
            "var d0 = Object.getOwnPropertyDescriptor(globalThis, 'f');\n\
             var t0 = typeof f; var h0 = 'f' in globalThis;\n\
             { function f() {} }\n\
             var d1 = Object.getOwnPropertyDescriptor(globalThis, 'f');\n\
             [h0, t0, d0.value, d0.writable, d0.enumerable, d0.configurable, typeof d1.value, \
              d1.writable, d1.enumerable, d1.configurable, typeof f].join()"
        ]),
        text("true,undefined,,true,true,false,function,true,true,false,function")
    );
    for never_entered in [
        "if (false) { function f() {} }",
        "for (;false;) { function f() {} }",
        "while (false) { function f() {} }",
        "if (false) function f() {}",
        "switch (2) { case 1: function f() {} }",
        "if (false) { } else { }\n if (false) { function f() {} } else { }",
    ] {
        let source = format!(
            "{never_entered}\n[ 'f' in globalThis, typeof f, \
             Object.getOwnPropertyDescriptor(globalThis, 'f').configurable ].join()"
        );
        assert_eq!(last(&[&source]), text("true,undefined,false"), "{source}");
    }
}

/// The name is also a `var`, a top-level function, both, or the name of two block functions;
/// each evaluated declaration stores into the global binding.
#[test]
fn one_binding_and_each_declaration_stores() {
    for (source, expected) in [
        (
            "var f = 'v'; var b = typeof f; { function f() { return 'b'; } } typeof f + b",
            "functionstring",
        ),
        (
            "function f() { return 'outer'; } var a = f(); { function f() { return 'inner'; } } a + f()",
            "outerinner",
        ),
        (
            "var f; function f() { return 'o'; } var a = typeof f; \
             { function f() { return 'i'; } } a + f()",
            "functioni",
        ),
        (
            "var r = []; { function f() { return 1; } r.push(f()); } r.push(typeof f); r.push(f()); \
             { function f() { return 2; } r.push(f()); } r.push(f()); r.join()",
            "1,function,1,2,2",
        ),
        (
            "{ function f() {} } [delete globalThis.f, typeof f, delete f].join()",
            "false,function,false",
        ),
        (
            "var r = []; { f = 5; r.push(typeof f); function f() {} r.push(typeof f); } \
             r.push(typeof f); r.join()",
            "number,number,number",
        ),
        ("{ function f() { return 1; } f = 7; } typeof f", "function"),
        (
            "for (var i = 0; i < 3; i++) { function f() { return i; } } f()",
            "",
        ),
        (
            "switch (1) { case 1: function f() { return 'sw'; } } f()",
            "sw",
        ),
        (
            "switch (1) { default: function f() { return 'd'; } } f()",
            "d",
        ),
        (
            "switch (2) { case 1: function f() { return 'no'; } } typeof f",
            "undefined",
        ),
        ("if (true) function f() { return 'if'; } f()", "if"),
        (
            "if (false) ; else function f() { return 'else'; } f()",
            "else",
        ),
        (
            "try { function a() { return 't'; } } catch (e) {} \
             try { throw 1; } catch (e) { function b() { return 'c'; } } \
             try { } finally { function c() { return 'fin'; } } [a(), b(), c()].join()",
            "t,c,fin",
        ),
    ] {
        let got = last(&[source]);
        if expected.is_empty() {
            assert_eq!(got, normal("3"), "{source}");
        } else if expected == "undefined" {
            assert_eq!(got, text("undefined"), "{source}");
        } else {
            assert_eq!(got, text(expected), "{source}");
        }
    }
}

/// A `let`, `const` or `class` of the same script keeps the name (the static half); the one of
/// an earlier script makes `HasLexicalDeclaration` true: no binding, no store, no error.
#[test]
fn lexical_names_of_this_and_of_an_earlier_script() {
    for (source, expected) in [
        (
            "let f = 'lex'; { function f() { return 1; } } [typeof f, 'f' in globalThis].join()",
            "string,false",
        ),
        (
            "const f = 'con'; { function f() { return 1; } } [typeof f, 'f' in globalThis].join()",
            "string,false",
        ),
        (
            "class f {} { function f() { return 1; } } \
             [String(f).slice(0, 5), 'f' in globalThis].join()",
            "class,false",
        ),
    ] {
        assert_eq!(last(&[source]), text(expected), "{source}");
    }
    let outcomes = scripts(&[
        "let f = 'lex'; 0",
        "var r; { function f() { return 'blk'; } r = f(); } [r, f, 'f' in globalThis].join()",
    ]);
    assert_eq!(outcomes[1], text("blk,lex,false"));
    let outcomes = scripts(&[
        "const f = 'con'; 0",
        "{ function f() { return 'blk'; } } [f, 'f' in globalThis].join()",
    ]);
    assert_eq!(outcomes[1], text("con,false"));
    // The mirror: a `var` of an earlier script is a restricted global property.
    let outcomes = scripts(&[
        "{ function f() {} }",
        "let g = 1; let f = 2;",
        "typeof g",
        "var g2 = 0; { function f() { return 'again'; } } f()",
    ]);
    assert_eq!(outcomes[1], Outcome::Throw("SyntaxError".to_string()));
    assert_eq!(
        outcomes[2],
        text("undefined"),
        "nothing of the failed script is bound"
    );
    assert_eq!(outcomes[3], text("again"));
    // The other mirror: first `let f`, then the block function: no error, and a third script
    // with a `var f` is still a SyntaxError.
    let outcomes = scripts(&["let f = 1; 0", "{ function f() {} } 0", "var f;"]);
    assert_eq!(outcomes[1], normal("0"));
    assert_eq!(outcomes[2], Outcome::Throw("SyntaxError".to_string()));
}

/// `CanDeclareGlobalVar` false and true cases and the store that follows.
#[test]
fn global_objects_that_cannot_or_can_take_the_var() {
    // Not extensible, no own property: no binding, no store, no throw.
    let outcomes = scripts(&[
        "Object.preventExtensions(globalThis); 0",
        "{ function f() { return 1; } f() }",
        "[typeof f, 'f' in globalThis].join()",
    ]);
    assert_eq!(outcomes[1], normal("1"));
    assert_eq!(outcomes[2], text("undefined,false"));
    // Own non-writable, not extensible: CanDeclareGlobalVar true, the store fails silently.
    let outcomes = scripts(&[
        "Object.defineProperty(globalThis, 'k', { value: 1, writable: false, enumerable: true, \
         configurable: false }); Object.preventExtensions(globalThis); 0",
        "{ function k() {} } typeof k",
    ]);
    assert_eq!(outcomes[1], text("number"));
    // An accessor: its setter is called with the function.
    let outcomes = scripts(&[
        "var got; Object.defineProperty(globalThis, 'k', { get() { return 'G'; }, \
         set(v) { got = v; }, configurable: true }); Object.preventExtensions(globalThis); 0",
        "{ function k() {} } [typeof got, typeof k].join()",
    ]);
    assert_eq!(outcomes[1], text("function,string"));
    // The same accessor on an extensible global object.
    let outcomes = scripts(&[
        "var got; Object.defineProperty(globalThis, 'k', { get() { return 'G'; }, \
         set(v) { got = v; }, configurable: true }); 0",
        "{ function k() {} } [typeof got, typeof k].join()",
    ]);
    assert_eq!(outcomes[1], text("function,string"));
    // A configurable own data property keeps its attributes.
    let outcomes = scripts(&[
        "globalThis.k = 5; 0",
        "{ function k() {} } var d = Object.getOwnPropertyDescriptor(globalThis, 'k'); \
         [typeof k, d.writable, d.enumerable, d.configurable].join()",
    ]);
    assert_eq!(outcomes[1], text("function,true,true,true"));
    // An inherited property is not an own one: the binding is made on the global object.
    let outcomes = scripts(&[
        "Object.defineProperty(Object.prototype, 'k', { value: 'inh', writable: false, \
         configurable: true }); 0",
        "var before = String(typeof k); { function k() {} } \
         [before, typeof k, globalThis.hasOwnProperty('k')].join()",
    ]);
    assert_eq!(outcomes[1], text("undefined,function,true"));
}

// The Proxy global.

thread_local! {
    static HANDLE: Cell<Option<InterruptHandle>> = const { Cell::new(None) };
    static REALM_A: RefCell<Option<Realm>> = const { RefCell::new(None) };
}

fn interrupt_now(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    HANDLE.with(|slot| {
        if let Some(handle) = slot.take() {
            handle.interrupt();
        }
    });
    Ok(Value::Undefined)
}

/// `ballast(bytes)`: charge `bytes` to the memory budget as the host's own bytes, held by the
/// host until the test clears them; over the budget the run ends in `MemoryBudget`.
fn ballast(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let Some(Value::Number(bytes)) = call.args.first().copied() else {
        return Ok(Value::Undefined);
    };
    let held = cx.charge_host_bytes(bytes as u64)?;
    cx.host_mut().charges.push(held);
    Ok(Value::Undefined)
}

/// `unballast()`: give back what `ballast` charged. A dropped charge goes back to the budget at
/// the next charge of the host's bytes, so a charge of none follows.
fn unballast(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().charges.clear();
    let _ = cx.charge_host_bytes(0)?;
    Ok(Value::Undefined)
}

/// `evalScript(source)`: a script in realm A, run from inside the running script.
fn eval_script(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let Some(Value::String(source)) = call.args.first().copied() else {
        return Ok(Value::Undefined);
    };
    let source = cx.to_rust_string_lossy(source).unwrap();
    REALM_A.with(|slot| {
        let held = slot.borrow();
        let realm_ref = cx.realm_ref(held.as_ref().unwrap()).unwrap();
        match cx
            .parse_script(realm_ref, Source::Utf8(&source), None)
            .unwrap()
        {
            Parsed::Parsed(script) => cx.evaluate_script(script).unwrap(),
            _ => Ok(Value::Undefined),
        }
    })
}

const PRELUDE: &str = "var log = []; var armed = false; var count = 0; var throwAt = -1;\n\
    var interruptAt = -1; var gcAt = -1; var nestAt = -1; var junk = 0; var blobAt = -1;\n\
    var blobLen = 0; var releaseAt = -1; var probeAt = -1; var chunks = 0;\n\
    var target = {}; var handler = {};\n\
    ['has', 'getOwnPropertyDescriptor', 'defineProperty', 'isExtensible', 'set', 'get',\n\
     'deleteProperty', 'preventExtensions', 'getPrototypeOf', 'ownKeys'].forEach(function (t) {\n\
      handler[t] = function (tg, k) {\n\
        if (armed) {\n\
          log.push(t + (typeof k === 'string' ? ' ' + k : ''));\n\
          var n = count++;\n\
          if (n === nestAt) { evalScript('var nested = 1; { function nf() {} } 0'); }\n\
          if (n === gcAt) { junk = 'x'.repeat(1 << 20); junk = 0; }\n\
          if (n === blobAt) { ballast(blobLen); }\n\
          if (n === releaseAt) { unballast(); }\n\
          if (n === probeAt) { for (var i = 0; i < 100000; i++) { ballast(256); chunks = i + 1; } }\n\
          if (n === interruptAt) { interruptNow(); }\n\
          if (n === throwAt) { armed = false; throw 'boom'; }\n\
        }\n\
        return Reflect[t].apply(null, arguments);\n\
      };\n\
    });\n\
    var proxy = new Proxy(target, handler); 0";

struct Pair {
    agent: Agent<TestHost>,
    b: Realm,
}

/// An agent with realm A (ordinary, holds the logging Proxy and its handler) and realm B,
/// whose global object is that Proxy.
fn pair_with(limits: swell::Limits) -> Pair {
    let mut agent = agent_with(limits).unwrap();
    let a = match agent.create_realm(None, None).unwrap() {
        HostOutcome::Normal(a) => a,
        other => panic!("create_realm answered {other:?}"),
    };
    define_function(&mut agent, &a, "interruptNow", 0, interrupt_now, false);
    define_function(&mut agent, &a, "evalScript", 1, eval_script, false);
    define_function(&mut agent, &a, "ballast", 1, ballast, false);
    define_function(&mut agent, &a, "unballast", 0, unballast, false);
    HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
    assert_eq!(eval_text(&mut agent, &a, PRELUDE), normal("0"));
    let global_a = global(&mut agent, &a);
    let proxy = agent
        .with_cx(&a, |cx| {
            let g = object(cx, &global_a);
            get_object(cx, g, "proxy")
        })
        .unwrap();
    REALM_A.with(|slot| *slot.borrow_mut() = Some(a));
    let mut setup =
        |_cx: &mut HookCx<'_, TestHost>, _realm: RealmRef| -> Completion<GlobalObjects> {
            Ok(GlobalObjects {
                global: proxy,
                this: None,
            })
        };
    let b = match agent.create_realm(Some(&mut setup), None).unwrap() {
        HostOutcome::Normal(b) => b,
        other => panic!("create_realm with a Proxy global answered {other:?}"),
    };
    Pair { agent, b }
}

impl Pair {
    fn in_a(&mut self, source: &str) -> Outcome {
        REALM_A.with(|slot| {
            let held = slot.borrow();
            eval_text(&mut self.agent, held.as_ref().unwrap(), source)
        })
    }

    /// Clear the log and the counter, and arm the traps with what each should do.
    fn arm(&mut self, throw_at: i64, interrupt_at: i64, gc_at: i64, nest_at: i64) {
        HANDLE.with(|slot| slot.set(Some(self.agent.interrupt_handle())));
        let source = format!(
            "log = []; count = 0; throwAt = {throw_at}; interruptAt = {interrupt_at}; \
             gcAt = {gc_at}; nestAt = {nest_at}; armed = true; 0"
        );
        assert_eq!(self.in_a(&source), normal("0"));
    }

    /// Disarm and read the log.
    fn log(&mut self) -> Vec<String> {
        match self.in_a("armed = false; log.join('|')") {
            Outcome::Normal(joined) => {
                let joined = joined.trim_matches('"').to_string();
                if joined.is_empty() {
                    Vec::new()
                } else {
                    joined.split('|').map(str::to_string).collect()
                }
            }
            other => panic!("{other:?}"),
        }
    }

    fn run_b(&mut self, source: &str) -> Outcome {
        eval_text(&mut self.agent, &self.b, source)
    }

    /// Which of `names` are own properties of the Proxy's target, as 0 and 1.
    fn bound(&mut self, names: &[&str]) -> String {
        let list = names
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(",");
        match self.in_a(&format!(
            "[{list}].map(function (k) {{ return Object.getOwnPropertyDescriptor(target, k) ? 1 : 0; }}).join('')"
        )) {
            Outcome::Normal(bits) => bits.trim_matches('"').to_string(),
            other => panic!("{other:?}"),
        }
    }
}

const ORDER: &str = "function g() {}\nvar v;\n{ function f() {} }\n{ function h() {} }\n0";

fn first_of(log: &[String], event: &str) -> usize {
    log.iter()
        .position(|entry| entry == event)
        .unwrap_or_else(|| panic!("{event} is not in {log:?}"))
}

/// The order of the observable steps of the draft for a script with one top-level function, one
/// `var` and two block functions: the checks of step 8 (functions) and 10 (variables), then
/// the Annex B bindings of step 12 (f, then h), then the function binding of step 17 (g), then
/// the variable of step 18 (v).
#[test]
fn the_traps_run_in_the_order_of_the_draft() {
    let mut pair = pair_with(limits());
    pair.arm(-1, -1, -1, -1);
    assert_eq!(pair.run_b(ORDER), normal("0"));
    let log = pair.log();
    println!("{}", log.join("\n"));
    let define = |name: &str| first_of(&log, &format!("defineProperty {name}"));
    let check = |name: &str| first_of(&log, &format!("getOwnPropertyDescriptor {name}"));
    // Steps 8 and 10 look at g and v before any binding is made.
    assert!(check("g") < check("v"));
    assert!(check("v") < check("f"), "{log:?}");
    assert!(check("f") < define("f"));
    assert!(check("h") < define("h"));
    assert!(define("f") < check("h") || define("f") < define("h"));
    // Step 12 binds f and h before step 17 binds g and step 18 binds v.
    assert!(define("f") < define("h"), "{log:?}");
    assert!(define("h") < define("g"), "{log:?}");
    assert!(define("g") < define("v"), "{log:?}");
    // The declaration of f and of h each store at evaluation: a `set` after the last binding.
    let sets: Vec<usize> = log
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.as_str() == "set f")
        .map(|(index, _)| index)
        .collect();
    assert!(
        sets.len() >= 2 && *sets.last().unwrap() > define("v"),
        "no store of f after the instantiation: {log:?}"
    );
    assert_eq!(pair.bound(&["g", "v", "f", "h"]), "1111");
    assert_eq!(
        pair.run_b("typeof f + typeof h + typeof g"),
        text("functionfunctionfunction")
    );
}

/// A trap that throws at the n-th call ends the script with that error; what is bound is what
/// the draft has bound by then, whatever call it was.
#[test]
fn a_trap_that_throws_at_each_call_leaves_what_the_draft_has_bound() {
    let names = ["g", "v", "f", "h"];
    let mut pair = pair_with(limits());
    pair.arm(-1, -1, -1, -1);
    assert_eq!(pair.run_b(ORDER), normal("0"));
    let full = pair.log();
    let first_define: Vec<usize> = names
        .iter()
        .map(|name| first_of(&full, &format!("defineProperty {name}")))
        .collect();
    let total = full.len();
    println!("{total} trap calls");
    let step = if COLLECT { 7 } else { 1 };
    let mut n = 0;
    while n < total {
        let mut pair = pair_with(limits());
        pair.arm(i64::try_from(n).unwrap(), -1, -1, -1);
        assert_eq!(
            pair.run_b(ORDER),
            Outcome::Throw("\"boom\"".to_string()),
            "throw at call {n} ({})",
            full[n]
        );
        let expected: String = first_define
            .iter()
            .map(|&define| if define < n { '1' } else { '0' })
            .collect();
        assert_eq!(
            pair.bound(&names),
            expected,
            "throw at call {n} ({}), bound g v f h",
            full[n]
        );
        n += step;
    }
}

/// An interrupt raised by a trap in the middle of the instantiation ends the script in
/// `Terminated(Interrupted)`, and the agent runs the next script.
#[test]
fn an_interrupt_from_a_trap_ends_the_script() {
    for at in [2, 6, 10] {
        let mut pair = pair_with(limits());
        pair.arm(-1, at, -1, -1);
        assert_eq!(
            pair.run_b(ORDER),
            Outcome::Terminated(Termination::Interrupted),
            "interrupt at call {at}"
        );
        pair.log();
        assert_eq!(pair.in_a("1 + 1"), normal("2"));
    }
}

/// A script run from inside a trap, while the instantiation of the outer one is in the middle of
/// its block functions, does not take the outer script's bits or names.
#[test]
fn a_script_run_from_a_trap_leaves_the_outer_one_alone() {
    for at in [3, 6, 8, 11] {
        let mut pair = pair_with(limits());
        pair.arm(-1, -1, -1, at);
        assert_eq!(pair.run_b(ORDER), normal("0"), "nested at call {at}");
        pair.log();
        assert_eq!(
            pair.bound(&["g", "v", "f", "h"]),
            "1111",
            "nested at call {at}"
        );
        assert_eq!(
            pair.run_b("typeof f + typeof h + typeof g"),
            text("functionfunctionfunction"),
            "nested at call {at}"
        );
        assert_eq!(
            pair.in_a("typeof nested + typeof nf"),
            text("numberfunction")
        );
    }
}

/// A script run from inside a function (a host function that evaluates a script) hoists its
/// own block functions and does not disturb the outer script's.
#[test]
fn a_script_run_from_a_function_hoists_its_own() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "evalScript", 1, eval_script, false);
    REALM_A.with(|slot| *slot.borrow_mut() = Some(realm));
    let outcome = REALM_A.with(|slot| {
        let held = slot.borrow();
        eval_text(
            &mut agent,
            held.as_ref().unwrap(),
            "{ function g() { return 'g'; } } \
             function run() { return evalScript('{ function f() { return \"f\"; } } f()'); } \
             var r = run(); { function h() { return 'h'; } } \
             [typeof g, typeof f, typeof h, r].join()",
        )
    });
    assert_eq!(outcome, text("function,function,function,f"));
}

/// The count of names of `fifty_names_survive_collections_forced_from_traps`: the gate's count,
/// and the full count with `SWELL_FULL_COUNTS=1` (50 names; 12 with a collection at every safe
/// point, where a run costs the square of the count). The gate's count (10; 4 with the
/// collection at every safe point) still catches a name the collector frees: the mutant that
/// leaves the names of the code unmarked fails at the gate's count as at the full one.
fn survivor_names() -> usize {
    let full = std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1");
    match (COLLECT, full) {
        (true, false) => 4,
        (true, true) => 12,
        (false, false) => 10,
        (false, true) => 50,
    }
}

/// Blocks `b0` to `b{n-1}`, each declaring a function that answers its number; the names are
/// held by the compiled code and nothing else.
fn many_blocks(n: usize) -> String {
    let mut source = String::from("function g() {}\nvar v;\n");
    for i in 0..n {
        source.push_str(&format!("{{ function b{i}() {{ return {i}; }} }}\n"));
    }
    source.push('0');
    source
}

/// The names the set holds are kept by the compiled code. With traps that allocate and force
/// a collection at chosen calls (the string of 2 MiB passes the trigger), and with a collection
/// at every safe point in the other mode: every name is bound afterwards and reads its
/// function.
#[test]
fn fifty_names_survive_collections_forced_from_traps() {
    let count = survivor_names();
    let source = many_blocks(count);
    let calls: Vec<usize> = if COLLECT {
        vec![usize::MAX]
    } else {
        let mut pair = pair_with(blob_limits(1 << 26));
        pair.arm(-1, -1, -1, -1);
        assert_eq!(pair.run_b(&source), normal("0"));
        let full = pair.log();
        (0..count)
            .step_by(count - 1)
            .map(|i| first_of(&full, &format!("defineProperty b{i}")))
            .chain(
                (0..count)
                    .step_by(100)
                    .map(|i| first_of(&full, &format!("getOwnPropertyDescriptor b{i}"))),
            )
            .collect()
    };
    let reads = (0..count)
        .map(|i| format!("b{i}()"))
        .collect::<Vec<_>>()
        .join(", ");
    let expected: String = (0..count)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let last = format!("b{}", count - 1);
    for at in calls {
        let mut pair = pair_with(blob_limits(1 << 26));
        pair.arm(-1, -1, i64::try_from(at).unwrap_or(-1), -1);
        assert_eq!(pair.run_b(&source), normal("0"), "collection at call {at}");
        pair.log();
        assert_eq!(
            pair.run_b(&format!("[{reads}].join()")),
            text(&expected),
            "collection at call {at}"
        );
        let bits = pair.bound(&["g", "v", "b0", &last]);
        assert_eq!(bits, "1111");
    }
}

/// A name the set holds already (a second block function `f`) gets the check of
/// `CanDeclareGlobalVar` (the descriptor, which exists by then) and no `CreateGlobalVarBinding`
/// (which would read the descriptor and ask `isExtensible` again). The first: the check (two
/// traps) and the binding (descriptor, `isExtensible`, define, then `InitializeBinding`: has,
/// set, descriptor, define); the second: the check, with the descriptor found.
#[test]
fn a_second_block_function_of_a_name_makes_no_second_binding() {
    let mut pair = pair_with(limits());
    pair.arm(-1, -1, -1, -1);
    assert_eq!(
        pair.run_b("{ function f() {} }\n{ function f() {} }\n0"),
        normal("0")
    );
    let log = pair.log();
    assert_eq!(
        log[..10],
        [
            "getOwnPropertyDescriptor f",
            "isExtensible",
            "getOwnPropertyDescriptor f",
            "isExtensible",
            "defineProperty f",
            "has f",
            "set f",
            "getOwnPropertyDescriptor f",
            "defineProperty f",
            "getOwnPropertyDescriptor f",
        ],
        "{log:?}"
    );
    assert_eq!(log[10], "has f", "a second binding of f: {log:?}");
}

/// `CanDeclareGlobalVar` false (a global object that is not extensible and has no `f`): the
/// check is the only trap, there is no binding and no store at the declaration.
#[test]
fn a_global_object_that_cannot_take_the_var_sees_only_the_check() {
    let mut pair = pair_with(limits());
    assert_eq!(
        pair.in_a("Object.preventExtensions(target); 0"),
        normal("0")
    );
    pair.arm(-1, -1, -1, -1);
    assert_eq!(pair.run_b("{ function f() {} }\n0"), normal("0"));
    let log = pair.log();
    assert_eq!(log, ["getOwnPropertyDescriptor f", "isExtensible"]);
    assert_eq!(pair.bound(&["f"]), "0");
}

/// A trap that throws in the Annex B step ends GlobalDeclarationInstantiation before step 15:
/// the `let` of the script is not bound afterwards (a later script finds no binding).
#[test]
fn a_throw_in_the_block_function_step_leaves_no_lexical_binding() {
    let source = "let lx = 1; { function f() {} }\n0";
    let mut pair = pair_with(limits());
    pair.arm(-1, -1, -1, -1);
    assert_eq!(pair.run_b(source), normal("0"));
    let log = pair.log();
    let at = i64::try_from(first_of(&log, "getOwnPropertyDescriptor f")).unwrap();
    let mut pair = pair_with(limits());
    pair.arm(at, -1, -1, -1);
    assert_eq!(pair.run_b(source), Outcome::Throw("\"boom\"".to_string()));
    pair.log();
    assert_eq!(pair.run_b("typeof lx"), text("undefined"));
    assert_eq!(pair.bound(&["f"]), "0");
}

// Steps.

/// The steps of the entry of `source` and its outcome.
fn steps_of(source: &str, steps: u64) -> (Outcome, u64) {
    let mut lim = limits();
    lim.steps_per_entry = steps;
    let mut agent = agent_with(lim).unwrap();
    let realm = realm(&mut agent);
    let script = support::script::parse(&mut agent, &realm, source);
    let outcome = agent.evaluate_script(&script).unwrap();
    let used = agent.last_entry_steps().unwrap();
    let kind = match outcome {
        HostOutcome::Normal(_) => Outcome::Normal(String::new()),
        HostOutcome::Throw(_) => Outcome::Throw(String::new()),
        HostOutcome::Terminated(t) => Outcome::Terminated(t),
    };
    (kind, used)
}

fn names(prefix: &str, n: usize) -> String {
    (0..n)
        .map(|i| format!("{prefix}{i}"))
        .collect::<Vec<_>>()
        .join(", ")
}

const BLOCK: &str = "{ function f() {} }\n";

/// Each top-level function, each `var` name and each entry costs a step: a script of n of them
/// and one block function spends at least n steps more than the same script in strict code
/// (no entry, no set), and a budget between the two ends it in `Terminated(StepBudget)`.
#[test]
fn a_step_for_each_function_and_each_var_name() {
    let n: usize = if COLLECT { 100 } else { 1_500 };
    let n64 = n as u64;
    let vars = format!("var {};\nthrow 0;\n{BLOCK}", names("a", n));
    let funcs = {
        let mut source = String::new();
        for i in 0..n / 3 {
            source.push_str(&format!("function a{i}() {{}}\n"));
        }
        source.push_str(&format!("throw 0;\n{BLOCK}"));
        source
    };
    for (label, sloppy, count) in [("vars", vars, n64), ("funcs", funcs, n64 / 3)] {
        let strict = format!("\"use strict\";\n{sloppy}");
        let (strict_outcome, strict_steps) = steps_of(&strict, 100_000_000);
        let (sloppy_outcome, sloppy_steps) = steps_of(&sloppy, 100_000_000);
        assert_eq!(strict_outcome, Outcome::Throw(String::new()));
        assert_eq!(sloppy_outcome, Outcome::Throw(String::new()));
        println!("{label}: strict {strict_steps}, sloppy {sloppy_steps}, count {count}");
        assert!(
            sloppy_steps >= strict_steps + count - 5,
            "{label}: {sloppy_steps} steps against {strict_steps} for {count} names"
        );
        let budget = strict_steps + count / 2;
        assert_eq!(
            steps_of(&sloppy, budget).0,
            Outcome::Terminated(Termination::StepBudget),
            "{label}: a budget of {budget}"
        );
        assert_eq!(
            steps_of(&strict, budget).0,
            Outcome::Throw(String::new()),
            "{label}"
        );
    }
}

/// The same entries as `many_global_block_functions_are_charged_a_step_each` of
/// `block_functions.rs` pins them (the story's test, kept there, on the one name `f`): a step an
/// entry, here on as many distinct names, measured against the same script in strict code, which
/// makes no entry.
#[test]
fn a_step_for_each_entry_of_distinct_names() {
    let n: usize = if COLLECT { 60 } else { 1_000 };
    let mut sloppy = String::from("throw 0;\n");
    for i in 0..n {
        sloppy.push_str(&format!("{{ function a{i}() {{}} }}\n"));
    }
    let strict = format!("\"use strict\";\n{sloppy}");
    let (_, strict_steps) = steps_of(&strict, 100_000_000);
    let (_, sloppy_steps) = steps_of(&sloppy, 100_000_000);
    println!("entries: strict {strict_steps}, sloppy {sloppy_steps}");
    assert!(
        sloppy_steps >= strict_steps + n as u64 - 5,
        "{sloppy_steps} against {strict_steps}"
    );
    let budget = strict_steps + n as u64 / 2;
    assert_eq!(
        steps_of(&sloppy, budget).0,
        Outcome::Terminated(Termination::StepBudget)
    );
}

/// The story's script of many block functions, with a budget of half of them: a script of
/// 10,000 Blocks that each declare a function ends in `Terminated(StepBudget)`, not in a fault
/// and not in a hang, and a script of a quarter of them runs to its `throw`. The story names
/// 100,000; the parse of that many Blocks ends in `Terminated(MemoryBudget)` under the test
/// limits (64 MiB) before the script runs, so 10,000 is the count that still ends at the step
/// budget; 2,500 with the feature `collect-every-safe-point`.
#[test]
fn many_block_functions_of_a_script_end_at_the_step_budget() {
    let n: usize = if COLLECT { 2_500 } else { 10_000 };
    let script = |blocks: usize| format!("throw 0;\n{}", BLOCK.repeat(blocks));
    let budget = n as u64 / 2;
    assert_eq!(
        steps_of(&script(n), budget).0,
        Outcome::Terminated(Termination::StepBudget)
    );
    assert_eq!(
        steps_of(&script(n / 4), budget).0,
        Outcome::Throw(String::new())
    );
}

/// A script without a block function of the script spends what it spent before the hoisting:
/// three scripts, pinned to the steps they spend (22, 25 and 28), the same on the base of the
/// unit (`95223f46`, before `global_block_functions`) and on its head. The numbers are the costs
/// of the steps of the code around, not of the hoisting; a test cannot read the path before the
/// hoisting, so a merge that moves them reads them again and names the old and the new.
#[test]
fn scripts_without_a_block_function_spend_the_steps_of_the_base() {
    for (source, base_steps) in [
        ("var a = 1; var b = 2; function c() {} 0", 22),
        ("let x = 1; const y = 2; class Z {} 0", 25),
        (
            "function f() { { function g() {} } return g; } f(); var q = 3; 0",
            28,
        ),
    ] {
        let (_, steps) = steps_of(source, 100_000_000);
        assert_eq!(steps, base_steps, "{source}");
    }
}

// The charge. A trap (the host function `ballast`, which charges bytes the host holds) takes
// room in the middle of the instantiation while the table of the set is live; the room that is
// left there, counted in chunks of the host's bytes, is what the table and the heap hold less
// than the budget. `unballast` gives the room back at a later trap.

/// Top-level `var` names: they seed the set of declared names, so the table holds 111 of 112
/// (128 buckets, seven eighths) before the first block function; its 113th name regrows it
/// into 256 buckets, 1,664 bytes more. They are cheap to compile, unlike block functions.
const VARS: usize = 111;
const BALLAST: usize = 1 << 20;
const CHUNK: u64 = 256;

/// The names the blocks use, `e0` and `e1`, and the variables: all bound before by an earlier
/// script (the properties exist, so a binding adds nothing).
fn bound_all() -> String {
    format!("var {}, e0, e1;", names("v", VARS))
}

/// The second script: the variables again, then the blocks of `blocks`.
fn blob_script(blocks: &[&str]) -> String {
    let mut source = format!("throw 0;\nvar {};\n", names("v", VARS));
    for name in blocks {
        source.push_str(&format!("{{ function {name}() {{}} }}\n"));
    }
    source
}

fn blob_limits(budget: u64) -> swell::Limits {
    let mut lim = limits();
    lim.memory_bytes = budget;
    lim.steps_per_entry = 1_000_000_000;
    lim
}

/// The blocks of one variant of the second script.
#[derive(Clone, Copy)]
struct Variant {
    blocks: &'static [&'static str],
    /// The entry whose first trap takes the ballast; the next entry's first trap gives it back
    /// (none when it is the last entry).
    ballast_entry: usize,
}

/// 111 variables, `e0`, `e1` (the 113th name regrows the table, with 128 buckets live
/// before), two repeats: the ballast is taken at the first trap of the first repeat with the
/// table of 256 buckets live.
const REGROWN: Variant = Variant {
    blocks: &["e0", "e1", "e0", "e0"],
    ballast_entry: 2,
};
/// The same count of blocks, none new but `e0`: the table of 128 buckets all along.
const KEPT: Variant = Variant {
    blocks: &["e0", "e0", "e0", "e0"],
    ballast_entry: 2,
};
/// `e0`, `e1`: the ballast is taken at the first trap of `e1`, before the table regrows, and
/// never given back.
const EARLY: Variant = Variant {
    blocks: &["e0", "e1"],
    ballast_entry: 1,
};

impl Pair {
    fn kind_b(&mut self, source: &str) -> &'static str {
        let script = match self
            .agent
            .parse_script(&self.b, Source::Utf8(source), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            _ => return "parse",
        };
        match self.agent.evaluate_script(&script).unwrap() {
            HostOutcome::Normal(_) => "normal",
            HostOutcome::Throw(_) => "throw",
            HostOutcome::Terminated(Termination::MemoryBudget) => "memory",
            HostOutcome::Terminated(_) => "terminated",
        }
    }

    /// Take `BALLAST` at trap call `at` and give it back at `release_at` (-1: never).
    fn arm_ballast(&mut self, at: usize, release_at: i64) {
        let source = format!(
            "log = []; count = 0; blobAt = {at}; releaseAt = {release_at}; blobLen = {BALLAST}; \
             armed = true; 0"
        );
        assert_eq!(self.in_a(&source), normal("0"));
    }

    /// At trap call `at` take chunks of `CHUNK` bytes until the budget refuses one; `chunks`
    /// counts the ones that were taken.
    fn arm_probe(&mut self, at: usize) {
        let source = format!("log = []; count = 0; chunks = 0; probeAt = {at}; armed = true; 0");
        assert_eq!(self.in_a(&source), normal("0"));
    }

    fn collect(&mut self) -> u64 {
        assert!(matches!(self.agent.collect(), Ok(HostOutcome::Normal(_))));
        self.agent.heap_bytes().unwrap()
    }
}

/// The traps of an entry of `variant`: one for a name the set holds already (`CanDeclareGlobalVar`
/// on a bound property: the descriptor) and three for a name new to the set (that one, then the
/// descriptor and `isExtensible` of `CreateGlobalVarBinding`).
fn entry_traps(variant: Variant, index: usize) -> usize {
    let name = variant.blocks[index];
    if variant.blocks[..index].contains(&name) {
        1
    } else {
        3
    }
}

/// Where the ballast is taken and given back, as indexes of trap calls of the second script:
/// the variables make one trap each, then come the entries.
fn plan(variant: Variant) -> (usize, i64) {
    let at = VARS
        + (0..variant.ballast_entry)
            .map(|index| entry_traps(variant, index))
            .sum::<usize>();
    let release = if variant.blocks.len() > variant.ballast_entry + 1 {
        i64::try_from(at + entry_traps(variant, variant.ballast_entry)).unwrap()
    } else {
        -1
    };
    (at, release)
}

/// The heap after the bound names, collected.
fn base_bytes() -> u64 {
    let mut pair = pair_with(blob_limits(1 << 26));
    assert_eq!(pair.kind_b(&bound_all()), "normal");
    pair.collect()
}

/// The chunks of `CHUNK` bytes that fit the budget at the trap where the ballast is taken in
/// `variant`.
fn room_chunks(variant: Variant) -> u64 {
    let (at, _) = plan(variant);
    let mut pair = pair_with(blob_limits(4 << 20));
    assert_eq!(pair.kind_b(&bound_all()), "normal");
    pair.collect();
    pair.arm_probe(at);
    assert_eq!(pair.kind_b(&blob_script(variant.blocks)), "memory");
    let log = pair.log();
    let name = variant.blocks[variant.ballast_entry];
    assert_eq!(log[at], format!("getOwnPropertyDescriptor {name}"));
    match pair.in_a("chunks") {
        Outcome::Normal(count) => count.parse().unwrap(),
        other => panic!("{other:?}"),
    }
}

/// The growth of the set's table at its 113th name: the set is a `KeyedMap<Key, ()>` whose
/// table of 128 buckets (seven eighths full at 112 names) becomes one of 256, and `KeyedMap::
/// table_bytes_for` charges each bucket the 12 bytes of its slot (a `Key`) and one control byte:
/// 128 more buckets of 13 bytes, 1,664 bytes. The number is the table's, not this test's: the
/// engine has no reading of the set's own bytes that a test can call, so a change of the
/// table's layout or growth moves this one constant and nothing else.
const TABLE_GROWTH: u64 = 128 * (12 + 1);

/// The charge of the set of declared names. The two variants have the same number of blocks and
/// of variables, and the same script but for one name; in one the table of the set regrows
/// ([`TABLE_GROWTH`] bytes) before the trap and is live when the trap runs, in the other it does
/// not regrow. At the trap the room the budget has left is read in chunks of 256 bytes: the
/// regrown variant has at least [`TABLE_GROWTH`] less one and a half chunks (1,280 bytes) less.
/// With the charge of the set removed the two differ by what the name `e1` adds to the heap, a
/// few dozen bytes.
#[test]
fn the_charge_of_the_set_is_in_the_least_budget() {
    if COLLECT {
        return;
    }
    let (regrown, kept) = (room_chunks(REGROWN), room_chunks(KEPT));
    println!("chunks of {CHUNK} bytes: regrown {regrown}, kept {kept}");
    assert!(
        kept * CHUNK >= regrown * CHUNK + TABLE_GROWTH - 3 * CHUNK / 2,
        "the table of the set grew by {TABLE_GROWTH} bytes: the room left is {regrown} chunks \
         against {kept} (of {CHUNK} bytes): the table of the set is not charged"
    );
}

/// Every exit credits the set: the ballast is refused with the table live (the run ends in
/// `MemoryBudget` inside the function), once with the table of 256 buckets and once with the
/// table of 128 before it regrows, and the run returns with room; the heap after the ballast
/// is released and a collection reads the same after the second and the third run.
#[test]
fn the_set_is_credited_on_a_budget_termination_and_on_return() {
    if COLLECT {
        return;
    }
    let base = base_bytes();
    let refused = base + BALLAST as u64 / 2;
    let roomy = base + BALLAST as u64 + (2 << 20);
    for (label, variant, budget, kind) in [
        ("late, refused", REGROWN, refused, "memory"),
        ("early, refused", EARLY, refused, "memory"),
        ("late, returned", REGROWN, roomy, "throw"),
        ("early, returned", EARLY, roomy, "throw"),
    ] {
        let plan = plan(variant);
        let mut pair = pair_with(blob_limits(budget));
        assert_eq!(pair.kind_b(&bound_all()), "normal");
        pair.collect();
        let mut readings = Vec::new();
        for _ in 0..3 {
            pair.arm_ballast(plan.0, plan.1);
            let got = pair.kind_b(&blob_script(variant.blocks));
            assert_eq!(got, kind, "{label} at {budget}");
            pair.agent.host_mut().charges.clear();
            readings.push(pair.collect());
        }
        println!("{label} at {budget}: {readings:?}");
        assert_eq!(readings[2], readings[1], "{label}: the heap grows by a run");
    }
}

/// The same under a step budget in the seeding loop of a script with many `var` names, which
/// ends the function in the middle of the set's growth.
#[test]
fn the_set_is_credited_when_the_step_budget_ends_the_function() {
    let n: usize = if COLLECT { 30 } else { 600 };
    let source = format!("var {};\nthrow 0;\n{BLOCK}", names("a", n));
    let strict = format!("\"use strict\";\n{source}");
    let (_, strict_steps) = steps_of(&strict, 100_000_000);
    let mut lim = limits();
    lim.steps_per_entry = strict_steps + n as u64 / 2;
    let mut agent = agent_with(lim).unwrap();
    let realm = realm(&mut agent);
    let mut readings = Vec::new();
    for _ in 0..3 {
        let outcome = eval_text(&mut agent, &realm, &source);
        assert_eq!(outcome, Outcome::Terminated(Termination::StepBudget));
        assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
        readings.push(agent.heap_bytes().unwrap());
    }
    println!("{readings:?}");
    assert_eq!(readings[1], readings[0]);
    assert_eq!(readings[2], readings[0]);
}

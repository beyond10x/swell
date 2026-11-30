//! The Function builtins the harness files call (ECMA-262 20.2, `#sec-function-objects`):
//! `Function.prototype.call` (`#sec-function.prototype.call`), `Function.prototype.bind`
//! (`#sec-function.prototype.bind`) and the bound function exotic object it makes (10.4.1,
//! `#sec-bound-function-exotic-objects`, `#sec-boundfunctioncreate`). No script runs: the
//! targets are host functions that record the `this` value, the arguments and the new target
//! they receive. `Function.prototype[@@hasInstance]` needs a well-known symbol, which the host
//! interface does not hand out, so its test is a unit test of `builtins/function.rs`. Run also
//! with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{
    TestHost, agent, agent_with, data, get, get_object, global, is_error_of, key, limits, object,
    realm, string, text, thrown,
};
use support::script::{Outcome as ScriptOutcome, eval_text, parse};
use support::stack::{TestPath, test_path};
use swell::{Completion, Cx, HostCall, ObjectRef, Outcome, Value};

/// How a recorded value reads: a String by its text, a Number by its value, an object by its
/// "name", anything else by its debug form. A String whose record is gone reads as the error.
fn describe(cx: &mut Cx<'_, TestHost>, value: Value) -> String {
    match value {
        Value::Undefined => "undefined".to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(string) => cx
            .to_rust_string_lossy(string)
            .unwrap_or_else(|error| format!("{error:?}")),
        Value::Object(object) => match get(cx, object, "name") {
            Value::String(name) => cx.to_rust_string_lossy(name).unwrap(),
            _ => "object".to_string(),
        },
        other => format!("{other:?}"),
    }
}

/// A host function that records its `this`, its arguments and, when constructed, its new
/// target, as one line in the host. Called, it answers undefined; constructed, itself.
fn record(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let mut parts = vec![describe(cx, call.this)];
    for &arg in call.args {
        parts.push(describe(cx, arg));
    }
    if let Some(new_target) = call.new_target {
        let name = describe(cx, Value::Object(new_target));
        parts.push(format!("new.target={name}"));
    }
    cx.host_mut().calls.push(parts.join(" "));
    match call.new_target {
        Some(_) => Ok(Value::Object(call.callee)),
        None => Ok(Value::Undefined),
    }
}

/// A host function `name` of `length` that records its calls, a constructor when `constructor`.
fn recorder(
    cx: &mut Cx<'_, TestHost>,
    realm: &swell::Realm,
    name: &str,
    length: u32,
    constructor: bool,
) -> ObjectRef {
    let realm = cx.realm_ref(realm).unwrap();
    cx.new_host_function(realm, name, length, record, constructor, None)
        .unwrap()
        .unwrap()
}

/// `%Function.prototype%`, read as the prototype of `Error` (a builtin function of the realm).
fn function_prototype(cx: &mut Cx<'_, TestHost>, global: ObjectRef) -> ObjectRef {
    let object_constructor = get_object(cx, global, "Object");
    let get_prototype_of = get(cx, object_constructor, "getPrototypeOf");
    let error = get(cx, global, "Error");
    match cx
        .call(get_prototype_of, Value::Undefined, &[error])
        .unwrap()
        .unwrap()
    {
        Value::Object(prototype) => prototype,
        other => panic!("{other:?}"),
    }
}

/// `function.bind(this, ...args)` through `Function.prototype.bind`.
fn bind(
    cx: &mut Cx<'_, TestHost>,
    global: ObjectRef,
    function: Value,
    args: &[Value],
) -> Completion<Value> {
    let prototype = function_prototype(cx, global);
    let bind = get(cx, prototype, "bind");
    cx.call(bind, function, args).unwrap()
}

/// `#sec-function.prototype.call`: the target receives the first argument as its `this` and the
/// rest as its arguments, unchanged; with no argument, `this` is undefined; `call` of `call`
/// passes through; a this value that is not callable throws a TypeError. `call` is a builtin of
/// length 1.
#[test]
fn call_passes_this_and_arguments() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let calls = agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let f = Value::Object(recorder(cx, &realm, "f", 0, false));
            let prototype = function_prototype(cx, global);
            let call = get(cx, prototype, "call");
            let this = string(cx, "T");
            assert_eq!(
                cx.call(call, f, &[this, Value::Number(1.0), Value::Number(2.0)])
                    .unwrap()
                    .unwrap(),
                Value::Undefined
            );
            cx.call(call, f, &[]).unwrap().unwrap();
            cx.call(call, call, &[f, this, Value::Number(3.0)])
                .unwrap()
                .unwrap();
            let not_callable = Value::Object(cx.to_object(Value::Number(1.0)).unwrap().unwrap());
            let error = thrown(cx.call(call, not_callable, &[]).unwrap());
            assert!(is_error_of(cx, global, error, "TypeError"));
            let error = thrown(cx.call(call, Value::Undefined, &[]).unwrap());
            assert!(is_error_of(cx, global, error, "TypeError"));
            let Value::Object(call_object) = call else {
                panic!("{call:?}");
            };
            assert_eq!(get(cx, call_object, "length"), Value::Number(1.0));
            let name = get(cx, call_object, "name");
            assert_eq!(text(cx, name), "call");
            cx.host().calls.clone()
        })
        .unwrap();
    assert_eq!(calls, ["T 1 2", "undefined", "T 3"]);
}

/// `#sec-function.prototype.bind` with BoundFunctionCreate (`#sec-boundfunctioncreate`),
/// SetFunctionLength and SetFunctionName ("bound " and the target's name): the length is the
/// target's own Number length less the bound arguments, at least 0, +∞ for +∞, 0 for -∞, for a
/// length that is not a Number and for no own length; a name that is not a String is the empty
/// String. A bound function calls its target with the bound `this` and the bound arguments
/// before its own (10.4.1.1); a bound function of a bound function adds its arguments after the
/// inner ones and keeps the inner `this`. Constructed (10.4.1.2), the new target that is the
/// bound function becomes the target; another new target passes through; a bound function of a
/// function that is not a constructor is not one. Its [[Prototype]] is the target's and it has
/// no "prototype". A this value that is not callable throws a TypeError.
#[test]
fn bind_name_length_and_construct() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let calls = agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let object_constructor = get_object(cx, global, "Object");
            let f = recorder(cx, &realm, "f", 3, false);
            let this = string(cx, "T");
            let bound = bind(cx, global, Value::Object(f), &[this, Value::Number(1.0)]).unwrap();
            let Value::Object(bound_object) = bound else {
                panic!("{bound:?}");
            };
            let name = get(cx, bound_object, "name");
            assert_eq!(text(cx, name), "bound f");
            assert_eq!(get(cx, bound_object, "length"), Value::Number(2.0));
            let x = string(cx, "x");
            assert_eq!(
                cx.call(bound, Value::Null, &[x]).unwrap().unwrap(),
                Value::Undefined
            );

            let other_this = string(cx, "U");
            let twice = bind(cx, global, bound, &[other_this, Value::Number(2.0)]).unwrap();
            let Value::Object(twice_object) = twice else {
                panic!("{twice:?}");
            };
            let name = get(cx, twice_object, "name");
            assert_eq!(text(cx, name), "bound bound f");
            assert_eq!(get(cx, twice_object, "length"), Value::Number(1.0));
            let y = string(cx, "y");
            cx.call(twice, Value::Undefined, &[y]).unwrap().unwrap();

            // Prototype and "prototype".
            let get_prototype_of = get(cx, object_constructor, "getPrototypeOf");
            let prototype = cx
                .call(get_prototype_of, Value::Undefined, &[bound])
                .unwrap()
                .unwrap();
            assert_eq!(prototype, Value::Object(function_prototype(cx, global)));
            let object_prototype = get_object(cx, object_constructor, "prototype");
            let has_own = get(cx, object_prototype, "hasOwnProperty");
            let prototype_name = string(cx, "prototype");
            assert_eq!(
                cx.call(has_own, bound, &[prototype_name]).unwrap().unwrap(),
                Value::Boolean(false)
            );

            // The lengths.
            let length_key = key(cx, "length");
            let cases = [
                (Value::Number(f64::INFINITY), 1, f64::INFINITY),
                (Value::Number(f64::NEG_INFINITY), 0, 0.0),
                (Value::Number(2.5), 1, 1.0),
                (Value::Number(1.0), 3, 0.0),
                (string(cx, "3"), 0, 0.0),
            ];
            for (length, bound_args, expected) in cases {
                let g = recorder(cx, &realm, "g", 0, false);
                cx.define_property_or_throw(g, length_key, data(length, false, false, true))
                    .unwrap()
                    .unwrap();
                let mut args = vec![Value::Undefined];
                args.extend(std::iter::repeat_n(Value::Null, bound_args));
                let Value::Object(made) = bind(cx, global, Value::Object(g), &args).unwrap() else {
                    panic!("bind made no object");
                };
                assert_eq!(
                    get(cx, made, "length"),
                    Value::Number(expected),
                    "{length:?}"
                );
            }
            let g = recorder(cx, &realm, "g", 4, false);
            cx.delete_property_or_throw(g, length_key).unwrap().unwrap();
            let Value::Object(made) = bind(cx, global, Value::Object(g), &[]).unwrap() else {
                panic!("bind made no object");
            };
            assert_eq!(get(cx, made, "length"), Value::Number(0.0));

            // A name that is not a String.
            let name_key = key(cx, "name");
            cx.define_property_or_throw(g, name_key, data(Value::Number(5.0), false, false, true))
                .unwrap()
                .unwrap();
            let Value::Object(made) = bind(cx, global, Value::Object(g), &[]).unwrap() else {
                panic!("bind made no object");
            };
            let name = get(cx, made, "name");
            assert_eq!(text(cx, name), "bound ");

            // Construct.
            let constructor = recorder(cx, &realm, "C", 1, true);
            let ignored = string(cx, "ignored");
            let bound_constructor = bind(
                cx,
                global,
                Value::Object(constructor),
                &[ignored, Value::Number(1.0)],
            )
            .unwrap();
            let z = string(cx, "z");
            let made = cx
                .construct(bound_constructor, &[z], None)
                .unwrap()
                .unwrap();
            assert_eq!(made, Value::Object(constructor));
            let other = recorder(cx, &realm, "N", 0, true);
            cx.construct(bound_constructor, &[], Some(Value::Object(other)))
                .unwrap()
                .unwrap();
            let error = thrown(cx.construct(bound, &[], None).unwrap());
            assert!(is_error_of(cx, global, error, "TypeError"));

            // Not callable.
            let plain = cx.to_object(Value::Boolean(true)).unwrap().unwrap();
            let error = thrown(bind(cx, global, Value::Object(plain), &[]));
            assert!(is_error_of(cx, global, error, "TypeError"));
            let prototype = function_prototype(cx, global);
            let bind_function = get_object(cx, prototype, "bind");
            assert_eq!(get(cx, bind_function, "length"), Value::Number(1.0));
            cx.host().calls.clone()
        })
        .unwrap();
    assert_eq!(
        calls,
        [
            "T 1 x",
            "T 1 2 y",
            "undefined 1 z new.target=C",
            "undefined 1 new.target=N"
        ]
    );
}

/// The trace function of the bound function kind (`object/bound_function.rs`) reports
/// [[BoundTargetFunction]], [[BoundThis]] and [[BoundArguments]]: a bound function rooted alone,
/// whose target, `this` and arguments nothing else holds, survives two collections, and a call
/// shows the target receiving them (10.4.1.1).
#[test]
fn bound_target_this_and_arguments_survive_collect() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let (bound, undefined, third) = agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let f = recorder(cx, &realm, "f", 0, false);
            let this = string(cx, "bound this");
            let first = string(cx, "first");
            let second = string(cx, "second");
            let bound = bind(cx, global, Value::Object(f), &[this, first, second]).unwrap();
            let third = string(cx, "third");
            (
                cx.root(bound).unwrap(),
                cx.root(Value::Undefined).unwrap(),
                cx.root(third).unwrap(),
            )
        })
        .unwrap();
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
    let outcome = agent.call(&realm, &bound, &undefined, &[&third]).unwrap();
    assert!(matches!(outcome, Outcome::Normal(_)), "{outcome:?}");
    assert_eq!(agent.host().calls, ["bound this first second third"]);
}

/// Set in the environment of the child process a test starts.
const STACK_CHILD: &str = "SWELL_BUILTINS_FUNCTION_STACK_CHILD";

/// The stack of the thread the child runs its body on: 256 KiB, far less than a chain of
/// 100,000 links would take if each link were a Rust call.
const STACK_BYTES: usize = 256 * 1024;

/// Runs `body` on a thread of [`STACK_BYTES`] in a child process that runs only the test
/// `test`. A stack overflow aborts the process, which no test can catch in its own process; in
/// the child it fails this test alone, with the child's output.
fn on_small_stack(test: TestPath, body: fn()) {
    let done = format!("{STACK_CHILD}: {test} done");
    if std::env::var_os(STACK_CHILD).is_some() {
        crate::support::host::stack_thread(STACK_BYTES)
            .spawn(body)
            .unwrap()
            .join()
            .unwrap();
        println!("{done}");
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let out = std::process::Command::new(exe)
        .args(["--exact", test.as_str(), "--nocapture", "--test-threads=1"])
        .env(STACK_CHILD, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains(&done),
        "{test} on a stack of {STACK_BYTES} bytes: {}\n{stdout}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The number of links of the chain: 100,000; 2,000 with the feature `collect-every-safe-point`,
/// where each `bind` collects every link made so far, so the cost grows with the square of the
/// links (5,000 took 6.9 s there, so 100,000 would take about 46 minutes). The default mode
/// shows the stack bound; the collect mode shows that the chain stays rooted across every call.
const LINKS: u32 = if cfg!(feature = "collect-every-safe-point") {
    2_000
} else {
    100_000
};

/// The links of the chain in this run: [`LINKS`] in the collect mode; 50,000 in the default
/// mode's lane `slow` (`SWELL_FULL_COUNTS=1`; 100,000 took 2.7 CPU seconds alone there,
/// measured on 2026-11-22), 25,000 in its gate (100,000 took 19.0 s there at a load of 100 to
/// 110 on 17 cores, cargo-nextest). 25,000 still shows the stack bound: a Rust call per link
/// takes at least 16 bytes (a return address and a saved frame pointer), 400,000 bytes for the
/// chain, more than the [`STACK_BYTES`] (262,144) the chain is called on, and 50,000 three
/// times it.
fn links() -> u32 {
    if cfg!(feature = "collect-every-safe-point") {
        LINKS
    } else if std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1") {
        50_000
    } else {
        25_000
    }
}

/// A chain of 100,000 bound functions ([`links`] in this run), each bound to the one before
/// by `bind` through `cx.call`, is called and constructed on a 256 KiB stack: [[Call]] and
/// [[Construct]] (10.4.1.1, 10.4.1.2) gather the bound arguments in a loop over the chain, a step per link,
/// not by a Rust call per link. The target receives the innermost `this` and the arguments
/// innermost first; constructed, the new target that is the outermost link becomes the target.
/// Each link's "name" is set to undefined before the next bind, so that the names stay short
/// ("bound " and the empty String) instead of growing by six code units a link.
#[test]
fn bound_chain_of_100000_links_needs_no_rust_stack() {
    let test = test_path!("bound_chain_of_100000_links_needs_no_rust_stack");
    on_small_stack(test, || {
        let mut limits = limits();
        limits.memory_bytes = 512 * 1024 * 1024;
        let mut agent = agent_with(limits).unwrap();
        let realm = realm(&mut agent);
        let global_root = global(&mut agent, &realm);
        let calls = agent
            .with_cx(&realm, |cx| {
                let global = object(cx, &global_root);
                let target = recorder(cx, &realm, "C", 0, true);
                let prototype = function_prototype(cx, global);
                let bind_function = get(cx, prototype, "bind");
                let name_key = key(cx, "name");
                let inner_this = string(cx, "inner");
                let outer_this = string(cx, "outer");
                let first = string(cx, "first");
                let last = string(cx, "last");
                let mut chain = Value::Object(target);
                let links = links();
                for link in 0..links {
                    let args = match link {
                        0 => vec![inner_this, first],
                        _ if link == links - 1 => vec![outer_this, last],
                        _ => vec![outer_this],
                    };
                    chain = cx.call(bind_function, chain, &args).unwrap().unwrap();
                    let Value::Object(made) = chain else {
                        panic!("{chain:?}");
                    };
                    cx.define_property_or_throw(
                        made,
                        name_key,
                        data(Value::Undefined, false, false, true),
                    )
                    .unwrap()
                    .unwrap();
                }
                let argument = string(cx, "argument");
                assert_eq!(
                    cx.call(chain, Value::Undefined, &[argument])
                        .unwrap()
                        .unwrap(),
                    Value::Undefined
                );
                assert_eq!(
                    cx.construct(chain, &[], None).unwrap().unwrap(),
                    Value::Object(target)
                );
                cx.host().calls.clone()
            })
            .unwrap();
        assert_eq!(
            calls,
            [
                "inner first last argument",
                "undefined first last new.target=C"
            ]
        );
    });
}

/// The `caller` of a function as one word of a script: `none` for a function with no own
/// `caller`, else the kind of the descriptor (`=` and the value of a data property, `get/set` of
/// an accessor), then `w`, `e` and `c` for each of writable, enumerable and configurable that
/// is true.
const CALLER_WORD: &str = "function word(f) {\n\
     var d = Object.getOwnPropertyDescriptor(f, \"caller\");\n\
     if (d === undefined) return \"none\";\n\
     return ((\"value\" in d) ? \"=\" + String(d.value) : \"get/set\") +\n\
     (d.writable === true ? \"w\" : \"\") + (d.enumerable ? \"e\" : \"\") +\n\
     (d.configurable ? \"c\" : \"\");\n\
     }\n";

/// Forbidden Extensions (`#sec-forbidden-extensions`) lets a non-strict function carry an own
/// `caller` that is never a strict function: an ordinary function of a FunctionDeclaration, a
/// FunctionExpression or `Function(...)` has the data property `caller` holding undefined, not
/// writable, not enumerable, configurable. An arrow, a method, a generator, an async function,
/// a class constructor and a strict function have none, and reading `caller` of a strict
/// function finds the accessor of `%Function.prototype%` (AddRestrictedFunctionProperties,
/// `#sec-addrestrictedfunctionproperties`), whose getter throws a TypeError.
#[test]
fn a_sloppy_function_has_an_own_undefined_caller_and_a_strict_one_has_none() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let source = format!(
        "{CALLER_WORD}\
         function declaration() {{}}\n\
         function of(make) {{\n\
         try {{ return word(make()); }} catch (e) {{ return \"threw \" + e.name + \" \" + e.message; }}\n\
         }}\n\
         var words = [\n\
         of(() => declaration), of(() => function () {{}}), of(() => function named() {{}}),\n\
         of(() => new Function(\"\")), of(() => Function(\"a\", \"return a\")),\n\
         of(() => () => 1), of(() => ({{ m() {{}} }}).m),\n\
         of(() => Object.getOwnPropertyDescriptor({{ get g() {{ return 1; }} }}, \"g\").get),\n\
         of(() => function* () {{}}), of(() => async function () {{}}), of(() => async () => 1),\n\
         of(() => class {{}}), of(() => function () {{ \"use strict\"; }}),\n\
         of(() => new Function(\"'use strict';\"))\n\
         ];\n\
         var accessor = Object.getOwnPropertyDescriptor(Function.prototype, \"caller\");\n\
         var thrower;\n\
         try {{ (function () {{ \"use strict\"; }}).caller; thrower = \"read\"; }}\n\
         catch (e) {{ thrower = e.name; }}\n\
         words.join(\"|\") + \"|\" + typeof accessor.get + (accessor.get === accessor.set) +\n\
         \"|\" + thrower + \"|\" + declaration.caller + \"|\" + declaration.hasOwnProperty(\"caller\") +\n\
         \"|\" + Reflect.ownKeys(declaration).join();"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        ScriptOutcome::Normal(
            "\"=undefinedc|=undefinedc|=undefinedc|=undefinedc|=undefinedc|none|none|none|none|\
             none|none|none|none|none|functiontrue|TypeError|undefined|true|\
             length,name,prototype,caller\""
                .to_string()
        )
    );
}

/// The bytes a script adds to a fresh agent that holds `var f;`: `parse_script` of `make`
/// before the first reading, `live_bytes()` after a collection before and after the script
/// assigns `f`, and after a collection once the script `f = null` dropped it. Answers the
/// growth and the credit. The live reading, not `heap_bytes()`: the function and its prototype
/// may take the last free slots of the arena of objects where the realm leaves it full and grow
/// it once (114,688 bytes at 17 host functions of `task test-realm-sizes`), which the arenas keep
/// (`docs/design/engine.md`, decision 4); the property and its credit are in both readings.
fn function_bytes(make: &str) -> (u64, u64) {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "var f = null; 0;"),
        ScriptOutcome::Normal("0".to_string())
    );
    let make = parse(&mut agent, &realm, make);
    let drop_it = parse(&mut agent, &realm, "f = null; 0;");
    agent.collect().unwrap();
    let before = agent.live_bytes().unwrap();
    assert!(matches!(
        agent.evaluate_script(&make).unwrap(),
        Outcome::Normal(_)
    ));
    agent.collect().unwrap();
    let held = agent.live_bytes().unwrap();
    assert!(matches!(
        agent.evaluate_script(&drop_it).unwrap(),
        Outcome::Normal(_)
    ));
    agent.collect().unwrap();
    let freed = agent.live_bytes().unwrap();
    (held.saturating_sub(before), held.saturating_sub(freed))
}

/// The `caller` of a non-strict function is charged with the function (the same `add_property`
/// as its `length` and `name`), and the sweep that frees the function credits it: with the
/// script `f = function () {}` the function object holds exactly the bytes of one more own
/// data property than the same function made strict, which is what defining the key `caller`
/// on that strict function adds; and the collection after `f = null` gives back everything
/// the function held. An ordinary function has `length`, `name` and `prototype` in a list of
/// room for four, so its `caller` fills the fourth place and only a fifth property is what the
/// growth of the list pays for: each script therefore also sets a property `x`.
#[test]
fn a_function_with_caller_charges_the_property() {
    let (sloppy, sloppy_freed) = function_bytes("f = function () {}; f.x = 1; 0;");
    let (strict, strict_freed) = function_bytes("f = function () { \"use strict\"; }; f.x = 1; 0;");
    let (defined, defined_freed) = function_bytes(
        "f = function () { \"use strict\"; };\n\
         Object.defineProperty(f, \"caller\", { value: undefined, configurable: true });\n\
         f.x = 1; 0;",
    );
    let (sloppy_bare, _) = function_bytes("f = function () {}; 0;");
    let (strict_bare, _) = function_bytes("f = function () { \"use strict\"; }; 0;");
    assert_eq!(
        sloppy_bare, strict_bare,
        "the fourth place of the list is free: {sloppy_bare} bytes sloppy, {strict_bare} strict"
    );
    assert!(sloppy > strict, "{sloppy} bytes sloppy, {strict} strict");
    assert_eq!(
        sloppy, defined,
        "{sloppy} bytes sloppy, {defined} with the property defined"
    );
    assert_eq!(sloppy_freed, sloppy);
    assert_eq!(strict_freed, strict);
    assert_eq!(defined_freed, defined);
}

/// Which functions get the own `caller`. The script lists every function kind with the word it
/// expects and returns the mismatches, so the case reads as `""` when all hold: a function of
/// a block, of `eval` (direct and indirect, in sloppy and strict code), of `Function` bodies, of
/// class elements and of parameter defaults has it when the code that made it is sloppy;
/// `bind` results, accessors, methods, generators, async functions, `GeneratorFunction` and its
/// kin, arrows, classes and built-ins have none.
#[test]
fn every_function_kind_has_or_lacks_the_own_caller() {
    let source = format!(
        "{CALLER_WORD}{}",
        r##"
var bad = [];
function expect(label, f, want) {
  var got;
  try { got = word(f); } catch (e) { got = "threw " + e.name; }
  if (got !== want) bad.push(label + "=" + got + " want " + want);
}
var S = "=undefinedc", N = "none";
var inb; { function inblock() {} inb = inblock; }
expect("block", inb, S);
expect("direct eval expr", eval("(function(){})"), S);
eval("function evdecl() {}");
expect("direct eval decl", evdecl, S);
expect("indirect eval", (0, eval)("(function(){})"), S);
expect("indirect eval from strict", (function () { "use strict"; return (0, eval)("(function(){})"); })(), S);
expect("direct eval in strict", (function () { "use strict"; return eval("(function(){})"); })(), N);
expect("direct eval decl in strict", (function () { "use strict"; return eval("function q() {} q"); })(), N);
expect("Function body", Function("return function(){}")(), S);
expect("Function body strict", Function("'use strict'; return function(){}")(), N);
expect("Function from strict caller", (function () { "use strict"; return Function(""); })(), S);
expect("nested in strict", (function () { "use strict"; return function () {}; })(), N);
expect("nested decl in strict", (function () { "use strict"; function inner() {} return inner; })(), N);
var k1, k2, k3, k4;
class C {
  f1 = (k1 = function () {});
  static s1 = (k2 = function () {});
  static { k3 = function () {}; }
  [(k4 = function () {}, "m")]() {}
}
new C();
expect("class field", k1, N);
expect("class static field", k2, N);
expect("class static block", k3, N);
expect("class computed key", k4, N);
expect("param default", (function (a = function () {}) { return a; })(), S);
expect("param default in strict", (function () { "use strict"; return (function (a = function () {}) { return a; })(); })(), N);
expect("bind", (function () {}).bind(), N);
expect("bind of declaration", inb.bind(), N);
expect("getter", Object.getOwnPropertyDescriptor({ get g() { return 1; } }, "g").get, N);
expect("setter", Object.getOwnPropertyDescriptor({ set g(v) {} }, "g").set, N);
expect("computed method", ({ ["a" + "b"]() {} }).ab, N);
expect("computed function value", ({ ["a" + "b"]: function () {} }).ab, S);
expect("method", ({ m() {} }).m, N);
expect("generator method", ({ *m() {} }).m, N);
expect("async generator", async function* () {}, N);
expect("async arrow", async () => 1, N);
expect("async declaration", (async function ad() {}), N);
var GF = Object.getPrototypeOf(function* () {}).constructor;
var AF = Object.getPrototypeOf(async function () {}).constructor;
var AGF = Object.getPrototypeOf(async function* () {}).constructor;
expect("GeneratorFunction", GF(""), N);
expect("AsyncFunction", AF(""), N);
expect("AsyncGeneratorFunction", AGF(""), N);
expect("rest", function (a, ...r) {}, S);
expect("default param", function (a = 1) {}, S);
expect("destructuring", function ({ a }, [b]) {}, S);
expect("named expression", function me() { return me; }, S);
expect("arrow", () => {}, N);
expect("class", class {}, N);
expect("static method", (class { static m() {} }).m, N);
expect("method of class returns function", new (class { m() { return function () {}; } })().m(), N);
expect("generator", function* () {}, N);
expect("Function.prototype keeps its accessor", Function.prototype, "get/setc");
expect("builtin", Math.max, N);
expect("callee", (function () { return arguments.callee; })(), S);
expect("strict callee thrower", (function () { "use strict"; return Object.getOwnPropertyDescriptor(arguments, "callee").get; })(), N);
bad.join("|");
"##
    );
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        ScriptOutcome::Normal("\"\"".to_string())
    );
}

/// The own `caller` is an ordinary property: its key follows `prototype`, it is not enumerable
/// (`Object.keys`, `for`-`in`, `JSON.stringify` and `Object.assign` skip it), assignment is
/// silent in sloppy code and a TypeError in strict code, `defineProperty` can change it, `delete`
/// removes it so that the next read finds the poisoned accessor, a freeze freezes it and a
/// Proxy reports it.
#[test]
fn the_own_caller_is_an_ordinary_property() {
    let source = r##"
var bad = [];
function chk(label, got, want) { if (got !== want) bad.push(label + "=" + got + " want " + want); }
function thr(f) { try { return String(f()); } catch (e) { return "threw " + e.name; } }
function f() {}
chk("ownKeys", Reflect.ownKeys(f).join(), "length,name,prototype,caller");
chk("names", Object.getOwnPropertyNames(f).join(), "length,name,prototype,caller");
chk("Object.keys", Object.keys(f).join(), "");
var forin = []; for (var k in f) forin.push(k);
chk("for-in", forin.join(), "");
chk("JSON", String(JSON.stringify(f)), "undefined");
chk("JSON in object", JSON.stringify({ f: f, a: 1 }), "{\"a\":1}");
chk("assign", Object.getOwnPropertyNames(Object.assign({}, f)).join(), "");
chk("hasOwn arguments", f.hasOwnProperty("arguments"), false);
chk("f.arguments", thr(function () { return f.arguments; }), "threw TypeError");
chk("sloppy set", (function () { f.caller = 1; return String(f.caller); })(), "undefined");
chk("strict set", thr(function () { "use strict"; f.caller = 1; }), "threw TypeError");
chk("prototype keys", Reflect.ownKeys(f.prototype).join(), "constructor");
chk("prototype.constructor.caller", String(f.prototype.constructor.caller), "undefined");
var g = function () {};
Object.freeze(g);
chk("frozen", Object.isFrozen(g), true);
var d = Object.getOwnPropertyDescriptor(g, "caller");
chk("frozen desc", d.value + "," + d.writable + "," + d.enumerable + "," + d.configurable, "undefined,false,false,false");
var h = function () {};
var t = function () { "use strict"; };
Object.defineProperty(h, "caller", { value: t });
chk("redefine reads", h.caller === t, true);
h.x = 1;
chk("order", Reflect.ownKeys(h).join(), "length,name,prototype,caller,x");
chk("delete", delete f.caller, true);
chk("read after delete", thr(function () { return f.caller; }), "threw TypeError");
chk("own after delete", f.hasOwnProperty("caller"), false);
chk("keys after delete", Reflect.ownKeys(f).join(), "length,name,prototype");
chk("sloppy set after delete", thr(function () { f.caller = 2; }), "threw TypeError");
var p = new Proxy(function () {}, {});
var pd = Object.getOwnPropertyDescriptor(p, "caller");
chk("proxy desc", pd.value + "," + pd.writable + "," + pd.enumerable + "," + pd.configurable, "undefined,false,false,true");
var s = function () { "use strict"; };
chk("strict keys", Reflect.ownKeys(s).join(), "length,name,prototype");
chk("strict read", thr(function () { return s.caller; }), "threw TypeError");
chk("bound keys", Reflect.ownKeys((function () {}).bind()).join(), "length,name");
bad.join("|");
"##;
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        ScriptOutcome::Normal("\"\"".to_string())
    );
}

/// The steps spent making a function do not depend on its `caller`: twenty sloppy and twenty
/// strict functions made in a loop cost the same.
#[test]
fn making_a_function_spends_no_steps_for_caller() {
    let steps = |source: &str| {
        let mut agent = agent_with(limits()).unwrap();
        let realm = realm(&mut agent);
        let outcome = support::script::eval(&mut agent, &realm, source);
        let spent = agent.last_entry_steps().unwrap();
        assert!(matches!(outcome, swell::Outcome::Normal(_)));
        spent
    };
    let sloppy = steps("var a; for (var i = 0; i < 20; i++) { a = function () {}; } 0;");
    let strict =
        steps("var a; for (var i = 0; i < 20; i++) { a = function () { \"use strict\"; }; } 0;");
    assert_eq!(sloppy, strict);
}

/// How many elements the loop of [`loop_readings`] makes.
fn loop_count() -> u32 {
    if cfg!(feature = "collect-every-safe-point") {
        20
    } else {
        300
    }
}

/// Elements made in a loop and kept, under a memory budget one byte under what the run holds:
/// the run ends in `Terminated(MemoryBudget)` with the agent `Alive`. The readings of
/// `live_bytes()` after a collection are `(before the run, after the ended run, after a script
/// that ran on and a collection)`.
fn loop_readings(element: &str) -> (u64, u64, u64) {
    let count = loop_count();
    let source = format!(
        "(function () {{ var a = []; for (var i = 0; i < {count}; i++) a.push({element}); keep = a; return 0; }})();"
    );
    let measure = |memory: u64| {
        let mut budget = limits();
        budget.memory_bytes = memory;
        let mut agent = agent_with(budget).unwrap();
        let realm = realm(&mut agent);
        assert_eq!(
            support::host::number_answer(&mut agent, &realm, "var keep = null; 0;"),
            Ok(0.0)
        );
        agent.collect().unwrap();
        let before = agent.heap_bytes().unwrap();
        let live = agent.live_bytes().unwrap();
        let outcome = support::host::number_answer(&mut agent, &realm, &source);
        (agent, realm, (before, live), outcome)
    };
    let (mut agent, _realm, (before, live_before), outcome) = measure(64 * 1024 * 1024);
    assert_eq!(outcome, Ok(0.0));
    agent.collect().unwrap();
    let held = agent.heap_bytes().unwrap();
    let (mut agent, realm, before2, outcome) = measure(held - 1);
    assert_eq!(before2, (before, live_before));
    assert_eq!(
        outcome,
        Err("Terminated(MemoryBudget)".to_string()),
        "{element}"
    );
    assert_eq!(agent.state(), swell::AgentState::Alive);
    agent.collect().unwrap();
    let ended = agent.heap_bytes().unwrap();
    let live_ended = agent.live_bytes().unwrap();
    // Every answer is read as a Number with no allocation (`support::host::number_answer`): the
    // String `describe` makes of it can need a growth of the arena of Strings that the budget
    // does not hold (at 9 host functions of `task test-realm-sizes`), and the reading after it
    // is compared with the one before.
    assert_eq!(
        support::host::number_answer(&mut agent, &realm, "0;"),
        Ok(0.0)
    );
    agent.collect().unwrap();
    let after = agent.heap_bytes().unwrap();
    let live_after = agent.live_bytes().unwrap();
    // The records come back exactly; `heap_bytes()` keeps the capacity of the arenas the run
    // grew (decision 2, "Two readings of the heap"), so it stays above the reading before.
    assert_eq!(live_after, live_before, "{element}");
    assert!(after >= before, "{element}: {before} -> {after}");
    assert_eq!(after, ended, "{element}");
    (live_before, live_ended, live_after)
}

/// Sloppy and strict functions made in a loop under a budget one byte under the need end in the
/// memory budget with the agent alive, and give back every record (`live_bytes()` reads what it
/// read before the run, as the loop's own assertion says); what they hold after the ended run
/// and a collection (`live_bytes()`) is the same for both, so the own `caller` does not make the
/// ended run keep more than a function without it. The capacity the arenas keep
/// (`heap_bytes()`) is not compared: it moves with the record at which the budget ends each
/// run, and differed by one doubling of an arena (57,344 bytes) at 9 host functions of
/// `task test-realm-sizes`. Its claim is that nothing stays charged; the reuse of slots is held
/// by the tests that run inside `support::host::assert_the_runs_reuse_their_slots`.
#[test]
fn functions_in_a_loop_end_in_the_memory_budget_and_give_back() {
    let sloppy = loop_readings("function () {}");
    let strict = loop_readings("function () { \"use strict\"; }");
    assert_eq!(sloppy, strict);
}

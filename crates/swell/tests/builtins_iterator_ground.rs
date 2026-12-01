//! The ground of the Iterator helpers of slice 15
//! (`story:iterator-constructor-helper-objects-and-from`): the `%Iterator%` constructor
//! (`#sec-iterator-constructor`), the accessors `constructor` and `[%Symbol.toStringTag%]` of
//! `%Iterator.prototype%` (`#sec-iteratorprototype-constructor`,
//! `#sec-iteratorprototype-%symbol.tostringtag%`), `Iterator.from` (`#sec-iterator.from`) with
//! `%WrapForValidIteratorPrototype%` (`#sec-%wrapforvaliditeratorprototype%-object`), and the
//! places the walk of `builtins_symbol_values` reaches. The rest of their behaviour is held by
//! test262 (`built-ins/Iterator`). Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::limits;
use support::script::{Outcome, run, run_both};
use swell::{Limits, Termination};

/// A script's source after the declaration of an endless iterator that is no Iterator and the
/// wrapper `Iterator.from` makes of it (`#sec-iterator.from`, steps 3 to 5).
const ENDLESS: &str = "var endless = { next: function () { return { value: 1, done: false }; } };\n\
     var w = Iterator.from(endless);\n";

/// `%WrapForValidIteratorPrototype%.next` (`#sec-%wrapforvaliditeratorprototype%.next`) calls
/// [[NextMethod]] of [[Iterated]] through the agent's call path, which charges the call's step:
/// the loop `for (var i = 0; i < 1000; i++) w.next()` over a wrapper of an endless iterator
/// exceeds `steps_per_entry` of 2,000 (a call costs over 20 steps, so 100 of them pass it) and
/// the run ends in `StepBudget`; a loop of 5 calls under the same limit completes, so the limit
/// is not the reason. The count and the limit are small because a collection at every safe point
/// costs the heap's size at each step.
#[test]
fn iterator_from_wrapper_next_charges_a_step_per_call() {
    let few = || Limits {
        steps_per_entry: 2_000,
        ..limits()
    };
    assert_eq!(
        run(
            few(),
            &format!(
                "{ENDLESS}var r;\nfor (var i = 0; i < 5; i++) r = w.next();\nr.value + \",\" + r.done;"
            )
        ),
        Outcome::Normal("\"1,false\"".to_string()),
        "five calls fit the limit and answer the result of the endless iterator"
    );
    assert_eq!(
        run(
            few(),
            &format!("{ENDLESS}for (var i = 0; i < 1000; i++) w.next();")
        ),
        Outcome::Terminated(Termination::StepBudget),
        "a thousand calls do not"
    );
}

/// `#sec-iteratorprototype-constructor` and `#sec-iteratorprototype-%symbol.tostringtag%`:
/// each of the two properties is an accessor { [[Enumerable]]: false, [[Configurable]]: true }
/// whose getter (length 0) and setter (length 1) are built-in functions the realm makes, named
/// "get <key>" and "set <key>"; the getters answer `%Iterator%` and "Iterator". The walk of
/// `builtins_symbol_values` reaches the four functions: the file of its places names each once.
#[test]
fn iterator_prototype_accessors_are_functions_in_both_places() {
    let (sloppy, strict) = run_both(
        "var p = Iterator.prototype, out = [];\n\
         var keys = [\"constructor\", Symbol.toStringTag];\n\
         for (var i = 0; i < keys.length; i++) {\n\
           var d = Object.getOwnPropertyDescriptor(p, keys[i]);\n\
           out.push(typeof d.get, typeof d.set, d.get.length, d.set.length,\n\
                    d.enumerable, d.configurable, d.get.name, d.set.name);\n\
         }\n\
         out.push(p.constructor === Iterator, p[Symbol.toStringTag]);\n\
         out.join();",
    );
    let expected = Outcome::Normal(
        "\"function,function,0,1,false,true,get constructor,set constructor,\
         function,function,0,1,false,true,get [Symbol.toStringTag],set [Symbol.toStringTag],\
         true,Iterator\""
            .to_string(),
    );
    assert_eq!(sloppy, expected, "sloppy");
    assert_eq!(strict, expected, "strict");
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/realm_places.txt"
    );
    let places = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    for place in [
        "global.Iterator.prototype.constructor get",
        "global.Iterator.prototype.constructor set",
        "global.Iterator.prototype[Symbol(Symbol.toStringTag)] get",
        "global.Iterator.prototype[Symbol(Symbol.toStringTag)] set",
    ] {
        let lines = places.lines().filter(|line| *line == place).count();
        assert_eq!(lines, 1, "{place} is on {lines} lines of {path}");
    }
}

/// A script's answer in both modes, compared with `expected` (an `out.join(";")`).
fn both_modes(source: &str, expected: &str) {
    let (sloppy, strict) = run_both(source);
    let expected = Outcome::Normal(format!("{expected:?}"));
    assert_eq!(sloppy, expected, "sloppy");
    assert_eq!(strict, expected, "strict");
}

const PRELUDE: &str = r#"
var out = [];
function t(f) { try { f(); return "ok"; } catch (e) { return e instanceof TypeError ? "TE" : e instanceof RangeError ? "RE" : "E:" + e; } }
function desc(o, k) { var d = Object.getOwnPropertyDescriptor(o, k); return d ? [d.writable, d.enumerable, d.configurable].join() : "none"; }
"#;

/// `#sec-iterator`: NewTarget undefined or the active function throws; any other NewTarget
/// makes an object from its `prototype`, from `%Iterator.prototype%` of the realm of NewTarget
/// when that is no object.
#[test]
fn iterator_constructor_clauses() {
    both_modes(
        &format!(
            r#"{PRELUDE}
out.push(t(function () {{ Iterator(); }}));
out.push(t(function () {{ new Iterator(); }}));
out.push(t(function () {{ Iterator.call({{}}); }}));
out.push(t(function () {{ Reflect.construct(Iterator, [], Iterator); }}));
class I extends Iterator {{}}
out.push(Object.getPrototypeOf(new I()) === I.prototype);
out.push(Object.getPrototypeOf(Reflect.construct(Iterator, [], Object)) === Object.prototype);
function NT() {{}}
NT.prototype = 1;
out.push(Object.getPrototypeOf(Reflect.construct(Iterator, [], NT)) === Iterator.prototype);
out.push(Iterator.length, Iterator.name, desc(Iterator, "prototype"), desc(Iterator, "length"), desc(Iterator, "name"));
out.push(typeof Iterator, desc(this, "Iterator"));
class X extends Iterator {{ constructor() {{ super(); }} }}
out.push(X.prototype.constructor === X, new X().constructor === X, desc(X.prototype, "constructor"));
out.push(Array.prototype[Symbol.iterator]().constructor === Iterator);
out.push(Reflect.ownKeys(Iterator.prototype).map(String).join("|"));
out.push(Object.getOwnPropertyNames(Iterator).join("|"));
out.push(Iterator.from.name, Iterator.from.length, desc(Iterator, "from"), t(function () {{ new Iterator.from({{}}); }}));
out.push(Object.getPrototypeOf(Iterator) === Function.prototype);
out.join(";");"#
        ),
        "TE;TE;TE;TE;true;true;true;0;Iterator;false,false,false;false,false,true;false,false,true;\
         function;true,false,true;true;true;true,false,true;true;\
         constructor|drop|filter|flatMap|map|take|every|find|forEach|includes|reduce|some|toArray|chunks|windows|Symbol(Symbol.iterator)|Symbol(Symbol.toStringTag)|Symbol(Symbol.dispose);length|name|from|prototype|concat|zip|zipKeyed;\
         from;1;true,false,true;TE;true",
    );
}

/// A script that runs SetterThatIgnoresPrototypeProperties
/// (`#sec-setterthatignoresprototypeproperties`) through the setter of the property `key` (source
/// text) of `%Iterator.prototype%`, over every clause of it.
fn setter_script(key: &str) -> String {
    format!(
        r#"{PRELUDE}
var ip = Iterator.prototype;
var key = {key};
var set = Object.getOwnPropertyDescriptor(ip, key).set;
function c(th) {{ return t(function () {{ set.call(th, "v"); }}); }}
out.push(c(undefined), c(null), c(1), c("s"), c(true), c(Symbol()), c(ip));
var o = {{}};
out.push(c(o), desc(o, key), o[key]);
out.push(c(Object.freeze({{}})), c(Object.preventExtensions({{}})));
var nw = Object.defineProperty({{}}, key, {{ value: 1, writable: false, configurable: true }});
out.push(c(nw), nw[key]);
var log = [];
var acc = Object.defineProperty({{}}, key, {{ set: function (v) {{ log.push(v); }}, configurable: true }});
out.push(c(acc), log.join(), desc(acc, key));
var noset = Object.defineProperty({{}}, key, {{ get: function () {{ return 1; }}, configurable: true }});
out.push(c(noset));
var plain = {{}}; plain[key] = 1;
out.push(c(plain), plain[key]);
var calls = [];
var p = new Proxy({{}}, {{
  getOwnPropertyDescriptor: function (tg, kk) {{ calls.push("gopd"); return Reflect.getOwnPropertyDescriptor(tg, kk); }},
  defineProperty: function (tg, kk, d) {{ calls.push("dp:" + d.writable + d.enumerable + d.configurable); return Reflect.defineProperty(tg, kk, d); }},
  set: function () {{ calls.push("set"); return true; }}
}});
out.push(c(p), calls.join("/"));
var sub = Object.create(ip);
sub[key] = "x";
out.push(desc(sub, key), Object.getOwnPropertyDescriptor(sub, key).value);
out.join(";");"#
    )
}

/// What `setter_script` answers for either property.
const SETTER_ANSWER: &str = "TE;TE;TE;TE;TE;TE;TE;ok;true,true,true;v;TE;TE;TE;1;ok;v;,false,true;TE;ok;v;ok;\
     gopd/dp:truetruetrue;true,true,true;x";

/// The setter of `constructor` through every clause of the abstract operation.
#[test]
fn iterator_prototype_constructor_setter_ignores_prototype_properties() {
    both_modes(&setter_script("\"constructor\""), SETTER_ANSWER);
}

/// The setter of `@@toStringTag` through every clause of the abstract operation.
#[test]
fn iterator_prototype_to_string_tag_setter_ignores_prototype_properties() {
    both_modes(&setter_script("Symbol.toStringTag"), SETTER_ANSWER);
}

/// The getters answer `%Iterator%` and "Iterator" for any this value, and an assignment to
/// `%Iterator.prototype%` itself throws a TypeError and leaves both properties as they are.
#[test]
fn iterator_prototype_getters_answer_and_its_own_assignments_throw() {
    both_modes(
        &format!(
            r#"{PRELUDE}
var ip = Iterator.prototype;
out.push(Object.getOwnPropertyDescriptor(ip, "constructor").get.call(1) === Iterator);
out.push(Object.getOwnPropertyDescriptor(ip, Symbol.toStringTag).get.call(undefined));
out.push(t(function () {{ ip.constructor = 1; }}), t(function () {{ ip[Symbol.toStringTag] = "T"; }}));
out.push(ip.constructor === Iterator, ip[Symbol.toStringTag]);
out.join(";");"#
        ),
        "true;Iterator;TE;TE;true;Iterator",
    );
}

/// The web-compat reason of the setter: instances that assign `constructor` or `@@toStringTag`.
#[test]
fn iterator_prototype_setters_on_instances() {
    both_modes(
        &format!(
            r#"{PRELUDE}
var ts = Object.prototype.toString;
var ai = [][Symbol.iterator]();
function* g() {{}}
var go = g();
class C extends Iterator {{}}
var c = new C();
var bare = Object.create(Iterator.prototype);
var objs = [ai, go, c, bare];
for (var i = 0; i < objs.length; i++) {{
  var o = objs[i];
  var before = ts.call(o);
  var r1 = Reflect.set(o, Symbol.toStringTag, "T");
  var r2 = Reflect.set(o, "constructor", 5);
  out.push(before, r1, r2, ts.call(o), Object.hasOwn(o, "constructor"), Object.hasOwn(o, Symbol.toStringTag));
}}
out.join(";");"#
        ),
        "[object Array Iterator];false;true;[object Array Iterator];true;false;\
         [object Generator];false;false;[object Generator];false;false;\
         [object Iterator];true;true;[object T];true;true;\
         [object Iterator];true;true;[object T];true;true",
    );
}

/// GetIteratorFlattenable (`#sec-getiteratorflattenable`) with iterate-string-primitives, and
/// the identity answer of `Iterator.from`.
#[test]
fn iterator_from_flattenable_and_identity() {
    both_modes(
        &format!(
            r#"{PRELUDE}
function end() {{ return {{ done: true }}; }}
var ts = Object.prototype.toString;
var sip = Object.getPrototypeOf(""[Symbol.iterator]());
var s = Iterator.from("a😀b");
out.push(Object.getPrototypeOf(s) === sip, [].concat(Array.from(s)).length);
var ran = 0;
var protos = [Number.prototype, Boolean.prototype, Symbol.prototype, BigInt.prototype];
for (var i = 0; i < protos.length; i++) Object.defineProperty(protos[i], Symbol.iterator, {{ get: function () {{ ran++; }}, configurable: true }});
var prims = [1, true, Symbol(), 1n, null, undefined, NaN];
out.push(prims.map(function (p) {{ return t(function () {{ Iterator.from(p); }}); }}).join(), ran);
for (var i = 0; i < protos.length; i++) delete protos[i][Symbol.iterator];
var o1 = {{ [Symbol.iterator]: undefined, next: end }};
var o2 = {{ [Symbol.iterator]: null, next: end }};
var w1 = Iterator.from(o1);
out.push(w1 !== o1, typeof w1.next, w1.next().done, Iterator.from(o2) !== o2);
out.push(t(function () {{ Iterator.from({{ [Symbol.iterator]: 5 }}); }}), t(function () {{ Iterator.from({{ [Symbol.iterator]: {{}} }}); }}));
out.push(t(function () {{ Iterator.from({{ [Symbol.iterator]() {{ return 1; }} }}); }}), t(function () {{ Iterator.from({{ [Symbol.iterator]() {{ return null; }} }}); }}));
out.push(t(function () {{ Iterator.from({{}}); }}), t(function () {{ Iterator.from({{}}).next(); }}), t(function () {{ Iterator.from(); }}));
var log = [];
var lo = {{ [Symbol.iterator]() {{ log.push("iter"); return this; }}, get next() {{ log.push("next"); return function () {{ log.push("called"); return {{ done: true }}; }}; }} }};
var lw = Iterator.from(lo);
log.push("|");
lw.next(); lw.next();
out.push(log.join());
var inst = Object.create(Iterator.prototype); inst.next = end;
class C extends Iterator {{ next() {{ return {{ done: true }}; }} }}
function* g() {{}}
var ids = [inst, [][Symbol.iterator](), g(), new C(), s, new Map().entries(), "x"[Symbol.iterator]()];
out.push(ids.map(function (x) {{ return Iterator.from(x) === x; }}).join());
var px = new Proxy({{ next: end }}, {{ getPrototypeOf: function () {{ throw new RangeError("x"); }} }});
out.push(t(function () {{ Iterator.from(px); }}));
var pi = new Proxy(inst, {{}});
out.push(Iterator.from(pi) === pi);
var np = Object.create(null); np.next = end;
out.push(Iterator.from(np) !== np);
var seen = 0;
var sp = Object.create(Iterator.prototype, {{ next: {{ get: function () {{ seen++; return end; }} }} }});
out.push(Iterator.from(sp) === sp, seen);
var rep = String.prototype[Symbol.iterator];
String.prototype[Symbol.iterator] = function () {{ return {{ next: function () {{ return {{ done: true }}; }} }}; }};
var rw = Iterator.from("abc");
out.push(typeof rw, ts.call(rw), Object.getPrototypeOf(rw) !== sip, rw.next().done);
delete String.prototype[Symbol.iterator];
out.push(t(function () {{ Iterator.from("abc"); }}));
String.prototype[Symbol.iterator] = function () {{ return 1; }};
out.push(t(function () {{ Iterator.from("abc"); }}));
String.prototype[Symbol.iterator] = rep;
out.join(";");"#
        ),
        "true;3;TE,TE,TE,TE,TE,TE,TE;0;true;function;true;true;TE;TE;TE;TE;ok;TE;TE;\
         iter,next,|,called,called;true,true,true,true,true,true,true;RE;true;true;true;1;\
         object;[object Iterator];true;true;TE;TE",
    );
}

/// `%WrapForValidIteratorPrototype%` (`#sec-%wrapforvaliditeratorprototype%-object`).
#[test]
fn wrapper_prototype_next_and_return() {
    both_modes(
        &format!(
            r#"{PRELUDE}
var ts = Object.prototype.toString;
function end() {{ return {{ done: true }}; }}
var u = {{ next: end }};
var w = Iterator.from(u);
var wp = Object.getPrototypeOf(w);
out.push(wp !== Iterator.prototype, Object.getPrototypeOf(wp) === Iterator.prototype, Reflect.ownKeys(wp).map(String).join("|"));
out.push(wp.next.length, wp.return.length, wp.next.name, wp.return.name, desc(wp, "next"), desc(wp, "return"));
out.push(w.throw, w instanceof Iterator, Object.hasOwn(wp, Symbol.toStringTag), w[Symbol.toStringTag], ts.call(w));
out.push(Object.getPrototypeOf(Iterator.from({{ next: end }})) === wp);
var calls = [];
var u2 = {{
  next: function () {{ calls.push("n:" + (this === u2) + arguments.length); return 7; }},
  return: function () {{ calls.push("r:" + (this === u2) + arguments.length); return 8; }}
}};
var w2 = Iterator.from(u2);
out.push(w2.next(1, 2), w2.return(1, 2), calls.join());
u2.return = function () {{ return 9; }};
u2.next = function () {{ return 10; }};
out.push(w2.return(), w2.next());
delete u2.return;
var r = w2.return();
out.push(r.value, r.done, Object.getPrototypeOf(r) === Object.prototype, Reflect.ownKeys(r).join());
u2.return = null;
r = w2.return();
out.push(r.value, r.done);
u2.return = 1;
out.push(t(function () {{ w2.return(); }}));
u2.return = function () {{ return 5; }};
out.push(w2.return());
u2.return = function () {{ return undefined; }};
out.push(w2.return());
u2.return = function () {{ throw new RangeError("r"); }};
out.push(t(function () {{ w2.return(); }}));
var wnext = wp.next, wret = wp.return;
out.push([{{}}, undefined, 1, Iterator.prototype, wp, Object.create(w), new Proxy(w, {{}}), u].map(function (x) {{
  return t(function () {{ wnext.call(x); }}) + t(function () {{ wret.call(x); }});
}}).join());
var gets = 0;
var u3 = {{ next: end, get return() {{ gets++; return undefined; }} }};
var w3 = Iterator.from(u3);
out.push(gets);
w3.return(); w3.return();
out.push(gets);
var u4 = {{ next: function () {{ return 1; }} }};
out.push(Iterator.from(u4).next());
var u5 = {{ next: function () {{ throw new RangeError(); }} }};
out.push(t(function () {{ Iterator.from(u5).next(); }}));
out.join(";");"#
        ),
        "true;true;next|return;0;0;next;return;true,false,true;true,false,true;;true;false;Iterator;\
         [object Iterator];true;7;8;n:true0,r:true0;9;7;;true;true;value,done;;true;TE;5;;RE;\
         TETE,TETE,TETE,TETE,TETE,TETE,TETE,TETE;0;2;1;RE",
    );
}

/// A wrapper held by a variable only keeps its iterator, the state of it and its `next`
/// method alive. With a collection at every safe point a few rounds suffice (each costs the
/// heap's size); without one the rounds run longer.
#[test]
fn wrapper_survives_collections() {
    let n = if cfg!(feature = "collect-every-safe-point") {
        6
    } else {
        30
    };
    both_modes(
        &format!(
            r#"{PRELUDE}
var it = {{ n: 0, next: function () {{ return {{ done: false, value: {{ n: this.n++ }} }}; }} }};
var w = Iterator.from(it);
it = null;
var last;
for (var i = 0; i < {n}; i++) last = w.next();
out.push(last.done, last.value.n);
var holder = {{ next: function () {{ return {{ done: false, value: 42 }}; }} }};
var w2 = Iterator.from(holder);
holder.next = undefined;
holder = null;
var junk;
for (var j = 0; j < {n}; j++) junk = {{ a: [j] }};
out.push(w2.next().value);
out.join(";");"#
        ),
        &format!("false;{};42", n - 1),
    );
}

/// Bytes after a collection with `w` dropped: the wrapper, its record and its handles are all
/// freed, so a second round leaves the same reading as the first.
#[test]
fn wrapper_bytes_return_to_the_base() {
    let mut agent = support::host::agent().unwrap();
    let realm = support::host::realm(&mut agent);
    let round = "var w = Iterator.from({ next: function () { return { done: false, value: {} }; } });\n\
                 for (var i = 0; i < 20; i++) w.next();\nw = null;";
    let mut reading = Vec::new();
    for _ in 0..3 {
        assert_eq!(
            support::script::eval_text(&mut agent, &realm, round),
            Outcome::Normal("null".to_string())
        );
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        reading.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(reading[1], reading[2], "{reading:?}");
    assert_eq!(reading[0], reading[1], "{reading:?}");
}

/// The script of the sweeps: `Iterator.from(obj)` and twenty `next()` calls.
const SWEEP: &str = "var w = Iterator.from({ next: function () { return { done: false, value: 1 }; } });\n\
                     for (var i = 0; i < 20; i++) w.next();\ni;";

/// The values of a sweep: the whole list, and with a collection at every safe point only its ends
/// (a run costs the heap's size at each step there).
fn sweep_values(all: &[u64]) -> Vec<u64> {
    if cfg!(feature = "collect-every-safe-point") {
        vec![all[0], all[all.len() - 1]]
    } else {
        all.to_vec()
    }
}

/// A sweep of the memory budget over `Iterator.from(obj)` and twenty `next()` calls: each run
/// completes or ends in `MemoryBudget` within the budget, the agent stays alive, and answers the
/// next script after a collection.
#[test]
fn iterator_from_memory_budget_sweep() {
    let base = {
        let mut agent = support::host::agent().unwrap();
        let _realm = support::host::realm(&mut agent);
        agent.collect().unwrap();
        agent.heap_bytes().unwrap()
    };
    let mut ended = (0, 0);
    for extra in sweep_values(&[0, 5_000, 20_000, 40_000, 80_000, 160_000, 320_000, 640_000]) {
        let mut memory = limits();
        memory.memory_bytes = base + extra;
        let mut agent = support::host::agent_with(memory).unwrap();
        let realm = support::host::realm(&mut agent);
        // The answers are read as Numbers with no allocation (`support::host::number_answer`):
        // the String `describe` makes of a Number can need a growth of the arena of Strings that
        // the budget does not hold (at 8 and 10 host functions of `task test-realm-sizes`).
        // A run or a parse that the budget ended.
        let budget_ended = |answer: &str| answer.ends_with("Terminated(MemoryBudget)");
        match support::host::number_answer(&mut agent, &realm, SWEEP) {
            Ok(number) => {
                assert_eq!(number, 20.0);
                ended.0 += 1;
            }
            Err(answer) if budget_ended(&answer) => ended.1 += 1,
            other => panic!("memory +{extra}: {other:?}"),
        }
        assert!(agent.heap_bytes().unwrap() <= base + extra);
        assert_eq!(agent.state(), swell::AgentState::Alive, "memory +{extra}");
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        match support::host::number_answer(&mut agent, &realm, "1 + 1;") {
            Ok(_) => {}
            Err(answer) if budget_ended(&answer) => {}
            other => panic!("after memory +{extra}: {other:?}"),
        }
    }
    assert!(ended.0 > 0 && ended.1 > 0, "the sweep saw {ended:?}");
}

/// A sweep of the step budget over the same script: each run completes or ends in `StepBudget`,
/// the agent stays alive and answers the next entry (its steps are counted afresh).
#[test]
fn iterator_from_step_budget_sweep() {
    let mut ended = (0, 0);
    for budget in sweep_values(&[150, 300, 600, 1_200, 2_400, 4_800, 9_600, 30_000]) {
        let mut tight = limits();
        tight.steps_per_entry = budget;
        let mut agent = support::host::agent_with(tight).unwrap();
        let realm = support::host::realm(&mut agent);
        match support::script::eval_text(&mut agent, &realm, SWEEP) {
            Outcome::Normal(text) => {
                assert_eq!(text, "20");
                ended.0 += 1;
            }
            Outcome::Terminated(Termination::StepBudget) => ended.1 += 1,
            other => panic!("steps {budget}: {other:?}"),
        }
        assert_eq!(agent.state(), swell::AgentState::Alive, "steps {budget}");
        assert_eq!(
            support::script::eval_text(&mut agent, &realm, "1 + 1;"),
            Outcome::Normal("2".to_string()),
            "after steps {budget}"
        );
    }
    assert!(ended.0 > 0 && ended.1 > 0, "the sweep saw {ended:?}");
}

/// NewTarget of another realm: the fallback prototype is `%Iterator.prototype%` of the realm of
/// NewTarget (`GetPrototypeFromConstructor`), and an iterator of another realm is no instance of
/// `%Iterator%` here, so `Iterator.from` wraps it.
#[test]
fn iterator_from_and_constructor_across_realms() {
    let mut agent = support::host::agent().unwrap();
    let here = support::host::realm(&mut agent);
    let there = support::host::realm(&mut agent);
    let mut roots = Vec::new();
    for source in [
        "(function F() {}); var F2 = function () {}; F2.prototype = 1; F2;",
        "Iterator;",
        "Object.create(Iterator.prototype, { next: { value: function () { return { done: true }; } } });",
    ] {
        match support::script::eval(&mut agent, &there, source) {
            swell::Outcome::Normal(root) => roots.push(root),
            _ => panic!("{source}"),
        }
    }
    let global_root = support::host::global(&mut agent, &here);
    agent
        .with_cx(&here, |cx| {
            let global = support::host::object(cx, &global_root);
            for (name, root) in ["OtherNT", "OtherIterator", "otherIt"].iter().zip(&roots) {
                let value = cx.get(root).unwrap();
                let name = support::host::key(cx, name);
                cx.set(global, name, value, true).unwrap().unwrap();
            }
        })
        .unwrap();
    let out = support::script::eval_text(
        &mut agent,
        &here,
        "var out = [];\n\
         var made = Reflect.construct(Iterator, [], OtherNT);\n\
         out.push(Object.getPrototypeOf(made) === OtherIterator.prototype, Object.getPrototypeOf(made) === Iterator.prototype);\n\
         var w = Iterator.from(otherIt);\n\
         out.push(w !== otherIt, otherIt instanceof OtherIterator, otherIt instanceof Iterator, w.next().done);\n\
         var ow = OtherIterator.from({ next: function () { return { done: true }; } });\n\
         out.push(Object.getPrototypeOf(Object.getPrototypeOf(ow)) === OtherIterator.prototype);\n\
         out.push(OtherIterator.from(w) !== w);\n\
         out.join();",
    );
    assert_eq!(
        out,
        Outcome::Normal("\"true,false,true,true,false,true,true,true\"".to_string())
    );
}

/// `new (Iterator.bind())()` has NewTarget `Iterator` itself (a bound function passes its target
/// when NewTarget is the bound function) and throws; a subclass reached through `bind` does not.
#[test]
fn iterator_constructor_through_bound_and_proxy() {
    both_modes(
        &format!(
            r#"{PRELUDE}
out.push(t(function () {{ new (Iterator.bind())(); }}));
class I extends Iterator {{}}
out.push(Object.getPrototypeOf(new (I.bind())()) === I.prototype);
var P = new Proxy(Iterator, {{}});
out.push(t(function () {{ new P(); }}), Object.getPrototypeOf(new P()) === Iterator.prototype);
out.push(t(function () {{ Reflect.apply(Iterator, undefined, []); }}));
out.join(";");"#
        ),
        "TE;true;ok;true;TE",
    );
}

/// The wrapper and `Iterator.from` re-enter the interpreter from Rust (`Call(next)`, `Call(return)`,
/// `Call(@@iterator)`): each re-enters on the promised stack. One test for each of the three, since
/// each runs in a child process of its own.
fn reenters_on_the_promised_stack(name: &str, body: fn()) {
    use support::host::stack_with_room;
    use support::stack::{BUILTINS_REENTRY, on_bounded_stack, stack_limits, test_path};
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(test_path!(name), stack, body).unwrap();
}

/// `%WrapForValidIteratorPrototype%.next` calls `next` on the promised stack.
#[test]
fn wrapper_next_re_enters_on_the_promised_stack() {
    fn body() {
        support::stack::reach_through(
            "Iterator.from({ next: f }).next()",
            support::stack::BUILTINS_REENTRY,
        );
    }
    reenters_on_the_promised_stack("wrapper_next_re_enters_on_the_promised_stack", body);
}

/// `%WrapForValidIteratorPrototype%.return` calls `return` on the promised stack.
#[test]
fn wrapper_return_re_enters_on_the_promised_stack() {
    fn body() {
        support::stack::reach_through(
            "Iterator.from({ next: function () { return {}; }, return: f }).return()",
            support::stack::BUILTINS_REENTRY,
        );
    }
    reenters_on_the_promised_stack("wrapper_return_re_enters_on_the_promised_stack", body);
}

/// `Iterator.from` calls `@@iterator` on the promised stack.
#[test]
fn iterator_from_calls_symbol_iterator_on_the_promised_stack() {
    fn body() {
        support::stack::reach_through(
            "Iterator.from({ [Symbol.iterator]: f })",
            support::stack::BUILTINS_REENTRY,
        );
    }
    reenters_on_the_promised_stack(
        "iterator_from_calls_symbol_iterator_on_the_promised_stack",
        body,
    );
}

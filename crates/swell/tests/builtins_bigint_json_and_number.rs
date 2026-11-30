//! `JSON.stringify` and `Number` of a BigInt, and the operators given a BigInt through a
//! wrapper or `valueOf`: SerializeJSONProperty (`#sec-serializejsonproperty`) step 2, the
//! `toJSON` of a BigInt read through GetV and called with the BigInt as `this`; step 4, a
//! BigInt object gives its [[BigIntData]]; step 10, a BigInt is a TypeError. `Number ( value )`
//! (`#sec-number-constructor-number-value`) step 1.b, the Number of a BigInt rounded to the
//! nearest, ties to even, a step per limb read charged before it. The joined cases: an operator
//! (`#sec-applystringornumericbinaryoperator`, `#sec-islooselyequal`) given a BigInt object or
//! an object whose `valueOf` answers a BigInt. Every expected value is a literal. Run also with
//! the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits};
use support::script::{Outcome, eval_text, run_both};
use swell::{Agent, Limits, Realm, Termination};
use swell_num::bigint::to_f64_cost;

fn normal(text: &str) -> Outcome {
    Outcome::Normal(text.to_string())
}

/// `source` as written and in strict mode both answer `expected`; with a collection at every
/// safe point, as written only (the CPU bound of the file: a run there costs as much as dozens
/// without, and the strict form takes no other path of a collection).
fn both(source: &str, expected: Outcome) {
    if COLLECT {
        assert_eq!(support::script::run(limits(), source), expected, "{source}");
        return;
    }
    let (sloppy, strict) = run_both(source);
    assert_eq!(sloppy, expected, "{source}");
    assert_eq!(strict, expected, "strict: {source}");
}

/// A new agent of `limits` and its realm.
fn agent_and_realm(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    (agent, realm)
}

/// The outcome of `source` in `realm` and the steps its entry spent, read before the outcome
/// is described, which is an entry of its own.
fn entry_steps(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> (Outcome, u64) {
    let script = support::script::parse(agent, realm, source);
    let outcome = agent.evaluate_script(&script).unwrap();
    let steps = agent.last_entry_steps().unwrap();
    (support::script::describe(agent, realm, outcome), steps)
}

/// Step 10: a BigInt that reaches the end of SerializeJSONProperty is a TypeError of this
/// realm, at the top, as a member and as the [[BigIntData]] of a wrapper in an array (step 4);
/// the throw ends the walk before a later member is read.
#[test]
fn json_stringify_of_a_bigint_throws_a_type_error() {
    let catch = |expression: &str| {
        format!(
            "(function () {{ try {{ return 'no throw ' + {expression}; }} catch (e) {{ \
               return e.constructor === TypeError && e instanceof TypeError \
                 && e.message === 'Do not know how to serialize a BigInt'; }} }})()"
        )
    };
    // With a collection at every safe point: every second expression, the first included (the
    // top, a member, a wrapper in an array and a wrapper with a gap).
    for expression in collect_subset(
        vec![
            "JSON.stringify(1n)",
            "JSON.stringify(-0n)",
            "JSON.stringify({ a: 1n })",
            "JSON.stringify([[[{ a: [0x1234567890abcdef1234567890abcdefn] }]]])",
            "JSON.stringify([Object(1n)])",
            "JSON.stringify({ toJSON: function () { return 1n; } })",
            "JSON.stringify(Object(1n), null, 2)",
            "JSON.stringify({ a: 1n }, ['a'])",
        ],
        2,
    ) {
        both(&catch(expression), normal("true"));
    }
    both(
        "var log = []; \
         try { JSON.stringify({ a: 1n, get b() { log.push('b'); return 1; } }); log.push('no throw'); } \
         catch (e) { log.push(e.name); } \
         log.join()",
        normal("\"TypeError\""),
    );
    both(
        "JSON.stringify({ a: 1, b: undefined, c: 'x' }) + JSON.stringify([Object(2), Object('y'), Object(true)])",
        normal("\"{\"a\":1,\"c\":\"x\"}[2,\"y\",true]\""),
    );
}

/// Step 2: the `toJSON` of a BigInt is read through GetV, whose lookup starts at
/// `BigInt.prototype` and passes the BigInt as the receiver of a getter, and is called with
/// the BigInt itself as `this` (Call(toJSON, value, « key »)), so a strict function reads
/// `typeof this` as `"bigint"` and a sloppy one as `"object"`; a BigInt object found as a
/// member is `this` as the object. The result is serialized. The order of the getter, the
/// call, the replacer and the unwrapping, read by a log: the unwrapping of a BigInt object
/// reads its [[BigIntData]] and calls neither `valueOf` nor `toString`.
#[test]
fn json_stringify_calls_to_json_of_a_bigint_with_the_bigint_as_receiver() {
    let strict_method = "BigInt.prototype.toJSON = function (key) { 'use strict'; \
                         return typeof this + ':' + key + ':' + BigInt.prototype.toString.call(this); };";
    for (expression, expected) in [
        ("JSON.stringify(5n)", "\"bigint::5\""),
        ("JSON.stringify({ a: 5n })", "{\"a\":\"bigint:a:5\"}"),
        ("JSON.stringify([7n])", "[\"bigint:0:7\"]"),
        ("JSON.stringify([Object(5n)])", "[\"object:0:5\"]"),
    ] {
        let source = format!("{strict_method} {expression}");
        let expected = format!("\"{expected}\"");
        both(&source, Outcome::Normal(expected));
    }
    let sloppy_method = "BigInt.prototype.toJSON = function () { return typeof this; }; \
                         JSON.stringify([5n])";
    let (sloppy, _) = run_both(sloppy_method);
    assert_eq!(sloppy, normal("\"[\"object\"]\""), "{sloppy_method}");
    both(
        "Object.defineProperty(BigInt.prototype, 'toJSON', { configurable: true, \
           get: function () { 'use strict'; var t = typeof this; \
             return function () { return t; }; } }); \
         JSON.stringify({ a: 1n })",
        normal("\"{\"a\":\"bigint\"}\""),
    );
    both(
        "BigInt.prototype.toJSON = 7; \
         try { JSON.stringify(1n); 'no throw'; } catch (e) { e.name; }",
        normal("\"TypeError\""),
    );
    let order = "(function () {\n\
           'use strict';\n\
           var log = [];\n\
           Object.defineProperty(BigInt.prototype, 'toJSON', { configurable: true, get: function () {\n\
             log.push('get ' + typeof this);\n\
             return function (key) {\n\
               log.push('toJSON ' + typeof this + ' ' + key);\n\
               var w = Object(this);\n\
               w.valueOf = function () { log.push('valueOf'); return 0; };\n\
               w.toString = function () { log.push('toString'); return ''; };\n\
               return w;\n\
             };\n\
           } });\n\
           try {\n\
             JSON.stringify({ a: 1n }, function (key, value) {\n\
               log.push('replacer ' + key + ' ' + typeof value);\n\
               return value;\n\
             });\n\
             log.push('no throw');\n\
           } catch (e) { log.push(e.name); }\n\
           return log.join();\n\
         })()";
    both(
        order,
        normal("\"replacer  object,get bigint,toJSON bigint a,replacer a object,TypeError\""),
    );
}

/// Step 3: the replacer is given the BigInt and its answer is serialized: a String, or the raw
/// JSON text `JSON.rawJSON` makes of the BigInt's decimal digits. A BigInt object the replacer
/// answers is unwrapped after it (step 4) and is a TypeError (step 10), and so is a BigInt
/// object it is given and gives back.
#[test]
fn json_stringify_gives_a_replacer_the_bigint() {
    for (expression, expected) in [
        (
            "JSON.stringify({ a: 1n, b: [2n] }, function (key, value) { \
               return typeof value === 'bigint' ? 'big ' + value : value; })",
            "{\"a\":\"big 1\",\"b\":[\"big 2\"]}",
        ),
        (
            "JSON.stringify({ a: 9007199254740993n }, function (key, value) { \
               return typeof value === 'bigint' ? JSON.rawJSON(value) : value; })",
            "{\"a\":9007199254740993}",
        ),
        (
            "JSON.stringify(-12345678901234567890n, function (key, value) { \
               return JSON.rawJSON(value); })",
            "-12345678901234567890",
        ),
        (
            "JSON.stringify([1n], function (key, value) { \
               return typeof value === 'bigint' ? undefined : value; })",
            "[null]",
        ),
    ] {
        let expected = format!("\"{expected}\"");
        both(expression, Outcome::Normal(expected));
    }
    for expression in [
        "JSON.stringify({ a: 1n }, function (key, value) { \
           return typeof value === 'bigint' ? Object(value) : value; })",
        "JSON.stringify([Object(3n)], function (key, value) { return value; })",
    ] {
        both(
            &format!("try {{ {expression}; 'no throw'; }} catch (e) {{ e.name; }}"),
            normal("\"TypeError\""),
        );
    }
}

/// Step 1.b of `Number ( value )`: 𝔽(ℝ(primitive)), rounded to the nearest Number, ties to
/// even; ±∞ from ±(2^1024 − 2^970) on; 0n is +0; a BigInt object and an object whose `valueOf`
/// answers a BigInt are read by ToNumeric; `new Number` keeps the Number. The steps: one per
/// limb `to_f64` reads (`to_f64_cost`), charged before it reads them, and a step budget one
/// short of the entry ends it in `Terminated(StepBudget)`.
#[test]
fn number_of_a_bigint_rounds_to_nearest_even() {
    // With a collection at every safe point: every second source, the first included (the five
    // the story names, a negative tie, one past 2^63 and `new Number`).
    for source in collect_subset(
        vec![
            "Number(2n ** 53n + 1n) === 9007199254740992",
            "Number(2n ** 53n + 5n) === 9007199254740996",
            "Number(2n ** 53n + 3n) === 9007199254740996",
            "Number(2n ** 54n + 6n) === 18014398509481992",
            "Number(-(2n ** 53n + 3n)) === -9007199254740996",
            "Number(2n ** 64n + 2n ** 11n + 1n) === 18446744073709555712",
            "Number(-(2n ** 1024n)) === -Infinity",
            "Number(2n ** 1024n - 2n ** 970n) === Infinity",
            "Number(Object(5n)) === 5",
            "Number(2n ** 1024n - 2n ** 970n - 1n) === 1.7976931348623157e308",
            "Object.is(Number(0n), 0)",
            "Number({ valueOf: function () { return -7n; } }) === -7",
            "Number(12345678901234567890n) === 12345678901234567000",
            "Object.is(Number(-0n), 0)",
            "new Number(2n ** 53n + 3n).valueOf() === 9007199254740996",
            "typeof Number(1n) === 'number'",
        ],
        2,
    ) {
        both(source, normal("true"));
    }
    let literal = format!("0x{}n", "f".repeat(1024));
    let (mut agent, realm) = agent_and_realm(limits());
    let (setup, setup_steps) =
        entry_steps(&mut agent, &realm, &format!("var a = {literal}, b = 1n; 1"));
    assert_eq!(setup, normal("1"));
    let (long, long_steps) = entry_steps(&mut agent, &realm, "Number(a)");
    assert_eq!(long, normal("Infinity"));
    let (short, short_steps) = entry_steps(&mut agent, &realm, "Number(b)");
    assert_eq!(short, normal("1"));
    let expected = to_f64_cost(64).limb_ops - to_f64_cost(1).limb_ops;
    println!(
        "Number of 64 limbs: {long_steps} steps, of 1 limb {short_steps}, {expected} apart; the setup {setup_steps}"
    );
    assert_eq!(long_steps - short_steps, expected);
    // A budget one step short of an entry of three conversions, whose setup (the copy of the
    // literal's 64 limbs) fits it, ends the entry; the whole budget answers.
    let entry = "Number(a) + Number(a) + Number(a)";
    let (three, three_steps) = entry_steps(&mut agent, &realm, entry);
    assert_eq!(three, normal("Infinity"));
    let setup = format!("var a = {literal}; 1");
    for (budget, expected) in [
        (
            three_steps - 1,
            Outcome::Terminated(Termination::StepBudget),
        ),
        (three_steps, normal("Infinity")),
    ] {
        let (mut agent, realm) = agent_and_realm(Limits {
            steps_per_entry: budget,
            ..limits()
        });
        assert_eq!(eval_text(&mut agent, &realm, &setup), normal("1"));
        assert_eq!(
            eval_text(&mut agent, &realm, entry),
            expected,
            "{entry} at {budget} of {three_steps} steps"
        );
    }
}

/// The joined cases: a binary operator, `~` and loose equality given a BigInt through a BigInt
/// object or an object whose `valueOf` answers a BigInt (ToPrimitive, then the BigInt
/// operation), and the TypeErrors of a BigInt beside a Number and of `>>>`.
#[test]
fn operators_read_a_bigint_through_a_wrapper_or_value_of() {
    // With a collection at every safe point: every second source of each list, the first
    // included (the seven sources the story names, `>>` and `/`).
    for source in collect_subset(
        vec![
            "Object(2n) + 1n === 3n",
            "1n == Object(1n)",
            "({ valueOf() { return 2n; } }) * 3n === 6n",
            "Object(5n) - Object(2n) === 3n",
            "~Object(1n) === -2n",
            "Object(7n) % ({ valueOf() { return 4n; } }) === 3n",
            "Object(1n) == 1n",
            "Object(2n) ** Object(10n) === 1024n",
            "Object(1n) != 2n",
            "Object(1n) << 3n === 8n",
            "Object(-9n) >> 1n === -5n",
            "(Object(6n) & 3n) === 2n && (Object(6n) | 1n) === 7n && (Object(6n) ^ 2n) === 4n",
            "Object(7n) / ({ [Symbol.toPrimitive]() { return 2n; } }) === 3n",
            "Object(1n) + '' === '1'",
        ],
        2,
    ) {
        both(source, normal("true"));
    }
    for source in collect_subset(
        vec![
            "Object(1n) + 1",
            "1 * ({ valueOf() { return 1n; } })",
            "Object(1n) >>> 0n",
            "~({ valueOf() { return 1n; } }) >>> 0n",
        ],
        2,
    ) {
        both(
            &format!("try {{ {source}; 'no throw'; }} catch (e) {{ e.name; }}"),
            normal("\"TypeError\""),
        );
    }
}

/// A BigInt object of another realm of the agent: `JSON.stringify` of this realm reads its
/// `toJSON` from the other realm's `BigInt.prototype`, unwraps its [[BigIntData]] and throws a
/// TypeError of this realm, not of the other. A BigInt primitive has no realm: GetV makes its
/// wrapper in the realm of the `JSON.stringify` that runs.
#[test]
fn a_cross_realm_bigint_object_is_unwrapped() {
    let mut agent = agent_with(limits()).unwrap();
    let a = support::host::realm(&mut agent);
    let b = support::host::realm(&mut agent);
    let global_b = support::host::global(&mut agent, &b);
    let check = match support::script::eval(
        &mut agent,
        &a,
        "(function (gB) {\n\
           'use strict';\n\
           var out = [];\n\
           try { JSON.stringify(gB.Object(1n)); out.push('no throw'); }\n\
           catch (e) { out.push(e instanceof TypeError && !(e instanceof gB.TypeError)); }\n\
           var log = [];\n\
           gB.BigInt.prototype.toJSON = function (key) {\n\
             log.push(typeof this + ' ' + (Object.getPrototypeOf(this) === gB.BigInt.prototype) + ' ' + key);\n\
             return this;\n\
           };\n\
           BigInt.prototype.toJSON = function () { log.push('A'); return 'A'; };\n\
           try { JSON.stringify([gB.Object(2n)]); out.push('no throw'); }\n\
           catch (e) { out.push(e instanceof TypeError && !(e instanceof gB.TypeError)); }\n\
           out.push(log.join() === 'object true 0');\n\
           out.push(JSON.stringify(gB.eval('3n')) === '\"A\"');\n\
           try { gB.JSON.stringify(4n); out.push('no throw'); }\n\
           catch (e) { out.push(e instanceof gB.TypeError && !(e instanceof TypeError)); }\n\
           out.push(log.join() === 'object true 0,A,bigint false ');\n\
           return out.join();\n\
         })",
    ) {
        swell::Outcome::Normal(root) => root,
        other => panic!("the check did not answer: {other:?}"),
    };
    let undefined = agent
        .with_cx(&a, |cx| cx.root(swell::Value::Undefined).unwrap())
        .unwrap();
    let outcome = agent.call(&a, &check, &undefined, &[&global_b]).unwrap();
    let outcome = support::script::describe(&mut agent, &a, outcome);
    let expected = ["true"; 6].join(",");
    assert_eq!(outcome, normal(&format!("\"{expected}\"")));
}

// The cases below compare a script with the answer of the specification, written here as a
// literal or computed by a reference of the test's own.

/// Whether the binary collects at every safe point, where a case runs fewer of its inputs to
/// stay within its CPU bound.
const COLLECT: bool = cfg!(feature = "collect-every-safe-point");

/// `rows` in the default mode; with a collection at every safe point, every `every`-th of them,
/// the first included: a case that holds an answer gains nothing there beyond a few inputs per
/// path.
fn collect_subset<T>(rows: Vec<T>, every: usize) -> Vec<T> {
    if COLLECT {
        rows.into_iter().step_by(every).collect()
    } else {
        rows
    }
}

/// A String outcome: the value as `show` writes it.
fn string(text: &str) -> Outcome {
    Outcome::Normal(format!("\"{text}\""))
}

/// The message of the TypeError of step 10 of SerializeJSONProperty.
const BIGINT_MESSAGE: &str = "Do not know how to serialize a BigInt";

/// Each source with its expected outcome. With `fresh` each source runs in a new agent and
/// realm; without, they share one, and a new pair is made after an engine fault or a panic.
/// Every source's outcome is printed, every mismatch is collected, and the test fails on the
/// list of them, so one run names them all.
fn table(fresh: bool, rows: &[(&str, Outcome)]) {
    let mut wrong = Vec::new();
    let mut pair: Option<(Agent<TestHost>, Realm)> = None;
    for (source, expected) in rows {
        if fresh {
            pair = None;
        }
        let (agent, realm) = pair.get_or_insert_with(|| agent_and_realm(limits()));
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            eval_text(agent, realm, source)
        }));
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(_) => {
                pair = None;
                wrong.push(format!("{source}\n   got a panic\n  want {expected:?}"));
                continue;
            }
        };
        println!("{source:<90} {outcome:?}");
        if outcome == Outcome::Terminated(Termination::EngineFault) {
            pair = None;
        }
        if outcome != *expected {
            wrong.push(format!("{source}\n   got {outcome:?}\n  want {expected:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} sources answered otherwise:\n{}",
        wrong.len(),
        rows.len(),
        wrong.join("\n")
    );
}

/// The TypeError of step 10 is thrown at step 4 for a BigInt object (`json_serialize_property`).
/// Nothing between the two steps of the specification can be seen, so a BigInt object and a
/// BigInt at the same place answer alike: the kind and realm of the error, its message, and
/// the calls logged before it (no getter of a later key, no later `toJSON`).
#[test]
fn step_four_and_step_ten_answer_alike_at_every_place() {
    let error = format!("true|true|{BIGINT_MESSAGE}");
    let places = [
        ("JSON.stringify(V)", String::new()),
        (
            "JSON.stringify({ a: V, get b() { log.push('b'); return 1; } })",
            String::new(),
        ),
        (
            "JSON.stringify([V, { toJSON: function () { log.push('t'); return 1; } }])",
            String::new(),
        ),
        (
            "JSON.stringify({ toJSON: function (k) { log.push('toJSON ' + k); return V; } })",
            "toJSON |".to_string(),
        ),
        (
            "JSON.stringify({ a: 1, b: 2 }, function (k, v) { log.push('r ' + k); return k === 'a' ? V : v; })",
            "r |r a|".to_string(),
        ),
        (
            "JSON.stringify([[{ a: { toJSON: function (k) { log.push('inner ' + k); return V; } } }]], null, 2)",
            "inner a|".to_string(),
        ),
        (
            "JSON.stringify({ a: [V], b: 1 }, ['a', 'b'])",
            String::new(),
        ),
        (
            "JSON.stringify({ a: { b: V } }, function (k, v) { log.push('r ' + k); return v; })",
            "r |r a|r b|".to_string(),
        ),
        (
            "JSON.stringify(new Proxy({ a: V, get z() { log.push('z'); } }, {}))",
            String::new(),
        ),
    ];
    // With a collection at every safe point: every third place, the first included.
    for (place, before) in collect_subset(places.to_vec(), 3) {
        let probe = |value: &str| {
            format!(
                "(function () {{ var log = []; \
                   try {{ var r = {}; log.push('no throw ' + r); }} \
                   catch (e) {{ log.push(Object.getPrototypeOf(e) === TypeError.prototype, \
                     e.constructor === TypeError, e.message); }} \
                   return log.join('|'); }})()",
                place.replace('V', value)
            )
        };
        let expected = string(&format!("{before}{error}"));
        // With a collection at every safe point, each run costs as much as several dozen
        // without: the two forms in sloppy code there, all three in both codes here.
        if COLLECT {
            for value in ["1n", "Object(1n)"] {
                let outcome = support::script::run(limits(), &probe(value));
                assert_eq!(outcome, expected, "{place} with {value}");
            }
        } else {
            for value in ["1n", "Object(1n)", "Object(-(2n ** 200n))"] {
                both(&probe(value), expected.clone());
            }
        }
    }
}

/// Steps 4 and 10 across realms: a holder, a value, a replacer and a `toJSON` of another realm. The
/// TypeError of either step is of the realm of the `JSON.stringify` that runs, never of the
/// realm that made the wrapper or the holder; the sloppy `toJSON` of the other realm boxes the
/// BigInt in its own realm.
#[test]
fn another_realm_reaches_step_four_and_step_ten_alike() {
    let mut agent = agent_with(limits()).unwrap();
    let a = support::host::realm(&mut agent);
    let b = support::host::realm(&mut agent);
    let global_b = support::host::global(&mut agent, &b);
    let check = match support::script::eval(
        &mut agent,
        &a,
        "(function (gB) {\n\
           'use strict';\n\
           var out = [];\n\
           function kind(f) {\n\
             try { f(); return 'no throw'; }\n\
             catch (e) { return (Object.getPrototypeOf(e) === TypeError.prototype) + ' ' + (e instanceof gB.TypeError) + ' ' + e.message; }\n\
           }\n\
           out.push(kind(function () { return JSON.stringify(gB.eval('({ a: 1n })')); }));\n\
           out.push(kind(function () { return JSON.stringify(gB.eval('({ a: Object(1n) })')); }));\n\
           out.push(kind(function () { return JSON.stringify(gB.eval('[Object(2n ** 70n)]')); }));\n\
           out.push(kind(function () { return JSON.stringify({ a: 1 }, gB.eval('(function (k, v) { return k ? Object(1n) : v; })')); }));\n\
           out.push(kind(function () { return JSON.stringify({ a: 1 }, gB.eval('(function (k, v) { return k ? 1n : v; })')); }));\n\
           out.push(kind(function () { return gB.JSON.stringify([Object(1n)]); }));\n\
           out.push(kind(function () { return gB.JSON.stringify([1n]); }));\n\
           BigInt.prototype.toJSON = gB.eval('(function () { return [typeof this, Object.getPrototypeOf(this) === BigInt.prototype].join(); })');\n\
           out.push(JSON.stringify(7n));\n\
           delete BigInt.prototype.toJSON;\n\
           return out.join('\\n');\n\
         })",
    ) {
        swell::Outcome::Normal(root) => root,
        other => panic!("the check did not answer: {other:?}"),
    };
    let undefined = agent
        .with_cx(&a, |cx| cx.root(swell::Value::Undefined).unwrap())
        .unwrap();
    let outcome = agent.call(&a, &check, &undefined, &[&global_b]).unwrap();
    let outcome = support::script::describe(&mut agent, &a, outcome);
    let here = format!("true false {BIGINT_MESSAGE}");
    let there = format!("false true {BIGINT_MESSAGE}");
    let expected = [
        here.as_str(),
        here.as_str(),
        here.as_str(),
        here.as_str(),
        here.as_str(),
        there.as_str(),
        there.as_str(),
        "\"object,true\"",
    ]
    .join("\n");
    assert_eq!(outcome, string(&expected));
}

/// Step 2 for a BigInt in every form: a method and a getter on
/// `Object.prototype` only, strict and sloppy (`typeof this` by the function's own binding of
/// `this`), a getter that keeps its receiver, a `toJSON` that is not callable, that throws,
/// that answers a BigInt, a BigInt object or `undefined` at each place, the key at each place,
/// and a `toJSON` of the BigInt object's own.
#[test]
fn to_json_of_a_bigint_in_every_form() {
    let message = string(BIGINT_MESSAGE);
    let rows: Vec<(&str, Outcome)> = vec![
        (
            "Object.prototype.toJSON = function () { 'use strict'; return typeof this; }; JSON.stringify(1n)",
            string("\"bigint\""),
        ),
        (
            "Object.prototype.toJSON = function () { return typeof this; }; JSON.stringify(1n)",
            string("\"object\""),
        ),
        (
            "var seen; Object.defineProperty(Object.prototype, 'toJSON', { configurable: true, \
               get: function () { 'use strict'; seen = this; return undefined; } }); \
             var r = 'unset'; try { r = JSON.stringify(5n); } catch (e) { r = e.name; } typeof seen + (seen === 5n) + r",
            string("biginttrueTypeError"),
        ),
        (
            "var seen; Object.defineProperty(BigInt.prototype, 'toJSON', { configurable: true, \
               get: function () { seen = this; return undefined; } }); \
             try { JSON.stringify([5n]); } catch (e) {} typeof seen + (seen instanceof BigInt)",
            string("objecttrue"),
        ),
        (
            "BigInt.prototype.toJSON = {}; try { JSON.stringify(1n); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "BigInt.prototype.toJSON = Symbol(); try { JSON.stringify([1n]); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "BigInt.prototype.toJSON = function () { throw 'boom'; }; try { JSON.stringify({ a: 1n }); } catch (e) { e }",
            string("boom"),
        ),
        (
            "BigInt.prototype.toJSON = function () { return this + 1n; }; try { JSON.stringify(1n); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "BigInt.prototype.toJSON = function () { return this; }; try { JSON.stringify([1n]); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "BigInt.prototype.toJSON = function () { 'use strict'; return Object(this); }; try { JSON.stringify({ a: 1n }); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "BigInt.prototype.toJSON = function () {}; String(JSON.stringify(1n)) + JSON.stringify({ a: 1n, b: 2 }) + JSON.stringify([1n, 2])",
            string("undefined{\"b\":2}[null,2]"),
        ),
        (
            "var keys = []; BigInt.prototype.toJSON = function (k) { keys.push(typeof k + ':' + k); return 0; }; \
             JSON.stringify([1n, { a: 1n, 7: Object(1n) }]); JSON.stringify(1n); keys.join()",
            string("string:0,string:7,string:a,string:"),
        ),
        (
            "var o = Object(1n); o.toJSON = function (k) { return 'own ' + k; }; JSON.stringify([o])",
            string("[\"own 0\"]"),
        ),
        (
            "BigInt.prototype.toJSON = function () { return Object(3); }; JSON.stringify({ a: 2n ** 64n })",
            string("{\"a\":3}"),
        ),
        (
            "BigInt.prototype.toJSON = function () { 'use strict'; return JSON.rawJSON(this.toString()); }; \
             JSON.stringify({ a: 12345678901234567890n, b: [-1n] })",
            string("{\"a\":12345678901234567890,\"b\":[-1]}"),
        ),
        (
            "var log = []; var w = Object(1n); w.valueOf = function () { log.push('v'); return 0; }; \
             w.toString = function () { log.push('s'); return ''; }; w[Symbol.toPrimitive] = function () { log.push('p'); return 0; }; \
             try { JSON.stringify([w]); } catch (e) { log.push(e.message); } log.join()",
            message.clone(),
        ),
        ("JSON.stringify(new Proxy(Object(1n), {}))", string("{}")),
        (
            "JSON.stringify(Object.create(BigInt.prototype))",
            string("{}"),
        ),
        (
            "var w = Object(1n); w.x = 2; try { JSON.stringify(w); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "var w = Object(1n); Object.setPrototypeOf(w, null); try { JSON.stringify([w]); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "Object.setPrototypeOf(BigInt.prototype, null); try { JSON.stringify(1n); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "Object.setPrototypeOf(BigInt.prototype, new Proxy({}, { get: function (t, k, r) { \
               return k === 'toJSON' ? function () { 'use strict'; return typeof r + typeof this; } : undefined; } })); \
             JSON.stringify(1n)",
            string("\"bigintbigint\""),
        ),
    ];
    // With a collection at every safe point: every third row, the first included.
    table(true, &collect_subset(rows, 3));
}

/// The replacer and the rest of `JSON` with a BigInt.
#[test]
fn replacer_and_the_rest_of_json() {
    let message = string(BIGINT_MESSAGE);
    let rows: Vec<(&str, Outcome)> = vec![
        (
            "BigInt.prototype.toJSON = function () { return 'T' + this; }; \
             JSON.stringify(1n, function (k, v) { return typeof v + v; })",
            string("\"stringT1\""),
        ),
        (
            "JSON.stringify({ a: 1n }, function (k, v) { return typeof v === 'bigint' ? Number(v) : v; })",
            string("{\"a\":1}"),
        ),
        (
            "String(JSON.stringify(1n, function () { return undefined; }))",
            string("undefined"),
        ),
        (
            "JSON.stringify({ a: 9007199254740993n }, function (k, v) { return typeof v === 'bigint' ? JSON.rawJSON(String(v)) : v; })",
            string("{\"a\":9007199254740993}"),
        ),
        (
            "try { JSON.stringify({ a: 1n }, function (k, v) { return typeof v === 'bigint' ? v * 2n : v; }); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "JSON.stringify({ a: 1, 1: 2, b: 3 }, [1n, Object(1n), 'a', 1])",
            string("{\"a\":1,\"1\":2}"),
        ),
        (
            "var log = []; var w = Object(2n); w.toString = function () { log.push('ts'); return 'b'; }; \
             JSON.stringify({ b: 1 }, [w]) + log.join()",
            string("{}"),
        ),
        (
            "JSON.stringify([1], null, 1n) + JSON.stringify([1], null, Object(3n))",
            string("[1][1]"),
        ),
        (
            "var w = Object(3n); w.valueOf = function () { throw 1; }; w.toString = function () { throw 2; }; JSON.stringify({ a: [1] }, null, w)",
            string("{\"a\":[1]}"),
        ),
        (
            "JSON.stringify(JSON.rawJSON(1n)) + JSON.stringify(JSON.rawJSON(Object(-5n))) + JSON.isRawJSON(JSON.rawJSON(2n ** 64n))",
            string("1-5true"),
        ),
        (
            "typeof JSON.parse('1', function (k, v) { return 1n; })",
            string("bigint"),
        ),
        (
            "JSON.parse('[1,2]', function (k, v) { return typeof v === 'number' ? BigInt(v) * 10n : v; })[1] === 20n",
            normal("true"),
        ),
        ("JSON.parse(12n) + JSON.parse(Object(-3n))", normal("9")),
        (
            "var out = 'unset'; try { out = JSON.stringify({ a: 1, b: 'x', c: [true], get d() { return 1n; } }); } \
             catch (e) { out = e.message + '|' + out; } out",
            string(&format!("{BIGINT_MESSAGE}|unset")),
        ),
        (
            "var a = [1n]; a.push(a); try { JSON.stringify(a); } catch (e) { e.message }",
            message.clone(),
        ),
        (
            "var a = []; a.push(a, 1n); try { JSON.stringify(a); } catch (e) { e.name + (e.message === 'Do not know how to serialize a BigInt') }",
            string("TypeErrorfalse"),
        ),
        (
            "JSON.stringify({ a: 1n }, function (k, v) { return k === 'a' ? typeof this.a : v; })",
            string("{\"a\":\"bigint\"}"),
        ),
        (
            "JSON.stringify(Object(1n), function (k, v) { return k === '' ? typeof v : v; })",
            string("\"object\""),
        ),
        (
            "JSON.stringify({ a: Object(1n) }, function (k, v) { return k === 'a' ? Object(2) : v; })",
            string("{\"a\":2}"),
        ),
    ];
    // With a collection at every safe point: every third row, the first included.
    table(true, &collect_subset(rows, 3));
}

/// A chain of `toJSON` that calls `JSON.stringify` again at every level and
/// answers a BigInt object or a BigInt at its end. Each depth around `reentry_depth` answers
/// the same for both.
#[test]
fn a_to_json_chain_at_the_reentry_depth() {
    let depth = 8;
    // With a collection at every safe point: two below the bound (the TypeError) and the
    // bound itself.
    let depths: Vec<_> = if COLLECT {
        vec![depth - 2, depth]
    } else {
        (0..depth + 3).collect()
    };
    for n in depths {
        let source = |leaf: &str| {
            format!(
                "function f(n) {{ return {{ toJSON: function () {{ return n ? JSON.stringify(f(n - 1)) : {leaf}; }} }}; }} \
                 try {{ 'no throw ' + JSON.stringify(f({n})); }} catch (e) {{ e.name + ': ' + e.message; }}"
            )
        };
        let run_one = |leaf: &str| {
            support::script::run(
                Limits {
                    reentry_depth: depth,
                    ..limits()
                },
                &source(leaf),
            )
        };
        let wrapped = run_one("Object(1n)");
        let primitive = run_one("1n");
        println!("depth {n}: {wrapped:?} {primitive:?}");
        assert_eq!(wrapped, primitive, "depth {n}");
        if n < depth - 1 {
            assert_eq!(
                wrapped,
                string(&format!("TypeError: {BIGINT_MESSAGE}")),
                "depth {n}"
            );
        }
    }
}

/// One BigInt for the reference of `Number`: its sign and its limbs, least significant first.
struct RefBig {
    negative: bool,
    limbs: Vec<u64>,
}

impl RefBig {
    fn new(negative: bool, mut limbs: Vec<u64>) -> RefBig {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        RefBig { negative, limbs }
    }

    /// 2^bits plus the powers of two of `low` (each below `bits`).
    fn powers(negative: bool, bits: &[u64]) -> RefBig {
        let top = bits.iter().copied().max().unwrap_or(0);
        let mut limbs = vec![0u64; (top / 64 + 1) as usize];
        for &bit in bits {
            limbs[(bit / 64) as usize] ^= 1u64 << (bit % 64);
        }
        RefBig::new(negative, limbs)
    }

    /// 2^bits − 1 − (the powers of `holes`).
    fn ones(negative: bool, bits: u64, holes: &[u64]) -> RefBig {
        let mut limbs = vec![0u64; (bits / 64 + 1) as usize];
        for bit in 0..bits {
            limbs[(bit / 64) as usize] |= 1u64 << (bit % 64);
        }
        for &hole in holes {
            limbs[(hole / 64) as usize] &= !(1u64 << (hole % 64));
        }
        RefBig::new(negative, limbs)
    }

    fn bit(&self, i: u64) -> bool {
        self.limbs
            .get((i / 64) as usize)
            .is_some_and(|limb| limb >> (i % 64) & 1 == 1)
    }

    fn bits(&self) -> u64 {
        match self.limbs.last() {
            None => 0,
            Some(top) => 64 * (self.limbs.len() as u64 - 1) + u64::from(64 - top.leading_zeros()),
        }
    }

    /// The literal of the value in hexadecimal.
    fn literal(&self) -> String {
        if self.limbs.is_empty() {
            return "0n".to_string();
        }
        let mut text = String::from(if self.negative { "-0x" } else { "0x" });
        for (i, limb) in self.limbs.iter().rev().enumerate() {
            if i == 0 {
                text.push_str(&format!("{limb:x}"));
            } else {
                text.push_str(&format!("{limb:016x}"));
            }
        }
        text.push('n');
        text
    }

    /// The Number nearest to the value, ties to even, from its bits one by one: the 53 bits
    /// from the top, the round bit below them and the sticky bits below that.
    fn reference(&self) -> f64 {
        let bits = self.bits();
        if bits == 0 {
            return 0.0;
        }
        let keep = bits.min(53);
        let mut significand: u64 = 0;
        for i in 0..keep {
            significand = significand << 1 | u64::from(self.bit(bits - 1 - i));
        }
        let mut exponent = bits - keep;
        if bits > 53 {
            let round = self.bit(bits - 54);
            let sticky = (0..bits - 54).any(|i| self.bit(i));
            if round && (sticky || significand & 1 == 1) {
                significand += 1;
                if significand == 1 << 53 {
                    significand >>= 1;
                    exponent += 1;
                }
            }
        }
        // The top bit of the rounded value is bit exponent + keep − 1.
        let magnitude = if exponent + keep - 1 > 1023 {
            f64::INFINITY
        } else {
            significand as f64 * f64::from_bits((exponent + 1023) << 52)
        };
        if self.negative { -magnitude } else { magnitude }
    }
}

/// The literal of a Number as the script reads it back exactly.
fn number_literal(number: f64) -> String {
    if number == f64::INFINITY {
        "Infinity".to_string()
    } else if number == f64::NEG_INFINITY {
        "-Infinity".to_string()
    } else {
        format!("{number:e}")
    }
}

/// `Number` of a BigInt against a rounding of the test's own, for the edge values of the
/// clause, both signs, and a fixed pseudo-random set of 1 to 17 limbs in which half of the
/// values are made ties, some decided by a bit of the lowest limb. Every mismatch is listed.
#[test]
fn number_of_a_bigint_against_a_reference_rounding() {
    let mut values: Vec<RefBig> = Vec::new();
    for negative in [false, true] {
        for bits in [
            &[0][..],
            &[53],
            &[53, 0],
            &[53, 1],
            &[53, 1, 0],
            &[54, 1],
            &[54, 2, 1],
            &[63, 10],
            &[63, 10, 0],
            &[64, 11],
            &[64, 11, 0],
            &[64, 12, 11],
            &[1023],
            &[1024],
            &[1100],
            &[200, 147],
            &[200, 147, 0],
            &[200, 148, 147],
            &[1000, 947],
            &[1000, 947, 0],
            &[1000, 948, 947],
            &[256],
            &[256, 0],
            &[1023, 970],
            &[1023, 970, 969],
            &[1023, 971, 970],
        ] {
            values.push(RefBig::powers(negative, bits));
        }
        // 2^bits − 1 with the bits of `holes` cleared: 2^128 − 2^74 is 54 ones, a tie whose 53
        // bits are odd; 2^1024 − 2^970 is the first value that rounds to Infinity, and
        // 2^1024 − 2^970 − 1 (bit 970 clear) the largest that does not.
        let below = |bits: u64| (0..bits).collect::<Vec<u64>>();
        for (bits, holes) in [
            (53, vec![]),
            (64, vec![]),
            (128, vec![]),
            (256, vec![]),
            (1024, vec![]),
            (54, vec![]),
            (54, vec![0]),
            (128, below(74)),
            (128, below(73)),
            (128, vec![74]),
            (1024, below(970)),
            (1024, vec![970]),
            (1024, below(969)),
            (1024, below(971)),
        ] {
            values.push(RefBig::ones(negative, bits, &holes));
        }
    }
    // A fixed linear congruential sequence: limbs of 1 to 17, half of them made ties at the
    // round bit, a quarter of those decided by bit 0 alone.
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };
    // With a collection at every safe point: eight values of positive sign of the list above,
    // one per way of rounding (2^53 + 1, a tie down to even; 2^54 + 6, a tie up to even;
    // 2^63 + 2^10 + 1, above the half in one limb; 2^1000 + 2^947 + 1, the same in sixteen;
    // 2^128 − 2^74, a tie that carries into the next power of two; 2^128 − 1 − 2^74, below the
    // half; 2^1024 − 2^970, the first value that is Infinity; and 2^1024 − 2^970 − 1, the
    // largest that is not), and 2 of the sequence (the first negative and a tie).
    if COLLECT {
        values.retain(|value| !value.negative);
        values = values
            .into_iter()
            .enumerate()
            .filter(|(i, _)| [2, 6, 8, 19, 33, 35, 36, 37].contains(i))
            .map(|(_, value)| value)
            .collect();
    }
    for i in 0..if COLLECT { 2u64 } else { 160 } {
        let length = (next() % 17 + 1) as usize;
        let mut limbs: Vec<u64> = (0..length).map(|_| next()).collect();
        if let Some(top) = limbs.last_mut() {
            *top |= 1 << (next() % 64);
        }
        let mut value = RefBig::new(i % 3 == 0, limbs);
        let bits = value.bits();
        if i % 2 == 0 && bits > 54 {
            let round = bits - 54;
            for bit in 0..=round {
                let word = (bit / 64) as usize;
                value.limbs[word] &= !(1u64 << (bit % 64));
            }
            value.limbs[(round / 64) as usize] |= 1 << (round % 64);
            if i % 4 == 0 {
                value.limbs[0] |= 1;
            }
        }
        values.push(value);
    }
    let mut table = String::from("var t = [");
    for value in &values {
        table.push_str(&format!(
            "[{}, {}],",
            value.literal(),
            number_literal(value.reference())
        ));
    }
    table.push_str(
        "]; var bad = []; \
         for (var i = 0; i < t.length; i++) { var n = Number(t[i][0]); \
           if (!Object.is(n, t[i][1])) bad.push(i + ': ' + n + ' want ' + t[i][1]); } \
         bad.join('; ')",
    );
    let outcome = support::script::run(limits(), &table);
    if outcome != string("") {
        for (i, value) in values.iter().enumerate() {
            println!("{i}: {} -> {:e}", value.literal(), value.reference());
        }
    }
    assert_eq!(outcome, string(""), "{} values", values.len());
    // The reference itself, against literals the specification fixes.
    for (bits, expected) in [
        (&[53, 0][..], 9_007_199_254_740_992.0),
        (&[53, 1, 0], 9_007_199_254_740_996.0),
        (&[54, 2, 1], 18_014_398_509_481_992.0),
    ] {
        assert_eq!(RefBig::powers(false, bits).reference(), expected);
    }
    assert_eq!(
        RefBig::ones(false, 1024, &(0..970).collect::<Vec<u64>>()).reference(),
        f64::INFINITY
    );
    assert_eq!(RefBig::ones(false, 1024, &[970]).reference(), f64::MAX);
}

/// `Number` of a BigInt through ToNumeric, `new`, `Reflect.construct` and a
/// subclass, and the conversions that still throw a TypeError for a BigInt (or read it through
/// ToString) as before.
#[test]
fn number_through_conversions_and_what_still_throws() {
    let t = || normal("true");
    let type_error = || string("TypeError");
    let rows: Vec<(&str, Outcome)> = vec![
        (
            "(function () { var n = new Number(1n); return typeof n === 'object' && n.valueOf() === 1 && n instanceof Number; })()",
            t(),
        ),
        ("Number(Object(1n)) === 1", t()),
        (
            "(function () { var log = []; var r = Number({ [Symbol.toPrimitive]: function (h) { log.push(h); return 3n; } }); return r + log.join(); })()",
            string("3number"),
        ),
        (
            "Number({ valueOf: function () { return {}; }, toString: function () { return 4n; } }) === 4",
            t(),
        ),
        ("Number.call(null, 1n) === 1", t()),
        (
            "(function () { var r = Reflect.construct(Number, [2n ** 64n], Object); \
               return Object.getPrototypeOf(r) === Object.prototype && Number.prototype.valueOf.call(r) === 18446744073709552000; })()",
            t(),
        ),
        (
            "(function () { class N extends Number {} var n = new N(2n ** 53n + 1n); return n instanceof N && n.valueOf() === 9007199254740992; })()",
            t(),
        ),
        (
            "Number(-(2n ** 1024n - 2n ** 970n - 1n)) === -1.7976931348623157e308",
            t(),
        ),
        (
            "Number(BigInt.asIntN(64, 2n ** 63n)) === -9223372036854775808",
            t(),
        ),
        (
            "try { +1n; 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { +Object(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { Math.abs(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { Math.abs(Object(1n)); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { 1n | 0; 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { isNaN(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { new Date(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { Number.prototype.toFixed.call(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        ("Number.isInteger(1n)", normal("false")),
        ("parseInt(1n) + parseFloat(1n)", normal("2")),
        ("parseInt(Object(255n), 16)", normal("597")),
        (
            "parseFloat(123456789012345678901234567890n) === 1.2345678901234568e+29",
            t(),
        ),
        ("Number(1n) + Number(2n)", normal("3")),
    ];
    // With a collection at every safe point: every second row, the first included.
    table(false, &collect_subset(rows, 2));
}

/// Every binary operator of slice 12 with each operand in each of five forms (the
/// BigInt, its wrapper, an object whose `valueOf` answers it, one whose `toString` answers it
/// after `valueOf` answers an object, one whose @@toPrimitive answers it), against the
/// operator on the two BigInts themselves; the hint each operator gives; `>>>` a TypeError.
#[test]
fn joined_operators_in_every_form() {
    let forms = "var forms = [function (v) { return v; }, function (v) { return Object(v); }, \
                 function (v) { return { valueOf: function () { return v; } }; }, \
                 function (v) { return { valueOf: function () { return {}; }, toString: function () { return v; } }; }, \
                 function (v) { return { [Symbol.toPrimitive]: function () { return v; } }; }];";
    // With a collection at every safe point: each form against the same form only, and one
    // pair of operands.
    let (j0, j1) = if COLLECT {
        ("i", "i + 1")
    } else {
        ("0", "forms.length")
    };
    let pairs: &[(&str, &str)] = if COLLECT {
        &[("-7n", "3n")]
    } else {
        &[("7n", "2n"), ("-7n", "3n"), ("2n ** 70n + 5n", "3n")]
    };
    let mut rows: Vec<(String, Outcome)> = Vec::new();
    for operator in ["+", "-", "*", "/", "%", "**", "<<", ">>", "&", "|", "^"] {
        for &(x, y) in pairs {
            rows.push((
                format!(
                    "(function () {{ {forms} var bad = []; var want = ({x}) {operator} ({y}); \
                       for (var i = 0; i < forms.length; i++) for (var j = {j0}; j < {j1}; j++) {{ \
                         try {{ var got = forms[i]({x}) {operator} forms[j]({y}); \
                           if (got !== want) bad.push(i + ',' + j + '=' + got); }} \
                         catch (e) {{ bad.push(i + ',' + j + ' ' + e.name); }} }} \
                       return bad.join(' '); }})()"
                ),
                string(""),
            ));
        }
        let hint = if operator == "+" { "default" } else { "number" };
        rows.push((
            format!(
                "(function () {{ var log = []; var o = {{ [Symbol.toPrimitive]: function (h) {{ log.push(h); return 7n; }} }}; \
                   var r = (o {operator} 2n) === (7n {operator} 2n); r = r && ((2n {operator} o) === (2n {operator} 7n)); \
                   return r + log.join(); }})()"
            ),
            string(&format!("true{hint},{hint}")),
        ));
    }
    for operator in ["<", "<=", ">", ">="] {
        rows.push((
            format!(
                "(function () {{ {forms} var bad = []; \
                   for (var i = 0; i < forms.length; i++) for (var j = {j0}; j < {j1}; j++) {{ \
                     var pairs = [[1n, 2n], [2n, 2n], [3n, -2n]]; \
                     for (var k = 0; k < 3; k++) {{ var x = pairs[k][0], y = pairs[k][1]; \
                       if ((forms[i](x) {operator} forms[j](y)) !== (x {operator} y)) bad.push(i + ',' + j + ',' + k); }} }} \
                   var log = []; var o = {{ [Symbol.toPrimitive]: function (h) {{ log.push(h); return 7n; }} }}; o {operator} 1n; \
                   return bad.join(' ') + log.join(); }})()"
            ),
            string("number"),
        ));
    }
    for operator in ["==", "!="] {
        rows.push((
            format!(
                "(function () {{ {forms} var bad = []; \
                   for (var i = 1; i < forms.length; i++) {{ \
                     if ((forms[i](2n) {operator} 2n) !== (2n {operator} 2n)) bad.push(i + 'a'); \
                     if ((3n {operator} forms[i](2n)) !== (3n {operator} 2n)) bad.push(i + 'b'); \
                     if ((forms[i](2n) {operator} 2) !== (2n {operator} 2)) bad.push(i + 'c'); \
                     if ((forms[i](2n) {operator} '2') !== (2n {operator} '2')) bad.push(i + 'd'); }} \
                   var log = []; var o = {{ [Symbol.toPrimitive]: function (h) {{ log.push(h); return 7n; }} }}; o {operator} 1n; \
                   return bad.join(' ') + log.join(); }})()"
            ),
            string("default"),
        ));
    }
    rows.push((
        format!(
            "(function () {{ {forms} var bad = []; \
               for (var i = 0; i < forms.length; i++) for (var j = {j0}; j < {j1}; j++) {{ \
                 try {{ forms[i](1n) >>> forms[j](1n); bad.push(i + ',' + j); }} catch (e) {{ if (e.name !== 'TypeError') bad.push(e.name); }} }} \
               return bad.join(' '); }})()"
        ),
        string(""),
    ));
    // With a collection at every safe point: `+` in the five forms, the hint of `-`, `==` in
    // the forms and `>>>` (rows 0, 3, 26 and 28 of 29).
    let rows: Vec<(&str, Outcome)> = rows
        .iter()
        .enumerate()
        .filter(|(i, _)| !COLLECT || [0, 3, 26, 28].contains(i))
        .map(|(_, (s, o))| (s.as_str(), o.clone()))
        .collect();
    table(false, &rows);
}

/// Unary operators, `++` and `--` on a variable or property holding a wrapper (a
/// primitive after), compound assignments on a property, `===`, the other types beside a
/// wrapper, and the order of the two conversions before the TypeError of mixing.
#[test]
fn joined_unary_update_compound_and_mixing() {
    let t = || normal("true");
    let f = || normal("false");
    let type_error = || string("TypeError");
    let mut rows: Vec<(String, Outcome)> = vec![
        ("-Object(7n) === -7n && -({ valueOf: function () { return 7n; } }) === -7n".into(), t()),
        ("~Object(-1n) === 0n".into(), t()),
        (
            "(function () { var x = Object(1n); var y = x++; return typeof x + typeof y + (x === 2n) + (y === 1n); })()".into(),
            string("bigintbiginttruetrue"),
        ),
        (
            "(function () { var x = Object(1n); var y = ++x; return typeof x + (x === 2n) + (y === 2n); })()".into(),
            string("biginttruetrue"),
        ),
        (
            "(function () { var x = { valueOf: function () { return 5n; } }; var y = x--; return typeof x + (x === 4n) + (y === 5n); })()".into(),
            string("biginttruetrue"),
        ),
        (
            "(function () { var x = Object(0n); --x; return x === -1n; })()".into(),
            t(),
        ),
        (
            "(function () { var o = { p: Object(5n) }; o.p++; var w = Object(9n); w.q = Object(1n); --w.q; return (o.p === 6n) + ',' + (w.q === 0n); })()".into(),
            string("true,true"),
        ),
        ("Object(1n) === 1n || 1n === Object(1n) || Object(1n) === Object(1n)".into(), f()),
        ("Object(1n) !== 1n".into(), t()),
        ("Object(1n) + 'a' === '1a' && 'a' + Object(1n) === 'a1'".into(), t()),
        ("try { Object(1n) + true; 'no throw'; } catch (e) { e.name }".into(), type_error()),
        ("try { Object(1n) + null; 'no throw'; } catch (e) { e.name }".into(), type_error()),
        ("try { Object(1n) + undefined; 'no throw'; } catch (e) { e.name }".into(), type_error()),
        ("try { Object(1n) + Symbol(); 'no throw'; } catch (e) { e.name }".into(), type_error()),
        ("try { Object(1n) * '2'; 'no throw'; } catch (e) { e.name }".into(), type_error()),
        (
            "[Object(1n) == '1', Object(1n) == 1, Object(1n) == true, Object(1n) == null, Object(1n) == undefined, \
              Object(1n) == Symbol(), Object(1n) == Object(1n), Object(1n) == 1.5, Object(1n) == '1.0', Object(2n) == '0x2'].join()".into(),
            string("true,true,true,false,false,false,false,false,false,true"),
        ),
        (
            "[Object(1n) < 2, Object(1n) < '2', Object(1n) < 'x', Object(1n) >= 'x', Object(1n) < 1.5, Object(2n) > NaN, \
              Object(2n) <= Object(2n), Object(3n) > { valueOf: function () { return 2n; } }].join()".into(),
            string("true,true,false,false,true,false,true,true"),
        ),
    ];
    for operator in [
        "+", "-", "*", "/", "%", "**", "<<", ">>", "&", "|", "^", ">>>",
    ] {
        rows.push((
            format!(
                "(function () {{ var log = []; \
                   try {{ ({{ valueOf: function () {{ log.push('L'); return 1n; }} }}) {operator} ({{ valueOf: function () {{ log.push('R'); return 1; }} }}); }} \
                   catch (e) {{ log.push(e.name); }} \
                   try {{ ({{ valueOf: function () {{ log.push('l'); return 1; }} }}) {operator} Object(1n); }} \
                   catch (e) {{ log.push(e.name); }} return log.join(); }})()"
            ),
            string("L,R,TypeError,l,TypeError"),
        ));
        let want = if operator == ">>>" {
            "TypeError".to_string()
        } else {
            "true,true".to_string()
        };
        rows.push((
            format!(
                "(function () {{ try {{ var o = {{ p: Object(7n) }}; o.p {operator}= Object(2n); \
                   var w = Object(1n); w.p = {{ valueOf: function () {{ return 7n; }} }}; w.p {operator}= 2n; \
                   return [o.p === (7n {operator} 2n), w.p === (7n {operator} 2n)].join(); }} catch (e) {{ return e.name; }} }})()"
            ),
            string(&want),
        ));
    }
    let rows: Vec<(&str, Outcome)> = rows.iter().map(|(s, o)| (s.as_str(), o.clone())).collect();
    // With a collection at every safe point: every fourth row, the first included.
    table(false, &collect_subset(rows, 4));
}

/// A BigInt that one operand's conversion made is held by nothing but
/// the operator while the other operand's `valueOf` allocates (and, in the collect mode,
/// collects at every safe point): the answer is the value, never a fault. Each operator of
/// slice 12, loose equality and the relational operators; `Number` and `JSON.stringify` the
/// same way: a BigInt that `valueOf`, a getter or `toJSON` made is held by nothing but the
/// conversion or the walk while script allocates, and the TypeError of a BigInt object a
/// replacer made is thrown after a collection.
#[test]
fn fresh_bigints_across_collections_in_conversions() {
    // Without the feature a collection needs garbage past the threshold; with it, every safe
    // point of one turn collects.
    let turns = if COLLECT { 1 } else { 40 };
    let junk = format!(
        "function junk() {{ var a = []; for (var i = 0; i < {turns}; i++) a.push({{ i: i, s: 'x' + i, b: 2n ** 65n + BigInt(i) }}); return a.length; }}"
    );
    // With a collection at every safe point: one operator of each path that holds the left
    // operand's BigInt while the right operand's `valueOf` runs (`binary`, `relational` and
    // `loose_equality` of `interp/dispatch.rs`): `+`, which takes ToPrimitive first, and
    // `-` of ApplyStringOrNumericBinaryOperator, whose path every other operator of the list
    // takes; `<` (IsLessThan with LeftFirst true, as `>=`) and `>` (LeftFirst false, as `<=`);
    // `==` (IsLooselyEqual, as `!=`). The rows of `Number` and `JSON.stringify` run in both
    // modes.
    let operators = [
        "+", "-", "*", "/", "%", "<<", ">>", "&", "|", "^", "<", "<=", ">", ">=", "==", "!=",
    ];
    let mut rows: Vec<(String, Outcome)> = Vec::new();
    for operator in operators
        .into_iter()
        .filter(|operator| !COLLECT || ["+", "-", "<", ">", "=="].contains(operator))
    {
        rows.push((
            format!(
                "(function () {{ {junk} \
                   var l = {{ valueOf: function () {{ return 2n ** 90n + 7n; }} }}; \
                   var r = {{ valueOf: function () {{ junk(); return 2n ** 3n + 1n; }} }}; \
                   var a = l {operator} r; junk(); \
                   var b = (2n ** 90n + 7n) {operator} (2n ** 3n + 1n); \
                   var c = (2n ** 66n + 1n) {operator} r; \
                   var d = (2n ** 66n + 1n) {operator} (2n ** 3n + 1n); \
                   return a === b && c === d; }})()"
            ),
            normal("true"),
        ));
    }
    rows.extend([
        (
            format!(
                "(function () {{ {junk} var r = Number({{ valueOf: function () {{ junk(); return 2n ** 90n + 1n; }} }}); junk(); \
                   return r === 1237940039285380274899124224; }})()"
            ),
            normal("true"),
        ),
        (
            format!(
                "(function () {{ {junk} \
                   Object.defineProperty(BigInt.prototype, 'toJSON', {{ configurable: true, get: function () {{ junk(); \
                     return function (k) {{ 'use strict'; junk(); return typeof this + (this === 2n ** 90n + 3n) + k; }}; }} }}); \
                   var out = JSON.stringify({{ get a() {{ return 2n ** 90n + 3n; }}, b: [2n ** 90n + 3n] }}, \
                     function (k, v) {{ junk(); return v; }}); \
                   delete BigInt.prototype.toJSON; return out; }})()"
            ),
            string("{\"a\":\"biginttruea\",\"b\":[\"biginttrue0\"]}"),
        ),
        (
            format!(
                "(function () {{ {junk} \
                   try {{ JSON.stringify({{ a: 1 }}, function (k, v) {{ junk(); return k ? Object(2n ** 90n + 3n) : v; }}); }} \
                   catch (e) {{ junk(); return e.message; }} }})()"
            ),
            string(BIGINT_MESSAGE),
        ),
    ]);
    let rows: Vec<(&str, Outcome)> = rows.iter().map(|(s, o)| (s.as_str(), o.clone())).collect();
    table(false, &rows);
}

/// The steps of `Number` of 1, 2, 16 and 16,384 limbs (the last at `bigint_bits`)
/// are the steps of one limb plus a step per further limb (the whole length is charged); a
/// budget one step short of each entry ends it in `Terminated(StepBudget)` before the Number
/// is made, and the same agent answers its next entry.
#[test]
fn number_steps_by_limbs_and_refused_one_short() {
    let setup =
        "var v1 = 1n, v2 = 2n ** 64n + 1n, v16 = 2n ** 1023n + 1n, v16384 = 1n << 1048575n; 1";
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(eval_text(&mut agent, &realm, setup), normal("1"));
    let (one, one_steps) = entry_steps(&mut agent, &realm, "Number(v1)");
    assert_eq!(one, normal("1"));
    let mut entries = Vec::new();
    for (name, limbs, expected) in [
        ("v2", 2u64, "18446744073709552000"),
        ("v16", 16, "8.98846567431158e+307"),
        ("v16384", 16_384, "Infinity"),
    ] {
        let entry = format!("Number({name})");
        let (outcome, steps) = entry_steps(&mut agent, &realm, &entry);
        assert_eq!(outcome, normal(expected), "{entry}");
        println!("{entry}: {steps} steps, of one limb {one_steps}");
        assert_eq!(
            steps - one_steps,
            to_f64_cost(limbs).limb_ops - to_f64_cost(1).limb_ops,
            "{entry}"
        );
        entries.push((entry, steps, expected));
    }
    // The refusal: an entry of three conversions, so that the setup of one value (its shift)
    // fits a budget one short of the entry. One short ends the entry; for 16 limbs and more a
    // budget half a conversion's charge short ends it inside the last conversion, before `r`
    // is written. The same agent answers its next entry. With a collection at every safe point:
    // the refusals of 2 and 16,384 limbs (one short of each, half a conversion short of the
    // longest), not of 16.
    for (entry, limbs, expected) in entries
        .into_iter()
        .filter(|(entry, ..)| !COLLECT || entry != "Number(v16)")
    {
        let name = &entry["Number(".len()..entry.len() - 1];
        let value = match name {
            "v2" => "0x10000000000000001n",
            "v16" => {
                "0x8000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000001n"
            }
            _ => "1n << 1048575n",
        };
        let one_setup = format!("var {name} = {value}, r = 'unset'; 1");
        let refused = format!("r = {entry} + {entry} + {entry}");
        let (mut roomy, roomy_realm) = agent_and_realm(limits());
        assert_eq!(eval_text(&mut roomy, &roomy_realm, &one_setup), normal("1"));
        let (whole, whole_steps) = entry_steps(&mut roomy, &roomy_realm, &refused);
        assert!(matches!(whole, Outcome::Normal(_)), "{whole:?}");
        let mut budgets = vec![whole_steps - 1];
        if limbs >= 16 {
            budgets.push(whole_steps - limbs / 2);
        }
        for budget in budgets {
            let (mut agent, realm) = agent_and_realm(Limits {
                steps_per_entry: budget,
                ..limits()
            });
            assert_eq!(eval_text(&mut agent, &realm, &one_setup), normal("1"));
            assert_eq!(
                eval_text(&mut agent, &realm, &refused),
                Outcome::Terminated(Termination::StepBudget),
                "{refused} at {budget} of {whole_steps} steps"
            );
            if budget < whole_steps - 1 {
                assert_eq!(eval_text(&mut agent, &realm, "r"), string("unset"));
            }
            assert_eq!(eval_text(&mut agent, &realm, &entry), normal(expected));
        }
        let (mut agent, realm) = agent_and_realm(Limits {
            steps_per_entry: whole_steps,
            ..limits()
        });
        assert_eq!(eval_text(&mut agent, &realm, &one_setup), normal("1"));
        assert_eq!(eval_text(&mut agent, &realm, &refused), whole);
    }
}

/// `JSON.stringify(1n)` at every step budget below its entry's steps ends in
/// `Terminated(StepBudget)`, never in a fault or another answer, and at its steps answers;
/// the agent answers its next entry. An array of 10,000 BigInts throws at its first element,
/// with the steps of an array of one.
#[test]
fn json_stringify_step_budgets() {
    let entry = "try { JSON.stringify(1n); 'no throw'; } catch (e) { e.message }";
    let (mut agent, realm) = agent_and_realm(limits());
    let (outcome, steps) = entry_steps(&mut agent, &realm, entry);
    assert_eq!(outcome, string(BIGINT_MESSAGE));
    let (_, one_steps) = entry_steps(&mut agent, &realm, "1");
    // With a collection at every safe point: the budget one short and the whole budget.
    let below = if COLLECT { 1 } else { 40 };
    let start = steps.saturating_sub(below).max(one_steps);
    for budget in start..=steps {
        let (mut agent, realm) = agent_and_realm(Limits {
            steps_per_entry: budget,
            ..limits()
        });
        let outcome = eval_text(&mut agent, &realm, entry);
        if budget < steps {
            assert_eq!(
                outcome,
                Outcome::Terminated(Termination::StepBudget),
                "at {budget} of {steps}"
            );
            assert_eq!(eval_text(&mut agent, &realm, "1"), normal("1"));
        } else {
            assert_eq!(outcome, string(BIGINT_MESSAGE), "at {budget}");
        }
    }
    let (mut agent, realm) = agent_and_realm(limits());
    // With a collection at every safe point: an array of 3, which a walk past the first element
    // would tell from an array of one as well.
    let length = if COLLECT { 3 } else { 10_000 };
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "var many = []; for (var i = 0; i < {length}; i++) many.push(2n); var one = [2n]; 1"
            )
        ),
        normal("1")
    );
    let probe = |name: &str| {
        format!("try {{ JSON.stringify({name}); 'no throw'; }} catch (e) {{ e.message }}")
    };
    let (one, one_steps) = entry_steps(&mut agent, &realm, &probe("one"));
    let (many, many_steps) = entry_steps(&mut agent, &realm, &probe("many"));
    println!("an array of one: {one_steps} steps, of {length}: {many_steps}");
    assert_eq!(one, string(BIGINT_MESSAGE));
    assert_eq!(many, string(BIGINT_MESSAGE));
    assert_eq!(many_steps, one_steps);
}

/// The TypeError of `JSON.stringify(1n)` and of a BigInt object refused at the
/// memory budget. Every script is parsed first; then filler takes the budget until its own
/// entry is refused (Strings of 1,024 code units in an array, then a chain of objects, so that
/// no room of an array's growth is left), and links of the chain and Strings of the array are
/// let go in doubling numbers (the entry needs a free slot of the arena of Strings, and where
/// the padded realm fills that arena to its capacity the first filler leaves none). Each run of
/// the entry ends in `Terminated(MemoryBudget)`, after which a collection gives the live reading of before the entry and the agent answers, or answers the TypeError
/// once there is room; never a fault or another answer, and the first run, with the least
/// room, is refused.
#[test]
fn json_stringify_at_the_memory_budget() {
    for value in ["1n", "Object(1n)"] {
        let entry = format!(
            "try {{ JSON.stringify(v); 'no throw'; }} catch (e) {{ e.message === '{BIGINT_MESSAGE}'; }}"
        );
        let setup = format!("var v = {value}, bulk = [], fill = null, drop = 0; 1");
        let pop_source = "drop = drop ? drop * 2 : 1; for (var k = 0; k < drop && fill !== null; k++) fill = fill.n; for (var j = 0; j < drop && bulk.length > 0; j++) bulk.pop(); drop";
        let fill_sources = [
            "for (;;) bulk.push(String(bulk.length).padStart(1024, 'y'))",
            "for (;;) fill = { n: fill }",
        ];
        // The setup and the five scripts, in this order, in one agent: the base's agent and the
        // agent under the budget both make them. What the parses grow, the records they make
        // and the room an arena or a table takes when a parse fills it, is the base's, and the
        // budget's room is what the fills and the entry take beyond it. Read before the parses,
        // the base is a reading at which a parse of the entry grows an arena by its room, which
        // a realm that fills the arena to its capacity makes a step of tens of KiB (the size
        // 200 with a collection at every safe point), where the 32 KiB are no room for it.
        let prepare = |agent: &mut Agent<TestHost>, realm: &Realm| {
            assert_eq!(eval_text(agent, realm, &setup), normal("1"));
            let script = support::script::parse(agent, realm, &entry);
            let pop = support::script::parse(agent, realm, pop_source);
            let check = support::script::parse(agent, realm, "v === v");
            let fills = fill_sources.map(|source| support::script::parse(agent, realm, source));
            // The entry, run once and its objects let go: the run makes a wrapper, a TypeError
            // and Strings, and where an arena of the padded realm is full to its capacity the
            // first run grows it by tens of KiB. Run here, in the base's agent and in the
            // agent under the budget alike, that growth is in the base, and the runs under
            // the budget find the slots the first run took.
            let warm = agent.evaluate_script(&script).unwrap();
            assert_eq!(
                support::script::describe(agent, realm, warm),
                normal("true")
            );
            (script, pop, check, fills)
        };
        let base = {
            let (mut agent, realm) = agent_and_realm(limits());
            let _scripts = prepare(&mut agent, &realm);
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            agent.heap_bytes().unwrap()
        };
        let (mut agent, realm) = agent_and_realm(Limits {
            memory_bytes: base + if COLLECT { 32 } else { 128 } * 1024,
            ..limits()
        });
        let (script, pop, check, fills) = prepare(&mut agent, &realm);
        for fill in &fills {
            let outcome = agent.evaluate_script(fill).unwrap();
            assert!(
                matches!(
                    outcome,
                    swell::Outcome::Terminated(Termination::MemoryBudget)
                ),
                "{outcome:?}"
            );
        }
        let mut outcomes = Vec::new();
        let mut let_go = 0.0;
        loop {
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            let before = agent.live_bytes().unwrap();
            let outcome = agent.evaluate_script(&script).unwrap();
            let outcome = support::script::describe(&mut agent, &realm, outcome);
            outcomes.push((let_go, outcome.clone()));
            match outcome {
                Outcome::Terminated(Termination::MemoryBudget) => {
                    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
                    assert_eq!(
                        agent.live_bytes().unwrap(),
                        before,
                        "{value} after {let_go} let go: not all credited"
                    );
                    let same = agent.evaluate_script(&check).unwrap();
                    assert_eq!(
                        support::script::describe(&mut agent, &realm, same),
                        normal("true")
                    );
                }
                Outcome::Normal(ref text) if text == "true" => break,
                other => panic!("{value} after {let_go} let go: {other:?}"),
            }
            assert!(outcomes.len() < 16, "{value}: {outcomes:?}");
            let left = agent.evaluate_script(&pop).unwrap();
            let_go = match left {
                swell::Outcome::Normal(root) => agent
                    .with_cx(&realm, |cx| match cx.get(&root).unwrap() {
                        swell::Value::Number(n) => n,
                        other => panic!("{other:?}"),
                    })
                    .unwrap(),
                other => panic!("{value}: letting go answered {other:?}"),
            };
        }
        println!("{value}: {outcomes:?}");
        assert_eq!(
            outcomes.first().map(|(_, outcome)| outcome.clone()),
            Some(Outcome::Terminated(Termination::MemoryBudget)),
            "{value}: {outcomes:?}"
        );
    }
}

/// The first `JSON.stringify` entry of a fresh agent. The budget test above runs the entry once
/// before it reads its base (the first run grows the arenas of a padded realm), so a charge made
/// once per agent, at the first call, is in that base. Here the agent is fresh: after its own
/// setup and the parse of the entry, one collection, then the entry, then one collection; the
/// live reading (which leaves the room of an arena and a table out) is what the first entry
/// keeps, and it is no more than what the second entry keeps, which is nothing.
#[test]
fn the_first_entry_of_a_fresh_agent_keeps_what_the_second_keeps() {
    for value in ["1n", "Object(1n)"] {
        let entry = format!(
            "try {{ JSON.stringify(v); 'no throw'; }} catch (e) {{ e.message === '{BIGINT_MESSAGE}'; }}"
        );
        let (mut agent, realm) = agent_and_realm(limits());
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("var v = {value}; 1")),
            normal("1")
        );
        let script = support::script::parse(&mut agent, &realm, &entry);
        let mut readings = Vec::new();
        for _ in 0..3 {
            assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
            readings.push((agent.live_bytes().unwrap(), agent.heap_bytes().unwrap()));
            let outcome = agent.evaluate_script(&script).unwrap();
            assert!(matches!(outcome, swell::Outcome::Normal(_)), "{outcome:?}");
        }
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        readings.push((agent.live_bytes().unwrap(), agent.heap_bytes().unwrap()));
        println!(
            "{value}: readings (live, heap) before each entry and after the last: {readings:?}"
        );
        let rise = |i: usize| readings[i + 1].0 as i64 - readings[i].0 as i64;
        let (first, second, third) = (rise(0), rise(1), rise(2));
        assert_eq!(
            second, 0,
            "{value}: the second entry keeps {second} bytes: {readings:?}"
        );
        assert_eq!(
            third, 0,
            "{value}: the third entry keeps {third} bytes: {readings:?}"
        );
        assert!(
            first <= second,
            "{value}: the first entry keeps {first} bytes, the second {second}: {readings:?}"
        );
    }
}

/// The wrapper `get_v` makes for each lookup of `toJSON` of a BigInt is not kept and
/// its bytes come back: after the same entry of many conversions and a collection the live
/// reading is the reading after one such entry and a collection.
#[test]
fn the_lookup_wrapper_is_given_back() {
    let count = if COLLECT { 20 } else { 10_000 };
    let entry = format!(
        "(function () {{ var n = 0; for (var i = 0; i < {count}; i++) n += JSON.stringify(5n).length; return n; }})()"
    );
    let (mut agent, realm) = agent_and_realm(Limits {
        steps_per_entry: 1 << 26,
        ..limits()
    });
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Object.defineProperty(BigInt.prototype, 'toJSON', { get: function () { 'use strict'; return function () { return 'x'; }; } }); 1"
        ),
        normal("1")
    );
    // The same script text twice: once with one call (the warm entry), then with `count`.
    let one = support::script::parse(&mut agent, &realm, &entry.replace(&count.to_string(), "1"));
    let many = support::script::parse(&mut agent, &realm, &entry);
    let mut readings = Vec::new();
    for (script, calls) in [(&one, 1), (&one, 1), (&many, count)] {
        let outcome = agent.evaluate_script(script).unwrap();
        let outcome = support::script::describe(&mut agent, &realm, outcome);
        assert_eq!(outcome, normal(&(3 * calls).to_string()));
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        readings.push(agent.live_bytes().unwrap());
    }
    println!("live bytes after one call, one call and {count}: {readings:?}");
    assert_eq!(readings[2], readings[1]);
}

/// Places a BigInt flows that no story of slice 12 named, each with the answer of
/// the specification.
#[test]
fn bigint_places_no_story_named() {
    let t = || normal("true");
    let f = || normal("false");
    let type_error = || string("TypeError");
    let rows: Vec<(&str, Outcome)> = vec![
        (
            "try { 'abc'.at(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { 'abc'.charAt(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { 'abc'.substring(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { 'abc'.slice(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        ("'a1'.indexOf(1n) + 'abc'.indexOf(1n)", normal("0")),
        (
            "'abc'.padStart(5, 1n) + 'x'.concat(1n, Object(2n))",
            string("11abcx12"),
        ),
        ("'a1b'.split(1n).join('|')", string("a|b")),
        ("'a1'.includes(1n) && '1'.localeCompare(1n) === 0", t()),
        (
            "'a1'.replace(1n, 'x') + 'a1'.replaceAll(Object(1n), 'y')",
            string("axay"),
        ),
        ("'a1'.search(1n) + 'a1'.match(1n)[0]", string("11")),
        (
            "String.prototype.trim.call(12n) + String.prototype.codePointAt.call(1n, 0)",
            string("1249"),
        ),
        (
            "try { 'a'.normalize(1n); 'no throw'; } catch (e) { e.name }",
            string("RangeError"),
        ),
        ("String.raw({ raw: [1n, 2n] }, 3n)", string("132")),
        (
            "[1n, 2n, 3n].includes(2n) && ![1n].includes(1) && [NaN, 1n].indexOf(1n) === 1",
            t(),
        ),
        (
            "[2n ** 64n].includes(2n ** 64n) && [2n ** 64n].indexOf(2n ** 64n) === 0 && [0n].lastIndexOf(-0n) === 0",
            t(),
        ),
        ("[3n, 1n, 10n].sort().join()", string("1,10,3")),
        (
            "[3n, 1n, 10n].sort(function (a, b) { return a < b ? -1 : a > b ? 1 : 0; }).join()",
            string("1,3,10"),
        ),
        (
            "try { [2n, 1n].sort(function (a, b) { return a - b; }); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "Object.is(1n, 1n) && Object.is(0n, -0n) && !Object.is(1n, 1) && Object.is(2n ** 64n, 2n ** 64n)",
            t(),
        ),
        (
            "var m = new Map([[1n, 'a'], [1, 'b']]); m.get(1n) + m.get(1) + m.size",
            string("ab2"),
        ),
        ("new Set([1n, 1n, 1, Object(1n)]).size", normal("3")),
        (
            "new Map([[2n ** 64n, 'x']]).get(2n ** 64n) + new Set([2n ** 64n]).has(2n ** 64n)",
            string("xtrue"),
        ),
        (
            "var r = 0; switch (2n ** 64n) { case 2n ** 64n: r = 'big'; break; default: r = 'none'; } r",
            string("big"),
        ),
        ("typeof 1n + typeof Object(1n)", string("bigintobject")),
        (
            "try { var [a] = 1n; 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        ("var { length } = 1n; String(length)", string("undefined")),
        (
            "try { for (var x of 1n) {} 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "var keys = []; for (var k in Object(1n)) keys.push(k); keys.length",
            normal("0"),
        ),
        (
            "with (1n) { typeof valueOf + typeof toString }",
            string("functionfunction"),
        ),
        (
            "var a = new Array(1n); a.length === 1 && a[0] === 1n && Array(2n)[0] === 2n && Array.of(3n)[0] === 3n",
            t(),
        ),
        (
            "try { Array.from({ length: 1n }); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { 'x'.repeat(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "Symbol(1n).description + Symbol(Object(2n)).description",
            string("12"),
        ),
        (
            "var o = {}; o[1n] = 'a'; o['1'] + o[Object(1n)] + Object.keys(o).join()",
            string("aa1"),
        ),
        (
            "new Error(1n).message + new Error('x', { cause: 1n }).cause",
            string("11"),
        ),
        (
            "Error.prototype.toString.call({ name: 1n, message: 2n })",
            string("1: 2"),
        ),
        (
            "try { new Date(0) - 1n; 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        ("typeof (new Date(0) + 1n)", string("string")),
        (
            "try { new Date(0).setTime(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { Date.UTC(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { var r = /a/g; r.lastIndex = 1n; r.exec('aa'); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "function* g() { var x = yield 1; return x; } var it = g(); it.next(); it.next(5n).value === 5n",
            t(),
        ),
        ("Promise.resolve(1n) instanceof Promise", t()),
        (
            "try { [1, 2, 3].slice(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { Math.max(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { isFinite(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "[Number.isFinite(1n), Number.isNaN(1n), Number.isSafeInteger(1n)].join()",
            string("false,false,false"),
        ),
        (
            "[1n, 2n].join() + [1n].toLocaleString() + String([Object(3n)])",
            string("1,213"),
        ),
        ("JSON.stringify({ [1n]: 1 })", string("{\"1\":1}")),
        (
            "'' + Object.defineProperty({}, 1n, { value: 7 })[1] + Reflect.has({ 1: 0 }, 1n)",
            string("7true"),
        ),
        ("Object.fromEntries([[1n, 2n]])['1'] === 2n", t()),
        (
            "[0n, 1n, -1n].filter(Boolean).length + (0n ? 1 : 2) + (!0n ? 10 : 20)",
            normal("14"),
        ),
        (
            "(0n || 'x') + typeof (0n ?? 'x') + Boolean(Object(0n))",
            string("xbiginttrue"),
        ),
        (
            "Object(1n) instanceof BigInt && !(1n instanceof BigInt)",
            t(),
        ),
        (
            "try { Math.max.apply(null, 1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "Object.setPrototypeOf(1n, null) === 1n && Object.freeze(1n) === 1n && Object.isFrozen(1n)",
            t(),
        ),
        (
            "Object.getOwnPropertyNames(1n).length + Array.isArray(1n)",
            normal("0"),
        ),
        (
            "typeof eval('1n') + (eval(2n) === 2n) + (Function('return 3n')() === 3n)",
            string("biginttruetrue"),
        ),
        (
            "Object.prototype.hasOwnProperty.call(1n, 'x') + Object.prototype.toLocaleString.call(1n)",
            string("false1"),
        ),
        ("typeof Object.prototype.valueOf.call(1n)", string("object")),
        (
            "var r = Array.prototype.concat.call(1n, 2n); typeof r[0] + (r[1] === 2n) + r.length",
            string("objecttrue2"),
        ),
        (
            "Array.prototype.push.call(1n, 2) + Array.prototype.join.call(1n)",
            string("1"),
        ),
        (
            "String.prototype.split.call(12n, '').join('|')",
            string("1|2"),
        ),
        (
            "try { Math.sign(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { String.fromCodePoint(1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        ("RegExp(1n).source + /1/.test(1n)", string("1true")),
        (
            "new Proxy({}, { get: function () { return 1n; } }).x === 1n",
            t(),
        ),
        (
            "var x = { valueOf: function () { return 1n; } }; `${x}`",
            string("[object Object]"),
        ),
        ("`a${1n}b${Object(2n)}`", string("a1b2")),
        (
            "({ [Symbol.toPrimitive]: function () { return 1n; } }) == 1n",
            t(),
        ),
        (
            "new Map().set(Object(1n), 1).get(Object(1n)) === undefined && ![Object(1n)].includes(1n)",
            t(),
        ),
        (
            "(function () { class A { static [2n] = 3; } return A[2]; })()",
            normal("3"),
        ),
        (
            "try { Array.prototype.copyWithin.call([1, 2, 3], 1n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { [1, 2].splice(0n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "try { [1].at(0n); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        (
            "[, 1n].findLast(function (x) { return x; }) === 1n && [1n].keys().next().value === 0",
            t(),
        ),
        (
            "encodeURIComponent(1n) + encodeURI(Object(2n))",
            string("12"),
        ),
        (
            "try { 2n ** -1n; 'no throw'; } catch (e) { e.name }",
            string("RangeError"),
        ),
        (
            "try { 1n / 0n; 'no throw'; } catch (e) { e.name }",
            string("RangeError"),
        ),
        (
            "try { 1n % 0n; 'no throw'; } catch (e) { e.name }",
            string("RangeError"),
        ),
        (
            "try { Math.pow(2n, 2); 'no throw'; } catch (e) { e.name }",
            type_error(),
        ),
        ("var o = { f: 1n }; delete o.f; 'f' in o", f()),
        (
            "Reflect.apply(function () { 'use strict'; return typeof this; }, 1n, [])",
            string("bigint"),
        ),
        (
            "Reflect.ownKeys(Object(1n)).length + Object.getOwnPropertySymbols(1n).length",
            normal("0"),
        ),
        (
            "(async function () { return 1n; })() instanceof Promise",
            t(),
        ),
    ];
    // With a collection at every safe point: every fourth row, the first included.
    table(false, &collect_subset(rows, 4));
}

/// An operator and `Number` read a BigInt object through OrdinaryToPrimitive,
/// which follows `BigInt.prototype` as the script left it (`valueOf` deleted, replaced, an
/// @@toPrimitive added), while step 4 of SerializeJSONProperty reads the [[BigIntData]] slot
/// whatever the prototype holds.
#[test]
fn wrapper_conversions_follow_the_prototype() {
    let rows: Vec<(&str, Outcome)> = vec![
        (
            "delete BigInt.prototype.valueOf; var r = Object(1n) + 1n; typeof r + ':' + r",
            string("string:11"),
        ),
        (
            "delete BigInt.prototype.valueOf; try { Object(1n) * 2n; 'no throw'; } catch (e) { e.name }",
            string("TypeError"),
        ),
        (
            "delete BigInt.prototype.valueOf; Number(Object(2n ** 64n)) === 18446744073709552000",
            normal("true"),
        ),
        (
            "BigInt.prototype.valueOf = function () { return 5n; }; Object(1n) + 1n === 6n && Number(Object(1n)) === 5",
            normal("true"),
        ),
        (
            "BigInt.prototype[Symbol.toPrimitive] = function (h) { return h; }; Object(1n) + '|' + `${Object(1n)}`",
            string("default|string"),
        ),
        (
            "delete BigInt.prototype.valueOf; delete BigInt.prototype.toString; \
             try { JSON.stringify([Object(1n)]); 'no throw'; } catch (e) { e.message }",
            string(BIGINT_MESSAGE),
        ),
        (
            "delete BigInt.prototype.valueOf; delete BigInt.prototype.toString; \
             String(Object(1n) == 1n) + ':' + (Object(1n) + '')",
            string("false:[object BigInt]"),
        ),
    ];
    table(true, &rows);
}

/// `Number ( value )` entered every way: a call and `new`, `Reflect.construct` with another
/// `newTarget`, a subclass, no argument, `undefined`, a Number (−0 kept), a BigInt, a BigInt
/// object and an object whose `valueOf` answers a Number or a BigInt. With `new`, the
/// `prototype` of `newTarget` is read after the conversion (step 4 after step 1), and not at all
/// when the conversion throws. A collection changes none of these answers: with one at every
/// safe point only the first row (the order of the conversion and of `prototype`) runs.
#[test]
fn number_entered_every_way() {
    let t = || normal("true");
    let rows: Vec<(&str, Outcome)> = vec![
        (
            "(function () { var log = []; \
               var nt = new Proxy(function () {}, { get: function (t, k) { log.push('get ' + String(k)); return Reflect.get(t, k); } }); \
               var o = { valueOf: function () { log.push('valueOf'); return 2n ** 64n; } }; \
               var r = Reflect.construct(Number, [o], nt); \
               var thrown = 'no throw'; \
               try { Reflect.construct(Number, [{ valueOf: function () { throw 'v'; } }], nt); } catch (e) { thrown = e; } \
               return [log.join(), Number.prototype.valueOf.call(r), Object.getPrototypeOf(r) === nt.prototype, thrown, log.length].join('|'); })()",
            string("valueOf,get prototype|18446744073709552000|true|v|3"),
        ),
        (
            "Object.is(Number(), 0) && Object.is(new Number().valueOf(), 0)",
            t(),
        ),
        (
            "isNaN(Number(undefined)) && isNaN(new Number(undefined).valueOf())",
            t(),
        ),
        (
            "Number(5) === 5 && Object.is(Number(-0), -0) && Object.is(new Number(-0).valueOf(), -0)",
            t(),
        ),
        (
            "Object.is(Number(Object(-0)), -0) && Object.is(Number({ valueOf: function () { return -0; } }), -0)",
            t(),
        ),
        (
            "Number(-5n) === -5 && new Number(-5n).valueOf() === -5 && Number.call(undefined, 3n) === 3",
            t(),
        ),
        (
            "Number(Object(-5n)) === -5 && new Number(Object(2n ** 53n + 1n)).valueOf() === 9007199254740992",
            t(),
        ),
        (
            "Number({ valueOf: function () { return 7; } }) === 7 && Number({ valueOf: function () { return 7n; } }) === 7",
            t(),
        ),
        (
            "(function () { class N extends Number {} var a = new N(), b = new N(-3n), c = new N(Object(4n)); \
               return [a instanceof N, Object.is(a.valueOf(), 0), b.valueOf(), c.valueOf()].join(); })()",
            string("true,true,-3,4"),
        ),
        (
            "(function () { var r = Reflect.construct(Number, [-0], Array); \
               return Object.getPrototypeOf(r) === Array.prototype && Object.is(Number.prototype.valueOf.call(r), -0); })()",
            t(),
        ),
        (
            "typeof Number(1n) + typeof new Number(1n)",
            string("numberobject"),
        ),
    ];
    table(false, &collect_subset(rows, usize::MAX));
}

/// The step charge of `Number` of a BigInt is one step per limb and no more: against `Number`
/// of a Number, whose path charges nothing of a BigInt, 0n costs no step more, 1n one, and a
/// BigInt of 3 limbs three. `number_steps_by_limbs_and_refused_one_short` holds the growth by
/// limbs; this case holds the absolute count.
/// No collection is involved: the case runs in the default mode only.
#[test]
fn number_charges_a_step_per_limb_and_no_more() {
    if COLLECT {
        return;
    }
    let (mut agent, realm) = agent_and_realm(limits());
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var n = 5, z = 0n, b = 1n, c = 0x100000000000000000000000000000001n; 1"
        ),
        normal("1")
    );
    let (number, number_steps) = entry_steps(&mut agent, &realm, "Number(n)");
    assert_eq!(number, normal("5"));
    for (name, limbs, expected) in [
        ("z", 0, "0"),
        ("b", 1, "1"),
        ("c", 3, "3.402823669209385e+38"),
    ] {
        let (outcome, steps) = entry_steps(&mut agent, &realm, &format!("Number({name})"));
        assert_eq!(outcome, normal(expected), "Number({name})");
        assert_eq!(
            steps - number_steps,
            to_f64_cost(limbs).limb_ops,
            "Number({name}): {steps} steps against {number_steps} of Number(n)"
        );
    }
}

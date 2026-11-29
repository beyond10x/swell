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

/// `source` as written and in strict mode both answer `expected`.
fn both(source: &str, expected: Outcome) {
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
    for expression in [
        "JSON.stringify(1n)",
        "JSON.stringify({ a: 1n })",
        "JSON.stringify([Object(1n)])",
        "JSON.stringify(-0n)",
        "JSON.stringify([[[{ a: [0x1234567890abcdef1234567890abcdefn] }]]])",
        "JSON.stringify({ toJSON: function () { return 1n; } })",
        "JSON.stringify(Object(1n), null, 2)",
        "JSON.stringify({ a: 1n }, ['a'])",
    ] {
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
    for source in [
        "Number(2n ** 53n + 1n) === 9007199254740992",
        "Number(2n ** 53n + 3n) === 9007199254740996",
        "Number(2n ** 53n + 5n) === 9007199254740996",
        "Number(2n ** 54n + 6n) === 18014398509481992",
        "Number(2n ** 64n + 2n ** 11n + 1n) === 18446744073709555712",
        "Number(-(2n ** 53n + 3n)) === -9007199254740996",
        "Number(2n ** 1024n - 2n ** 970n) === Infinity",
        "Number(2n ** 1024n - 2n ** 970n - 1n) === 1.7976931348623157e308",
        "Number(-(2n ** 1024n)) === -Infinity",
        "Number(Object(5n)) === 5",
        "Number({ valueOf: function () { return -7n; } }) === -7",
        "Object.is(Number(0n), 0)",
        "Object.is(Number(-0n), 0)",
        "Number(12345678901234567890n) === 12345678901234567000",
        "new Number(2n ** 53n + 3n).valueOf() === 9007199254740996",
        "typeof Number(1n) === 'number'",
    ] {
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
    for source in [
        "Object(2n) + 1n === 3n",
        "({ valueOf() { return 2n; } }) * 3n === 6n",
        "~Object(1n) === -2n",
        "Object(1n) == 1n",
        "Object(1n) != 2n",
        "1n == Object(1n)",
        "Object(5n) - Object(2n) === 3n",
        "Object(7n) % ({ valueOf() { return 4n; } }) === 3n",
        "Object(2n) ** Object(10n) === 1024n",
        "Object(1n) << 3n === 8n",
        "Object(-9n) >> 1n === -5n",
        "(Object(6n) & 3n) === 2n && (Object(6n) | 1n) === 7n && (Object(6n) ^ 2n) === 4n",
        "Object(7n) / ({ [Symbol.toPrimitive]() { return 2n; } }) === 3n",
        "Object(1n) + '' === '1'",
    ] {
        both(source, normal("true"));
    }
    for source in [
        "Object(1n) + 1",
        "Object(1n) >>> 0n",
        "1 * ({ valueOf() { return 1n; } })",
        "~({ valueOf() { return 1n; } }) >>> 0n",
    ] {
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

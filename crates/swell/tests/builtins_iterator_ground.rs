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

//! `find`, `findIndex`, `findLast` and `findLastIndex` of `%TypedArray.prototype%`
//! (`story:typed-array-find-methods`; ECMA-262 23.2.3, FindViaPredicate, `#sec-findviapredicate`):
//! the walk charges a step per index, and what the walk holds across the predicate stays
//! reachable when the collector runs at every safe point. Run also with the feature
//! `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// The length of the typed array of the budget test (as a power of two) and the step budget it
/// runs under: the construction of the array charges a sixty-fourth of its bytes, far under the
/// budget, and the walk charges one step an index, far over it. 2^19 elements under 2^17 steps
/// in the default mode (2^22 under 2^20 took 1.2 CPU seconds alone for one method); 2^13 under
/// 2^9 with the collector at every safe point, where a step costs about 280 microseconds.
const fn walk_and_budget() -> (u32, u64) {
    if cfg!(feature = "collect-every-safe-point") {
        (13, 1 << 9)
    } else {
        (19, 1 << 17)
    }
}

/// The walk of a typed array charges one step per index: `new Uint8Array(n)` alone is `Normal`
/// under the step budget, and `new Uint8Array(n).find(() => false)`, `findIndex`, `findLast` and
/// `findLastIndex` over it each end in `Terminated(StepBudget)` with the agent `Alive`
/// afterwards. A walk that charged nothing would run to its end and answer `undefined`.
#[test]
fn find_over_a_long_typed_array_ends_in_the_step_budget() {
    let (bits, budget) = walk_and_budget();
    let mut limits = limits();
    limits.steps_per_entry = budget;
    for method in ["find", "findIndex", "findLast", "findLastIndex"] {
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("'' + new Uint8Array(2 ** {bits}).length")
            ),
            text(&(1u64 << bits).to_string()),
            "{method}"
        );
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("new Uint8Array(2 ** {bits}).{method}(() => false)")
            ),
            Outcome::Terminated(Termination::StepBudget),
            "{method}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// What a walk holds across the predicate: the BigInt a BigInt64Array element makes is held by
/// nothing but the walk while the predicate runs, and is the answer of `find` and `findLast`; the
/// predicate allocates, so a collection at its safe points would free it from an unkept local.
/// The array is read again after each call: a predicate that shrinks the buffer leaves the later
/// indices reading `undefined` (the length is the one read before the walk), one that grows it
/// adds no index, and one that detaches it leaves `undefined` for every later index.
#[test]
fn find_holds_what_it_reads_across_a_predicate_that_allocates() {
    let script = r#"
        function churn() {
            var l = [];
            for (var j = 0; j < 2; j++) l.push({ j: j, s: 'k' + j });
            return l.length;
        }
        var big = new BigInt64Array(4);
        for (var i = 0; i < 4; i++) big[i] = BigInt(i + 1) * 1000000000000n;
        var r = [];
        r.push(big.find(function (v, i) { churn(); return i === 2; }) === 3000000000000n);
        var viaProxy = new Proxy(function () {}, {
            apply: function (target, thisArg, args) { churn(); return args[1] === 1; }
        });
        r.push(big.findLast(viaProxy) === 2000000000000n);
        r.push(big.findIndex(function (v) { churn(); return v === 4000000000000n; }));
        r.push(big.findLastIndex(function (v) { churn(); return v === 1000000000000n; }));
        r.push(String(big.find(function () { churn(); return false; })));

        var rab = new ArrayBuffer(4, { maxByteLength: 8 });
        var ta = new Uint8Array(rab);
        for (var k = 0; k < 4; k++) ta[k] = k + 1;
        var seen = [];
        ta.find(function (v, i) {
            if (i === 0) rab.resize(2);
            churn();
            seen.push(v);
            return false;
        });
        r.push(seen.length + ':' + seen[1] + ':' + seen[2]);

        var grown = [];
        ta.findLast(function (v, i) {
            if (i === 1) rab.resize(4);
            grown.push(i + '=' + v);
            return false;
        });
        r.push(grown.join('/'));

        var detached = [];
        new Uint8Array(rab).find(function (v, i) {
            if (i === 0) rab.transfer();
            detached.push(v);
            return false;
        });
        r.push(detached.length + ':' + detached[0] + ':' + detached[1]);
        r.join(',');
    "#;
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("true,true,3,0,undefined,4:2:undefined,1=2/0=1,4:1:undefined")
    );
}

/// The steps the one entry of `script` charged: the script answers a String.
fn steps_of(script: &str) -> u64 {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert!(
        matches!(eval_text(&mut agent, &realm, script), Outcome::Normal(_)),
        "{script}"
    );
    agent.last_entry_steps().unwrap()
}

/// The steps one more index costs a walk: the steps at `2 * n` indices less those at `n`, per
/// index. The share of the buffer's construction, a step per 64 bytes, falls out of the integer
/// division.
fn steps_per_index(method: &str, n: u64) -> u64 {
    let steps = |n: u64| steps_of(&format!("new Uint8Array({n}).{method}(() => false); 'x'"));
    (steps(2 * n) - steps(n)) / n
}

/// Each index of a walk charges one step before it is read, beside the steps of the predicate
/// call (`#sec-findviapredicate`, step 4): the count per index of each of the four methods is
/// pinned, so that the charge taken out of the walk shows.
#[test]
fn each_index_of_a_find_walk_charges_its_step() {
    for method in ["find", "findIndex", "findLast", "findLastIndex"] {
        assert_eq!(
            steps_per_index(method, 64),
            EXPECTED_STEPS_PER_INDEX,
            "{method}"
        );
    }
}

/// The steps per index of the walks above: one for the walk, and the steps of calling an arrow
/// function that answers `false` (measured: three).
const EXPECTED_STEPS_PER_INDEX: u64 = 4;

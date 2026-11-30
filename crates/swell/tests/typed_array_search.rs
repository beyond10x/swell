//! The search and join methods of `%TypedArray.prototype%` (`story:typed-array-search-and-join`;
//! ECMA-262 23.2.3, `#sec-%typedarray%.prototype.at`, `.includes`, `.indexof`, `.join`,
//! `.lastindexof`, `.tolocalestring`): the step charge of their element loop, and the handles
//! they hold across the script they call. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Every element the walk of `indexOf` visits charges one step before it is read
/// (`#sec-%typedarray%.prototype.indexof`, step 6): under a step budget of 2^14 + 2^11 the script
/// `new Uint8Array(2 ** 20)` alone is `Normal` (the buffer takes 2^14 steps, one per 64 bytes),
/// and `new Uint8Array(2 ** 20).indexOf(1)` ends in `Terminated(StepBudget)`. The same for
/// `lastIndexOf`, `includes`, `join` and `toLocaleString`, and for a `join` whose buffer the
/// separator's `toString` shrank to nothing, so that every index is a hole of the buffer: the
/// holes charge a step each too.
#[test]
fn index_of_over_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = (1 << 14) + (1 << 11);
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "'' + new Uint8Array(2 ** 20).length"),
        text("1048576")
    );
    let shrunk = "var rab = new ArrayBuffer(2 ** 20, { maxByteLength: 2 ** 20 }); \
                  new Uint8Array(rab).join({ toString() { rab.resize(0); return ''; } })";
    let mut sources = vec![shrunk.to_string()];
    for method in [
        "indexOf(1)",
        "lastIndexOf(1)",
        "includes(1)",
        "join('')",
        "toLocaleString()",
    ] {
        sources.push(format!("new Uint8Array(2 ** 20).{method}"));
    }
    for source in sources {
        assert_eq!(
            eval_text(&mut agent, &realm, &source),
            Outcome::Terminated(Termination::StepBudget),
            "{source}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// The methods hold what they read across the script they call (a `valueOf` of `fromIndex`, a
/// `toString` of the separator, the `toLocaleString` of an element and the object it answers),
/// and read the array again after it (`#sec-%typedarray%.prototype.join`, `.includes`,
/// `.indexof`, `.tolocalestring`): the buffer is shrunk by that script, and the elements past its
/// end read as `undefined`. With a collection at every safe point nothing the methods hold is
/// freed under them.
#[test]
fn a_search_method_holds_what_it_reads_across_script_that_resizes_the_buffer() {
    let source = "
        var rab = new ArrayBuffer(8, { maxByteLength: 16 });
        var ta = new Uint8Array(rab);
        for (var i = 0; i < 8; i++) ta[i] = i + 1;
        var joined = ta.join({ toString() { rab.resize(4); return '-'.repeat(2); } });

        var located = new Uint8Array(4);
        var saved = Number.prototype.toLocaleString;
        Number.prototype.toLocaleString = function () {
            return { toString() { return 'v' + [1, 2].join(''); } };
        };
        var localized = located.toLocaleString();
        Number.prototype.toLocaleString = saved;

        var big = new BigInt64Array(4);
        big[3] = 7n;
        var found = big.indexOf(7n, { valueOf() { return [1, 2, 3].length - 3; } });

        var rab2 = new ArrayBuffer(32, { maxByteLength: 64 });
        var tracking = new BigInt64Array(rab2);
        var seen = tracking.includes(undefined, {
            valueOf() { rab2.resize(8); return 0; }
        });
        var rab3 = new ArrayBuffer(32, { maxByteLength: 64 });
        var absent = new BigInt64Array(rab3).indexOf(undefined, {
            valueOf() { rab3.resize(8); return 0; }
        });
        var bigs = big.join('-') + '/' + big.toLocaleString();
        var bits = new Uint32Array(2);
        bits[0] = 0x7fc00001;
        bits[1] = 0xffc00001;
        var floats = new Float32Array(bits.buffer);
        var nans = [floats.includes(NaN), floats.indexOf(NaN), floats.lastIndexOf(NaN),
            Object.is(floats.at(1), NaN)].join();
        [joined, localized, found, seen, absent, bigs, nans].join('|');
    ";
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        text("1--2--3--4--------|v12,v12,v12,v12|3|true|-1|0-0-0-7/0,0,0,7|true,-1,-1,true")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

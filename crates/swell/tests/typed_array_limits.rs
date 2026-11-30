//! The typed arrays and the host's limits (`story:typed-array-ground`; ECMA-262 23.2,
//! `#sec-typedarray-objects`; `docs/design/host-interface.md`, decisions 2, 6 and 9, and the
//! requirement HOST-232): the memory budget and the allocator refuse the buffer of a typed array
//! with a `RangeError` the script can catch and the agent stays `Alive`; the copy loops of a
//! typed array made from an array-like charge a step per element and the buffer a step per 64
//! bytes. Run also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, agent_with, limits, realm as new_realm};
use support::script::{Outcome, eval_text};
use swell::{AgentState, Termination};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// The template of a script that runs the statement in place of `%` and answers `'RangeError'`
/// when the statement throws one, `'no error'` when it does not, and `'other: ...'` for any
/// other throw.
const TRY_RANGE: &str =
    "try { %; 'no error' } catch (e) { e instanceof RangeError ? 'RangeError' : 'other: ' + e }";

/// `TRY_RANGE` around the statement `statement`.
fn try_range(statement: &str) -> String {
    TRY_RANGE.replace('%', statement)
}

/// The bytes an agent holds after one run of each statement of `statements` in `realm`, a
/// collection and a second run: the reading of what a refusal leaves charged.
fn nothing_stays_charged(
    agent: &mut swell::Agent<support::host::TestHost>,
    realm: &swell::Realm,
    statements: &[String],
) {
    for statement in statements {
        assert_eq!(eval_text(agent, realm, statement), text("RangeError"));
    }
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    for statement in statements {
        assert_eq!(eval_text(agent, realm, statement), text("RangeError"));
    }
    assert_eq!(agent.state(), AgentState::Alive);
    agent.collect().unwrap();
    assert_eq!(agent.heap_bytes().unwrap(), before, "nothing stays charged");
}

/// HOST-232 (`#sec-allocatetypedarraybuffer`, `#sec-createbytedatablock`): `new Uint8Array(n)`,
/// and every typed array constructor given a length, whose byte length is larger than what is
/// left of the memory budget throws a `RangeError` the script catches; uncaught it is the run's
/// `Throw`, never `Terminated(MemoryBudget)`; a byte length no allocator can make
/// (`2 ** 50`, with a memory budget that would allow it) is a `RangeError` too; the agent stays
/// `Alive`, nothing stays charged, and a typed array that fits is made afterwards.
#[test]
fn host_232_a_typed_array_over_the_budget_throws_a_range_error() {
    // 2^31 bytes is far over the 64 MiB of the test limits; Float64Array(2^28) is 2^31 bytes too.
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    let over = [
        try_range("new Uint8Array(2 ** 31)"),
        try_range("new Float64Array(2 ** 28)"),
        try_range("new BigInt64Array(2 ** 28)"),
    ];
    nothing_stays_charged(&mut agent, &realm, &over);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 31)"),
        Outcome::Throw("RangeError".to_string())
    );
    assert_eq!(agent.state(), AgentState::Alive);
    assert_eq!(
        eval_text(&mut agent, &realm, "String(new Uint8Array(16).byteLength)"),
        text("16")
    );

    // With a budget of 2^52 bytes the budget allows 2^50, and the allocator refuses it.
    let mut limits = limits();
    limits.memory_bytes = 1 << 52;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    let refused = [
        try_range("new Uint8Array(2 ** 50)"),
        try_range("new Float32Array(2 ** 48)"),
    ];
    nothing_stays_charged(&mut agent, &realm, &refused);
    assert_eq!(
        eval_text(&mut agent, &realm, "String(new Uint8Array(8).length)"),
        text("8")
    );
}

/// The step unit of the buffer and of the copy loops (`story:typed-array-ground`; one step per
/// 64 bytes for the buffer, one step per element for `InitializeTypedArrayFromElements`,
/// `#sec-initializetypedarrayfromlist`): under a step budget of 2^18, `new Uint8Array(2 ** 22)`
/// is `Normal` and its construction charged 2^16 steps (2^22 / 64, and a handful for the
/// script's own instructions), and `new Uint8Array({ length: 2 ** 22 })` ends in
/// `Terminated(StepBudget)`: the buffer takes 2^16 steps and the copy loop one more per element.
#[test]
fn a_typed_array_built_from_a_long_array_like_ends_in_the_step_budget() {
    const FILL: u64 = (1 << 22) / 64;
    let mut limits = limits();
    limits.steps_per_entry = 1 << 18;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);

    assert_eq!(
        eval_text(&mut agent, &realm, "'' + new Uint8Array(2 ** 22).length"),
        text("4194304")
    );
    // The answer is a String, which `show` reads without an entry of its own: an entry of the
    // agent starts the counter again.
    let steps = agent.last_entry_steps().unwrap();
    assert!(
        (FILL..FILL + 64).contains(&steps),
        "{steps} steps for the buffer of 2^22 bytes, {FILL} expected"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array({ length: 2 ** 22 })"),
        Outcome::Terminated(Termination::StepBudget)
    );
}

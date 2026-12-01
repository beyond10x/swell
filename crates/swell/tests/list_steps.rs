//! Cases of the unit `millions`: the order and the number of steps of a statement list are what
//! they were before the walks of the early errors, the compile step and the resolver took one
//! statement at a time, and a compile refused by a budget leaves the agent at its base.
#![cfg(test)]

use crate::support;

use support::host::limits;
use support::script::{Outcome, run};

/// An agent with `limits`, its realm, and the script `1 + 1` parsed in it, which the memory half
/// of [`refusals`] runs after a refusal.
fn with_next(
    limits: swell::Limits,
) -> (
    swell::Agent<support::host::TestHost>,
    swell::Realm,
    swell::Script,
) {
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    let next = support::script::parse(&mut agent, &realm, "1 + 1");
    (agent, realm, next)
}

/// The scripts of `tests/list_steps` and the least `steps_per_entry` each runs to its end
/// with, as the swell binary built from the base `715be40c` found by bisection of `--steps`
/// (`swell --steps <n> <file>` answers normally from that count and not below it). The count is
/// the steps of the code the compiler emitted: a list compiled in another order, or with an
/// instruction more or less, moves it. `07-for-heads.js` moved with the merge of the wave head
/// `f76a26cc`: 262 at the base, 267 now; the red proxy_shape_traps test of the cost of a for-in
/// on that head reads a changed cost of a for-in too. `04-switch-functions.js` and
/// `06-hoisting.js` moved with the hoisting of block functions in script code (B.3.2.2,
/// `Agent::global_block_functions`): 86 to 89 and 118 to 125. The block spends a step for each
/// top-level function, each `var` name and each block function of the script: 06 has 4 + 2 + 1
/// (+7), 04 has 0 + 1 + 4 (+5). In 04 the hoisted `k` is a property of the global object, so
/// `typeof k` ends one prototype step sooner than the unresolvable name did (-1), and
/// `out.length + typeof k` copies `"2function"` where it copied `"2undefined"`, a step for each
/// code unit (-1): 5 - 2 = +3.
const STEPS: &[(&str, &str, u64)] = &[
    (
        "01-completion-first.js",
        include_str!("list_steps/01-completion-first.js"),
        12,
    ),
    (
        "02-completion-middle.js",
        include_str!("list_steps/02-completion-middle.js"),
        122,
    ),
    (
        "03-labelled-try-finally.js",
        include_str!("list_steps/03-labelled-try-finally.js"),
        115,
    ),
    (
        "04-switch-functions.js",
        include_str!("list_steps/04-switch-functions.js"),
        89,
    ),
    (
        "05-labelled-loops.js",
        include_str!("list_steps/05-labelled-loops.js"),
        167,
    ),
    (
        "06-hoisting.js",
        include_str!("list_steps/06-hoisting.js"),
        125,
    ),
    (
        "07-for-heads.js",
        include_str!("list_steps/07-for-heads.js"),
        267,
    ),
    (
        "08-try-lists.js",
        include_str!("list_steps/08-try-lists.js"),
        57,
    ),
    (
        "09-classes.js",
        include_str!("list_steps/09-classes.js"),
        100,
    ),
    (
        "10-with-strict-tail.js",
        include_str!("list_steps/10-with-strict-tail.js"),
        99,
    ),
    (
        "11-long-flat-list.js",
        include_str!("list_steps/11-long-flat-list.js"),
        358,
    ),
];

/// `count` statements of eight kinds and two BigInt literals (whose conversion is charged in
/// steps by the compile step), and the completion value 7.
fn statements(count: usize) -> String {
    let mut text = String::new();
    for i in 0..count {
        match i % 8 {
            0 => text.push_str("{}\n"),
            1 => text.push_str(";\n"),
            2 => text.push_str(&format!("var v{i};\n")),
            3 => text.push_str(&format!("l{i}: ;\n")),
            4 => text.push_str("{ let a; }\n"),
            5 => text.push_str(&format!("function f{i}() {{ return {i}; }}\n")),
            6 => text.push_str("try {} catch {}\n"),
            _ => text.push_str("for (var k in {}) ;\n"),
        }
    }
    text.push_str("var b1 = 12345678901234567890n, b2 = 98765432109876543210n;\n7;\n");
    text
}

/// A compile refused by the memory budget at every `step` bytes of room until the parse (which
/// compiles) fits, then three rooms that answer, and by the step budget at some counts: after
/// each refusal of the compile the agent holds what it held before the entry once it has
/// collected, and runs the next script.
///
/// What it held is read as `live_bytes()`: a refused compile may have grown an arena or the atom
/// table where the realm left one full, and the arenas keep their capacity
/// (`docs/design/engine.md`, decision 4); a charge the refusal leaves held shows in both
/// readings. The rooms of the compile's refusals are those below the compile's need, which does
/// not move with the realm.
/// The rooms that answer are read: the room of a probe that ran the script
/// (`support::host::realm_room`), which holds the script's globals and the arena the evaluation
/// grew once (by 114,688 bytes at 17 host functions), plus the compile's need, then two more
/// steps. A room between the two is no compile's refusal: the evaluation is refused after the
/// declarations of the script made their globals (`#sec-globaldeclarationinstantiation`), which
/// stay, as in the step half below; the old sweep stepped into that window at 4, 11 and 17 host
/// functions and read the globals as a leak.
///
/// The step half makes its realm bare (`support::host::create_realm`): the padding's entries need
/// steps of their own, and that half holds only the agent's state.
///
/// Every agent of the memory half parses the script `1 + 1` that it runs after a refusal before
/// it parses the statements, and the base and its live reading are read from an agent that did
/// the same and collected: the parse grows an arena once where the realm leaves it full, which
/// the room after a refusal need not hold.
fn refusals(count: usize, step: usize) {
    let source = statements(count);
    let (base, base_live) = {
        let (mut agent, _realm, _next) = with_next(limits());
        agent.collect().unwrap();
        (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap())
    };
    let mut ended = 0;
    let mut need = None;
    for room in (0..4_000_000u64).step_by(step) {
        let mut at = limits();
        at.memory_bytes = base + room;
        let (mut agent, realm, next) = with_next(at);
        match agent
            .parse_script(&realm, swell::Source::Utf8(&source), None)
            .unwrap()
        {
            swell::Parsed::Terminated(swell::Termination::MemoryBudget) => {
                ended += 1;
                agent.collect().unwrap();
                assert_eq!(agent.live_bytes().unwrap(), base_live, "room {room}");
                assert_eq!(agent.state(), swell::AgentState::Alive, "room {room}");
                if room >= 8_192 {
                    // Read as a Number with no allocation (`support::host::number_of`): the
                    // String `describe` makes of it can need a growth of the arena of Strings
                    // that the room does not hold (at 10 host functions).
                    let outcome = agent.evaluate_script(&next).unwrap();
                    assert_eq!(
                        support::host::number_of(&mut agent, &realm, outcome),
                        Ok(2.0),
                        "room {room}"
                    );
                }
            }
            swell::Parsed::Parsed(_) => {
                need = Some(room);
                break;
            }
            other => panic!("room {room}: {other:?}"),
        }
    }
    let need = need.expect("no room let the compile through");
    let held = support::host::realm_room(|agent, realm| {
        assert_eq!(
            support::script::eval_text(agent, realm, &source),
            Outcome::Normal("7".to_string())
        );
    })
    .bytes
    .saturating_sub(base);
    let mut answered = 0;
    for room in (held + need..).step_by(step).take(3) {
        let mut at = limits();
        at.memory_bytes = base + room;
        let mut agent = support::host::agent_with(at).unwrap();
        let realm = support::host::realm(&mut agent);
        assert_eq!(
            support::script::eval_text(&mut agent, &realm, &source),
            Outcome::Normal("7".to_string()),
            "room {room}"
        );
        answered += 1;
    }
    assert!(
        ended > 10 && answered == 3,
        "{ended} ended, {answered} answered"
    );
    let (mut ended, mut answered) = (0, 0);
    // The bytes after a run the step budget ends are not the base's: the part of the script that
    // ran leaves its globals (a count of 0 steps left 1,792 more than a fresh realm at the base
    // `715be40c` and at the head alike), so only the agent's state is held.
    for steps in (0..40u64).chain((40..40_000u64).step_by(37)) {
        let mut at = limits();
        at.steps_per_entry = steps;
        let mut agent = support::host::agent_with(at).unwrap();
        let swell::Outcome::Normal(realm) = agent.create_realm(None, None).unwrap() else {
            panic!("steps {steps}: create_realm did not answer Normal");
        };
        let outcome = support::script::eval_text(&mut agent, &realm, &source);
        match outcome {
            Outcome::Terminated(swell::Termination::StepBudget) => {
                ended += 1;
                agent.collect().unwrap();
                assert_eq!(agent.state(), swell::AgentState::Alive, "steps {steps}");
            }
            Outcome::Normal(_) => answered += 1,
            other => panic!("steps {steps}: {other:?}"),
        }
        if answered > 3 {
            break;
        }
    }
    assert!(
        ended > 20 && answered > 3,
        "{ended} ended, {answered} answered"
    );
}

/// 40 statements, every 2,000 bytes of room (a sample of the rooms; the sweep of the syntax
/// crate's tests refuses every charge of the parse).
#[test]
fn a_refused_compile_leaves_the_agent_at_its_base() {
    refusals(40, 2_000);
}

#[test]
fn step_counts_of_lists_are_the_bases() {
    let mut wrong = Vec::new();
    for (name, source, steps) in STEPS {
        let mut at = limits();
        at.steps_per_entry = *steps;
        let enough = run(at, source);
        if !matches!(enough, Outcome::Normal(_)) {
            wrong.push(format!("{name}: with {steps} steps: {enough:?}"));
            continue;
        }
        let mut below = limits();
        below.steps_per_entry = steps - 1;
        let short = run(below, source);
        if short != Outcome::Terminated(swell::Termination::StepBudget) {
            wrong.push(format!("{name}: with {} steps: {short:?}", steps - 1));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

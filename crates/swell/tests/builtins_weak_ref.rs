//! `WeakRef` (`#sec-weak-ref-objects`), the agent's [[KeptAlive]] list (`#sec-addtokeptobjects`,
//! `#sec-clear-kept-objects`, `html:perform-a-microtask-checkpoint`), the clearing of a target
//! after marking (`#sec-weakref-processing-model`) and `Cx::request_collection`
//! (`story:weak-ref-and-kept-objects`): HOST-89 and HOST-131 by their names, the construction's
//! own AddToKeptObjects, the clearing of an object, a Symbol and a target only a WeakMap's value
//! reaches, a checkpoint that ends in a termination, the charge of the kept list and of a
//! WeakRef's box, and the request for a collection. Run also with the feature
//! `collect-every-safe-point`, where the loops take smaller counts: a collection at every safe
//! point walks the whole realm after each instruction.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, limits, realm};
use support::script::{Outcome, define_function, eval, eval_text};
use swell::{
    Agent, Completion, Cx, HostCall, Limits, Outcome as HostOutcome, Realm, Termination, Value,
};

/// `deref()` calls on one target: 10,000; 40 with the feature `collect-every-safe-point`.
const DEREFS: usize = if cfg!(feature = "collect-every-safe-point") {
    40
} else {
    10_000
};

/// Distinct targets dereferenced with no checkpoint between: 1,000; 20 with the feature.
const DISTINCT_TARGETS: usize = if cfg!(feature = "collect-every-safe-point") {
    20
} else {
    1_000
};

/// WeakRefs made at once by the test of the box's charge: 100; 12 with the feature.
const WEAK_REFS: usize = if cfg!(feature = "collect-every-safe-point") {
    12
} else {
    100
};

/// The steps per entry of the test of the checkpoint a termination ends: a loop that never
/// ends spends them: 5,000; 400 with the feature.
const STEPS: u64 = if cfg!(feature = "collect-every-safe-point") {
    400
} else {
    5_000
};

/// The bytes above the realm's reading the budget of the loop of `new WeakRef({})` allows: 256
/// KiB; 8 KiB with the feature.
const BUDGET_ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    8 * 1024
} else {
    256 * 1024
};

/// The host function `gcNow`: asks for a collection (`Cx::request_collection`), the way the
/// test262 host's `$262.gc` does.
fn gc_now(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

/// A fresh agent with `limits`, a realm and the global function `gcNow`.
fn world(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    define_function(&mut agent, &realm, "gcNow", 0, gc_now, false);
    (agent, realm)
}

/// The script `source` answers the text `expected` (a Boolean as `true`, a Number as its text).
fn says(agent: &mut Agent<TestHost>, realm: &Realm, source: &str, expected: &str) {
    assert_eq!(
        eval_text(agent, realm, source),
        Outcome::Normal(expected.to_string()),
        "{source}"
    );
}

/// The script `source` runs to a normal completion; no text is made for its value.
fn run(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) {
    match eval(agent, realm, source) {
        HostOutcome::Normal(_) => {}
        other => panic!("{source}: {other:?}"),
    }
}

/// A microtask checkpoint that returns normally: ClearKeptObjects ran at its end.
fn checkpoint(agent: &mut Agent<TestHost>) {
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Normal(_) => {}
        other => panic!("the checkpoint answered {other:?}"),
    }
}

/// A collection that answers normally.
fn collect(agent: &mut Agent<TestHost>) {
    match agent.collect().unwrap() {
        HostOutcome::Normal(_) => {}
        other => panic!("the collection answered {other:?}"),
    }
}

/// `heap_bytes()`.
fn bytes(agent: &Agent<TestHost>) -> u64 {
    agent.heap_bytes().unwrap()
}

/// HOST-131: a target `deref()` returned survives every `collect` until the next checkpoint
/// returns. The WeakRef's target is made, the checkpoint that follows clears the kept list, the
/// only reference is dropped after a `deref()`, and three collections leave the target; the
/// checkpoint, and then the first collection, frees it.
#[test]
fn host_131_a_dereferenced_target_survives_every_collect_until_a_checkpoint_returns() {
    let (mut agent, realm) = world(limits());
    says(
        &mut agent,
        &realm,
        "var t = {}, wr = new WeakRef(t); 0",
        "0",
    );
    checkpoint(&mut agent);
    says(
        &mut agent,
        &realm,
        "wr.deref() === t; t = undefined; 0",
        "0",
    );
    for _ in 0..3 {
        collect(&mut agent);
    }
    says(&mut agent, &realm, "wr.deref() !== undefined", "true");
    checkpoint(&mut agent);
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() === undefined", "true");
}

/// HOST-89: a target `deref()` returned in a promise job survives `collect` until the
/// checkpoint that ran the job returns. The job reads `deref()`, drops the only references to
/// two targets (the one it read and one it did not) and asks for a collection, which runs at the
/// next safe point inside the job: after it, still inside the job, the target it read is alive
/// and the other is gone; the first `collect()` after the checkpoint frees the first. (A script
/// run after the checkpoint is not asked about the first: with collect-every-safe-point it
/// collects before its first instruction, with the kept list already cleared.)
#[test]
fn host_89_a_target_dereferenced_in_a_job_survives_until_that_checkpoint_returns() {
    let (mut agent, realm) = world(limits());
    says(
        &mut agent,
        &realm,
        "var t = {}, u = {}, seen = null, after = null, wr = new WeakRef(t), \
         wu = new WeakRef(u); 0",
        "0",
    );
    checkpoint(&mut agent);
    says(
        &mut agent,
        &realm,
        "Promise.resolve().then(function () { \
           seen = wr.deref() === t; t = undefined; u = undefined; gcNow(); \
           after = [wr.deref() !== undefined, wu.deref() === undefined].join(); \
         }); 0",
        "0",
    );
    checkpoint(&mut agent);
    says(
        &mut agent,
        &realm,
        "[seen, after].join(';')",
        "\"true;true,true\"",
    );
    checkpoint(&mut agent);
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() === undefined", "true");
}

/// AddToKeptObjects at the construction (`#sec-weak-ref-constructor`, step 4), which HOST-131
/// does not name: a target nothing else reaches survives collections made before the first
/// checkpoint, and is freed by the first collection after it.
#[test]
fn a_construction_keeps_its_target_until_a_checkpoint() {
    let (mut agent, realm) = world(limits());
    says(&mut agent, &realm, "var wr = new WeakRef({}); 0", "0");
    collect(&mut agent);
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() !== undefined", "true");
    checkpoint(&mut agent);
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() === undefined", "true");
}

/// The clearing after marking: an object, a Symbol made by `Symbol("t")` and a target only the
/// value of a WeakMap entry reaches, whose key was dropped, are cleared and `deref()` answers
/// `undefined`; an object and a Symbol that stay reachable are answered.
#[test]
fn a_target_nothing_reaches_is_cleared_and_deref_answers_undefined() {
    let (mut agent, realm) = world(limits());
    says(
        &mut agent,
        &realm,
        "var k = {}, wm = new WeakMap(), inner = {}, live = {}, sy = Symbol('s'); \
         wm.set(k, inner); \
         var wo = new WeakRef({}), ws = new WeakRef(Symbol('t')), wi = new WeakRef(inner), \
             wl = new WeakRef(live), wsy = new WeakRef(sy); \
         inner = undefined; 0",
        "0",
    );
    checkpoint(&mut agent);
    says(&mut agent, &realm, "k = undefined; 0", "0");
    collect(&mut agent);
    says(
        &mut agent,
        &realm,
        "[wo.deref() === undefined, ws.deref() === undefined, wi.deref() === undefined, \
          wl.deref() === live, wsy.deref() === sy, typeof wm].join()",
        "\"true,true,true,true,true,object\"",
    );
}

/// ClearKeptObjects runs at the normal return of a checkpoint only: one that ends in
/// `Terminated(StepBudget)` leaves the kept list, so the target survives; the next checkpoint
/// that returns clears it.
#[test]
fn a_termination_leaves_the_kept_list_and_the_next_checkpoint_clears_it() {
    let (mut agent, realm) = world(Limits {
        steps_per_entry: STEPS,
        ..limits()
    });
    says(
        &mut agent,
        &realm,
        "var t = {}, wr = new WeakRef(t); t = undefined; \
         Promise.resolve().then(function () { for (;;) {} }); 0",
        "0",
    );
    match agent.perform_microtask_checkpoint().unwrap() {
        HostOutcome::Terminated(Termination::StepBudget) => {}
        other => panic!("the checkpoint answered {other:?}"),
    }
    collect(&mut agent);
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() !== undefined", "true");
    checkpoint(&mut agent);
    collect(&mut agent);
    says(&mut agent, &realm, "wr.deref() === undefined", "true");
}

/// The kept list holds a target once and is charged by its room: `deref()` spends one step per
/// call, a target already in the list included; `DEREFS` calls on one target leave `heap_bytes()`
/// where one call left it, above what it was before; `DISTINCT_TARGETS` distinct targets raise
/// it further, and a checkpoint with a collection gives all of it back; with `memory_bytes` low,
/// a loop of `new WeakRef({})` ends in `Terminated(MemoryBudget)`, as the specification's list
/// makes it.
#[test]
fn the_kept_list_holds_a_target_once_and_is_charged_by_its_room() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        &format!(
            "var a = [], refs = [], one = {{}}, ro = new WeakRef(one), i = 0, o; \
             for (; i < {DISTINCT_TARGETS}; i++) {{ o = {{}}; a.push(o); refs.push(new WeakRef(o)); }} \
             o = undefined; 0"
        ),
    );
    checkpoint(&mut agent);
    // The step of AddToKeptObjects: `deref()` costs what `valueOf()` costs, whose one step is the
    // ToObject of its this value; a deref without the step of the list would cost one less.
    let steps = |agent: &mut Agent<TestHost>, source: &str| {
        run(agent, &realm, source);
        agent.last_entry_steps().unwrap()
    };
    let derefed = steps(&mut agent, "ro.deref(); 0");
    let valued = steps(&mut agent, "ro.valueOf(); 0");
    assert_eq!(derefed, valued, "one step for AddToKeptObjects");
    let again = steps(&mut agent, "ro.deref(); 0");
    assert_eq!(
        again, derefed,
        "a target already in the list is charged the step too"
    );
    checkpoint(&mut agent);
    collect(&mut agent);
    let base = bytes(&agent);
    run(&mut agent, &realm, "ro.deref(); 0");
    collect(&mut agent);
    let once = bytes(&agent);
    assert!(
        once > base,
        "the room of the list is charged: {once} after {base}"
    );
    run(
        &mut agent,
        &realm,
        &format!("for (i = 0; i < {DEREFS}; i++) ro.deref(); 0"),
    );
    collect(&mut agent);
    assert_eq!(bytes(&agent), once, "{DEREFS} calls on one target");
    run(
        &mut agent,
        &realm,
        &format!("for (i = 0; i < {DISTINCT_TARGETS}; i++) refs[i].deref(); 0"),
    );
    collect(&mut agent);
    let distinct = bytes(&agent);
    assert!(
        distinct > once,
        "{DISTINCT_TARGETS} distinct targets: {distinct} after {once}"
    );
    checkpoint(&mut agent);
    collect(&mut agent);
    assert_eq!(bytes(&agent), base, "the checkpoint gives the room back");

    let probe = {
        let (agent, _realm) = world(limits());
        bytes(&agent)
    };
    let (mut agent, realm) = world(Limits {
        memory_bytes: probe + BUDGET_ROOM,
        ..limits()
    });
    match eval(&mut agent, &realm, "for (;;) new WeakRef({});") {
        HostOutcome::Terminated(Termination::MemoryBudget) => {}
        other => panic!("the loop answered {other:?}"),
    }
}

/// A WeakRef's box is charged with its object and credited by the sweep that frees it:
/// `WEAK_REFS` WeakRefs made into slots a collection freed raise `heap_bytes()` above what
/// `WEAK_REFS` plain objects raise it, by a whole number of bytes for each, and dropping them
/// and collecting gives it back to the byte.
#[test]
fn a_weak_ref_charges_its_record_and_its_sweep_credits_it() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        &format!(
            "var keep = [], t = {{}}, i = 0; \
             for (; i < {WEAK_REFS}; i++) keep.push(new WeakRef(t)); 0"
        ),
    );
    checkpoint(&mut agent);
    let each = |agent: &mut Agent<TestHost>, value: &str| {
        run(
            agent,
            &realm,
            &format!("for (i = 0; i < {WEAK_REFS}; i++) keep[i] = {value}; 0"),
        );
        checkpoint(agent);
        collect(agent);
        bytes(agent)
    };
    each(&mut agent, "undefined");
    let base = bytes(&agent);
    let objects = each(&mut agent, "{}");
    each(&mut agent, "undefined");
    assert_eq!(bytes(&agent), base, "the plain objects are credited");
    let refs = each(&mut agent, "new WeakRef(t)");
    assert!(
        refs > objects,
        "the box is charged: {refs} against {objects}"
    );
    assert_eq!(
        (refs - objects) % (WEAK_REFS as u64),
        0,
        "a whole number of bytes for each"
    );
    each(&mut agent, "undefined");
    assert_eq!(bytes(&agent), base, "the sweep credits the boxes");
}

/// `Cx::request_collection` asks for a collection at the next safe point: after `gcNow()` the
/// very next instruction finds the only reference's target gone; asked for in a `with_cx`
/// closure, where no safe point follows, it runs at the end of the entry, which shows as
/// `heap_bytes()` read when the call returns (a String the closure made is gone), and an entry
/// that asks for none leaves its garbage.
#[test]
fn gc_asks_for_a_collection_at_the_next_safe_point() {
    let (mut agent, realm) = world(limits());
    says(
        &mut agent,
        &realm,
        "var u = {}, wu = new WeakRef(u); 0",
        "0",
    );
    checkpoint(&mut agent);
    says(
        &mut agent,
        &realm,
        "u = undefined; gcNow(); wu.deref() === undefined",
        "true",
    );
    let garbage = |cx: &mut Cx<'_, TestHost>| {
        cx.new_string("a String made inside the call and dropped")
            .unwrap();
    };
    agent.with_cx(&realm, garbage).unwrap();
    collect(&mut agent);
    let base = bytes(&agent);
    agent.with_cx(&realm, garbage).unwrap();
    assert!(
        bytes(&agent) > base,
        "an entry that asks for no collection leaves its garbage"
    );
    collect(&mut agent);
    assert_eq!(bytes(&agent), base);
    agent
        .with_cx(&realm, |cx| {
            garbage(cx);
            cx.request_collection();
        })
        .unwrap();
    assert_eq!(
        bytes(&agent),
        base,
        "the collection ran by the end of the entry"
    );
}

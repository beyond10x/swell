//! `FinalizationRegistry` (ECMA-262 26.2, `#sec-finalization-registry-objects`), the clearing of
//! a cell's target after marking (`#sec-weakref-execution`), the cleanup hook a collection
//! calls (`#sec-host-cleanup-finalization-registry`, HOST-130), the `Job` token that carries the
//! registry and `Agent::run_job` with CleanupFinalizationRegistry (`#sec-cleanup-finalization-registry`,
//! HOST-87), and the determinism of the hook calls of a script that makes garbage (HOST-134)
//! (`story:finalization-registry-and-cleanup-jobs`). The host of the tests keeps every `Job` the
//! hook gives it and records each call. Run also with the feature `collect-every-safe-point`,
//! where every safe point collects: the loops take smaller counts, and a test that reads the
//! calls of the hook names the mode it asserts.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent, agent_with, limits, realm};
use support::script::{Outcome, eval, eval_text};
use support::scripted::{Hooks, Scripted};
use swell::{
    Agent, HostError, JobKind, Limits, Outcome as HostOutcome, Realm, Script, Termination, Value,
};

/// The hook the engine calls for a collection that emptied a cell, as `TestHost` records it.
const HOOK: &str = "host_enqueue_finalization_registry_cleanup_job";

/// Whether the feature `collect-every-safe-point` is on.
fn collect_mode() -> bool {
    cfg!(feature = "collect-every-safe-point")
}

/// The objects the script of the determinism test drops: 2,000 in the default mode, 20 with
/// `collect-every-safe-point`, where every safe point walks the whole realm.
const GARBAGE_OBJECTS: usize = if cfg!(feature = "collect-every-safe-point") {
    20
} else {
    2_000
};

/// The cells of the tests of the charges that read a rise or a fall of `heap_bytes()`: 64 in the
/// default mode, 16 with `collect-every-safe-point`.
const CELLS: u64 = if cfg!(feature = "collect-every-safe-point") {
    16
} else {
    64
};

/// The calls of `register` of the test of the charges: 1,000 in the default mode, 50 with
/// `collect-every-safe-point`.
const REGISTRATIONS: usize = if cfg!(feature = "collect-every-safe-point") {
    50
} else {
    1_000
};

/// An agent with the test host and a realm, settled: a collection has run and the host holds no
/// job and recorded no call.
fn settled() -> (Agent<TestHost>, Realm) {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    collect(&mut agent);
    forget(&mut agent);
    (agent, realm)
}

/// A full collection, which must answer `Normal`.
fn collect(agent: &mut Agent<TestHost>) {
    assert!(matches!(agent.collect().unwrap(), HostOutcome::Normal(_)));
}

/// Drop the jobs the host holds and the calls it recorded.
fn forget(agent: &mut Agent<TestHost>) {
    let host = agent.host_mut();
    host.jobs.clear();
    host.calls.clear();
}

/// How many times the hook was called.
fn hook_calls(agent: &Agent<TestHost>) -> usize {
    agent
        .host()
        .calls
        .iter()
        .filter(|call| *call == HOOK)
        .count()
}

/// The jobs the host holds, which it no longer holds after this.
fn take_jobs(agent: &mut Agent<TestHost>) -> Vec<swell::Job> {
    std::mem::take(&mut agent.host_mut().jobs)
}

/// The text `source` answers, a String without its quotes; the script must complete normally.
fn text(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> String {
    match eval_text(agent, realm, source) {
        Outcome::Normal(text) => text.trim_matches('"').to_string(),
        other => panic!("{source}: {other:?}"),
    }
}

/// Run `source`, which must complete normally.
fn run(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) {
    text(agent, realm, source);
}

/// The steps the one entry of the script `source` spent; it must complete normally.
fn steps_of(agent: &mut Agent<TestHost>, realm: &Realm, source: &str) -> u64 {
    let script = support::script::parse(agent, realm, source);
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Normal(_)),
        "{source}: {outcome:?}"
    );
    agent.last_entry_steps().unwrap()
}

/// Run the job `job`, which must answer `Normal`.
fn run_normal(agent: &mut Agent<TestHost>, job: swell::Job) {
    assert_eq!(
        job.kind(),
        JobKind::FinalizationRegistryCleanup,
        "the kind of the job"
    );
    let outcome = agent.run_job(job).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(())), "{outcome:?}");
}

/// The cleanup callback of the registries of most tests: it appends its argument to `log`, and
/// a registry with the cleanup of `h === 2` throws it (the test of HOST-87).
const PRELUDE: &str = "var log = []; function cb(h) { log.push(h); }";

/// `log` as the callback wrote it, and the log emptied.
fn drain_log(agent: &mut Agent<TestHost>, realm: &Realm) -> String {
    text(agent, realm, "log.splice(0).join()")
}

/// HOST-130: after `collect` freed targets registered in two registries (three targets in the
/// first, one in the second), the hook was called once for each, with one `Job` of kind
/// `FinalizationRegistryCleanup` each; a second `collect` calls it no more; a registry whose
/// cells were not emptied (its target is held) gets no call: no job of it ever logs its held
/// value. With a collection at every safe point the hook is called for a registry in every
/// collection that emptied one of its cells, so the test asserts, in that mode, that each
/// registry got a call, that each call has a job, and that the calls of the explicit `collect`
/// that follows are none. The rest of the requirement is read in a registry of its own: the hook
/// is called at most once for a registry in a collection and not while the host holds a job of
/// it (a new target that died calls nothing); a job the host dropped leaves its cells, and the
/// next collection that finds the registry reachable and no job of it held calls the hook once,
/// whether or not it freed a target.
#[test]
fn host_130_collect_calls_the_cleanup_hook_once_per_registry_in_that_collection() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var r1 = new FinalizationRegistry(cb), r2 = new FinalizationRegistry(cb);\n\
         var r3 = new FinalizationRegistry(cb), kept = {};\n\
         r3.register(kept, 'k');\n\
         (function () {\n\
           r1.register({}, 'a'); r1.register({}, 'b'); r1.register({}, 'c');\n\
           r2.register({}, 'd');\n\
         })();",
    );
    if !collect_mode() {
        assert_eq!(hook_calls(&agent), 0, "no collection ran yet");
    }
    collect(&mut agent);
    let called = hook_calls(&agent);
    if collect_mode() {
        assert!(
            called >= 2,
            "the mode with a collection at every safe point: {called} calls"
        );
    } else {
        assert_eq!(called, 2, "one call per registry that lost a cell");
    }
    assert_eq!(agent.host().jobs.len(), called, "one job per call");
    collect(&mut agent);
    assert_eq!(hook_calls(&agent), called, "a second collect calls no hook");
    let jobs = take_jobs(&mut agent);
    let mut segments = Vec::new();
    for job in jobs {
        run_normal(&mut agent, job);
        segments.push(drain_log(&mut agent, &realm));
    }
    segments.retain(|segment| !segment.is_empty());
    segments.sort_by_key(|segment| segment.len());
    if collect_mode() {
        let mut held: Vec<&str> = segments.iter().flat_map(|s| s.split(',')).collect();
        held.sort_unstable();
        assert_eq!(held, ["a", "b", "c", "d"], "each emptied cell once");
    } else {
        assert_eq!(
            segments,
            ["d", "a,b,c"],
            "one job per registry, in registration order"
        );
    }
    assert_eq!(text(&mut agent, &realm, "log.length"), "0");

    // The second and third parts of the requirement, in a registry of its own: while the host
    // holds the job of a registry, a collection that frees a new target of it calls no hook;
    // a job the host dropped leaves its cells, and the next collection that finds the registry
    // reachable and no job of it held calls the hook once, though it freed nothing.
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'e'); })();",
    );
    collect(&mut agent);
    assert_eq!(
        agent.host().jobs.len(),
        1,
        "the host holds one job of the registry"
    );
    let held_calls = hook_calls(&agent);
    run(
        &mut agent,
        &realm,
        "(function () { fr.register({}, 'f'); })();",
    );
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(
        hook_calls(&agent),
        held_calls,
        "no call while the host holds a job and a new target died"
    );
    assert_eq!(agent.host().jobs.len(), 1, "still the one job");
    drop(take_jobs(&mut agent));
    let dropped_calls = hook_calls(&agent);
    collect(&mut agent);
    if collect_mode() {
        assert!(hook_calls(&agent) > dropped_calls, "offered again");
    } else {
        assert_eq!(
            hook_calls(&agent),
            dropped_calls + 1,
            "once again after a dropped job, at a collection that freed nothing"
        );
    }
    assert_eq!(
        agent.host().jobs.len(),
        1,
        "one job for the cells the dropped one left"
    );
    collect(&mut agent);
    assert_eq!(agent.host().jobs.len(), 1, "no second job while it is held");
    for job in take_jobs(&mut agent) {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "e,f", "every cell, once");
}

/// HOST-87: three emptied cells, a callback that throws its argument when it is 2: `run_job`
/// of the first job answers `Throw` with that value after the callbacks of 1 and 2, the third
/// cell is not called; a later collection that empties a fourth cell gives a job whose run
/// calls the callback for 3 and 4.
#[test]
fn host_87_run_job_of_a_throwing_callback_answers_throw_and_the_other_cells_stay() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var log = [];\n\
         var fr = new FinalizationRegistry(function (h) { log.push(h); if (h === 2) throw h; });\n\
         (function () { fr.register({}, 1); fr.register({}, 2); fr.register({}, 3); })();",
    );
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty(), "the hook gave a job");
    let first = jobs.remove(0);
    assert_eq!(first.kind(), JobKind::FinalizationRegistryCleanup);
    let HostOutcome::Throw(thrown) = agent.run_job(first).unwrap() else {
        panic!("the job of a throwing callback did not answer Throw");
    };
    let value = agent
        .with_cx(&realm, |cx| cx.get(&thrown).unwrap())
        .unwrap();
    assert_eq!(value, Value::Number(2.0), "the thrown value");
    assert_eq!(
        drain_log(&mut agent, &realm),
        "1,2",
        "the third cell was not called"
    );
    run(
        &mut agent,
        &realm,
        "(function () { fr.register({}, 4); })();",
    );
    collect(&mut agent);
    jobs.append(&mut take_jobs(&mut agent));
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(
        drain_log(&mut agent, &realm),
        "3,4",
        "the cells that stayed, then the new one"
    );
}

/// One agent of the determinism test, with what it wrote.
struct Run {
    agent: Agent<TestHost>,
    realm: Realm,
    transcript: Vec<String>,
}

/// The objects one chunk of the script of the determinism test makes: 20 in the default mode, 10
/// with `collect-every-safe-point`.
const CHUNK: usize = if cfg!(feature = "collect-every-safe-point") {
    10
} else {
    20
};

/// One chunk of the script of `run`, a collection, and the jobs the hook gave, each run: the
/// hook calls so far, each job's answer and what the callbacks wrote go into the transcript.
fn drive(side: &mut Run, chunk: usize) {
    let source = format!(
        "for (var i = 0; i < {CHUNK}; i++) {{ var o = {{}}; r1.register(o, i); r2.register(o, -i); }}\n\
         o = null;"
    );
    run(&mut side.agent, &side.realm, &source);
    collect(&mut side.agent);
    let jobs = take_jobs(&mut side.agent);
    let calls = hook_calls(&side.agent);
    side.transcript
        .push(format!("chunk {chunk}: {calls} calls, {} jobs", jobs.len()));
    for job in jobs {
        let kind = job.kind();
        let outcome = side.agent.run_job(job).unwrap();
        side.transcript.push(format!(
            "  {kind:?} {}",
            matches!(outcome, HostOutcome::Normal(()))
        ));
    }
    let written = drain_log(&mut side.agent, &side.realm);
    side.transcript.push(format!("  log {written}"));
}

/// HOST-134: a script that makes `GARBAGE_OBJECTS` objects, registers each in two registries
/// and drops it, run by two agents with the same limits and seeds in one process, their chunks
/// interleaved, makes the same hook calls and the callbacks write the same held values, byte
/// for byte; the transcript is not empty and holds calls.
#[test]
fn host_134_the_hook_calls_of_a_garbage_script_are_the_same_in_two_runs() {
    let mut runs: Vec<Run> = (0..2)
        .map(|_| {
            let (mut agent, realm) = settled();
            run(&mut agent, &realm, PRELUDE);
            run(
                &mut agent,
                &realm,
                "var r1 = new FinalizationRegistry(cb), r2 = new FinalizationRegistry(cb), o;",
            );
            Run {
                agent,
                realm,
                transcript: Vec::new(),
            }
        })
        .collect();
    for chunk in 0..GARBAGE_OBJECTS / CHUNK {
        for run in &mut runs {
            drive(run, chunk);
        }
    }
    let [first, second] = &runs[..] else {
        panic!("two runs");
    };
    assert!(
        first
            .transcript
            .iter()
            .any(|line| line.starts_with("chunk ") && !line.contains(": 0 calls")),
        "the transcript holds calls"
    );
    let written: usize = first
        .transcript
        .iter()
        .filter(|line| line.starts_with("  log ") && line.len() > "  log ".len())
        .count();
    assert!(
        written > 0,
        "the callbacks wrote held values: {:?}",
        first.transcript
    );
    assert_eq!(
        first.transcript, second.transcript,
        "the same transcript, byte for byte"
    );
}

/// CleanupFinalizationRegistry (`#sec-cleanup-finalization-registry`): the callback is called
/// once for each emptied cell in registration order, with `undefined` as `this` and the held
/// value as its one argument, and not for a cell whose target lives; a second run of the
/// registry's other jobs calls nothing.
#[test]
fn run_job_calls_the_callback_once_per_emptied_cell_in_registration_order() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var log = [], live = {};\n\
         var fr = new FinalizationRegistry(function (h) {\n\
           'use strict'; log.push(typeof this + ':' + arguments.length + ':' + h);\n\
         });\n\
         (function () {\n\
           fr.register({}, 'a'); fr.register(live, 'live'); fr.register({}, 'b'); fr.register({}, 'c');\n\
         })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty());
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(
        drain_log(&mut agent, &realm),
        "undefined:1:a,undefined:1:b,undefined:1:c",
        "once for each emptied cell, in registration order, not for the live one"
    );
}

/// `unregister` (`#sec-finalization-registry.prototype.unregister`): it removes every cell of
/// a token, answers whether it removed one (an object token and a Symbol token), and a later
/// collection of those cells' targets calls no hook and no job logs.
#[test]
fn unregister_removes_every_cell_of_a_token_and_a_later_collection_calls_no_hook() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    let answer = text(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb), tok = {}, sym = Symbol('t');\n\
         (function () { fr.register({}, 1, tok); fr.register({}, 2, tok); fr.register({}, 3, sym); })();\n\
         [fr.unregister(tok), fr.unregister(tok), fr.unregister(sym), fr.unregister(sym),\n\
          fr.unregister({})].join();",
    );
    assert_eq!(answer, "true,false,true,false,false");
    let before = hook_calls(&agent);
    if !collect_mode() {
        assert_eq!(before, 0, "no collection ran before the cells were removed");
    }
    collect(&mut agent);
    assert_eq!(
        hook_calls(&agent),
        before,
        "a later collection calls no hook"
    );
    for job in take_jobs(&mut agent) {
        run_normal(&mut agent, job);
    }
    assert_eq!(
        drain_log(&mut agent, &realm),
        "",
        "no callback was called for a removed cell"
    );
}

/// The charges of the cells of a registry: a registry nothing reaches (made and dropped inside
/// a function) is freed with its cells, calls no hook and gets no job, and `heap_bytes()` falls
/// by what it charged: the cells of the one the host holds are charged at least a `Job` each.
#[test]
fn a_registry_nothing_reaches_calls_nothing_and_is_freed() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    let script = format!(
        "(function () {{\n\
           var fr = new FinalizationRegistry(cb), keep = [];\n\
           for (var i = 0; i < {CELLS}; i++) {{ var t = {{}}; keep.push(t); fr.register(t, i); }}\n\
           return [fr, keep];\n\
         }})();"
    );
    // The first run makes what the script makes once (atoms, shapes, a realm's lazy parts), at
    // whatever size the realm has; the readings below compare runs after it.
    run(&mut agent, &realm, &script);
    collect(&mut agent);
    forget(&mut agent);
    let before = {
        collect(&mut agent);
        agent.heap_bytes().unwrap()
    };
    let HostOutcome::Normal(held) = eval(&mut agent, &realm, &script) else {
        panic!("the script did not complete normally");
    };
    collect(&mut agent);
    assert_eq!(
        hook_calls(&agent),
        0,
        "every target of the held registry lives"
    );
    let with_registry = agent.heap_bytes().unwrap();
    drop(held);
    forget(&mut agent);
    collect(&mut agent);
    let freed = agent.heap_bytes().unwrap();
    println!(
        "heap_bytes(): {before} before, {with_registry} with the registry held, {freed} after it \
         was dropped and collect()"
    );
    assert_eq!(
        hook_calls(&agent),
        0,
        "a registry nothing reaches calls no hook"
    );
    assert!(agent.host().jobs.is_empty(), "and gets no job");
    assert!(freed <= before, "{freed} after, {before} before");
    let job = u64::try_from(size_of::<swell::Job>()).unwrap();
    assert!(
        with_registry - freed >= CELLS * job,
        "the registry's {CELLS} cells were charged {} bytes, a Job is {job}",
        with_registry - freed
    );
    run(
        &mut agent,
        &realm,
        &format!(
            "(function () {{\n\
               var fr = new FinalizationRegistry(cb);\n\
               for (var i = 0; i < {CELLS}; i++) fr.register({{}}, i);\n\
             }})();"
        ),
    );
    collect(&mut agent);
    if !collect_mode() {
        assert_eq!(
            hook_calls(&agent),
            0,
            "a registry nothing reaches is swept and calls no hook"
        );
        assert!(agent.host().jobs.is_empty(), "and gets no job");
    }
    assert_eq!(drain_log(&mut agent, &realm), "");
}

/// A held value that reaches its target keeps the target (`#sec-finalization-registry.prototype.register`,
/// the note on cells: the held value is live while the cell is): no hook call, and the cell
/// stays, so `unregister` of its token answers `true`.
#[test]
fn a_held_value_that_reaches_its_target_keeps_the_target() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb), tok = {};\n\
         (function () { var t = {}; fr.register(t, { held: t }, tok); })();",
    );
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(
        hook_calls(&agent),
        0,
        "the target is reachable through the held value"
    );
    assert!(agent.host().jobs.is_empty());
    assert_eq!(
        text(&mut agent, &realm, "String(fr.unregister(tok))"),
        "true",
        "the cell stayed"
    );
}

/// A job holds its registry (`docs/design/host-interface.md`, section 11): the script drops its
/// only reference to the registry and `collect()` runs, and the job still calls the callback;
/// a job the host drops unrun leaves its cell for a later job, which calls the callback for
/// both held values.
#[test]
fn a_job_keeps_its_registry_alive_and_a_dropped_job_leaves_the_cell_for_a_later_job() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'one'); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty());
    run(&mut agent, &realm, "fr = null;");
    collect(&mut agent);
    collect(&mut agent);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(
        drain_log(&mut agent, &realm),
        "one",
        "the registry outlived the script's reference"
    );

    run(
        &mut agent,
        &realm,
        "var fr2 = new FinalizationRegistry(cb);\n\
         (function () { fr2.register({}, 'a'); })();",
    );
    collect(&mut agent);
    assert!(!agent.host().jobs.is_empty());
    forget(&mut agent);
    run(
        &mut agent,
        &realm,
        "(function () { fr2.register({}, 'b'); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty());
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(
        drain_log(&mut agent, &realm),
        "a,b",
        "the cell of the dropped job stayed"
    );
}

/// What a registry takes besides its job and the root slot of it (160 bytes measured per registry
/// without them, 264 with): a Job and this floor lie between the two.
const RESERVE_FLOOR: u64 = 160;

/// The room of the test of the charges: the bytes above the agent's reading before its loop.
const ROOM: u64 = if cfg!(feature = "collect-every-safe-point") {
    16 << 10
} else {
    64 << 10
};

/// The script of the test of the charges that makes a registry in a function's scope and
/// `n` cells of one target, each with an Array of 8 elements as its held value (so that a room of
/// 16 KiB is used up by 50 calls): the loop makes no garbage, and nothing
/// reaches the registry once the function ends.
fn local_fill(n: usize) -> String {
    format!(
        "(function () {{ var fr = new FinalizationRegistry(function () {{}}), o = {{}};\n\
         for (var i = 0; i < {n}; i++) fr.register(o, [i, i, i, i, i, i, i, i]); }})();"
    )
}

/// An agent with `limits` after the warm run of the test of the charges, the script of the loop
/// parsed in it, and its reading: a script of the same shape as the loop with two cells, the loop's
/// script parsed (its bytes are part of the reading), then two collections.
fn warmed(limits: Limits) -> (Agent<TestHost>, Realm, Script, u64) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    run(&mut agent, &realm, &local_fill(2));
    let script = support::script::parse(&mut agent, &realm, &local_fill(REGISTRATIONS));
    collect(&mut agent);
    collect(&mut agent);
    let reading = agent.heap_bytes().unwrap();
    (agent, realm, script, reading)
}

/// Memory (`docs/design/engine.md`, "Memory budget"): a loop of `REGISTRATIONS` calls of
/// `register` in an agent whose budget is its reading plus `ROOM` ends in
/// `Terminated(MemoryBudget)`, not a panic, since each cell is charged with the `Job` and the
/// root slot of its cleanup before it is made; once the registry is dropped and `collect()` ran
/// twice, `live_bytes()` reads what it read before the registry. The same cells in an agent with
/// a large budget raise `heap_bytes()` by at least a `Job` each.
#[test]
fn cells_and_jobs_are_charged_before_they_are_made_and_credited_when_freed() {
    let job = u64::try_from(size_of::<swell::Job>()).unwrap();

    // A registry the host holds (a global) with `CELLS` more cells: heap_bytes() rises by at
    // least a Job for each.
    let (mut probe, probe_realm, _, _) = warmed(limits());
    run(
        &mut probe,
        &probe_realm,
        "var held = new FinalizationRegistry(function () {}), target = {};\n\
         held.register(target, 0);",
    );
    collect(&mut probe);
    let before = probe.heap_bytes().unwrap();
    run(
        &mut probe,
        &probe_realm,
        &format!("for (var i = 0; i < {CELLS}; i++) held.register(target, i);"),
    );
    collect(&mut probe);
    let after = probe.heap_bytes().unwrap();
    // Each cell is its own bytes in the list: a target, a held value and a token, with no
    // reserve (the registry's job is charged with the registry, below).
    let each = 40;
    println!(
        "{CELLS} cells raised heap_bytes() by {} bytes",
        after - before
    );
    assert!(
        after - before >= CELLS * each,
        "{CELLS} cells raised heap_bytes() by {} bytes, a cell's own bytes are at least {each} each",
        after - before
    );

    // A registry carries the bytes of the one job it may have at a time, charged with the
    // registry itself: 20 registries in slots of an Array that already holds 20 numbers raise
    // `heap_bytes()` by at least a Job each besides the registry's own record.
    run(
        &mut probe,
        &probe_realm,
        "var regs = [], mk = function () {};\n\
         for (var i = 0; i < 20; i++) regs.push(0);",
    );
    collect(&mut probe);
    let before = probe.heap_bytes().unwrap();
    run(
        &mut probe,
        &probe_realm,
        "for (var i = 0; i < 20; i++) regs[i] = new FinalizationRegistry(mk);",
    );
    collect(&mut probe);
    let after = probe.heap_bytes().unwrap();
    println!(
        "20 registries raised heap_bytes() by {} bytes, a Job is {job}",
        after - before
    );
    assert!(
        after - before >= 20 * (job + RESERVE_FLOOR),
        "20 registries raised heap_bytes() by {} bytes, a Job and the registry's own bytes are \
         {} each",
        after - before,
        job + RESERVE_FLOOR
    );

    // The same loop, without end of registrations above a small budget: Terminated, no panic.
    let (_, _, _, reading) = warmed(limits());
    let mut small = limits();
    small.memory_bytes = reading + ROOM;
    let (mut agent, _realm, script, again) = warmed(small);
    assert_eq!(again, reading, "two agents made alike");
    let base = agent.live_bytes().unwrap();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
        "{REGISTRATIONS} cells above a room of {ROOM} bytes: {outcome:?}"
    );
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(
        agent.live_bytes().unwrap(),
        base,
        "the registry, its cells and their reservations were credited"
    );
    assert!(
        agent.heap_bytes().unwrap() <= reading,
        "heap_bytes() is back within the reading"
    );
}

/// The step charge of the walks over the cells (`story:finalization-registry-and-cleanup-jobs`,
/// "a step per cell"): `unregister` spends one for each cell it visits and a run of a cleanup job
/// one for each cell it looks at, so a registry with `CELLS` more cells costs `CELLS` more steps
/// in each. A walk that charges nothing reads the same steps at both sizes.
#[test]
fn the_walks_over_the_cells_charge_a_step_for_each_cell_they_visit() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        &format!(
            "var held = new FinalizationRegistry(function () {{}}), target = {{}};\n\
             var empty = new FinalizationRegistry(function () {{}});\n\
             for (var i = 0; i <= {CELLS}; i++) held.register(target, i);"
        ),
    );
    let bare = steps_of(&mut agent, &realm, "empty.unregister({});");
    let full = steps_of(&mut agent, &realm, "held.unregister({});");
    assert!(
        full >= bare + CELLS,
        "unregister spent {bare} steps on no cell and {full} on {} cells",
        CELLS + 1
    );
    let cleanup_steps = |agent: &mut Agent<TestHost>, realm: &Realm, live: u64| {
        take_jobs(agent);
        run(
            agent,
            realm,
            &format!(
                "var keep = [], fr = new FinalizationRegistry(function () {{}});\n\
                 for (var i = 0; i < {live}; i++) {{ var o = {{}}; keep.push(o); fr.register(o, i); }}\n\
                 (function () {{ fr.register({{}}, 'gone'); }})();"
            ),
        );
        collect(agent);
        let mut jobs = take_jobs(agent);
        assert!(!jobs.is_empty(), "the registry got a job");
        let job = jobs.remove(0);
        run_normal(agent, job);
        agent.last_entry_steps().unwrap()
    };
    let few = cleanup_steps(&mut agent, &realm, 0);
    let many = cleanup_steps(&mut agent, &realm, CELLS);
    assert!(
        many >= few + CELLS,
        "a cleanup spent {few} steps with one cell and {many} with {} cells",
        CELLS + 1
    );
}

/// `run_job` of a job another agent made answers `Err(ForeignHandle)` and runs nothing; the job
/// is consumed, and the agent that made it, which dropped nothing, still answers.
#[test]
fn run_job_of_a_job_of_another_agent_answers_foreign_handle() {
    let (mut maker, realm) = settled();
    run(&mut maker, &realm, PRELUDE);
    run(
        &mut maker,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'x'); })();",
    );
    collect(&mut maker);
    let mut jobs = take_jobs(&mut maker);
    assert!(!jobs.is_empty());
    let job = jobs.remove(0);
    let (mut other, other_realm) = settled();
    run(&mut other, &other_realm, PRELUDE);
    assert_eq!(other.run_job(job).unwrap_err(), HostError::ForeignHandle);
    assert_eq!(drain_log(&mut other, &other_realm), "");
    assert_eq!(
        drain_log(&mut maker, &realm),
        "",
        "nothing ran in the maker either"
    );
    for job in jobs {
        run_normal(&mut maker, job);
    }
    assert_eq!(text(&mut maker, &realm, "typeof fr"), "object");
}

/// The steps of the one job of a registry with `cells` live cells in front of `cells` emptied
/// ones, whose callback is `function () { n++; }`; the job calls it `cells` times.
fn steps_of_a_job_over(cells: usize) -> u64 {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var n = 0, keep = [], fr = new FinalizationRegistry(function () { n++; });",
    );
    run(
        &mut agent,
        &realm,
        &format!(
            "for (var i = 0; i < {cells}; i++) {{ var o = {{}}; keep.push(o); fr.register(o, i); }}\n\
             (function () {{ for (var i = 0; i < {cells}; i++) fr.register({{}}, i); }})();"
        ),
    );
    collect(&mut agent);
    let mut steps = 0;
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "one job for one registry");
    for job in jobs {
        run_normal(&mut agent, job);
        steps += agent.last_entry_steps().unwrap();
    }
    assert_eq!(text(&mut agent, &realm, "n"), cells.to_string());
    steps
}

/// CleanupFinalizationRegistry spends "a step per cell": with live cells in front of the emptied
/// ones, a job's steps (a count, not a time) stay within a linear bound at `n` and at `10 n`
/// cells of each kind, and the steps of 10x the cells are at most 12x the steps.
#[test]
fn cleanup_steps_are_linear_in_the_cells_with_live_cells_in_front() {
    let n: usize = if collect_mode() { 6 } else { 100 };
    let small = steps_of_a_job_over(n);
    let large = steps_of_a_job_over(10 * n);
    println!("{n} live then {n} emptied cells: {small} steps; 10x: {large} steps");
    for (cells, steps) in [(n, small), (10 * n, large)] {
        let bound = u64::try_from(40 * 2 * cells).unwrap();
        assert!(
            steps <= bound,
            "{cells} live then {cells} emptied cells cost {steps} steps, the linear bound is {bound}"
        );
    }
    assert!(
        large <= 12 * small,
        "10x the cells cost {large} steps after {small}: not linear"
    );
}

/// A registry has at most one job at a time: while the host holds the job of a registry, a
/// collection that empties another cell of it hands the host no second job, and the one job, run
/// after, calls the callback for every emptied cell, in registration order.
#[test]
fn a_registry_has_one_job_while_the_host_holds_one() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'a'); fr.register({}, 'b'); })();",
    );
    collect(&mut agent);
    run(
        &mut agent,
        &realm,
        "(function () { fr.register({}, 'c'); })();",
    );
    collect(&mut agent);
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "one job for the registry");
    assert_eq!(hook_calls(&agent), 1, "one call of the hook");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "a,b,c");
    collect(&mut agent);
    assert!(
        agent.host().jobs.is_empty(),
        "every cell was called: nothing is offered again"
    );
}

/// A job the host dropped unrun leaves its cells emptied and there is no flag left that makes
/// a later collection offer them again.
#[test]
fn cells_of_a_dropped_job_are_offered_again() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'a'); fr.register({}, 'b'); })();",
    );
    collect(&mut agent);
    assert!(!agent.host().jobs.is_empty(), "the first job was made");
    forget(&mut agent);
    collect(&mut agent);
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(
        !jobs.is_empty(),
        "the registry holds two emptied cells and no collection offers them again"
    );
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "a,b");
}

/// HOST-87: after a callback threw, the cells behind stay "for a later cleanup": the host is
/// offered a later job without a further target dying.
#[test]
fn cells_left_by_a_throwing_callback_are_offered_again() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var log = [];\n\
         var fr = new FinalizationRegistry(function (h) { log.push(h); if (h === 'a') throw h; });\n\
         (function () { fr.register({}, 'a'); fr.register({}, 'b'); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty());
    let first = jobs.into_iter().next().unwrap();
    let outcome = agent.run_job(first).unwrap();
    assert!(matches!(outcome, HostOutcome::Throw(_)), "{outcome:?}");
    forget(&mut agent);
    collect(&mut agent);
    collect(&mut agent);
    let again = take_jobs(&mut agent);
    assert!(
        !again.is_empty(),
        "cell 'b' stays emptied and no collection offers it again"
    );
}

/// A token only its cell holds is cleared when it dies, the cell stays with its target, and a new
/// object (the slot may be reused) is no token of that cell.
#[test]
fn a_dead_token_clears_and_no_new_object_unregisters_the_cell() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb), target = {};\n\
         (function () { fr.register(target, 'h', {}); })();",
    );
    collect(&mut agent);
    collect(&mut agent);
    let answer = text(
        &mut agent,
        &realm,
        "var found = 0; for (var i = 0; i < 300; i++) { if (fr.unregister({})) found++; } found",
    );
    assert_eq!(answer, "0");
    collect(&mut agent);
    collect(&mut agent);
    run(&mut agent, &realm, "target = null;");
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "the cell stayed and its target died");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "h");
}

/// The checks of `register` and `unregister` (`#sec-finalization-registry.prototype.register`).
#[test]
fn register_and_unregister_check_their_arguments() {
    let (mut agent, realm) = settled();
    let answer = text(
        &mut agent,
        &realm,
        "function name(f) { try { f(); return 'ok'; } catch (e) { return e.constructor === TypeError ? 'TypeError' : String(e); } }\n\
         var fr = new FinalizationRegistry(function () {}), o = {}, s = Symbol('s');\n\
         [ name(() => fr.register(o, o)), name(() => fr.register(1, 2)),\n\
           name(() => fr.register(Symbol.for('r'), 1)), name(() => fr.register(s, 1, s)),\n\
           name(() => fr.register(o, 1, 5)), name(() => fr.register(o, 1, null)),\n\
           name(() => fr.register(o, 1, undefined)), name(() => fr.register(s, s)),\n\
           name(() => fr.unregister(5)), name(() => fr.unregister(Symbol.for('r'))),\n\
           name(() => fr.unregister(undefined)), String(fr.unregister({})),\n\
           name(() => FinalizationRegistry(function () {})), name(() => new FinalizationRegistry(1)),\n\
           name(() => FinalizationRegistry.prototype.register.call({}, o, 1)),\n\
           name(() => FinalizationRegistry.prototype.unregister.call(new WeakMap(), o)),\n\
           Object.getOwnPropertyNames(FinalizationRegistry.prototype).sort().join(),\n\
           typeof FinalizationRegistry.prototype.cleanupSome,\n\
           String(fr.unregister(s)), String(fr.unregister(s)) ].join('|')",
    );
    assert_eq!(
        answer,
        "TypeError|TypeError|TypeError|ok|TypeError|TypeError|ok|TypeError|TypeError|TypeError|\
         TypeError|false|TypeError|TypeError|TypeError|TypeError|constructor,register,unregister|\
         undefined|true|false"
    );
}

/// A registry that only its own callback's closure reaches is garbage with its cells.
#[test]
fn a_registry_reached_only_by_its_own_callback_is_freed() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "(function () { var fr = new FinalizationRegistry(function () { return fr; });\n\
         fr.register({}, 1); })();",
    );
    collect(&mut agent);
    collect(&mut agent);
    if !collect_mode() {
        assert_eq!(hook_calls(&agent), 0);
        assert!(agent.host().jobs.is_empty());
    }
}

/// A registry that only a held value of another registry reaches is alive: its emptied cell gets
/// a job and the job calls the callback.
#[test]
fn a_registry_reached_by_a_held_value_of_another_gets_its_job() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var live = {}, r2 = new FinalizationRegistry(cb);\n\
         (function () { var r1 = new FinalizationRegistry(cb); r1.register({}, 'x'); r2.register(live, r1); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty(), "r1 is reached by the held value of r2");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "x");
}

/// The registry as its own held value: nothing outside reaches it, it is freed (no job); held in
/// a global it gets a job whose callback is called with the registry itself.
#[test]
fn a_registry_as_its_own_held_value() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "(function () { var fr = new FinalizationRegistry(function () {}); fr.register({}, fr); })();",
    );
    collect(&mut agent);
    collect(&mut agent);
    if !collect_mode() {
        assert_eq!(hook_calls(&agent), 0);
        assert!(agent.host().jobs.is_empty());
    }
    forget(&mut agent);
    run(
        &mut agent,
        &realm,
        "var same = 'no', fr2 = new FinalizationRegistry(function (h) { same = String(h === fr2); });\n\
         (function () { fr2.register({}, fr2); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty());
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(text(&mut agent, &realm, "same"), "true");
}

/// The token is the target, and the held value is the token.
#[test]
fn a_token_that_is_the_target_and_a_held_value_that_is_the_token() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    // The token is the target: unregister before its death removes the cell; after, the cell is
    // emptied, its token cleared, and the callback is called once.
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb), t1 = {};\n\
         fr.register(t1, 'one', t1);\n\
         (function () { var t2 = {}; fr.register(t2, 'two', t2); })();\n\
         var r1 = fr.unregister(t1);",
    );
    assert_eq!(text(&mut agent, &realm, "String(r1)"), "true");
    collect(&mut agent);
    for job in take_jobs(&mut agent) {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "two");
    assert_eq!(
        text(&mut agent, &realm, "String(fr.unregister(t1))"),
        "false"
    );
    // The held value is the token: it keeps the token alive, so the cell is removable until the
    // target dies.
    forget(&mut agent);
    run(
        &mut agent,
        &realm,
        "var fr3 = new FinalizationRegistry(cb), live = {}, tok = {};\n\
         fr3.register(live, tok, tok); tok = null;",
    );
    collect(&mut agent);
    collect(&mut agent);
    assert!(agent.host().jobs.is_empty());
    assert_eq!(
        text(&mut agent, &realm, "var cell = fr3; String(typeof cell)"),
        "object"
    );
}

/// Symbols as targets: a Symbol nothing holds is emptied and its cell called; a well-known Symbol
/// is not; a Symbol token that dies leaves its cell.
#[test]
fn symbol_targets() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register(Symbol('gone'), 'sym'); fr.register(Symbol('t2'), 'tok', Symbol('tk')); })();\n\
         fr.register(Symbol.iterator, 'wk');\n\
         var keepSym = Symbol('kept'); fr.register(keepSym, 'kept', Symbol('tok2'));",
    );
    collect(&mut agent);
    collect(&mut agent);
    for job in take_jobs(&mut agent) {
        run_normal(&mut agent, job);
    }
    let written = drain_log(&mut agent, &realm);
    let mut held: Vec<&str> = written.split(',').collect();
    held.sort_unstable();
    assert_eq!(held, ["sym", "tok"], "{written}");
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "String(fr.unregister(Symbol('tok2'))) + String(fr.unregister(keepSym))"
        ),
        "falsefalse"
    );
}

/// A job run after the host dropped its handle to the realm and the script dropped the registry:
/// the job keeps the registry and the registry keeps its realm.
#[test]
fn a_job_runs_after_the_realm_handle_is_dropped() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(function (h) { throw h; });\n\
         (function () { fr.register({}, 7); })();",
    );
    collect(&mut agent);
    run(&mut agent, &realm, "fr = null;");
    let jobs = take_jobs(&mut agent);
    assert!(!jobs.is_empty());
    drop(realm);
    collect(&mut agent);
    collect(&mut agent);
    for job in jobs {
        let outcome = agent.run_job(job).unwrap();
        assert!(matches!(outcome, HostOutcome::Throw(_)), "{outcome:?}");
    }
}

/// The callback registers and unregisters on its own registry while the loop walks it.
#[test]
fn a_callback_that_changes_its_own_registry() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var log = [], keepNew = {}, tA = {}, tB = {}, tC = {}, tN = {};\n\
         var fr = new FinalizationRegistry(function (h) {\n\
           log.push(h);\n\
           if (h === 'a') {\n\
             log.push('unB:' + fr.unregister(tB)); log.push('unA:' + fr.unregister(tA));\n\
             fr.register(keepNew, 'new', tN);\n\
           }\n\
         });\n\
         (function () { fr.register({}, 'a', tA); fr.register({}, 'b', tB); fr.register({}, 'c', tC); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "a,unB:true,unA:false,c");
    assert_eq!(
        text(
            &mut agent,
            &realm,
            "[fr.unregister(tC), fr.unregister(tN)].join()"
        ),
        "false,true"
    );
}

/// A callback that makes enough garbage for a collection that empties the cell behind it: every
/// cell is called once, none twice, none never.
#[test]
fn a_callback_whose_garbage_empties_more_cells() {
    let (mut agent, realm) = settled();
    let garbage = if collect_mode() { 50 } else { 12_000 };
    run(
        &mut agent,
        &realm,
        &format!(
            "var log = [], g2 = {{}}, g3 = {{}};\n\
             var fr = new FinalizationRegistry(function (h) {{\n\
               log.push(h);\n\
               if (h === 1) {{\n\
                 g2 = null; g3 = null;\n\
                 for (var i = 0; i < {garbage}; i++) {{ var junk = [i, i, i, i, i, i, i, i]; }}\n\
               }}\n\
             }});\n\
             (function () {{ fr.register({{}}, 1); fr.register(g2, 2); fr.register(g3, 3); }})();"
        ),
    );
    collect(&mut agent);
    let before = hook_calls(&agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    // The collections the garbage of the callback made emptied the cells behind the one the job
    // was at, and the host held a job of the registry: no hook call, and the one job walked on.
    assert_eq!(hook_calls(&agent), before, "no second job while one runs");
    assert!(agent.host().jobs.is_empty());
    let written = drain_log(&mut agent, &realm);
    assert_eq!(written, "1,2,3", "each cell once");
}

/// A job cut by the step budget ends `Terminated(StepBudget)` with the cell it was at gone and
/// the cells behind it in the registry; the next collection offers them again, and the jobs that
/// follow call each cell once, in registration order.
#[test]
fn a_job_cut_by_the_step_budget_leaves_the_cells_behind_to_be_offered_again() {
    let mut small = limits();
    small.steps_per_entry = 150;
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    collect(&mut agent);
    forget(&mut agent);
    run(
        &mut agent,
        &realm,
        "var log = [];\n\
         var fr = new FinalizationRegistry(function (h) { log.push(h); for (var i = 0; i < 10; i++) {} });\n\
         (function () { for (var i = 0; i < 4; i++) fr.register({}, i); })();",
    );
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let outcome = agent.run_job(jobs.remove(0)).unwrap();
    let steps = agent.last_entry_steps().unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
        "{outcome:?} after {steps} steps"
    );
    let called = text(&mut agent, &realm, "log.length");
    println!("the first job called {called} of 4 cells in {steps} steps");
    assert_ne!(called, "0", "the first job made progress");
    assert_ne!(called, "4", "the first job was cut");
    let mut rounds = 0;
    let mut cut = 1;
    loop {
        collect(&mut agent);
        let mut jobs = take_jobs(&mut agent);
        if jobs.is_empty() {
            break;
        }
        assert_eq!(jobs.len(), 1, "one job for the registry");
        let outcome = agent.run_job(jobs.remove(0)).unwrap();
        assert!(!matches!(outcome, HostOutcome::Throw(_)), "{outcome:?}");
        if matches!(outcome, HostOutcome::Terminated(_)) {
            cut += 1;
        }
        rounds += 1;
        assert!(
            rounds < 6,
            "the cells left are offered until all are called"
        );
    }
    assert!(rounds >= 1, "the cells behind the cut were offered again");
    // A cell is removed before its callback is called, so the callback a budget ends at its start
    // is not called again: each job that was cut loses at most that one call.
    let written = drain_log(&mut agent, &realm);
    let numbers: Vec<u32> = written.split(',').map(|n| n.parse().unwrap()).collect();
    assert!(
        numbers.windows(2).all(|pair| pair[0] < pair[1]),
        "in registration order, none twice: {written}"
    );
    assert!(
        numbers.len() + cut >= 4,
        "{written}: {cut} jobs were cut, 4 cells"
    );
}

/// The state of the scripted host of the test of the memory budget: the jobs the hook gave and
/// the calls of the cleanup callback.
#[derive(Default)]
struct Kept {
    jobs: Vec<swell::Job>,
    called: usize,
}

/// A [[HostDefined]] of a job callback, which the engine charges `HOST_DEFINED_BYTES` for.
struct Marker;

impl swell::HostData for Marker {
    fn trace(&self, _tracer: &mut swell::Tracer<'_>) {}
}

fn keeps_the_job(cx: &mut swell::HookCx<'_, Scripted>, job: swell::Job) {
    cx.host_mut().state_mut::<Kept>().jobs.push(job);
}

fn makes_a_marker(
    _cx: &mut swell::HookCx<'_, Scripted>,
    _callback: swell::ObjectRef,
) -> Option<swell::HostDefined> {
    Some(std::rc::Rc::new(Marker))
}

fn counts_the_call(
    cx: &mut swell::Cx<'_, Scripted>,
    _callback: swell::ObjectRef,
    _host_defined: Option<&swell::HostDefined>,
    _this: Value,
    _arguments: &[Value],
) -> swell::Completion<Value> {
    cx.host_mut().state_mut::<Kept>().called += 1;
    Ok(Value::Undefined)
}

fn ignores_the_job(_: &mut swell::HookCx<'_, Scripted>, _: swell::Job) {}
fn ignores_the_timeout_job(_: &mut swell::HookCx<'_, Scripted>, _: swell::Job, _: f64) {}
fn ignores_the_load(_: &mut swell::HookCx<'_, Scripted>, _: swell::LoadRequest) {}
fn epoch_zero(_: &mut swell::HookCx<'_, Scripted>, _: swell::ObjectRef) -> i128 {
    0
}

/// The hooks of the test of the memory budget: the host keeps the jobs, the callback has a
/// [[HostDefined]] and counts its calls without running code.
const SCRIPTED_HOOKS: Hooks = Hooks {
    host_make_job_callback: makes_a_marker,
    host_call_job_callback: counts_the_call,
    host_enqueue_generic_job: ignores_the_job,
    host_enqueue_timeout_job: ignores_the_timeout_job,
    host_enqueue_finalization_registry_cleanup_job: keeps_the_job,
    host_load_imported_module: ignores_the_load,
    host_system_utc_epoch_nanoseconds: epoch_zero,
    ..Hooks::PROVIDED
};

/// A job whose callback has a [[HostDefined]] charges its box while it runs
/// (`HOST_DEFINED_BYTES`): with the budget left at no byte above the agent's reading, the job
/// ends in `Terminated(MemoryBudget)` before it calls anything, and the registry offers its
/// emptied cell to the host again at the next collection, whose job runs once the room is back.
#[test]
fn a_job_cut_by_the_memory_budget_leaves_the_cells_to_be_offered_again() {
    let mut agent = Agent::new(
        Scripted::new(Kept::default(), SCRIPTED_HOOKS),
        limits(),
        support::host::seeds(),
    )
    .unwrap();
    let Ok(HostOutcome::Normal(realm)) = support::host::create_realm(&mut agent, None, None) else {
        panic!("create_realm did not answer Normal");
    };
    let evaluate = |agent: &mut Agent<Scripted>, source: &str| {
        let Ok(swell::Parsed::Parsed(script)) =
            agent.parse_script(&realm, swell::Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        let outcome = agent.evaluate_script(&script).unwrap();
        assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
    };
    evaluate(
        &mut agent,
        "var fr = new FinalizationRegistry(function () {});\n\
         (function () { fr.register({}, 1); })();",
    );
    collect_scripted(&mut agent);
    let job = agent
        .host_mut()
        .state_mut::<Kept>()
        .jobs
        .pop()
        .expect("a job");
    // The budget has no byte left: the charge of the box of the [[HostDefined]] is refused.
    let used = agent.heap_bytes().unwrap();
    let hold = agent
        .with_cx(&realm, |cx| {
            cx.charge_host_bytes(limits().memory_bytes - used).unwrap()
        })
        .unwrap();
    let outcome = agent.run_job(job).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
        "{outcome:?}"
    );
    assert_eq!(agent.host().state::<Kept>().called, 0, "no callback ran");
    agent.credit_host_bytes(hold).unwrap();
    collect_scripted(&mut agent);
    let jobs = &mut agent.host_mut().state_mut::<Kept>().jobs;
    assert_eq!(jobs.len(), 1, "the emptied cell is offered again");
    let job = jobs.pop().unwrap();
    let outcome = agent.run_job(job).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(())), "{outcome:?}");
    assert_eq!(
        agent.host().state::<Kept>().called,
        1,
        "the cell was called"
    );
}

/// A full collection of an agent of the scripted host, which must answer `Normal`.
fn collect_scripted(agent: &mut Agent<Scripted>) {
    assert!(matches!(agent.collect().unwrap(), HostOutcome::Normal(_)));
}

/// `unregister` cut by the step budget in the middle of the list keeps the order of the cells and
/// removes what it visited; a second call removes the rest.
#[test]
fn a_terminated_unregister_keeps_the_order() {
    if collect_mode() {
        return;
    }
    let mut small = limits();
    small.steps_per_entry = 600;
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    collect(&mut agent);
    forget(&mut agent);
    run(
        &mut agent,
        &realm,
        "var log = [], keep = [], T = {}, fr = new FinalizationRegistry(function (h) { log.push(h); });",
    );
    for chunk in 0..70 {
        run(
            &mut agent,
            &realm,
            &format!(
                "for (var i = {}; i < {}; i += 2) {{ var o = {{}}; keep.push(o); fr.register(o, i, T); fr.register(o, i + 1); }}",
                chunk * 10,
                chunk * 10 + 10
            ),
        );
    }
    let script = support::script::parse(&mut agent, &realm, "fr.unregister(T);");
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
        "{outcome:?}"
    );
    // The cells visited are gone; the second call finishes.
    for _ in 0..5 {
        let outcome = agent.evaluate_script(&script).unwrap();
        if matches!(outcome, HostOutcome::Normal(_)) {
            break;
        }
    }
    run(&mut agent, &realm, "keep = null; o = null;");
    // One job is one entry: 350 callbacks do not fit the budget of 600 steps, so the jobs are
    // run, and offered again, until the registry has no emptied cell.
    let mut cut = 0;
    for round in 0..40 {
        collect(&mut agent);
        let jobs = take_jobs(&mut agent);
        if jobs.is_empty() {
            break;
        }
        assert!(round < 39, "the jobs never ended");
        for job in jobs {
            if matches!(
                agent.run_job(job).unwrap(),
                HostOutcome::Terminated(Termination::StepBudget)
            ) {
                cut += 1;
            }
        }
    }
    assert!(cut > 0, "the budget cut a job");
    let mut numbers: Vec<u32> = Vec::new();
    for from in (0..350).step_by(10) {
        let piece = text(
            &mut agent,
            &realm,
            &format!("log.slice({from}, {}).join()", from + 10),
        );
        numbers.extend(
            piece
                .split(',')
                .filter(|n| !n.is_empty())
                .map(|n| n.parse::<u32>().unwrap()),
        );
    }
    assert!(
        numbers.len() <= 350 && numbers.len() + cut >= 350,
        "the 350 cells without a token are called once each, but the call a cut job was at: {} \
         called, {cut} jobs cut",
        numbers.len()
    );
    assert!(
        numbers.windows(2).all(|pair| pair[0] < pair[1]),
        "in registration order"
    );
    assert!(numbers.iter().all(|n| n % 2 == 1));
}

/// Bytes: each way a registry's cells end, `live_bytes()` reads what it read before.
#[test]
fn bytes_return_to_the_base() {
    for variant in ["dropped", "ran", "unregistered", "late"] {
        let (mut agent, realm) = settled();
        run(&mut agent, &realm, PRELUDE);
        let mut held_jobs = Vec::new();
        let once = |agent: &mut Agent<TestHost>, held: &mut Vec<swell::Job>| {
            run(
                agent,
                &realm,
                "var tok = {}, fr = new FinalizationRegistry(cb);\n\
                 (function () { for (var i = 0; i < 20; i++) fr.register({}, i, tok); })();",
            );
            if variant == "unregistered" {
                run(agent, &realm, "fr.unregister(tok);");
            }
            collect(agent);
            let jobs = take_jobs(agent);
            match variant {
                "ran" => {
                    for job in jobs {
                        run_normal(agent, job);
                    }
                    run(agent, &realm, "log.length = 0;");
                }
                "late" => held.extend(jobs),
                _ => drop(jobs),
            }
            run(agent, &realm, "fr = null; tok = null;");
            for _ in 0..3 {
                collect(agent);
            }
            held.clear();
            for _ in 0..3 {
                collect(agent);
            }
            take_jobs(agent);
        };
        once(&mut agent, &mut held_jobs);
        let base = agent.live_bytes().unwrap();
        once(&mut agent, &mut held_jobs);
        assert_eq!(agent.live_bytes().unwrap(), base, "{variant}");
        // The agent goes before its job: a drop of the job after the agent must not panic.
        run(
            &mut agent,
            &realm,
            "var fr = new FinalizationRegistry(cb);\n(function () { fr.register({}, 1); })();",
        );
        collect(&mut agent);
        let jobs = take_jobs(&mut agent);
        drop(realm);
        drop(agent);
        drop(jobs);
    }
}

/// A sweep of the memory budget over 100 `register` calls: each run completes or ends in
/// `Terminated(MemoryBudget)`, and the bytes come back.
#[test]
fn memory_budget_sweep_over_register_calls() {
    let script = |agent: &mut Agent<TestHost>, realm: &Realm, source: &str| match agent
        .parse_script(realm, swell::Source::Utf8(source), None)
        .unwrap()
    {
        swell::Parsed::Parsed(script) => Some(script),
        _ => None,
    };
    let warm = |limits: Limits| {
        let mut agent = agent_with(limits).unwrap();
        let realm = realm(&mut agent);
        let once = script(
            &mut agent,
            &realm,
            "(function () { var fr = new FinalizationRegistry(function () {}), o = {}; fr.register(o, 1); })();",
        )?;
        let warmed = agent.evaluate_script(&once).unwrap();
        if !matches!(warmed, HostOutcome::Normal(_)) {
            return None;
        }
        drop(warmed);
        let parsed = script(
            &mut agent,
            &realm,
            "(function () { var fr = new FinalizationRegistry(function () {}), o = {};\n\
             for (var i = 0; i < 100; i++) fr.register(o, i); })();",
        )?;
        collect(&mut agent);
        collect(&mut agent);
        let reading = agent.heap_bytes().unwrap();
        Some((agent, realm, parsed, reading))
    };
    let (_, _, _, reading) = warm(limits()).unwrap();
    let budget = reading + (16 << 10);
    let mut ended = 0;
    let mut completed = 0;
    let step = if collect_mode() { 1_024 } else { 256 };
    for room in (0..=12 << 10).step_by(step) {
        let mut limited = limits();
        limited.memory_bytes = budget;
        let Some((mut agent, realm, parsed, again)) = warm(limited) else {
            panic!("room {room}: the warm run itself was cut");
        };
        assert_eq!(again, reading);
        // The host charges the bytes of the budget above `room`: `room` bytes are left.
        let _hold = agent
            .with_cx(&realm, |cx| {
                cx.charge_host_bytes(budget - again - room).unwrap()
            })
            .unwrap();
        let base = agent.live_bytes().unwrap();
        let outcome = agent.evaluate_script(&parsed).unwrap();
        match outcome {
            HostOutcome::Normal(_) => completed += 1,
            HostOutcome::Terminated(Termination::MemoryBudget) => ended += 1,
            other => panic!("room {room}: {other:?}"),
        }
        collect(&mut agent);
        collect(&mut agent);
        let after = agent.live_bytes().unwrap();
        assert!(after <= base, "room {room}: {after} after, {base} before");
    }
    println!("{ended} ended in MemoryBudget, {completed} completed");
    assert!(ended > 0 && completed > 0, "the sweep crossed the need");
}

/// A cell emptied by a collection and then unregistered before its job runs: the job calls
/// nothing for it, and the bytes come back to the base.
#[test]
fn an_emptied_cell_unregistered_before_its_job_runs_is_not_called() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    let once = |agent: &mut Agent<TestHost>| {
        run(
            agent,
            &realm,
            "var tk = {}, fr = new FinalizationRegistry(cb);\n\
             (function () { fr.register({}, 'x', tk); fr.register({}, 'y'); })();",
        );
        collect(agent);
        let jobs = take_jobs(agent);
        assert!(!jobs.is_empty());
        let removed = text(agent, &realm, "String(fr.unregister(tk))");
        assert_eq!(removed, "true");
        for job in jobs {
            run_normal(agent, job);
        }
        assert_eq!(drain_log(agent, &realm), "y");
        run(agent, &realm, "fr = null; tk = null;");
        for _ in 0..3 {
            collect(agent);
        }
        take_jobs(agent);
    };
    if collect_mode() {
        return;
    }
    once(&mut agent);
    let base = agent.live_bytes().unwrap();
    once(&mut agent);
    assert_eq!(agent.live_bytes().unwrap(), base);
}

/// 500 cells registered and then all removed (`unregister`, or a job that ran), the registry still
/// alive: the bytes the cells and the list took are credited, as the brief for the unit says
/// ("after `unregister` likewise" the base's).
fn bytes_with_the_registry_alive(by_unregister: bool) {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var tk = {}, o = {}, i = 0, fr = new FinalizationRegistry(function () {});\n\
         fr.register(o, 0, tk); fr.unregister(tk);",
    );
    for _ in 0..2 {
        collect(&mut agent);
    }
    forget(&mut agent);
    let before = agent.live_bytes().unwrap();
    run(
        &mut agent,
        &realm,
        "for (i = 0; i < 500; i++) fr.register(o, i, tk);",
    );
    if by_unregister {
        run(&mut agent, &realm, "fr.unregister(tk);");
    } else {
        run(&mut agent, &realm, "o = null;");
        collect(&mut agent);
        for job in take_jobs(&mut agent) {
            run_normal(&mut agent, job);
        }
    }
    for _ in 0..3 {
        collect(&mut agent);
    }
    forget(&mut agent);
    let after = agent.live_bytes().unwrap();
    assert!(
        after <= before,
        "{before} bytes before the 500 cells, {after} after all were removed: {} still charged",
        after - before
    );
}

#[test]
fn bytes_after_unregister_of_every_cell() {
    if collect_mode() {
        return;
    }
    bytes_with_the_registry_alive(true);
}

#[test]
fn bytes_after_a_job_ran_every_cell() {
    if collect_mode() {
        return;
    }
    bytes_with_the_registry_alive(false);
}

/// Registers `cells` cells of one target `o` of a global registry `fr` in entries of `chunk`
/// calls each (so that a small `steps_per_entry` holds each), then drops `o`.
fn register_in_chunks(agent: &mut Agent<TestHost>, realm: &Realm, cells: usize, chunk: usize) {
    run(
        agent,
        realm,
        "var o = {}, n = 0, fr = new FinalizationRegistry(function () { n++; for (var i = 0; i < 20; i++) {} });",
    );
    for _ in 0..cells / chunk {
        run(
            agent,
            realm,
            &format!("for (var i = 0; i < {chunk}; i++) fr.register(o, i);"),
        );
    }
    run(agent, realm, "o = null;");
}

/// The story: `run_job` is "an entry and spends from `steps_per_entry`", CleanupFinalizationRegistry
/// "a step per cell and the callback's own steps". A job of 300 emptied cells whose callbacks
/// cost about a hundred steps each, run in an agent whose `steps_per_entry` is 2,000, must end in
/// `Terminated(StepBudget)`: it spends 30,000.
#[test]
fn a_job_spends_from_one_step_budget() {
    if collect_mode() {
        return;
    }
    let mut small = limits();
    small.steps_per_entry = 2_000;
    let mut agent = agent_with(small).unwrap();
    let realm = realm(&mut agent);
    collect(&mut agent);
    forget(&mut agent);
    register_in_chunks(&mut agent, &realm, 300, 30);
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let outcome = agent.run_job(jobs.remove(0)).unwrap();
    let steps = agent.last_entry_steps().unwrap();
    let called = text(&mut agent, &realm, "n");
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
        "{outcome:?}: {called} callbacks ran, last_entry_steps() reads {steps}, the budget is 2000"
    );
}

/// `last_entry_steps()` after a job holds the steps of the job: one for each cell looked at, at
/// least (the story's bound), not the steps since the last callback began.
#[test]
fn last_entry_steps_of_a_job_count_every_cell() {
    if collect_mode() {
        return;
    }
    let (mut agent, realm) = settled();
    register_in_chunks(&mut agent, &realm, 400, 40);
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    let steps = agent.last_entry_steps().unwrap();
    assert!(steps >= 400, "a job over 400 cells reads {steps} steps");
    assert_eq!(text(&mut agent, &realm, "n"), "400");
}

// ---- The guard of a job, the cursor of a walk, the lost call, the budgets of a job ----

thread_local! {
    static NESTED_REALM: std::cell::Cell<Option<swell::RealmRef>> = const { std::cell::Cell::new(None) };
    static INTERRUPT_HANDLE: std::cell::RefCell<Option<swell::InterruptHandle>> =
        const { std::cell::RefCell::new(None) };
}

fn gc_now_function(
    cx: &mut swell::Cx<'_, TestHost>,
    _call: swell::HostCall<'_>,
) -> swell::Completion<Value> {
    cx.request_collection();
    Ok(Value::Undefined)
}

fn interrupt_now_function(
    _cx: &mut swell::Cx<'_, TestHost>,
    _call: swell::HostCall<'_>,
) -> swell::Completion<Value> {
    INTERRUPT_HANDLE.with(|handle| handle.borrow().as_ref().unwrap().interrupt());
    Ok(Value::Undefined)
}

/// Parses and evaluates a small script through the `Cx`, as a host function of a callback may.
fn eval_in_function(
    cx: &mut swell::Cx<'_, TestHost>,
    _call: swell::HostCall<'_>,
) -> swell::Completion<Value> {
    let realm = NESTED_REALM.with(|realm| realm.get()).unwrap();
    let source = "var j = 0; for (var i = 0; i < 20; i++) j++; j";
    let swell::Parsed::Parsed(script) = cx
        .parse_script(realm, swell::Source::Utf8(source), None)
        .unwrap()
    else {
        panic!("the nested script did not parse");
    };
    cx.evaluate_script(script).unwrap()
}

fn call_it_function(
    cx: &mut swell::Cx<'_, TestHost>,
    call: swell::HostCall<'_>,
) -> swell::Completion<Value> {
    cx.call(call.args[0], Value::Undefined, &[]).unwrap()
}

/// An agent and realm with the host functions `gcNow`, `interruptNow`, `evalIn` and `callIt`.
fn world(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    support::script::define_function(&mut agent, &realm, "gcNow", 0, gc_now_function, false);
    support::script::define_function(
        &mut agent,
        &realm,
        "interruptNow",
        0,
        interrupt_now_function,
        false,
    );
    support::script::define_function(&mut agent, &realm, "evalIn", 0, eval_in_function, false);
    support::script::define_function(&mut agent, &realm, "callIt", 1, call_it_function, false);
    let realm_ref = agent
        .with_cx(&realm, |cx| cx.realm_ref(&realm).unwrap())
        .unwrap();
    NESTED_REALM.with(|slot| slot.set(Some(realm_ref)));
    INTERRUPT_HANDLE.with(|slot| *slot.borrow_mut() = Some(agent.interrupt_handle()));
    collect(&mut agent);
    forget(&mut agent);
    (agent, realm)
}

/// The scripted host of the tests below: its hook drops the job, or keeps it when `keep` is set.
#[derive(Default)]
struct DroppingState {
    calls: usize,
    keep: bool,
    jobs: Vec<swell::Job>,
    /// The bytes the hook asks the budget for when it is called, and what the budget answered.
    ask: u64,
    answers: Vec<bool>,
    charges: Vec<swell::HostBytes>,
}

fn drops_or_keeps_the_job(cx: &mut swell::HookCx<'_, Scripted>, job: swell::Job) {
    let ask = cx.host_mut().state_mut::<DroppingState>().ask;
    let charge = if ask > 0 {
        cx.charge_host_bytes(ask).ok()
    } else {
        None
    };
    let state = cx.host_mut().state_mut::<DroppingState>();
    state.calls += 1;
    if ask > 0 {
        state.answers.push(charge.is_some());
    }
    state.charges.extend(charge);
    if state.keep {
        state.jobs.push(job);
    }
}

const DROPPING_HOOKS: Hooks = Hooks {
    host_enqueue_generic_job: ignores_the_job,
    host_enqueue_timeout_job: ignores_the_timeout_job,
    host_enqueue_finalization_registry_cleanup_job: drops_or_keeps_the_job,
    host_load_imported_module: ignores_the_load,
    host_system_utc_epoch_nanoseconds: epoch_zero,
    ..Hooks::PROVIDED
};

fn number_of(agent: &mut Agent<Scripted>, realm: &Realm, source: &str) -> f64 {
    let Ok(swell::Parsed::Parsed(script)) =
        agent.parse_script(realm, swell::Source::Utf8(source), None)
    else {
        panic!("{source} did not parse");
    };
    let HostOutcome::Normal(root) = agent.evaluate_script(&script).unwrap() else {
        panic!("{source} did not complete");
    };
    match agent.with_cx(realm, |cx| cx.get(&root).unwrap()).unwrap() {
        Value::Number(number) => number,
        other => panic!("{source}: {other:?}"),
    }
}

/// The job dropped inside the hook that received it. Each explicit collection calls
/// the hook once (the guard is released by the drop, neither held nor offered twice), and a
/// job kept after that runs every cell once.
#[test]
fn a_job_dropped_inside_its_hook_is_offered_again_once_per_collection() {
    let mut agent = Agent::new(
        Scripted::new(DroppingState::default(), DROPPING_HOOKS),
        limits(),
        support::host::seeds(),
    )
    .unwrap();
    let Ok(HostOutcome::Normal(realm)) = support::host::create_realm(&mut agent, None, None) else {
        panic!("create_realm did not answer Normal");
    };
    number_of(
        &mut agent,
        &realm,
        "var log = [], fr = new FinalizationRegistry(function (h) { log.push(h); });\n\
         (function () { fr.register({}, 1); fr.register({}, 2); })(); 0",
    );
    collect_scripted(&mut agent);
    for round in 0..4 {
        let before = agent.host().state::<DroppingState>().calls;
        collect_scripted(&mut agent);
        let after = agent.host().state::<DroppingState>().calls;
        assert_eq!(after, before + 1, "round {round}: calls of the hook");
    }
    agent.host_mut().state_mut::<DroppingState>().keep = true;
    collect_scripted(&mut agent);
    collect_scripted(&mut agent);
    let jobs = std::mem::take(&mut agent.host_mut().state_mut::<DroppingState>().jobs);
    assert_eq!(jobs.len(), 1, "one kept job after two collections");
    for job in jobs {
        let outcome = agent.run_job(job).unwrap();
        assert!(matches!(outcome, HostOutcome::Normal(())), "{outcome:?}");
    }
    assert_eq!(number_of(&mut agent, &realm, "log.length"), 2.0);
    assert_eq!(number_of(&mut agent, &realm, "log[0] * 10 + log[1]"), 12.0);
}

/// A job of agent A given to agent B and dropped there: the guard of A's registry is
/// released (A offers its cell again), and B's own roots are not disturbed.
#[test]
fn a_foreign_job_dropped_by_another_agent_releases_the_guard_of_its_maker() {
    let (mut maker, realm) = settled();
    run(&mut maker, &realm, PRELUDE);
    run(
        &mut maker,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n(function () { fr.register({}, 'x'); })();",
    );
    collect(&mut maker);
    let mut jobs = take_jobs(&mut maker);
    assert_eq!(jobs.len(), 1);
    let job = jobs.remove(0);
    let (mut other, other_realm) = settled();
    let own = other.global_object(&other_realm).unwrap();
    assert_eq!(other.run_job(job).unwrap_err(), HostError::ForeignHandle);
    collect(&mut other);
    other.duplicate(&own).expect("the root of the other agent");
    assert_eq!(text(&mut other, &other_realm, "typeof Object"), "function");
    collect(&mut maker);
    let jobs = take_jobs(&mut maker);
    assert_eq!(jobs.len(), 1, "the maker offers the cell again");
    for job in jobs {
        run_normal(&mut maker, job);
    }
    assert_eq!(drain_log(&mut maker, &realm), "x");
}

/// A job the host keeps across many collections in which cells keep dying: no second
/// hook call, bounded bytes, and the job then calls every cell once in registration order.
#[test]
fn a_job_held_across_many_collections_calls_every_cell_once_in_order() {
    let rounds: usize = if collect_mode() { 12 } else { 200 };
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var i = 0, fr = new FinalizationRegistry(cb);\n(function () { fr.register({}, i++); })();",
    );
    collect(&mut agent);
    let calls = hook_calls(&agent);
    assert!(calls >= 1);
    let mut early = 0;
    for round in 0..rounds {
        run(
            &mut agent,
            &realm,
            "(function () { fr.register({}, i++); })();",
        );
        collect(&mut agent);
        if round == 9.min(rounds - 1) {
            early = agent.heap_bytes().unwrap();
        }
    }
    assert_eq!(
        hook_calls(&agent),
        calls,
        "no hook call while the host holds a job"
    );
    let late = agent.heap_bytes().unwrap();
    assert!(
        late <= early + 160 * rounds as u64,
        "{early} bytes after 10 rounds, {late} after {rounds}"
    );
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    let written = drain_log(&mut agent, &realm);
    let numbers: Vec<usize> = written.split(',').map(|n| n.parse().unwrap()).collect();
    assert!(numbers.len() > rounds, "{} calls", numbers.len());
    assert!(
        numbers.iter().enumerate().all(|(at, n)| at == *n),
        "each cell once, in registration order: {written}"
    );
}

/// The job run after `unregister` removed every emptied cell: no callback, the guard
/// is released, and a later death is offered.
#[test]
fn a_job_run_after_unregister_removed_its_cells_releases_the_guard() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var tk = {}, fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'a', tk); fr.register({}, 'b', tk); })();",
    );
    collect(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "String(fr.unregister(tk))"),
        "true"
    );
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "", "no callback ran");
    run(
        &mut agent,
        &realm,
        "(function () { fr.register({}, 'c'); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "the later death is offered");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "c");
}

/// A job ended by `Terminated(MemoryBudget)`, the agent revived by room made: the
/// cell is offered again exactly once, however many collections follow.
#[test]
fn a_memory_budget_job_is_offered_again_exactly_once() {
    let mut agent = Agent::new(
        Scripted::new(Kept::default(), SCRIPTED_HOOKS),
        limits(),
        support::host::seeds(),
    )
    .unwrap();
    let Ok(HostOutcome::Normal(realm)) = support::host::create_realm(&mut agent, None, None) else {
        panic!("create_realm did not answer Normal");
    };
    let Ok(swell::Parsed::Parsed(script)) = agent.parse_script(
        &realm,
        swell::Source::Utf8(
            "var fr = new FinalizationRegistry(function () {});\n\
             (function () { fr.register({}, 1); fr.register({}, 2); })();",
        ),
        None,
    ) else {
        panic!("no parse");
    };
    assert!(matches!(
        agent.evaluate_script(&script).unwrap(),
        HostOutcome::Normal(_)
    ));
    collect_scripted(&mut agent);
    let job = agent
        .host_mut()
        .state_mut::<Kept>()
        .jobs
        .pop()
        .expect("a job");
    let used = agent.heap_bytes().unwrap();
    let hold = agent
        .with_cx(&realm, |cx| {
            cx.charge_host_bytes(limits().memory_bytes - used).unwrap()
        })
        .unwrap();
    let outcome = agent.run_job(job).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
        "{outcome:?}"
    );
    agent.credit_host_bytes(hold).unwrap();
    for _ in 0..4 {
        collect_scripted(&mut agent);
    }
    let jobs = &mut agent.host_mut().state_mut::<Kept>().jobs;
    assert_eq!(jobs.len(), 1, "offered again exactly once");
    let job = jobs.pop().unwrap();
    let outcome = agent.run_job(job).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(())), "{outcome:?}");
    assert_eq!(agent.host().state::<Kept>().called, 2);
    collect_scripted(&mut agent);
    assert!(agent.host().state::<Kept>().jobs.is_empty());
}

/// `heap_bytes()` before the registry, after a job was made and dropped 100 times with
/// a collection between, and after the registry is collected: no drop charges or credits.
#[test]
fn a_dropped_job_charges_and_credits_nothing_in_heap_bytes() {
    let rounds = if collect_mode() { 8 } else { 100 };
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, "var fr = null;");
    let mut ends = Vec::new();
    let mut base = 0;
    for cycle in 0..2 {
        for _ in 0..3 {
            collect(&mut agent);
        }
        forget(&mut agent);
        base = agent.heap_bytes().unwrap();
        run(
            &mut agent,
            &realm,
            "fr = new FinalizationRegistry(function () {});\n\
             (function () { for (var i = 0; i < 4; i++) fr.register({}, i); })();",
        );
        for _ in 0..3 {
            collect(&mut agent);
            drop(take_jobs(&mut agent));
        }
        let steady = agent.heap_bytes().unwrap();
        assert!(steady > base, "the registry is charged");
        for round in 0..rounds {
            collect(&mut agent);
            let jobs = take_jobs(&mut agent);
            assert_eq!(
                jobs.len(),
                1,
                "cycle {cycle} round {round}: one job each time"
            );
            assert_eq!(
                agent.heap_bytes().unwrap(),
                steady,
                "job made, round {round}"
            );
            drop(jobs);
            assert_eq!(
                agent.heap_bytes().unwrap(),
                steady,
                "job dropped, round {round}"
            );
        }
        run(&mut agent, &realm, "fr = null;");
        for _ in 0..3 {
            collect(&mut agent);
        }
        forget(&mut agent);
        ends.push(agent.heap_bytes().unwrap());
    }
    println!("base {base}, ends {ends:?}");
    assert_eq!(
        ends[0], ends[1],
        "the reading after the registry went, twice"
    );
}

/// `unregister` of live and dead cells before, at and after the cursor, from the
/// callback of the cell at the cursor; no removed cell is called, every other once, in order.
#[test]
fn cursor_unregister_before_at_and_after_the_walk() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var log = [], o1 = {}, o2 = {}, tL1 = {}, tL2 = {}, tD1 = {}, tD3 = {}, tD2 = {};",
    );
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(function (h) {\n\
           log.push(h);\n\
           if (h === 'd1') {\n\
             log.push('L1:' + fr.unregister(tL1)); log.push('D1:' + fr.unregister(tD1));\n\
             log.push('L2:' + fr.unregister(tL2)); log.push('D3:' + fr.unregister(tD3));\n\
           }\n\
         });\n\
         fr.register(o1, 'l1', tL1);\n\
         (function () { fr.register({}, 'd1', tD1); })();\n\
         fr.register(o2, 'l2', tL2);\n\
         (function () { fr.register({}, 'd2', tD2); fr.register({}, 'd3', tD3); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(
        drain_log(&mut agent, &realm),
        "d1,L1:true,D1:false,L2:true,D3:true,d2"
    );
    let before = hook_calls(&agent);
    collect(&mut agent);
    collect(&mut agent);
    assert_eq!(hook_calls(&agent), before, "nothing is offered again");
    assert_eq!(
        text(&mut agent, &realm, "String(fr.unregister(tD2))"),
        "false"
    );
}

/// A callback that registers cells whose targets die in a collection forced inside it,
/// and one whose forced collection empties cells behind and ahead of the cursor.
#[test]
fn cursor_collections_forced_inside_the_callback() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var log = [], tx = {}, ty = {}, tz = {};\n\
         var fr = new FinalizationRegistry(function (h) {\n\
           log.push(h);\n\
           if (h === 'a') {\n\
             tx = null; ty = null; tz = null;\n\
             fr.register({}, 'n1');\n\
             gcNow(); for (var i = 0; i < 20; i++) { var junk = [i]; }\n\
           }\n\
         });\n\
         fr.register(tx, 'x');\n\
         (function () { fr.register({}, 'a'); })();\n\
         fr.register(ty, 'y');\n\
         (function () { fr.register({}, 'b'); })();\n\
         fr.register(tz, 'z');",
    );
    collect(&mut agent);
    let before = hook_calls(&agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(hook_calls(&agent), before, "no second job while one runs");
    assert!(agent.host().jobs.is_empty());
    let first = drain_log(&mut agent, &realm);
    assert_eq!(
        first, "a,y,b,z,n1",
        "ahead of the cursor in this job, behind it left"
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "x was emptied behind the cursor");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "x");
    collect(&mut agent);
    assert!(agent.host().jobs.is_empty());
}

/// A callback that drops the last reference to its registry and forces a collection:
/// the job roots the registry, the walk ends normally, and the registry goes afterwards.
#[test]
fn cursor_callback_drops_its_registry_and_collects() {
    let (mut agent, realm) = world(limits());
    run(&mut agent, &realm, "var log = [], fr = null;");
    for _ in 0..3 {
        collect(&mut agent);
    }
    forget(&mut agent);
    let mut ends = Vec::new();
    for _ in 0..2 {
        run(
            &mut agent,
            &realm,
            "fr = new FinalizationRegistry(function (h) {\n\
               log.push(h);\n\
               if (h === 1) { fr = null; gcNow(); for (var i = 0; i < 20; i++) { var junk = [i]; } }\n\
             });\n\
             (function () { fr.register({}, 1); fr.register({}, 2); fr.register({}, 3); })();",
        );
        collect(&mut agent);
        let jobs = take_jobs(&mut agent);
        assert_eq!(jobs.len(), 1);
        for job in jobs {
            run_normal(&mut agent, job);
        }
        assert_eq!(drain_log(&mut agent, &realm), "1,2,3");
        for _ in 0..3 {
            collect(&mut agent);
        }
        forget(&mut agent);
        ends.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(ends[0], ends[1], "the registry and its reserve went");
}

/// One callback function shared by two registries.
#[test]
fn cursor_one_callback_shared_by_two_registries() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var log = [], t1 = {}, t2 = {};\n\
         function cb(h) { log.push(h); if (h === 'a1') log.push('u' + fr2.unregister(t2)); }\n\
         var fr1 = new FinalizationRegistry(cb), fr2 = new FinalizationRegistry(cb);\n\
         (function () { fr1.register({}, 'a1'); fr2.register({}, 'b1', t2); fr2.register({}, 'b2'); fr1.register({}, 'a2'); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    let written = drain_log(&mut agent, &realm);
    assert_eq!(written, "a1,utrue,a2,b2", "{written}");
}

/// A WeakRef and a registry cell of the same target in the same turn: the kept list
/// keeps the target in the turn, and after the turn one collection clears both together.
#[test]
fn weak_ref_and_registry_cell_of_one_target() {
    let (mut agent, realm) = world(limits());
    run(&mut agent, &realm, PRELUDE);
    let kept = text(
        &mut agent,
        &realm,
        "var wr, fr = new FinalizationRegistry(cb);\n\
         (function () { var t = {}; wr = new WeakRef(t); fr.register(t, 'h'); })();\n\
         gcNow(); for (var i = 0; i < 20; i++) { var junk = [i]; }\n\
         String(wr.deref() !== undefined)",
    );
    assert_eq!(kept, "true", "kept alive in the turn that made the WeakRef");
    let in_turn = take_jobs(&mut agent);
    assert!(
        in_turn.is_empty(),
        "no cell emptied while the target was kept"
    );
    collect(&mut agent);
    assert_eq!(
        text(&mut agent, &realm, "String(wr.deref() !== undefined)"),
        "true",
        "ClearKeptObjects has not run: no checkpoint yet"
    );
    assert!(
        agent.host().jobs.is_empty(),
        "the cell is not emptied before ClearKeptObjects"
    );
    assert!(matches!(
        agent.perform_microtask_checkpoint().unwrap(),
        HostOutcome::Normal(_)
    ));
    collect(&mut agent);
    let gone = text(&mut agent, &realm, "String(wr.deref() === undefined)");
    let jobs = take_jobs(&mut agent);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    let written = drain_log(&mut agent, &realm);
    assert_eq!(
        (gone.as_str(), written.as_str()),
        ("true", "h"),
        "the WeakRef and the cell cleared in the same collection"
    );
}

/// A target that is the key of a WeakMap whose value reaches the held value.
#[test]
fn weak_map_key_target_whose_value_reaches_the_held_value() {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var log = [], wm = new WeakMap();\n\
         var fr = new FinalizationRegistry(function (h) { log.push(h.name); });\n\
         (function () { var t = {}, h = { name: 'held' }; wm.set(t, { back: h }); fr.register(t, h); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "held");
}

/// A registry marked only through a job root: its cells are called by that job, no
/// new job is offered while it exists, and the registry goes after.
#[test]
fn registry_marked_only_by_its_job_root() {
    let (mut agent, realm) = settled();
    run(&mut agent, &realm, "var log = [], fr = null;");
    let mut ends = Vec::new();
    for _ in 0..2 {
        run(
            &mut agent,
            &realm,
            "fr = new FinalizationRegistry(function (h) { log.push(h); });\n\
             (function () { fr.register({}, 'p'); fr.register({}, 'q'); })();",
        );
        collect(&mut agent);
        let jobs = take_jobs(&mut agent);
        assert_eq!(jobs.len(), 1);
        run(&mut agent, &realm, "fr = null;");
        for _ in 0..3 {
            collect(&mut agent);
        }
        assert!(
            agent.host().jobs.is_empty(),
            "no second job for the rooted registry"
        );
        for job in jobs {
            run_normal(&mut agent, job);
        }
        assert_eq!(drain_log(&mut agent, &realm), "p,q");
        for _ in 0..3 {
            collect(&mut agent);
        }
        forget(&mut agent);
        ends.push(agent.heap_bytes().unwrap());
    }
    assert_eq!(ends[0], ends[1]);
}

/// An interrupt set before the job ends it before any cell is taken.
#[test]
fn an_interrupt_set_before_the_job_loses_no_cell() {
    let (mut agent, realm) = world(limits());
    run(&mut agent, &realm, PRELUDE);
    run(
        &mut agent,
        &realm,
        "var fr = new FinalizationRegistry(cb);\n\
         (function () { fr.register({}, 'a'); fr.register({}, 'b'); fr.register({}, 'c'); })();",
    );
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    agent.interrupt_handle().interrupt();
    let outcome = agent.run_job(jobs.remove(0)).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::Interrupted)),
        "{outcome:?}"
    );
    assert_eq!(drain_log(&mut agent, &realm), "");
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "offered again");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "a,b,c");
}

/// An interrupt set during a callback ends the job with the rest of the cells kept.
#[test]
fn an_interrupt_set_during_a_callback_ends_the_job_and_keeps_the_rest() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var log = [];\n\
         var fr = new FinalizationRegistry(function (h) { log.push(h); if (h === 'a') interruptNow(); });\n\
         (function () { fr.register({}, 'a'); fr.register({}, 'b'); fr.register({}, 'c'); })();",
    );
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let outcome = agent.run_job(jobs.remove(0)).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::Interrupted)),
        "{outcome:?}"
    );
    assert_eq!(
        drain_log(&mut agent, &realm),
        "a",
        "the rest was not called"
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1, "the rest is offered again");
    for job in jobs {
        run_normal(&mut agent, job);
    }
    assert_eq!(drain_log(&mut agent, &realm), "b,c");
}

/// A callback that enters nested scripts through a host function spends from the job's
/// one budget and does not reset it.
#[test]
fn nested_entries_in_a_callback_spend_from_the_one_budget() {
    let mut small = limits();
    small.steps_per_entry = 2_000;
    let (mut agent, realm) = world(small);
    run(
        &mut agent,
        &realm,
        "var n = 0, o = {};\n\
         var fr = new FinalizationRegistry(function () { n++; evalIn(); });",
    );
    for _ in 0..3 {
        run(
            &mut agent,
            &realm,
            "for (var i = 0; i < 20; i++) fr.register(o, i);",
        );
    }
    run(&mut agent, &realm, "o = null;");
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let outcome = agent.run_job(jobs.remove(0)).unwrap();
    let steps = agent.last_entry_steps().unwrap();
    let called = text(&mut agent, &realm, "n");
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::StepBudget)),
        "{outcome:?}: {called} callbacks, {steps} steps, the budget is 2000"
    );
    assert!(steps <= 2_000, "{steps} steps");
    let called: usize = called.parse().unwrap();
    assert!((1..60).contains(&called), "{called} callbacks of 60");
}

/// The depth of re-entries inside a callback is that of a call from a script.
#[test]
fn reentry_depth_inside_a_callback_is_that_of_a_call() {
    let mut small = limits();
    small.reentry_depth = 20;
    let (mut agent, realm) = world(small);
    run(
        &mut agent,
        &realm,
        "var depth = 0, maxd = 0;\n\
         function f() { depth++; if (depth > maxd) maxd = depth; try { callIt(f); } catch (e) {} depth--; }\n\
         var fr = new FinalizationRegistry(function () { f(); });",
    );
    let plain: i64 = text(&mut agent, &realm, "f(); maxd").parse().unwrap();
    run(
        &mut agent,
        &realm,
        "maxd = 0; (function () { fr.register({}, 1); })();",
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        run_normal(&mut agent, job);
    }
    let inside: i64 = text(&mut agent, &realm, "maxd").parse().unwrap();
    println!("depth reached: script {plain}, callback {inside}");
    assert!(
        (plain - inside).abs() <= 1,
        "script {plain}, callback {inside}"
    );
}

/// The three cuts between the removal of a cell and the callback's first instruction.
/// A step budget swept over small values: no cell is called twice and each cut job loses at most
/// the one cell it removed.
fn step_budget_sweep(steps: u64) -> Option<(usize, usize, usize)> {
    let mut small = limits();
    small.steps_per_entry = steps;
    let (mut agent, realm) = world(small);
    let normal = |outcome: HostOutcome<swell::Root>| matches!(outcome, HostOutcome::Normal(_));
    if !normal(support::script::eval(
        &mut agent,
        &realm,
        "var log = [], fr = new FinalizationRegistry(function (h) { log.push(h); });",
    )) {
        return None;
    }
    for i in 0..3 {
        let source = format!("(function () {{ fr.register({{}}, {i}); }})();");
        if !normal(support::script::eval(&mut agent, &realm, &source)) {
            return None;
        }
    }
    let mut cut = 0;
    for _ in 0..8 {
        collect(&mut agent);
        let jobs = take_jobs(&mut agent);
        if jobs.is_empty() {
            break;
        }
        for job in jobs {
            if !matches!(agent.run_job(job).unwrap(), HostOutcome::Normal(())) {
                cut += 1;
            }
        }
    }
    let Outcome::Normal(shown) = eval_text(&mut agent, &realm, "log.join()") else {
        return None;
    };
    let shown = shown.trim_matches('"').to_string();
    let numbers: Vec<usize> = shown.split(',').filter_map(|n| n.parse().ok()).collect();
    let mut unique = numbers.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        unique.len(),
        numbers.len(),
        "steps {steps}: a cell called twice: {shown}"
    );
    Some((numbers.len(), cut, 3 - numbers.len()))
}

#[test]
fn a_step_budget_cut_loses_at_most_the_cell_it_removed() {
    let values: Vec<u64> = if collect_mode() {
        (8..60).step_by(6).collect()
    } else {
        (8..60).step_by(2).collect()
    };
    let mut lost_any = false;
    for steps in values {
        let Some((called, cut, lost)) = step_budget_sweep(steps) else {
            continue;
        };
        println!("steps_per_entry {steps}: called {called}, jobs cut {cut}, cells lost {lost}");
        assert!(
            lost <= cut,
            "steps {steps}: {lost} cells lost by {cut} cut jobs"
        );
        lost_any |= lost > 0;
    }
    println!("a cut lost a cell somewhere in the sweep: {lost_any}");
}

/// A callback that is a revoked proxy: the call after the removal throws a TypeError
/// the callback did not produce, and the cell is gone (the draft's own order).
#[test]
fn a_revoked_proxy_callback_loses_a_cell_per_job() {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var r = Proxy.revocable(function () {}, {}), fr = new FinalizationRegistry(r.proxy);\n\
         (function () { fr.register({}, 1); fr.register({}, 2); fr.register({}, 3); })();\n\
         r.revoke();",
    );
    let mut throws = 0;
    for _ in 0..6 {
        collect(&mut agent);
        let jobs = take_jobs(&mut agent);
        if jobs.is_empty() {
            break;
        }
        for job in jobs {
            if matches!(agent.run_job(job).unwrap(), HostOutcome::Throw(_)) {
                throws += 1;
            }
        }
    }
    println!("revoked proxy callback: {throws} throwing jobs for 3 cells");
    assert_eq!(
        throws, 3,
        "a throw the callback did not produce, one cell each"
    );
}

/// The job's steps with an `unregister` in each callback, as a count at n and 4n.
fn steps_with_unregister_inside(cells: usize) -> u64 {
    let (mut agent, realm) = settled();
    run(
        &mut agent,
        &realm,
        "var n = 0, toks = [], fr = new FinalizationRegistry(function (h) { n++; fr.unregister(toks[h]); });",
    );
    run(
        &mut agent,
        &realm,
        &format!(
            "(function () {{ for (var i = 0; i < {cells}; i++) {{ var t = {{}}; toks.push(t); fr.register({{}}, i, t); }} }})();"
        ),
    );
    collect(&mut agent);
    let jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let mut steps = 0;
    for job in jobs {
        run_normal(&mut agent, job);
        steps += agent.last_entry_steps().unwrap();
    }
    assert_eq!(text(&mut agent, &realm, "n"), cells.to_string());
    steps
}

/// A job whose callbacks each call `unregister` costs steps that grow with the square of the
/// cells: the running job keeps the removed cells behind its cursor until it ends, and each call
/// visits them (the doc of `finalization_registry_unregister`). The two counts read, 60 cells
/// 4,980 steps and 240 cells 63,120, are pinned as an upper bound of the form
/// `steps(4n) <= 17 * steps(n)`: a change to cubic (64 times) is red, a change to linear is not.
#[test]
fn cleanup_steps_with_unregister_inside_the_callbacks_are_at_most_quadratic() {
    let n: usize = if collect_mode() { 6 } else { 60 };
    let small = steps_with_unregister_inside(n);
    let large = steps_with_unregister_inside(4 * n);
    println!("{n} cells with unregister: {small} steps; 4x: {large} steps");
    let bound = |cells: usize| u64::try_from(3 * cells * cells + 80 * cells).unwrap();
    assert!(small <= bound(n), "{small} steps for {n} cells");
    assert!(large <= bound(4 * n), "{large} steps for {} cells", 4 * n);
    assert!(
        large <= 17 * small,
        "4x the cells cost {large} steps after {small}: more than quadratic"
    );
}

/// The memory budget refused while the callback's frame is made, swept over the room
/// left at the start of the job: no cell is called twice, and each job cut loses at most the one
/// cell it removed.
fn memory_budget_sweep(room: u64) -> (usize, bool, String) {
    let (mut agent, realm) = world(limits());
    run(
        &mut agent,
        &realm,
        "var seen = [0, 0, 0], fr = new FinalizationRegistry(function (h) { seen[h]++; });\n\
         (function () { fr.register({}, 0); fr.register({}, 1); fr.register({}, 2); })();",
    );
    collect(&mut agent);
    let mut jobs = take_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let used = agent.heap_bytes().unwrap();
    let hold = agent
        .with_cx(&realm, |cx| {
            cx.charge_host_bytes(limits().memory_bytes - used - room)
                .unwrap()
        })
        .unwrap();
    let outcome = agent.run_job(jobs.remove(0)).unwrap();
    let cut = !matches!(outcome, HostOutcome::Normal(()));
    agent.credit_host_bytes(hold).unwrap();
    for _ in 0..4 {
        collect(&mut agent);
        for job in take_jobs(&mut agent) {
            run_normal(&mut agent, job);
        }
    }
    let seen = text(&mut agent, &realm, "seen.join()");
    let called = seen.split(',').filter(|n| *n == "1").count();
    assert!(
        seen.split(',').all(|n| n == "0" || n == "1"),
        "room {room}: a cell called twice: {seen}"
    );
    (called, cut, seen)
}

#[test]
fn a_memory_budget_cut_loses_at_most_the_cell_it_removed() {
    let step = if collect_mode() { 96 } else { 32 };
    let mut lost_any = false;
    for room in (0..=1_024).step_by(step) {
        let (called, cut, seen) = memory_budget_sweep(room);
        let lost = 3 - called;
        println!("room {room}: job cut {cut}, called {called}, seen {seen}");
        assert!(
            lost <= usize::from(cut),
            "room {room}: {lost} cells lost, cut {cut}"
        );
        lost_any |= lost > 0;
    }
    println!("a memory cut lost a cell somewhere in the sweep: {lost_any}");
}

/// A collection that frees 300 KB and empties a cell calls the hook after the sweep and its
/// answered. A hook called before the sweep would be refused. The 300 KB are a property of the
/// target, so one collection frees both and the room is already taken: that collection (the
/// explicit one in the default mode, the first safe point after `t = null` with a collection at
/// every safe point) is the one that calls the hook, in both modes. (With the string held apart,
/// a safe point between the two assignments of one statement frees the target alone, and the
/// hook is refused whatever its place.)
/// both modes.
#[test]
fn the_hook_runs_after_the_sweep_and_its_credits() {
    let mut agent = Agent::new(
        Scripted::new(DroppingState::default(), DROPPING_HOOKS),
        limits(),
        support::host::seeds(),
    )
    .unwrap();
    let Ok(HostOutcome::Normal(realm)) = support::host::create_realm(&mut agent, None, None) else {
        panic!("create_realm did not answer Normal");
    };
    number_of(
        &mut agent,
        &realm,
        "var t = { junk: 'x'.repeat(300000) }, fr = new FinalizationRegistry(function () {});\n\
         fr.register(t, 1); 0",
    );
    collect_scripted(&mut agent);
    let used = agent.heap_bytes().unwrap();
    let hold = agent
        .with_cx(&realm, |cx| {
            cx.charge_host_bytes(limits().memory_bytes - used - 64 * 1024)
                .unwrap()
        })
        .unwrap();
    {
        let state = agent.host_mut().state_mut::<DroppingState>();
        state.ask = 128 * 1024;
        state.keep = true;
        state.answers.clear();
    }
    number_of(&mut agent, &realm, "t = null; 0");
    collect_scripted(&mut agent);
    let state = agent.host_mut().state_mut::<DroppingState>();
    assert_eq!(
        state.answers,
        [true],
        "the budget answered the hook after the sweep"
    );
    assert_eq!(state.jobs.len(), 1);
    state.charges.clear();
    agent.credit_host_bytes(hold).unwrap();
}

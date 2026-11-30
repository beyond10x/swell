//! The tests of the generic and timeout job tokens (`story:host-job-tokens-and-run-job`): the
//! story's five, and the cases the review of the unit added.
//!
//! The host of these tests, [`Probe`], records every token the two job hooks receive, counts the
//! calls of the promise-job hook, and can be told to interrupt or terminate inside a hook.

use crate::host::agent::Agent;
use crate::host::hooks::test_host::limits;
use crate::host::hooks::{Job, JobKind, WaitResult};
use crate::host::interrupt::InterruptHandle;
use crate::host::limits::{Limits, Seeds};
use crate::host::outcome::Abrupt;
use crate::host::{HookCx, Host, HostError, Outcome, PromiseState};
use crate::value::{ObjectRef, Realm, RealmRef, Root, Value};
use crate::{LoadRequest, Parsed, Source, Termination};
use alloc::string::String;
use alloc::vec::Vec;

/// Tokens enqueued in the test of many tokens: a count for each mode.
const MANY: usize = if cfg!(feature = "collect-every-safe-point") {
    40
} else {
    10_000
};

/// The reactions of the promise of the cut sweeps.
const REACTIONS: usize = 3;

/// The steps of a generic job over a promise of [`REACTIONS`] reactions that lets every reaction
/// through: one for the job's own step and one for each reaction queued
/// (`Agent::enqueue_promise_job`). A smaller budget cuts the job.
const FULL_STEPS: u64 = 4;

#[derive(Default)]
struct Probe {
    generic: Vec<Job>,
    timeout: Vec<(Job, f64)>,
    keep: bool,
    interrupt_in_job_hook: Option<InterruptHandle>,
    terminate_in_job_hook: bool,
    hook_calls: u32,
    scope_in_hook: usize,
    promise_job_hooks: u32,
    interrupt_on_promise_job: Option<InterruptHandle>,
    realms_seen_by_promise_job_hook: Vec<crate::heap::arena::Handle>,
}

impl Probe {
    fn take(cx: &mut HookCx<'_, Probe>, job: Job, milliseconds: Option<f64>) {
        cx.host_mut().hook_calls += 1;
        let _ = cx.new_string("scratch");
        cx.host_mut().scope_in_hook = cx.agent.scope.len();
        if let Some(handle) = cx.host().interrupt_in_job_hook.clone() {
            handle.interrupt();
        }
        if cx.host().terminate_in_job_hook {
            cx.agent.terminate(Termination::StepBudget);
        }
        if cx.host().keep {
            match milliseconds {
                Some(ms) => cx.host_mut().timeout.push((job, ms)),
                None => cx.host_mut().generic.push(job),
            }
        } else {
            drop(job);
        }
    }
}

impl Host for Probe {
    fn host_enqueue_generic_job(cx: &mut HookCx<'_, Self>, job: Job) {
        Probe::take(cx, job, None);
    }
    fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Self>, job: Job, milliseconds: f64) {
        Probe::take(cx, job, Some(milliseconds));
    }
    fn host_enqueue_promise_job(cx: &mut HookCx<'_, Self>, _realm: Option<RealmRef>) {
        cx.host_mut().promise_job_hooks += 1;
        if let Ok(realm) = cx.agent.current_realm() {
            cx.host_mut().realms_seen_by_promise_job_hook.push(realm);
        }
        if let Some(handle) = cx.host().interrupt_on_promise_job.clone() {
            handle.interrupt();
        }
    }
    fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}
    fn host_load_imported_module(_cx: &mut HookCx<'_, Self>, _request: LoadRequest) {}
    fn host_system_utc_epoch_nanoseconds(_cx: &mut HookCx<'_, Self>, _global: ObjectRef) -> i128 {
        0
    }
}

fn big_limits() -> Limits {
    Limits {
        memory_bytes: 1 << 30,
        ..limits()
    }
}

/// An agent with `limits` and a realm made with no setup closure; `keep` says whether the hooks
/// keep the tokens they receive.
fn setup_with(limits: Limits, keep: bool) -> (Agent<Probe>, Realm) {
    let seeds = Seeds {
        hash_key: [1; 16],
        random_seed: [2; 32],
    };
    let host = Probe {
        keep,
        ..Probe::default()
    };
    let mut agent = Agent::new(host, limits, seeds).unwrap();
    let Ok(Outcome::Normal(realm)) = agent.create_realm(None, None) else {
        panic!("create_realm refused");
    };
    (agent, realm)
}

fn setup() -> (Agent<Probe>, Realm) {
    setup_with(limits(), true)
}

fn second_realm(agent: &mut Agent<Probe>) -> Realm {
    let Ok(Outcome::Normal(realm)) = agent.create_realm(None, None) else {
        panic!("create_realm refused");
    };
    realm
}

/// A pending promise of `realm`: a root that keeps it alive, and its handle.
fn pending_promise(agent: &mut Agent<Probe>, realm: &Realm) -> (Root, ObjectRef) {
    agent
        .with_cx(realm, |cx| {
            let capability = cx.new_promise_capability().unwrap();
            let root = cx.root(Value::Object(capability.promise)).unwrap();
            (root, capability.promise)
        })
        .unwrap()
}

/// The root of the result of the script `source`, run in `realm`.
fn run(agent: &mut Agent<Probe>, realm: &Realm, source: &str) -> Root {
    let Ok(Parsed::Parsed(script)) = agent.parse_script(realm, Source::Utf8(source), None) else {
        panic!("the script did not parse");
    };
    let Ok(Outcome::Normal(root)) = agent.evaluate_script(&script) else {
        panic!("the script did not run");
    };
    root
}

/// The text of the String the script `source` answers.
fn text(agent: &mut Agent<Probe>, realm: &Realm, source: &str) -> String {
    let root = run(agent, realm, source);
    agent
        .with_cx(realm, |cx| {
            let Value::String(text) = cx.get(&root).unwrap() else {
                panic!("the value is not a String");
            };
            cx.to_rust_string_lossy(text).unwrap()
        })
        .unwrap()
}

/// A pending promise with `reactions` reactions, held by nothing but its root. Reaction `i`
/// appends the digit `i + 1` to the number `log` (a global that starts at 1 and holds no
/// allocation), so that `String(log)` after the reactions have run says which ran and in what
/// order.
fn reacted_promise(agent: &mut Agent<Probe>, realm: &Realm, reactions: usize) -> (Root, ObjectRef) {
    run(agent, realm, "var log = 1;");
    let mut source = String::from("(function () { var p = new Promise(function () {}); ");
    for digit in 1..=reactions {
        source.push_str(&alloc::format!(
            "p.then(function () {{ log = log * 10 + {digit}; }}); "
        ));
    }
    source.push_str("return p; })()");
    let root = run(agent, realm, &source);
    let Ok(Value::Object(object)) = agent.heap.roots.get(&root) else {
        panic!("not an object");
    };
    (root, object)
}

/// What `String(log)` says after the first `ran` reactions of [`reacted_promise`] ran, in order.
fn log_after(ran: usize) -> String {
    let mut log = String::from("1");
    for digit in 1..=ran {
        log.push_str(&alloc::format!("{digit}"));
    }
    log
}

/// The scoped handle of `realm`, as a hook receives it.
fn realm_ref(agent: &Agent<Probe>, realm: &Realm) -> RealmRef {
    RealmRef {
        handle: agent.heap.roots.get_realm(&realm.0).unwrap(),
    }
}

/// The root slots in use, after the dropped roots are released.
fn held(agent: &mut Agent<Probe>) -> usize {
    agent.heap.roots.drain();
    agent.heap.roots.held()
}

/// The records of the object arena that are live.
fn live_objects(agent: &Agent<Probe>) -> usize {
    let mut count = 0;
    let mut from = 0;
    while let Some(handle) = agent.heap.objects.next_from(from, |_| true) {
        count += 1;
        from = usize::try_from(handle.index).unwrap() + 1;
    }
    count
}

fn pending(agent: &mut Agent<Probe>, promise: &Root) -> bool {
    matches!(agent.promise_state(promise).unwrap(), PromiseState::Pending)
}

fn generic_jobs(agent: &mut Agent<Probe>) -> Vec<Job> {
    core::mem::take(&mut agent.host_mut().generic)
}

fn timeout_jobs(agent: &mut Agent<Probe>) -> Vec<(Job, f64)> {
    core::mem::take(&mut agent.host_mut().timeout)
}

/// The text a fulfilled promise holds as its value.
fn fulfilled_text(agent: &mut Agent<Probe>, realm: &Realm, promise: &Root) -> String {
    let PromiseState::Fulfilled(result) = agent.promise_state(promise).unwrap() else {
        panic!("the promise is not fulfilled");
    };
    agent
        .with_cx(realm, |cx| {
            let Value::String(text) = cx.get(&result).unwrap() else {
                panic!("the value is not a String");
            };
            cx.to_rust_string_lossy(text).unwrap()
        })
        .unwrap()
}

/// The two readings of the heap after the host has drained the queue, dropped the promise and
/// collected: the bytes the live records own, and the bytes the budget counts.
fn drained(agent: &mut Agent<Probe>, promise: Root) -> (u64, u64) {
    agent.clear_microtasks().unwrap();
    drop(promise);
    agent.collect().unwrap();
    (agent.live_bytes().unwrap(), agent.heap.accounting.used())
}

/// The readings of [`drained`] for the program of a cut sweep when no job was ever made: the
/// bytes a job that ended anywhere must leave, once the host has drained the queue.
fn reference_readings() -> (u64, u64) {
    let (mut agent, realm) = setup();
    let (promise, _) = reacted_promise(&mut agent, &realm, REACTIONS);
    drained(&mut agent, promise)
}

/// What a generic job that ended at `outcome` leaves, read as the ruling on a cut job says
/// (`Agent::run_job`): the agent is `Alive`; the promise is settled or pending, and pending only
/// when no reaction reached the hook; the reactions that reached the hook are the first of the
/// promise's list, each once, in its order (read by running them); the token's root is released
/// (`roots` is the count before the token); and after the host drains the queue and drops the
/// promise, one collection gives back the bytes of the reference. Answers whether the promise is
/// settled and how many reactions reached the hook.
fn read_cut(
    agent: &mut Agent<Probe>,
    realm: &Realm,
    promise: Root,
    roots: usize,
    hooks_before: u32,
    reference: (u64, u64),
    context: &str,
) -> (bool, usize) {
    assert!(agent.alive().is_ok(), "{context}: the agent is not alive");
    let settled = !pending(agent, &promise);
    let queued = agent.pending_microtasks().unwrap();
    assert_eq!(
        agent.host().promise_job_hooks - hooks_before,
        u32::try_from(queued).unwrap(),
        "{context}: a reaction reached the hook and is not queued, or the other way round"
    );
    assert!(settled || queued == 0, "{context}: pending with reactions");
    assert_eq!(
        held(agent),
        roots,
        "{context}: the token's root is released"
    );
    let ran = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(ran, Outcome::Normal(_)), "{context}: {ran:?}");
    assert_eq!(drained(agent, promise), reference, "{context}: bytes");
    assert_eq!(
        text(agent, realm, "String(log)"),
        log_after(queued),
        "{context}: the reactions that ran are a prefix of the list, in its order"
    );
    (settled, queued)
}

/// HostEnqueueGenericJob (`#sec-hostenqueuegenericjob`): the token the host gets is a `Generic`
/// job of the realm of the call, and nothing is fulfilled until the host runs it.
#[test]
fn a_generic_job_fulfils_its_promise_with_the_result_when_the_host_runs_it() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (ok, ok_object) = pending_promise(&mut agent, &realm);
    let (late, late_object) = pending_promise(&mut agent, &realm);
    agent
        .enqueue_generic_job(ok_object, WaitResult::Ok, Some(at))
        .unwrap();
    agent
        .enqueue_generic_job(late_object, WaitResult::TimedOut, Some(at))
        .unwrap();
    assert!(agent.host().timeout.is_empty());
    let jobs = generic_jobs(&mut agent);
    assert_eq!(jobs.len(), 2);
    assert!(
        pending(&mut agent, &ok),
        "nothing is fulfilled before run_job"
    );
    assert!(pending(&mut agent, &late));
    for job in &jobs {
        assert_eq!(job.kind(), JobKind::Generic);
        assert_eq!(job.realm(), Some(at));
    }
    for job in jobs {
        let outcome = agent.run_job(job).unwrap();
        assert!(matches!(outcome, Outcome::Normal(())), "{outcome:?}");
    }
    assert_eq!(fulfilled_text(&mut agent, &realm, &ok), "ok");
    assert_eq!(fulfilled_text(&mut agent, &realm, &late), "timed-out");
}

/// HostEnqueueTimeoutJob (`#sec-hostenqueuetimeoutjob`): the milliseconds reach the hook as
/// given; one that is not non-negative and finite (HOST-86) enqueues nothing and ends the run in
/// `Terminated(EngineFault)`; the job runs to `Normal(())`, and the promise stays pending here
/// (`time_out_waiter` has no waiter list yet).
#[test]
fn a_timeout_job_carries_finite_milliseconds_and_runs_to_normal() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (promise, object) = pending_promise(&mut agent, &realm);
    agent.enqueue_timeout_job(object, Some(at), 250.5).unwrap();
    assert!(agent.host().generic.is_empty());
    let mut jobs = timeout_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    let (job, milliseconds) = jobs.remove(0);
    assert_eq!(milliseconds, 250.5);
    assert_eq!(job.kind(), JobKind::Timeout);
    assert_eq!(job.realm(), Some(at));
    let outcome = agent.run_job(job).unwrap();
    assert!(matches!(outcome, Outcome::Normal(())), "{outcome:?}");
    assert!(pending(&mut agent, &promise));
    agent.enqueue_timeout_job(object, Some(at), 0.0).unwrap();
    assert_eq!(agent.host().timeout.len(), 1);
    for bad in [f64::NAN, -1.0, f64::INFINITY] {
        let (mut agent, realm) = setup();
        let at = realm_ref(&agent, &realm);
        let (_promise, object) = pending_promise(&mut agent, &realm);
        let refused = agent.enqueue_timeout_job(object, Some(at), bad);
        assert!(
            matches!(refused, Err(Abrupt::Terminated(Termination::EngineFault))),
            "{bad}: {refused:?}"
        );
        assert!(agent.host().timeout.is_empty(), "{bad} reached the hook");
    }
}

/// A token dropped unrun drops its root: with the host's own root of the promise gone too, the
/// promise is collected, and the heap holds the objects it held before the promise was made.
/// While the token lives it keeps the promise alive.
#[test]
fn a_dropped_job_lets_its_promise_be_collected() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    agent.collect().unwrap();
    let before = live_objects(&agent);
    let (root, object) = pending_promise(&mut agent, &realm);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    drop(root);
    agent.collect().unwrap();
    assert!(
        agent.heap.objects.get(object.handle).is_ok(),
        "the token keeps the promise alive"
    );
    assert!(live_objects(&agent) > before);
    drop(generic_jobs(&mut agent));
    agent.collect().unwrap();
    assert!(agent.heap.objects.get(object.handle).is_err());
    assert_eq!(live_objects(&agent), before);
}

/// HOST-192's released realm, which the interface cannot make (a `Realm` is released only by its
/// drop): the realm of a token is collected once its `Realm` is dropped, and `run_job` of the
/// token answers `Err(StaleHandle)`, runs nothing and leaves the promise pending; the agent
/// answers afterwards.
#[test]
fn run_job_of_a_released_realm_answers_stale_handle_and_runs_nothing() {
    let (mut agent, realm) = setup();
    let doomed_realm = second_realm(&mut agent);
    let doomed = realm_ref(&agent, &doomed_realm);
    let (promise, object) = pending_promise(&mut agent, &realm);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(doomed))
        .unwrap();
    drop(doomed_realm);
    agent.collect().unwrap();
    assert!(agent.heap.realms.get(doomed.handle).is_err());
    let jobs = generic_jobs(&mut agent);
    assert_eq!(jobs.len(), 1);
    for job in jobs {
        assert_eq!(agent.run_job(job).unwrap_err(), HostError::StaleHandle);
    }
    assert!(pending(&mut agent, &promise));
    let at = realm_ref(&agent, &realm);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    for job in generic_jobs(&mut agent) {
        assert!(matches!(agent.run_job(job).unwrap(), Outcome::Normal(())));
    }
    assert_eq!(fulfilled_text(&mut agent, &realm, &promise), "ok");
}

/// A job, generic or timeout, is an entry that spends at least one step: with `steps_per_entry`
/// of 0 it ends in `Terminated(StepBudget)` with its promise pending, and the next entry, with a
/// budget of one step, runs to its end and has spent exactly that step.
#[test]
fn a_job_that_meets_a_zero_step_budget_leaves_its_promise_pending() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (first, first_object) = pending_promise(&mut agent, &realm);
    let (second, second_object) = pending_promise(&mut agent, &realm);
    let (third, third_object) = pending_promise(&mut agent, &realm);
    agent
        .enqueue_generic_job(first_object, WaitResult::Ok, Some(at))
        .unwrap();
    agent
        .enqueue_generic_job(second_object, WaitResult::Ok, Some(at))
        .unwrap();
    agent
        .enqueue_timeout_job(third_object, Some(at), 10.0)
        .unwrap();
    let mut jobs = generic_jobs(&mut agent);
    let mut timeouts = timeout_jobs(&mut agent);
    agent.limits.steps_per_entry = 0;
    let stopped = agent.run_job(jobs.remove(0)).unwrap();
    assert!(
        matches!(stopped, Outcome::Terminated(Termination::StepBudget)),
        "{stopped:?}"
    );
    assert!(pending(&mut agent, &first));
    let stopped = agent.run_job(timeouts.remove(0).0).unwrap();
    assert!(
        matches!(stopped, Outcome::Terminated(Termination::StepBudget)),
        "{stopped:?}"
    );
    assert!(pending(&mut agent, &third));
    agent.limits.steps_per_entry = 1;
    let ran = agent.run_job(jobs.remove(0)).unwrap();
    assert!(matches!(ran, Outcome::Normal(())), "{ran:?}");
    assert_eq!(agent.last_entry_steps(), Ok(1));
    assert_eq!(fulfilled_text(&mut agent, &realm, &second), "ok");
    assert!(pending(&mut agent, &first));
}

/// Every end of a token releases its root slot: the count is the base reading after each.
#[test]
fn the_root_of_a_token_is_released_at_every_end() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (promise, object) = pending_promise(&mut agent, &realm);
    let base = held(&mut agent);

    // run to Normal, both kinds
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    agent.enqueue_timeout_job(object, Some(at), 1.0).unwrap();
    assert_eq!(held(&mut agent), base + 2, "one slot per token");
    let generic = generic_jobs(&mut agent).remove(0);
    let (timeout, _) = timeout_jobs(&mut agent).remove(0);
    assert!(matches!(agent.run_job(timeout), Ok(Outcome::Normal(()))));
    assert_eq!(held(&mut agent), base + 1, "timeout run released its slot");
    assert!(pending(&mut agent, &promise));
    agent.enqueue_timeout_job(object, Some(at), 1.0).unwrap();
    let (timeout, _) = timeout_jobs(&mut agent).remove(0);
    assert_eq!(held(&mut agent), base + 2);
    drop(timeout);
    assert_eq!(held(&mut agent), base + 1, "a token dropped unrun");
    assert!(matches!(agent.run_job(generic), Ok(Outcome::Normal(()))));
    assert_eq!(held(&mut agent), base, "generic run released its slot");

    // zero step budget
    agent.enqueue_timeout_job(object, Some(at), 1.0).unwrap();
    agent
        .enqueue_generic_job(object, WaitResult::TimedOut, Some(at))
        .unwrap();
    let timeout_job = timeout_jobs(&mut agent).remove(0).0;
    let spare_generic = generic_jobs(&mut agent).remove(0);
    assert_eq!(held(&mut agent), base + 2);
    drop(spare_generic);
    agent.limits.steps_per_entry = 0;
    assert!(matches!(
        agent.run_job(timeout_job),
        Ok(Outcome::Terminated(Termination::StepBudget))
    ));
    agent.limits.steps_per_entry = 1_000_000;
    assert_eq!(held(&mut agent), base, "a step budget of 0");

    // interrupt before the run
    let (p2, o2) = pending_promise(&mut agent, &realm);
    let base2 = held(&mut agent);
    agent
        .enqueue_generic_job(o2, WaitResult::Ok, Some(at))
        .unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    let interrupt = agent.interrupt_handle();
    interrupt.interrupt();
    assert!(matches!(
        agent.run_job(job),
        Ok(Outcome::Terminated(Termination::Interrupted))
    ));
    assert!(!interrupt.is_set());
    assert!(pending(&mut agent, &p2));
    assert_eq!(held(&mut agent), base2, "interrupted run");

    // no realm: StaleHandle, token released
    agent.enqueue_generic_job(o2, WaitResult::Ok, None).unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    assert_eq!(held(&mut agent), base2 + 1);
    assert_eq!(agent.run_job(job).unwrap_err(), HostError::StaleHandle);
    assert_eq!(held(&mut agent), base2, "a token with no realm");
}

/// A memory budget that refuses the String of the result.
#[test]
fn a_memory_budget_that_refuses_the_result_string_releases_the_root() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (promise, object) = pending_promise(&mut agent, &realm);
    agent.collect().unwrap();
    let base = held(&mut agent);
    agent
        .enqueue_generic_job(object, WaitResult::TimedOut, Some(at))
        .unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    let saved = agent.limits.memory_bytes;
    let used = agent.heap.bytes();
    agent.heap.accounting.set_limit(used);
    let outcome = agent.run_job(job);
    agent.heap.accounting.set_limit(saved);
    assert!(
        matches!(outcome, Ok(Outcome::Terminated(Termination::MemoryBudget))),
        "{outcome:?}"
    );
    assert_eq!(held(&mut agent), base);
    assert!(pending(&mut agent, &promise));
    assert!(agent.alive().is_ok());
}

/// Foreign, faulted, and dropped-after-agent ends.
#[test]
fn a_token_run_by_another_or_a_dead_agent_or_after_its_agent() {
    let (mut a, realm_a) = setup();
    let (mut b, realm_b) = setup();
    let at = realm_ref(&a, &realm_a);
    let (_pa, oa) = pending_promise(&mut a, &realm_a);
    let (_pb, _ob) = pending_promise(&mut b, &realm_b);
    let base_a = held(&mut a);
    let base_b = held(&mut b);
    a.enqueue_generic_job(oa, WaitResult::Ok, Some(at)).unwrap();
    a.enqueue_timeout_job(oa, Some(at), 5.0).unwrap();
    let generic = generic_jobs(&mut a).remove(0);
    let (timeout, _) = timeout_jobs(&mut a).remove(0);
    assert_eq!(held(&mut a), base_a + 2);
    assert_eq!(b.run_job(generic).unwrap_err(), HostError::ForeignHandle);
    assert_eq!(b.run_job(timeout).unwrap_err(), HostError::ForeignHandle);
    assert_eq!(held(&mut b), base_b, "the other agent's table is untouched");
    assert_eq!(
        held(&mut a),
        base_a,
        "released in the table of its own agent"
    );

    // a faulted agent
    a.enqueue_generic_job(oa, WaitResult::Ok, Some(at)).unwrap();
    let generic = generic_jobs(&mut a).remove(0);
    let bad = a.enqueue_timeout_job(oa, Some(at), f64::NAN);
    assert!(matches!(
        bad,
        Err(Abrupt::Terminated(Termination::EngineFault))
    ));
    assert_eq!(a.run_job(generic).unwrap_err(), HostError::Faulted);

    // dropped after the agent
    let (mut c, realm_c) = setup();
    let at_c = realm_ref(&c, &realm_c);
    let (_pc, oc) = pending_promise(&mut c, &realm_c);
    c.enqueue_generic_job(oc, WaitResult::Ok, Some(at_c))
        .unwrap();
    c.enqueue_timeout_job(oc, Some(at_c), 5.0).unwrap();
    let generic = generic_jobs(&mut c).remove(0);
    let (timeout, _) = timeout_jobs(&mut c).remove(0);
    drop(c);
    assert_eq!(generic.kind(), JobKind::Generic);
    assert_eq!(timeout.kind(), JobKind::Timeout);
    drop(generic);
    drop(timeout);
}

/// Many tokens enqueued and dropped; many enqueued and run.
#[test]
fn many_tokens_dropped_and_run_return_the_base_reading() {
    let (mut agent, realm) = setup_with(big_limits(), true);
    let at = realm_ref(&agent, &realm);
    let (promise, object) = pending_promise(&mut agent, &realm);
    agent.collect().unwrap();
    let base = held(&mut agent);
    let objects = live_objects(&agent);
    let bytes = agent.live_bytes().unwrap();
    for _ in 0..MANY {
        agent
            .enqueue_generic_job(object, WaitResult::Ok, Some(at))
            .unwrap();
    }
    assert_eq!(held(&mut agent), base + MANY);
    drop(generic_jobs(&mut agent));
    assert_eq!(held(&mut agent), base, "dropped");
    assert!(pending(&mut agent, &promise));
    for _ in 0..MANY {
        agent.enqueue_timeout_job(object, Some(at), 0.0).unwrap();
    }
    assert_eq!(held(&mut agent), base + MANY);
    for (job, _) in timeout_jobs(&mut agent) {
        assert!(matches!(agent.run_job(job), Ok(Outcome::Normal(()))));
    }
    assert_eq!(held(&mut agent), base, "run");
    assert!(pending(&mut agent, &promise));
    // a generic job each of a promise of its own
    let promises: Vec<(Root, ObjectRef)> = agent
        .with_cx(&realm, |cx| {
            (0..MANY)
                .map(|_| {
                    let capability = cx.new_promise_capability().unwrap();
                    let root = cx.root(Value::Object(capability.promise)).unwrap();
                    (root, capability.promise)
                })
                .collect()
        })
        .unwrap();
    let base_p = held(&mut agent);
    for (_, o) in &promises {
        agent
            .enqueue_generic_job(*o, WaitResult::Ok, Some(at))
            .unwrap();
    }
    assert_eq!(held(&mut agent), base_p + MANY);
    for job in generic_jobs(&mut agent) {
        assert!(matches!(agent.run_job(job), Ok(Outcome::Normal(()))));
    }
    assert_eq!(held(&mut agent), base_p);
    for (root, _) in &promises {
        assert!(matches!(
            agent.promise_state(root).unwrap(),
            PromiseState::Fulfilled(_)
        ));
    }
    drop(promises);
    agent.collect().unwrap();
    assert_eq!(held(&mut agent), base);
    assert_eq!(live_objects(&agent), objects);
    let live = agent.live_bytes().unwrap();
    assert!(live <= bytes + 4096, "{live} {bytes}");
}

/// A promise only a token holds survives a collection until the token is run or dropped.
#[test]
fn a_promise_only_a_token_holds_lives_until_run_or_dropped() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    agent.collect().unwrap();
    let before = live_objects(&agent);
    let (root, object) = pending_promise(&mut agent, &realm);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    drop(root);
    for _ in 0..3 {
        agent.collect().unwrap();
        assert!(agent.heap.objects.get(object.handle).is_ok());
    }
    let job = generic_jobs(&mut agent).remove(0);
    assert!(matches!(agent.run_job(job), Ok(Outcome::Normal(()))));
    agent.collect().unwrap();
    assert!(
        agent.heap.objects.get(object.handle).is_err(),
        "collected after the run"
    );
    assert_eq!(live_objects(&agent), before);
}

/// What the hook may do with the token and the agent.
#[test]
fn the_hook_variants() {
    // a hook that drops the token: Ok, scope truncated, root released
    let (mut agent, realm) = setup_with(limits(), false);
    let at = realm_ref(&agent, &realm);
    let (_promise, object) = pending_promise(&mut agent, &realm);
    let base = held(&mut agent);
    let scope = agent.scope.len();
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    assert_eq!(agent.host().hook_calls, 1);
    assert!(agent.host().scope_in_hook > scope, "the hook made a value");
    assert_eq!(agent.scope.len(), scope, "scope truncated");
    assert_eq!(held(&mut agent), base, "dropped inside the hook");
    agent.enqueue_timeout_job(object, Some(at), 3.0).unwrap();
    assert_eq!(held(&mut agent), base);
    assert_eq!(agent.scope.len(), scope);

    // a hook that interrupts: the call answers Ok, the flag stays for the next entry
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (_promise, object) = pending_promise(&mut agent, &realm);
    let handle = agent.interrupt_handle();
    agent.host_mut().interrupt_in_job_hook = Some(handle.clone());
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    assert!(handle.is_set());
    agent.host_mut().interrupt_in_job_hook = None;
    let job = generic_jobs(&mut agent).remove(0);
    assert!(matches!(
        agent.run_job(job),
        Ok(Outcome::Terminated(Termination::Interrupted))
    ));

    // a hook that terminates the run: the call answers the termination, the token is the host's
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (_promise, object) = pending_promise(&mut agent, &realm);
    let base = held(&mut agent);
    agent.host_mut().terminate_in_job_hook = true;
    let ended = agent.enqueue_generic_job(object, WaitResult::Ok, Some(at));
    assert!(matches!(
        ended,
        Err(Abrupt::Terminated(Termination::StepBudget))
    ));
    assert_eq!(held(&mut agent), base + 1);
    assert_eq!(agent.scope.len(), 0);
    let ended = agent.enqueue_timeout_job(object, Some(at), 1.0);
    assert!(matches!(
        ended,
        Err(Abrupt::Terminated(Termination::StepBudget))
    ));

    // an agent whose run is terminated refuses before the hook and before the root
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (_promise, object) = pending_promise(&mut agent, &realm);
    let base = held(&mut agent);
    agent.termination = Some(Termination::MemoryBudget);
    assert!(matches!(
        agent.enqueue_generic_job(object, WaitResult::Ok, Some(at)),
        Err(Abrupt::Terminated(Termination::MemoryBudget))
    ));
    assert!(matches!(
        agent.enqueue_timeout_job(object, Some(at), 1.0),
        Err(Abrupt::Terminated(Termination::MemoryBudget))
    ));
    assert_eq!(agent.host().hook_calls, 0);
    assert_eq!(held(&mut agent), base, "no root added by a refused call");

    // a faulted agent likewise
    let _ = agent.fault();
    assert!(matches!(
        agent.enqueue_generic_job(object, WaitResult::Ok, Some(at)),
        Err(Abrupt::Terminated(Termination::EngineFault))
    ));
    assert_eq!(agent.host().hook_calls, 0);
}

/// The milliseconds check.
#[test]
fn the_milliseconds_boundaries() {
    for good in [-0.0, 0.0, f64::MIN_POSITIVE, 5e-324, 1.0, f64::MAX] {
        let (mut agent, realm) = setup();
        let at = realm_ref(&agent, &realm);
        let (_promise, object) = pending_promise(&mut agent, &realm);
        agent.enqueue_timeout_job(object, Some(at), good).unwrap();
        let (job, got) = timeout_jobs(&mut agent).remove(0);
        assert_eq!(got.to_bits(), good.to_bits());
        assert_eq!(job.kind(), JobKind::Timeout);
    }
    for bad in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        -f64::MIN_POSITIVE,
        -5e-324,
        -f64::MAX,
    ] {
        let (mut agent, realm) = setup();
        let at = realm_ref(&agent, &realm);
        let (_promise, object) = pending_promise(&mut agent, &realm);
        let base = held(&mut agent);
        let refused = agent.enqueue_timeout_job(object, Some(at), bad);
        assert!(
            matches!(refused, Err(Abrupt::Terminated(Termination::EngineFault))),
            "{bad}"
        );
        assert_eq!(agent.host().hook_calls, 0);
        assert_eq!(held(&mut agent), base, "{bad}: no root added");
        assert_eq!(agent.alive(), Err(HostError::Faulted));
        assert!(matches!(
            agent.with_cx(&realm, |_| ()),
            Err(HostError::Faulted)
        ));
    }
}

/// A promise handle that is stale faults the agent and adds no root.
#[test]
fn a_stale_promise_handle_faults_and_adds_no_root() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (root, object) = pending_promise(&mut agent, &realm);
    drop(root);
    agent.collect().unwrap();
    assert!(agent.heap.objects.get(object.handle).is_err());
    let base = held(&mut agent);
    let refused = agent.enqueue_generic_job(object, WaitResult::Ok, Some(at));
    assert!(matches!(
        refused,
        Err(Abrupt::Terminated(Termination::EngineFault))
    ));
    assert_eq!(held(&mut agent), base);
    assert_eq!(agent.host().hook_calls, 0);
}

/// The host drops its `Realm` and runs the token at once, with no collection between: the
/// answer is a clean one in both modes and the agent stays alive.
#[test]
fn run_job_right_after_the_realm_handle_is_dropped() {
    // the promise is of another realm: nothing but the token's `RealmRef` names the doomed one
    let (mut agent, realm) = setup();
    let doomed = second_realm(&mut agent);
    let at_doomed = realm_ref(&agent, &doomed);
    let (promise, object) = pending_promise(&mut agent, &realm);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at_doomed))
        .unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    drop(doomed);
    let answer = agent.run_job(job);
    assert!(
        matches!(
            answer,
            Err(HostError::StaleHandle) | Ok(Outcome::Normal(()))
        ),
        "{answer:?}"
    );
    assert!(agent.alive().is_ok(), "the agent is faulted: {answer:?}");
    assert!(agent.with_cx(&realm, |_| ()).is_ok());
    let _ = promise;

    // the promise is of the doomed realm itself
    let (mut agent, realm) = setup();
    let doomed = second_realm(&mut agent);
    let at_doomed = realm_ref(&agent, &doomed);
    let (promise, object) = pending_promise(&mut agent, &doomed);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at_doomed))
        .unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    drop(doomed);
    let answer = agent.run_job(job);
    assert!(
        matches!(
            answer,
            Err(HostError::StaleHandle) | Ok(Outcome::Normal(()))
        ),
        "{answer:?}"
    );
    assert!(agent.alive().is_ok(), "the agent is faulted: {answer:?}");
    let _ = (promise, realm);
}

/// A generic job cut by the step budget, for each budget from 0 to the one that lets all three
/// reactions through (the ruling on a cut job, `Agent::run_job`): the answer is the termination
/// below [`FULL_STEPS`] and `Normal(())` at it; the agent is alive; with a budget of 0 the
/// promise is pending and no reaction reached the hook; with 1 step or more it is fulfilled, and
/// the reactions that reached the hook are the first of its list, one fewer than the steps, in
/// its order and each once; the token's root is released; and after one collection the bytes are
/// those of the reference. At [`FULL_STEPS`] all three reactions ran.
#[test]
fn a_generic_job_cut_by_the_step_budget_settles_whole_or_leaves_a_prefix_of_its_reactions() {
    let reference = reference_readings();
    for steps in 0..=FULL_STEPS {
        let context = alloc::format!("steps {steps}");
        let (mut agent, realm) = setup();
        let at = realm_ref(&agent, &realm);
        let (promise, object) = reacted_promise(&mut agent, &realm, REACTIONS);
        let roots = held(&mut agent);
        agent
            .enqueue_generic_job(object, WaitResult::Ok, Some(at))
            .unwrap();
        let job = generic_jobs(&mut agent).remove(0);
        agent.limits.steps_per_entry = steps;
        let hooks_before = agent.host().promise_job_hooks;
        let outcome = agent.run_job(job).unwrap();
        agent.limits.steps_per_entry = 1_000_000;
        if steps < FULL_STEPS {
            assert!(
                matches!(outcome, Outcome::Terminated(Termination::StepBudget)),
                "{context}: {outcome:?}"
            );
        } else {
            assert!(
                matches!(outcome, Outcome::Normal(())),
                "{context}: {outcome:?}"
            );
        }
        let (settled, queued) = read_cut(
            &mut agent,
            &realm,
            promise,
            roots,
            hooks_before,
            reference,
            &context,
        );
        assert_eq!(settled, steps >= 1, "{context}");
        assert_eq!(
            queued,
            usize::try_from(steps.saturating_sub(1)).unwrap(),
            "{context}"
        );
    }
}

/// The same reading for each cut of the sweep of a memory limit set above the heap's reading
/// after a collection, from 0 to 512 bytes in steps of 32 (64 with a collection at every safe
/// point): the answer is `Normal(())` or `Terminated(MemoryBudget)`, and every other reading of
/// [`read_cut`] holds for each. Some cut ends the job and some lets it through whole.
#[test]
fn a_generic_job_cut_by_the_memory_budget_settles_whole_or_leaves_a_prefix_of_its_reactions() {
    let reference = reference_readings();
    let step = if cfg!(feature = "collect-every-safe-point") {
        64
    } else {
        32
    };
    let mut cut = 0;
    let mut whole = 0;
    for extra in (0..512u64).step_by(step) {
        let context = alloc::format!("extra {extra}");
        let (mut agent, realm) = setup();
        let at = realm_ref(&agent, &realm);
        let (promise, object) = reacted_promise(&mut agent, &realm, REACTIONS);
        agent
            .enqueue_generic_job(object, WaitResult::Ok, Some(at))
            .unwrap();
        let job = generic_jobs(&mut agent).remove(0);
        agent.collect().unwrap();
        let roots = held(&mut agent);
        let saved = agent.limits.memory_bytes;
        let used = agent.heap.bytes();
        agent.heap.accounting.set_limit(used + extra);
        let hooks_before = agent.host().promise_job_hooks;
        let outcome = agent.run_job(job).unwrap();
        agent.heap.accounting.set_limit(saved);
        let roots = roots - 1;
        let (_, queued) = read_cut(
            &mut agent,
            &realm,
            promise,
            roots,
            hooks_before,
            reference,
            &context,
        );
        match outcome {
            Outcome::Normal(()) => {
                whole += 1;
                assert_eq!(queued, REACTIONS, "{context}");
            }
            Outcome::Terminated(Termination::MemoryBudget) => cut += 1,
            other => panic!("{context}: {other:?}"),
        }
    }
    assert!(cut > 0, "no extra byte count ended the job");
    assert!(whole > 0, "every extra byte count ended the job");
}

/// A reaction's interrupt, set by the promise-job hook, is left for the next entry.
#[test]
fn an_interrupt_from_the_promise_job_hook_ends_the_next_entry_not_this_one() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (promise, object) = reacted_promise(&mut agent, &realm, 1);
    let handle = agent.interrupt_handle();
    agent.host_mut().interrupt_on_promise_job = Some(handle.clone());
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    let answer = agent.run_job(job).unwrap();
    assert!(
        matches!(answer, Outcome::Normal(())),
        "this entry: {answer:?}"
    );
    assert!(matches!(
        agent.promise_state(&promise).unwrap(),
        PromiseState::Fulfilled(_)
    ));
}

/// A second generic token of a promise the first fulfilled ends in `Terminated(EngineFault)` and
/// faults the agent (FulfillPromise asserts the promise is pending): one token per promise is
/// the caller's duty (`Agent::enqueue_generic_job`). The first token's reactions ran once.
#[test]
fn a_second_generic_token_of_one_promise_ends_in_engine_fault_and_the_first_ones_reactions_ran_once()
 {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let (promise, object) = reacted_promise(&mut agent, &realm, 2);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at))
        .unwrap();
    agent
        .enqueue_generic_job(object, WaitResult::TimedOut, Some(at))
        .unwrap();
    let mut jobs = generic_jobs(&mut agent);
    let second = jobs.remove(1);
    let first = jobs.remove(0);
    assert!(matches!(agent.run_job(first), Ok(Outcome::Normal(()))));
    assert_eq!(fulfilled_text(&mut agent, &realm, &promise), "ok");
    let ran = agent.perform_microtask_checkpoint().unwrap();
    assert!(matches!(ran, Outcome::Normal(_)), "{ran:?}");
    assert_eq!(text(&mut agent, &realm, "String(log)"), log_after(2));
    let answer = agent.run_job(second);
    assert!(
        matches!(answer, Ok(Outcome::Terminated(Termination::EngineFault))),
        "{answer:?}"
    );
    assert_eq!(agent.alive(), Err(HostError::Faulted));
}

/// A token whose promise is not a promise.
#[test]
fn a_token_of_an_object_that_is_not_a_promise() {
    let (mut agent, realm) = setup();
    let at = realm_ref(&agent, &realm);
    let global = agent.global_object(&realm).unwrap();
    let Ok(Value::Object(object)) = agent.heap.roots.get(&global) else {
        panic!("not an object");
    };
    let queued = agent.enqueue_generic_job(object, WaitResult::Ok, Some(at));
    let job = generic_jobs(&mut agent).remove(0);
    let answer = agent.run_job(job);
    assert!(
        queued.is_err() || matches!(answer, Ok(Outcome::Terminated(Termination::EngineFault))),
        "{queued:?} {answer:?}"
    );
}

/// The entry of a generic job has the realm of the token as its current realm: the hook that the
/// reactions of the promise call sees it. The promise and its reactions belong to another realm.
#[test]
fn the_entry_of_a_job_is_in_the_realm_of_the_token() {
    let (mut agent, first) = setup();
    let second = second_realm(&mut agent);
    let at_second = realm_ref(&agent, &second);
    let (_promise, object) = reacted_promise(&mut agent, &first, 2);
    agent
        .enqueue_generic_job(object, WaitResult::Ok, Some(at_second))
        .unwrap();
    let job = generic_jobs(&mut agent).remove(0);
    agent.host_mut().realms_seen_by_promise_job_hook.clear();
    assert!(matches!(agent.run_job(job), Ok(Outcome::Normal(()))));
    let seen = core::mem::take(&mut agent.host_mut().realms_seen_by_promise_job_hook);
    assert_eq!(seen.len(), 2);
    for realm in seen {
        assert_eq!(
            realm, at_second.handle,
            "the entry is in the realm of the token"
        );
    }
}

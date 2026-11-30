//! `Agent::run_job`: the host runs a [`Job`] it was handed (`docs/design/host-interface.md`,
//! decision 11 and section 18; `#sec-jobs`), written by
//! `story:finalization-registry-and-cleanup-jobs`.
//!
//! A job is one outermost entry in the job's realm, its steps from 0 ([`Agent::entry_with`]).
//! Every callback it calls and the walk over the cells spend from that one budget: while the job
//! runs the agent's flag `cleanup_job` is set, so that `Agent::begin` does not start a callback
//! afresh, and `last_entry_steps()` after the job reads the sum. Its work is the private
//! [`JobWork`] it carries: for a `Cleanup` job, CleanupFinalizationRegistry
//! (`#sec-cleanup-finalization-registry`) of the registry the job's root holds. `run_job` calls
//! neither `host_prepare_to_run_job` nor `host_clean_up_after_job`: those are the host's side of
//! "queue a global task" (section 11).
//!
//! The other two kinds of work are the generic and the timeout job of an `Atomics.waitAsync`
//! waiter (`#sec-hostenqueuegenericjob`, `#sec-hostenqueuetimeoutjob`; `story:host-job-tokens-and-run-job`):
//! [`Agent::enqueue_generic_job`] and [`Agent::enqueue_timeout_job`] hand the host a token, and
//! `run_job` runs it in the same kind of entry, the first step of which is a step of the budget.
//!
//! An entry is matched with an arm for each variant of the work, never with a wildcard.

use super::agent::Agent;
use super::hooks::{Job, JobWork, WaitResult};
use super::outcome::Completion;
use super::{HookCx, Host, HostError, Outcome};
use crate::value::{ObjectRef, RealmRef, Value};

impl<H: Host> Agent<H> {
    /// Run `job`, which this agent handed to the host, as one outermost entry in its realm: for
    /// a cleanup job, CleanupFinalizationRegistry of its registry: for each cell in registration
    /// order whose target is empty, the cell is removed and the registry's callback is called
    /// through HostCallJobCallback with `undefined` as `this` and the cell's held value as its
    /// one argument. The walk and every callback spend from the one step budget of the entry, and
    /// the interrupt flag and `reentry_depth` hold for each callback as for a call. A callback
    /// that throws ends the job at once and it answers `Throw` with the thrown value (HOST-87);
    /// a termination ends it as `Terminated`; otherwise it answers `Normal(())`. A cell is
    /// removed before its callback is called, so no callback runs twice; the cells behind the one
    /// an ended job ran for stay in the registry, and the next collection that finds the registry
    /// marked and the host holding no job of it hands the host a new job for them.
    ///
    /// A job of another agent answers `Err(ForeignHandle)` and runs nothing, and a faulted agent
    /// `Err(Faulted)`. The job is consumed: its registry is released at the agent's next safe
    /// point, and the registry may get a new job from then on. A safe point.
    ///
    /// A job the engine handed to `host_enqueue_generic_job` or `host_enqueue_timeout_job` runs
    /// in its realm with the whole step budget, from one step: a generic job fulfils its promise
    /// with `"ok"` or `"timed-out"`, a timeout job times its waiter out. A job whose realm was
    /// released answers `Err(StaleHandle)` and runs nothing. `Cx` and `HookCx` have no such
    /// method: no job runs while code runs (HOST-88, HOST-151).
    pub fn run_job(&mut self, job: Job) -> Result<Outcome<()>, HostError> {
        self.alive()?;
        if job.key() != self.heap.key {
            return Err(HostError::ForeignHandle);
        }
        let Some(realm) = job.realm() else {
            return Err(HostError::StaleHandle);
        };
        let realm = realm.handle;
        self.heap
            .realms
            .get(realm)
            .map_err(|_| HostError::StaleHandle)?;
        match job.into_work() {
            JobWork::Cleanup(registry, _outstanding) => {
                let Value::Object(registry) = self.heap.roots.get(&registry)? else {
                    return Err(HostError::StaleHandle);
                };
                let outcome = self.entry_with(
                    realm,
                    |agent| agent.cleanup_finalization_registry(registry),
                    |_, ()| (),
                );
                Ok(outcome)
            }
            JobWork::Generic { promise, result } => {
                let Value::Object(promise) = self.heap.roots.get(&promise)? else {
                    return Err(HostError::StaleHandle);
                };
                let outcome = self.entry_with(
                    realm,
                    |agent| agent.run_generic_job(promise, result),
                    |_, ()| (),
                );
                Ok(outcome)
            }
            JobWork::Timeout { promise } => {
                let Value::Object(promise) = self.heap.roots.get(&promise)? else {
                    return Err(HostError::StaleHandle);
                };
                let outcome =
                    self.entry_with(realm, |agent| agent.run_timeout_job(promise), |_, ()| ());
                Ok(outcome)
            }
        }
    }

    /// CleanupFinalizationRegistry ( finalizationRegistry ) (`#sec-cleanup-finalization-registry`),
    /// run as an implementation may: while the registry has a cell whose target is empty, remove
    /// the first and call the callback with its held value. The cell is removed before the
    /// callback is called, and a throw of the callback ends the loop. The copy of the callback
    /// is charged while it runs, and the held value is kept alive across the call. The flag
    /// `cleanup_job` is set for the whole walk and the list is closed over the removed cells on
    /// every way out.
    fn cleanup_finalization_registry(&mut self, registry: ObjectRef) -> Completion<()> {
        let (callback, _charge) = self.cleanup_callback(registry)?;
        self.begin_cleanup(registry)?;
        self.cleanup_job = true;
        let walked = self.walk_cleanup(registry, &callback);
        self.cleanup_job = false;
        let closed = self.end_cleanup(registry);
        walked.and(closed)
    }

    /// The loop of [`Agent::cleanup_finalization_registry`].
    fn walk_cleanup(
        &mut self,
        registry: ObjectRef,
        callback: &crate::object::promise::JobCallback,
    ) -> Completion<()> {
        while let Some(held) = self.next_emptied_cell(registry)? {
            let mark = self.keep(held);
            let called = self.host_call_job_callback(callback, Value::Undefined, &[held]);
            self.release(mark);
            called?;
        }
        Ok(())
    }

    /// The body of a generic job: one step, then FulfillPromise of `promise` with the String of
    /// `result`. The entry spends at least that step, so that a budget of 0 ends it in
    /// `Terminated(StepBudget)` with the promise still pending. A promise that is not pending
    /// is a broken invariant (the waiter is settled by this job alone) and faults the agent.
    fn run_generic_job(&mut self, promise: ObjectRef, result: WaitResult) -> Completion<()> {
        self.charge_steps(1)?;
        let text = self.new_string_str(result.text())?;
        self.fulfill_promise(promise, Value::String(text))
    }

    /// The body of a timeout job: one step, then [`Agent::time_out_waiter`].
    fn run_timeout_job(&mut self, promise: ObjectRef) -> Completion<()> {
        self.charge_steps(1)?;
        self.time_out_waiter(promise)
    }

    /// HostEnqueueGenericJob ( job ) (`#sec-hostenqueuegenericjob`) for the promise `promise` of
    /// an `Atomics.waitAsync` waiter, which the job fulfils with the String of `result` when the
    /// host runs it in `realm`. The token holds one root of the promise, in the root table
    /// (the host's storage, charged to neither budget: its producer has charged the waiter);
    /// `host_enqueue_generic_job` gets it in a hook scope, truncated after. It runs no script
    /// and spends no step.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by Atomics.waitAsync, a later story")
    )]
    pub(crate) fn enqueue_generic_job(
        &mut self,
        promise: ObjectRef,
        result: WaitResult,
        realm: Option<RealmRef>,
    ) -> Completion<()> {
        self.running()?;
        let root = self.root_of_promise(promise)?;
        let job = Job::generic(self.heap.key, realm, root, result);
        let start = self.scope.len();
        H::host_enqueue_generic_job(&mut HookCx { agent: self }, job);
        self.scope.truncate(start);
        self.running()
    }

    /// HostEnqueueTimeoutJob ( timeoutJob, milliseconds ) (`#sec-hostenqueuetimeoutjob`) for the
    /// waiter whose promise is `promise`: the host runs the job in `realm` after `milliseconds`.
    /// A `milliseconds` that is NaN, infinite or negative (HOST-86 says non-negative and finite)
    /// is a broken invariant: the run ends in `Terminated(EngineFault)` and nothing is
    /// enqueued. Otherwise as [`Agent::enqueue_generic_job`].
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by Atomics.waitAsync, a later story")
    )]
    pub(crate) fn enqueue_timeout_job(
        &mut self,
        promise: ObjectRef,
        realm: Option<RealmRef>,
        milliseconds: f64,
    ) -> Completion<()> {
        self.running()?;
        if !(milliseconds.is_finite() && milliseconds >= 0.0) {
            return Err(self.fault());
        }
        let root = self.root_of_promise(promise)?;
        let job = Job::timeout(self.heap.key, realm, root);
        let start = self.scope.len();
        H::host_enqueue_timeout_job(&mut HookCx { agent: self }, job, milliseconds);
        self.scope.truncate(start);
        self.running()
    }

    /// The root a token holds for `promise`; a handle that is not live is a broken invariant.
    fn root_of_promise(&mut self, promise: ObjectRef) -> Completion<crate::value::Root> {
        let value = Value::Object(promise);
        if self.heap.check_value(value).is_err() {
            return Err(self.fault());
        }
        Ok(self.heap.roots.add(value))
    }

    /// The timeout of a waiter (`#sec-hostenqueuetimeoutjob`: the job's steps remove the waiter
    /// from the waiter list and resolve its promise with `"timed-out"`). There is no waiter list
    /// yet, so it answers `Ok(())` and changes nothing; `story:atomics-wait-notify-and-wait-async`
    /// writes the body.
    pub(crate) fn time_out_waiter(&mut self, _promise: ObjectRef) -> Completion<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::hooks::test_host::limits;
    use super::super::hooks::{Job, JobKind, WaitResult};
    use super::super::limits::{Limits, Seeds};
    use super::{Agent, Host, HostError, Outcome};
    use crate::host::{HookCx, PromiseState};
    use crate::value::{ObjectRef, Realm, RealmRef, Root, Value};
    use crate::{LoadRequest, Termination};
    use alloc::string::String;
    use alloc::vec::Vec;

    /// A host whose generic and timeout hooks record every token they receive.
    #[derive(Default)]
    struct Recording {
        generic: Vec<Job>,
        timeout: Vec<(Job, f64)>,
    }

    impl Host for Recording {
        fn host_enqueue_generic_job(cx: &mut HookCx<'_, Self>, job: Job) {
            cx.host_mut().generic.push(job);
        }
        fn host_enqueue_timeout_job(cx: &mut HookCx<'_, Self>, job: Job, milliseconds: f64) {
            cx.host_mut().timeout.push((job, milliseconds));
        }
        fn host_enqueue_finalization_registry_cleanup_job(_cx: &mut HookCx<'_, Self>, _job: Job) {}
        fn host_load_imported_module(_cx: &mut HookCx<'_, Self>, _request: LoadRequest) {}
        fn host_system_utc_epoch_nanoseconds(
            _cx: &mut HookCx<'_, Self>,
            _global: ObjectRef,
        ) -> i128 {
            0
        }
    }

    /// An agent with `limits` and a realm made with no setup closure.
    fn setup_with(limits: Limits) -> (Agent<Recording>, Realm) {
        let seeds = Seeds {
            hash_key: [1; 16],
            random_seed: [2; 32],
        };
        let mut agent = Agent::new(Recording::default(), limits, seeds).unwrap();
        let Ok(Outcome::Normal(realm)) = agent.create_realm(None, None) else {
            panic!("create_realm refused");
        };
        (agent, realm)
    }

    fn setup() -> (Agent<Recording>, Realm) {
        setup_with(limits())
    }

    /// A pending promise of `realm`: a root that keeps it alive, and its handle.
    fn pending_promise(agent: &mut Agent<Recording>, realm: &Realm) -> (Root, ObjectRef) {
        agent
            .with_cx(realm, |cx| {
                let capability = cx.new_promise_capability().unwrap();
                let root = cx.root(Value::Object(capability.promise)).unwrap();
                (root, capability.promise)
            })
            .unwrap()
    }

    /// The scoped handle of `realm`, as a hook receives it.
    fn realm_ref(agent: &Agent<Recording>, realm: &Realm) -> RealmRef {
        RealmRef {
            handle: agent.heap.roots.get_realm(&realm.0).unwrap(),
        }
    }

    /// The text a fulfilled promise holds as its value.
    fn fulfilled_text(agent: &mut Agent<Recording>, realm: &Realm, promise: &Root) -> String {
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

    fn is_pending(agent: &mut Agent<Recording>, promise: &Root) -> bool {
        matches!(agent.promise_state(promise).unwrap(), PromiseState::Pending)
    }

    /// The records of the object arena that are live.
    fn live_objects(agent: &Agent<Recording>) -> usize {
        let mut count = 0;
        let mut from = 0;
        while let Some(handle) = agent.heap.objects.next_from(from, |_| true) {
            count += 1;
            from = usize::try_from(handle.index).unwrap() + 1;
        }
        count
    }

    /// HostEnqueueGenericJob (`#sec-hostenqueuegenericjob`): the token the host gets is a
    /// `Generic` job of the realm of the call, and nothing is fulfilled until the host runs it.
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
        let jobs = core::mem::take(&mut agent.host_mut().generic);
        assert_eq!(jobs.len(), 2);
        assert!(
            is_pending(&mut agent, &ok),
            "nothing is fulfilled before run_job"
        );
        assert!(is_pending(&mut agent, &late));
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

    /// HostEnqueueTimeoutJob (`#sec-hostenqueuetimeoutjob`): the milliseconds reach the hook
    /// as given; one that is not non-negative and finite (HOST-86) enqueues nothing and ends
    /// the run in `Terminated(EngineFault)`; the job runs to `Normal(())`, and the promise
    /// stays pending here (`time_out_waiter` has no waiter list yet).
    #[test]
    fn a_timeout_job_carries_finite_milliseconds_and_runs_to_normal() {
        let (mut agent, realm) = setup();
        let at = realm_ref(&agent, &realm);
        let (promise, object) = pending_promise(&mut agent, &realm);
        agent.enqueue_timeout_job(object, Some(at), 250.5).unwrap();
        assert!(agent.host().generic.is_empty());
        let mut jobs = core::mem::take(&mut agent.host_mut().timeout);
        assert_eq!(jobs.len(), 1);
        let (job, milliseconds) = jobs.remove(0);
        assert_eq!(milliseconds, 250.5);
        assert_eq!(job.kind(), JobKind::Timeout);
        assert_eq!(job.realm(), Some(at));
        let outcome = agent.run_job(job).unwrap();
        assert!(matches!(outcome, Outcome::Normal(())), "{outcome:?}");
        assert!(is_pending(&mut agent, &promise));
        agent.enqueue_timeout_job(object, Some(at), 0.0).unwrap();
        assert_eq!(agent.host().timeout.len(), 1);
        for bad in [f64::NAN, -1.0, f64::INFINITY] {
            let (mut agent, realm) = setup();
            let at = realm_ref(&agent, &realm);
            let (_promise, object) = pending_promise(&mut agent, &realm);
            let refused = agent.enqueue_timeout_job(object, Some(at), bad);
            assert!(
                matches!(
                    refused,
                    Err(crate::host::outcome::Abrupt::Terminated(
                        Termination::EngineFault
                    ))
                ),
                "{bad}: {refused:?}"
            );
            assert!(agent.host().timeout.is_empty(), "{bad} reached the hook");
        }
    }

    /// A token dropped unrun drops its root: with the host's own root of the promise gone too,
    /// the promise is collected, and the heap holds the objects it held before the promise was
    /// made. While the token lives it keeps the promise alive.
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
        drop(core::mem::take(&mut agent.host_mut().generic));
        agent.collect().unwrap();
        assert!(agent.heap.objects.get(object.handle).is_err());
        assert_eq!(live_objects(&agent), before);
    }

    /// HOST-192's released realm, which the interface cannot make (a `Realm` is released only by
    /// its drop): the realm of a token is collected once its `Realm` is dropped, and `run_job`
    /// of the token answers `Err(StaleHandle)`, runs nothing and leaves the promise pending;
    /// the agent answers afterwards.
    #[test]
    fn run_job_of_a_released_realm_answers_stale_handle_and_runs_nothing() {
        let (mut agent, realm) = setup();
        let (doomed, doomed_realm) = {
            let Ok(Outcome::Normal(second)) = agent.create_realm(None, None) else {
                panic!("create_realm refused");
            };
            let at = realm_ref(&agent, &second);
            (at, second)
        };
        let (promise, object) = pending_promise(&mut agent, &realm);
        agent
            .enqueue_generic_job(object, WaitResult::Ok, Some(doomed))
            .unwrap();
        drop(doomed_realm);
        agent.collect().unwrap();
        assert!(agent.heap.realms.get(doomed.handle).is_err());
        let jobs = core::mem::take(&mut agent.host_mut().generic);
        assert_eq!(jobs.len(), 1);
        for job in jobs {
            assert_eq!(agent.run_job(job).unwrap_err(), HostError::StaleHandle);
        }
        assert!(is_pending(&mut agent, &promise));
        let at = realm_ref(&agent, &realm);
        agent
            .enqueue_generic_job(object, WaitResult::Ok, Some(at))
            .unwrap();
        for job in core::mem::take(&mut agent.host_mut().generic) {
            assert!(matches!(agent.run_job(job).unwrap(), Outcome::Normal(())));
        }
        assert_eq!(fulfilled_text(&mut agent, &realm, &promise), "ok");
    }

    /// A job, generic or timeout, is an entry that spends at least one step: with
    /// `steps_per_entry` of 0 it ends in `Terminated(StepBudget)` with its promise pending, and
    /// the next entry, with a budget of one step, runs to its end and has spent exactly that
    /// step.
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
        let mut jobs = core::mem::take(&mut agent.host_mut().generic);
        let mut timeouts = core::mem::take(&mut agent.host_mut().timeout);
        agent.limits.steps_per_entry = 0;
        let stopped = agent.run_job(jobs.remove(0)).unwrap();
        assert!(
            matches!(stopped, Outcome::Terminated(Termination::StepBudget)),
            "{stopped:?}"
        );
        assert!(is_pending(&mut agent, &first));
        let stopped = agent.run_job(timeouts.remove(0).0).unwrap();
        assert!(
            matches!(stopped, Outcome::Terminated(Termination::StepBudget)),
            "{stopped:?}"
        );
        assert!(is_pending(&mut agent, &third));
        agent.limits.steps_per_entry = 1;
        let ran = agent.run_job(jobs.remove(0)).unwrap();
        assert!(matches!(ran, Outcome::Normal(())), "{ran:?}");
        assert_eq!(agent.last_entry_steps(), Ok(1));
        assert_eq!(fulfilled_text(&mut agent, &realm, &second), "ok");
        assert!(is_pending(&mut agent, &first));
    }
}

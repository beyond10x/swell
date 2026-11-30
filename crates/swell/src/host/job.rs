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
    /// marked and the host holding no job of it hands the host a new job for them, whether or not
    /// it freed a target. The cell removed before the call is lost when the call cannot be made:
    /// a job cut by the step or the memory budget between the removal and the callback's first
    /// instruction, and a callback that is a revoked Proxy, lose that one cell, never more than
    /// one for a job.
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
    ///
    /// A termination cuts the job where it stands, as it cuts any entry (HOST-151 and HOST-208:
    /// a builtin async function cut by a budget leaves its promise pending for good). The
    /// answer is the termination; the token is spent; the agent stays `Alive`; the promise is
    /// settled or pending, never anything between; the reactions that reached
    /// `host_enqueue_promise_job` are the first of the promise's list, in its order and each
    /// once, and the rest of the list is not run (FulfillPromise queues them one by one, each
    /// charging a step and its bytes); the token's root is released; and the bytes after one
    /// collection are balanced. A host that needs every reaction gives the job's entry a step
    /// budget above the count of reactions.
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
    ///
    /// One token per promise is the caller's duty: the job fulfils the promise, and
    /// FulfillPromise asserts it is pending, so a second token of a promise the first one
    /// fulfilled ends, when the host runs it, in `Terminated(EngineFault)` and faults the
    /// agent. Atomics.waitAsync makes a promise per waiter and so keeps the duty.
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
mod tests;

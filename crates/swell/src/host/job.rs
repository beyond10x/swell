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
//! An entry is matched with an arm for each variant of the work, never with a wildcard.

use super::agent::Agent;
use super::hooks::{Job, JobWork};
use super::outcome::Completion;
use super::{Host, HostError, Outcome};
use crate::value::{ObjectRef, Value};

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
}

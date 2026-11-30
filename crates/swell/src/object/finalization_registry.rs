//! FinalizationRegistry instances (ECMA-262 26.2.4, `#sec-properties-of-finalization-registry-instances`),
//! written by `story:finalization-registry-and-cleanup-jobs`.
//!
//! A FinalizationRegistry is the kind [`FinalizationRegistry`]: its [[Realm]] (the current realm of
//! the constructor call), its [[CleanupCallback]] (a JobCallback Record) and its [[Cells]], a list
//! in registration order. A cell ([`FinalizationCell`]) holds [[WeakRefTarget]], [[HeldValue]] and
//! [[UnregisterToken]]: the target and the token are weak (`None` once cleared), the held value
//! strong. The kind lies in a box, charged with the object before either exists (the slot's owned
//! bytes, which the sweep that frees the object credits); the box's charge includes the bytes of
//! one `Job`, its root slot and the flag below ([`JOB_RESERVE_BYTES`], [`OUTSTANDING_BYTES`]):
//! the collector allocates and charges nothing, so the bytes of the job its pass may hand to the
//! host are charged with the registry. The registry has at most one job at a time (below), and
//! the job's root keeps the registry alive for as long as the job exists, so those bytes cover
//! every job there is. The cells lie in a `ChargedVec`, whose capacity is charged before it
//! grows and credited, with the list, when the last cell goes.
//!
//! The collector holds the targets and the tokens weakly (`heap/collect.rs`):
//! [`FinalizationRegistry::trace`] reports the held values, the callback and its [[HostDefined]]
//! and the realm, no target and no token. After marking, [`FinalizationRegistry::clear_unmarked`]
//! empties each cell's target and token that is not marked and sets the registry's `emptied` flag
//! when a cell has an empty target, new or left by a job that did not take it; after the sweep
//! [`Agent::enqueue_cleanup_jobs`] hands the host one `Job` for each flagged registry, in slot
//! order, unless the host holds a job of that registry that is neither run nor dropped (HOST-130).
//! A job that is dropped, or ends in a throw, a step budget or a memory budget, leaves its cells
//! in the registry, and the next collection that finds the registry marked offers a new job for
//! them; the registry sees a job go through the flag [`OutstandingJob`] clears when it drops.
//! A registry that is not marked is swept with its cells and calls nothing.
//!
//! A job walks the cells once, front to back ([`Agent::next_emptied_cell`]): a cell it takes, and
//! a cell a callback `unregister`s while the job runs, is marked `gone` in place and the list is
//! closed over the marks once when the job ends, so the job moves each cell at most once, and the
//! callbacks of a job run in registration order; a cell a collection empties behind the walk is
//! left for the next job. Each cell looked at costs one step.
//!
//! The kind takes every internal method by its ordinary arm (`object/mod.rs`).

use alloc::boxed::Box;
use alloc::rc::Rc;
use core::cell::Cell;

use crate::heap::accounting::{Charge, ChargedVec};
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark, Stale};
use crate::host::agent::Agent;
use crate::host::hooks::{Job, OUTSTANDING_BYTES, OutstandingJob};
use crate::host::outcome::Completion;
use crate::host::{HookCx, Host, Termination};
use crate::object::promise::{HOST_DEFINED_BYTES, JobCallback};
use crate::object::weak_collection::WeakKey;
use crate::object::{ObjectKind, ObjectRecord};
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, RealmRef, Value};

/// The bytes of the root slot a job holds for its registry, an upper bound of the slot and its
/// entry on the free list of the root table.
const ROOT_SLOT_BYTES: u64 = 48;

/// What a registry reserves, with its own box, for the one `Job` it has at a time: the job and
/// its root slot.
pub(crate) const JOB_RESERVE_BYTES: u64 = (size_of::<Job>() as u64) + ROOT_SLOT_BYTES;

/// A cell of a registry (`#sec-properties-of-finalization-registry-instances`).
pub(crate) struct FinalizationCell {
    /// [[WeakRefTarget]]: `None` once the collector emptied it.
    target: Option<WeakKey>,
    /// [[HeldValue]], strong.
    held: Value,
    /// [[UnregisterToken]]: `None` when there was none, or once the collector cleared it.
    token: Option<WeakKey>,
    /// A job took the cell, or `unregister` removed it while a job ran: it is out of [[Cells]]
    /// and goes from the list when the job ends. Its fields are empty.
    gone: bool,
}

impl FinalizationCell {
    /// The cell as the walk of a job leaves it: out of [[Cells]], holding nothing.
    fn remove(&mut self) -> Value {
        self.target = None;
        self.token = None;
        self.gone = true;
        core::mem::replace(&mut self.held, Value::Undefined)
    }
}

/// The slots of a FinalizationRegistry.
pub(crate) struct FinalizationRegistry {
    /// [[Realm]]: the realm record of the constructor call.
    realm: Handle,
    /// [[CleanupCallback]].
    callback: JobCallback,
    /// [[Cells]], in registration order.
    cells: ChargedVec<FinalizationCell>,
    /// Whether the last collection that marked the registry found a cell with an empty target
    /// that is not `gone`, and no job of the registry outstanding.
    pub(crate) emptied: bool,
    /// Whether the host holds a job of this registry that is neither run nor dropped: set when
    /// the job is made, cleared by the drop of its [`OutstandingJob`].
    outstanding: Rc<Cell<bool>>,
    /// A job of this registry walks the cells: `unregister` marks cells `gone` instead of
    /// closing the list.
    running: bool,
    /// The index of the next cell the walk of the running job looks at.
    scan: usize,
    /// The counting build: the cells moved in the list by `unregister` and by the close of a job.
    #[cfg(test)]
    pub(crate) moves: u64,
    /// The planted fault of the tests of the collector: keep the handle of a target the sweep
    /// frees in its cell.
    #[cfg(test)]
    keeps_stale_target: bool,
}

impl FinalizationRegistry {
    /// An empty registry of the realm `realm` that calls `callback`.
    pub(crate) fn new(realm: Handle, callback: JobCallback) -> FinalizationRegistry {
        FinalizationRegistry {
            realm,
            callback,
            cells: ChargedVec::new(),
            emptied: false,
            outstanding: Rc::new(Cell::new(false)),
            running: false,
            scan: 0,
            #[cfg(test)]
            moves: 0,
            #[cfg(test)]
            keeps_stale_target: false,
        }
    }

    /// The bytes of the box of the kind, of the box of a [[HostDefined]] its callback may hold, of
    /// the flag of its job and of that job with its root slot, charged with the object.
    pub(crate) fn box_bytes() -> u64 {
        u64::try_from(size_of::<FinalizationRegistry>())
            .unwrap_or(u64::MAX)
            .saturating_add(HOST_DEFINED_BYTES)
            .saturating_add(OUTSTANDING_BYTES)
            .saturating_add(JOB_RESERVE_BYTES)
    }

    /// Kind site of the collector: the held value of each cell, the callback with its
    /// [[HostDefined]] and the realm; no target and no token. Allocates nothing.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("object/finalization_registry.rs FinalizationRegistry::trace");
        mark.saw_registry();
        mark.push(Item::Realm(self.realm));
        self.callback.trace(mark);
        for cell in &self.cells {
            mark.value(cell.held);
        }
    }

    /// For the collector, before its pass that changes records: whether every target and token
    /// of every cell names a record that is alive, an object by `objects` and a Symbol by
    /// `symbols`. A cell keeps no handle of a record freed in an earlier collection (the pass
    /// of that collection emptied it), so one that does is a broken invariant. Allocates nothing.
    pub(crate) fn handles_alive(
        &self,
        objects: &dyn Fn(Handle) -> bool,
        symbols: &dyn Fn(Handle) -> bool,
    ) -> bool {
        let alive = |key: Option<WeakKey>| match key {
            None => true,
            Some(WeakKey::Object(handle)) => objects(handle),
            Some(WeakKey::Symbol(handle)) => symbols(handle),
        };
        self.cells
            .iter()
            .all(|cell| alive(cell.target) && alive(cell.token))
    }

    /// For the collector's pass after the mark phase: empty the target and the token of each
    /// cell that is not marked, an object by `objects` and a Symbol by `symbols`, and set
    /// `emptied` when a cell that is not `gone` has an empty target (one emptied now, or left by
    /// a job that did not take it) and the host holds no job of the registry; answer `emptied`.
    /// Allocates nothing.
    pub(crate) fn clear_unmarked(
        &mut self,
        objects: &dyn Fn(Handle) -> bool,
        symbols: &dyn Fn(Handle) -> bool,
    ) -> bool {
        let marked = |key: WeakKey| match key {
            WeakKey::Object(handle) => objects(handle),
            WeakKey::Symbol(handle) => symbols(handle),
        };
        #[cfg(test)]
        let keeps_stale_target = self.keeps_stale_target;
        let mut emptied = false;
        for cell in self.cells.iter_mut() {
            #[cfg(test)]
            if keeps_stale_target {
                continue;
            }
            if let Some(target) = cell.target
                && !marked(target)
            {
                cell.target = None;
            }
            if let Some(token) = cell.token
                && !marked(token)
            {
                cell.token = None;
            }
            if cell.target.is_none() && !cell.gone {
                emptied = true;
            }
        }
        self.emptied = emptied && !self.outstanding.get();
        self.emptied
    }

    /// The realm record and the guard of the job the registry gets now: the flag of its job is
    /// set, and the guard clears it when the job drops.
    fn take_job_parts(&mut self) -> (Handle, OutstandingJob) {
        self.emptied = false;
        (self.realm, OutstandingJob::set(&self.outstanding))
    }

    /// A callback of the registry as a new JobCallback Record: the same [[Callback]] and a second
    /// holder of the [[HostDefined]]. For the run of a cleanup job, which cannot borrow the
    /// registry while the callback runs.
    pub(crate) fn callback_copy(&self) -> (JobCallback, bool) {
        let host_defined = self.callback.host_defined();
        let held = host_defined.is_some();
        (JobCallback::new(self.callback.callback, host_defined), held)
    }

    /// Plant the fault "keep the handle of a target the sweep frees" for the tests of the
    /// collector.
    #[cfg(test)]
    pub(crate) fn plant_keeps_stale_target(&mut self) {
        self.keeps_stale_target = true;
    }

    /// Whether the cell `index` is empty and not yet run, for the tests.
    #[cfg(test)]
    pub(crate) fn target_of(&self, index: usize) -> Option<WeakKey> {
        self.cells.get(index).and_then(|cell| cell.target)
    }
}

impl<H: Host> Agent<H> {
    /// OrdinaryCreateFromConstructor ( constructor, "%FinalizationRegistry.prototype%", «
    /// [[Realm]], [[CleanupCallback]], [[Cells]] » ) with the slots set as
    /// `FinalizationRegistry ( cleanupCallback )` does (`#sec-finalization-registry-cleanup-callback`,
    /// steps 3 to 6): [[Realm]] the current realm, [[CleanupCallback]] HostMakeJobCallback of
    /// `callback`, [[Cells]] empty. The box of the kind is charged with the object before either
    /// exists; over the budget the run ends in `Terminated(MemoryBudget)`.
    pub(crate) fn create_finalization_registry(
        &mut self,
        constructor: ObjectRef,
        callback: ObjectRef,
    ) -> Completion<ObjectRef> {
        let prototype = self.get_prototype_from_constructor(
            constructor,
            Intrinsic::FinalizationRegistryPrototype,
        )?;
        let realm = self.current_realm()?;
        let callback = self.host_make_job_callback(callback)?;
        let registry = FinalizationRegistry::new(realm, callback);
        let record = ObjectRecord::new(
            Some(prototype),
            ObjectKind::FinalizationRegistry(Box::new(registry)),
        );
        match self
            .heap
            .new_object(record, FinalizationRegistry::box_bytes())
        {
            Ok(object) => Ok(object),
            Err(_) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// The FinalizationRegistry that `value` is, or the `TypeError` of RequireInternalSlot (
    /// value, [[Cells]] ) (`#sec-requireinternalslot`); `method` names the caller in the message.
    pub(crate) fn finalization_registry_of(
        &mut self,
        value: Value,
        method: &str,
    ) -> Completion<ObjectRef> {
        if let Value::Object(object) = value
            && matches!(
                &self.engine_object(object)?.kind,
                ObjectKind::FinalizationRegistry(_)
            )
        {
            return Ok(object);
        }
        let message = alloc::format!("{method} requires that 'this' be a FinalizationRegistry");
        Err(self.throw_error(crate::host::ErrorKind::TypeError, &message))
    }

    /// Run `operation` on the registry `registry`, checked by the caller; any other object is a
    /// broken invariant. The operation runs no code.
    fn with_registry<T>(
        &mut self,
        registry: ObjectRef,
        operation: impl FnOnce(&mut FinalizationRegistry) -> T,
    ) -> Completion<T> {
        let answer = match self.heap.objects.get_mut(registry.handle) {
            Ok(ObjectRecord {
                kind: ObjectKind::FinalizationRegistry(found),
                ..
            }) => Some(operation(found)),
            _ => None,
        };
        answer.ok_or_else(|| self.fault())
    }

    /// Append the cell « `target`, `held`, `token` » to the registry (`#sec-finalization-registry.prototype.register`,
    /// steps 6 and 7): the growth of the list is charged before the cell is made (the bytes of
    /// the registry's job were charged with the registry). Over the budget the run ends in
    /// `Terminated(MemoryBudget)` and nothing stays charged. A cell made while a job of the
    /// registry runs lies behind the cells the job walks.
    pub(crate) fn finalization_registry_register(
        &mut self,
        registry: ObjectRef,
        target: WeakKey,
        held: Value,
        token: Option<WeakKey>,
    ) -> Completion<()> {
        let cell = FinalizationCell {
            target: Some(target),
            held,
            token,
            gone: false,
        };
        let mut cells = self.with_registry(registry, |found| core::mem::take(&mut found.cells))?;
        let pushed = self.push_vec(&mut cells, cell);
        self.with_registry(registry, |found| found.cells = cells)?;
        pushed
    }

    /// The steps of `FinalizationRegistry.prototype.unregister` after the checks
    /// (`#sec-finalization-registry.prototype.unregister`, steps 4 and 5): every cell whose token
    /// is `token` is removed, in a pass that keeps the order of the others, and the answer is
    /// whether any was. Each cell visited costs a step, charged before the visit; a termination
    /// leaves the cells visited so far removed and the others as they were. While a job of the
    /// registry runs, the cells are marked `gone` in place instead, and the job closes the list
    /// when it ends: a running job keeps the cells removed behind its cursor until it ends, so an
    /// `unregister` in each of its callbacks also visits those, and the steps of a job with
    /// such a call in every callback grow with the square of the cells (60 cells cost 4,980 steps,
    /// 240 cells 63,120), the draft's linear walk of `unregister` repeated for each callback.
    pub(crate) fn finalization_registry_unregister(
        &mut self,
        registry: ObjectRef,
        token: WeakKey,
    ) -> Completion<bool> {
        let mut cells = self.with_registry(registry, |found| core::mem::take(&mut found.cells))?;
        let running = self.with_registry(registry, |found| found.running)?;
        let mut kept = 0;
        let mut read = 0;
        let mut removed = 0;
        let mut stopped = None;
        while read < cells.len() {
            if let Err(abrupt) = self.charge_steps(1) {
                stopped = Some(abrupt);
                break;
            }
            let matches = cells
                .get(read)
                .is_some_and(|cell| !cell.gone && cell.token == Some(token));
            if running {
                if matches && let Some(cell) = cells.get_mut(read) {
                    cell.remove();
                    removed += 1;
                }
            } else if !matches {
                if kept != read {
                    cells.swap(kept, read);
                }
                kept += 1;
            }
            read += 1;
        }
        let mut moves = 0;
        if !running {
            // The cells removed lie at `kept..read`: bring them behind the cells not visited,
            // and drop them.
            removed = read - kept;
            if let Some(tail) = cells.get_mut(kept..) {
                tail.rotate_left(removed);
                moves = tail.len();
            }
            let length = cells.len().saturating_sub(removed);
            cells.truncate(length);
        }
        let list = if cells.is_empty() {
            drop(cells);
            ChargedVec::new()
        } else {
            cells
        };
        self.with_registry(registry, |found| {
            found.cells = list;
            #[cfg(test)]
            {
                found.moves += u64::try_from(moves + kept).unwrap_or(u64::MAX);
            }
            #[cfg(not(test))]
            let _ = moves;
        })?;
        match stopped {
            Some(abrupt) => Err(abrupt),
            None => Ok(removed > 0),
        }
    }

    /// The start of the walk of a cleanup job over `registry`: the walk starts at the first
    /// cell, and `unregister` marks cells `gone` in place until [`Agent::end_cleanup`].
    pub(crate) fn begin_cleanup(&mut self, registry: ObjectRef) -> Completion<()> {
        self.with_registry(registry, |found| {
            found.running = true;
            found.scan = 0;
        })
    }

    /// For CleanupFinalizationRegistry: the next cell of `registry`, in registration order, whose
    /// target is empty: it is removed (marked `gone`) and its held value answered, `None` when
    /// the walk has no cell left. The walk goes forward from where the last call stopped, so a
    /// job looks at each cell once; each cell looked at costs a step, charged before it is
    /// looked at, so a termination leaves the cell, and every cell behind it, in the registry.
    pub(crate) fn next_emptied_cell(&mut self, registry: ObjectRef) -> Completion<Option<Value>> {
        loop {
            let at = self.with_registry(registry, |found| {
                found.cells.get(found.scan).map(|_| found.scan)
            })?;
            if at.is_none() {
                return Ok(None);
            }
            self.charge_steps(1)?;
            let taken = self.with_registry(registry, |found| {
                let index = found.scan;
                found.scan += 1;
                found
                    .cells
                    .get_mut(index)
                    .filter(|cell| cell.target.is_none() && !cell.gone)
                    .map(FinalizationCell::remove)
            })?;
            if taken.is_some() {
                return Ok(taken);
            }
        }
    }

    /// The end of the walk of a cleanup job, on every way out of it: the list is closed over the
    /// cells marked `gone`, each cell moved at most once and none charged a step, and a list left
    /// with no cell is dropped with its charge.
    pub(crate) fn end_cleanup(&mut self, registry: ObjectRef) -> Completion<()> {
        self.with_registry(registry, |found| {
            found.running = false;
            found.scan = 0;
            let mut kept = 0;
            for read in 0..found.cells.len() {
                let stays = found.cells.get(read).is_some_and(|cell| !cell.gone);
                if stays {
                    if kept != read {
                        found.cells.swap(kept, read);
                        #[cfg(test)]
                        {
                            found.moves += 1;
                        }
                    }
                    kept += 1;
                }
            }
            found.cells.truncate(kept);
            if found.cells.is_empty() {
                found.cells = ChargedVec::new();
            }
        })
    }

    /// The copy of the callback of `registry` for a run of its cleanup job, with its
    /// [[HostDefined]]'s box charged while the copy lives: the charge is the second answer.
    /// Over the budget the run ends in `Terminated(MemoryBudget)`.
    pub(crate) fn cleanup_callback(
        &mut self,
        registry: ObjectRef,
    ) -> Completion<(JobCallback, Charge)> {
        let (callback, held) = self.with_registry(registry, |found| found.callback_copy())?;
        let mut charge = Charge::default();
        if held
            && charge
                .grow(&mut self.heap.accounting, HOST_DEFINED_BYTES)
                .is_err()
        {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        Ok((callback, charge))
    }

    /// After a collection's sweep: for each registry whose `emptied` flag a pass set (it has a
    /// cell with an empty target and the host holds no job of it), in slot order, clear the flag,
    /// make a `Job` that holds the registry (a root) and the guard that marks the registry as
    /// having a job, and call `host_enqueue_finalization_registry_cleanup_job` with it: once for
    /// the registry in the collection (HOST-130). The bytes of the job and its root slot are the
    /// registry's own. The hook runs no code. A registry record that the walk finds and cannot
    /// read again is a stale handle.
    pub(crate) fn enqueue_cleanup_jobs(&mut self) -> Result<(), Stale> {
        let mut from = 0;
        while let Some(handle) = self.heap.objects.next_from(from, |record| {
            matches!(&record.kind, ObjectKind::FinalizationRegistry(found) if found.emptied)
        }) {
            from = usize::try_from(handle.index)
                .unwrap_or(usize::MAX)
                .saturating_add(1);
            let Ok(ObjectRecord {
                kind: ObjectKind::FinalizationRegistry(found),
                ..
            }) = self.heap.objects.get_mut(handle)
            else {
                return Err(Stale);
            };
            let (realm, outstanding) = found.take_job_parts();
            let root = self.heap.roots.add(Value::Object(ObjectRef { handle }));
            let job = Job::cleanup(
                self.heap.key,
                RealmRef { handle: realm },
                root,
                outstanding,
            );
            let start = self.scope.len();
            H::host_enqueue_finalization_registry_cleanup_job(&mut HookCx { agent: self }, job);
            self.scope.truncate(start);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::FinalizationRegistry;
    use crate::host::hooks::test_host;
    use crate::host::hooks::test_host::NoHooks;
    use crate::object::ordinary::Ordinary;
    use crate::object::promise::JobCallback;
    use crate::object::weak_collection::WeakKey;
    use crate::object::{ObjectKind, ObjectRecord};
    use crate::value::{ObjectRef, Value};
    use crate::{Agent, Outcome, Termination};
    use alloc::boxed::Box;

    /// A new ordinary object with no prototype.
    fn ordinary(agent: &mut Agent<NoHooks>) -> ObjectRef {
        let record = ObjectRecord::new(None, ObjectKind::Ordinary(Ordinary::for_test()));
        agent.heap.new_object(record, 0).unwrap()
    }

    /// The registry of `registry`.
    fn registry_of(agent: &mut Agent<NoHooks>, registry: ObjectRef) -> &mut FinalizationRegistry {
        match &mut agent.heap.objects.get_mut(registry.handle).unwrap().kind {
            ObjectKind::FinalizationRegistry(found) => found,
            _ => panic!("{registry:?} is no registry"),
        }
    }

    /// The test of the stale handle: a registry with one cell whose target nothing else reaches
    /// loses it in the first collection, which frees the target, and the second collection is
    /// as normal as the first. With the planted fault "keep the handle of a target the sweep
    /// frees" the cell keeps the handle, the first collection frees the target all the same, and
    /// the second answers `Terminated(EngineFault)` at the pass, before it sweeps anything: the
    /// collector never reads the freed slot, and never another object that took its place.
    #[test]
    fn a_planted_stale_cell_target_ends_the_run_in_an_engine_fault() {
        for planted in [false, true] {
            let (mut agent, realm) = test_host::agent_with_realm();
            let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
            let callback = ordinary(&mut agent);
            let target = ordinary(&mut agent);
            let registry = FinalizationRegistry::new(realm, JobCallback::new(callback, None));
            let record =
                ObjectRecord::new(None, ObjectKind::FinalizationRegistry(Box::new(registry)));
            let registry = agent
                .heap
                .new_object(record, FinalizationRegistry::box_bytes())
                .unwrap();
            agent
                .finalization_registry_register(
                    registry,
                    WeakKey::Object(target.handle),
                    Value::Number(1.0),
                    None,
                )
                .unwrap();
            if planted {
                registry_of(&mut agent, registry).plant_keeps_stale_target();
            }
            let _roots = [agent.heap.roots.add(Value::Object(registry))];
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            assert!(
                agent.heap.objects.get(target.handle).is_err(),
                "the target is freed"
            );
            let kept = registry_of(&mut agent, registry).target_of(0);
            assert_eq!(
                kept.is_some(),
                planted,
                "the cell keeps the target only if planted"
            );
            let second = agent.collect();
            if planted {
                assert!(
                    matches!(second, Ok(Outcome::Terminated(Termination::EngineFault))),
                    "{second:?}"
                );
            } else {
                assert!(matches!(second, Ok(Outcome::Normal(_))), "{second:?}");
            }
        }
    }

    /// A registry in a new agent with `dead` cells whose targets nothing reaches and `live` cells
    /// whose targets a root holds, alternating (a dead one first) as far as both last, then the
    /// rest, each with its position as the held value, and the collection that empties the dead
    /// ones. The roots are answered so that they live as long as the test needs them.
    fn registry_after_a_collection(
        live: usize,
        dead: usize,
    ) -> (
        Agent<NoHooks>,
        ObjectRef,
        alloc::vec::Vec<crate::value::Root>,
    ) {
        let (mut agent, realm) = test_host::agent_with_realm();
        let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
        let callback = ordinary(&mut agent);
        let registry = FinalizationRegistry::new(realm, JobCallback::new(callback, None));
        let record = ObjectRecord::new(None, ObjectKind::FinalizationRegistry(Box::new(registry)));
        let registry = agent
            .heap
            .new_object(record, FinalizationRegistry::box_bytes())
            .unwrap();
        let mut roots = alloc::vec::Vec::new();
        roots.push(agent.heap.roots.add(Value::Object(registry)));
        let mut position = 0.0;
        for index in 0..live.max(dead) {
            for alive in [false, true] {
                let wanted = if alive { index < live } else { index < dead };
                if !wanted {
                    continue;
                }
                let target = ordinary(&mut agent);
                if alive {
                    roots.push(agent.heap.roots.add(Value::Object(target)));
                }
                agent
                    .finalization_registry_register(
                        registry,
                        WeakKey::Object(target.handle),
                        Value::Number(position),
                        None,
                    )
                    .unwrap();
                position += 1.0;
            }
        }
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        (agent, registry, roots)
    }

    /// One job's walk over `registry` by hand: `begin_cleanup`, `next_emptied_cell` until it
    /// answers `None`, `end_cleanup`; the held values it took, in order.
    fn walk(agent: &mut Agent<NoHooks>, registry: ObjectRef) -> alloc::vec::Vec<f64> {
        agent.begin_cleanup(registry).unwrap();
        let mut taken = alloc::vec::Vec::new();
        while let Some(held) = agent.next_emptied_cell(registry).unwrap() {
            let Value::Number(held) = held else {
                panic!("a held value that is no number");
            };
            taken.push(held);
        }
        agent.end_cleanup(registry).unwrap();
        taken
    }

    /// The job's walk moves each cell at most once, a count (`FinalizationRegistry::moves`),
    /// not a time: with `n` and `10 n` dead cells among as many live ones, the moves are at most
    /// the cells and 10x the cells move at most 10x as often; the cells are taken in
    /// registration order, and the list that remains holds the live cells only.
    #[test]
    fn a_walk_over_the_cells_moves_each_cell_at_most_once_and_keeps_the_order() {
        let mut counted = [0, 0];
        for (slot, each) in [100, 1_000].into_iter().enumerate() {
            let (mut agent, registry, _roots) = registry_after_a_collection(each, each);
            let taken = walk(&mut agent, registry);
            assert_eq!(taken.len(), each, "every dead cell is taken");
            assert!(
                taken.windows(2).all(|pair| pair[0] < pair[1]),
                "in registration order"
            );
            let moves = registry_of(&mut agent, registry).moves;
            assert!(
                moves <= u64::try_from(2 * each).unwrap(),
                "{each} dead among {each} live cells moved cells {moves} times"
            );
            counted[slot] = moves;
            let again = walk(&mut agent, registry);
            assert!(again.is_empty(), "the second walk finds nothing");
            assert_eq!(
                registry_of(&mut agent, registry).moves,
                moves,
                "a walk that takes nothing moves nothing"
            );
        }
        assert!(
            counted[1] <= 10 * counted[0] + 10,
            "10x the cells moved cells {} times after {}: not linear",
            counted[1],
            counted[0]
        );
    }

    /// `unregister` of a token over `n` and `10 n` cells moves cells a count linear in the cells
    /// (`FinalizationRegistry::moves`), and the list is left with the cells without that token.
    #[test]
    fn unregister_moves_each_cell_at_most_a_constant_number_of_times() {
        let mut counted = [0, 0];
        for (slot, each) in [100, 1_000].into_iter().enumerate() {
            let (mut agent, realm) = test_host::agent_with_realm();
            let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
            let callback = ordinary(&mut agent);
            let token = ordinary(&mut agent);
            let registry = FinalizationRegistry::new(realm, JobCallback::new(callback, None));
            let record =
                ObjectRecord::new(None, ObjectKind::FinalizationRegistry(Box::new(registry)));
            let registry = agent
                .heap
                .new_object(record, FinalizationRegistry::box_bytes())
                .unwrap();
            let _roots = [
                agent.heap.roots.add(Value::Object(registry)),
                agent.heap.roots.add(Value::Object(token)),
            ];
            for index in 0..2 * each {
                let target = ordinary(&mut agent);
                let tokened = index % 2 == 0;
                agent
                    .finalization_registry_register(
                        registry,
                        WeakKey::Object(target.handle),
                        Value::Number(f64::from(u32::try_from(index).unwrap())),
                        tokened.then_some(WeakKey::Object(token.handle)),
                    )
                    .unwrap();
            }
            let removed = agent
                .finalization_registry_unregister(registry, WeakKey::Object(token.handle))
                .unwrap();
            assert!(removed);
            let moves = registry_of(&mut agent, registry).moves;
            assert!(
                moves <= u64::try_from(4 * each).unwrap(),
                "{} cells moved {moves} times",
                2 * each
            );
            counted[slot] = moves;
        }
        assert!(
            counted[1] <= 10 * counted[0] + 10,
            "10x the cells moved cells {} times after {}: not linear",
            counted[1],
            counted[0]
        );
    }
}

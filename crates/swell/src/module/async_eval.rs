//! The asynchronous evaluation of a module graph (ECMA-262 16.2.1.6.1.3): the state of
//! `#sec-cyclic-module-records`, Table 44 ([[AsyncEvaluationOrder]], [[AsyncParentModules]],
//! [[PendingAsyncDependencies]]; [[HasTLA]] is the code's `async_slot`), ExecuteAsyncModule
//! (`#sec-execute-async-module`), GatherAvailableAncestors (`#sec-gather-available-ancestors`),
//! AsyncModuleExecutionFulfilled (`#sec-async-module-execution-fulfilled`) and
//! AsyncModuleExecutionRejected (`#sec-async-module-execution-rejected`);
//! `docs/design/engine.md`, decision 3, "Modules", item 4. Created empty by
//! `story:module-records-loading-and-module-runs`; filled by `story:top-level-await`, whose
//! branches of InnerModuleEvaluation (`evaluate.rs`) call into this file.
//!
//! The state. [`AsyncState`] holds [[AsyncEvaluationOrder]] (0 for unset, `u64::MAX` for
//! done, else the number IncrementModuleAsyncEvaluationCount gave), [[PendingAsyncDependencies]]
//! and [[AsyncParentModules]], a list charged by its capacity before it grows and credited when
//! the record drops. [[TopLevelCapability]] is the cycle root's, in `LinkState` (`link.rs`),
//! made and settled with no call (`evaluate.rs`, "The promise"). The number of
//! IncrementModuleAsyncEvaluationCount is the agent's counter of module walks
//! ([`Agent::next_module_walk`]): it only grows, so a number it hands out is larger than every
//! number before it, which is all the draft reads of [[AsyncEvaluationOrder]] (its sort).
//!
//! ExecuteAsyncModule. The body of a module with [[HasTLA]] is compiled as an `async` function's
//! (`swell_compiler`, `statement.rs`): `AsyncStart` makes the capability of steps 3 and 9 (a
//! promise of `%Promise.prototype%` and its resolving functions, `interp/async_function.rs`),
//! and in a module body (a frame with no function) also makes onFulfilled and onRejected, the
//! built-in functions `BuiltinId::AsyncModule` with the slots `Slots::AsyncModule` that hold the
//! module (steps 4 to 7), and calls PerformPromiseThen on the body's promise with no result
//! capability (step 8), so no `then` a script can reach is looked up; then the body runs (step
//! 9, AsyncBlockStart): to its first `await`, where its frame is moved into the activation as
//! an `async` function's is and resumed by a promise job, or to its end. So the draft's order
//! holds: the reactions exist before the first statement of the body runs.
//!
//! The settling jobs. onFulfilled runs AsyncModuleExecutionFulfilled and onRejected
//! AsyncModuleExecutionRejected, each with `Agent::evaluating` set (HOST-44: a host function a
//! body run from them calls answers `Err(EvaluationInProgress)` to `cx.evaluate_module`, so no
//! evaluation adds a parent to a module of a list being run). The draft asserts that a module
//! they reach is `evaluating-async` or `evaluated`; a module a terminated evaluation marked
//! stays `evaluating` (decision 10): such a module is neither settled nor gathered, and keeps
//! its state. No job of them runs while an evaluation is on its stack: a checkpoint a host
//! function makes during `evaluate_module` takes no job (HOST-225,
//! `Cx::perform_microtask_checkpoint`).
//!
//! Steps (decision 3, "Modules", item 2). GatherAvailableAncestors spends one step for each
//! module of a list of [[AsyncParentModules]] it visits, charged before; the sort of its list
//! by [[AsyncEvaluationOrder]] is a merge sort of runs of 1, 2, 4, ... ([`Agent::sort_by_order`])
//! that spends one step for each comparison, charged before; AsyncModuleExecutionRejected
//! spends one step for each module it takes from its list (the module it rejects, then each of
//! [[AsyncParentModules]] it reaches), charged before. The bodies spend their own steps
//! (`evaluate.rs`, "Steps"); making, settling and reading the state spends none.
//!
//! Termination (decision 10). A job these steps run in that a budget, an interrupt or a fault
//! ends leaves every module as far as it got: a module whose body a termination cut stays
//! `evaluating-async`, its promise and the promise of every module that waits for it pending,
//! and no later checkpoint changes them. So do the modules a job of AsyncModuleExecutionFulfilled
//! had gathered and sorted and not yet run when a termination cut it, whichever graph each
//! belongs to: the rest of the list is the job's own and goes with it, as the requests of a
//! drain of an async generator a termination cut do. A resumption of a body that a depth bound
//! refuses ends the job with the `RangeError` of the bound, which `host_clean_up_after_job`
//! gets, and is not made again, as for an `async` function (`engine.md`, decision 3, "`async`
//! functions on suspended frames", item 4): the module stays `evaluating-async` and its promise
//! pending. No module is marked: the walk for a marked module
//! (`evaluate.rs`, "Which call runs") rests on no marked module lying below an
//! `evaluating-async` or an `evaluated` one, and a module becomes `evaluating-async` only when
//! its strongly connected component is done, after every module below it ended its
//! evaluation, while the modules a termination marks are those of the stack of the evaluation
//! it ended, none of which is below a component that was done.

use alloc::vec::Vec;

use crate::heap::accounting::{Accounting, Charge, ChargedVec};
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion, ModuleStatus};
use crate::host::{Host, Termination};
use crate::module::link::module_part;
use crate::object::builtin_function::{BuiltinId, Slots};
use crate::object::promise::ReactionType;
use crate::script::vec_bytes;
use crate::value::{ObjectRef, Value};

/// [[AsyncEvaluationOrder]] unset.
const UNSET: u64 = 0;
/// [[AsyncEvaluationOrder]] done.
const DONE: u64 = u64::MAX;
/// The least room [[AsyncParentModules]] takes when it first grows.
const LEAST_PARENTS: usize = 4;

/// A module of the list of GatherAvailableAncestors with its [[AsyncEvaluationOrder]], the key
/// of the sort.
type Ordered = (u64, Handle);

/// The asynchronous evaluation state of one module record (the module documentation, "The
/// state").
#[derive(Default)]
pub(crate) struct AsyncState {
    /// [[AsyncEvaluationOrder]]: [`UNSET`], [`DONE`] or the number.
    order: u64,
    /// [[PendingAsyncDependencies]].
    pending: u32,
    /// [[AsyncParentModules]], in the order the modules were appended.
    parents: Vec<Handle>,
    /// The bytes of the room of `parents`, given back when the record drops.
    charge: Charge,
}

impl AsyncState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: each module of
    /// [[AsyncParentModules]].
    pub(crate) fn trace(&self, mark: &mut Mark) {
        for &parent in &self.parents {
            mark.push(Item::Module(parent));
        }
    }

    /// Whether [[AsyncEvaluationOrder]] is an integer.
    pub(crate) fn is_ordered(&self) -> bool {
        self.order != UNSET && self.order != DONE
    }

    /// Whether [[PendingAsyncDependencies]] is above 0.
    pub(crate) fn waits(&self) -> bool {
        self.pending > 0
    }

    /// InnerModuleEvaluation, step 6: [[PendingAsyncDependencies]] set to 0.
    pub(crate) fn begin(&mut self) {
        self.pending = 0;
    }

    /// Append `parent` to [[AsyncParentModules]], its room grown first (to twice what it was, at
    /// least [`LEAST_PARENTS`]) and charged to `accounting` before it is reserved; `false`, with
    /// nothing appended or charged, when the budget refuses the growth.
    fn push_parent(&mut self, parent: Handle, accounting: &mut Accounting) -> bool {
        let capacity = self.parents.capacity();
        if self.parents.len() == capacity {
            let wanted = capacity.saturating_mul(2).max(LEAST_PARENTS);
            let bytes = vec_bytes::<Handle>(wanted.saturating_sub(capacity));
            if self.charge.grow(accounting, bytes).is_err() {
                return false;
            }
            let more = wanted.saturating_sub(self.parents.len());
            #[expect(
                clippy::disallowed_methods,
                reason = "charged by `Charge::grow` before it is reserved, `vec_bytes::<Handle>` of the growth"
            )]
            let reserved = self.parents.try_reserve_exact(more);
            if reserved.is_err() {
                self.charge.release(bytes);
                return false;
            }
        }
        self.parents.push(parent);
        true
    }
}

impl<H: Host> Agent<H> {
    /// The asynchronous state of `module`, to change.
    fn async_state(&mut self, module: Handle) -> Completion<&mut AsyncState> {
        if self.heap.modules.get(module).is_err() {
            return Err(self.fault());
        }
        match self.heap.modules.get_mut(module) {
            Ok(record) => Ok(&mut record.async_eval),
            Err(_) => Err(Abrupt::Terminated(Termination::EngineFault)),
        }
    }

    /// [[HasTLA]] of `module`: its code has the slot of an activation.
    pub(crate) fn has_tla(&mut self, module: Handle) -> Completion<bool> {
        let compiled = self.compiled_module(module)?;
        Ok(module_part(&compiled).is_some_and(|part| part.async_slot.is_some()))
    }

    /// InnerModuleEvaluation, step 11.d.vi, after `module`'s request of `required` (the module
    /// itself while it is `evaluating`, else its [[CycleRoot]]): when [[AsyncEvaluationOrder]]
    /// of `required` is an integer, `module` waits for one more dependency and is appended to
    /// its [[AsyncParentModules]], whose growth is charged first.
    pub(crate) fn wait_for(&mut self, module: Handle, required: Handle) -> Completion<()> {
        if !self.async_state(required)?.is_ordered() {
            return Ok(());
        }
        let state = self.async_state(module)?;
        match state.pending.checked_add(1) {
            Some(pending) => state.pending = pending,
            None => return Err(self.fault()),
        }
        let pushed = match self.heap.modules.get_mut(required) {
            Ok(record) => record
                .async_eval
                .push_parent(module, &mut self.heap.accounting),
            Err(_) => return Err(self.fault()),
        };
        if pushed {
            Ok(())
        } else {
            Err(self.terminate(Termination::MemoryBudget))
        }
    }

    /// InnerModuleEvaluation, step 12.b: [[AsyncEvaluationOrder]] of `module` set to
    /// IncrementModuleAsyncEvaluationCount() (the module documentation, "The state").
    pub(crate) fn give_async_order(&mut self, module: Handle) -> Completion<()> {
        let order = self.next_module_walk();
        let state = self.async_state(module)?;
        if state.order != UNSET || order == DONE {
            return Err(self.fault());
        }
        state.order = order;
        Ok(())
    }

    /// ExecuteAsyncModule(`module`) (`#sec-execute-async-module`): the body run with its
    /// capability (the module documentation, "ExecuteAsyncModule"). Its code makes the
    /// capability and the reactions at its start and rejects the capability for a throw of the
    /// body, so the run answers no throw but a body that was never entered (past the re-entry
    /// bound, `evaluate.rs`), which the callers treat as a throw of the body.
    pub(crate) fn execute_async_module(&mut self, module: Handle) -> Completion<()> {
        let compiled = self.compiled_module(module)?;
        self.execute_module(module, compiled)
    }

    /// Steps 3 to 8 of ExecuteAsyncModule for the body of `module`, whose capability's promise
    /// `AsyncStart` just made: onFulfilled and onRejected, CreateBuiltinFunction(closure, 0, "",
    /// « ») with the slots that hold the module, then PerformPromiseThen(`promise`, onFulfilled,
    /// onRejected) with no result capability.
    pub(crate) fn async_module_reactions(
        &mut self,
        module: Handle,
        promise: ObjectRef,
    ) -> Completion<()> {
        let realm = self.current_realm()?;
        let on_fulfilled = self.create_builtin_closure(
            BuiltinId::AsyncModule(ReactionType::Fulfill),
            Slots::AsyncModule { module },
            0,
            realm,
        )?;
        let mark = self.keep(Value::Object(on_fulfilled));
        let made = self
            .create_builtin_closure(
                BuiltinId::AsyncModule(ReactionType::Reject),
                Slots::AsyncModule { module },
                0,
                realm,
            )
            .and_then(|on_rejected| {
                self.keep(Value::Object(on_rejected));
                self.perform_promise_then(
                    promise,
                    Value::Object(on_fulfilled),
                    Value::Object(on_rejected),
                    None,
                )
            });
        self.release(mark);
        made.map(drop)
    }

    /// The behaviour of onFulfilled (`kind` `Fulfill`) and onRejected (`Reject`) of
    /// ExecuteAsyncModule, the function `function` called with `args`, whose first is the
    /// error of onRejected (`#sec-execute-async-module`, steps 4 and 6): the settling steps for
    /// the module its slots hold, with `Agent::evaluating` set while they run (the module
    /// documentation, "The settling jobs"); then `undefined`.
    pub(crate) fn async_module_function(
        &mut self,
        kind: ReactionType,
        function: ObjectRef,
        args: &[Value],
    ) -> Completion<Value> {
        let error = args.first().copied().unwrap_or(Value::Undefined);
        let module = match self.closure_slots(function)? {
            Slots::AsyncModule { module } => *module,
            Slots::Resolving { .. }
            | Slots::Executor { .. }
            | Slots::Await { .. }
            | Slots::AsyncFromSync(_)
            | Slots::Revocable { .. }
            | Slots::DynamicImport { .. } => return Err(self.fault()),
        };
        let before = core::mem::replace(&mut self.evaluating, true);
        let settled = match kind {
            ReactionType::Fulfill => self.async_module_execution_fulfilled(module),
            ReactionType::Reject => self.async_module_execution_rejected(module, error),
        };
        self.evaluating = before;
        settled.map(|()| Value::Undefined)
    }

    /// AsyncModuleExecutionFulfilled(`module`) (`#sec-async-module-execution-fulfilled`).
    fn async_module_execution_fulfilled(&mut self, module: Handle) -> Completion<()> {
        let Ok(record) = self.heap.modules.get_mut(module) else {
            return Err(self.fault());
        };
        // 1. An evaluated module returns; so does one that is not evaluating-async (the module
        // documentation, "The settling jobs").
        if record.status != ModuleStatus::EvaluatingAsync {
            return Ok(());
        }
        // 3. and 4.
        if !record.async_eval.is_ordered() || record.link.evaluation_error.is_some() {
            return Err(self.fault());
        }
        // 5. and 6.
        record.async_eval.order = DONE;
        record.status = ModuleStatus::Evaluated;
        // 7. The cycle root's capability, settled as `evaluate.rs` settles it.
        if let Some(promise) = record.link.top_level_capability {
            self.fulfill_promise(promise, Value::Undefined)?;
        }
        // 8. and 9.
        let mut list: ChargedVec<Ordered> = ChargedVec::new();
        self.gather_available_ancestors(module, &mut list)?;
        // 11.
        self.sort_by_order(&mut list)?;
        // 12.
        for &(_, ancestor) in list.iter() {
            let status = match self.heap.modules.get(ancestor) {
                Ok(record) => record.status,
                Err(_) => return Err(self.fault()),
            };
            // 12.a: a module an earlier one of the list rejected; nothing else leaves the
            // state the gathering read.
            if status != ModuleStatus::EvaluatingAsync {
                continue;
            }
            let executed = if self.has_tla(ancestor)? {
                // 12.b.
                self.execute_async_module(ancestor)
            } else {
                // 12.c.
                let compiled = self.compiled_module(ancestor)?;
                self.execute_module(ancestor, compiled)
                    .and_then(|()| self.async_module_done(ancestor))
            };
            match executed {
                Ok(()) => {}
                // 12.c.ii (and a body of 12.b never entered).
                Err(Abrupt::Throw(error)) => {
                    self.async_module_execution_rejected(ancestor, error)?
                }
                Err(abrupt) => return Err(abrupt),
            }
        }
        Ok(())
    }

    /// Step 12.c.iii of AsyncModuleExecutionFulfilled for `module`, whose body completed:
    /// [[AsyncEvaluationOrder]] done, `evaluated`, and its capability, if it is a cycle root
    /// that has one, fulfilled.
    fn async_module_done(&mut self, module: Handle) -> Completion<()> {
        let capability = match self.heap.modules.get_mut(module) {
            Ok(record) => {
                record.async_eval.order = DONE;
                record.status = ModuleStatus::Evaluated;
                record.link.top_level_capability
            }
            Err(_) => return Err(self.fault()),
        };
        match capability {
            Some(promise) => self.fulfill_promise(promise, Value::Undefined),
            None => Ok(()),
        }
    }

    /// GatherAvailableAncestors(`module`, `list`) (`#sec-gather-available-ancestors`), as a
    /// loop over a work stack of the call whose entry is a module and the index of its next
    /// parent, in the order of the draft's recursion. Each entry of `list` is a module with its
    /// [[AsyncEvaluationOrder]]; "execList does not contain" reads the module's `visited_by`,
    /// set to a walk of this call when it is appended (no code runs in the walk). One step for
    /// each parent visited, charged before (the module documentation, "Steps").
    fn gather_available_ancestors(
        &mut self,
        module: Handle,
        list: &mut ChargedVec<Ordered>,
    ) -> Completion<()> {
        let walk = self.next_module_walk();
        let mut work: ChargedVec<(Handle, usize)> = ChargedVec::new();
        self.push_vec(&mut work, (module, 0))?;
        while let Some(&(current, next)) = work.last() {
            let parent = match self.heap.modules.get(current) {
                Ok(record) => record.async_eval.parents.get(next).copied(),
                Err(_) => return Err(self.fault()),
            };
            let Some(parent) = parent else {
                work.pop();
                continue;
            };
            if let Some(top) = work.last_mut() {
                top.1 = next.saturating_add(1);
            }
            self.charge_steps(1)?;
            let (status, visited, root) = match self.heap.modules.get(parent) {
                Ok(record) => (
                    record.status,
                    record.link.visited_by,
                    record.link.cycle_root,
                ),
                Err(_) => return Err(self.fault()),
            };
            // 1.a: in the list already, or not evaluating-async (the module documentation,
            // "The settling jobs").
            if visited == walk || status != ModuleStatus::EvaluatingAsync {
                continue;
            }
            let Some(root) = root else {
                return Err(self.fault());
            };
            let root_failed = match self.heap.modules.get(root) {
                Ok(record) => record.link.evaluation_error.is_some(),
                Err(_) => return Err(self.fault()),
            };
            if root_failed {
                continue;
            }
            let Ok(record) = self.heap.modules.get_mut(parent) else {
                return Err(self.fault());
            };
            // 1.a.ii to iv.
            if record.link.evaluation_error.is_some()
                || !record.async_eval.is_ordered()
                || !record.async_eval.waits()
            {
                return Err(self.fault());
            }
            // 1.a.v.
            record.async_eval.pending = record.async_eval.pending.saturating_sub(1);
            // 1.a.vi.
            if record.async_eval.pending == 0 {
                record.link.visited_by = walk;
                let order = record.async_eval.order;
                self.push_vec(list, (order, parent))?;
                if !self.has_tla(parent)? {
                    self.push_vec(&mut work, (parent, 0))?;
                }
            }
        }
        Ok(())
    }

    /// `list` sorted by [[AsyncEvaluationOrder]] ascending (AsyncModuleExecutionFulfilled, step
    /// 11): a merge sort of runs of 1, 2, 4, ..., each pass from `list` into a buffer as long
    /// or back, one step for each comparison, charged before; the buffer is charged before it
    /// is made.
    fn sort_by_order(&mut self, list: &mut ChargedVec<Ordered>) -> Completion<()> {
        let length = list.len();
        if length < 2 {
            return Ok(());
        }
        let mut buffer: ChargedVec<Ordered> = self.new_charged_vec(length)?;
        if buffer.extend_from_slice(list).is_err() {
            return Err(self.fault());
        }
        let mut in_list = true;
        let mut width: usize = 1;
        while width < length {
            let run = width.saturating_mul(2);
            let (from, into): (&[Ordered], &mut [Ordered]) = if in_list {
                (&**list, &mut *buffer)
            } else {
                (&*buffer, &mut **list)
            };
            for (pair, out) in from.chunks(run).zip(into.chunks_mut(run)) {
                let (left, right) = pair.split_at(width.min(pair.len()));
                self.merge_by_order(left, right, out)?;
            }
            in_list = !in_list;
            width = run;
        }
        if !in_list {
            for (kept, sorted) in list.iter_mut().zip(buffer.iter()) {
                *kept = *sorted;
            }
        }
        Ok(())
    }

    /// Merge the ascending runs `left` and `right` into `out`, as long as both, one step for
    /// each comparison, charged before.
    fn merge_by_order(
        &mut self,
        left: &[Ordered],
        right: &[Ordered],
        out: &mut [Ordered],
    ) -> Completion<()> {
        let mut left = left.iter().copied().peekable();
        let mut right = right.iter().copied().peekable();
        for slot in out {
            let next = match (left.peek(), right.peek()) {
                (Some(&(a, _)), Some(&(b, _))) => {
                    self.charge_steps(1)?;
                    if b < a { right.next() } else { left.next() }
                }
                (Some(_), None) => left.next(),
                (None, _) => right.next(),
            };
            if let Some(value) = next {
                *slot = value;
            }
        }
        Ok(())
    }

    /// AsyncModuleExecutionRejected(`module`, `error`) (`#sec-async-module-execution-rejected`),
    /// as a loop over a list of the call: a module taken from it, one step charged before, is
    /// rejected as steps 1 to 10 say, then its [[AsyncParentModules]] go on the list last to
    /// first, so they are taken in the order of the draft's recursion.
    fn async_module_execution_rejected(&mut self, module: Handle, error: Value) -> Completion<()> {
        let mut left: ChargedVec<Handle> = ChargedVec::new();
        self.push_vec(&mut left, module)?;
        while let Some(current) = left.pop() {
            self.charge_steps(1)?;
            let Ok(record) = self.heap.modules.get_mut(current) else {
                return Err(self.fault());
            };
            // 1. An evaluated module returns; so does one that is not evaluating-async (the
            // module documentation, "The settling jobs").
            if record.status != ModuleStatus::EvaluatingAsync {
                continue;
            }
            // 3. and 4.
            if !record.async_eval.is_ordered() || record.link.evaluation_error.is_some() {
                return Err(self.fault());
            }
            // 5. to 7.
            record.link.evaluation_error = Some(error);
            record.status = ModuleStatus::Evaluated;
            record.async_eval.order = DONE;
            let capability = record.link.top_level_capability;
            let parents = record.async_eval.parents.len();
            // 9.
            if let Some(promise) = capability {
                self.reject_promise(promise, error)?;
            }
            // 10.
            self.reserve_vec(&mut left, parents)?;
            for index in (0..parents).rev() {
                let parent = match self.heap.modules.get(current) {
                    Ok(record) => record.async_eval.parents.get(index).copied(),
                    Err(_) => None,
                };
                let Some(parent) = parent else {
                    return Err(self.fault());
                };
                if left.push(parent).is_err() {
                    return Err(self.fault());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::AsyncState;
    use crate::heap::arena::Handle;
    use crate::host::hooks::test_host::{agent_with, limits};
    use crate::module::ModuleRecord;
    use crate::script::vec_bytes;
    use alloc::vec::Vec;

    /// The story's state at its size: [[AsyncEvaluationOrder]], [[PendingAsyncDependencies]],
    /// the list of [[AsyncParentModules]] and the charge of its room.
    #[test]
    fn the_async_state_keeps_its_size() {
        assert_eq!(core::mem::size_of::<AsyncState>(), 56);
    }

    /// "Memory budget": [[AsyncParentModules]] is charged by its room before it grows (4, then
    /// twice that), and the charge is given back when the record is freed.
    #[test]
    fn the_parents_of_a_module_are_charged_by_their_room() {
        let mut agent = agent_with(limits());
        let module = agent
            .heap
            .modules
            .allocate(ModuleRecord::for_test(), 0)
            .unwrap();
        let parent = agent
            .heap
            .modules
            .allocate(ModuleRecord::for_test(), 0)
            .unwrap();
        let start = agent.heap.accounting.used();
        let mut used = Vec::new();
        for _ in 0..5 {
            let record = agent.heap.modules.get_mut(module).unwrap();
            assert!(
                record
                    .async_eval
                    .push_parent(parent, &mut agent.heap.accounting)
            );
            used.push(agent.heap.accounting.used() - start);
        }
        let four = vec_bytes::<Handle>(4);
        let eight = vec_bytes::<Handle>(8);
        assert_eq!(used, [four, four, four, four, eight]);
        agent.heap.modules.free(module).unwrap();
        assert_eq!(agent.heap.accounting.used(), start);
    }
}

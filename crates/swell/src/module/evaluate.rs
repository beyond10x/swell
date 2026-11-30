//! The evaluation of a module graph without top-level `await` (ECMA-262 16.2.1.6.1.3,
//! `#sec-moduleevaluation`): Evaluate, InnerModuleEvaluation (`#sec-innermoduleevaluation`) and
//! ExecuteModule (`#sec-source-text-module-record-execute-module`) of the source text kind
//! (`docs/design/engine.md`, decision 3, "Modules", items 1 to 3 and 6). Written by
//! `story:module-linking-and-evaluation`.
//!
//! The walk. InnerModuleEvaluation recurses in the draft; here it is a loop over a work stack of
//! the call, a `ChargedVec` whose entry is a module with the index of its next request and the
//! module its last request visited, as InnerModuleLinking's (`link.rs`); [[DFSAncestorIndex]]
//! is kept by the walk, in a list by [[DFSIndex]], as there.
//!
//! Steps (decision 3, "Modules", item 2). InnerModuleEvaluation spends one step per module it
//! visits, whatever its status, and one per request it reads, each before the visit or the
//! read; ExecuteModule then spends the steps of the body, the first of them its frame's
//! ([`Agent::run_module_frame`], as a script's frame), so an empty body spends 3 (the frame's,
//! and one for each of its code's two instructions, `Undefined` and `Return`). A module a chain
//! adds thus costs 5 steps when its body is empty. Making and
//! settling the promise spend none; the walk of [`Agent::reaches_terminated`] runs only once
//! an evaluation of the agent has terminated, only for a `linked` module, and spends one step
//! per module it takes from its list and one per request it reads, each before ("Which call
//! runs"): for a chain of n `linked` modules, 2n - 1.
//!
//! The asynchronous part (`story:top-level-await`, `async_eval.rs`): step 6 sets
//! [[PendingAsyncDependencies]] to 0; step 11.d.vi makes a module wait for a required module
//! (itself while `evaluating`, else its [[CycleRoot]]) whose [[AsyncEvaluationOrder]] is an
//! integer ([`Agent::wait_for`]); step 12 reads [[HasTLA]] from the code's `async_slot`
//! ([`Agent::evaluation_done`]) and gives a module that has it, or that waits, its
//! [[AsyncEvaluationOrder]], running its body with ExecuteAsyncModule when it waits for
//! nothing; step 16 makes each module of a component done `evaluating-async` when it has an
//! [[AsyncEvaluationOrder]], else `evaluated`; and Evaluate, step 10, leaves the promise of an
//! `evaluating-async` root pending for the job that settles the root (`async_eval.rs`, "The
//! settling jobs").
//!
//! The body. ExecuteModule runs the module's code as the entry of a frame of its own: its
//! LexicalEnvironment and VariableEnvironment the module environment, `this` undefined, no
//! function, the module's realm, strict, and its ScriptOrModule component the module, so that
//! a function made in it (InitializeEnvironment's, or one its code makes) finds its code and
//! the module through its own component after the evaluation ended.
//!
//! The promise. The [[TopLevelCapability]] of the draft's step 6 is `! NewPromiseCapability(
//! %Promise%)`, whose resolving functions only these steps reach; it is made as the loader makes
//! the promise of a graph (`loading.rs`, "The promise"): a promise object of the current realm's
//! %Promise.prototype%, settled with FulfillPromise or RejectPromise, so that no step budget, no
//! `reentry_depth` and no `Promise` a script patched can end or change it. It is kept in the
//! cycle root's `LinkState`, and a later `evaluate_module` of any module of the component
//! answers it (step 5).
//!
//! Termination (decision 10, HOST-74). An evaluation a budget, an interrupt or a fault ends
//! leaves each module of the stack `evaluating` with `module_terminated` set; the promise this
//! call made is dropped from [[TopLevelCapability]] (it was never handed out), so each module
//! reads `linked` with no promise kept, `evaluating` and marked, or `evaluated` with its
//! promise settled, and no promise stays pending. `Agent::evaluation_terminated` is then set,
//! after which an evaluation of a `linked` module first walks its graph for a marked module
//! ([`Agent::reaches_terminated`]) and answers `Err(ModuleTerminated)` before any code runs.
//! `link` neither walks nor answers `ModuleTerminated`: a marked module is `evaluating`, which
//! `link` answers with `Err(ModuleStatus)`, and a walk of `link` that reaches one passes it as
//! any module past linking (InnerModuleLinking, step 2), its environment standing; an importer
//! loaded after the termination links and reads `linked` (the design gives
//! `ModuleTerminated` to `evaluate_module` alone, `docs/design/host-interface.md`, decision 10).
//!
//! Which call runs (HOST-43, HOST-44, HOST-74). `Agent::evaluate_module` and
//! `Cx::evaluate_module` check, in this order, before any step:
//! 1. the handle (`StaleHandle`, `ForeignHandle`);
//! 2. `EvaluationInProgress` when an evaluation runs (HOST-44), whatever the module's status;
//! 3. the status ([`evaluable`]): `new`, `unlinked` and `linking` answer
//!    `ModuleStatus { found }` (HOST-43: a module that is not linked answers its status,
//!    whatever it imports); `evaluating` with `module_terminated` answers `ModuleTerminated`
//!    with no walk, since the module itself is the marked one; `evaluated` and
//!    `evaluating-async` go on to step 5 of Evaluate with no walk, since every module below
//!    one ended its evaluation and none is marked (a component becomes either when it is done,
//!    and a termination marks only the stack of the evaluation it ended, `async_eval.rs`,
//!    "Termination").
//!
//! Then, inside the entry, only for a `linked` module and only once an evaluation of the agent
//! has terminated (before that no module is marked, and the walk would find nothing): the walk
//! for a marked module, which enters `linked` modules only (an `evaluated` one for the reason
//! above), at one step per module taken from its list and one per request read, each charged
//! before. A hit answers `ModuleTerminated` and runs no code; a budget that ends the walk ends
//! the call as any termination of the entry, with no module changed.

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::heap::accounting::ChargedVec;
use crate::heap::arena::Handle;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion, HostError, ModuleStatus, Termination};
use crate::interp::frame::{Constructed, Frame, SlotValue, frame_bytes};
use crate::module::ScriptOrModule;
use crate::module::json::SyntheticState;
use crate::module::link::module_part;
use crate::realm::intrinsics::Intrinsic;
use crate::script::{Compiled, vec_bytes};
use crate::value::Value;

/// One entry of the walk of InnerModuleEvaluation: a module, the index of its next request,
/// and the module its last request visited, whose return the entry has not taken yet (steps
/// 11.c and 11.d).
struct EvaluationVisit {
    module: Handle,
    next: u32,
    pending: Option<Handle>,
}

/// Whether `evaluate_module` may be called on a module of `status`, whose `module_terminated`
/// is `terminated` ("Which call runs", step 3): `New` and `Unlinked` answer `Err(ModuleStatus)`
/// (HOST-43); `Evaluating` is a module a termination left (HOST-74) or one being evaluated
/// (HOST-44, which the callers check first); `Linking` holds only inside `link`.
pub(crate) fn evaluable(status: ModuleStatus, terminated: bool) -> Result<(), HostError> {
    match status {
        ModuleStatus::New | ModuleStatus::Unlinked | ModuleStatus::Linking => {
            Err(HostError::ModuleStatus { found: status })
        }
        ModuleStatus::Evaluating if terminated => Err(HostError::ModuleTerminated),
        ModuleStatus::Evaluating => Err(HostError::EvaluationInProgress),
        ModuleStatus::Linked | ModuleStatus::EvaluatingAsync | ModuleStatus::Evaluated => Ok(()),
    }
}

impl<H: Host> Agent<H> {
    /// Whether `module`, `Linked`, reaches a module a terminated evaluation left (HOST-74),
    /// read only once an evaluation has terminated in this agent (the module documentation,
    /// "Which call runs"): a walk that enters only `linked` modules, one step per module taken
    /// from its list and per request read, each charged before. Any other status of `module`
    /// answers `false` with no walk and no step.
    pub(crate) fn reaches_terminated(&mut self, module: Handle) -> Completion<bool> {
        let linked = matches!(
            self.heap.modules.get(module).map(|record| record.status),
            Ok(ModuleStatus::Linked)
        );
        if !self.evaluation_terminated || !linked {
            return Ok(false);
        }
        let walk = self.next_module_walk();
        let mut left: ChargedVec<Handle> = ChargedVec::new();
        self.push_vec(&mut left, module)?;
        while let Some(module) = left.pop() {
            self.charge_steps(1)?;
            let Ok(record) = self.heap.modules.get_mut(module) else {
                return Err(self.fault());
            };
            if record.link.visited_by == walk {
                continue;
            }
            record.link.visited_by = walk;
            if record.link.module_terminated {
                return Ok(true);
            }
            // A module that is neither marked nor `linked` is not entered: below an `evaluated`
            // or `evaluating-async` one every module ended its evaluation, and an `evaluating`
            // one not marked is being evaluated, which HOST-44 refused before.
            if record.status != ModuleStatus::Linked {
                continue;
            }
            let mut next = 0u32;
            while let Some(required) = self.request_at(module, next)? {
                self.charge_steps(1)?;
                self.push_vec(&mut left, required)?;
                next = next.saturating_add(1);
            }
        }
        Ok(false)
    }

    /// Evaluate() (`#sec-moduleevaluation`) of `module`, whose status `evaluable` accepted, with
    /// `Agent::evaluating` set while it runs (HOST-44): the promise of its cycle root's
    /// [[TopLevelCapability]], made and settled here, or the one kept from an earlier call.
    pub(crate) fn evaluate_module_guarded(&mut self, module: Handle) -> Completion<Value> {
        let before = core::mem::replace(&mut self.evaluating, true);
        let evaluated = self.evaluate_graph(module);
        self.evaluating = before;
        evaluated
    }

    /// Steps 3 to 11 of Evaluate (the module documentation, "The promise" and "Termination").
    fn evaluate_graph(&mut self, module: Handle) -> Completion<Value> {
        let (status, root) = match self.heap.modules.get(module) {
            Ok(record) => (record.status, record.link.cycle_root),
            Err(_) => return Err(self.fault()),
        };
        // Step 4: an evaluated module answers for its cycle root; one whose evaluation threw
        // before its component was done has none, and answers for itself.
        let module = match (status, root) {
            (ModuleStatus::EvaluatingAsync | ModuleStatus::Evaluated, Some(root)) => root,
            _ => module,
        };
        let kept = match self.heap.modules.get(module) {
            Ok(record) => record.link.top_level_capability,
            Err(_) => return Err(self.fault()),
        };
        // Step 5.
        if let Some(promise) = kept {
            return Ok(Value::Object(promise));
        }
        // Steps 6 and 7.
        let prototype = self.current_intrinsic(Intrinsic::PromisePrototype)?;
        let promise = self.new_promise_object(prototype)?;
        match self.heap.modules.get_mut(module) {
            Ok(record) => record.link.top_level_capability = Some(promise),
            Err(_) => return Err(self.fault()),
        }
        let mut stack: ChargedVec<Handle> = ChargedVec::new();
        // Step 8.
        let settled = match self.inner_evaluation(module, &mut stack) {
            // Step 10: an `evaluated` module's Call(promiseCapability.[[Resolve]], undefined,
            // « undefined ») is FulfillPromise, as in `loading.rs`; an `evaluating-async` one's
            // promise is settled by the job that settles it (`async_eval.rs`).
            Ok(()) => match self.heap.modules.get(module).map(|record| record.status) {
                Ok(ModuleStatus::Evaluated) => self.fulfill_promise(promise, Value::Undefined),
                Ok(ModuleStatus::EvaluatingAsync) => Ok(()),
                _ => Err(self.fault()),
            },
            // Step 9: each module of the stack is `evaluated` with the error, and the promise
            // is rejected with it.
            Err(Abrupt::Throw(error)) => {
                for &required in stack.iter() {
                    if let Ok(record) = self.heap.modules.get_mut(required) {
                        record.status = ModuleStatus::Evaluated;
                        record.link.evaluation_error = Some(error);
                    }
                }
                self.reject_promise(promise, error)
            }
            Err(Abrupt::Terminated(termination)) => {
                for &required in stack.iter() {
                    if let Ok(record) = self.heap.modules.get_mut(required) {
                        record.link.module_terminated = true;
                    }
                }
                self.evaluation_terminated = true;
                Err(Abrupt::Terminated(termination))
            }
        };
        if let Err(abrupt) = settled {
            self.drop_capability(module);
            return Err(abrupt);
        }
        Ok(Value::Object(promise))
    }

    /// A way out of Evaluate that is not the draft's (a termination, a fault, a settlement
    /// that did not complete): the [[TopLevelCapability]] made by this call is dropped, never
    /// handed out, so no promise the engine keeps stays pending. Each module is then `Linked`
    /// (nothing visited), `Evaluating` with `module_terminated` (HOST-74) or `Evaluated` (a
    /// component done before the termination, which a later call answers with a promise of
    /// its own, settled at once).
    fn drop_capability(&mut self, module: Handle) {
        if let Ok(record) = self.heap.modules.get_mut(module) {
            record.link.top_level_capability = None;
        }
    }

    /// InnerModuleEvaluation (`#sec-innermoduleevaluation`) from `module`, as a loop over a
    /// work stack; `stack` is the draft's stack, which Evaluate reads after a throw.
    fn inner_evaluation(
        &mut self,
        module: Handle,
        stack: &mut ChargedVec<Handle>,
    ) -> Completion<()> {
        let mut work: ChargedVec<EvaluationVisit> = ChargedVec::new();
        let mut ancestors: ChargedVec<u32> = ChargedVec::new();
        self.evaluation_visit(module, &mut ancestors, &mut work, stack)?;
        loop {
            let Some(top) = work.last_mut() else {
                return Ok(());
            };
            let (module, next, pending) = (top.module, top.next, top.pending.take());
            if let Some(required) = pending {
                self.evaluation_returned(module, required, &mut ancestors)?;
            }
            match self.request_at(module, next)? {
                Some(required) => {
                    self.charge_steps(1)?;
                    if let Some(top) = work.last_mut() {
                        top.next = next.saturating_add(1);
                        top.pending = Some(required);
                    }
                    self.evaluation_visit(required, &mut ancestors, &mut work, stack)?;
                }
                None => {
                    self.evaluation_done(module, stack, &ancestors)?;
                    work.pop();
                }
            }
        }
    }

    /// Steps 1 to 10 of InnerModuleEvaluation for `module`, one step: a synthetic module's
    /// Evaluate (EvaluateModuleSync); an evaluated module returns, or throws its
    /// [[EvaluationError]]; an `evaluating` one returns; a `linked` one becomes `evaluating`
    /// with its indices and is pushed on the stack and the walk, their room charged first.
    fn evaluation_visit(
        &mut self,
        module: Handle,
        ancestors: &mut ChargedVec<u32>,
        work: &mut ChargedVec<EvaluationVisit>,
        stack: &mut ChargedVec<Handle>,
    ) -> Completion<()> {
        self.charge_steps(1)?;
        let Ok(record) = self.heap.modules.get(module) else {
            return Err(self.fault());
        };
        if record.synthetic.is_some() {
            return SyntheticState::evaluate(self, module);
        }
        match record.status {
            ModuleStatus::EvaluatingAsync | ModuleStatus::Evaluated => {
                return match record.link.evaluation_error {
                    Some(error) => Err(Abrupt::Throw(error)),
                    None => Ok(()),
                };
            }
            ModuleStatus::Evaluating => return Ok(()),
            ModuleStatus::Linked => {}
            ModuleStatus::New | ModuleStatus::Unlinked | ModuleStatus::Linking => {
                return Err(self.fault());
            }
        }
        self.reserve_vec(work, 1)?;
        self.reserve_vec(stack, 1)?;
        self.reserve_vec(ancestors, 1)?;
        match self.heap.modules.get_mut(module) {
            Ok(record) => {
                record.status = ModuleStatus::Evaluating;
                // Step 6.
                record.async_eval.begin();
            }
            Err(_) => return Err(self.fault()),
        }
        self.new_dfs_index(module, ancestors)?;
        let pushed = stack.push(module).and_then(|()| {
            work.push(EvaluationVisit {
                module,
                next: 0,
                pending: None,
            })
        });
        pushed.map_err(|_| self.fault())
    }

    /// Step 11.d of InnerModuleEvaluation, after the visit of `required` returned: an
    /// `evaluating` module lowers the [[DFSAncestorIndex]] of `module`; any other answers for
    /// its cycle root, whose [[EvaluationError]] is thrown; then step 11.d.vi, `module` waiting
    /// for the one of the two that has an [[AsyncEvaluationOrder]] ([`Agent::wait_for`]).
    fn evaluation_returned(
        &mut self,
        module: Handle,
        required: Handle,
        ancestors: &mut ChargedVec<u32>,
    ) -> Completion<()> {
        let (synthetic, status, root) = match self.heap.modules.get(required) {
            Ok(record) => (
                record.synthetic.is_some(),
                record.status,
                record.link.cycle_root,
            ),
            Err(_) => return Err(self.fault()),
        };
        if synthetic {
            return Ok(());
        }
        if status == ModuleStatus::Evaluating {
            let (_, ancestor) = self.dfs_indices(required, ancestors)?;
            self.lower_ancestor(module, ancestor, ancestors)?;
            return self.wait_for(module, required);
        }
        let error = root.and_then(|root| {
            self.heap
                .modules
                .get(root)
                .ok()
                .map(|record| (root, record.link.evaluation_error))
        });
        match error {
            Some((_, Some(error))) => Err(Abrupt::Throw(error)),
            Some((root, None)) => self.wait_for(module, root),
            None => Err(self.fault()),
        }
    }

    /// Steps 12 to 17 of InnerModuleEvaluation for `module`, whose requests were all visited:
    /// a module with [[HasTLA]] (read from the code, the module documentation) or one that
    /// waits gets its [[AsyncEvaluationOrder]] and, when it waits for nothing, runs its body
    /// with ExecuteAsyncModule; any other runs it with ExecuteModule; and when the module is
    /// the root of its strongly connected component the modules of the stack down to it
    /// become `evaluating-async` (those with an [[AsyncEvaluationOrder]]) or `evaluated`, with
    /// it as their [[CycleRoot]].
    fn evaluation_done(
        &mut self,
        module: Handle,
        stack: &mut ChargedVec<Handle>,
        ancestors: &ChargedVec<u32>,
    ) -> Completion<()> {
        let compiled = self.compiled_module(module)?;
        let has_tla = module_part(&compiled).is_some_and(|part| part.async_slot.is_some());
        let waits = match self.heap.modules.get(module) {
            Ok(record) => record.async_eval.waits(),
            Err(_) => return Err(self.fault()),
        };
        if has_tla || waits {
            // Step 12.
            self.give_async_order(module)?;
            if !waits {
                self.execute_async_module(module)?;
            }
        } else {
            // Step 13.
            self.execute_module(module, compiled)?;
        }
        let (index, ancestor) = self.dfs_indices(module, ancestors)?;
        if ancestor != index {
            return Ok(());
        }
        while let Some(required) = stack.pop() {
            match self.heap.modules.get_mut(required) {
                Ok(record) => {
                    record.status = if record.async_eval.is_ordered() {
                        ModuleStatus::EvaluatingAsync
                    } else {
                        ModuleStatus::Evaluated
                    };
                    record.link.cycle_root = Some(module);
                }
                Err(_) => return Err(self.fault()),
            }
            if required == module {
                return Ok(());
            }
        }
        Err(self.fault())
    }

    /// ExecuteModule() (`#sec-source-text-module-record-execute-module`) of `module`, whose
    /// code is `compiled`: the body runs as the entry of a frame of its own (the module
    /// documentation, "The body"), through `enter_code` as a script's does.
    pub(crate) fn execute_module(
        &mut self,
        module: Handle,
        compiled: Rc<Compiled>,
    ) -> Completion<()> {
        let (realm, env) = match self.heap.modules.get(module) {
            Ok(record) => (record.realm, record.link.environment),
            Err(_) => return Err(self.fault()),
        };
        let (Some(realm), Some(env)) = (realm, env) else {
            return Err(self.fault());
        };
        // A body entered past `reentry_depth` is a `RangeError` the evaluation throws: Evaluate
        // keeps it as [[EvaluationError]] like any throw of a body (step 9), the promise
        // rejects (HOST-38: never `Throw`), and the module is `evaluated` with that error for
        // good, as the draft has it for a body that throws; a later call answers that promise.
        let entered = self.enter_code(None)?;
        let result = self.run_module_frame(module, realm, env, compiled);
        self.leave_code(entered);
        result.map(drop)
    }

    /// The frame of a module body, charged as a script's frame is (`script.rs`).
    fn run_module_frame(
        &mut self,
        module: Handle,
        realm: Handle,
        env: Handle,
        compiled: Rc<Compiled>,
    ) -> Completion<Value> {
        self.check_frame_depth()?;
        self.step()?;
        let count = usize::try_from(compiled.code.locals).unwrap_or(usize::MAX);
        let charged = frame_bytes().saturating_add(vec_bytes::<SlotValue>(count));
        if self.heap.accounting.charge(charged).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        let mut locals = Vec::new();
        #[expect(
            clippy::disallowed_methods,
            reason = "charged with the frame before it is reserved, `vec_bytes::<SlotValue>` of the locals"
        )]
        if locals.try_reserve_exact(count).is_err() {
            self.heap.accounting.credit(charged);
            return Err(self.terminate(Termination::MemoryBudget));
        }
        locals.resize(count, SlotValue::Value(Value::Undefined));
        let frame = Frame {
            compiled,
            template: None,
            pc: 0,
            stack: Vec::new(),
            locals,
            env: Some(env),
            var_env: Some(env),
            pushed_envs: 0,
            this: Value::Undefined,
            function: None,
            new_target: None,
            realm,
            script: ScriptOrModule::module(module),
            strict: true,
            completion: Value::Undefined,
            constructed: Constructed::None,
            charged,
            annex_b: Vec::new(),
        };
        self.run_frame(frame, |_| Ok(()))
    }
}

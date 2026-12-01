//! Loading a module graph (ECMA-262 16.2.1.6.1.1, `#sec-LoadRequestedModules`): the
//! GraphLoadingState Record, LoadRequestedModules, InnerModuleLoading (`#sec-InnerModuleLoading`),
//! ContinueModuleLoading (`#sec-ContinueModuleLoading`) and FinishLoadingImportedModule
//! (`#sec-FinishLoadingImportedModule`), with the payload of a load, [`LoadPayload`]
//! (`docs/design/engine.md`, decision 3, "Modules", items 1, 2, 5 and 6;
//! `docs/design/host-interface.md`, section 9). Written by
//! `story:module-records-loading-and-module-runs`.
//!
//! The walk. InnerModuleLoading recurses in the draft, to a depth the graph chooses; here it is
//! a loop over the agent's work stack `Agent::loading`, a `ChargedVec` of [`Visit`]s: a visit
//! is a module with the index of its next request, charged to the memory budget before it is
//! pushed. A visit of a module spends one step and the read of each request one more, each
//! before it is made. A visit whose module is past its last request does the steps after the
//! draft's loop (3 to 6): the graph's [[PendingModulesCount]] goes down by one, and at 0 every
//! visited module that is still `New` becomes `Unlinked` (one step each, charged before any
//! changes) and the graph's promise is fulfilled.
//!
//! The promise. The graph's PromiseCapability Record is made by no call: the draft's
//! `! NewPromiseCapability(%Promise%)` constructs, through the intrinsic constructor, a pending
//! promise whose prototype is the current realm's %Promise.prototype%, and its resolving
//! functions are reached by no code but the loader's steps (3.b of ContinueModuleLoading, 5.c
//! of InnerModuleLoading). So the loader makes the promise object alone, roots it in the
//! graph's state, and performs what those calls perform: the reject function called with a
//! value is RejectPromise, and the resolve function called with undefined, not an Object, is
//! FulfillPromise; neither is called twice, since [[IsLoading]] is false before either. No
//! step is spent and no `reentry_depth` is counted for them, so neither can throw, as `!` says.
//!
//! Walks do not nest. A walk runs only where no walk runs below it on the Rust stack
//! (`Agent::walking`), so the Rust stack does not grow with the graph (decision 3, "Modules",
//! item 1: no recursion whose depth the graph chooses) and nothing of a load counts against
//! `reentry_depth`. A finish with no walk below (after `load_requested_modules` returned, from
//! a job, from a host function, from a hook no walk called) continues its graph before it
//! returns: it pushes the visit of the loaded module and runs the walk over it. A finish made
//! by host code that a walk called (the load hook, and whatever that hook runs) does not: it
//! leaves its ContinueModuleLoading, with its module or its thrown value, on the list
//! `Agent::load_left`. When the host code returns to the walk, the walk's loop moves the list
//! onto its stack, the first finish's on top, before it reads anything else: each continuation
//! runs with its whole subtree before the next one, and all of them before the next request of
//! the module whose hook call it was (HOST-59).
//!
//! For a host that finishes, inside a hook call, only the request of that call, the hook calls
//! come in the order of the draft's recursion, depth first, and the graph ends as the draft's.
//! What differs from the draft: a host that finishes several requests in one hook call, or reads
//! the graph after its finish in the same call, sees the hook calls and the effects of those
//! finishes only after its call returns, where the draft's recursion has made them inside each
//! finish. The result equals that of the same finishes made after `load_requested_modules`
//! returned, at every `reentry_depth`.
//!
//! Visited. [[Visited]] is a list of the graph, charged as it grows; a module also keeps the
//! number of the last graph that put it there (`ModuleRecord::visited_by`), so "Visited does
//! not contain module" reads one field, and the list is searched, a step per entry, only for a
//! module another graph put on its list after this one did.
//!
//! Termination (decision 10). A walk that a budget, an interrupt or a fault ends drops its
//! visits and ends every graph it was walking: [[IsLoading]] false, the promise left pending,
//! the modules that were `New` left `New` (HOST-76), and a later finish of one of its loads
//! answers `Normal(())` and changes nothing. The end of a graph is one step no budget divides:
//! the steps of the change to `Unlinked` are charged first, and FulfillPromise charges nothing
//! before it sets the promise's state, so the visited modules become `Unlinked` and the promise
//! fulfilled with nothing between them. What can still end the run after it is the queueing of
//! the promise's reactions (a step and an entry each), as for every promise of the engine; such
//! a run leaves the modules `Unlinked` and the promise fulfilled. A run that ends is so in one
//! of two states: the modules `New` and the promise pending, or the modules `Unlinked` and the
//! promise fulfilled. A rejection likewise: RejectPromise sets the state before it charges
//! anything (the rejection tracker, the reactions), so the promise is pending or rejected.
//!
//! The roots. A `LoadRequest` roots its referrer and holds its payload; the payload `Graph`
//! holds the graph's state, which roots the graph's first module (every module the walk visits
//! is reached from it through [[LoadedModules]]) and its promise, and charges its own box and
//! its list through `HostBytes`, given back when it drops. A request dropped unfinished
//! releases them at the next safe point (HOST-67). A continuation left for the walk roots its
//! thrown value; its module is in its referrer's [[LoadedModules]].

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::Cell;

use crate::heap::arena::Handle;
use crate::host::agent::Agent;
use crate::host::host_bytes::HostBytes;
use crate::host::outcome::{Completion, ModuleStatus, Termination};
use crate::host::{
    ErrorKind, HookCx, Host, HostDefined, ImportAttribute, LoadParts, LoadRequest, Referrer,
};
use crate::realm::intrinsics::Intrinsic;
use crate::script::{exact, vec_bytes};
use crate::value::{ModuleRef, ObjectRef, Root, Value};

/// A PromiseCapability Record (`#sec-promisecapability-records`) of the intrinsic %Promise%:
/// its [[Promise]], rooted. Its [[Resolve]] and [[Reject]] are not made: no code but the engine
/// reaches them, so the engine performs their steps on the promise (the module documentation,
/// "The promise"). `story:dynamic-import` settles a rejection with RejectPromise and a
/// namespace through the steps of a promise resolve function, because a namespace object can
/// export `then`.
pub(crate) struct Capability {
    pub(crate) promise: Root,
}

/// The GraphLoadingState Record of LoadRequestedModules (Table 45), shared by the graph's load
/// requests and visits. [[PromiseCapability]] is `capability`, [[IsLoading]] `is_loading`,
/// [[PendingModulesCount]] `pending`, [[Visited]] `visited`, [[HostDefined]] `host_defined`.
pub(crate) struct GraphLoadingState {
    /// The number of this graph loading among the agent's, from 1 (`Agent::graph_count`).
    number: u64,
    is_loading: Cell<bool>,
    /// A walk of the graph ended in `Terminated`: a later finish changes nothing (HOST-76).
    terminated: Cell<bool>,
    pending: Cell<u64>,
    visited: Cell<Vec<Handle>>,
    /// The charge of `visited`'s room.
    visited_charge: Cell<Option<HostBytes>>,
    host_defined: Option<HostDefined>,
    capability: Capability,
    /// The root of the module LoadRequestedModules was called on.
    _module: Root,
    /// The charge of this record's box.
    _charge: HostBytes,
}

impl GraphLoadingState {
    /// End the graph for a termination of its walk.
    fn terminate(&self) {
        self.is_loading.set(false);
        self.terminated.set(true);
    }
}

/// The bytes of the `Rc` box of a [`GraphLoadingState`].
const GRAPH_BYTES: usize = size_of::<GraphLoadingState>() + 2 * size_of::<usize>();

/// The payload of a load (`#sec-HostLoadImportedModule`, payload): a GraphLoadingState Record,
/// or the PromiseCapability Record of an `import()` (`docs/design/engine.md`, decision 3,
/// "Modules", item 5).
pub(crate) enum LoadPayload {
    Graph(Rc<GraphLoadingState>),
    Dynamic(Capability),
}

/// One entry of the walk, of the graph `graph`.
pub(crate) struct Visit {
    graph: Rc<GraphLoadingState>,
    work: Work,
}

/// What an entry of the walk does.
enum Work {
    /// The loop of InnerModuleLoading over the module's [[RequestedModules]], from the index
    /// `next`.
    Requests { module: Handle, next: u32 },
    /// ContinueModuleLoading with the result of a finish made by host code the walk called (the
    /// module documentation, "Walks do not nest"): a module, or the root of a thrown value.
    Continue(Result<Handle, Root>),
}

/// What the walk reads of one request of a module.
enum RequestRead {
    /// The module has no request at the index.
    End,
    /// A request with an attribute key not in `SUPPORTED_IMPORT_ATTRIBUTES`.
    Unsupported,
    /// A request [[LoadedModules]] has a module for.
    Loaded(Handle),
    /// A request to ask the host for: the specifier and the attributes, as written.
    Load(Vec<u16>, Vec<ImportAttribute>, HostBytes),
}

impl<H: Host> Agent<H> {
    /// LoadRequestedModules (`#sec-LoadRequestedModules`) of `module` with `host_defined`: the
    /// graph's promise, of the current realm. A termination of the walk ends the graph
    /// (pending promise, modules `New`) and the call.
    pub(crate) fn load_requested(
        &mut self,
        module: Handle,
        host_defined: Option<HostDefined>,
    ) -> Completion<Value> {
        let (graph, promise) = self.new_graph(module, host_defined)?;
        let base = self.loading.len();
        let walked = match self.visit_module(&graph, module) {
            Ok(()) => self.walk_from(base),
            Err(abrupt) => {
                self.end_walk(base);
                Err(abrupt)
            }
        };
        if walked.is_err() {
            graph.terminate();
        }
        walked.map(|()| Value::Object(promise))
    }

    /// LoadRequestedModules of `module` with no hostDefined, for ContinueDynamicImport
    /// (`module/dynamic.rs`): with no walk below, as [`Agent::load_requested`]; under a walk,
    /// the graph's first visit is left to that walk as a continuation with the module, as a
    /// finish made there leaves its own (the module documentation, "Walks do not nest"), and
    /// the graph's promise is answered pending.
    pub(crate) fn load_requested_left(&mut self, module: Handle) -> Completion<Value> {
        if self.may_nest() {
            return self.load_requested(module, None);
        }
        let (graph, promise) = self.new_graph(module, None)?;
        let left = self.leave_continuation(&graph, Ok(module));
        if left.is_err() {
            graph.terminate();
        }
        left.map(|()| Value::Object(promise))
    }

    /// Steps 1 to 3 of LoadRequestedModules of `module` with `host_defined`: the graph's
    /// state, with its promise of the current realm, which it roots.
    fn new_graph(
        &mut self,
        module: Handle,
        host_defined: Option<HostDefined>,
    ) -> Completion<(Rc<GraphLoadingState>, ObjectRef)> {
        let charge =
            self.scoped_charge_host_bytes(u64::try_from(GRAPH_BYTES).unwrap_or(u64::MAX))?;
        // 1. Let pc be ! NewPromiseCapability(%Promise%). Construct(%Promise%, « executor »)
        // makes a pending promise whose [[Prototype]] is the current realm's
        // %Promise.prototype% (OrdinaryCreateFromConstructor with newTarget %Promise%, steps 3
        // to 8 of `#sec-promise-executor`) and hands the executor resolving functions that only
        // the loader can reach; the loader performs their steps itself (the module
        // documentation, "The promise"), so the promise alone is made, with no call, and is
        // rooted before anything else can collect.
        let prototype = self.current_intrinsic(Intrinsic::PromisePrototype)?;
        let promise = self.new_promise_object(prototype)?;
        let capability = Capability {
            promise: self.heap.roots.add(Value::Object(promise)),
        };
        self.graph_count = self.graph_count.saturating_add(1);
        let graph = Rc::new(GraphLoadingState {
            number: self.graph_count,
            is_loading: Cell::new(true),
            terminated: Cell::new(false),
            pending: Cell::new(1),
            visited: Cell::new(Vec::new()),
            visited_charge: Cell::new(None),
            host_defined,
            capability,
            _module: self.heap.roots.add_module(module),
            _charge: charge,
        });
        Ok((graph, promise))
    }

    /// Whether `request` may be finished with `result`, read before anything changes: the
    /// referrer's [[LoadedModules]] holds no other module for the request
    /// (FinishLoadingImportedModule, step 1.b, HOST-63), whichever kind the referrer is
    /// (`module/dynamic.rs`, "[[LoadedModules]]").
    pub(crate) fn finish_mismatch(
        &self,
        request: &LoadRequest,
        result: Result<Handle, Value>,
    ) -> bool {
        let Ok(module) = result else {
            return false;
        };
        matches!(
            self.loaded_at(request.referrer(), request.index),
            Some(Some(existing)) if existing != module
        )
    }

    /// Whether `request` asks for a JSON module and `result` is a module of another kind, read
    /// before anything changes (HOST-64; `#sec-HostLoadImportedModule`: with the attribute
    /// `type` `"json"`, "result must either be the Completion Record returned by an invocation
    /// of ParseJSONModule or a throw completion"): a module whose record is not synthetic
    /// (`json.rs`). The read of the attributes charges no step: a request reaches the host only
    /// with keys of `SUPPORTED_IMPORT_ATTRIBUTES`, each once (a key written twice is an early
    /// error), so the host's list bounds it.
    pub(crate) fn finish_not_json(
        &self,
        request: &LoadRequest,
        result: Result<Handle, Value>,
    ) -> bool {
        let Ok(module) = result else {
            return false;
        };
        let json = request.attributes().iter().any(|attribute| {
            attribute.key.iter().copied().eq("type".encode_utf16())
                && attribute.value.iter().copied().eq("json".encode_utf16())
        });
        json && self
            .heap
            .modules
            .get(module)
            .is_ok_and(|record| record.synthetic.is_none())
    }

    /// FinishLoadingImportedModule (`#sec-FinishLoadingImportedModule`) of `request` with
    /// `result`, whose handles and mismatch the caller checked: step 1 keeps the module in the
    /// referrer's [[LoadedModules]], by the referrer's kind; step 2 continues by the payload.
    /// A finish of a load whose graph a termination ended changes nothing.
    pub(crate) fn finish_load(
        &mut self,
        request: LoadRequest,
        result: Result<Handle, Value>,
    ) -> Completion<()> {
        if let LoadPayload::Graph(graph) = &request.payload
            && graph.terminated.get()
        {
            return Ok(());
        }
        if let Ok(module) = result
            && !self.keep_loaded(request.referrer(), request.index, module)
        {
            return Err(self.fault());
        }
        let LoadRequest { payload, .. } = request;
        match payload {
            LoadPayload::Graph(graph) => {
                let continued = if self.may_nest() {
                    let base = self.loading.len();
                    match self.continue_loading(&graph, result) {
                        Ok(()) => self.walk_from(base),
                        Err(abrupt) => {
                            self.end_walk(base);
                            Err(abrupt)
                        }
                    }
                } else {
                    self.leave_continuation(&graph, result)
                };
                if continued.is_err() {
                    graph.terminate();
                }
                continued
            }
            LoadPayload::Dynamic(capability) => self.continue_dynamic_import(capability, result),
        }
    }

    /// Whether a finish continues its graph in a walk of its own: exactly when no walk runs
    /// below it (the module documentation, "Walks do not nest").
    fn may_nest(&self) -> bool {
        !self.walking
    }

    /// Leave ContinueModuleLoading of `graph` with `result` to the walk below, after the
    /// continuations left before it (the module documentation, "Walks do not nest"); nothing for a graph
    /// that stopped loading (ContinueModuleLoading, step 1). Its entry is charged before it is
    /// kept.
    fn leave_continuation(
        &mut self,
        graph: &Rc<GraphLoadingState>,
        result: Result<Handle, Value>,
    ) -> Completion<()> {
        if !graph.is_loading.get() {
            return Ok(());
        }
        let mut left = core::mem::take(&mut self.load_left);
        let reserved = self.reserve_vec(&mut left, 1);
        let pushed = reserved.map(|()| {
            left.push(Visit {
                graph: Rc::clone(graph),
                work: Work::Continue(result.map_err(|value| self.heap.roots.add(value))),
            })
        });
        self.load_left = left;
        match pushed {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err(self.fault()),
            Err(abrupt) => Err(abrupt),
        }
    }

    /// Move the continuations left by host code the walk called onto the walk, the first finish's on
    /// top, the walk's room charged before. The move is one per finish the host made, which
    /// the finish paid for; the steps of each are spent when the walk takes it.
    fn take_left(&mut self) -> Completion<()> {
        if self.load_left.is_empty() {
            return Ok(());
        }
        let mut left = core::mem::take(&mut self.load_left);
        let mut loading = core::mem::take(&mut self.loading);
        let reserved = self.reserve_vec(&mut loading, left.len());
        let moved = reserved.map(|()| {
            while let Some(visit) = left.pop() {
                if loading.push(visit).is_err() {
                    return false;
                }
            }
            true
        });
        self.loading = loading;
        self.load_left = left;
        match moved {
            Ok(true) => Ok(()),
            Ok(false) => Err(self.fault()),
            Err(abrupt) => Err(abrupt),
        }
    }

    /// ContinueModuleLoading (`#sec-ContinueModuleLoading`): nothing once the graph stopped
    /// loading; a module is visited (InnerModuleLoading); a thrown value stops the graph and
    /// rejects its promise with it (HOST-61).
    fn continue_loading(
        &mut self,
        graph: &Rc<GraphLoadingState>,
        result: Result<Handle, Value>,
    ) -> Completion<()> {
        if !graph.is_loading.get() {
            return Ok(());
        }
        match result {
            Ok(module) => self.visit_module(graph, module),
            Err(error) => {
                let promise = self.graph_promise(graph)?;
                graph.is_loading.set(false);
                // 3.b. Perform ! Call(state.[[PromiseCapability]].[[Reject]], undefined,
                // « moduleCompletion.[[Value]] »). The reject function is reached by no code
                // but the loader, and [[IsLoading]] was true, so it was not called before: its
                // steps are RejectPromise(promise, reason) (`#sec-createresolvingfunctions`,
                // step 4). RejectPromise sets the state before it charges anything.
                self.reject_promise(promise, error)
            }
        }
    }

    /// ContinueModuleLoading of a continuation left for the walk, with `result`; a
    /// thrown value stays rooted until the promise holds it.
    fn continue_left(
        &mut self,
        graph: &Rc<GraphLoadingState>,
        result: Result<Handle, Root>,
    ) -> Completion<()> {
        let read = match &result {
            Ok(module) => Ok(*module),
            Err(thrown) => match self.heap.roots.get(thrown) {
                Ok(value) => Err(value),
                Err(_) => return Err(self.fault()),
            },
        };
        let continued = self.continue_loading(graph, read);
        drop(result);
        continued
    }

    /// The promise of `graph`'s PromiseCapability Record.
    fn graph_promise(&mut self, graph: &GraphLoadingState) -> Completion<ObjectRef> {
        match self.heap.roots.get(&graph.capability.promise) {
            Ok(Value::Object(promise)) => Ok(promise),
            _ => Err(self.fault()),
        }
    }

    /// The start of InnerModuleLoading (`#sec-InnerModuleLoading`) of `module`, one step: a
    /// `New` module not visited yet is put on [[Visited]], its requests added to
    /// [[PendingModulesCount]], and its visit pushed for the loop; any other module ends at
    /// once with steps 3 to 6.
    fn visit_module(&mut self, graph: &Rc<GraphLoadingState>, module: Handle) -> Completion<()> {
        self.charge_steps(1)?;
        if !graph.is_loading.get() {
            return Ok(());
        }
        let Ok(record) = self.heap.modules.get(module) else {
            return Err(self.fault());
        };
        let fresh = record.status == ModuleStatus::New;
        let (visited_by, count) = (record.visited_by, record.request_count());
        if !fresh || self.is_visited(graph, module, visited_by)? {
            return self.module_loaded(graph);
        }
        self.append_visited(graph, module)?;
        if let Ok(record) = self.heap.modules.get_mut(module) {
            record.visited_by = graph.number;
        }
        let count = u64::try_from(count).unwrap_or(u64::MAX);
        graph.pending.set(graph.pending.get().saturating_add(count));
        let mut loading = core::mem::take(&mut self.loading);
        let reserved = self.reserve_vec(&mut loading, 1);
        let pushed = reserved.map(|()| {
            loading.push(Visit {
                graph: Rc::clone(graph),
                work: Work::Requests { module, next: 0 },
            })
        });
        self.loading = loading;
        match pushed {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err(self.fault()),
            Err(abrupt) => Err(abrupt),
        }
    }

    /// Whether [[Visited]] of `graph` holds `module`, whose record names `visited_by` as the
    /// last graph that put it on its list: one read for this graph or none, else a search of
    /// the list, one step per entry.
    fn is_visited(
        &mut self,
        graph: &GraphLoadingState,
        module: Handle,
        visited_by: u64,
    ) -> Completion<bool> {
        if visited_by == graph.number {
            return Ok(true);
        }
        if visited_by == 0 {
            return Ok(false);
        }
        let visited = graph.visited.take();
        let searched = self
            .charge_steps(u64::try_from(visited.len()).unwrap_or(u64::MAX))
            .map(|()| visited.contains(&module));
        graph.visited.set(visited);
        searched
    }

    /// Append `module` to [[Visited]] of `graph`, its room charged before it grows.
    fn append_visited(&mut self, graph: &GraphLoadingState, module: Handle) -> Completion<()> {
        let mut visited = graph.visited.take();
        if visited.len() == visited.capacity() {
            let wanted = visited.capacity().saturating_mul(2).max(4);
            let bytes = vec_bytes::<Handle>(wanted);
            let mut charge = graph.visited_charge.take();
            let charged = match charge.as_mut() {
                Some(held) => match self.scoped_resize_host_bytes(held, bytes) {
                    Ok(resized) => resized,
                    Err(_) => Err(self.fault()),
                },
                None => self.scoped_charge_host_bytes(bytes).map(|held| {
                    charge = Some(held);
                }),
            };
            graph.visited_charge.set(charge);
            if let Err(abrupt) = charged {
                graph.visited.set(visited);
                return Err(abrupt);
            }
            #[expect(
                clippy::disallowed_methods,
                reason = "the room of [[Visited]], charged through its `HostBytes` before it grows"
            )]
            let reserved = visited.try_reserve_exact(wanted.saturating_sub(visited.len()));
            if reserved.is_err() {
                graph.visited.set(visited);
                return Err(self.terminate(Termination::MemoryBudget));
            }
        }
        visited.push(module);
        graph.visited.set(visited);
        Ok(())
    }

    /// Steps 3 to 6 of InnerModuleLoading: one load of the graph less; at none left the graph
    /// stops loading, every visited module still `New` becomes `Unlinked`, and the promise is
    /// fulfilled with undefined (HOST-60), with nothing charged between the two (the module
    /// documentation, "Termination").
    fn module_loaded(&mut self, graph: &GraphLoadingState) -> Completion<()> {
        let Some(pending) = graph.pending.get().checked_sub(1) else {
            return Err(self.fault());
        };
        graph.pending.set(pending);
        if pending > 0 {
            return Ok(());
        }
        let promise = self.graph_promise(graph)?;
        let visited = graph.visited.take();
        if let Err(abrupt) = self.charge_steps(u64::try_from(visited.len()).unwrap_or(u64::MAX)) {
            graph.pending.set(1);
            graph.visited.set(visited);
            return Err(abrupt);
        }
        graph.is_loading.set(false);
        for &module in &visited {
            if let Ok(record) = self.heap.modules.get_mut(module)
                && record.status == ModuleStatus::New
            {
                record.status = ModuleStatus::Unlinked;
            }
        }
        graph.visited.set(visited);
        // 5.c. Perform ! Call(state.[[PromiseCapability]].[[Resolve]], undefined,
        // « undefined »). The resolve function is reached by no code but the loader, and
        // [[IsLoading]] was true, so it was not called before; undefined is not an Object, so
        // its steps are FulfillPromise(promise, undefined) (`#sec-createresolvingfunctions`,
        // step 2.e). FulfillPromise sets the state before it charges anything: the queueing of
        // the reactions is all that can end the run after the change above.
        self.fulfill_promise(promise, Value::Undefined)
    }

    /// The loop of InnerModuleLoading over the visits above `base`, with `Agent::walking` set
    /// while it runs and put back after it, however it ended (the module documentation, "Walks
    /// do not nest"); on a termination every graph with a visit above `base` ends and its
    /// visits go. Called only where no walk runs.
    fn walk_from(&mut self, base: usize) -> Completion<()> {
        self.walking = true;
        let walked = self.walk(base);
        self.walking = false;
        if walked.is_err() {
            self.end_walk(base);
        }
        walked
    }

    /// Drop the visits above `base` and the continuations left for the walk, each
    /// ending its graph.
    fn end_walk(&mut self, base: usize) {
        while self.loading.len() > base {
            if let Some(visit) = self.loading.pop() {
                visit.graph.terminate();
            }
        }
        while let Some(visit) = self.load_left.pop() {
            visit.graph.terminate();
        }
    }

    /// Step 2.d of InnerModuleLoading for the visit on top, until the stack is back at
    /// `base`, the continuations left for it taken first: a graph that stopped
    /// loading drops its entry; a continuation runs ContinueModuleLoading; a visit past its
    /// last request ends with steps 3 to 6; otherwise one step, and the next request is read:
    /// an unsupported attribute rejects the graph with a `SyntaxError` and calls no hook
    /// (HOST-58), a loaded module is visited, any other request goes to the host.
    fn walk(&mut self, base: usize) -> Completion<()> {
        loop {
            self.take_left()?;
            if self.loading.len() <= base {
                break;
            }
            let Some(top) = self.loading.last() else {
                break;
            };
            let graph = Rc::clone(&top.graph);
            let requests = match top.work {
                Work::Requests { module, next } => Some((module, next)),
                Work::Continue(_) => None,
            };
            if !graph.is_loading.get() {
                self.loading.pop();
                continue;
            }
            let Some((module, next)) = requests else {
                if let Some(Visit {
                    work: Work::Continue(result),
                    ..
                }) = self.loading.pop()
                {
                    self.continue_left(&graph, result)?;
                }
                continue;
            };
            let read = self.read_request(module, next)?;
            if let RequestRead::End = read {
                self.loading.pop();
                self.module_loaded(&graph)?;
                continue;
            }
            self.charge_steps(1)?;
            if let Some(Visit {
                work: Work::Requests { next: at, .. },
                ..
            }) = self.loading.last_mut()
            {
                *at = next.saturating_add(1);
            }
            match read {
                RequestRead::End => {}
                RequestRead::Unsupported => {
                    let realm = match self.heap.modules.get(module) {
                        Ok(record) => record.realm,
                        Err(_) => None,
                    };
                    let Some(realm) = realm else {
                        return Err(self.fault());
                    };
                    let error = self.new_error_in(
                        realm,
                        ErrorKind::SyntaxError,
                        "an import attribute of the module request is not supported",
                    )?;
                    self.continue_loading(&graph, Err(Value::Object(error)))?;
                }
                RequestRead::Loaded(loaded) => self.visit_module(&graph, loaded)?,
                RequestRead::Load(specifier, attributes, charge) => {
                    self.host_load(&graph, module, next, (specifier, attributes, charge))?;
                }
            }
        }
        Ok(())
    }

    /// The request `index` of `module`: whether it has one, whether its attribute keys are all
    /// supported (AllImportAttributesSupported, `#sec-AllImportAttributesSupported`, one step
    /// per attribute), the module [[LoadedModules]] has for it, or the specifier and the
    /// attributes to hand to the host, their bytes charged with the request that holds them.
    fn read_request(&mut self, module: Handle, index: u32) -> Completion<RequestRead> {
        let Ok(record) = self.heap.modules.get(module) else {
            return Err(self.fault());
        };
        let position = usize::try_from(index).unwrap_or(usize::MAX);
        let Some(compiled) = record.compiled.as_ref().map(Rc::clone) else {
            // A JSON module has no code and so no request (`json.rs`).
            if record.synthetic.is_some() {
                return Ok(RequestRead::End);
            }
            return Err(self.fault());
        };
        let loaded = record.loaded.get(position).copied().flatten();
        let Some(request) = compiled
            .code
            .module
            .as_ref()
            .and_then(|code| code.requests.get(position))
        else {
            return Ok(RequestRead::End);
        };
        let strings = &compiled.code.strings;
        let text = |index: u32| strings.get(usize::try_from(index).unwrap_or(usize::MAX));
        self.charge_steps(u64::try_from(request.attributes.len()).unwrap_or(u64::MAX))?;
        for &(key, _) in &request.attributes {
            let Some(key) = text(key) else {
                return Err(self.fault());
            };
            let supported = H::SUPPORTED_IMPORT_ATTRIBUTES
                .iter()
                .any(|name| name.encode_utf16().eq(key.iter().copied()));
            if !supported {
                return Ok(RequestRead::Unsupported);
            }
        }
        if let Some(loaded) = loaded {
            return Ok(RequestRead::Loaded(loaded));
        }
        let Some(specifier) = text(request.specifier) else {
            return Err(self.fault());
        };
        let mut bytes =
            vec_bytes::<u16>(specifier.len())
                .saturating_add(vec_bytes::<ImportAttribute>(request.attributes.len()));
        for &(key, value) in &request.attributes {
            let (Some(key), Some(value)) = (text(key), text(value)) else {
                return Err(self.fault());
            };
            bytes = bytes
                .saturating_add(vec_bytes::<u16>(key.len()))
                .saturating_add(vec_bytes::<u16>(value.len()));
        }
        let charge = self.scoped_charge_host_bytes(bytes)?;
        let Some(mut attributes) = exact(request.attributes.len()) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        for &(key, value) in &request.attributes {
            if let (Some(key), Some(value)) = (text(key), text(value)) {
                attributes.push(ImportAttribute {
                    key: key.clone(),
                    value: value.clone(),
                });
            }
        }
        Ok(RequestRead::Load(specifier.clone(), attributes, charge))
    }

    /// HostLoadImportedModule (`#sec-HostLoadImportedModule`) of request `index` of `module`
    /// for `graph`: the request, which roots `module` and holds the graph, charged for its
    /// lists, handed to the hook; the hook may finish it inside (HOST-59). A termination inside
    /// the hook is the walk's.
    fn host_load(
        &mut self,
        graph: &Rc<GraphLoadingState>,
        module: Handle,
        index: u32,
        (specifier, attributes, charge): (Vec<u16>, Vec<ImportAttribute>, HostBytes),
    ) -> Completion<()> {
        let request = LoadRequest::new(LoadParts {
            key: self.heap.key,
            referrer: Referrer::Module(ModuleRef { handle: module }),
            referrer_root: self.heap.roots.add_module(module),
            index,
            specifier,
            attributes,
            host_defined: graph.host_defined.clone(),
            payload: LoadPayload::Graph(Rc::clone(graph)),
            charge,
        });
        let start = self.scope.len();
        H::host_load_imported_module(&mut HookCx { agent: self }, request);
        self.scope.truncate(start);
        self.running()
    }
}

#[cfg(test)]
mod tests {
    use super::GRAPH_BYTES;
    use crate::heap::arena::Handle;
    use crate::host::Source;
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
    use crate::module::ModuleAnswer;
    use crate::script::vec_bytes;
    use crate::value::{Realm, Root, Value};
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// The record ParseModule makes of `text` in `realm`, with a root that keeps it.
    fn parse(agent: &mut Agent<NoHooks>, realm: &Realm, text: &str) -> (Handle, Root) {
        let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
        match agent.parse_module_in(realm, Source::Utf8(text), None) {
            Ok(ModuleAnswer::Module(module)) => (module, agent.heap.roots.add_module(module)),
            _ => panic!("{text:?} did not parse"),
        }
    }

    /// The module documentation, "The roots": a graph charges the box of its record and the
    /// room of its [[Visited]] through `HostBytes`, given back when it drops. A graph of one
    /// module drops at the end of `load_requested`, and the credit of its dropped charges is the
    /// record's box and a room of 4 handles; a graph of 6 modules (the first's 5 requests
    /// loaded, by the test, with modules that have none) grows [[Visited]] to 8 handles. The
    /// charged bytes are read before and after that credit.
    #[test]
    fn a_graph_is_charged_its_record_and_its_visited_list() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let (lone, _lone) = parse(&mut agent, &realm, "");
        let children: Vec<(Handle, Root)> = (0..5).map(|_| parse(&mut agent, &realm, "")).collect();
        let source: String = (0..5).map(|i| format!("import './m{i}.js';")).collect();
        let (first, _first) = parse(&mut agent, &realm, &source);
        let record = agent.heap.modules.get_mut(first).unwrap();
        for (slot, (child, _)) in record.loaded.iter_mut().zip(&children) {
            *slot = Some(*child);
        }
        let graph = u64::try_from(GRAPH_BYTES).unwrap();
        for (module, room) in [(lone, 4), (first, 8)] {
            agent.credit_dropped_host_bytes();
            let promise = agent.load_requested(module, None);
            assert!(matches!(promise, Ok(Value::Object(_))), "{promise:?}");
            let held = agent.heap.accounting.used();
            agent.credit_dropped_host_bytes();
            let credited = held - agent.heap.accounting.used();
            assert_eq!(credited, graph + vec_bytes::<Handle>(room), "room {room}");
        }
    }
}

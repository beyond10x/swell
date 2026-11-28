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
//! changes) and the graph's promise is resolved.
//!
//! Nesting. A load finished inside the hook continues the graph before the hook returns
//! (HOST-59): the finish pushes the visit of the loaded module and runs the walk over what it
//! pushed, a nested loop, as the draft's recursion does. Each nested loop is counted
//! (`Agent::load_nesting`) with the running builtins against `reentry_depth`, which bounds the
//! Rust stack as every re-entry is bounded; at the bound the finish leaves its visit on the
//! stack, where the loop below takes it next, when the hook returns, in the order the draft
//! gives: no hook call moves and the graph ends the same.
//!
//! Visited. [[Visited]] is a list of the graph, charged as it grows; a module also keeps the
//! number of the last graph that put it there (`ModuleRecord::visited_by`), so "Visited does
//! not contain module" reads one field, and the list is searched, a step per entry, only for a
//! module another graph put on its list after this one did.
//!
//! Termination (decision 10). A walk that a budget, an interrupt or a fault ends drops its
//! visits and ends every graph it was walking: [[IsLoading]] false, the promise left pending,
//! the modules that were `New` left `New` (HOST-76), and a later finish of one of its loads
//! answers `Normal(())` and changes nothing.
//!
//! The roots. A `LoadRequest` roots its referrer and holds its payload; the payload `Graph`
//! holds the graph's state, which roots the graph's first module (every module the walk visits
//! is reached from it through [[LoadedModules]]) and the resolving functions of its promise,
//! and charges its own box and its list through `HostBytes`, given back when it drops. A
//! request dropped unfinished releases them at the next safe point (HOST-67).

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::Cell;

use crate::heap::arena::Handle;
use crate::host::agent::Agent;
use crate::host::host_bytes::HostBytes;
use crate::host::outcome::{Abrupt, Completion, ModuleStatus, Termination};
use crate::host::{
    ErrorKind, HookCx, Host, HostDefined, ImportAttribute, LoadParts, LoadRequest, Referrer,
};
use crate::script::{exact, vec_bytes};
use crate::value::{ModuleRef, Root, Value};

/// The resolving functions of a PromiseCapability Record (`#sec-promisecapability-records`),
/// rooted: the promise is reached through them.
pub(crate) struct Capability {
    pub(crate) resolve: Root,
    pub(crate) reject: Root,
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
    #[expect(dead_code, reason = "story:dynamic-import")]
    Dynamic(Capability),
}

/// One entry of the walk: the module InnerModuleLoading visits, of the graph `graph`, and the
/// index of the next request of its [[RequestedModules]] the loop reads.
pub(crate) struct Visit {
    graph: Rc<GraphLoadingState>,
    module: Handle,
    next: u32,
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
        let capability = self.new_intrinsic_promise_capability()?;
        let charge =
            self.scoped_charge_host_bytes(u64::try_from(GRAPH_BYTES).unwrap_or(u64::MAX))?;
        self.graph_count = self.graph_count.saturating_add(1);
        let graph = Rc::new(GraphLoadingState {
            number: self.graph_count,
            is_loading: Cell::new(true),
            terminated: Cell::new(false),
            pending: Cell::new(1),
            visited: Cell::new(Vec::new()),
            visited_charge: Cell::new(None),
            host_defined,
            capability: Capability {
                resolve: self.heap.roots.add(capability.resolve),
                reject: self.heap.roots.add(capability.reject),
            },
            _module: self.heap.roots.add_module(module),
            _charge: charge,
        });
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
        walked.map(|()| Value::Object(capability.promise))
    }

    /// Whether `request` may be finished with `result`, read before anything changes: the
    /// referrer's [[LoadedModules]] holds no other module for the request
    /// (FinishLoadingImportedModule, step 1.b, HOST-63).
    pub(crate) fn finish_mismatch(
        &self,
        request: &LoadRequest,
        result: Result<Handle, Value>,
    ) -> bool {
        let (Ok(module), Referrer::Module(referrer)) = (result, request.referrer()) else {
            return false;
        };
        let loaded = self
            .heap
            .modules
            .get(referrer.handle)
            .ok()
            .and_then(|record| {
                record
                    .loaded
                    .get(usize::try_from(request.index).unwrap_or(usize::MAX))
            })
            .copied()
            .flatten();
        matches!(loaded, Some(existing) if existing != module)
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
        if let Ok(module) = result {
            let Referrer::Module(referrer) = request.referrer() else {
                // Only an `import()` has a script or a realm as its referrer, and none is made
                // before `story:dynamic-import`.
                return Err(self.fault());
            };
            let index = usize::try_from(request.index).unwrap_or(usize::MAX);
            let slot = self
                .heap
                .modules
                .get_mut(referrer.handle)
                .ok()
                .and_then(|record| record.loaded.get_mut(index));
            match slot {
                Some(slot) => {
                    if slot.is_none() {
                        *slot = Some(module);
                    }
                }
                None => return Err(self.fault()),
            }
        }
        let LoadRequest { payload, .. } = request;
        match payload {
            LoadPayload::Graph(graph) => {
                let base = self.loading.len();
                let continued = match self.continue_loading(&graph, result) {
                    Ok(()) if self.may_nest() => self.walk_from(base),
                    Ok(()) => Ok(()),
                    Err(abrupt) => {
                        self.end_walk(base);
                        Err(abrupt)
                    }
                };
                if continued.is_err() {
                    graph.terminate();
                }
                continued
            }
            LoadPayload::Dynamic(capability) => self.continue_dynamic_import(capability, result),
        }
    }

    /// Whether a finish runs the walk it continues in a loop of its own: always when no walk
    /// runs below it; inside a hook while the nested loops and the running builtins stay
    /// within `reentry_depth` (the module documentation, "Nesting").
    fn may_nest(&self) -> bool {
        let below = usize::try_from(self.load_nesting)
            .unwrap_or(usize::MAX)
            .saturating_add(self.activations.len());
        self.load_nesting == 0
            || below < usize::try_from(self.limits.reentry_depth).unwrap_or(usize::MAX)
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
                graph.is_loading.set(false);
                self.settle(&graph.capability.reject, error)
            }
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
                module,
                next: 0,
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
    /// resolved with undefined (HOST-60).
    fn module_loaded(&mut self, graph: &GraphLoadingState) -> Completion<()> {
        let Some(pending) = graph.pending.get().checked_sub(1) else {
            return Err(self.fault());
        };
        graph.pending.set(pending);
        if pending > 0 {
            return Ok(());
        }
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
        self.settle(&graph.capability.resolve, Value::Undefined)
    }

    /// Call the resolving function `function` roots with `value`: `!` in the draft, so a throw
    /// is a broken invariant.
    fn settle(&mut self, function: &Root, value: Value) -> Completion<()> {
        let Ok(function) = self.heap.roots.get(function) else {
            return Err(self.fault());
        };
        match self.call_value(function, Value::Undefined, &[value]) {
            Ok(_) => Ok(()),
            Err(Abrupt::Throw(_)) => Err(self.fault()),
            Err(abrupt) => Err(abrupt),
        }
    }

    /// The loop of InnerModuleLoading over the visits above `base`, counted as one more loop
    /// (the module documentation, "Nesting"); on a termination every graph with a visit above
    /// `base` ends and its visits go.
    fn walk_from(&mut self, base: usize) -> Completion<()> {
        self.load_nesting = self.load_nesting.saturating_add(1);
        let walked = self.walk(base);
        self.load_nesting = self.load_nesting.saturating_sub(1);
        if walked.is_err() {
            self.end_walk(base);
        }
        walked
    }

    /// Drop the visits above `base`, each ending its graph.
    fn end_walk(&mut self, base: usize) {
        while self.loading.len() > base {
            if let Some(visit) = self.loading.pop() {
                visit.graph.terminate();
            }
        }
    }

    /// Step 2.d of InnerModuleLoading for the visit on top, until the stack is back at
    /// `base`: a graph that stopped loading drops its visit; a visit past its last request
    /// ends with steps 3 to 6; otherwise one step, and the next request is read: an
    /// unsupported attribute rejects the graph with a `SyntaxError` and calls no hook
    /// (HOST-58), a loaded module is visited, any other request goes to the host.
    fn walk(&mut self, base: usize) -> Completion<()> {
        while self.loading.len() > base {
            let Some(top) = self.loading.last() else {
                break;
            };
            let (graph, module, next) = (Rc::clone(&top.graph), top.module, top.next);
            if !graph.is_loading.get() {
                self.loading.pop();
                continue;
            }
            let read = self.read_request(module, next)?;
            if let RequestRead::End = read {
                self.loading.pop();
                self.module_loaded(&graph)?;
                continue;
            }
            self.charge_steps(1)?;
            if let Some(top) = self.loading.last_mut() {
                top.next = next.saturating_add(1);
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

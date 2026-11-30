//! The collector (`docs/design/engine.md`, decision 4, "Collector"; `docs/design/host-interface.md`,
//! decision 18): precise, stop-the-world mark and sweep over the arenas. It runs only when the
//! host asks (`collect`) and at safe points, when the bytes allocated since the last collection
//! pass a threshold, or at every safe point with the feature `collect-every-safe-point`
//! (decisions 4 and 13). It runs no ECMAScript code and calls no hook (HOST-129).
//!
//! The mark phase is a loop over explicit worklists, never a Rust recursion, fed by two kinds
//! of sites, each defined once in the file of what it traces and called from here in a fixed
//! order:
//!
//! - a root site per module that owns roots, `fn trace_roots(agent, mark: &mut Mark)`: the root
//!   table (`heap/roots.rs`), the GlobalSymbolRegistry (`heap/mod.rs`, `trace_registry`,
//!   written by `story:symbol-constructor-and-well-known-symbols`), the handles of the running
//!   `with_cx`, host function and hook scopes (`host/agent.rs`), the agent-wide values
//!   (`realm/mod.rs`), the slots of running builtins (`object/builtin_function.rs`) and the
//!   frame stack (`interp/mod.rs`);
//! - a trace function per kind of record, `fn trace(&self, mark: &mut Mark)`: strings
//!   (`heap/string.rs`), symbols and Private Names (`heap/mod.rs`), objects (`object/mod.rs`, which calls the trace
//!   of the object's kind in `object/*.rs` and `host/host_object.rs`), realm records (`realm/mod.rs`, with the global
//!   environment of `env/global.rs`), environment records (`env/mod.rs`), script records
//!   (`script.rs`) and BigInt records (`heap/bigint.rs`, which own no handle).
//!
//! The workspace lives in the arenas and is charged with their capacity (`heap/arena.rs`): a
//! mark word per slot, room on a worklist per slot and a head word per slot. A collection takes
//! it out of the arenas, marks an item when a site reports it and puts it on its arena's
//! worklist only the first time, so a worklist holds at most one entry per slot; it gives the
//! workspace back cleared. A collection allocates nothing, so one that starts at the memory
//! limit finishes.
//!
//! Weak tables (`story:weak-map-and-weak-set`, `object/weak_collection.rs`) are marked by
//! linear ephemeron marking: a WeakMap's trace reports the value of each entry whose key is
//! marked and puts each other entry on the pending list of its key's slot, headed by the slot's
//! head word and linked through the entries; when the worklist hands out a key, the values of
//! its pending list are reported and the list is emptied. After marking, before the sweep, every
//! marked weak table drops its entries whose key is not marked, so a key reachable only through
//! values of such entries is freed with them.
//!
//! A site whose owner comes in a later story reports nothing, since no such record can exist
//! before it. A handle a site reports that is stale or of another agent (a report for a slot
//! marked by another generation, or a record that is not there when it is traced) ends the
//! collection in `Terminated(EngineFault)`, before anything is swept. The sweep then frees every
//! record not marked, in slot order, drops what it owns (host data included) and credits the
//! bytes it owned; the slot stays charged with its arena's capacity.

use super::Heap;
use super::arena::{Access, Handle, Marked, Workspace};
use crate::host::agent::Agent;
use crate::host::{CollectReport, Host};
use crate::object::ObjectKind;
use crate::object::weak_collection::WeakKey;
use crate::value::{ObjectRef, Value};
#[cfg(test)]
use alloc::vec::Vec;

/// What a site reports: a handle into one of the arenas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    String(Handle),
    Symbol(Handle),
    /// A Private Name (`heap/mod.rs`, `PrivateNameRecord`).
    PrivateName(Handle),
    Object(Handle),
    Realm(Handle),
    Environment(Handle),
    Script(Handle),
    /// A module record (`module/mod.rs`).
    Module(Handle),
    /// A BigInt (`heap/bigint.rs`, `BigIntRecord`).
    BigInt(Handle),
}

/// The mark phase's state: the workspace of each arena, taken out of the arenas for the
/// collection, and whether a site reported a stale handle. It is the [`crate::Tracer`] host
/// data reports through.
pub(crate) struct Mark {
    /// The agent's key, carried by every handle of its heap.
    key: u32,
    strings: Workspace,
    symbols: Workspace,
    private_names: Workspace,
    objects: Workspace,
    realms: Workspace,
    environments: Workspace,
    scripts: Workspace,
    bigints: Workspace,
    modules: Workspace,
    /// A site reported a stale handle, or one of another agent.
    stale: bool,
    /// The trace of a FinalizationRegistry ran: the passes after marking walk the marked records
    /// for registries only when one did (`Mark::saw_registry`).
    registries: bool,
    /// The slot of the object being traced plus one, 0 between objects: the link a weak table
    /// gives an entry it puts on a pending list ([`Mark::pend`]).
    tracing: u32,
    /// Whether a weak table put an entry on a pending list in this mark phase ([`Mark::pend`]).
    /// Until one does, every pending list is empty, so a marked key has none to release.
    pended: bool,
    /// Whether the mark phase traced an object of a kind the pass after marking serves
    /// ([`AfterMark::of`]). Without one, that pass would visit the marked objects for nothing.
    tables: bool,
    /// The sites called, in order, in the counting build of the tests; `None` in the Mark of
    /// a collection, whose sites no test reads.
    #[cfg(test)]
    calls: Option<Vec<&'static str>>,
    /// The counting build: pushes a worklist had no room for.
    #[cfg(test)]
    allocations: u64,
    /// The counting build: the most entries the worklists held at once.
    #[cfg(test)]
    peak: usize,
}

impl Mark {
    /// Take the workspace out of the arenas of `heap` for a mark phase: moves it, allocates
    /// nothing.
    pub(crate) fn take(heap: &mut Heap) -> Mark {
        Mark {
            key: heap.key,
            strings: heap.strings.take_workspace(),
            symbols: heap.symbols.take_workspace(),
            private_names: heap.private_names.take_workspace(),
            objects: heap.objects.take_workspace(),
            realms: heap.realms.take_workspace(),
            environments: heap.environments.take_workspace(),
            scripts: heap.scripts.take_workspace(),
            bigints: heap.bigints.take_workspace(),
            modules: heap.modules.take_workspace(),
            stale: false,
            registries: false,
            tracing: 0,
            pended: false,
            tables: false,
            #[cfg(test)]
            calls: Some(Vec::new()),
            #[cfg(test)]
            allocations: 0,
            #[cfg(test)]
            peak: 0,
        }
    }

    /// Give the workspace back to the arenas of `heap`, the worklists empty; the mark words
    /// stay for the sweep.
    fn give_back(self, heap: &mut Heap) {
        heap.strings.give_back_workspace(self.strings);
        heap.symbols.give_back_workspace(self.symbols);
        heap.private_names.give_back_workspace(self.private_names);
        heap.objects.give_back_workspace(self.objects);
        heap.realms.give_back_workspace(self.realms);
        heap.environments.give_back_workspace(self.environments);
        heap.scripts.give_back_workspace(self.scripts);
        heap.bigints.give_back_workspace(self.bigints);
        heap.modules.give_back_workspace(self.modules);
    }

    /// Report `item`: mark it, and put it on its arena's worklist the first time. A report for
    /// a slot marked by another generation or of another agent is a stale handle.
    #[inline]
    pub(crate) fn push(&mut self, item: Item) {
        let (workspace, handle) = match item {
            Item::String(handle) => (&mut self.strings, handle),
            Item::Symbol(handle) => (&mut self.symbols, handle),
            Item::PrivateName(handle) => (&mut self.private_names, handle),
            Item::Object(handle) => (&mut self.objects, handle),
            Item::Realm(handle) => (&mut self.realms, handle),
            Item::Environment(handle) => (&mut self.environments, handle),
            Item::Script(handle) => (&mut self.scripts, handle),
            Item::BigInt(handle) => (&mut self.bigints, handle),
            Item::Module(handle) => (&mut self.modules, handle),
        };
        if handle.key != self.key {
            self.stale = true;
            return;
        }
        match workspace.mark(handle.index, handle.generation) {
            Marked::New | Marked::Before => {}
            Marked::Stale => self.stale = true,
            Marked::Full => {
                #[cfg(test)]
                {
                    self.allocations += 1;
                }
                self.stale = true;
            }
        }
        #[cfg(test)]
        {
            let held = self.strings.held()
                + self.symbols.held()
                + self.private_names.held()
                + self.objects.held()
                + self.realms.held()
                + self.environments.held()
                + self.scripts.held()
                + self.bigints.held()
                + self.modules.held();
            self.peak = self.peak.max(held);
        }
    }

    /// Report the handle `value` holds, if any.
    #[inline]
    pub(crate) fn value(&mut self, value: Value) {
        match value {
            Value::Undefined | Value::Null | Value::Boolean(_) | Value::Number(_) => {}
            Value::String(string) => self.push(Item::String(string.handle)),
            Value::Object(object) => self.push(Item::Object(object.handle)),
            Value::Symbol(symbol) => self.push(Item::Symbol(symbol.handle)),
            Value::BigInt(bigint) => self.push(Item::BigInt(bigint.handle)),
        }
    }

    /// Report an object.
    #[inline]
    pub(crate) fn object(&mut self, object: ObjectRef) {
        self.push(Item::Object(object.handle));
    }

    /// The agent's key: a site that keeps a handle without it (`module/mod.rs`,
    /// `ScriptOrModule`) makes the handle with it.
    pub(crate) fn key(&self) -> u32 {
        self.key
    }

    /// Every site calls this first with its name; the counting build of the tests records it.
    #[inline]
    pub(crate) fn count(&mut self, site: &'static str) {
        #[cfg(test)]
        if let Some(calls) = &mut self.calls {
            calls.push(site);
        }
        #[cfg(not(test))]
        let _ = site;
    }

    /// A FinalizationRegistry is being traced: the collection walks the marked records for
    /// registries after marking.
    pub(crate) fn saw_registry(&mut self) {
        self.registries = true;
    }

    /// The sites called so far, in order.
    #[cfg(test)]
    pub(crate) fn calls(&self) -> &[&'static str] {
        self.calls.as_deref().unwrap_or(&[])
    }

    /// Whether `item` is marked: a weak table reads it for the key of each entry.
    pub(crate) fn is_marked(&self, item: Item) -> bool {
        let (workspace, handle) = match item {
            Item::String(handle) => (&self.strings, handle),
            Item::Symbol(handle) => (&self.symbols, handle),
            Item::PrivateName(handle) => (&self.private_names, handle),
            Item::Object(handle) => (&self.objects, handle),
            Item::Realm(handle) => (&self.realms, handle),
            Item::Environment(handle) => (&self.environments, handle),
            Item::Script(handle) => (&self.scripts, handle),
            Item::BigInt(handle) => (&self.bigints, handle),
            Item::Module(handle) => (&self.modules, handle),
        };
        workspace.is_marked(handle.index, handle.generation)
    }

    /// The workspace of the arena of a weak key (an object or a Symbol) and the slot, or `None`
    /// for any other item; a handle of another agent is a stale handle.
    fn weak_slot(&mut self, item: Item) -> Option<(&mut Workspace, u32)> {
        let (workspace, handle) = match item {
            Item::Object(handle) => (&mut self.objects, handle),
            Item::Symbol(handle) => (&mut self.symbols, handle),
            _ => return None,
        };
        if handle.key != self.key {
            self.stale = true;
            return None;
        }
        Some((workspace, handle.index))
    }

    /// Put the entry of the table being traced keyed by `key`, not marked yet, at the head of
    /// the pending list of the key's slot (linear ephemeron marking, `story:weak-map-and-weak-set`)
    /// and answer the link it replaces, which the entry keeps (0 for the end of the list). A
    /// key of no weak arena, of another agent or with no slot is a stale handle. Allocates
    /// nothing.
    pub(crate) fn pend(&mut self, key: Item) -> u32 {
        self.pended = true;
        let link = self.tracing;
        let replaced = match self.weak_slot(key) {
            Some((workspace, index)) if link != 0 => workspace.pend(index, link),
            _ => None,
        };
        replaced.unwrap_or_else(|| {
            self.stale = true;
            0
        })
    }

    /// Take the pending list of the slot of `item`, now marked, leaving it empty: the link of
    /// its first entry, 0 for none.
    fn take_pending(&mut self, item: Item) -> u32 {
        self.weak_slot(item)
            .map_or(0, |(workspace, index)| workspace.take_head(index))
    }

    /// The handle of the marked object of slot `index`, a weak table on a pending list.
    fn marked_object(&self, index: u32) -> Option<Handle> {
        let generation = self.objects.marked_generation(index)?;
        Some(Handle {
            key: self.key,
            index,
            generation,
        })
    }

    /// The next marked item to trace, as the handle it was marked by.
    #[inline]
    fn pop(&mut self) -> Option<Item> {
        let key = self.key;
        let handle = |(index, generation): (u32, u32)| Handle {
            key,
            index,
            generation,
        };
        if let Some(slot) = self.objects.pop() {
            return Some(Item::Object(handle(slot)));
        }
        if let Some(slot) = self.strings.pop() {
            return Some(Item::String(handle(slot)));
        }
        if let Some(slot) = self.symbols.pop() {
            return Some(Item::Symbol(handle(slot)));
        }
        if let Some(slot) = self.private_names.pop() {
            return Some(Item::PrivateName(handle(slot)));
        }
        if let Some(slot) = self.environments.pop() {
            return Some(Item::Environment(handle(slot)));
        }
        if let Some(slot) = self.realms.pop() {
            return Some(Item::Realm(handle(slot)));
        }
        if let Some(slot) = self.scripts.pop() {
            return Some(Item::Script(handle(slot)));
        }
        if let Some(slot) = self.modules.pop() {
            return Some(Item::Module(handle(slot)));
        }
        if let Some(slot) = self.bigints.pop() {
            return Some(Item::BigInt(handle(slot)));
        }
        None
    }
}

/// A site reported a stale handle, or one of another agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stale;

/// The mark phase: the root sites in their fixed order, then the worklists until they are
/// empty, each record read, checked and traced once by the trace function of its kind.
pub(crate) fn mark_phase<H: Host>(agent: &Agent<H>, mark: &mut Mark) -> Result<(), Stale> {
    super::roots::trace_roots(agent, mark);
    super::trace_registry(agent, mark);
    crate::host::agent::trace_roots(agent, mark);
    crate::realm::trace_roots(agent, mark);
    crate::object::builtin_function::trace_roots(agent, mark);
    crate::interp::trace_roots(agent, mark);
    crate::object::weak_ref::trace_roots(agent, mark);

    let heap = &agent.heap;
    let stale = |_: Access| Stale;
    while let Some(item) = mark.pop() {
        if mark.stale {
            return Err(Stale);
        }
        if mark.pended {
            release_pending(heap, mark, item)?;
        }
        match item {
            Item::String(handle) => heap.strings.get(handle).map_err(stale)?.trace(mark),
            Item::Symbol(handle) => heap.symbols.get(handle).map_err(stale)?.trace(mark),
            Item::PrivateName(handle) => {
                heap.private_names.get(handle).map_err(stale)?.trace(mark);
            }
            Item::Object(handle) => {
                let record = heap.objects.get(handle).map_err(stale)?;
                if AfterMark::of(&record.kind).is_some() {
                    mark.tables = true;
                }
                mark.tracing = handle.index.saturating_add(1);
                record.trace(mark);
                mark.tracing = 0;
            }
            Item::Realm(handle) => heap.realms.get(handle).map_err(stale)?.trace(mark),
            Item::Environment(handle) => {
                heap.environments.get(handle).map_err(stale)?.trace(mark);
            }
            Item::Script(handle) => heap.scripts.get(handle).map_err(stale)?.trace(mark),
            Item::BigInt(handle) => heap.bigints.get(handle).map_err(stale)?.trace(mark),
            Item::Module(handle) => heap.modules.get(handle).map_err(stale)?.trace(mark),
        }
    }
    if mark.stale { Err(Stale) } else { Ok(()) }
}

/// The pending list of `item`, a key marked now (`story:weak-map-and-weak-set`): each entry on
/// it, of a weak table traced while the key was not marked, has its value reported, and the
/// list is left empty. Each entry is on at most one list once per collection, so the pass is
/// linear in the entries; a loop, no recursion; allocates nothing. A link to a slot that holds
/// no marked weak table with an entry of the key is a stale handle.
fn release_pending(heap: &Heap, mark: &mut Mark, item: Item) -> Result<(), Stale> {
    let Some(key) = WeakKey::of_item(item) else {
        return Ok(());
    };
    let mut link = mark.take_pending(item);
    while let Some(index) = link.checked_sub(1) {
        let table = mark.marked_object(index).ok_or(Stale)?;
        let record = heap.objects.get(table).map_err(|_| Stale)?;
        let ObjectKind::WeakCollection(table) = &record.kind else {
            return Err(Stale);
        };
        link = table.release(key, mark).ok_or(Stale)?;
    }
    Ok(())
}

/// What the pass after marking does for a marked object, by its kind: the one list of the
/// kinds that pass serves. The mark phase sets [`Mark::tables`] for an object [`AfterMark::of`]
/// names, and the pass reaches an object only through [`AfterMark::of`] and
/// [`AfterMark::release`], so a kind the pass serves always runs it. A kind added to the pass
/// is a variant here, an arm of `of` and an arm of `release`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AfterMark {
    /// `story:map-and-set`: a Map or a Set releases the cursors of iterators that were not
    /// marked; the bytes of a cursor list left empty are credited.
    Cursors,
    /// `story:weak-map-and-weak-set`: a WeakMap or a WeakSet drops its entries whose key is
    /// not marked, an object key read by the pass's test and a Symbol key by the Symbols
    /// arena's.
    WeakEntries,
    /// `story:weak-ref-and-kept-objects`: a WeakRef makes its target empty when the target is
    /// not marked, an object by the pass's test and a Symbol by the Symbols arena's; an
    /// unmarked WeakRef is freed by the sweep with its record.
    WeakRefTarget,
    /// `story:finalization-registry-and-cleanup-jobs`: a FinalizationRegistry empties the
    /// targets and the tokens of its cells that are not marked, an object by the pass's test
    /// and a Symbol by the Symbols arena's; it sets its `emptied` flag, which `collect` counts
    /// to hand cleanup jobs out after the sweep. An unmarked registry is freed by the sweep
    /// with its record.
    RegistryCells,
}

impl AfterMark {
    /// Every variant, for the test that each runs the pass.
    #[cfg(test)]
    const ALL: [AfterMark; 4] = [
        AfterMark::Cursors,
        AfterMark::WeakEntries,
        AfterMark::WeakRefTarget,
        AfterMark::RegistryCells,
    ];

    /// What the pass does for an object of `kind`, if anything.
    #[inline]
    pub(crate) fn of(kind: &ObjectKind) -> Option<AfterMark> {
        match kind {
            ObjectKind::Collection(_) => Some(AfterMark::Cursors),
            ObjectKind::WeakCollection(_) => Some(AfterMark::WeakEntries),
            ObjectKind::WeakRef(_) => Some(AfterMark::WeakRefTarget),
            ObjectKind::FinalizationRegistry(_) => Some(AfterMark::RegistryCells),
            _ => None,
        }
    }

    /// Do it for `kind`, the kind [`AfterMark::of`] answered `self` for; the bytes released.
    fn release(
        self,
        kind: &mut ObjectKind,
        objects: &dyn Fn(Handle) -> bool,
        symbols: &dyn Fn(Handle) -> bool,
    ) -> u64 {
        match self {
            AfterMark::Cursors => {
                let ObjectKind::Collection(collection) = kind else {
                    return 0;
                };
                collection.release_cursors(objects)
            }
            AfterMark::WeakEntries => {
                let ObjectKind::WeakCollection(table) = kind else {
                    return 0;
                };
                table.clear_unmarked(objects, symbols)
            }
            AfterMark::WeakRefTarget => {
                let ObjectKind::WeakRef(data) = kind else {
                    return 0;
                };
                data.clear_unmarked(objects, symbols)
            }
            AfterMark::RegistryCells => {
                let ObjectKind::FinalizationRegistry(registry) = kind else {
                    return 0;
                };
                // No bytes are released: the answer is the registry's `emptied` flag, read by
                // `collect`.
                registry.clear_unmarked(objects, symbols);
                0
            }
        }
    }
}

/// A full collection: release the dropped roots, mark, and sweep every arena and the atom
/// table. On a stale handle nothing is swept and the caller faults the agent. The collection
/// threshold is set by the caller, `Agent::collect_now`, once every credit of the collection
/// is made. The second answer is the number of registries the pass flagged for a cleanup job
/// (`story:finalization-registry-and-cleanup-jobs`): marked, with a cell whose target is empty
/// (emptied now or left by an earlier job) and no job of it held by the host. `collect_now`
/// hands those registries cleanup jobs after the sweep.
pub(crate) fn collect<H: Host>(agent: &mut Agent<H>) -> Result<(CollectReport, usize), Stale> {
    agent.heap.roots.drain();
    let heap_bytes_before = agent.heap.bytes();
    let mut mark = Mark::take(&mut agent.heap);
    #[cfg(test)]
    {
        mark.calls = None;
    }
    let marked = mark_phase(agent, &mut mark);
    let tables = mark.tables;
    #[cfg(test)]
    let (allocations, peak) = (mark.allocations, mark.peak);
    let registries = mark.registries;
    mark.give_back(&mut agent.heap);

    let heap = &mut agent.heap;
    if let Err(stale) = marked {
        heap.clear_marks();
        return Err(stale);
    }
    #[cfg(test)]
    let growths = heap.free_list_growths();
    // The pass after marking ([`AfterMark`]), before the sweep; the bytes it releases are
    // credited with the sweep's. Without a marked object of a kind it serves it has nothing to
    // release and does not run.
    // `story:finalization-registry-and-cleanup-jobs`: first a read-only pass: no cell of a marked
    // registry holds the handle of a record freed before (a stale handle ends the collection
    // before anything is swept); then, in the pass below, every marked registry empties the
    // targets and the tokens of its cells that are not marked and is counted when it emptied a
    // target.
    let symbols = &heap.symbols;
    // The read-only pass runs only when the marking traced a registry: a heap with none walks
    // nothing it did not walk before.
    #[cfg(test)]
    if registries {
        heap.registry_walks += 1;
    }
    let alive = !registries
        || heap
            .objects
            .all_marked_ok(|record, is_alive| match &record.kind {
                crate::object::ObjectKind::FinalizationRegistry(registry) => {
                    registry.handles_alive(is_alive, &|symbol| symbols.get(symbol).is_ok())
                }
                _ => true,
            });
    if !alive {
        heap.clear_marks();
        return Err(Stale);
    }
    #[cfg(test)]
    let mut served: u64 = 0;
    let mut flagged = 0;
    let released = if tables {
        heap.objects.visit_marked_mut(|record, is_marked| {
            let Some(after) = AfterMark::of(&record.kind) else {
                return 0;
            };
            #[cfg(test)]
            {
                served += 1;
            }
            let bytes = after.release(&mut record.kind, is_marked, &|symbol| {
                symbols.is_marked(symbol)
            });
            // A registry that emptied a target (and has no job held by the host) is handed a
            // cleanup job after the sweep: `release` leaves that in its `emptied` flag.
            if after == AfterMark::RegistryCells
                && let crate::object::ObjectKind::FinalizationRegistry(registry) = &record.kind
                && registry.emptied
            {
                flagged += 1;
            }
            bytes
        })
    } else {
        0
    };
    #[cfg(test)]
    {
        heap.after_mark_served = served;
    }
    let mut credited = heap.objects.sweep().saturating_add(released);
    credited = credited.saturating_add(heap.strings.sweep());
    credited = credited.saturating_add(heap.symbols.sweep());
    credited = credited.saturating_add(heap.private_names.sweep());
    credited = credited.saturating_add(heap.realms.sweep());
    credited = credited.saturating_add(heap.environments.sweep());
    credited = credited.saturating_add(heap.scripts.sweep());
    credited = credited.saturating_add(heap.bigints.sweep());
    credited = credited.saturating_add(heap.modules.sweep());
    credited = credited.saturating_add(heap.atoms.sweep(&heap.strings));
    credited = credited.saturating_add(heap.bigint_keys.sweep(&heap.bigints));
    heap.accounting.credit(credited);
    #[cfg(test)]
    {
        heap.collect_allocations = allocations + (heap.free_list_growths() - growths);
        heap.collect_peak_work = peak;
    }
    Ok((
        CollectReport {
            heap_bytes_before,
            heap_bytes_after: heap.bytes(),
        },
        flagged,
    ))
}

#[cfg(test)]
mod tests {
    use super::{AfterMark, Item, Mark, mark_phase};
    use crate::builtins::async_iteration::AsyncFromSyncIterator;
    use crate::env::EnvironmentRecord;
    use crate::heap::bigint::BigIntRecord;
    use crate::heap::string::HeapString;
    use crate::heap::{PrivateNameRecord, SymbolRecord};
    use crate::host::hooks::test_host;
    use crate::host::hooks::test_host::NoHooks;
    use crate::host::host_object::HostObject;
    use crate::module::ModuleRecord;
    use crate::object::arguments::ArgumentsObject;
    use crate::object::array::Array;
    use crate::object::array_buffer::ArrayBuffer;
    use crate::object::async_builtin::AsyncBuiltinActivation;
    use crate::object::async_function::AsyncActivation;
    use crate::object::async_generator::AsyncGenerator;
    use crate::object::bound_function::BoundFunction;
    use crate::object::builtin_function::BuiltinFunction;
    use crate::object::collection::{Collection, CollectionIterator, CollectionKind};
    use crate::object::data_view::DataView;
    use crate::object::ecmascript_function::EcmascriptFunction;
    use crate::object::finalization_registry::FinalizationRegistry;
    use crate::object::generator::Generator;
    use crate::object::module_namespace::ModuleNamespace;
    use crate::object::ordinary::Ordinary;
    use crate::object::promise::{JobCallback, Promise};
    use crate::object::property::{Key, Property};
    use crate::object::proxy::ProxyObject;
    use crate::object::regexp::RegExpObject;
    use crate::object::string::StringObject;
    use crate::object::weak_collection::{WeakCollection, WeakKey, WeakKind};
    use crate::object::weak_ref::WeakRefData;
    use crate::object::{ObjectKind, ObjectRecord};
    use crate::realm::RealmRecord;
    use crate::script::ScriptRecord;
    use crate::value::{ObjectRef, StringRef, SymbolRef, Value};
    use crate::{Agent, AgentState, Limits, Outcome, Parsed, Seeds, Source, Termination};
    use alloc::boxed::Box;
    use alloc::format;
    use alloc::vec;
    use alloc::vec::Vec;

    /// The root sites, in the order the mark phase calls them.
    const ROOT_SITES: [&str; 7] = [
        "heap/roots.rs trace_roots",
        "heap/mod.rs trace_registry",
        "host/agent.rs trace_roots",
        "realm/mod.rs trace_roots",
        "object/builtin_function.rs trace_roots",
        "interp/mod.rs trace_roots",
        "object/weak_ref.rs trace_roots",
    ];

    /// The trace function of each kind of the layout but the common object record, which is
    /// called once per object.
    const KIND_SITES: &[&str] = &[
        "heap/string.rs HeapString::trace",
        "heap/mod.rs SymbolRecord::trace",
        "heap/mod.rs PrivateNameRecord::trace",
        "host/host_object.rs HostObject::trace",
        "object/ordinary.rs Ordinary::trace",
        "object/array.rs Array::trace",
        "object/string.rs StringObject::trace",
        "object/arguments.rs ArgumentsObject::trace",
        "object/builtin_function.rs BuiltinFunction::trace",
        "object/bound_function.rs BoundFunction::trace",
        "object/ecmascript_function.rs EcmascriptFunction::trace",
        "object/regexp.rs RegExpObject::trace",
        "object/generator.rs Generator::trace",
        "object/promise.rs Promise::trace",
        "object/collection.rs Collection::trace",
        "object/collection.rs CollectionIterator::trace",
        "object/async_function.rs AsyncActivation::trace",
        "builtins/async_iteration.rs AsyncFromSyncIterator::trace",
        "object/async_generator.rs AsyncGenerator::trace",
        "object/async_builtin.rs AsyncBuiltinActivation::trace",
        "object/proxy.rs ProxyObject::trace",
        "object/weak_collection.rs WeakCollection::trace",
        "object/weak_ref.rs WeakRef::trace",
        "object/finalization_registry.rs FinalizationRegistry::trace",
        "object/module_namespace.rs ModuleNamespace::trace",
        "object/data_view.rs DataView::trace",
        "object/array_buffer.rs ArrayBuffer::trace",
        "realm/mod.rs RealmRecord::trace",
        "env/global.rs RealmGlobalEnv::trace",
        "env/mod.rs EnvironmentRecord::trace",
        "script.rs ScriptRecord::trace",
        "module/mod.rs ModuleRecord::trace",
        "heap/bigint.rs BigIntRecord::trace",
    ];

    const OBJECT_SITE: &str = "object/mod.rs ObjectRecord::trace";

    /// A counting build of the mark phase over a heap that holds one record of every kind
    /// calls each root site once, in order, each kind trace function once, and the common
    /// object record once per object. Its Array holds a dense element and a sparse one, each the
    /// only path to a String, so both storages are traced (the String site runs three times).
    #[test]
    fn mark_phase_calls_every_site_of_the_layout() {
        let limits = Limits {
            steps_per_entry: 1_000,
            memory_bytes: 1 << 20,
            frame_depth: 100,
            reentry_depth: 10,
            parser_nesting: 100,
            string_length: 1 << 20,
            bigint_bits: 1 << 10,
        };
        let seeds = Seeds {
            hash_key: [1; 16],
            random_seed: [2; 32],
        };
        let mut agent = Agent::new(NoHooks, limits, seeds).unwrap();

        let heap = &mut agent.heap;
        let string = heap.strings.allocate(HeapString::for_test(), 0).unwrap();
        // Reached only through the dense and the sparse element of the Array.
        let dense = heap.strings.allocate(HeapString::for_test(), 0).unwrap();
        let sparse = heap.strings.allocate(HeapString::for_test(), 0).unwrap();
        let symbol = heap.symbols.allocate(SymbolRecord::for_test(), 0).unwrap();
        // A Private Name, whose description is the String of the String object below.
        let private_name = heap
            .private_names
            .allocate(
                PrivateNameRecord {
                    description: StringRef { handle: string },
                },
                0,
            )
            .unwrap();
        // The module record, which the namespace below names as its [[Module]].
        let module = heap.modules.allocate(ModuleRecord::for_test(), 0).unwrap();
        // The realm, which the registry below names as its [[Realm]].
        let realm = heap.realms.allocate(RealmRecord::for_test(), 0).unwrap();
        let kinds = [
            ObjectKind::Ordinary(Ordinary::for_test()),
            ObjectKind::Array(Array::for_test_with(vec![
                None,
                Some(Value::String(StringRef { handle: dense })),
            ])),
            ObjectKind::String(StringObject::for_test(StringRef { handle: string })),
            ObjectKind::Arguments(ArgumentsObject::for_test()),
            ObjectKind::BuiltinFunction(BuiltinFunction::for_test()),
            ObjectKind::BoundFunction(BoundFunction::for_test()),
            ObjectKind::EcmascriptFunction(EcmascriptFunction::for_test()),
            ObjectKind::Host(HostObject::for_test()),
            ObjectKind::RegExp(RegExpObject::for_test(StringRef { handle: string })),
            ObjectKind::Generator(Generator::for_test()),
            ObjectKind::Promise(Promise::for_test()),
            ObjectKind::Collection(Box::new(Collection::for_test())),
            ObjectKind::ModuleNamespace(ModuleNamespace::for_test(module)),
        ];
        let mut objects: Vec<_> = kinds
            .into_iter()
            .map(|kind| {
                heap.objects
                    .allocate(ObjectRecord::new(None, kind), 0)
                    .unwrap()
            })
            .collect();
        // An activation names a promise and its two functions: the ordinary object stands for
        // all three.
        let named = ObjectRef { handle: objects[0] };
        let activation = ObjectKind::AsyncActivation(AsyncActivation::for_test(named));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, activation), 0)
                .unwrap(),
        );
        // An Async-from-Sync Iterator names its sync iterator: the ordinary object stands for it.
        let from_sync = ObjectKind::AsyncFromSyncIterator(AsyncFromSyncIterator::for_test(named));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, from_sync), 0)
                .unwrap(),
        );
        // An async generator names the value and the capability of its one request: the
        // ordinary object stands for them.
        // A Map Iterator names the Map it iterates: the ordinary object stands for it.
        let collection_iterator =
            ObjectKind::CollectionIterator(CollectionIterator::for_test(named));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, collection_iterator), 0)
                .unwrap(),
        );
        let async_generator = ObjectKind::AsyncGenerator(AsyncGenerator::for_test(named));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, async_generator), 0)
                .unwrap(),
        );
        // An activation of a built-in async function names its capability and the values of
        // its state: the ordinary object stands for them.
        let builtin = ObjectKind::AsyncBuiltinActivation(AsyncBuiltinActivation::for_test(named));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, builtin), 0)
                .unwrap(),
        );
        // A Proxy names its target and its handler: the ordinary object stands for both.
        let proxy = ObjectKind::Proxy(ProxyObject::for_test(named));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, proxy), 0)
                .unwrap(),
        );
        // A WeakMap with one entry: the ordinary object stands for its key and its value.
        let weak = ObjectKind::WeakCollection(Box::new(WeakCollection::for_test(named)));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, weak), 0)
                .unwrap(),
        );
        // A WeakRef whose target is the ordinary object, which the agent's kept list holds
        // below.
        let weak_ref =
            ObjectKind::WeakRef(Box::new(WeakRefData::new(WeakKey::Object(named.handle))));
        let weak_ref = heap
            .objects
            .allocate(ObjectRecord::new(None, weak_ref), 0)
            .unwrap();
        objects.push(weak_ref);
        // A DataView names its buffer: the ordinary object stands for it.
        let data_view = ObjectKind::DataView(Box::new(DataView {
            buffer: named,
            byte_offset: 0,
            byte_length: None,
        }));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, data_view), 0)
                .unwrap(),
        );
        // An ArrayBuffer holds its detach key: undefined here.
        let array_buffer = ObjectKind::ArrayBuffer(Box::new(ArrayBuffer {
            data: None,
            max_byte_length: None,
            detach_key: Value::Undefined,
        }));
        objects.push(
            heap.objects
                .allocate(ObjectRecord::new(None, array_buffer), 0)
                .unwrap(),
        );
        // A FinalizationRegistry names its realm and its callback: the ordinary object stands
        // for the callback and for the target and the held value of its one cell.
        let registry = FinalizationRegistry::new(realm, JobCallback::new(named, None));
        objects.push(
            heap.objects
                .allocate(
                    ObjectRecord::new(None, ObjectKind::FinalizationRegistry(Box::new(registry))),
                    0,
                )
                .unwrap(),
        );
        let array = heap.objects.get_mut(objects[1]).unwrap();
        let element = Property::data(
            Value::String(StringRef { handle: sparse }),
            false,
            true,
            true,
        );
        array.properties.push(Key::Index(5_000), element).unwrap();
        let environment = heap
            .environments
            .allocate(EnvironmentRecord::for_test(), 0)
            .unwrap();
        let script = heap.scripts.allocate(ScriptRecord::for_test(), 0).unwrap();
        let bigint = heap.bigints.allocate(BigIntRecord::for_test(), 0).unwrap();
        // The kept list holds the WeakRef: the root site of the list is called once.
        agent.kept_alive.insert_for_test(WeakKey::Object(weak_ref));

        let mut mark = Mark::take(&mut agent.heap);
        mark.push(Item::String(string));
        mark.push(Item::Symbol(symbol));
        mark.push(Item::PrivateName(private_name));
        for &object in &objects {
            mark.push(Item::Object(object));
        }
        mark.push(Item::Realm(realm));
        mark.push(Item::Environment(environment));
        mark.push(Item::Script(script));
        mark.push(Item::Module(module));
        mark.push(Item::BigInt(bigint));
        // Reported twice, traced once.
        mark.push(Item::String(string));

        mark_phase(&agent, &mut mark).unwrap();
        let calls = mark.calls().to_vec();

        assert_eq!(
            &calls[..ROOT_SITES.len()],
            &ROOT_SITES[..],
            "the root sites, in order"
        );
        let count = |site: &str| calls.iter().filter(|call| **call == site).count();
        let strings = "heap/string.rs HeapString::trace";
        for site in ROOT_SITES.iter().chain(KIND_SITES) {
            let once = if *site == strings { 3 } else { 1 };
            assert_eq!(count(site), once, "{site}: {calls:#?}");
        }
        assert_eq!(count(OBJECT_SITE), objects.len());
        assert_eq!(
            calls.len(),
            ROOT_SITES.len() + KIND_SITES.len() + 2 + objects.len(),
            "{calls:#?}"
        );

        assert!(mark.is_marked(Item::String(string)));
        assert!(mark.is_marked(Item::String(dense)), "the dense element");
        assert!(mark.is_marked(Item::String(sparse)), "the sparse element");
        assert!(mark.is_marked(Item::Symbol(symbol)));
        assert!(mark.is_marked(Item::PrivateName(private_name)));
        for &object in &objects {
            assert!(mark.is_marked(Item::Object(object)));
        }
        assert!(mark.is_marked(Item::Realm(realm)));
        assert!(mark.is_marked(Item::Environment(environment)));
        assert!(mark.is_marked(Item::Script(script)));
        assert!(mark.is_marked(Item::Module(module)));
        assert!(mark.is_marked(Item::BigInt(bigint)));
    }

    /// An ordinary object record with no prototype.
    fn ordinary() -> ObjectRecord {
        ObjectRecord::new(None, ObjectKind::Ordinary(Ordinary::for_test()))
    }

    /// Evaluate `source` in `realm`; it must complete normally.
    fn evaluate(agent: &mut Agent<NoHooks>, realm: &crate::Realm, source: &str) {
        let Ok(Parsed::Parsed(script)) = agent.parse_script(realm, Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        assert!(
            matches!(agent.evaluate_script(&script), Ok(Outcome::Normal(_))),
            "{source}"
        );
    }

    /// The counting build counts, during a collection, every vector the collector makes and
    /// every push past capacity onto the mark words, the worklists and the free lists of the
    /// sweep (the atom table's sweep pushes nothing): 0, for two collections of a heap whose
    /// scripts left garbage of objects, Strings, environments and atoms.
    #[test]
    fn a_collection_allocates_nothing() {
        let (mut agent, realm) = test_host::agent_with_realm();
        evaluate(
            &mut agent,
            &realm,
            "var kept = { s: 'a' + 1, a: [1, 2, 3] }; \
             for (var i = 0; i < 20; i++) { \
               var o = (function (n) { var p = { s: 'x' + n }; p['k' + n] = [n]; return p; })(i); \
             } 1",
        );
        for round in 0..2 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            assert_eq!(
                agent.heap.collect_allocations, 0,
                "collection {round}: vectors made or grown"
            );
        }
    }

    /// As [`a_collection_allocates_nothing`], with registries (`story:finalization-registry-and-cleanup-jobs`):
    /// two registries, one whose cells have a held value and the other an unregister token, half
    /// of their targets garbage, so each collection of the rounds empties cells and flags both.
    /// The counting build reads the pass only: the roots of the jobs the hook is then handed are
    /// made after the collection (`Agent::enqueue_cleanup_jobs`), outside it, and their bytes
    /// were charged by `register`
    /// (`cells_and_jobs_are_charged_before_they_are_made_and_credited_when_freed`).
    #[test]
    fn a_collection_allocates_nothing_with_registries() {
        let (mut agent, realm) = test_host::agent_with_realm();
        evaluate(
            &mut agent,
            &realm,
            "var kept = [], tok = {}, \
             fr1 = new FinalizationRegistry(function () {}), \
             fr2 = new FinalizationRegistry(function () {}); \
             function fill(n) { \
               for (var i = 0; i < n; i++) { \
                 var o = { n: i }; fr1.register(o, { held: i }); fr2.register(o, i, tok); \
                 if (i % 2) kept.push(o); \
               } \
             } \
             fill(20); 1",
        );
        for round in 0..3 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            assert_eq!(
                agent.heap.collect_allocations, 0,
                "collection {round}: vectors made or grown"
            );
            evaluate(&mut agent, &realm, "fill(10); 1");
        }
    }

    /// The collector's walk over the records for registries (`Arena::all_marked_ok` and the pass
    /// that clears cells) runs only when the mark phase traced a registry, read as a count
    /// (`Heap::registry_walks`), not a time: a heap with no registry collects with no walk, a
    /// heap that holds one walks once for each collection that marked it, and a collection that
    /// frees the registry walks no more.
    #[test]
    fn the_registry_walk_runs_only_when_a_registry_was_marked() {
        let (mut agent, realm) = test_host::agent_with_realm();
        evaluate(
            &mut agent,
            &realm,
            "var kept = { s: 'a' + 1, a: [1, 2, 3] }; \
             for (var i = 0; i < 20; i++) { var o = { n: i }; } 1",
        );
        let none = agent.heap.registry_walks;
        for _ in 0..3 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        }
        assert_eq!(
            agent.heap.registry_walks, none,
            "no registry: no walk in three collections"
        );
        evaluate(
            &mut agent,
            &realm,
            "var fr = new FinalizationRegistry(function () {}); fr.register({}, 1); 1",
        );
        let before = agent.heap.registry_walks;
        for round in 1..=3 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            assert!(
                agent.heap.registry_walks >= before + round,
                "a registry was marked in collection {round}: {} walks after {before}",
                agent.heap.registry_walks
            );
        }
        evaluate(&mut agent, &realm, "fr = null; 1");
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        let freed = agent.heap.registry_walks;
        for _ in 0..3 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        }
        assert_eq!(
            agent.heap.registry_walks, freed,
            "the registry is freed: no walk"
        );
    }

    /// An Array of 100,000 elements that all name one object: the worklists hold at most one
    /// entry per slot at any time, so their peak is at most the number of slots.
    #[test]
    fn the_worklist_holds_at_most_one_entry_per_slot() {
        let mut limits = test_host::limits();
        limits.memory_bytes = 1 << 26;
        let mut agent = test_host::agent_with(limits);
        let target = agent.heap.new_object(ordinary(), 0).unwrap();
        let elements = vec![Some(Value::Object(target)); 100_000];
        let array = ObjectRecord::new(None, ObjectKind::Array(Array::for_test_with(elements)));
        let array = agent.heap.new_object(array, 0).unwrap();
        let _root = agent.heap.roots.add(Value::Object(array));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        let slots = agent.heap.slot_total();
        let peak = agent.heap.collect_peak_work;
        assert!(
            peak <= slots,
            "the worklists held {peak} entries, {slots} slots"
        );
        assert!(agent.heap.objects.get(target.handle).is_ok());
    }

    /// A guard of the marking: a handle of a freed record whose slot holds a newer record that
    /// is already marked ends the collection in `Terminated(EngineFault)`, and nothing is swept.
    #[test]
    fn a_stale_handle_reported_for_a_marked_slot_ends_the_collection() {
        let mut agent = test_host::agent_with(test_host::limits());
        let old = agent.heap.new_object(ordinary(), 0).unwrap();
        assert!(agent.heap.objects.free(old.handle).is_some());
        let new = agent.heap.new_object(ordinary(), 0).unwrap();
        assert_eq!(new.handle.index, old.handle.index);
        let garbage = agent.heap.new_object(ordinary(), 0).unwrap();
        // The root table is traced first and marks the new record; the scope then reports
        // the old handle of the same slot.
        let _root = agent.heap.roots.add(Value::Object(new));
        agent.hand_out(Value::Object(old));
        assert!(matches!(
            agent.collect(),
            Ok(Outcome::Terminated(Termination::EngineFault))
        ));
        assert_eq!(agent.state(), AgentState::Faulted);
        assert!(agent.heap.objects.get(new.handle).is_ok());
        assert!(
            agent.heap.objects.get(garbage.handle).is_ok(),
            "nothing was swept"
        );
    }

    /// A guard of the workspace: with `memory_bytes` 1 MiB, objects are made until the heap
    /// refuses one (`OverBudget`, which every caller of the engine ends as
    /// `Terminated(MemoryBudget)`), every other one kept by a root; `collect()` then answers
    /// `Normal` and `heap_bytes()` reads at most 1 MiB.
    #[test]
    fn a_collection_at_the_memory_limit_finishes() {
        let mut limits = test_host::limits();
        limits.memory_bytes = 1 << 20;
        let mut agent = test_host::agent_with(limits);
        let mut roots = Vec::new();
        let mut made = 0usize;
        while let Ok(object) = agent.heap.new_object(ordinary(), 0) {
            if made.is_multiple_of(2) {
                roots.push(agent.heap.roots.add(Value::Object(object)));
            }
            made += 1;
        }
        assert!(made > 0);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        let bytes = agent.heap_bytes().unwrap();
        assert!(bytes <= 1 << 20, "{bytes} after the collection");
        assert_eq!(roots.len(), made.div_ceil(2));
    }

    /// A WeakMap record (`story:weak-map-and-weak-set`) with `entries`, stored in the heap
    /// with no prototype.
    fn weak_table(
        agent: &mut Agent<NoHooks>,
        kind: WeakKind,
        entries: &[(WeakKey, Value)],
    ) -> ObjectRef {
        let mut table = WeakCollection::new(kind, agent.heap.hasher);
        for &(key, value) in entries {
            table.insert_for_test(key, value);
        }
        let record = ObjectRecord::new(None, ObjectKind::WeakCollection(Box::new(table)));
        agent.heap.new_object(record, 0).unwrap()
    }

    /// The entries of the weak table `table`.
    fn entries_of(agent: &Agent<NoHooks>, table: ObjectRef) -> usize {
        match &agent.heap.objects.get(table.handle).unwrap().kind {
            ObjectKind::WeakCollection(table) => table.len(),
            _ => panic!("{table:?} is no weak table"),
        }
    }

    /// Whether the record of `object` lives.
    fn lives(agent: &Agent<NoHooks>, object: ObjectRef) -> bool {
        agent.heap.objects.get(object.handle).is_ok()
    }

    /// The key of `object` in a weak table.
    fn key_of(object: ObjectRef) -> WeakKey {
        WeakKey::Object(object.handle)
    }

    /// A new ordinary object whose one property holds `value`.
    fn holding(agent: &mut Agent<NoHooks>, value: Value) -> ObjectRef {
        let object = agent.heap.new_object(ordinary(), 0).unwrap();
        let record = agent.heap.objects.get_mut(object.handle).unwrap();
        record
            .properties
            .push(Key::Index(0), Property::data(value, true, true, true))
            .unwrap();
        object
    }

    /// A new Symbol, not registered.
    fn new_symbol(agent: &mut Agent<NoHooks>) -> SymbolRef {
        let handle = agent
            .heap
            .symbols
            .allocate(SymbolRecord::for_test(), 0)
            .unwrap();
        SymbolRef { handle }
    }

    /// The weak entry (`#sec-weakmap-objects`): a collection drops every entry of a WeakMap
    /// and a WeakSet whose key nothing else reaches, an object key or a Symbol key, and frees
    /// the key and the value that only the entry held; an entry whose key is reachable stays
    /// and keeps its value.
    #[test]
    fn an_entry_whose_key_is_unreachable_is_cleared() {
        let mut agent = test_host::agent_with(test_host::limits());
        let kept_key = agent.heap.new_object(ordinary(), 0).unwrap();
        let lost_key = agent.heap.new_object(ordinary(), 0).unwrap();
        let kept_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let lost_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let kept_symbol = new_symbol(&mut agent);
        let lost_symbol = new_symbol(&mut agent);
        let symbol_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let lost_symbol_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let map = weak_table(
            &mut agent,
            WeakKind::Map,
            &[
                (key_of(kept_key), Value::Object(kept_value)),
                (key_of(lost_key), Value::Object(lost_value)),
                (
                    WeakKey::Symbol(kept_symbol.handle),
                    Value::Object(symbol_value),
                ),
                (
                    WeakKey::Symbol(lost_symbol.handle),
                    Value::Object(lost_symbol_value),
                ),
            ],
        );
        let set = weak_table(
            &mut agent,
            WeakKind::Set,
            &[
                (key_of(kept_key), Value::Undefined),
                (key_of(lost_key), Value::Undefined),
                (WeakKey::Symbol(lost_symbol.handle), Value::Undefined),
            ],
        );
        let _roots = [
            agent.heap.roots.add(Value::Object(map)),
            agent.heap.roots.add(Value::Object(set)),
            agent.heap.roots.add(Value::Object(kept_key)),
            agent.heap.roots.add(Value::Symbol(kept_symbol)),
        ];
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(entries_of(&agent, map), 2, "the two reachable keys");
        assert_eq!(entries_of(&agent, set), 1, "the reachable object");
        for (object, live) in [
            (kept_key, true),
            (kept_value, true),
            (symbol_value, true),
            (lost_key, false),
            (lost_value, false),
            (lost_symbol_value, false),
        ] {
            assert_eq!(lives(&agent, object), live, "{object:?}");
        }
        assert!(agent.heap.symbols.get(kept_symbol.handle).is_ok());
        assert!(agent.heap.symbols.get(lost_symbol.handle).is_err());
    }

    /// An ephemeron whose value reaches its own key, through a property of the value or as the
    /// key itself, keeps neither: nothing else reaches the key, so the entry is dropped and
    /// both are freed in one collection.
    #[test]
    fn an_entry_whose_value_reaches_its_own_key_is_cleared() {
        let mut agent = test_host::agent_with(test_host::limits());
        let key = agent.heap.new_object(ordinary(), 0).unwrap();
        let value = holding(&mut agent, Value::Object(key));
        let itself = agent.heap.new_object(ordinary(), 0).unwrap();
        let map = weak_table(
            &mut agent,
            WeakKind::Map,
            &[
                (key_of(key), Value::Object(value)),
                (key_of(itself), Value::Object(itself)),
            ],
        );
        let _root = agent.heap.roots.add(Value::Object(map));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(entries_of(&agent, map), 0);
        for object in [key, value, itself] {
            assert!(!lives(&agent, object), "{object:?}");
        }
    }

    /// Makes, in the agent it is given, the kind of a record the pass after marking serves.
    type ServedKind = fn(&mut Agent<NoHooks>) -> ObjectKind;

    /// The kinds of object the pass after marking serves for `after`, one maker each.
    fn served_kinds(after: AfterMark) -> Vec<ServedKind> {
        match after {
            AfterMark::Cursors => vec![
                |_| ObjectKind::Collection(Box::new(Collection::new(CollectionKind::Map))),
                |_| ObjectKind::Collection(Box::new(Collection::new(CollectionKind::Set))),
            ],
            AfterMark::WeakEntries => vec![
                |agent| {
                    ObjectKind::WeakCollection(Box::new(WeakCollection::new(
                        WeakKind::Map,
                        agent.heap.hasher,
                    )))
                },
                |agent| {
                    ObjectKind::WeakCollection(Box::new(WeakCollection::new(
                        WeakKind::Set,
                        agent.heap.hasher,
                    )))
                },
            ],
            AfterMark::WeakRefTarget => vec![|agent| {
                let target = agent.heap.new_object(ordinary(), 0).unwrap();
                ObjectKind::WeakRef(Box::new(WeakRefData::new(WeakKey::Object(target.handle))))
            }],
            AfterMark::RegistryCells => vec![|agent| {
                let realm = agent
                    .heap
                    .realms
                    .allocate(RealmRecord::for_test(), 0)
                    .unwrap();
                let callback = agent.heap.new_object(ordinary(), 0).unwrap();
                ObjectKind::FinalizationRegistry(Box::new(FinalizationRegistry::new(
                    realm,
                    JobCallback::new(callback, None),
                )))
            }],
        }
    }

    /// The pass after marking runs for every kind it serves: in a heap whose only object of
    /// such a kind is one Map, Set, WeakMap, WeakSet, WeakRef or FinalizationRegistry in turn,
    /// the mark phase sets its flag and the pass serves that one record. A kind the pass serves
    /// that the flag missed would be skipped in every heap without another (`AfterMark` is the
    /// one list both read). In a heap with none, the pass does not run.
    #[test]
    fn the_pass_after_marking_runs_for_each_kind_it_serves() {
        let mut agent = test_host::agent_with(test_host::limits());
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(
            agent.heap.after_mark_served, 0,
            "a heap with no such object"
        );
        for after in AfterMark::ALL {
            let kinds = served_kinds(after);
            assert!(!kinds.is_empty(), "{after:?} names no kind");
            for make in kinds {
                let mut agent = test_host::agent_with(test_host::limits());
                let kind = make(&mut agent);
                assert_eq!(AfterMark::of(&kind), Some(after));
                let object = agent
                    .heap
                    .new_object(ObjectRecord::new(None, kind), 0)
                    .unwrap();
                let _root = agent.heap.roots.add(Value::Object(object));
                assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
                assert_eq!(agent.heap.after_mark_served, 1, "{after:?}");
                assert!(lives(&agent, object));
            }
        }
    }

    /// The tables of the chain test and the test of allocations.
    const CHAIN: usize = 1_000;

    /// What [`chain`] makes: the maps with their roots, the objects, and the root of the first.
    struct Chain {
        maps: Vec<ObjectRef>,
        _map_roots: Vec<crate::Root>,
        keys: Vec<ObjectRef>,
        first: crate::Root,
    }

    /// `CHAIN` WeakMaps, each rooted in order, the entry of map i keyed by object i with object
    /// i + 1 as its value, and the root of object 0.
    fn chain(agent: &mut Agent<NoHooks>) -> Chain {
        let keys: Vec<ObjectRef> = (0..=CHAIN)
            .map(|_| agent.heap.new_object(ordinary(), 0).unwrap())
            .collect();
        let maps: Vec<ObjectRef> = keys
            .windows(2)
            .map(|pair| {
                weak_table(
                    agent,
                    WeakKind::Map,
                    &[(key_of(pair[0]), Value::Object(pair[1]))],
                )
            })
            .collect();
        let map_roots = maps
            .iter()
            .map(|&map| agent.heap.roots.add(Value::Object(map)))
            .collect();
        let first = agent.heap.roots.add(Value::Object(keys[0]));
        Chain {
            maps,
            _map_roots: map_roots,
            keys,
            first,
        }
    }

    /// Linear ephemeron marking (decision D2 of the slice's decomposition, default A): 1,000
    /// WeakMaps whose entries chain, each value the key of the next map's entry, with the maps
    /// rooted in order and so traced last first. With the first key rooted, one collection keeps
    /// every entry and every object of the chain, though each key but the first is marked only
    /// after its map was traced (the pending list of its slot); once that root is dropped, one
    /// collection drops every entry and frees every object of the chain.
    #[test]
    fn a_chain_of_ephemerons_is_kept_exactly_as_far_as_its_first_key_is_reachable() {
        let mut limits = test_host::limits();
        limits.memory_bytes = 1 << 26;
        let mut agent = test_host::agent_with(limits);
        let Chain {
            maps,
            _map_roots,
            keys,
            first,
        } = chain(&mut agent);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert!(maps.iter().all(|&map| entries_of(&agent, map) == 1));
        assert!(keys.iter().all(|&key| lives(&agent, key)));
        drop(first);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert!(maps.iter().all(|&map| entries_of(&agent, map) == 0));
        assert!(keys.iter().all(|&key| !lives(&agent, key)));
    }

    /// As [`a_collection_allocates_nothing`], with weak tables: the counting build's
    /// `collect_allocations` is 0 in two collections of a heap whose script left WeakMaps and
    /// WeakSets with entries kept and dropped, and in the two collections of the chain of
    /// [`chain`], one with its first key rooted and one without. It counts two things and no
    /// more: pushes a worklist had no room for, and pushes past capacity onto the free lists of
    /// the sweep. A vector made in the ephemeron pass is not counted, so this test cannot see
    /// one. What holds the rest is the code: the pass makes no vector, because a pending list
    /// is linked through the head words of the arenas' workspace (one per slot, charged with
    /// the arena's capacity) and the `next` link of each entry of a weak table
    /// (`WeakCollection::release`), and `release_pending` walks it in a loop over those links.
    #[test]
    fn the_ephemeron_pass_allocates_nothing() {
        let (mut agent, realm) = test_host::agent_with_realm();
        evaluate(
            &mut agent,
            &realm,
            "var wm = new WeakMap(), ws = new WeakSet(), kept = []; \
             for (var i = 0; i < 20; i++) { \
               var k = { n: i }; wm.set(k, { v: [i] }); ws.add(k); \
               if (i % 2) kept.push(k); \
             } \
             var c = {}; wm.set(c, c); 1",
        );
        for round in 0..2 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            assert_eq!(
                agent.heap.collect_allocations, 0,
                "collection {round}: vectors made or grown"
            );
        }
        let chain = chain(&mut agent);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(agent.heap.collect_allocations, 0, "the chain kept");
        drop(chain.first);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(agent.heap.collect_allocations, 0, "the chain dropped");
    }

    /// As [`a_collection_allocates_nothing`], with WeakRefs (`story:weak-ref-and-kept-objects`):
    /// the counting build's `collect_allocations` is 0 in the collections of a heap whose script
    /// made WeakRefs with targets kept by a variable, by the kept list and by nothing (cleared by
    /// the collection after the checkpoint), and a Symbol target. It counts what
    /// [`the_ephemeron_pass_allocates_nothing`] counts; the pass of the WeakRefs makes no vector,
    /// it reads one slot of each marked WeakRef.
    #[test]
    fn a_collection_allocates_nothing_with_weak_refs() {
        let (mut agent, realm) = test_host::agent_with_realm();
        evaluate(
            &mut agent,
            &realm,
            "var kept = [], refs = []; \
             for (var i = 0; i < 20; i++) { \
               var o = { n: i }; refs.push(new WeakRef(o)); \
               if (i % 2) kept.push(o); \
             } \
             refs.push(new WeakRef(Symbol('s'))); refs[3].deref(); 1",
        );
        for round in 0..2 {
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            assert_eq!(
                agent.heap.collect_allocations, 0,
                "collection {round}, targets kept: vectors made or grown"
            );
        }
        assert!(matches!(
            agent.perform_microtask_checkpoint(),
            Ok(Outcome::Normal(_))
        ));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(
            agent.heap.collect_allocations, 0,
            "the collection that cleared the targets"
        );
        evaluate(
            &mut agent,
            &realm,
            "if (refs[0].deref() !== undefined || refs[1].deref() !== kept[0] \
                 || refs[20].deref() !== undefined) throw new Error('not cleared as expected'); 1",
        );
    }

    /// A WeakMap nothing reaches holds nothing: its record is freed, and so are the values of
    /// its entries and the keys nothing else reaches; a key reachable otherwise lives on.
    #[test]
    fn a_weak_map_unreachable_itself_keeps_neither_keys_nor_values() {
        let mut agent = test_host::agent_with(test_host::limits());
        let reached_key = agent.heap.new_object(ordinary(), 0).unwrap();
        let key = agent.heap.new_object(ordinary(), 0).unwrap();
        let value = agent.heap.new_object(ordinary(), 0).unwrap();
        let other_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let map = weak_table(
            &mut agent,
            WeakKind::Map,
            &[
                (key_of(key), Value::Object(value)),
                (key_of(reached_key), Value::Object(other_value)),
            ],
        );
        let _root = agent.heap.roots.add(Value::Object(reached_key));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert!(!lives(&agent, map), "the map");
        for object in [key, value, other_value] {
            assert!(!lives(&agent, object), "{object:?}");
        }
        assert!(lives(&agent, reached_key));
    }

    /// A Symbol key that only an object reaches, rooted before the WeakMap so
    /// the map is traced first and its entry waits on the pending list of the Symbol's slot,
    /// keeps its entry and its value; the other root order reaches the same state.
    #[test]
    fn a_symbol_key_marked_after_its_map_was_traced_keeps_its_value() {
        for holder_first in [true, false] {
            let mut agent = test_host::agent_with(test_host::limits());
            let symbol = new_symbol(&mut agent);
            let value = agent.heap.new_object(ordinary(), 0).unwrap();
            let map = weak_table(
                &mut agent,
                WeakKind::Map,
                &[(WeakKey::Symbol(symbol.handle), Value::Object(value))],
            );
            let holder = holding(&mut agent, Value::Symbol(symbol));
            let roots = if holder_first {
                [
                    agent.heap.roots.add(Value::Object(holder)),
                    agent.heap.roots.add(Value::Object(map)),
                ]
            } else {
                [
                    agent.heap.roots.add(Value::Object(map)),
                    agent.heap.roots.add(Value::Object(holder)),
                ]
            };
            assert!(
                matches!(agent.collect(), Ok(Outcome::Normal(_))),
                "holder first {holder_first}"
            );
            assert_eq!(entries_of(&agent, map), 1, "holder first {holder_first}");
            assert!(
                lives(&agent, value),
                "holder first {holder_first}: the value of a live Symbol key was freed"
            );
            assert!(agent.heap.symbols.get(symbol.handle).is_ok());
            drop(roots);
        }
    }

    /// One object key in 2 and in 1,000 WeakMaps, each map traced before the
    /// key is marked, so the key's pending list runs through every table; once an object traced
    /// after the maps reaches the key, every table keeps its entry and every value lives; with
    /// nothing reaching the key, every entry is dropped and every value freed.
    #[test]
    fn one_key_pending_in_many_tables_releases_every_table() {
        for tables in [2usize, CHAIN] {
            for reached in [true, false] {
                let mut limits = test_host::limits();
                limits.memory_bytes = 1 << 26;
                let mut agent = test_host::agent_with(limits);
                let key = agent.heap.new_object(ordinary(), 0).unwrap();
                let values: Vec<ObjectRef> = (0..tables)
                    .map(|_| agent.heap.new_object(ordinary(), 0).unwrap())
                    .collect();
                let maps: Vec<ObjectRef> = values
                    .iter()
                    .map(|&value| {
                        weak_table(
                            &mut agent,
                            WeakKind::Map,
                            &[(key_of(key), Value::Object(value))],
                        )
                    })
                    .collect();
                let holder = holding(&mut agent, Value::Object(key));
                let mut roots = Vec::new();
                if reached {
                    roots.push(agent.heap.roots.add(Value::Object(holder)));
                }
                for &map in &maps {
                    roots.push(agent.heap.roots.add(Value::Object(map)));
                }
                assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
                let expected = if reached { tables } else { 0 };
                let kept = maps
                    .iter()
                    .filter(|&&map| entries_of(&agent, map) == 1)
                    .count();
                let living = values.iter().filter(|&&value| lives(&agent, value)).count();
                assert_eq!(
                    kept, expected,
                    "{tables} tables, reached {reached}: entries"
                );
                assert_eq!(
                    living, expected,
                    "{tables} tables, reached {reached}: values"
                );
                assert_eq!(lives(&agent, key), reached);
                drop(roots);
            }
        }
    }

    /// A cycle of ephemerons across three tables, `a` → `b` in one map, `b` →
    /// `inner` in a second, and `inner`, a WeakMap reachable only as that value, with `a` as
    /// the value of a key that is rooted. Nothing else reaching `a` or `b`, both entries are
    /// dropped and `a`, `b` and `inner` freed; with `a` reached by an object traced after the
    /// maps, every entry is kept.
    #[test]
    fn a_cycle_of_ephemerons_across_tables_is_kept_or_cleared_whole() {
        for reached in [false, true] {
            let mut agent = test_host::agent_with(test_host::limits());
            let a = agent.heap.new_object(ordinary(), 0).unwrap();
            let b = agent.heap.new_object(ordinary(), 0).unwrap();
            let inner_key = agent.heap.new_object(ordinary(), 0).unwrap();
            let inner = weak_table(
                &mut agent,
                WeakKind::Map,
                &[(key_of(inner_key), Value::Object(a))],
            );
            let first = weak_table(&mut agent, WeakKind::Map, &[(key_of(a), Value::Object(b))]);
            let second = weak_table(
                &mut agent,
                WeakKind::Map,
                &[(key_of(b), Value::Object(inner))],
            );
            let holder = holding(&mut agent, Value::Object(a));
            let mut roots = Vec::new();
            if reached {
                roots.push(agent.heap.roots.add(Value::Object(holder)));
            }
            roots.push(agent.heap.roots.add(Value::Object(inner_key)));
            roots.push(agent.heap.roots.add(Value::Object(first)));
            roots.push(agent.heap.roots.add(Value::Object(second)));
            assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
            let expected = usize::from(reached);
            assert_eq!(entries_of(&agent, first), expected, "reached {reached}");
            assert_eq!(entries_of(&agent, second), expected, "reached {reached}");
            for object in [a, b, inner] {
                assert_eq!(
                    lives(&agent, object),
                    reached,
                    "reached {reached}: {object:?}"
                );
            }
            if reached {
                assert_eq!(entries_of(&agent, inner), 1);
            }
            drop(roots);
        }
    }

    /// One WeakMap of `entries` entries, key i to key i + 1, traced before its first key is
    /// marked (the object that reaches it is rooted first): one collection keeps every entry
    /// and key; once that root is dropped, one collection drops every entry and frees every key.
    fn one_table_chain(entries: usize) {
        let mut limits = test_host::limits();
        limits.memory_bytes = 1 << 28;
        let mut agent = test_host::agent_with(limits);
        let keys: Vec<ObjectRef> = (0..=entries)
            .map(|_| agent.heap.new_object(ordinary(), 0).unwrap())
            .collect();
        let pairs: Vec<(WeakKey, Value)> = keys
            .windows(2)
            .map(|pair| (key_of(pair[0]), Value::Object(pair[1])))
            .collect();
        let map = weak_table(&mut agent, WeakKind::Map, &pairs);
        let holder = holding(&mut agent, Value::Object(keys[0]));
        let holder_root = agent.heap.roots.add(Value::Object(holder));
        let _map_root = agent.heap.roots.add(Value::Object(map));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(entries_of(&agent, map), entries);
        assert!(keys.iter().all(|&key| lives(&agent, key)));
        drop(holder_root);
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(entries_of(&agent, map), 0);
        assert!(keys.iter().all(|&key| !lives(&agent, key)));
    }

    /// [`one_table_chain`] of 1,000 entries.
    #[test]
    fn one_table_chain_of_1000_entries() {
        one_table_chain(1_000);
    }

    /// [`one_table_chain`] of 10,000 entries.
    #[test]
    fn one_table_chain_of_10000_entries() {
        one_table_chain(10_000);
    }

    /// A collection leaves an object key and a Symbol key on their pending
    /// lists (nothing reaches either, so both are freed with their entries); the next records
    /// made take their slots again and are rooted, and the next collection marks them: it
    /// ends normally and keeps them, so no head word of the first collection is read again.
    #[test]
    fn a_slot_left_pending_is_clean_when_it_is_used_again() {
        let mut agent = test_host::agent_with(test_host::limits());
        let symbol = new_symbol(&mut agent);
        let key = agent.heap.new_object(ordinary(), 0).unwrap();
        let object_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let symbol_value = agent.heap.new_object(ordinary(), 0).unwrap();
        let map = weak_table(
            &mut agent,
            WeakKind::Map,
            &[
                (key_of(key), Value::Object(object_value)),
                (WeakKey::Symbol(symbol.handle), Value::Object(symbol_value)),
            ],
        );
        let _map_root = agent.heap.roots.add(Value::Object(map));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(entries_of(&agent, map), 0);
        let objects: Vec<ObjectRef> = (0..4)
            .map(|_| agent.heap.new_object(ordinary(), 0).unwrap())
            .collect();
        let symbols: Vec<SymbolRef> = (0..2).map(|_| new_symbol(&mut agent)).collect();
        assert!(objects.iter().any(|o| o.handle.index == key.handle.index));
        assert!(
            symbols
                .iter()
                .any(|s| s.handle.index == symbol.handle.index)
        );
        let mut roots: Vec<crate::Root> = objects
            .iter()
            .map(|&o| agent.heap.roots.add(Value::Object(o)))
            .collect();
        roots.extend(
            symbols
                .iter()
                .map(|&s| agent.heap.roots.add(Value::Symbol(s))),
        );
        assert!(
            matches!(agent.collect(), Ok(Outcome::Normal(_))),
            "the second collection"
        );
        assert!(objects.iter().all(|&o| lives(&agent, o)));
        assert!(
            symbols
                .iter()
                .all(|s| agent.heap.symbols.get(s.handle).is_ok())
        );
        drop(roots);
    }

    /// A Symbol key whose description String is rooted, the Symbol itself
    /// reached by nothing: the String does not reach the Symbol, so the entry is dropped and
    /// the Symbol and the value freed; the String lives.
    #[test]
    fn a_symbol_reached_only_through_its_description_is_cleared() {
        let mut agent = test_host::agent_with(test_host::limits());
        let description = StringRef {
            handle: agent
                .heap
                .strings
                .allocate(HeapString::for_test(), 0)
                .unwrap(),
        };
        let symbol = SymbolRef {
            handle: agent
                .heap
                .symbols
                .allocate(
                    SymbolRecord {
                        description: Some(description),
                        registered: false,
                    },
                    0,
                )
                .unwrap(),
        };
        let value = agent.heap.new_object(ordinary(), 0).unwrap();
        let map = weak_table(
            &mut agent,
            WeakKind::Map,
            &[(WeakKey::Symbol(symbol.handle), Value::Object(value))],
        );
        let _roots = [
            agent.heap.roots.add(Value::String(description)),
            agent.heap.roots.add(Value::Object(map)),
        ];
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert_eq!(entries_of(&agent, map), 0);
        assert!(!lives(&agent, value));
        assert!(agent.heap.symbols.get(symbol.handle).is_err());
        assert!(agent.heap.strings.get(description.handle).is_ok());
    }

    /// The lane `slow` sets `SWELL_FULL_COUNTS=1` for the full counts of a test.
    fn full_counts() -> bool {
        // HOST-2 (source_scan.rs): no run-time environment read in engine sources, tests included.
        matches!(option_env!("SWELL_FULL_COUNTS"), Some("1"))
    }

    /// The collection threshold follows the live reading, taken after every credit of the
    /// collection. Ordinary object records stored straight into the heap and kept by nothing
    /// leave, after two collections, their slots charged with the objects arena's capacity:
    /// the charged reading U is more than max(L, 1 MiB) + 8 MiB above the live reading L. With
    /// the budget M = U + max(L, 1 MiB) + 8 MiB, a script that makes garbage Strings of 2^19
    /// units, at most two of them live at once, past the room M - U answers `Normal(1)`: a
    /// safe point collects once max(L, 1 MiB) bytes were charged since the last collection,
    /// well inside that room. A threshold of the charged reading, max(U, 1 MiB), is larger
    /// than the room and could only fire after the budget refused a charge. Each garbage
    /// String is a 1,024-unit String repeated 512 times: `"x".repeat(1 << 19)` makes the same
    /// String by 2^19 appends of one unit, and 128 of those ran past the 60 s a test is given.
    ///
    /// The lane `slow` (`SWELL_FULL_COUNTS=1`) stores the story's 262,144 records, the gate
    /// 65,536, whose slots charge more than the room; both make as many Strings as fill the
    /// room M - U and two more: past the room's end is the first collection the live reading
    /// makes and the charged one would put after the budget's refusal. The lane made the
    /// story's 128 Strings, 64 MiB, before, and took 2.6 CPU seconds alone (measured on
    /// 2026-11-22). With the feature `collect-every-safe-point` every safe point collects,
    /// so there the test passes whichever reading the threshold takes: it stores the gate's
    /// 65,536 records and runs the loop twice, in the gate and in the lane `slow` alike, each
    /// collection sweeping every slot (with 262,144 records and 4 loops the lane took 3.8 CPU
    /// seconds alone, measured on 2026-11-22).
    #[test]
    fn the_collection_threshold_follows_the_live_reading() {
        let full = full_counts() && !cfg!(feature = "collect-every-safe-point");
        let mut limits = test_host::limits();
        limits.memory_bytes = 1 << 30;
        limits.steps_per_entry = u64::MAX;
        let (mut agent, realm) = test_host::agent_with_realm_and(limits);
        let records = if full { 262_144 } else { 65_536 };
        for _ in 0..records {
            agent.heap.new_object(ordinary(), 0).unwrap();
        }
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        assert!(matches!(agent.collect(), Ok(Outcome::Normal(_))));
        let charged = agent.heap_bytes().unwrap();
        let live = agent.live_bytes().unwrap();
        let room = live.max(1 << 20) + (8 << 20);
        agent.heap.accounting.set_limit(charged + room);
        assert!(
            charged > room,
            "heap_bytes {charged}, live_bytes {live}: the empty slots are not charged"
        );
        let rounds = if cfg!(feature = "collect-every-safe-point") {
            2
        } else {
            room.div_ceil(1 << 19) + 2
        };
        let source = format!(
            "var s = \"x\".repeat(1 << 10); \
             for (var i = 0; i < {rounds}; i++) {{ var t = s.repeat(1 << 9); }} 1"
        );
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(&source), None)
        else {
            panic!("the script did not parse");
        };
        let outcome = agent.evaluate_script(&script).unwrap();
        let Outcome::Normal(root) = outcome else {
            panic!("the script answered {outcome:?}");
        };
        assert_eq!(agent.heap.roots.get(&root), Ok(Value::Number(1.0)));
    }
}

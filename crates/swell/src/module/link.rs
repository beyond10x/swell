//! The link and evaluation state of a module record (`#sec-cyclic-module-records`, Table 44;
//! `docs/design/engine.md`, decision 4, "Module records", item 2): the module environment,
//! [[DFSIndex]] ([[DFSAncestorIndex]] is the walk's, "The walks"), [[CycleRoot]],
//! [[EvaluationError]], [[TopLevelCapability]] and the flag `module_terminated` (decision 3,
//! "Modules", item 6).
//! Created empty by `story:module-records-loading-and-module-runs`; filled by
//! `story:module-linking-and-evaluation`, with Link (`#sec-moduledeclarationlinking`),
//! InnerModuleLinking (`#sec-InnerModuleLinking`), ResolveExport (`#sec-resolveexport`),
//! GetExportedNames (`#sec-getexportednames`) and InitializeEnvironment
//! (`#sec-source-text-module-record-initialize-environment`) of the source text kind.
//!
//! The walks. InnerModuleLinking, ResolveExport and GetExportedNames recurse in the draft, to a
//! depth the graph chooses; each runs here as a loop over a work stack of its own (decision 3,
//! "Modules", item 1), a `ChargedVec` the call holds, each entry charged before it is pushed:
//! InnerModuleLinking's entry is a module with the index of its next request and the module
//! its last request visited, whose [[DFSAncestorIndex]] the module takes once that visit
//! returned. [[DFSAncestorIndex]] is read only during the walk, so the walk keeps it, in a list
//! of its own by [[DFSIndex]] (one `u32` per module visited, charged before it is pushed), and
//! the record keeps only [[DFSIndex]], by which a visit finds the entry of a module it reaches
//! through a request; InnerModuleEvaluation does the same (`evaluate.rs`). ResolveExport's is the search of a module's star exports for a name, with the
//! resolution found so far, and the resolveSet beside the stack; GetExportedNames keeps the
//! modules left to visit, with the modules visited marked by the number of the walk.
//!
//! Steps (decision 3, "Modules", item 2). InnerModuleLinking spends one step per module it
//! visits and one per request it reads; ResolveExport one per (module, name) pair it visits;
//! GetExportedNames one per module it visits; each before the visit or the read. A scan of a
//! module's export entries or of the resolveSet spends a step per entry it compares past the
//! first [`SMALL`], as a lookup of a name in a record does (`env/mod.rs`). InitializeEnvironment
//! spends a step per slot of the environment and per function it makes.
//!
//! The environment. Each module's environment is made when InnerModuleLinking first visits the
//! module (step 4 of InitializeEnvironment done early), before its requests are read, so that a
//! module of the same cycle whose InitializeEnvironment runs first finds the environment an
//! import binding of it names; no code runs during linking, so nothing can tell. The bindings
//! are made by InitializeEnvironment, after the module's requests were linked: an import
//! binding's slot holds the target environment and slot ([`ImportTarget`]), every access
//! reading through it (`env/mod.rs`, `Agent::through_import`).
//!
//! Termination (decision 10, HOST-75). A throw puts every module of the stack back to
//! `Unlinked`, as Link's step 4 does; modules whose component was linked stay `Linked`. A JSON
//! module is a component of its own, so one this call made `Linked` stays `Linked` after a
//! throw, and a second `link` throws the same error and leaves the same statuses. A
//! termination puts back to `Unlinked` every module this call set to `Linking`, the linked ones
//! too, and every JSON module this call made `Linked` (`json.rs`; it keeps its environment), so
//! the graph is as it was before the call.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;

use swell_compiler::bytecode::{ModuleCode, ModuleImportName, ModuleSlot};

use crate::env::{NameTable, RecordNames, SlotNames};
use crate::heap::accounting::ChargedVec;
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion, HostError, ModuleStatus};
use crate::host::{ErrorKind, Host};
use crate::interp::frame::{ImportTarget, SlotValue};
use crate::module::ScriptOrModule;
use crate::module::json::SyntheticState;
use crate::object::property::SMALL;
use crate::script::Compiled;
use crate::value::{ObjectRef, Value};

/// The link and evaluation state of one module record.
#[derive(Default)]
pub(crate) struct LinkState {
    /// [[Environment]]: made at the module's first visit by InnerModuleLinking.
    pub(crate) environment: Option<Handle>,
    /// [[DFSIndex]] in the last walk of InnerModuleLinking or InnerModuleEvaluation that
    /// visited the module; its [[DFSAncestorIndex]] is kept by that walk, in a list by
    /// [[DFSIndex]] (the module documentation, "The walks"), and read only during it.
    pub(crate) dfs_index: u32,
    /// [[CycleRoot]]: set when the module's strongly connected component is evaluated.
    pub(crate) cycle_root: Option<Handle>,
    /// [[EvaluationError]]: the thrown value of the evaluation of the module's component.
    pub(crate) evaluation_error: Option<Value>,
    /// [[TopLevelCapability]]: the promise of `evaluate_module` of this module as its cycle
    /// root; its resolving functions are not made (`module/loading.rs`, "The promise").
    pub(crate) top_level_capability: Option<ObjectRef>,
    /// An evaluation that ended in `Terminated` left the module `Evaluating` (HOST-74).
    pub(crate) module_terminated: bool,
    /// The number of the last walk that visited the module (`Agent::module_walks`), 0 for none.
    pub(crate) visited_by: u64,
}

impl LinkState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: the
    /// environment, the cycle root, the evaluation error and the promise.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        if let Some(environment) = self.environment {
            mark.push(Item::Environment(environment));
        }
        if let Some(root) = self.cycle_root {
            mark.push(Item::Module(root));
        }
        if let Some(error) = self.evaluation_error {
            mark.value(error);
        }
        if let Some(promise) = self.top_level_capability {
            mark.object(promise);
        }
    }
}

/// An export name: a String constant of a module's code, by its index, or a name of the
/// synthetic kind (`module/json.rs`).
#[derive(Clone)]
pub(crate) enum ExportName {
    Code(Rc<Compiled>, u32),
    Static(&'static str),
}

impl ExportName {
    /// The code units of a name of a module's code.
    fn units(&self) -> Option<&[u16]> {
        match self {
            ExportName::Code(compiled, index) => compiled
                .code
                .strings
                .get(usize::try_from(*index).ok()?)
                .map(alloc::vec::Vec::as_slice),
            ExportName::Static(_) => None,
        }
    }

    /// Whether the String constant `index` of `compiled` is this name.
    fn is(&self, compiled: &Compiled, index: u32) -> bool {
        let Some(units) = usize::try_from(index)
            .ok()
            .and_then(|index| compiled.code.strings.get(index))
        else {
            return false;
        };
        match self {
            ExportName::Static(text) => text.encode_utf16().eq(units.iter().copied()),
            ExportName::Code(..) => self.units() == Some(units.as_slice()),
        }
    }

    /// Whether `other` is the same name, compared by code units.
    pub(crate) fn same(&self, other: &ExportName) -> bool {
        match (self, other) {
            (ExportName::Static(a), ExportName::Static(b)) => a == b,
            (ExportName::Static(text), code) | (code, ExportName::Static(text)) => code
                .units()
                .is_some_and(|units| text.encode_utf16().eq(units.iter().copied())),
            (ExportName::Code(..), ExportName::Code(..)) => self.units() == other.units(),
        }
    }

    /// The name, for a message.
    fn text(&self) -> String {
        match self {
            ExportName::Static(text) => String::from(*text),
            ExportName::Code(..) => self
                .units()
                .map(String::from_utf16_lossy)
                .unwrap_or_default(),
        }
    }
}

/// What ResolveExport answers (`#sec-resolveexport`): a ResolvedBinding Record, as the module
/// and the slot of its environment that binds the name, or with [[BindingName]] NAMESPACE;
/// `null`; or `ambiguous`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Resolution {
    Binding { module: Handle, slot: u32 },
    Namespace(Handle),
    Null,
    Ambiguous,
}

/// One entry of the walk of ResolveExport: the search of `module`'s star exports for `name`
/// (steps 7 and 8), at star export `next`, with the resolution found so far.
struct StarSearch {
    module: Handle,
    name: ExportName,
    next: usize,
    found: Option<Resolution>,
}

/// What the start of one ResolveExport answers: its resolution, a ResolveExport of another
/// module it ends with (step 5), or a search of its star exports, pushed.
enum Entered {
    Answer(Resolution),
    Call(Handle, ExportName),
    Search,
}

/// One entry of the walk of InnerModuleLinking: a module, the index of its next request, and
/// the module its last request visited, whose return the entry has not taken yet (steps 9.c
/// and 9.d).
struct LinkVisit {
    module: Handle,
    next: u32,
    pending: Option<Handle>,
}

/// Whether `link` may be called on a module of `status`: Link asserts one of `unlinked`,
/// `linked`, `evaluating-async` and `evaluated`; any other answers `Err(ModuleStatus)` (HOST-42).
/// A module a terminated evaluation left is `evaluating` and answers so: `ModuleTerminated`
/// is `evaluate_module`'s alone (`docs/design/host-interface.md`, decision 10, HOST-74).
pub(crate) fn linkable(status: ModuleStatus) -> Result<(), HostError> {
    match status {
        ModuleStatus::New | ModuleStatus::Linking | ModuleStatus::Evaluating => {
            Err(HostError::ModuleStatus { found: status })
        }
        ModuleStatus::Unlinked
        | ModuleStatus::Linked
        | ModuleStatus::EvaluatingAsync
        | ModuleStatus::Evaluated => Ok(()),
    }
}

/// The module part of `compiled`.
pub(crate) fn module_part(compiled: &Compiled) -> Option<&ModuleCode> {
    compiled.code.module.as_ref()
}

impl<H: Host> Agent<H> {
    /// The compiled code of the source text module `module`, which has a module part.
    pub(crate) fn compiled_module(&mut self, module: Handle) -> Completion<Rc<Compiled>> {
        let compiled = self
            .heap
            .modules
            .get(module)
            .ok()
            .and_then(|record| record.compiled.as_ref().map(Rc::clone))
            .filter(|compiled| compiled.code.module.is_some());
        match compiled {
            Some(compiled) => Ok(compiled),
            None => Err(self.fault()),
        }
    }

    /// GetImportedModule(`module`, request `request`) (`#sec-GetImportedModule`): the module
    /// [[LoadedModules]] holds for it; a linked graph has one for every request.
    pub(crate) fn imported_module(&mut self, module: Handle, request: u32) -> Completion<Handle> {
        let index = usize::try_from(request).unwrap_or(usize::MAX);
        let loaded = self
            .heap
            .modules
            .get(module)
            .ok()
            .and_then(|record| record.loaded.get(index).copied().flatten());
        match loaded {
            Some(loaded) => Ok(loaded),
            None => Err(self.fault()),
        }
    }

    /// The module request `next` of `module` loaded, `None` past its last request.
    pub(crate) fn request_at(&mut self, module: Handle, next: u32) -> Completion<Option<Handle>> {
        let count = match self.heap.modules.get(module) {
            Ok(record) => record.request_count(),
            Err(_) => return Err(self.fault()),
        };
        if usize::try_from(next).unwrap_or(usize::MAX) >= count {
            return Ok(None);
        }
        self.imported_module(module, next).map(Some)
    }

    /// The number of a new walk over module records (`LinkState::visited_by`).
    pub(crate) fn next_module_walk(&mut self) -> u64 {
        self.module_walks = self.module_walks.saturating_add(1);
        self.module_walks
    }

    /// Charge the steps of `compared` comparisons of a scan: those past the first [`SMALL`].
    fn charge_compared(&mut self, compared: usize) -> Completion<()> {
        let steps = u64::try_from(compared.saturating_sub(SMALL)).unwrap_or(u64::MAX);
        if steps > 0 {
            self.charge_steps(steps)?;
        }
        Ok(())
    }

    /// A `SyntaxError` of the current realm, thrown: InitializeEnvironment throws it before the
    /// module's context is pushed (`#sec-source-text-module-record-initialize-environment`,
    /// steps 1 and 7), so it is of the realm `evaluate_module` makes its promise in, the
    /// realm of the entry or of the host function that called `link`
    /// (`docs/design/host-interface.md`, the realm of `with_cx`). A `TypeError` or
    /// `ReferenceError` of an import is thrown by running code, of the module's realm.
    fn link_error(&mut self, message: &str) -> Abrupt {
        let realm = match self.current_realm() {
            Ok(realm) => realm,
            Err(abrupt) => return abrupt,
        };
        match self.new_error_in(realm, ErrorKind::SyntaxError, message) {
            Ok(error) => Abrupt::Throw(Value::Object(error)),
            Err(abrupt) => abrupt,
        }
    }

    /// Link() (`#sec-moduledeclarationlinking`) of `module`, whose status `linkable` accepts:
    /// InnerModuleLinking over the graph on work stacks of this call; a throw puts the modules
    /// of the stack back to `Unlinked`, a termination every module this call set to `Linking`
    /// (the module documentation, "Termination").
    pub(crate) fn link_module(&mut self, module: Handle) -> Completion<()> {
        let mut work: ChargedVec<LinkVisit> = ChargedVec::new();
        let mut stack: ChargedVec<Handle> = ChargedVec::new();
        let mut changed: ChargedVec<Handle> = ChargedVec::new();
        let linked = self.link_walk(module, &mut work, &mut stack, &mut changed);
        let undone: &[Handle] = match &linked {
            Ok(()) => &[],
            Err(Abrupt::Throw(_)) => &stack,
            Err(Abrupt::Terminated(_)) => &changed,
        };
        for &undo in undone {
            if let Ok(record) = self.heap.modules.get_mut(undo) {
                record.status = ModuleStatus::Unlinked;
            }
        }
        linked
    }

    /// InnerModuleLinking (`#sec-InnerModuleLinking`) from `module`, as a loop over `work`.
    fn link_walk(
        &mut self,
        module: Handle,
        work: &mut ChargedVec<LinkVisit>,
        stack: &mut ChargedVec<Handle>,
        changed: &mut ChargedVec<Handle>,
    ) -> Completion<()> {
        let mut ancestors: ChargedVec<u32> = ChargedVec::new();
        self.link_visit(module, &mut ancestors, work, stack, changed)?;
        loop {
            let Some(top) = work.last_mut() else {
                return Ok(());
            };
            let (module, next, pending) = (top.module, top.next, top.pending.take());
            if let Some(required) = pending {
                self.link_returned(module, required, &mut ancestors)?;
            }
            match self.request_at(module, next)? {
                Some(required) => {
                    self.charge_steps(1)?;
                    if let Some(top) = work.last_mut() {
                        top.next = next.saturating_add(1);
                        top.pending = Some(required);
                    }
                    self.link_visit(required, &mut ancestors, work, stack, changed)?;
                }
                None => {
                    self.initialize_environment(module)?;
                    self.link_component(module, stack, &ancestors)?;
                    work.pop();
                }
            }
        }
    }

    /// The [[DFSIndex]] of `module` and its [[DFSAncestorIndex]], which the walk keeps in
    /// `ancestors` by [[DFSIndex]] (the module documentation, "The walks").
    pub(crate) fn dfs_indices(
        &mut self,
        module: Handle,
        ancestors: &ChargedVec<u32>,
    ) -> Completion<(u32, u32)> {
        let index = match self.heap.modules.get(module) {
            Ok(record) => record.link.dfs_index,
            Err(_) => return Err(self.fault()),
        };
        match ancestors.get(usize::try_from(index).unwrap_or(usize::MAX)) {
            Some(&ancestor) => Ok((index, ancestor)),
            None => Err(self.fault()),
        }
    }

    /// Give `module` the next [[DFSIndex]] of the walk, with the same [[DFSAncestorIndex]]
    /// (InnerModuleLinking steps 6 and 7, InnerModuleEvaluation steps 6 and 7); the room of
    /// `ancestors` was reserved by the caller.
    pub(crate) fn new_dfs_index(
        &mut self,
        module: Handle,
        ancestors: &mut ChargedVec<u32>,
    ) -> Completion<()> {
        let at = u32::try_from(ancestors.len()).unwrap_or(u32::MAX);
        match self.heap.modules.get_mut(module) {
            Ok(record) => record.link.dfs_index = at,
            Err(_) => return Err(self.fault()),
        }
        ancestors.push(at).map_err(|_| self.fault())
    }

    /// `module.[[DFSAncestorIndex]]` set to min(itself, `ancestor`) (InnerModuleLinking step
    /// 9.d.ii, InnerModuleEvaluation step 11.d.ii).
    pub(crate) fn lower_ancestor(
        &mut self,
        module: Handle,
        ancestor: u32,
        ancestors: &mut ChargedVec<u32>,
    ) -> Completion<()> {
        let (index, _) = self.dfs_indices(module, ancestors)?;
        match ancestors.get_mut(usize::try_from(index).unwrap_or(usize::MAX)) {
            Some(own) => {
                *own = (*own).min(ancestor);
                Ok(())
            }
            None => Err(self.fault()),
        }
    }

    /// Steps 1 to 8 of InnerModuleLinking for `module`, one step: a synthetic module's Link; a
    /// module that is not `unlinked` returns at once; an unlinked one gets its environment
    /// (the module documentation, "The environment"), becomes `linking` with its indices, and
    /// is pushed on the stack and the walk, each entry's room charged before anything changes.
    fn link_visit(
        &mut self,
        module: Handle,
        ancestors: &mut ChargedVec<u32>,
        work: &mut ChargedVec<LinkVisit>,
        stack: &mut ChargedVec<Handle>,
        changed: &mut ChargedVec<Handle>,
    ) -> Completion<()> {
        self.charge_steps(1)?;
        let Ok(record) = self.heap.modules.get(module) else {
            return Err(self.fault());
        };
        if record.synthetic.is_some() {
            // A JSON module this call makes `linked` goes on `changed`, its room charged first,
            // so that a termination sets it back with the rest (HOST-75); one linked before
            // the call is not this call's.
            if record.status != ModuleStatus::Unlinked {
                return SyntheticState::link(self, module);
            }
            self.reserve_vec(changed, 1)?;
            SyntheticState::link(self, module)?;
            return changed.push(module).map_err(|_| self.fault());
        }
        if record.status != ModuleStatus::Unlinked {
            return Ok(());
        }
        self.reserve_vec(work, 1)?;
        self.reserve_vec(stack, 1)?;
        self.reserve_vec(changed, 1)?;
        self.reserve_vec(ancestors, 1)?;
        let environment = self.new_module_environment(module)?;
        match self.heap.modules.get_mut(module) {
            Ok(record) => {
                record.status = ModuleStatus::Linking;
                record.link.environment = Some(environment);
            }
            Err(_) => return Err(self.fault()),
        }
        self.new_dfs_index(module, ancestors)?;
        let pushed = changed
            .push(module)
            .and_then(|()| stack.push(module))
            .and_then(|()| {
                work.push(LinkVisit {
                    module,
                    next: 0,
                    pending: None,
                })
            });
        pushed.map_err(|_| self.fault())
    }

    /// Steps 9.c and 9.d of InnerModuleLinking: after the visit of `required` returned, a
    /// `linking` module of the stack lowers the [[DFSAncestorIndex]] of `module`.
    fn link_returned(
        &mut self,
        module: Handle,
        required: Handle,
        ancestors: &mut ChargedVec<u32>,
    ) -> Completion<()> {
        let linking = match self.heap.modules.get(required) {
            Ok(record) => record.synthetic.is_none() && record.status == ModuleStatus::Linking,
            Err(_) => return Err(self.fault()),
        };
        if linking {
            let (_, ancestor) = self.dfs_indices(required, ancestors)?;
            self.lower_ancestor(module, ancestor, ancestors)?;
        }
        Ok(())
    }

    /// Steps 13 and 14 of InnerModuleLinking: when `module` is the root of its strongly
    /// connected component, the modules of the stack down to it become `linked`.
    fn link_component(
        &mut self,
        module: Handle,
        stack: &mut ChargedVec<Handle>,
        ancestors: &ChargedVec<u32>,
    ) -> Completion<()> {
        let (index, ancestor) = self.dfs_indices(module, ancestors)?;
        if ancestor != index {
            return Ok(());
        }
        while let Some(required) = stack.pop() {
            match self.heap.modules.get_mut(required) {
                Ok(record) => record.status = ModuleStatus::Linked,
                Err(_) => return Err(self.fault()),
            }
            if required == module {
                return Ok(());
            }
        }
        Err(self.fault())
    }

    /// NewModuleEnvironment (`#sec-newmoduleenvironment`) of `module`: a record of one slot per
    /// name of the module scope, each uninitialized, named by that scope, whose outer
    /// environment is the global environment of the frame's realm; charged to the memory budget.
    fn new_module_environment(&mut self, module: Handle) -> Completion<Handle> {
        let compiled = self.compiled_module(module)?;
        let Some(part) = module_part(&compiled) else {
            return Err(self.fault());
        };
        let scope = part.scope;
        let count = compiled
            .code
            .scopes
            .get(usize::try_from(scope).unwrap_or(usize::MAX))
            .map(alloc::vec::Vec::len);
        let Some(count) = count.and_then(|count| u32::try_from(count).ok()) else {
            return Err(self.fault());
        };
        let names = SlotNames {
            script: ScriptOrModule::module(module),
            compiled: Rc::clone(&compiled),
            table: NameTable::Scope {
                template: None,
                index: scope,
            },
        };
        self.new_environment_of(
            None,
            count,
            Some(RecordNames::Slots(names)),
            SlotValue::Uninitialized,
        )
    }

    /// Set slot `slot` of the environment `env` to `value`.
    fn set_module_slot(&mut self, env: Handle, slot: u32, value: SlotValue) -> Completion<()> {
        let index = usize::try_from(slot).unwrap_or(usize::MAX);
        let set = self
            .heap
            .environments
            .get_mut(env)
            .ok()
            .and_then(|record| record.slots.get_mut(index))
            .map(|binding| *binding = value);
        match set {
            Some(()) => Ok(()),
            None => Err(self.fault()),
        }
    }

    /// InitializeEnvironment (`#sec-source-text-module-record-initialize-environment`) of
    /// `module`, whose environment its first visit made: each indirect export must resolve
    /// (step 1), each import binding is bound to the binding ResolveExport answers (step 7), a
    /// `SyntaxError` for `null` or `ambiguous`; the `var` bindings are `undefined` (step 21),
    /// the functions are instantiated with the module as their ScriptOrModule component and
    /// the environment as theirs (step 24), and the lexical bindings stay uninitialized. A
    /// namespace import (step 7.b), and an import ResolveExport answers with NAMESPACE (an
    /// `export * as`, step 7.c.iii), hold the namespace GetModuleNamespace answers
    /// (`module/namespace.rs`), initialized.
    fn initialize_environment(&mut self, module: Handle) -> Completion<()> {
        let compiled = self.compiled_module(module)?;
        let Some(part) = module_part(&compiled) else {
            return Err(self.fault());
        };
        let (realm, env) = match self.heap.modules.get(module) {
            Ok(record) => (record.realm, record.link.environment),
            Err(_) => return Err(self.fault()),
        };
        let (Some(realm), Some(env)) = (realm, env) else {
            return Err(self.fault());
        };
        for export in &part.indirect_exports {
            let name = ExportName::Code(Rc::clone(&compiled), export.export_name);
            match self.resolve_export(module, name.clone())? {
                Resolution::Null | Resolution::Ambiguous => {
                    let message = format!("the export {} cannot be resolved", name.text());
                    return Err(self.link_error(&message));
                }
                Resolution::Binding { .. } | Resolution::Namespace(_) => {}
            }
        }
        for import in &part.imports {
            let imported = self.imported_module(module, import.request)?;
            let index = match import.import_name {
                ModuleImportName::Name(index) => index,
                ModuleImportName::Namespace => {
                    let namespace = self.get_module_namespace(imported)?;
                    let value = SlotValue::Value(Value::Object(namespace));
                    self.set_module_slot(env, import.slot, value)?;
                    continue;
                }
            };
            let name = ExportName::Code(Rc::clone(&compiled), index);
            let target = match self.resolve_export(imported, name.clone())? {
                Resolution::Binding {
                    module: bound,
                    slot,
                } => {
                    let environment = match self.heap.modules.get(bound) {
                        Ok(record) => record.link.environment,
                        Err(_) => None,
                    };
                    let Some(environment) = environment else {
                        return Err(self.fault());
                    };
                    ImportTarget::new(environment, slot)
                }
                Resolution::Namespace(bound) => {
                    let namespace = self.get_module_namespace(bound)?;
                    let value = SlotValue::Value(Value::Object(namespace));
                    self.set_module_slot(env, import.slot, value)?;
                    continue;
                }
                resolution @ (Resolution::Null | Resolution::Ambiguous) => {
                    let what = if resolution == Resolution::Null {
                        "no export"
                    } else {
                        "an ambiguous export"
                    };
                    let message = format!("the requested module has {what} named {}", name.text());
                    return Err(self.link_error(&message));
                }
            };
            self.set_module_slot(env, import.slot, SlotValue::Import(target))?;
        }
        let slots = u64::try_from(part.slots.len()).unwrap_or(u64::MAX);
        let functions = u64::try_from(part.function_declarations.len()).unwrap_or(u64::MAX);
        self.charge_steps(slots.saturating_add(functions))?;
        for (slot, kind) in part.slots.iter().enumerate() {
            if let ModuleSlot::Var = kind {
                let slot = u32::try_from(slot).unwrap_or(u32::MAX);
                self.set_module_slot(env, slot, SlotValue::Value(Value::Undefined))?;
            }
        }
        for declaration in &part.function_declarations {
            let function = self.instantiate_function(
                &compiled,
                ScriptOrModule::module(module),
                realm,
                declaration.function,
                Some(env),
            )?;
            let value = SlotValue::Value(Value::Object(function));
            self.set_module_slot(env, declaration.slot, value)?;
        }
        Ok(())
    }

    /// ResolveExport(`name`) of `module` (`#sec-resolveexport`, of the source text kind; of
    /// the synthetic kind `SyntheticState::resolve_export`): the recursion of steps 5 and 8
    /// runs on a stack of star searches, and the resolveSet is a list of this call; one step
    /// per (module, name) pair visited, and the scans charged past [`SMALL`] (the module
    /// documentation, "Steps").
    pub(crate) fn resolve_export(
        &mut self,
        module: Handle,
        name: ExportName,
    ) -> Completion<Resolution> {
        let mut seen: ChargedVec<(Handle, ExportName)> = ChargedVec::new();
        let mut searches: ChargedVec<StarSearch> = ChargedVec::new();
        let mut call = Some((module, name));
        let mut answer = None;
        loop {
            if let Some((module, name)) = call.take() {
                match self.resolve_entered(module, name, &mut seen, &mut searches)? {
                    Entered::Answer(resolution) => answer = Some(resolution),
                    Entered::Call(module, name) => {
                        call = Some((module, name));
                        continue;
                    }
                    Entered::Search => {}
                }
            }
            // Step 8.d: the search on top takes the resolution of its star export.
            if let Some(resolution) = answer.take() {
                let Some(top) = searches.last_mut() else {
                    return Ok(resolution);
                };
                let ambiguous = match (resolution, top.found) {
                    (Resolution::Ambiguous, _) => true,
                    (Resolution::Null, _) => false,
                    (found, None) => {
                        top.found = Some(found);
                        false
                    }
                    (found, Some(before)) => found != before,
                };
                if ambiguous {
                    searches.pop();
                    answer = Some(Resolution::Ambiguous);
                    continue;
                }
            }
            // The search on top goes on with its next star export, or answers what it found.
            let Some(top) = searches.last_mut() else {
                return Err(self.fault());
            };
            let (search_module, next) = (top.module, top.next);
            top.next = next.saturating_add(1);
            let star = self
                .heap
                .modules
                .get(search_module)
                .ok()
                .and_then(|record| record.compiled.as_ref())
                .and_then(|compiled| module_part(compiled))
                .map(|part| part.star_exports.get(next).copied());
            match star {
                Some(Some(request)) => {
                    let imported = self.imported_module(search_module, request)?;
                    let name = match searches.last() {
                        Some(top) => top.name.clone(),
                        None => return Err(self.fault()),
                    };
                    call = Some((imported, name));
                }
                Some(None) => {
                    let found = searches.pop().and_then(|search| search.found);
                    answer = Some(found.unwrap_or(Resolution::Null));
                }
                None => return Err(self.fault()),
            }
        }
    }

    /// Steps 1 to 7 of ResolveExport of `name` in `module`, one step.
    fn resolve_entered(
        &mut self,
        module: Handle,
        name: ExportName,
        seen: &mut ChargedVec<(Handle, ExportName)>,
        searches: &mut ChargedVec<StarSearch>,
    ) -> Completion<Entered> {
        self.charge_steps(1)?;
        let Ok(record) = self.heap.modules.get(module) else {
            return Err(self.fault());
        };
        if let Some(synthetic) = &record.synthetic {
            return Ok(Entered::Answer(match synthetic.resolve_export(&name) {
                Some(slot) => Resolution::Binding { module, slot },
                None => Resolution::Null,
            }));
        }
        let compiled = self.compiled_module(module)?;
        let Some(part) = module_part(&compiled) else {
            return Err(self.fault());
        };
        // Step 2: a circular import request.
        let mut compared = 0usize;
        let circular = seen.iter().any(|(m, n)| {
            compared = compared.saturating_add(1);
            *m == module && n.same(&name)
        });
        self.charge_compared(compared)?;
        if circular {
            return Ok(Entered::Answer(Resolution::Null));
        }
        // Step 3.
        self.push_vec(seen, (module, name.clone()))?;
        // Step 4.
        let mut compared = 0usize;
        let local = part.local_exports.iter().find(|export| {
            compared = compared.saturating_add(1);
            name.is(&compiled, export.export_name)
        });
        if let Some(export) = local {
            let slot = export.slot;
            self.charge_compared(compared)?;
            return Ok(Entered::Answer(Resolution::Binding { module, slot }));
        }
        // Step 5.
        let indirect = part.indirect_exports.iter().find(|export| {
            compared = compared.saturating_add(1);
            name.is(&compiled, export.export_name)
        });
        self.charge_compared(compared)?;
        if let Some(export) = indirect {
            let (request, import_name) = (export.request, export.import_name);
            let imported = self.imported_module(module, request)?;
            return Ok(match import_name {
                ModuleImportName::Namespace => Entered::Answer(Resolution::Namespace(imported)),
                ModuleImportName::Name(index) => {
                    Entered::Call(imported, ExportName::Code(Rc::clone(&compiled), index))
                }
            });
        }
        // Step 6: a default export is never provided by `export *`.
        if name.same(&ExportName::Static("default")) || part.star_exports.is_empty() {
            return Ok(Entered::Answer(Resolution::Null));
        }
        self.push_vec(
            searches,
            StarSearch {
                module,
                name,
                next: 0,
                found: None,
            },
        )?;
        Ok(Entered::Search)
    }

    /// GetExportedNames() of `module` (`#sec-getexportednames`; of the synthetic kind
    /// `SyntheticState::exported_names`): the names of its local and indirect exports, and those
    /// of each module its star exports reach, once each, but `default`, each name once. The
    /// draft's exportStarSet is the mark of the walk on each record; one step per entry taken
    /// from the list of modules left (a module a star export reaches, visited before or not),
    /// and a step per name compared past [`SMALL`] for each name kept.
    ///
    /// The order. The draft recurses depth first, through a module's star exports in source
    /// order; this walk takes the list of modules left last in, first out, so it reaches the
    /// star exports of a module from the last to the first, and the names come in another
    /// order than the draft's. Only the set is the draft's: `story:module-namespace-objects`
    /// sorts the names (sortedExports of `#sec-modulenamespacecreate`), and
    /// nothing else may read the order of this list.
    pub(crate) fn exported_names(&mut self, module: Handle) -> Completion<ChargedVec<ExportName>> {
        // Keep `name` unless it is known, or is `default` of a module a star export reached.
        let keep = |agent: &mut Self,
                    names: &mut ChargedVec<ExportName>,
                    name: ExportName,
                    first: bool|
         -> Completion<()> {
            if !first && name.same(&ExportName::Static("default")) {
                return Ok(());
            }
            let mut compared = 0usize;
            let known = names.iter().any(|kept| {
                compared = compared.saturating_add(1);
                kept.same(&name)
            });
            agent.charge_compared(compared)?;
            if known {
                return Ok(());
            }
            agent.push_vec(names, name)
        };
        let walk = self.next_module_walk();
        let mut names: ChargedVec<ExportName> = ChargedVec::new();
        let mut left: ChargedVec<(Handle, bool)> = ChargedVec::new();
        self.push_vec(&mut left, (module, true))?;
        while let Some((module, first)) = left.pop() {
            self.charge_steps(1)?;
            let Ok(record) = self.heap.modules.get_mut(module) else {
                return Err(self.fault());
            };
            if record.link.visited_by == walk {
                continue;
            }
            record.link.visited_by = walk;
            if let Some(synthetic) = record
                .synthetic
                .as_ref()
                .map(SyntheticState::exported_names)
            {
                for &text in synthetic {
                    keep(self, &mut names, ExportName::Static(text), first)?;
                }
                continue;
            }
            let compiled = self.compiled_module(module)?;
            let Some(part) = module_part(&compiled) else {
                return Err(self.fault());
            };
            let local = part.local_exports.iter().map(|export| export.export_name);
            let indirect = part
                .indirect_exports
                .iter()
                .map(|export| export.export_name);
            for index in local.chain(indirect) {
                keep(
                    self,
                    &mut names,
                    ExportName::Code(Rc::clone(&compiled), index),
                    first,
                )?;
            }
            for &request in &part.star_exports {
                let imported = self.imported_module(module, request)?;
                self.push_vec(&mut left, (imported, false))?;
            }
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use crate::heap::arena::Handle;
    use crate::host::Source;
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
    use crate::module::ModuleAnswer;
    use crate::value::Realm;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// The record ParseModule makes of `text` in `realm`.
    fn parse(agent: &mut Agent<NoHooks>, realm: &Realm, text: &str) -> Handle {
        let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
        match agent.parse_module_in(realm, Source::Utf8(text), None) {
            Ok(ModuleAnswer::Module(module)) => module,
            _ => panic!("{text:?} did not parse"),
        }
    }

    /// GetExportedNames (`#sec-getexportednames`): the local and indirect export names of the
    /// module, then those of each module a star export reaches, once each, without the
    /// `default` of a module reached by a star export; a cycle of star exports ends.
    #[test]
    fn exported_names_follow_star_exports_once_without_their_default() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let first = parse(
            &mut agent,
            &realm,
            "export let x = 1; export default 2; export { y as z } from './b.js'; \
             export * from './b.js';",
        );
        let second = parse(
            &mut agent,
            &realm,
            "export let y = 1, x = 2; export default 3; export * from './a.js';",
        );
        agent.heap.modules.get_mut(first).unwrap().loaded =
            alloc::vec![Some(second)].into_boxed_slice();
        agent.heap.modules.get_mut(second).unwrap().loaded =
            alloc::vec![Some(first)].into_boxed_slice();
        let names = agent.exported_names(first).ok().unwrap();
        let mut texts: Vec<String> = names
            .iter()
            .map(|name| String::from_utf16_lossy(name.units().unwrap()))
            .collect();
        texts.sort();
        assert_eq!(texts, ["default", "x", "y", "z"]);
    }

    /// GetExportedNames spends one step per entry it takes from its list (the function's
    /// comment): a cycle of two star exports takes three (the first module, the second, the
    /// first again, already visited), with no scan past `SMALL`. With one step less than that
    /// the walk ends in `StepBudget`; with that count it answers the names.
    #[test]
    fn exported_names_spend_a_step_per_entry_and_end_in_step_budget() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let first = parse(
            &mut agent,
            &realm,
            "export let x = 1; export * from './b.js';",
        );
        let second = parse(
            &mut agent,
            &realm,
            "export let y = 1; export * from './a.js';",
        );
        agent.heap.modules.get_mut(first).unwrap().loaded =
            alloc::vec![Some(second)].into_boxed_slice();
        agent.heap.modules.get_mut(second).unwrap().loaded =
            alloc::vec![Some(first)].into_boxed_slice();
        let before = agent.steps;
        assert!(agent.exported_names(first).is_ok());
        let count = agent.steps - before;
        assert_eq!(count, 3);
        agent.steps = 0;
        agent.limits.steps_per_entry = count - 1;
        assert!(matches!(
            agent.exported_names(first),
            Err(crate::host::outcome::Abrupt::Terminated(
                crate::host::outcome::Termination::StepBudget
            ))
        ));
        agent.steps = 0;
        agent.limits.steps_per_entry = count;
        assert_eq!(agent.exported_names(first).ok().unwrap().len(), 2);
    }
}

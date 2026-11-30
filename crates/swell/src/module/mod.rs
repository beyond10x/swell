//! Modules (ECMA-262 16.2, `#sec-modules`; `docs/design/engine.md`, decision 3, "Modules", and
//! decision 4, "Module records"): the Module Record of a Source Text Module Record
//! (`#sec-source-text-module-records`, a Cyclic Module Record, `#sec-cyclic-module-records`)
//! in the arena `Heap.modules`, ParseModule (`#sec-parsemodule`) and the ScriptOrModule
//! component of a frame, a function object, the slot names of an environment and a queued job.
//! Written by `story:module-records-loading-and-module-runs`.
//!
//! ParseModule parses with `swell_syntax::parse_module_with` and compiles with
//! `swell_compiler::compile_module_with` at parse time, under the agent's ledger, as ParseScript
//! does (`script.rs`): the record owns the compiled code ([`Compiled`]), its atoms, its source
//! copy and the template objects of its sites, charged as a script record's are, and besides
//! them its [[LoadedModules]], one entry per request of the code ([`ModuleRecord::loaded`]),
//! charged with the record before it is made. A held construct of the module grammar answers
//! the one refusal of the held source, as a script's does.
//!
//! The state of each later part of a module is a field of a type of its own, in a file of its
//! own, empty until the part's story fills it, and traced by [`ModuleRecord::trace`]: the link
//! and evaluation state (`link.rs`), the namespace object (`namespace.rs`), the asynchronous
//! evaluation (`async_eval.rs`), the `import.meta` object (`import_meta.rs`) and the synthetic
//! record of a JSON module (`json.rs`). Loading is `loading.rs`, ContinueDynamicImport
//! `dynamic.rs`, linking `link.rs` and evaluation `evaluate.rs`.
//!
//! Kind site of the collector: [`ModuleRecord::trace`] (the realm, the constants' atoms,
//! [[HostDefined]], the template objects, [[LoadedModules]] and the state of the later parts).

pub(crate) mod async_eval;
pub(crate) mod dynamic;
pub(crate) mod evaluate;
pub(crate) mod import_meta;
pub(crate) mod json;
pub(crate) mod link;
pub(crate) mod loading;
pub(crate) mod namespace;

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

use swell_compiler::bytecode::Code;
use swell_syntax::{Failure, ParseOptions};

use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::host::agent::Agent;
use crate::host::host_object::HostObject;
use crate::host::outcome::{Completion, ModuleStatus, Termination};
use crate::host::{Host, HostDefined, Source};
use crate::script::{Compiled, SourceCopy, exact, held_host_defined, vec_bytes};
use crate::value::{ObjectRef, Value};
use async_eval::AsyncState;
use dynamic::{LoadedList, trace_loaded_list};
use import_meta::ImportMetaState;
use json::SyntheticState;
use link::LinkState;
use namespace::NamespaceState;

/// The ScriptOrModule component (`#sec-execution-contexts`, Table 26; [[ScriptOrModule]] of a
/// function object, Table 28): a script record or a module record. It keeps the slot of the
/// record without the agent's key, which every handle of one heap carries alike and which
/// [`ScriptOrModule::script_handle`], [`ScriptOrModule::module_handle`] and the trace put back,
/// so that it takes the 12 bytes the script's handle took and the frame, the function object,
/// the slot names and the job entry keep their sizes (`Option<ScriptOrModule>` too: the kind
/// has room for `None`). A handle made for a script, for eval code or for the code of a
/// `Function` constructor is of the script kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScriptOrModule {
    Script { index: u32, generation: u32 },
    Module { index: u32, generation: u32 },
}

impl ScriptOrModule {
    /// The component of the script record `handle`.
    pub(crate) fn script(handle: Handle) -> ScriptOrModule {
        ScriptOrModule::Script {
            index: handle.index,
            generation: handle.generation,
        }
    }

    /// The component of the module record `handle`.
    pub(crate) fn module(handle: Handle) -> ScriptOrModule {
        ScriptOrModule::Module {
            index: handle.index,
            generation: handle.generation,
        }
    }

    /// The script record's handle in the heap of `key`, for the script kind.
    pub(crate) fn script_handle(self, key: u32) -> Option<Handle> {
        match self {
            ScriptOrModule::Script { index, generation } => Some(Handle {
                key,
                index,
                generation,
            }),
            ScriptOrModule::Module { .. } => None,
        }
    }

    /// The module record's handle in the heap of `key`, for the module kind.
    pub(crate) fn module_handle(self, key: u32) -> Option<Handle> {
        match self {
            ScriptOrModule::Module { index, generation } => Some(Handle {
                key,
                index,
                generation,
            }),
            ScriptOrModule::Script { .. } => None,
        }
    }

    /// Report the record to the collector: `Item::Script` or `Item::Module`.
    pub(crate) fn trace(self, mark: &mut Mark) {
        let key = mark.key();
        let item = match self {
            ScriptOrModule::Script { index, generation } => Item::Script(Handle {
                key,
                index,
                generation,
            }),
            ScriptOrModule::Module { index, generation } => Item::Module(Handle {
                key,
                index,
                generation,
            }),
        };
        mark.push(item);
    }
}

/// A Source Text Module Record (16.2.1.7, Table 46, with the fields of Table 42 and Table 44
/// this story reads): [[Realm]], [[HostDefined]], [[Status]], [[LoadedModules]], the compiled
/// code ([[ECMAScriptCode]] and the lists of ParseModule: [[RequestedModules]] is
/// `ModuleCode::requests`), the template objects of its sites, and the state of the later
/// parts. Every `Option` is `Some` for a record made by ParseModule but `synthetic`, which is
/// `None` for a source text module; the record of the tests of the collector has none.
pub(crate) struct ModuleRecord {
    pub(crate) realm: Option<Handle>,
    pub(crate) compiled: Option<Rc<Compiled>>,
    host_defined: Option<HostObject>,
    /// The template object of each tagged template site of the code by its number, as a
    /// script record's (`ScriptRecord::templates`).
    pub(crate) templates: Vec<Option<ObjectRef>>,
    /// [[Status]]: `New` until the graph loading that visited it ends with every load done
    /// (`loading.rs`).
    pub(crate) status: ModuleStatus,
    /// [[LoadedModules]]: the module loaded for each request of [[RequestedModules]], by the
    /// request's index (requests are kept once each by ModuleRequestsEqual, so the index names
    /// the (referrer, request) pair). Set once and never replaced (HOST-63). A boxed slice, its
    /// length fixed when the record is made, so that the record keeps its size with
    /// `dynamic_loaded` beside it.
    pub(crate) loaded: Box<[Option<Handle>]>,
    /// [[LoadedModules]] past the static requests: the requests of the module's `import()`
    /// calls that are equal to none of them, with their modules, a box made at the first one
    /// (`dynamic.rs`, "[[LoadedModules]]"), freed with the record.
    pub(crate) dynamic_loaded: Option<Box<LoadedList>>,
    /// The number of the last graph loading that put the module on its [[Visited]] list, 0
    /// for none (`loading.rs`, "Visited").
    pub(crate) visited_by: u64,
    pub(crate) link: LinkState,
    pub(crate) namespace: NamespaceState,
    pub(crate) async_eval: AsyncState,
    pub(crate) import_meta: ImportMetaState,
    pub(crate) synthetic: Option<SyntheticState>,
}

impl ModuleRecord {
    /// Kind site of the collector: [[Realm]], the atoms of the code's constants and of its
    /// functions' names, [[HostDefined]], the template objects of the sites evaluated,
    /// [[LoadedModules]] and the state of each later part.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("module/mod.rs ModuleRecord::trace");
        if let Some(realm) = self.realm {
            mark.push(Item::Realm(realm));
        }
        if let Some(compiled) = &self.compiled {
            for &string in compiled.strings.iter().chain(&compiled.names) {
                mark.value(Value::String(string));
            }
        }
        if let Some(host_defined) = &self.host_defined {
            host_defined.trace(mark);
        }
        for &template in self.templates.iter().flatten() {
            mark.object(template);
        }
        for &module in self.loaded.iter().flatten() {
            mark.push(Item::Module(module));
        }
        trace_loaded_list(self.dynamic_loaded.as_deref(), mark);
        self.link.trace(mark);
        self.namespace.trace(mark);
        self.async_eval.trace(mark);
        self.import_meta.trace(mark);
        if let Some(synthetic) = &self.synthetic {
            synthetic.trace(mark);
        }
    }

    /// The host-defined value.
    pub(crate) fn host_defined(&self) -> Option<HostDefined> {
        held_host_defined(self.host_defined.as_ref())
    }

    /// The number of [[RequestedModules]].
    pub(crate) fn request_count(&self) -> usize {
        self.compiled
            .as_ref()
            .and_then(|compiled| compiled.code.module.as_ref())
            .map_or(0, |module| module.requests.len())
    }

    /// A Module Record, for the tests of the collector.
    #[cfg(test)]
    pub(crate) fn for_test() -> ModuleRecord {
        ModuleRecord {
            realm: None,
            compiled: None,
            host_defined: None,
            templates: Vec::new(),
            dynamic_loaded: None,
            status: ModuleStatus::New,
            loaded: Box::default(),
            visited_by: 0,
            link: LinkState::default(),
            namespace: NamespaceState::default(),
            async_eval: AsyncState::default(),
            import_meta: ImportMetaState::default(),
            synthetic: None,
        }
    }
}

/// What ParseModule answers inside the engine.
pub(crate) enum ModuleAnswer {
    /// The Module Record.
    Module(Handle),
    /// The `SyntaxError` objects, at least one.
    Errors(Vec<Value>),
}

impl<H: Host> Agent<H> {
    /// ParseModule (`#sec-parsemodule`) of `source` in `realm`, with `host_defined` as its
    /// [[HostDefined]]: the record, or the parse errors as `SyntaxError` objects of `realm`, as
    /// ParseScript answers them ([`Agent::parse_script_in`]). Over the memory budget the run
    /// ends in `Terminated(MemoryBudget)`.
    pub(crate) fn parse_module_in(
        &mut self,
        realm: Handle,
        source: Source<'_>,
        host_defined: Option<HostDefined>,
    ) -> Completion<ModuleAnswer> {
        match self.module_code(realm, source)? {
            Ok((code, copy)) => self
                .make_module_record(realm, code, copy, host_defined)
                .map(ModuleAnswer::Module),
            Err(errors) => Ok(ModuleAnswer::Errors(errors)),
        }
    }

    /// The parse and the compile of ParseModule: the code of `source` with its charged copy, or
    /// the errors as `SyntaxError` objects of `realm`.
    fn module_code(
        &mut self,
        realm: Handle,
        source: Source<'_>,
    ) -> Completion<Result<(Code, SourceCopy), Vec<Value>>> {
        let options = ParseOptions {
            max_nesting: self.limits.parser_nesting,
        };
        let copy = self.copied_source(source)?;
        let parsed = swell_syntax::parse_module_with(&copy.units, options, &mut self.ledger());
        let tree = match parsed {
            Ok(tree) => tree,
            Err(Failure::Errors(errors)) => {
                self.credit_source_copy(copy);
                return self.syntax_errors(realm, errors).map(Err);
            }
            Err(Failure::Stopped(stop)) => {
                self.credit_source_copy(copy);
                return Err(self.stopped(stop));
            }
        };
        let compiled = swell_compiler::compile_module_with(&tree, &mut self.ledger());
        let charged = tree.charged;
        drop(tree);
        self.heap
            .accounting
            .credit(u64::try_from(charged).unwrap_or(u64::MAX));
        Ok(self
            .compiled_with_source(realm, compiled, copy)?
            .map_err(|error| vec![error]))
    }

    /// The Module Record of `code` in `realm`, as [`Agent::make_script_record`] makes a script
    /// record, with [[LoadedModules]] empty for each request, charged with the record before
    /// it is allocated, and [[Status]] `New`.
    fn make_module_record(
        &mut self,
        realm: Handle,
        code: Code,
        copy: SourceCopy,
        host_defined: Option<HostDefined>,
    ) -> Completion<Handle> {
        let requests = code
            .module
            .as_ref()
            .map_or(0, |module| module.requests.len());
        let extra = vec_bytes::<Option<Handle>>(requests);
        let parts = self.record_parts(code, copy, host_defined, false, extra)?;
        let owned = parts.owned;
        let Some(mut loaded) = exact(requests) else {
            drop(parts);
            self.heap.accounting.credit(owned);
            return Err(self.terminate(Termination::MemoryBudget));
        };
        loaded.resize(requests, None);
        let record = ModuleRecord {
            realm: Some(realm),
            compiled: Some(parts.compiled),
            host_defined: parts.host_defined,
            templates: parts.templates,
            dynamic_loaded: None,
            status: ModuleStatus::New,
            loaded: loaded.into_boxed_slice(),
            visited_by: 0,
            link: LinkState::default(),
            namespace: NamespaceState::default(),
            async_eval: AsyncState::default(),
            import_meta: ImportMetaState::default(),
            synthetic: None,
        };
        match crate::heap::store_charged(
            &mut self.heap.accounting,
            &mut self.heap.modules,
            record,
            owned,
        ) {
            Ok(handle) => Ok(handle),
            Err(_) => {
                self.heap.accounting.credit(owned);
                Err(self.terminate(Termination::MemoryBudget))
            }
        }
    }

    /// [[HostDefined]] of the script or module record `record`.
    pub(crate) fn script_or_module_host_defined(
        &self,
        record: ScriptOrModule,
    ) -> Option<HostDefined> {
        let key = self.heap.key;
        match (record.script_handle(key), record.module_handle(key)) {
            (Some(script), _) => self.script_record_host_defined(script),
            (_, Some(module)) => self.heap.modules.get(module).ok()?.host_defined(),
            (None, None) => None,
        }
    }

    /// The template objects of the sites of the code of `record`, a script or a module.
    pub(crate) fn templates_of(&self, record: ScriptOrModule) -> Option<&Vec<Option<ObjectRef>>> {
        let key = self.heap.key;
        match (record.script_handle(key), record.module_handle(key)) {
            (Some(script), _) => Some(&self.heap.scripts.get(script).ok()?.templates),
            (_, Some(module)) => Some(&self.heap.modules.get(module).ok()?.templates),
            (None, None) => None,
        }
    }

    /// The template objects of the sites of the code of `record`, to change.
    pub(crate) fn templates_of_mut(
        &mut self,
        record: ScriptOrModule,
    ) -> Option<&mut Vec<Option<ObjectRef>>> {
        let key = self.heap.key;
        match (record.script_handle(key), record.module_handle(key)) {
            (Some(script), _) => Some(&mut self.heap.scripts.get_mut(script).ok()?.templates),
            (_, Some(module)) => Some(&mut self.heap.modules.get_mut(module).ok()?.templates),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ModuleRecord, ScriptOrModule};
    use crate::heap::arena::Handle;
    use crate::heap::collect::{Item, Mark, mark_phase};
    use crate::host::Source;
    use crate::host::hooks::test_host::{agent_with, agent_with_realm, enter, limits};
    use crate::script::{ScriptRecord, vec_bytes};
    use alloc::format;
    use alloc::string::String;

    /// `engine.md`, decision 3, "Modules", item 3: the component of either kind reports its
    /// record, so a collection whose only reference to a module record is a component of the
    /// module kind keeps the record, as one of the script kind keeps a script record; and the
    /// component is as large as the script's handle it replaced.
    #[test]
    fn both_kinds_of_script_or_module_are_traced() {
        assert_eq!(core::mem::size_of::<ScriptOrModule>(), 12);
        assert_eq!(core::mem::size_of::<Option<ScriptOrModule>>(), 12);
        let mut agent = agent_with(limits());
        let heap = &mut agent.heap;
        let script = heap.scripts.allocate(ScriptRecord::for_test(), 0).unwrap();
        let module = heap.modules.allocate(ModuleRecord::for_test(), 0).unwrap();
        let unreached = heap.modules.allocate(ModuleRecord::for_test(), 0).unwrap();
        let components = [
            ScriptOrModule::script(script),
            ScriptOrModule::module(module),
        ];
        assert_eq!(components[0].script_handle(heap.key), Some(script));
        assert_eq!(components[0].module_handle(heap.key), None);
        assert_eq!(components[1].module_handle(heap.key), Some(module));
        assert_eq!(components[1].script_handle(heap.key), None);

        let mut mark = Mark::take(&mut agent.heap);
        for component in components {
            component.trace(&mut mark);
        }
        mark_phase(&agent, &mut mark).unwrap();
        assert!(mark.is_marked(Item::Script(script)));
        assert!(mark.is_marked(Item::Module(module)));
        assert!(!mark.is_marked(Item::Module(unreached)));
        assert_eq!(
            mark.calls()
                .iter()
                .filter(|call| **call == "module/mod.rs ModuleRecord::trace")
                .count(),
            1
        );
    }

    /// `engine.md`, decision 3, "Modules", item 1: a module record is charged what a script
    /// record of the same code is charged and the room of [[LoadedModules]] besides, one
    /// `Option<Handle>` per request: the bytes each record owns, read when it is freed, differ by
    /// that room for 0, 1 and 100 requests.
    #[test]
    fn a_module_record_is_charged_its_loaded_modules() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
        for requests in [0_usize, 1, 100] {
            let source: String = (0..requests)
                .map(|i| format!("import './m{i}.js';"))
                .collect();
            let made = [(); 2].map(|()| match agent.module_code(realm, Source::Utf8(&source)) {
                Ok(Ok(made)) => made,
                _ => panic!("{requests} requests did not compile"),
            });
            let [(code, copy), (script_code, script_copy)] = made;
            let module = agent.make_module_record(realm, code, copy, None).unwrap();
            let script = agent
                .make_script_record(realm, script_code, script_copy, None, false)
                .unwrap();
            let module_bytes = agent.heap.modules.free(module).unwrap();
            let script_bytes = agent.heap.scripts.free(script).unwrap();
            assert_eq!(
                module_bytes - script_bytes,
                vec_bytes::<Option<Handle>>(requests),
                "{requests} requests"
            );
        }
    }

    /// `engine.md`, decision 3, "Modules", item 3: the sizes of the types whose
    /// ScriptOrModule component changed (as on the base), of the component, of the record, of
    /// a handle, of the answer of a finish and of the link state the record holds.
    #[test]
    fn the_types_that_hold_a_script_or_module_keep_their_sizes() {
        use core::mem::size_of;
        let sizes = [
            size_of::<crate::interp::frame::Frame>(),
            size_of::<crate::object::ecmascript_function::EcmascriptFunction>(),
            size_of::<crate::env::SlotNames>(),
            size_of::<crate::env::EnvironmentRecord>(),
            size_of::<crate::object::ObjectRecord>(),
            size_of::<crate::host::jobs::Entry<crate::host::hooks::test_host::NoHooks>>(),
            size_of::<ScriptOrModule>(),
            size_of::<Option<ScriptOrModule>>(),
            size_of::<ModuleRecord>(),
            size_of::<Handle>(),
            size_of::<Option<Handle>>(),
            size_of::<crate::host::FinishError>(),
            size_of::<Result<crate::host::outcome::Outcome<()>, crate::host::FinishError>>(),
            size_of::<crate::module::link::LinkState>(),
        ];
        assert_eq!(
            sizes,
            [
                232, 96, 32, 168, 208, 160, 12, 12, 296, 12, 16, 168, 168, 80
            ]
        );
    }
}

/// The record and its link state at the sizes `story:module-linking-and-evaluation` reported.
#[cfg(test)]
mod sizes {
    /// `ModuleRecord` 296 bytes and `LinkState` 80, with the field sizes the report names:
    /// `environment` and `cycle_root` 16 each, `evaluation_error` 16, `top_level_capability` 16.
    /// The record was 192 bytes until `story:module-namespace-objects` gave it [[Namespace]] and
    /// `story:import-meta` gave `ImportMetaState` its object, each an `Option<ObjectRef>` of 16
    /// bytes (the object is the whole of `ImportMetaState`), `story:top-level-await` gave it
    /// the 56 bytes of `AsyncState`, and `story:json-modules` gave `synthetic` its value, 16
    /// bytes. `story:dynamic-import` gave it `dynamic_loaded`, 8 bytes, and took 8 from
    /// `loaded`, a boxed slice in place of a `Vec`, so it stays at 296; it gave `ScriptRecord`
    /// its [[LoadedModules]], one pointer of 8 bytes, so a script record is 80 bytes (72
    /// before) and holds nothing more until its first `import()`.
    #[test]
    fn module_record_and_link_state_keep_the_reported_sizes() {
        use core::mem::size_of;
        assert_eq!(size_of::<super::ModuleRecord>(), 296);
        assert_eq!(size_of::<crate::script::ScriptRecord>(), 80);
        assert_eq!(size_of::<super::import_meta::ImportMetaState>(), 16);
        assert_eq!(size_of::<crate::module::link::LinkState>(), 80);
        assert_eq!(size_of::<Option<crate::heap::arena::Handle>>(), 16);
        assert_eq!(size_of::<Option<crate::value::Value>>(), 16);
        assert_eq!(size_of::<Option<crate::value::ObjectRef>>(), 16);
    }
}

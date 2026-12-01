//! `import()`: EvaluateImportCall (ECMA-262 13.3.10.2,
//! `#sec-import-call-runtime-semantics-evaluation`), the referrer of its load
//! (GetActiveScriptOrModule, `#sec-getactivescriptormodule`; `#sec-HostLoadImportedModule`,
//! Note 1), the [[LoadedModules]] of a script, a module and a realm for it
//! (`#sec-FinishLoadingImportedModule`, step 1), and ContinueDynamicImport
//! (`#sec-ContinueDynamicImport`) with its closures; `docs/design/host-interface.md`, section 9,
//! HOST-55, HOST-65 and HOST-66. Created by `story:module-records-loading-and-module-runs`
//! (the payload `LoadPayload::Dynamic`); written by `story:dynamic-import`.
//!
//! The referrer. GetActiveScriptOrModule answers the ScriptOrModule component of the topmost
//! execution context that has one. A frame's component is the script or module of its code; a
//! built-in function has none and pushes no frame. Eval code and the code of a `Function`
//! constructor have script records of their own (`Compiled::dynamic`), where the draft gives
//! the eval context the running context's component (PerformEval) and a function made
//! by CreateDynamicFunction the active one when it is made (OrdinaryFunctionCreate). So such a
//! record keeps, in `Compiled::active` of its code, what GetActiveScriptOrModule answered when
//! it was made, and the walk of the frames, from the top, answers a frame's own script or module, the
//! `active` of a dynamic record, or goes on below a dynamic record whose `active` is null (a
//! function the `Function` constructor made with no script or module on the stack). The walk
//! stops at the frames below the entry of the microtask queue that runs (`host/jobs.rs`,
//! `RunningJob`): with no frame above them left, the answer is that entry's component, the
//! script or module that was active when the promise job was queued (`#sec-hostenqueuepromisejob`;
//! none for a host microtask), and outside every entry null; for null the referrer is the
//! current realm. The walk spends a step per frame it passes over; the read of the top frame,
//! which answers in every other case, is the operation's own, so making eval code or a
//! `Function` body costs no step more.
//!
//! [[LoadedModules]]. A module keeps one module per static request (`ModuleRecord::loaded`),
//! and an `import()` in it whose request is equal to a static one (ModuleRequestsEqual) uses
//! that request's place. Every other request of an `import()` is a [`LoadedEntry`] of the
//! [[LoadedModules]] of its referrer: of the realm (`RealmRecord::loaded`), of a script
//! (`ScriptRecord::loaded`) or of a module past its static requests
//! (`ModuleRecord::dynamic_loaded`). A script or module record holds a [`LoadedList`] in a box
//! made at its first such request: a script record holds one pointer for it, 8 bytes (80 in
//! all, 72 before), and nothing more until its first `import()`; a module record keeps its 296
//! bytes, its static list a boxed slice since this story (`module/mod.rs`, `sizes`). The list
//! is traced with its record, which keeps the modules of its entries alive, and freed with it,
//! its bytes given back, so a module reached only through the record's list goes when the
//! record goes, a module that reaches its own referrer again with it. EvaluateImportCall finds
//! the request's place in the referrer's list before it calls the hook, a step per entry
//! compared, or adds an empty one; the request carries the place as its index (for a module,
//! past its static requests), so a finish keeps the module there, or, for a place that holds
//! another module, is refused with `ModuleMismatch` (HOST-63) before anything changes, with no
//! search. The request roots its referrer until it is finished or dropped, so the list is
//! there for its finish.
//!
//! The promise. `! NewPromiseCapability(%Promise%)` makes a pending promise whose prototype is
//! the current realm's %Promise.prototype%, with resolving functions only the engine reaches, as
//! the loader's graph promise is made (`loading.rs`, "The promise"): the promise object alone,
//! by no call, so a script that replaced `Promise` or `Promise.prototype.then` changes nothing.
//! Its rejection is RejectPromise; its fulfilment with a namespace runs the steps of a promise
//! resolve function (`builtins/promise.rs`, `resolve_promise`), since a namespace can export
//! `then`.
//!
//! The closures. rejectedClosure, linkAndEvaluateClosure and fulfilledClosure are built-in
//! functions `BuiltinId::DynamicImport` with the slots `Slots::DynamicImport` that hold the module
//! and the promise. linkAndEvaluate makes a rejectedClosure of its own for the evaluation's
//! promise where the draft passes the one it captured; the two do the same, so no code can tell.
//! A module that a terminated evaluation left `evaluating` is neither linked nor evaluated again
//! (HOST-74): the promise stays pending.
//!
//! Walks do not nest (`loading.rs`). A finish of an `import()` made by host code a walk called
//! loads the module's graph in that walk, after the host code returns (`Agent::load_left`).

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::heap::accounting::{Charge, ChargedVec};
use crate::heap::arena::Handle;
use crate::heap::collect::{Item, Mark};
use crate::heap::string::HeapString;
use crate::host::agent::Agent;
use crate::host::host_bytes::HostBytes;
use crate::host::outcome::{Abrupt, Completion, ModuleStatus, Termination};
use crate::host::{ErrorKind, HookCx, Host, ImportAttribute, LoadParts, LoadRequest, Referrer};
use crate::interp::dispatch::Flow;
use crate::module::ScriptOrModule;
use crate::module::evaluate::evaluable;
use crate::module::link::linkable;
use crate::module::loading::{Capability, LoadPayload};
use crate::object::builtin_function::{BuiltinId, KeptRoom, Slots};
use crate::object::property::Key;
use crate::ops::objects::PropertyKind;
use crate::realm::intrinsics::Intrinsic;
use crate::script::{exact, vec_bytes};
use crate::value::{ModuleRef, ObjectRef, RealmRef, ScriptRef, StringRef, Value};

/// The step of a closure of ContinueDynamicImport (`#sec-ContinueDynamicImport`):
/// linkAndEvaluateClosure (step 6), fulfilledClosure (step 6.d) and rejectedClosure (step 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DynamicImportStep {
    LinkAndEvaluate,
    Fulfilled,
    Rejected,
}

/// A LoadedModuleRequest Record (`#sec-LoadedModuleRequest-records`) an `import()` added to
/// the [[LoadedModules]] of its referrer: the request, its attributes sorted by key, and its
/// module once a finish kept one.
pub(crate) struct LoadedEntry {
    specifier: Vec<u16>,
    attributes: Vec<ImportAttribute>,
    pub(crate) module: Option<Handle>,
    /// The bytes of `specifier` and `attributes`, given back when the entry drops.
    _charge: Charge,
}

/// The entries of one [[LoadedModules]] list.
pub(crate) type LoadedModules = ChargedVec<LoadedEntry>;

/// The [[LoadedModules]] the `import()` calls of a script, or of a module past its static
/// requests, add: made at the first such request, in a box whose bytes `_room` holds, and freed
/// with the record (the module documentation, "[[LoadedModules]]").
pub(crate) struct LoadedList {
    entries: LoadedModules,
    _room: Charge,
}

/// Report the modules of `loaded` to the collector, for the trace of the record that holds it:
/// one report per entry that holds a module.
pub(crate) fn trace_loaded(loaded: &LoadedModules, mark: &mut Mark) {
    for entry in loaded.iter() {
        if let Some(module) = entry.module {
            mark.push(Item::Module(module));
        }
    }
}

/// [`trace_loaded`] of the list of a script or module record, when it has one.
pub(crate) fn trace_loaded_list(list: Option<&LoadedList>, mark: &mut Mark) {
    if let Some(list) = list {
        trace_loaded(&list.entries, mark);
    }
}

/// Where the [[LoadedModules]] of a referrer of `import()` is kept.
#[derive(Clone, Copy)]
enum ListOf {
    Realm(Handle),
    Script(Handle),
    /// A module, with the number of its static requests: the index of its list's first entry.
    Module(Handle, usize),
}

impl ListOf {
    /// The index of the list's first entry in the requests of its referrer.
    fn base(self) -> usize {
        match self {
            ListOf::Module(_, base) => base,
            ListOf::Realm(_) | ListOf::Script(_) => 0,
        }
    }
}

/// The ModuleRequest Record of an `import()`, its bytes charged.
struct ImportRequest {
    specifier: Vec<u16>,
    attributes: Vec<ImportAttribute>,
    charge: HostBytes,
}

impl<H: Host> Agent<H> {
    /// `ImportCall { options }`: EvaluateImportCall of the specifier and, with `options`, the
    /// options on the stack; the promise pushed.
    #[inline(never)]
    pub(crate) fn import_call_instruction(&mut self, options: bool) -> Completion<Flow> {
        let options = if options {
            self.pop_value()?
        } else {
            Value::Undefined
        };
        let specifier = self.pop_value()?;
        let mark = self.keep(specifier);
        self.keep(options);
        let pushed = self
            .evaluate_import_call(specifier, options)
            .and_then(|promise| self.push_value(Value::Object(promise)));
        self.release(mark);
        pushed.map(|()| Flow::Next)
    }

    /// EvaluateImportCall (`#sec-import-call-runtime-semantics-evaluation`) from step 7, the
    /// specifier and the options evaluated: every error of reading them rejects the promise,
    /// which is answered.
    fn evaluate_import_call(&mut self, specifier: Value, options: Value) -> Completion<ObjectRef> {
        // 1. Let referrer be GetActiveScriptOrModule(). 2. If referrer is null, set referrer to
        // the current Realm Record. Read here: the evaluation of the arguments does not change
        // the running context.
        let key = self.heap.key;
        let referrer = match self.active_script_or_module()? {
            Some(active) => match (active.script_handle(key), active.module_handle(key)) {
                (Some(handle), _) => Referrer::Script(ScriptRef { handle }),
                (None, Some(handle)) => Referrer::Module(ModuleRef { handle }),
                (None, None) => return Err(self.fault()),
            },
            None => Referrer::Realm(RealmRef {
                handle: self.current_realm()?,
            }),
        };
        // 7. Let promiseCapability be ! NewPromiseCapability(%Promise%) (the module
        // documentation, "The promise").
        let prototype = self.current_intrinsic(Intrinsic::PromisePrototype)?;
        let promise = self.new_promise_object(prototype)?;
        let mark = self.keep(Value::Object(promise));
        let answer = match self.import_request(specifier, options) {
            Ok(Ok(request)) => self.import_load(referrer, request, promise),
            // IfAbruptRejectPromise, and the rejections with a new TypeError.
            Ok(Err(reason)) => self.reject_promise(promise, reason),
            Err(Abrupt::Throw(reason)) => {
                // The throw is caught here, as a `catch` catches one.
                self.end_throw_site();
                self.reject_promise(promise, reason)
            }
            Err(abrupt) => Err(abrupt),
        };
        self.release(mark);
        answer.map(|()| promise)
    }

    /// GetActiveScriptOrModule (`#sec-getactivescriptormodule`), over the frames from the top
    /// down to those below the running entry of the queue, then that entry's component (the
    /// module documentation, "The referrer"): the top frame's read is the operation's own,
    /// and each frame passed over to read the next spends a step. Also what a script record of
    /// eval code or of a `Function` constructor keeps when it is made, and what a promise job
    /// keeps when it is queued.
    pub(crate) fn active_script_or_module(&mut self) -> Completion<Option<ScriptOrModule>> {
        let key = self.heap.key;
        let floor = self.running_job.map_or(0, |job| job.floor);
        let mut depth = self.interp.frames.len();
        while depth > floor {
            if depth < self.interp.frames.len() {
                self.charge_steps(1)?;
            }
            depth -= 1;
            let Some(component) = self.interp.frames.get(depth).map(|frame| frame.script) else {
                return Err(self.fault());
            };
            let Some(script) = component.script_handle(key) else {
                return Ok(Some(component));
            };
            let Ok(record) = self.heap.scripts.get(script) else {
                return Err(self.fault());
            };
            let Some(compiled) = record.compiled.as_ref() else {
                return Ok(Some(component));
            };
            if !compiled.dynamic {
                return Ok(Some(component));
            }
            if let Some(active) = compiled.active.get() {
                return Ok(Some(active));
            }
        }
        Ok(self.running_job.and_then(|job| job.script))
    }

    /// The new TypeError of a rejection of EvaluateImportCall, of the current realm.
    fn import_type_error(&mut self, message: &str) -> Completion<Result<ImportRequest, Value>> {
        let realm = self.current_realm()?;
        let error = self.new_error_in(realm, ErrorKind::TypeError, message)?;
        Ok(Err(Value::Object(error)))
    }

    /// Steps 8 to 13 of EvaluateImportCall: the specifier's ToString, then the options read
    /// (steps 10 and 11), the attributes checked (step 12) and sorted (step 13); `Err` holds
    /// the reason of a rejection, a `Throw` is one too.
    fn import_request(
        &mut self,
        specifier: Value,
        options: Value,
    ) -> Completion<Result<ImportRequest, Value>> {
        // 8. Let specifierString be Completion(ToString(specifier)). 9. IfAbruptRejectPromise.
        let specifier = self.to_string(specifier)?;
        self.with_kept_room(|agent, room| {
            agent.keep(Value::String(specifier));
            agent.import_request_in(specifier, options, room)
        })
    }

    /// Steps 10 to 13 of EvaluateImportCall for `specifier`, kept, with what the reads keep in
    /// `room`.
    fn import_request_in(
        &mut self,
        specifier: StringRef,
        options: Value,
        room: &mut KeptRoom,
    ) -> Completion<Result<ImportRequest, Value>> {
        // 10. Let attrs be a new empty List. 11. If options is not undefined, then
        if options == Value::Undefined {
            return self.copy_request(specifier, &[]);
        }
        // a. If options is not an Object, reject with a new TypeError.
        let Value::Object(options) = options else {
            return self.import_type_error("the options of import() are not an object");
        };
        // b. Let attrsObj be Completion(Get(options, "with")). c. IfAbruptRejectPromise.
        let with = self.name_key("with")?;
        let attributes = self.get(options, with)?;
        // d. If attrsObj is not undefined, then
        if attributes == Value::Undefined {
            return self.copy_request(specifier, &[]);
        }
        // i. If attrsObj is not an Object, reject with a new TypeError.
        let Value::Object(attributes) = attributes else {
            return self.import_type_error("the with option of import() is not an object");
        };
        self.keep(Value::Object(attributes));
        // ii. Let entries be Completion(EnumerableOwnProperties(attrsObj, key+value)).
        // iii. IfAbruptRejectPromise. The entries stay kept in `room`.
        let (entries, bytes) =
            self.enumerable_own_properties(attributes, PropertyKind::KeyValue, room)?;
        let answer = self.copy_request(specifier, &entries);
        self.heap.accounting.credit(bytes);
        answer
    }

    /// The key and the value of the entry `entry` of EnumerableOwnProperties of kind
    /// key+value, an Array the engine made: `! Get(entry, "0")` and `! Get(entry, "1")`.
    fn attribute_entry(&mut self, entry: Value) -> Completion<(Value, Value)> {
        let Value::Object(entry) = entry else {
            return Err(self.fault());
        };
        let key = self.get(entry, Key::Index(0))?;
        let value = self.get(entry, Key::Index(1))?;
        Ok((key, value))
    }

    /// Whether the String `string` is `name`, read without a copy.
    fn string_is(&mut self, string: StringRef, name: &str) -> Completion<bool> {
        match self.heap.strings.get(string.handle) {
            Ok(HeapString::Latin1(bytes)) => Ok(bytes
                .iter()
                .map(|&byte| u16::from(byte))
                .eq(name.encode_utf16())),
            Ok(HeapString::Utf16(units)) => Ok(units.iter().copied().eq(name.encode_utf16())),
            Err(_) => Err(self.fault()),
        }
    }

    /// Steps 11.d.iv to 13 of EvaluateImportCall over `entries`: each value a String (step
    /// 11.d.iv.3), every key supported (AllImportAttributesSupported,
    /// `#sec-AllImportAttributesSupported`, step 12), a step per entry and per key compared;
    /// then the request copied, a step per code unit and its bytes charged before the copies,
    /// and the attributes sorted by key (step 13), a step per pair of attributes.
    fn copy_request(
        &mut self,
        specifier: StringRef,
        entries: &[Value],
    ) -> Completion<Result<ImportRequest, Value>> {
        for &entry in entries {
            self.charge_steps(1)?;
            // 1. Let key be ! Get(entry, "0"). 2. Let value be ! Get(entry, "1").
            let (_, value) = self.attribute_entry(entry)?;
            // 3. If key is a String (always: the keys of EnumerableOwnProperties), then
            // a. If value is not a String, reject with a new TypeError.
            if !matches!(value, Value::String(_)) {
                return self.import_type_error("an import attribute value is not a string");
            }
        }
        let mut units = self.string_length(specifier)?;
        for &entry in entries {
            self.charge_steps(1)?;
            let (Value::String(key), Value::String(value)) = self.attribute_entry(entry)? else {
                return Err(self.fault());
            };
            let mut supported = false;
            for name in H::SUPPORTED_IMPORT_ATTRIBUTES {
                self.charge_steps(1)?;
                if self.string_is(key, name)? {
                    supported = true;
                    break;
                }
            }
            // 12. If AllImportAttributesSupported(attrs) is false, reject with a new TypeError.
            if !supported {
                return self.import_type_error("an import attribute key is not supported");
            }
            units = units
                .saturating_add(self.string_length(key)?)
                .saturating_add(self.string_length(value)?);
        }
        self.charge_steps(u64::try_from(units).unwrap_or(u64::MAX))?;
        let bytes =
            vec_bytes::<u16>(units).saturating_add(vec_bytes::<ImportAttribute>(entries.len()));
        let charge = self.scoped_charge_host_bytes(bytes)?;
        let specifier = self.string_copy(specifier)?;
        let Some(mut attributes) = exact(entries.len()) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        for &entry in entries {
            let (Value::String(key), Value::String(value)) = self.attribute_entry(entry)? else {
                return Err(self.fault());
            };
            attributes.push(ImportAttribute {
                key: self.string_copy(key)?,
                value: self.string_copy(value)?,
            });
        }
        // 13. Sort attrs by [[Key]] as sequences of code units. Every key is supported and an
        // own key is listed once, so the host's list bounds the pairs compared.
        let count = u64::try_from(attributes.len()).unwrap_or(u64::MAX);
        self.charge_steps(count.saturating_mul(count))?;
        attributes.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        Ok(Ok(ImportRequest {
            specifier,
            attributes,
            charge,
        }))
    }

    /// The code units of `string`, whose step and bytes the caller charged.
    fn string_copy(&mut self, string: StringRef) -> Completion<Vec<u16>> {
        match self.heap.strings.get(string.handle) {
            Ok(string) => Ok(string.to_utf16()),
            Err(_) => Err(self.fault()),
        }
    }

    /// Step 14 of EvaluateImportCall: HostLoadImportedModule(referrer, moduleRequest, empty,
    /// promiseCapability) (`#sec-HostLoadImportedModule`): the request, which roots its
    /// referrer and the promise and carries the place [[LoadedModules]] keeps for it, handed to
    /// the hook after one step; the hook may finish it inside (HOST-59).
    fn import_load(
        &mut self,
        referrer: Referrer,
        request: ImportRequest,
        promise: ObjectRef,
    ) -> Completion<()> {
        let index = self.loaded_index(referrer, &request.specifier, &request.attributes)?;
        self.charge_steps(1)?;
        let referrer_root = match referrer {
            Referrer::Script(script) => self.heap.roots.add_script(script.handle),
            Referrer::Module(module) => self.heap.roots.add_module(module.handle),
            Referrer::Realm(realm) => self.heap.roots.add_realm(realm.handle),
        };
        let capability = Capability {
            promise: self.heap.roots.add(Value::Object(promise)),
        };
        let load = LoadRequest::new(LoadParts {
            key: self.heap.key,
            referrer,
            referrer_root,
            index,
            specifier: request.specifier,
            attributes: request.attributes,
            host_defined: None,
            payload: LoadPayload::Dynamic(capability),
            charge: request.charge,
        });
        let start = self.scope.len();
        H::host_load_imported_module(&mut HookCx { agent: self }, load);
        self.scope.truncate(start);
        self.running()?;
        self.check_interrupt()
    }

    /// The place of the request (`specifier`, `attributes`) in the [[LoadedModules]] of
    /// `referrer` (the module documentation, "[[LoadedModules]]"), added empty when it has
    /// none.
    fn loaded_index(
        &mut self,
        referrer: Referrer,
        specifier: &[u16],
        attributes: &[ImportAttribute],
    ) -> Completion<u32> {
        if let Referrer::Module(module) = referrer
            && let Some(index) = self.static_request(module.handle, specifier, attributes)?
        {
            return Ok(index);
        }
        let Some(list) = self.list_of(referrer) else {
            return Err(self.fault());
        };
        let place = self.entry_place(list, specifier, attributes)?;
        match u32::try_from(list.base().saturating_add(place)) {
            Ok(index) => Ok(index),
            Err(_) => Err(self.fault()),
        }
    }

    /// Where the [[LoadedModules]] of `referrer` is kept (the module documentation,
    /// "[[LoadedModules]]"); `None` for a record that is gone.
    fn list_of(&self, referrer: Referrer) -> Option<ListOf> {
        match referrer {
            Referrer::Realm(realm) => {
                self.heap.realms.get(realm.handle).ok()?;
                Some(ListOf::Realm(realm.handle))
            }
            Referrer::Script(script) => {
                self.heap.scripts.get(script.handle).ok()?;
                Some(ListOf::Script(script.handle))
            }
            Referrer::Module(module) => {
                let record = self.heap.modules.get(module.handle).ok()?;
                Some(ListOf::Module(module.handle, record.loaded.len()))
            }
        }
    }

    /// The entries of the list `list`; `None` when its record is gone or, for a script or a
    /// module, holds no list yet.
    fn entries_of(&self, list: ListOf) -> Option<&LoadedModules> {
        match list {
            ListOf::Realm(realm) => Some(&self.heap.realms.get(realm).ok()?.loaded),
            ListOf::Script(script) => self
                .heap
                .scripts
                .get(script)
                .ok()?
                .loaded
                .as_deref()
                .map(|list| &list.entries),
            ListOf::Module(module, _) => self
                .heap
                .modules
                .get(module)
                .ok()?
                .dynamic_loaded
                .as_deref()
                .map(|list| &list.entries),
        }
    }

    /// [`Agent::entries_of`], to change.
    fn entries_of_mut(&mut self, list: ListOf) -> Option<&mut LoadedModules> {
        match list {
            ListOf::Realm(realm) => Some(&mut self.heap.realms.get_mut(realm).ok()?.loaded),
            ListOf::Script(_) | ListOf::Module(..) => self
                .list_slot(list)?
                .as_deref_mut()
                .map(|list| &mut list.entries),
        }
    }

    /// The box of the list of a script or module record; `None` for the realm's list and for a
    /// record that is gone.
    fn list_slot(&mut self, list: ListOf) -> Option<&mut Option<Box<LoadedList>>> {
        match list {
            ListOf::Realm(_) => None,
            ListOf::Script(script) => Some(&mut self.heap.scripts.get_mut(script).ok()?.loaded),
            ListOf::Module(module, _) => {
                Some(&mut self.heap.modules.get_mut(module).ok()?.dynamic_loaded)
            }
        }
    }

    /// The index of the static request of `module` that is equal to (`specifier`,
    /// `attributes`) by ModuleRequestsEqual (`#sec-ModuleRequestsEqual`), whose attributes are
    /// compared in any order; a step per request and per attribute compared.
    fn static_request(
        &mut self,
        module: Handle,
        specifier: &[u16],
        attributes: &[ImportAttribute],
    ) -> Completion<Option<u32>> {
        let compiled = match self.heap.modules.get(module) {
            Ok(record) => record.compiled.clone(),
            Err(_) => return Err(self.fault()),
        };
        let Some(compiled) = compiled else {
            return Ok(None);
        };
        let Some(code) = compiled.code.module.as_ref() else {
            return Ok(None);
        };
        let strings = &compiled.code.strings;
        let text = |index: u32| strings.get(usize::try_from(index).unwrap_or(usize::MAX));
        for (index, request) in code.requests.iter().enumerate() {
            self.charge_steps(1)?;
            if text(request.specifier).map(Vec::as_slice) != Some(specifier)
                || request.attributes.len() != attributes.len()
            {
                continue;
            }
            self.charge_steps(u64::try_from(attributes.len()).unwrap_or(u64::MAX))?;
            let same = attributes.iter().all(|attribute| {
                request.attributes.iter().any(|&(key, value)| {
                    text(key).map(Vec::as_slice) == Some(attribute.key.as_slice())
                        && text(value).map(Vec::as_slice) == Some(attribute.value.as_slice())
                })
            });
            if same {
                return match u32::try_from(index) {
                    Ok(index) => Ok(Some(index)),
                    Err(_) => Err(self.fault()),
                };
            }
        }
        Ok(None)
    }

    /// The index in the list `list` of the entry of (`specifier`, `attributes`), a step per
    /// entry compared, or of a new empty one, its room and its copies charged first. The list
    /// is taken out of its record while it is searched and put back; a script or module record
    /// with no list yet gets one, its box charged first.
    fn entry_place(
        &mut self,
        list: ListOf,
        specifier: &[u16],
        attributes: &[ImportAttribute],
    ) -> Completion<usize> {
        if let ListOf::Realm(realm) = list {
            let Some(mut entries) = self
                .heap
                .realms
                .get_mut(realm)
                .ok()
                .map(|record| core::mem::take(&mut record.loaded))
            else {
                return Err(self.fault());
            };
            let placed = self.place_in(&mut entries, specifier, attributes);
            if let Ok(record) = self.heap.realms.get_mut(realm) {
                record.loaded = entries;
            }
            return placed;
        }
        let Some(taken) = self.list_slot(list).map(Option::take) else {
            return Err(self.fault());
        };
        let mut boxed = match taken {
            Some(boxed) => boxed,
            None => {
                let bytes = u64::try_from(size_of::<LoadedList>()).unwrap_or(u64::MAX);
                let Ok(room) = self.heap.accounting.hold(bytes) else {
                    return Err(self.terminate(Termination::MemoryBudget));
                };
                Box::new(LoadedList {
                    entries: LoadedModules::new(),
                    _room: room,
                })
            }
        };
        let placed = self.place_in(&mut boxed.entries, specifier, attributes);
        if let Some(slot) = self.list_slot(list) {
            *slot = Some(boxed);
        }
        placed
    }

    /// [`Agent::entry_place`] over the entries `list`, taken out of their record.
    fn place_in(
        &mut self,
        list: &mut LoadedModules,
        specifier: &[u16],
        attributes: &[ImportAttribute],
    ) -> Completion<usize> {
        self.charge_steps(u64::try_from(list.len()).unwrap_or(u64::MAX))?;
        let found = list.iter().position(|entry| {
            entry.specifier.as_slice() == specifier && entry.attributes.as_slice() == attributes
        });
        if let Some(place) = found {
            return Ok(place);
        }
        let mut bytes =
            vec_bytes::<u16>(specifier.len())
                .saturating_add(vec_bytes::<ImportAttribute>(attributes.len()));
        for attribute in attributes {
            bytes = bytes
                .saturating_add(vec_bytes::<u16>(attribute.key.len()))
                .saturating_add(vec_bytes::<u16>(attribute.value.len()));
        }
        let Ok(charge) = self.heap.accounting.hold(bytes) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        self.reserve_vec(list, 1)?;
        let Some(mut copied) = exact(specifier.len()) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        copied.extend_from_slice(specifier);
        let Some(mut copied_attributes) = exact(attributes.len()) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        copied_attributes.extend(attributes.iter().cloned());
        let place = list.len();
        let pushed = list.push(LoadedEntry {
            specifier: copied,
            attributes: copied_attributes,
            module: None,
            _charge: charge,
        });
        match pushed {
            Ok(()) => Ok(place),
            Err(_) => Err(self.fault()),
        }
    }

    /// The module the [[LoadedModules]] of `referrer` keeps at the place `index` of a request:
    /// `Some(None)` for an empty place, `None` for no place (the module documentation,
    /// "[[LoadedModules]]"). A read, for the check of a finish before anything changes.
    pub(crate) fn loaded_at(&self, referrer: Referrer, index: u32) -> Option<Option<Handle>> {
        let index = usize::try_from(index).ok()?;
        if let Referrer::Module(module) = referrer
            && let Some(&kept) = self.heap.modules.get(module.handle).ok()?.loaded.get(index)
        {
            return Some(kept);
        }
        let list = self.list_of(referrer)?;
        let entry = self
            .entries_of(list)?
            .get(index.checked_sub(list.base())?)?;
        Some(entry.module)
    }

    /// FinishLoadingImportedModule, step 1.b (`#sec-FinishLoadingImportedModule`): keep
    /// `module` at the place `index` of the [[LoadedModules]] of `referrer` when it is empty
    /// (a place that holds a module holds this one: the caller refused any other); `false` for
    /// no place.
    pub(crate) fn keep_loaded(&mut self, referrer: Referrer, index: u32, module: Handle) -> bool {
        match self.loaded_at(referrer, index) {
            None => return false,
            Some(Some(_)) => return true,
            Some(None) => {}
        }
        let (Ok(index), Some(list)) = (usize::try_from(index), self.list_of(referrer)) else {
            return false;
        };
        let slot = match (referrer, index.checked_sub(list.base())) {
            (Referrer::Module(referrer), None) => self
                .heap
                .modules
                .get_mut(referrer.handle)
                .ok()
                .and_then(|record| record.loaded.get_mut(index)),
            (_, Some(place)) => self
                .entries_of_mut(list)
                .and_then(|entries| entries.get_mut(place))
                .map(|entry| &mut entry.module),
            (_, None) => None,
        };
        match slot {
            Some(slot) => {
                *slot = Some(module);
                true
            }
            None => false,
        }
    }

    /// ContinueDynamicImport (`#sec-ContinueDynamicImport`) of the `import()` whose
    /// capability is `capability` with `result`: a thrown value rejects the promise; a module
    /// is loaded (LoadRequestedModules, in the walk below when host code a walk called made
    /// the finish), and the load's promise gets linkAndEvaluate and rejectedClosure.
    pub(crate) fn continue_dynamic_import(
        &mut self,
        capability: Capability,
        result: Result<Handle, Value>,
    ) -> Completion<()> {
        let promise = match self.heap.roots.get(&capability.promise) {
            Ok(Value::Object(promise)) => promise,
            _ => return Err(self.fault()),
        };
        // 1. If moduleCompletion is an abrupt completion, then perform
        // ! Call(promiseCapability.[[Reject]], undefined, « moduleCompletion.[[Value]] »): no
        // code but the engine reaches the reject function, which was not called before, so its
        // steps are RejectPromise.
        let module = match result {
            Ok(module) => module,
            Err(reason) => return self.reject_promise(promise, reason),
        };
        // The module stays rooted until the closures hold it.
        let _module = self.heap.roots.add_module(module);
        // 2. Let module be moduleCompletion.[[Value]]. 3. Let loadPromise be
        // module.LoadRequestedModules().
        let Value::Object(load_promise) = self.load_requested_left(module)? else {
            return Err(self.fault());
        };
        let realm = self.current_realm()?;
        let mark = self.keep(Value::Object(load_promise));
        // 4, 5. onRejected. 6, 7. linkAndEvaluate. 8. PerformPromiseThen(loadPromise,
        // linkAndEvaluate, onRejected).
        let made = self.dynamic_import_reactions(
            load_promise,
            (module, promise),
            DynamicImportStep::LinkAndEvaluate,
            realm,
        );
        self.release(mark);
        drop(capability);
        made
    }

    /// PerformPromiseThen(`awaited`, onFulfilled, onRejected) with no result capability, where
    /// onFulfilled is the closure of `step` and onRejected a rejectedClosure, each
    /// CreateBuiltinFunction(closure, length, "", « ») of `realm` with the slots that hold the
    /// module and the promise of `held`.
    fn dynamic_import_reactions(
        &mut self,
        awaited: ObjectRef,
        (module, promise): (Handle, ObjectRef),
        step: DynamicImportStep,
        realm: Handle,
    ) -> Completion<()> {
        let on_rejected = self.create_builtin_closure(
            BuiltinId::DynamicImport(DynamicImportStep::Rejected),
            Slots::DynamicImport { module, promise },
            1,
            realm,
        )?;
        let mark = self.keep(Value::Object(on_rejected));
        let made = self
            .create_builtin_closure(
                BuiltinId::DynamicImport(step),
                Slots::DynamicImport { module, promise },
                0,
                realm,
            )
            .and_then(|on_fulfilled| {
                self.keep(Value::Object(on_fulfilled));
                self.perform_promise_then(
                    awaited,
                    Value::Object(on_fulfilled),
                    Value::Object(on_rejected),
                    None,
                )
            });
        self.release(mark);
        made.map(drop)
    }

    /// The behaviour of the closures of ContinueDynamicImport, the function `function` called
    /// with `args`, by `step`: undefined.
    pub(crate) fn dynamic_import_function(
        &mut self,
        step: DynamicImportStep,
        function: ObjectRef,
        args: &[Value],
    ) -> Completion<Value> {
        let (module, promise) = match self.closure_slots(function)? {
            Slots::DynamicImport { module, promise } => (*module, *promise),
            Slots::Resolving { .. }
            | Slots::Executor { .. }
            | Slots::Await { .. }
            | Slots::AsyncFromSync(_)
            | Slots::Revocable { .. }
            | Slots::AsyncModule { .. } => return Err(self.fault()),
        };
        match step {
            DynamicImportStep::LinkAndEvaluate => self.link_and_evaluate(module, promise)?,
            DynamicImportStep::Fulfilled => {
                // 6.d.i. Let namespace be GetModuleNamespace(module). ii. Perform
                // ! Call(promiseCapability.[[Resolve]], undefined, « namespace »): the steps of
                // the resolve function, which was not called before.
                let namespace = self.get_module_namespace(module)?;
                self.resolve_promise(promise, Value::Object(namespace))?;
            }
            DynamicImportStep::Rejected => {
                // 4.a. Perform ! Call(promiseCapability.[[Reject]], undefined, « reason »).
                let reason = args.first().copied().unwrap_or(Value::Undefined);
                self.reject_promise(promise, reason)?;
            }
        }
        Ok(Value::Undefined)
    }

    /// linkAndEvaluateClosure (`#sec-ContinueDynamicImport`, step 6) for `module` and the
    /// promise `promise`: Link, whose throw rejects; then Evaluate, whose promise gets
    /// fulfilledClosure and a rejectedClosure. A module a terminated evaluation left, or one
    /// whose graph reaches one, leaves the promise pending (HOST-74).
    fn link_and_evaluate(&mut self, module: Handle, promise: ObjectRef) -> Completion<()> {
        let (status, terminated) = match self.heap.modules.get(module) {
            Ok(record) => (record.status, record.link.module_terminated),
            Err(_) => return Err(self.fault()),
        };
        if status == ModuleStatus::Evaluating && terminated {
            return Ok(());
        }
        if linkable(status).is_err() {
            return Err(self.fault());
        }
        // 6.a. Let link be Completion(module.Link()). b. If link is an abrupt completion,
        // perform ! Call(promiseCapability.[[Reject]], undefined, « link.[[Value]] »).
        match self.link_module(module) {
            Ok(()) => {}
            Err(Abrupt::Throw(reason)) => return self.reject_promise(promise, reason),
            Err(abrupt) => return Err(abrupt),
        }
        let (status, terminated) = match self.heap.modules.get(module) {
            Ok(record) => (record.status, record.link.module_terminated),
            Err(_) => return Err(self.fault()),
        };
        if evaluable(status, terminated).is_err() {
            return Err(self.fault());
        }
        if self.reaches_terminated(module)? {
            return Ok(());
        }
        // 6.c. Let evaluatePromise be module.Evaluate().
        let Value::Object(evaluated) = self.evaluate_module_guarded(module)? else {
            return Err(self.fault());
        };
        // 6.d to 6.f. fulfilledClosure, onFulfilled, PerformPromiseThen(evaluatePromise,
        // onFulfilled, onRejected).
        let realm = self.current_realm()?;
        let mark = self.keep(Value::Object(evaluated));
        let made = self.dynamic_import_reactions(
            evaluated,
            (module, promise),
            DynamicImportStep::Fulfilled,
            realm,
        );
        self.release(mark);
        made
    }
}

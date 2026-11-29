//! The `import.meta` object of a module record (`#sec-meta-properties`, [[ImportMeta]] of
//! Table 46) and the evaluation of ImportMeta (ECMA-262 13.3.12.1,
//! `#sec-meta-properties-runtime-semantics-evaluation`; `docs/design/host-interface.md`,
//! section 9, HOST-68 and HOST-224). Created empty by
//! `story:module-records-loading-and-module-runs`; filled by `story:import-meta`.
//!
//! The instruction `ImportMeta` reads the running frame's ScriptOrModule component, which is
//! the module: the grammar admits `import.meta` in module code only (an early error in a
//! Script, in eval code and in the code of the `Function` constructors), and a function made
//! in a module keeps the module as its component, so its frame, an arrow's, a class field
//! initializer's and a job's carry it too. The first evaluation in a module makes the object
//! and keeps it in the record's [`ImportMetaState`] for the record's life; every later one
//! answers it.
//!
//! The hooks. The object is made first (step 4.a, OrdinaryObjectCreate(null), charged as every
//! object is) and kept on the agent's kept stack while the hooks run. One step is charged before
//! `host_get_import_meta_properties` is called and one before `host_finalize_import_meta`, as
//! every hook call is (HOST-211's rule), and one before each property is defined, the loop over
//! the hook's list. Each hook runs in a `HookCx`, which runs no code, evaluates nothing and is no
//! safe point, so no `import.meta` is evaluated and no collection runs while a hook runs; the
//! values a hook hands out leave the scope when it returns. A terminated run ignores what the
//! hook answered (decision 10). Of the `Ok` list every key and every value is checked before
//! any property is defined: a handle that reaches no record, stale or of another agent, faults
//! the agent (decision 6, HOST-224). A `Throw` is the evaluation's throw, its value checked
//! likewise (the draft's HostGetImportMetaProperties answers a List; the hook's `Completion` is
//! taken as the `?` of a call); then no object is kept, and the next evaluation in the module
//! calls the hook again. A termination the hook answered ends the run. A termination known when
//! either hook returns (a budget it went over, a fault, an interrupt requested inside it, read
//! after it as after every hook) ends the evaluation before step 4.e, so the module keeps no
//! object and the next evaluation calls both hooks again. Each property is defined
//! by CreateDataProperty, whose bytes the property list charges; on the new extensible object
//! it never refuses (the draft's `!`), so a refusal is a broken invariant.

use crate::heap::arena::Handle;
use crate::heap::collect::Mark;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{HookCx, Host};
use crate::interp::dispatch::Flow;
use crate::object::ordinary::OrdinaryData;
use crate::value::{ModuleRef, ObjectRef, PropertyKey, Value};

/// The `import.meta` state of one module record: [[ImportMeta]], the object once the first
/// evaluation of `import.meta` in the module made it, `None` (the draft's ~empty~) before.
#[derive(Default)]
pub(crate) struct ImportMetaState {
    object: Option<ObjectRef>,
}

impl ImportMetaState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: the object.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        if let Some(object) = self.object {
            mark.object(object);
        }
    }
}

/// The value a host's key holds.
fn key_handle(key: PropertyKey) -> Value {
    match key {
        PropertyKey::String(string) => Value::String(string),
        PropertyKey::Symbol(symbol) => Value::Symbol(symbol),
    }
}

impl<H: Host> Agent<H> {
    /// `ImportMeta`: the `import.meta` object of the running frame's module, pushed.
    #[inline(never)]
    pub(crate) fn import_meta_instruction(&mut self) -> Completion<Flow> {
        let object = self.import_meta()?;
        self.push_value(Value::Object(object))?;
        Ok(Flow::Next)
    }

    /// ImportMeta : `import . meta` (`#sec-meta-properties-runtime-semantics-evaluation`).
    fn import_meta(&mut self) -> Completion<ObjectRef> {
        // 1. Let module be GetActiveScriptOrModule().
        let key = self.heap.key;
        let script = self.top_frame()?.script;
        // 2. Assert: module is a Source Text Module Record.
        let Some(module) = script.module_handle(key) else {
            return Err(self.fault());
        };
        // 3. Let importMeta be module.[[ImportMeta]].
        let kept = match self.heap.modules.get(module) {
            Ok(record) => record.import_meta.object,
            Err(_) => return Err(self.fault()),
        };
        // 5. Else, Assert: importMeta is an Object. Return importMeta.
        if let Some(object) = kept {
            return Ok(object);
        }
        // 4. If importMeta is empty, then
        //   a. Set importMeta to OrdinaryObjectCreate(null).
        let object = self.ordinary_object_create(None, OrdinaryData::Plain)?;
        let mark = self.keep(Value::Object(object));
        let made = self.import_meta_hooks(module, object);
        self.release(mark);
        made?;
        //   e. Set module.[[ImportMeta]] to importMeta.
        match self.heap.modules.get_mut(module) {
            Ok(record) => record.import_meta.object = Some(object),
            Err(_) => return Err(self.fault()),
        }
        //   f. Return importMeta.
        Ok(object)
    }

    /// Steps 4.b to 4.d of ImportMeta's evaluation for `module` and its new object `object`
    /// (the module documentation, "The hooks").
    fn import_meta_hooks(&mut self, module: Handle, object: ObjectRef) -> Completion<()> {
        //   b. Let importMetaValues be HostGetImportMetaProperties(module).
        self.charge_steps(1)?;
        let start = self.scope.len();
        let answer = H::host_get_import_meta_properties(
            &mut HookCx { agent: self },
            ModuleRef { handle: module },
        );
        self.scope.truncate(start);
        self.running()?;
        let answer = match answer {
            Ok(properties) => Ok(properties),
            Err(Abrupt::Throw(value)) => {
                if self.heap.check_value(value).is_err() {
                    return Err(self.fault());
                }
                Err(Abrupt::Throw(value))
            }
            Err(Abrupt::Terminated(termination)) => return Err(self.terminate(termination)),
        };
        self.check_interrupt()?;
        let properties = answer?;
        for &(key, value) in &properties {
            if self.heap.check_value(key_handle(key)).is_err()
                || self.heap.check_value(value).is_err()
            {
                return Err(self.fault());
            }
        }
        //   c. For each Record { [[Key]], [[Value]] } p of importMetaValues, do
        //     i. Perform ! CreateDataPropertyOrThrow(importMeta, p.[[Key]], p.[[Value]]).
        for &(key, value) in &properties {
            self.charge_steps(1)?;
            let key = self.key_of(key)?;
            if !self.create_data_property(object, key, value)? {
                return Err(self.fault());
            }
        }
        //   d. Perform HostFinalizeImportMeta(importMeta, module).
        self.charge_steps(1)?;
        let start = self.scope.len();
        H::host_finalize_import_meta(
            &mut HookCx { agent: self },
            object,
            ModuleRef { handle: module },
        );
        self.scope.truncate(start);
        self.running()?;
        self.check_interrupt()
    }
}

//! The FinalizationRegistry objects (ECMA-262 26.2, `#sec-finalization-registry-objects`),
//! written by `story:finalization-registry-and-cleanup-jobs`: `%FinalizationRegistry%`
//! (`FinalizationRegistry ( cleanupCallback )`, `#sec-finalization-registry-cleanup-callback`) and
//! `%FinalizationRegistry.prototype%`
//! (`#sec-properties-of-the-finalization-registry-prototype-object`) with `constructor`,
//! `register`, `unregister` and `[%Symbol.toStringTag%]`. A target and an unregister token are
//! objects or Symbols that CanBeHeldWeakly (`#sec-canbeheldweakly`); [[Cells]] is the list of
//! `object/finalization_registry.rs`.

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FinalizationRegistryBuiltin {
    /// `FinalizationRegistry ( cleanupCallback )` (26.2.1.1).
    Constructor,
    /// `FinalizationRegistry.prototype.register ( target, heldValue [ , unregisterToken ] )`
    /// (26.2.3.2).
    Register,
    /// `FinalizationRegistry.prototype.unregister ( unregisterToken )` (26.2.3.3).
    Unregister,
}

impl<H: Host> Agent<H> {
    /// `%FinalizationRegistry%` and `%FinalizationRegistry.prototype%` of the realm being made.
    pub(crate) fn create_finalization_registry_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // 26.2.3: "is an ordinary object", whose [[Prototype]] is %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 26.2.2: "length" 1 (26.2.1.1 has one parameter); its "prototype" (26.2.2.1) and the
        // prototype's "constructor" (26.2.3.1) come first in the order of the clauses.
        let constructor = self.create_builtin_constructor(
            making,
            "FinalizationRegistry",
            1,
            BuiltinId::FinalizationRegistry(FinalizationRegistryBuiltin::Constructor),
            prototype,
        )?;
        for (name, length, id) in [
            ("register", 2, FinalizationRegistryBuiltin::Register),
            ("unregister", 1, FinalizationRegistryBuiltin::Unregister),
        ] {
            self.define_builtin_method(
                making,
                prototype,
                name,
                length,
                BuiltinId::FinalizationRegistry(id),
            )?;
        }
        // 26.2.3.4: "FinalizationRegistry", { [[Writable]]: false, [[Enumerable]]: false,
        // [[Configurable]]: true }.
        self.define_to_string_tag(making, prototype, "FinalizationRegistry")?;
        Ok((constructor, prototype))
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_finalization_registry_builtin(
        &mut self,
        id: FinalizationRegistryBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            FinalizationRegistryBuiltin::Constructor => {
                self.finalization_registry_constructor(argument(args, 0), new_target)
            }
            FinalizationRegistryBuiltin::Register => self.finalization_registry_register_builtin(
                this,
                argument(args, 0),
                argument(args, 1),
                argument(args, 2),
            ),
            FinalizationRegistryBuiltin::Unregister => {
                self.finalization_registry_unregister_builtin(this, argument(args, 0))
            }
        }
    }

    /// `FinalizationRegistry ( cleanupCallback )` (`#sec-finalization-registry-cleanup-callback`).
    fn finalization_registry_constructor(
        &mut self,
        cleanup_callback: Value,
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is undefined, throw a TypeError exception.
        let Some(new_target) = new_target else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "Constructor FinalizationRegistry requires 'new'",
            ));
        };
        // 2. If IsCallable(cleanupCallback) is false, throw a TypeError exception.
        let callback = match cleanup_callback {
            Value::Object(callback) if self.is_callable(cleanup_callback)? => callback,
            _ => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "the cleanup callback of a FinalizationRegistry must be callable",
                ));
            }
        };
        // 3. Let finalizationRegistry be ? OrdinaryCreateFromConstructor(NewTarget,
        // "%FinalizationRegistry.prototype%", « [[Realm]], [[CleanupCallback]], [[Cells]] »).
        // 4. Let fn be the active function object. 5. Set finalizationRegistry.[[Realm]] to
        // fn.[[Realm]]. 6. Set finalizationRegistry.[[CleanupCallback]] to
        // HostMakeJobCallback(cleanupCallback). 7. Set finalizationRegistry.[[Cells]] to a new
        // empty List. 8. Return finalizationRegistry.
        let registry = self.create_finalization_registry(new_target, callback)?;
        Ok(Value::Object(registry))
    }

    /// `FinalizationRegistry.prototype.register ( target, heldValue [ , unregisterToken ] )`
    /// (`#sec-finalization-registry.prototype.register`).
    fn finalization_registry_register_builtin(
        &mut self,
        this: Value,
        target: Value,
        held_value: Value,
        unregister_token: Value,
    ) -> Completion<Value> {
        // 1. Let finalizationRegistry be the this value. 2. Perform ?
        // RequireInternalSlot(finalizationRegistry, [[Cells]]).
        let registry =
            self.finalization_registry_of(this, "FinalizationRegistry.prototype.register")?;
        // 3. If CanBeHeldWeakly(target) is false, throw a TypeError exception.
        let Some(target_key) = self.weak_key(target)? else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "a FinalizationRegistry target must be an object or a Symbol not in the registry",
            ));
        };
        // 4. If SameValue(target, heldValue) is true, throw a TypeError exception.
        if self.same_value(target, held_value)? {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the target and the held value of a FinalizationRegistry cell must differ",
            ));
        }
        // 5. If CanBeHeldWeakly(unregisterToken) is false, then a. If unregisterToken is not
        // undefined, throw a TypeError exception. b. Set unregisterToken to empty.
        let token_key = match self.weak_key(unregister_token)? {
            Some(key) => Some(key),
            None if matches!(unregister_token, Value::Undefined) => None,
            None => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "an unregister token must be an object or a Symbol not in the registry",
                ));
            }
        };
        // 6. Let cell be the Record { [[WeakRefTarget]]: target, [[HeldValue]]: heldValue,
        // [[UnregisterToken]]: unregisterToken }. 7. Append cell to
        // finalizationRegistry.[[Cells]]. 8. Return undefined.
        self.finalization_registry_register(registry, target_key, held_value, token_key)?;
        Ok(Value::Undefined)
    }

    /// `FinalizationRegistry.prototype.unregister ( unregisterToken )`
    /// (`#sec-finalization-registry.prototype.unregister`).
    fn finalization_registry_unregister_builtin(
        &mut self,
        this: Value,
        unregister_token: Value,
    ) -> Completion<Value> {
        // 1. Let finalizationRegistry be the this value. 2. Perform ?
        // RequireInternalSlot(finalizationRegistry, [[Cells]]).
        let registry =
            self.finalization_registry_of(this, "FinalizationRegistry.prototype.unregister")?;
        // 3. If CanBeHeldWeakly(unregisterToken) is false, throw a TypeError exception.
        let Some(token) = self.weak_key(unregister_token)? else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "an unregister token must be an object or a Symbol not in the registry",
            ));
        };
        // 4. Let removed be false. 5. For each Record cell of finalizationRegistry.[[Cells]],
        // do a. If cell.[[UnregisterToken]] is not empty and SameValue(cell.[[UnregisterToken]],
        // unregisterToken) is true, then i. Remove cell from finalizationRegistry.[[Cells]].
        // ii. Set removed to true. 6. Return removed.
        Ok(Value::Boolean(
            self.finalization_registry_unregister(registry, token)?,
        ))
    }
}

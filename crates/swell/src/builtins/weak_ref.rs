//! The WeakRef objects (ECMA-262 26.1, `#sec-weak-ref-objects`), written by
//! `story:weak-ref-and-kept-objects`: `%WeakRef%` (`WeakRef ( target )`,
//! `#sec-weak-ref-constructor`) and `%WeakRef.prototype%`
//! (`#sec-properties-of-the-weak-ref-prototype-object`) with `constructor`, `deref` and
//! `[%Symbol.toStringTag%]`. The target is an object or a Symbol that CanBeHeldWeakly
//! (`#sec-canbeheldweakly`); [[WeakRefTarget]] is the slot of `object/weak_ref.rs`, which also
//! holds AddToKeptObjects and ClearKeptObjects.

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
pub(crate) enum WeakRefBuiltin {
    /// `WeakRef ( target )` (26.1.1.1).
    Constructor,
    /// `WeakRef.prototype.deref ( )` (26.1.3.2).
    Deref,
}

impl<H: Host> Agent<H> {
    /// `%WeakRef%` and `%WeakRef.prototype%` of the realm being made.
    pub(crate) fn create_weak_ref_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // 26.1.3: "is an ordinary object", whose [[Prototype]] is %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 26.1.2: "length" 1 (26.1.1.1 has one parameter); its "prototype" (26.1.2.1) and the
        // prototype's "constructor" (26.1.3.1).
        let constructor = self.create_builtin_constructor(
            making,
            "WeakRef",
            1,
            BuiltinId::WeakRef(WeakRefBuiltin::Constructor),
            prototype,
        )?;
        // 26.1.3.2 `deref`.
        self.define_builtin_method(
            making,
            prototype,
            "deref",
            0,
            BuiltinId::WeakRef(WeakRefBuiltin::Deref),
        )?;
        // 26.1.3.3: "WeakRef", { [[Writable]]: false, [[Enumerable]]: false,
        // [[Configurable]]: true }.
        self.define_to_string_tag(making, prototype, "WeakRef")?;
        Ok((constructor, prototype))
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_weak_ref_builtin(
        &mut self,
        id: WeakRefBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            WeakRefBuiltin::Constructor => self.weak_ref_constructor(argument(args, 0), new_target),
            WeakRefBuiltin::Deref => self.weak_ref_deref_method(this),
        }
    }

    /// `WeakRef ( target )` (`#sec-weak-ref-constructor`).
    fn weak_ref_constructor(
        &mut self,
        target: Value,
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is undefined, throw a TypeError exception.
        let Some(new_target) = new_target else {
            return Err(
                self.throw_error(ErrorKind::TypeError, "Constructor WeakRef requires 'new'")
            );
        };
        // 2. If CanBeHeldWeakly(target) is false, throw a TypeError exception.
        let Some(key) = self.weak_key(target)? else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "a WeakRef target must be an object or a Symbol not in the registry",
            ));
        };
        // 3. Let weakRef be ? OrdinaryCreateFromConstructor(NewTarget, "%WeakRef.prototype%", «
        // [[WeakRefTarget]] »). 5. Set weakRef.[[WeakRefTarget]] to target.
        let weak_ref = self.create_weak_ref(new_target, key)?;
        // 4. Perform AddToKeptObjects(target).
        self.add_to_kept_objects(key)?;
        // 6. Return weakRef.
        Ok(Value::Object(weak_ref))
    }

    /// `WeakRef.prototype.deref ( )` (`#sec-weak-ref.prototype.deref`).
    fn weak_ref_deref_method(&mut self, this: Value) -> Completion<Value> {
        // 1. Let weakRef be the this value. 2. Perform ? RequireInternalSlot(weakRef,
        // [[WeakRefTarget]]).
        let weak_ref = self.weak_ref_of(this, "WeakRef.prototype.deref")?;
        // 3. Return WeakRefDeref(weakRef).
        self.weak_ref_deref(weak_ref)
    }
}

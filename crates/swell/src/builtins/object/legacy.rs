//! The Annex B properties of `%Object.prototype%` (ECMA-262 20.1.3.8 and 20.1.3.9,
//! `#sec-object.prototype.__proto__`, `#sec-object.prototype.__defineGetter__`), the group of
//! `story:annexb-object-proto-and-accessors`: the accessor `__proto__`
//! (`#sec-get-object.prototype.__proto__`, `#sec-set-object.prototype.__proto__`) and the
//! methods `__defineGetter__` (`#sec-object.prototype.__definegetter__`), `__defineSetter__`
//! (`#sec-object.prototype.__definesetter__`), `__lookupGetter__`
//! (`#sec-object.prototype.__lookupgetter__`) and `__lookupSetter__`
//! (`#sec-object.prototype.__lookupsetter__`). The group defines nothing on `%Object%`; its
//! methods follow those of `enumeration.rs` on `%Object.prototype%` and the accessor, which is
//! no method, is defined by [`Agent::define_object_proto_accessor`] beside the base's methods.
//!
//! `__lookupGetter__` and `__lookupSetter__` walk the prototype chain for the script: a step per
//! object, the [[GetOwnProperty]] and [[GetPrototypeOf]] of a Proxy in the chain run its traps,
//! and each object of the walk is used by two calls with a safe point between them (its
//! [[GetOwnProperty]], then its [[GetPrototypeOf]]). The current object is therefore held in one
//! slot of the agent's kept stack, taken before the loop and overwritten at each hop, so the
//! stack does not grow with the chain. What a builtin holds across a step that may run code
//! (the object ToObject made of a primitive, a key's atom) is on that stack too
//! (`builtins/object/mod.rs`).

use crate::builtins::object::{ObjectBuiltin, argument};
use crate::builtins::{Method, SymbolData};
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::object::property::{Descriptor, Property, Slot};
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LegacyBuiltin {
    /// `get Object.prototype.__proto__` (20.1.3.8.1).
    GetProto,
    /// `set Object.prototype.__proto__` (20.1.3.8.2).
    SetProto,
    /// `Object.prototype.__defineGetter__ ( key, getter )` (20.1.3.9.1).
    DefineGetter,
    /// `Object.prototype.__defineSetter__ ( key, setter )` (20.1.3.9.2).
    DefineSetter,
    /// `Object.prototype.__lookupGetter__ ( key )` (20.1.3.9.3).
    LookupGetter,
    /// `Object.prototype.__lookupSetter__ ( key )` (20.1.3.9.4).
    LookupSetter,
}

/// The methods this group defines on `%Object%`: none.
pub(crate) const CONSTRUCTOR_METHODS: &[Method<LegacyBuiltin>] = &[];

/// The methods this group defines on `%Object.prototype%`, in the order of their clauses.
pub(crate) const PROTOTYPE_METHODS: &[Method<LegacyBuiltin>] = &[
    ("__defineGetter__", 2, LegacyBuiltin::DefineGetter),
    ("__defineSetter__", 2, LegacyBuiltin::DefineSetter),
    ("__lookupGetter__", 1, LegacyBuiltin::LookupGetter),
    ("__lookupSetter__", 1, LegacyBuiltin::LookupSetter),
];

/// The data properties keyed by a well-known symbol this group defines on
/// `%Object.prototype%`, after its methods: none.
pub(crate) fn prototype_symbol_data<H: Host>() -> [SymbolData<H>; 0] {
    []
}

/// Which accessor function of a property a lookup answers.
#[derive(Clone, Copy)]
enum Accessor {
    Getter,
    Setter,
}

impl<H: Host> Agent<H> {
    /// Define the accessor property `__proto__` on `object` (20.1.3.8: { [[Enumerable]]: false,
    /// [[Configurable]]: true }), its getter named "get __proto__" of "length" 0 and its setter
    /// named "set __proto__" of "length" 1 (clause 18). The object is new and no code runs.
    pub(crate) fn define_object_proto_accessor(
        &mut self,
        making: Making,
        object: ObjectRef,
    ) -> Completion<()> {
        let getter = self.create_builtin(
            making,
            "get __proto__",
            0,
            BuiltinId::Object(ObjectBuiltin::Legacy(LegacyBuiltin::GetProto)),
        )?;
        let mark = self.keep(Value::Object(getter));
        let setter = self.create_builtin(
            making,
            "set __proto__",
            1,
            BuiltinId::Object(ObjectBuiltin::Legacy(LegacyBuiltin::SetProto)),
        );
        self.release(mark);
        let setter = setter?;
        let key = self.name_key("__proto__")?;
        self.add_property(
            object,
            key,
            Property {
                slot: Slot::Accessor {
                    get: Some(getter),
                    set: Some(setter),
                },
                enumerable: false,
                configurable: true,
            },
        )
    }

    /// The steps of the builtins of this group; not inlined, so that the frame of
    /// `run_object_builtin` does not grow with its arms.
    #[inline(never)]
    pub(crate) fn run_object_legacy_builtin(
        &mut self,
        id: LegacyBuiltin,
        _function: ObjectRef,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // Everything a builtin keeps is released to this mark, whatever it answers.
        let mark = self.kept.len();
        let result = match id {
            LegacyBuiltin::GetProto => self.object_proto_get(this),
            LegacyBuiltin::SetProto => self.object_proto_set(this, argument(args, 0)),
            LegacyBuiltin::DefineGetter => {
                self.object_define_accessor(this, args, Accessor::Getter)
            }
            LegacyBuiltin::DefineSetter => {
                self.object_define_accessor(this, args, Accessor::Setter)
            }
            LegacyBuiltin::LookupGetter => {
                self.object_lookup_accessor(this, args, Accessor::Getter)
            }
            LegacyBuiltin::LookupSetter => {
                self.object_lookup_accessor(this, args, Accessor::Setter)
            }
        };
        self.release(mark);
        result
    }

    /// `get Object.prototype.__proto__` (`#sec-get-object.prototype.__proto__`).
    fn object_proto_get(&mut self, this: Value) -> Completion<Value> {
        // 1. Let O be ? ToObject(this value).
        let object = self.to_object(this)?;
        // 2. Return ? O.[[GetPrototypeOf]]().
        Ok(self
            .get_prototype_of(object)?
            .map_or(Value::Null, Value::Object))
    }

    /// `set Object.prototype.__proto__` (`#sec-set-object.prototype.__proto__`).
    fn object_proto_set(&mut self, this: Value, proto: Value) -> Completion<Value> {
        // 1. Let O be the this value. 2. Perform ? RequireObjectCoercible(O).
        if matches!(this, Value::Undefined | Value::Null) {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "Object.prototype.__proto__ was set on undefined or null",
            ));
        }
        // 3. If proto is not an Object and proto is not null, return undefined.
        let prototype = match proto {
            Value::Object(object) => Some(object),
            Value::Null => None,
            _ => return Ok(Value::Undefined),
        };
        // 4. If O is not an Object, return undefined.
        let Value::Object(object) = this else {
            return Ok(Value::Undefined);
        };
        // 5. Let status be ? O.[[SetPrototypeOf]](proto).
        // 6. If status is false, throw a TypeError exception.
        if !self.set_prototype_of(object, prototype)? {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the prototype of the object cannot be set",
            ));
        }
        // 7. Return undefined.
        Ok(Value::Undefined)
    }

    /// `Object.prototype.__defineGetter__ ( key, getter )`
    /// (`#sec-object.prototype.__definegetter__`) and `__defineSetter__ ( key, setter )`
    /// (`#sec-object.prototype.__definesetter__`), by `which`. The caller releases what this
    /// keeps.
    fn object_define_accessor(
        &mut self,
        this: Value,
        args: &[Value],
        which: Accessor,
    ) -> Completion<Value> {
        // 1. Let obj be ? ToObject(this value): new for a primitive, so kept across ToPropertyKey.
        let object = self.to_object(this)?;
        self.keep(Value::Object(object));
        // 2. If IsCallable(getter) is false, throw a TypeError exception.
        let function = argument(args, 1);
        let Value::Object(function) = function else {
            return Err(self.accessor_not_callable(which));
        };
        if !self.is_callable(Value::Object(function))? {
            return Err(self.accessor_not_callable(which));
        }
        // 3. Let propertyDesc be PropertyDescriptor { [[Get]] or [[Set]]: the function,
        // [[Enumerable]]: true, [[Configurable]]: true }.
        let mut descriptor = Descriptor {
            enumerable: Some(true),
            configurable: Some(true),
            ..Descriptor::default()
        };
        match which {
            Accessor::Getter => descriptor.get = Some(Some(function)),
            Accessor::Setter => descriptor.set = Some(Some(function)),
        }
        // 4. Let propertyKey be ? ToPropertyKey(key): it may run code, so the function, held by
        // the arguments, and the object are kept; the key's atom is kept after it.
        let key = self.to_property_key(argument(args, 0))?;
        self.keep_key(key);
        // 5. Perform ? DefinePropertyOrThrow(obj, propertyKey, propertyDesc).
        self.define_property_or_throw(object, key, descriptor)?;
        // 6. Return undefined.
        Ok(Value::Undefined)
    }

    /// The TypeError of step 2 of `__defineGetter__` and `__defineSetter__`.
    fn accessor_not_callable(&mut self, which: Accessor) -> crate::host::outcome::Abrupt {
        let message = match which {
            Accessor::Getter => "__defineGetter__: the getter must be a function",
            Accessor::Setter => "__defineSetter__: the setter must be a function",
        };
        self.throw_error(ErrorKind::TypeError, message)
    }

    /// `Object.prototype.__lookupGetter__ ( key )` (`#sec-object.prototype.__lookupgetter__`) and
    /// `__lookupSetter__ ( key )` (`#sec-object.prototype.__lookupsetter__`), by `which`. A step
    /// per object the walk passes; the caller releases what this keeps.
    fn object_lookup_accessor(
        &mut self,
        this: Value,
        args: &[Value],
        which: Accessor,
    ) -> Completion<Value> {
        // 1. Let obj be ? ToObject(this value): new for a primitive, so kept across the walk.
        let mut object = self.to_object(this)?;
        let level = self.keep(Value::Object(object));
        // 2. Let propertyKey be ? ToPropertyKey(key): it may run code, so its atom is kept.
        let key = self.to_property_key(argument(args, 0))?;
        self.keep_key(key);
        // 3. Repeat,
        loop {
            self.charge_steps(1)?;
            // a. Let propertyDesc be ? obj.[[GetOwnProperty]](propertyKey).
            // b. If propertyDesc is not undefined, then
            if let Some(property) = self.get_own_property(object, key)? {
                // i. If IsAccessorDescriptor(propertyDesc) is true, return its [[Get]] or
                // [[Set]]. ii. Return undefined.
                return Ok(match property.slot {
                    Slot::Accessor { get, set } => match which {
                        Accessor::Getter => get,
                        Accessor::Setter => set,
                    }
                    .map_or(Value::Undefined, Value::Object),
                    Slot::Data { .. } => Value::Undefined,
                });
            }
            // c. Set obj to ? obj.[[GetPrototypeOf]](). d. If obj is null, return undefined.
            match self.get_prototype_of(object)? {
                Some(parent) => {
                    // A Proxy's trap may answer a new object that nothing else holds: the one
                    // kept slot takes it before the next hop's calls can run code.
                    self.set_kept(level, Value::Object(parent))?;
                    object = parent;
                }
                None => return Ok(Value::Undefined),
            }
        }
    }
}

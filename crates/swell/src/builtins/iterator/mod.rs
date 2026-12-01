//! The iterator objects of slice 6, written by
//! `story:iterator-protocol-and-array-string-iterators`: `%Iterator.prototype%`
//! (`#sec-%iteratorprototype%-object`) with its `[%Symbol.iterator%]`
//! (`#sec-%iteratorprototype%-%symbol.iterator%`); the Array Iterators (23.1.5,
//! `#sec-%arrayiteratorprototype%-object`) with CreateArrayIterator (`#sec-createarrayiterator`),
//! `%ArrayIteratorPrototype%.next` (`#sec-%arrayiteratorprototype%.next`) and its
//! `[%Symbol.toStringTag%]` (`#sec-%arrayiteratorprototype%-%symbol.tostringtag%`), made by
//! `Array.prototype.values`, `keys` and `entries` (`builtins/array/mod.rs`) and by the
//! `[%Symbol.iterator%]` of an arguments object (`object/arguments.rs`); and the String
//! Iterators (22.1.5, `#sec-%stringiteratorprototype%-object`) with CreateStringIterator
//! (`#sec-createstringiterator`), `%StringIteratorPrototype%.next`
//! (`#sec-%stringiteratorprototype%.next`) and its `[%Symbol.toStringTag%]`
//! (`#sec-%stringiteratorprototype%-%symbol.tostringtag%`), made by
//! `String.prototype[%Symbol.iterator%]` (`builtins/string/mod.rs`).
//!
//! `[%Symbol.dispose%]` of `%Iterator.prototype%` (`#sec-%iteratorprototype%-%symbol.dispose%`) is
//! `story:resources-symbols-suppressed-error-and-disposal-core`.
//! Slice 15 adds the `%Iterator%` constructor (`#sec-iterator-constructor`) and the global
//! `Iterator`, the accessors `constructor` and `[%Symbol.toStringTag%]` of `%Iterator.prototype%`
//! (`#sec-iteratorprototype-constructor`, `#sec-iteratorprototype-%symbol.tostringtag%`, with
//! SetterThatIgnoresPrototypeProperties, `#sec-setterthatignoresprototypeproperties`),
//! `Iterator.from` (`#sec-iterator.from`) with GetIteratorFlattenable
//! (`ops/iteration.rs`) and `%WrapForValidIteratorPrototype%`
//! (`#sec-%wrapforvaliditeratorprototype%-object`, `next` and `return`; the wrapper holds its
//! [[Iterated]] in `OrdinaryData::WrapForValidIterator`), written by
//! `story:iterator-constructor-helper-objects-and-from`; the Iterator Helper object of
//! `helper.rs`; and the groups of methods of `lazy.rs`, `consumers.rs` and `statics.rs`, which
//! the stories after that one fill, each in its own file, through the tables `METHODS` and
//! `STATICS` that [`Agent::create_iterator_prototypes`] walks. The pinned draft states the String
//! Iterator as a generator made by
//! CreateIteratorFromClosure, whose `next` is GeneratorResume with the brand
//! "%StringIteratorPrototype%"; generators are slice 7, so an iterator here holds the state the
//! closure captures in slots of its own (`OrdinaryData::StringIterator`: the String and the
//! position), and `next` does what a resumption does: it throws a `TypeError` for a this value
//! that is not a String Iterator (GeneratorValidate), answers each code point, and answers done
//! from the end on.
//!
//! An iterator holds what it iterates (`docs/design/engine.md`, decision 3: the domain
//! relations "Array Iterator → the iterated object" and "String Iterator → the iterated
//! string") until `next` finds the end, then drops it; the collector traces the slots
//! (`object/ordinary.rs`). An iterator object is charged to the memory budget when it is
//! made, as every object is, and each `next` is charged its step by the call path before it
//! runs (`object/builtin_function.rs`).

mod consumers;
pub(crate) mod helper;
mod lazy;
mod statics;

use crate::builtins::iterator::consumers::ConsumerBuiltin;
use crate::builtins::iterator::lazy::LazyBuiltin;
use crate::builtins::iterator::statics::StaticsBuiltin;
use crate::builtins::string::code_point_at;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::ObjectKind;
use crate::object::builtin_function::{Behaviour, BuiltinId};
use crate::object::ordinary::OrdinaryData;
use crate::object::property::{Key, Property, Slot};
use crate::ops::iteration::PrimitiveHandling;
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, StringRef, Value};

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IteratorBuiltin {
    /// `%Iterator.prototype% [ %Symbol.iterator% ] ( )` (27.1.3.3.18).
    Iterator,
    /// `%ArrayIteratorPrototype%.next ( )` (23.1.5.2.1).
    ArrayIteratorNext,
    /// `%StringIteratorPrototype%.next ( )` (22.1.5.1.1).
    StringIteratorNext,
    /// `Iterator ( )` (27.1.3.1.1).
    Constructor,
    /// `Iterator.from ( obj )` (27.1.3.2.2).
    From,
    /// `get Iterator.prototype.constructor` (27.1.3.3.2.1).
    GetConstructor,
    /// `set Iterator.prototype.constructor` (27.1.3.3.2.2).
    SetConstructor,
    /// `get Iterator.prototype [ %Symbol.toStringTag% ]` (27.1.3.3.19.1).
    GetToStringTag,
    /// `set Iterator.prototype [ %Symbol.toStringTag% ]` (27.1.3.3.19.2).
    SetToStringTag,
    /// `%WrapForValidIteratorPrototype%.next ( )` (27.1.3.2.2.1.1).
    WrapNext,
    /// `%WrapForValidIteratorPrototype%.return ( )` (27.1.3.2.2.1.2).
    WrapReturn,
    /// `%IteratorHelperPrototype%.next ( )` (27.1.2.1.1).
    HelperNext,
    /// `%IteratorHelperPrototype%.return ( )` (27.1.2.1.2).
    HelperReturn,
    /// A builtin of the group `lazy.rs`.
    Lazy(LazyBuiltin),
    /// A builtin of the group `consumers.rs`.
    Consumers(ConsumerBuiltin),
    /// A builtin of the group `statics.rs`.
    Statics(StaticsBuiltin),
    /// `%Iterator.prototype% [ %Symbol.dispose% ] ( )` (27.1.4.1,
    /// `#sec-%iteratorprototype%-%symbol.dispose%`).
    Dispose,
}

/// The steps of a builtin of the group `lazy.rs`, as a `BuiltinId`.
fn lazy_id(id: LazyBuiltin) -> BuiltinId {
    BuiltinId::Iterator(IteratorBuiltin::Lazy(id))
}

/// The steps of a builtin of the group `consumers.rs`, as a `BuiltinId`.
fn consumers_id(id: ConsumerBuiltin) -> BuiltinId {
    BuiltinId::Iterator(IteratorBuiltin::Consumers(id))
}

/// The steps of a builtin of the group `statics.rs`, as a `BuiltinId`.
fn statics_id(id: StaticsBuiltin) -> BuiltinId {
    BuiltinId::Iterator(IteratorBuiltin::Statics(id))
}

/// [[ArrayLikeIterationKind]] of an Array Iterator (23.1.5.3, Table 70).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrayIterationKind {
    /// key: the index.
    Key,
    /// value: the element.
    Value,
    /// key+value: an Array of the index and the element.
    KeyValue,
}

/// `%Iterator.prototype%`, `%ArrayIteratorPrototype%` and `%StringIteratorPrototype%` of a realm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct IteratorPrototypes {
    pub(crate) iterator: ObjectRef,
    pub(crate) array_iterator: ObjectRef,
    pub(crate) string_iterator: ObjectRef,
}

impl<H: Host> Agent<H> {
    /// `%Iterator.prototype%`, an ordinary object whose [[Prototype]] is `%Object.prototype%`
    /// (`#sec-%iteratorprototype%-object`), with its `[%Symbol.iterator%]` named
    /// "[Symbol.iterator]" of "length" 0; `%ArrayIteratorPrototype%` and
    /// `%StringIteratorPrototype%`, ordinary objects whose [[Prototype]] is `%Iterator.prototype%`,
    /// each with "next" of "length" 0 and its `[%Symbol.toStringTag%]`, "Array Iterator" and
    /// "String Iterator", { [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]: true }.
    /// The methods are { [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: true }
    /// (clause 18).
    ///
    /// `%Iterator.prototype%` has the accessor `constructor` (`#sec-iteratorprototype-constructor`),
    /// the entries of the three tables `METHODS` of the groups (`lazy.rs`, `consumers.rs`,
    /// `statics.rs`), each a method in the order of its table, and the accessor
    /// `[%Symbol.toStringTag%]` (`#sec-iteratorprototype-%symbol.tostringtag%`); each accessor
    /// is { [[Enumerable]]: false, [[Configurable]]: true } with a getter of "length" 0 and a
    /// setter of "length" 1.
    pub(crate) fn create_iterator_prototypes(
        &mut self,
        making: Making,
    ) -> Completion<IteratorPrototypes> {
        let iterator =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        let key = self.name_key("constructor")?;
        self.define_iterator_accessor(
            making,
            iterator,
            key,
            [
                ("get constructor", IteratorBuiltin::GetConstructor),
                ("set constructor", IteratorBuiltin::SetConstructor),
            ],
        )?;
        self.define_group_methods(making, iterator, lazy::METHODS, lazy_id)?;
        self.define_group_methods(making, iterator, consumers::METHODS, consumers_id)?;
        self.define_group_methods(making, iterator, statics::METHODS, statics_id)?;
        let answer_this = self.create_builtin(
            making,
            "[Symbol.iterator]",
            0,
            BuiltinId::Iterator(IteratorBuiltin::Iterator),
        )?;
        self.add_property(
            iterator,
            Key::Symbol(making.symbols.iterator),
            Property::data(Value::Object(answer_this), true, false, true),
        )?;
        self.define_iterator_accessor(
            making,
            iterator,
            Key::Symbol(making.symbols.to_string_tag),
            [
                ("get [Symbol.toStringTag]", IteratorBuiltin::GetToStringTag),
                ("set [Symbol.toStringTag]", IteratorBuiltin::SetToStringTag),
            ],
        )?;
        // `#sec-%iteratorprototype%-%symbol.dispose%`: "length" 0, "name" "[Symbol.dispose]".
        let dispose = self.create_builtin(
            making,
            "[Symbol.dispose]",
            0,
            BuiltinId::Iterator(IteratorBuiltin::Dispose),
        )?;
        self.add_property(
            iterator,
            Key::Symbol(making.symbols.dispose),
            Property::data(Value::Object(dispose), true, false, true),
        )?;
        let array_iterator = self.create_iterator_kind_prototype(
            making,
            iterator,
            IteratorBuiltin::ArrayIteratorNext,
            "Array Iterator",
        )?;
        let string_iterator = self.create_iterator_kind_prototype(
            making,
            iterator,
            IteratorBuiltin::StringIteratorNext,
            "String Iterator",
        )?;
        Ok(IteratorPrototypes {
            iterator,
            array_iterator,
            string_iterator,
        })
    }

    /// An ordinary object whose [[Prototype]] is `iterator`, with "next" of "length" 0 whose
    /// steps are `next`, then its `[%Symbol.toStringTag%]` `tag`.
    fn create_iterator_kind_prototype(
        &mut self,
        making: Making,
        iterator: ObjectRef,
        next: IteratorBuiltin,
        tag: &str,
    ) -> Completion<ObjectRef> {
        let prototype = self.ordinary_object_create(Some(iterator), OrdinaryData::Plain)?;
        self.define_builtin_method(making, prototype, "next", 0, BuiltinId::Iterator(next))?;
        self.define_to_string_tag(making, prototype, tag)?;
        Ok(prototype)
    }

    /// An accessor property `key` of `object` (`#sec-iteratorprototype-constructor`,
    /// `#sec-iteratorprototype-%symbol.tostringtag%`): { [[Enumerable]]: false, [[Configurable]]:
    /// true } whose getter, of "length" 0, and setter, of "length" 1, are built-in functions
    /// with the given names and steps.
    fn define_iterator_accessor(
        &mut self,
        making: Making,
        object: ObjectRef,
        key: Key,
        [(get_name, get), (set_name, set)]: [(&str, IteratorBuiltin); 2],
    ) -> Completion<()> {
        let getter = self.create_builtin(making, get_name, 0, BuiltinId::Iterator(get))?;
        let setter = self.create_builtin(making, set_name, 1, BuiltinId::Iterator(set))?;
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

    /// `%Iterator%` (`#sec-iterator-constructor`), `%IteratorHelperPrototype%` and
    /// `%WrapForValidIteratorPrototype%` of the realm being made, in that order.
    ///
    /// `%Iterator%` has "length" 0 and "name" "Iterator" (`#sec-iterator-constructor`: a
    /// built-in function with [[Construct]]), `from` (`#sec-iterator.from`, "length" 1), its
    /// "prototype" `iterator_prototype` ({ [[Writable]]: false, [[Enumerable]]: false,
    /// [[Configurable]]: false }, `#sec-iterator.prototype`) and the entries of the table
    /// `STATICS` of `statics.rs`. The "constructor" of `%Iterator.prototype%` is an accessor,
    /// made by [`Agent::create_iterator_prototypes`]. `%WrapForValidIteratorPrototype%` is an
    /// ordinary object whose [[Prototype]] is `%Iterator.prototype%` with `next` and `return`
    /// of "length" 0.
    pub(crate) fn create_iterator_constructor(
        &mut self,
        making: Making,
        iterator_prototype: ObjectRef,
    ) -> Completion<(ObjectRef, ObjectRef, ObjectRef)> {
        let constructor = self.create_builtin_function(
            Behaviour::Builtin(BuiltinId::Iterator(IteratorBuiltin::Constructor)),
            0,
            "Iterator",
            making.realm,
            Some(making.function_prototype),
            true,
        )?;
        self.define_builtin_method(
            making,
            constructor,
            "from",
            1,
            BuiltinId::Iterator(IteratorBuiltin::From),
        )?;
        let key = self.name_key("prototype")?;
        self.add_property(
            constructor,
            key,
            Property::data(Value::Object(iterator_prototype), false, false, false),
        )?;
        self.define_group_methods(making, constructor, statics::STATICS, statics_id)?;
        let helper_prototype = self.create_iterator_helper_prototype(making, iterator_prototype)?;
        let wrap_prototype =
            self.ordinary_object_create(Some(iterator_prototype), OrdinaryData::Plain)?;
        for (name, id) in [
            ("next", IteratorBuiltin::WrapNext),
            ("return", IteratorBuiltin::WrapReturn),
        ] {
            self.define_builtin_method(making, wrap_prototype, name, 0, BuiltinId::Iterator(id))?;
        }
        Ok((constructor, helper_prototype, wrap_prototype))
    }

    /// The steps of the builtins of this module.
    pub(crate) fn run_iterator_builtin(
        &mut self,
        id: IteratorBuiltin,
        function: ObjectRef,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        let argument = args.first().copied().unwrap_or(Value::Undefined);
        match id {
            // `#sec-%iteratorprototype%-%symbol.iterator%`: 1. Return the this value.
            IteratorBuiltin::Iterator => Ok(this),
            IteratorBuiltin::ArrayIteratorNext => self.array_iterator_next(this),
            IteratorBuiltin::StringIteratorNext => self.string_iterator_next(this),
            IteratorBuiltin::Constructor => self.iterator_constructor(function, new_target),
            IteratorBuiltin::From => self.iterator_from(argument),
            // `#sec-get-iterator.prototype.constructor`: 1. Return %Iterator%.
            IteratorBuiltin::GetConstructor => {
                Ok(Value::Object(self.current_intrinsic(Intrinsic::Iterator)?))
            }
            IteratorBuiltin::SetConstructor => {
                let key = self.name_key("constructor")?;
                self.set_iterator_prototype_property(this, key, argument)
            }
            // `#sec-get-iterator.prototype-%symbol.tostringtag%`: 1. Return "Iterator".
            IteratorBuiltin::GetToStringTag => Ok(Value::String(self.new_string_str("Iterator")?)),
            IteratorBuiltin::SetToStringTag => {
                let Some(symbols) = self.well_known() else {
                    return Err(self.fault());
                };
                self.set_iterator_prototype_property(
                    this,
                    Key::Symbol(symbols.to_string_tag),
                    argument,
                )
            }
            IteratorBuiltin::WrapNext => self.wrap_for_valid_iterator_next(this),
            IteratorBuiltin::WrapReturn => self.wrap_for_valid_iterator_return(this),
            IteratorBuiltin::HelperNext => self.iterator_helper_next(this),
            IteratorBuiltin::HelperReturn => self.iterator_helper_return(this),
            IteratorBuiltin::Lazy(id) => {
                lazy::run_lazy_builtin(self, id, function, this, args, new_target)
            }
            IteratorBuiltin::Consumers(id) => {
                consumers::run_consumer_builtin(self, id, function, this, args, new_target)
            }
            IteratorBuiltin::Statics(id) => {
                statics::run_statics_builtin(self, id, function, this, args, new_target)
            }
            IteratorBuiltin::Dispose => self.iterator_dispose(this),
        }
    }

    /// `Iterator ( )` (`#sec-iterator`).
    fn iterator_constructor(
        &mut self,
        function: ObjectRef,
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is either undefined or the active function object, throw a TypeError
        // exception.
        let new_target = match new_target {
            Some(new_target) if new_target != function => new_target,
            _ => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "Abstract class Iterator not directly constructable",
                ));
            }
        };
        // 2. Return ? OrdinaryCreateFromConstructor(NewTarget, "%Iterator.prototype%").
        let object = self.ordinary_create_from_constructor(
            new_target,
            Intrinsic::IteratorPrototype,
            OrdinaryData::Plain,
        )?;
        Ok(Value::Object(object))
    }

    /// SetterThatIgnoresPrototypeProperties ( thisValue, home, p, v )
    /// (`#sec-setterthatignoresprototypeproperties`) with `home` `%Iterator.prototype%`, then
    /// "Return undefined" of the two setters.
    fn set_iterator_prototype_property(
        &mut self,
        this: Value,
        key: Key,
        value: Value,
    ) -> Completion<Value> {
        // 1. If thisValue is not an Object, throw a TypeError exception.
        let Value::Object(this) = this else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the setter requires that 'this' be an object",
            ));
        };
        // 2. If SameValue(thisValue, home) is true, throw a TypeError exception.
        let home = self.current_intrinsic(Intrinsic::IteratorPrototype)?;
        if this == home {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "Cannot assign to the property of Iterator.prototype itself",
            ));
        }
        // 3. Let desc be ? thisValue.[[GetOwnProperty]](p). 4. If desc is undefined, then
        // perform ? CreateDataPropertyOrThrow(thisValue, p, v). 5. Else, perform ?
        // Set(thisValue, p, v, true).
        if self.get_own_property(this, key)?.is_none() {
            self.create_data_property_or_throw(this, key, value)?;
        } else {
            self.set(this, key, value, true)?;
        }
        Ok(Value::Undefined)
    }

    /// `Iterator.from ( obj )` (`#sec-iterator.from`).
    fn iterator_from(&mut self, object: Value) -> Completion<Value> {
        // 1. Let iteratorRecord be ? GetIteratorFlattenable(obj, iterate-string-primitives).
        let record = self.get_iterator_flattenable(object, PrimitiveHandling::IterateStrings)?;
        // The record is kept while OrdinaryHasInstance reads the prototype chain, which may
        // run a trap.
        let mark = self.keep(Value::Object(record.iterator));
        self.keep(record.next_method);
        let made = self.iterator_from_record(record.iterator, record.next_method);
        self.release(mark);
        made
    }

    /// Steps 2 to 5 of `Iterator.from`, with [[Iterator]] and [[NextMethod]] kept.
    fn iterator_from_record(
        &mut self,
        iterator: ObjectRef,
        next_method: Value,
    ) -> Completion<Value> {
        // 2. Let hasInstance be ? OrdinaryHasInstance(%Iterator%, iteratorRecord.[[Iterator]]).
        // 3. If hasInstance is true, then return iteratorRecord.[[Iterator]].
        let constructor = self.current_intrinsic(Intrinsic::Iterator)?;
        if self.ordinary_has_instance(Value::Object(constructor), Value::Object(iterator))? {
            return Ok(Value::Object(iterator));
        }
        // 4. Let wrapper be OrdinaryObjectCreate(%WrapForValidIteratorPrototype%, «
        // [[Iterated]] »). 5. Set wrapper.[[Iterated]] to iteratorRecord. 6. Return wrapper.
        let prototype = self.current_intrinsic(Intrinsic::WrapForValidIteratorPrototype)?;
        let wrapper = self.ordinary_object_create(
            Some(prototype),
            OrdinaryData::WrapForValidIterator {
                iterator,
                next: next_method,
            },
        )?;
        Ok(Value::Object(wrapper))
    }

    /// [[Iterator]] and [[NextMethod]] of [[Iterated]] of the wrapper `this`, or the `TypeError`
    /// of RequireInternalSlot ( obj, [[Iterated]] ) naming `method`.
    fn wrapped_iterator(&mut self, this: Value, method: &str) -> Completion<(ObjectRef, Value)> {
        if let Value::Object(object) = this
            && let ObjectKind::Ordinary(ordinary) = &self.engine_object(object)?.kind
            && let OrdinaryData::WrapForValidIterator { iterator, next } = ordinary.data
        {
            return Ok((iterator, next));
        }
        let message = alloc::format!(
            "{method} requires that 'this' be an Iterator wrapper made by Iterator.from"
        );
        Err(self.throw_error(ErrorKind::TypeError, &message))
    }

    /// `%WrapForValidIteratorPrototype%.next ( )` (`#sec-%wrapforvaliditeratorprototype%.next`).
    fn wrap_for_valid_iterator_next(&mut self, this: Value) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Perform ? RequireInternalSlot(obj, [[Iterated]]). 3.
        // Let iteratorRecord be obj.[[Iterated]].
        let (iterator, next) =
            self.wrapped_iterator(this, "%WrapForValidIteratorPrototype%.next")?;
        // 4. Return ? Call(iteratorRecord.[[NextMethod]], iteratorRecord.[[Iterator]]).
        self.call_value(next, Value::Object(iterator), &[])
    }

    /// `%WrapForValidIteratorPrototype%.return ( )`
    /// (`#sec-%wrapforvaliditeratorprototype%.return`).
    fn wrap_for_valid_iterator_return(&mut self, this: Value) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Perform ? RequireInternalSlot(obj, [[Iterated]]). 3.
        // Let iterator be obj.[[Iterated]].[[Iterator]].
        let (iterator, _) =
            self.wrapped_iterator(this, "%WrapForValidIteratorPrototype%.return")?;
        // 5. Let returnMethod be ? GetMethod(iterator, "return").
        let key = self.name_key("return")?;
        let method = self.get_method(Value::Object(iterator), key)?;
        match method {
            // 6. If returnMethod is undefined, then return CreateIteratorResultObject(undefined,
            // true).
            None => Ok(Value::Object(
                self.create_iter_result_object(Value::Undefined, true)?,
            )),
            // 7. Return ? Call(returnMethod, iterator).
            Some(method) => self.call_value(method, Value::Object(iterator), &[]),
        }
    }

    /// `%Iterator.prototype% [ %Symbol.dispose% ] ( )` (`#sec-%iteratorprototype%-%symbol.dispose%`).
    fn iterator_dispose(&mut self, this: Value) -> Completion<Value> {
        // 1. Let O be the this value. 2. Let return be ? GetMethod(O, "return").
        let key = self.name_key("return")?;
        // 3. If return is not undefined, then a. Perform ? Call(return, O, « »).
        if let Some(method) = self.get_method(this, key)? {
            self.call_value(method, this, &[])?;
        }
        // 4. Return NormalCompletion(undefined).
        Ok(Value::Undefined)
    }

    /// `Array.prototype.values ( )` (`#sec-array.prototype.values`), `keys ( )`
    /// (`#sec-array.prototype.keys`) and `entries ( )` (`#sec-array.prototype.entries`), by
    /// `kind`: 1. Let O be ? ToObject(this value). 2. Return CreateArrayIterator(O, kind). No
    /// code runs between the two steps.
    pub(crate) fn array_iterator_of(
        &mut self,
        this: Value,
        kind: ArrayIterationKind,
    ) -> Completion<Value> {
        let object = self.to_object(this)?;
        Ok(Value::Object(self.create_array_iterator(object, kind)?))
    }

    /// CreateArrayIterator ( array, kind ) (`#sec-createarrayiterator`): an ordinary object of
    /// `%ArrayIteratorPrototype%` of the current realm with [[IteratedArrayLike]] `array`,
    /// [[ArrayLikeNextIndex]] 0 and [[ArrayLikeIterationKind]] `kind`.
    pub(crate) fn create_array_iterator(
        &mut self,
        array: ObjectRef,
        kind: ArrayIterationKind,
    ) -> Completion<ObjectRef> {
        let prototype = self.current_intrinsic(Intrinsic::ArrayIteratorPrototype)?;
        self.ordinary_object_create(
            Some(prototype),
            OrdinaryData::ArrayIterator {
                iterated: Some(array),
                next_index: 0.0,
                kind,
            },
        )
    }

    /// `String.prototype [ %Symbol.iterator% ] ( )` (`#sec-string.prototype-%symbol.iterator%`):
    /// steps 1 to 3, RequireObjectCoercible and ToString of the this value, then steps 4 to 6,
    /// the iterator over the code points of the String ([`Agent::create_string_iterator`]). No
    /// code runs after ToString.
    pub(crate) fn string_iterator_of(&mut self, this: Value) -> Completion<Value> {
        let string = self.this_string(this, "String.prototype[Symbol.iterator]")?;
        Ok(Value::Object(self.create_string_iterator(string)?))
    }

    /// CreateStringIterator (`#sec-createstringiterator`; in the pinned draft
    /// CreateIteratorFromClosure with `%StringIteratorPrototype%`): an ordinary object of
    /// `%StringIteratorPrototype%` of the current realm that holds `string` and the position 0.
    pub(crate) fn create_string_iterator(&mut self, string: StringRef) -> Completion<ObjectRef> {
        let prototype = self.current_intrinsic(Intrinsic::StringIteratorPrototype)?;
        self.ordinary_object_create(
            Some(prototype),
            OrdinaryData::StringIterator {
                iterated: Some(string),
                position: 0,
            },
        )
    }

    /// `%ArrayIteratorPrototype%.next ( )` (`#sec-%arrayiteratorprototype%.next`). The array is
    /// kept while the steps run: a getter they call may run `next` of the same iterator, which
    /// can set its [[IteratedArrayLike]] to undefined and leave the array held by nothing else.
    fn array_iterator_next(&mut self, this: Value) -> Completion<Value> {
        // 1. Let iteratorObj be the this value. 2. If iteratorObj is not an Object, throw a
        // TypeError exception. 3. If iteratorObj does not have all of the internal slots of an
        // Array Iterator Instance (23.1.5.3), throw a TypeError exception.
        let slots = match this {
            Value::Object(iterator) => match &self.engine_object(iterator)?.kind {
                ObjectKind::Ordinary(ordinary) => match ordinary.data {
                    OrdinaryData::ArrayIterator {
                        iterated,
                        next_index,
                        kind,
                    } => Some((iterator, iterated, next_index, kind)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let Some((iterator, iterated, index, kind)) = slots else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "%ArrayIteratorPrototype%.next requires that 'this' be an Array Iterator",
            ));
        };
        // 4. Let array be iteratorObj.[[IteratedArrayLike]]. 5. If array is undefined, return
        // CreateIteratorResultObject(undefined, true).
        let Some(array) = iterated else {
            return Ok(Value::Object(
                self.create_iter_result_object(Value::Undefined, true)?,
            ));
        };
        let mark = self.keep(Value::Object(array));
        let answer = self.array_iterator_next_steps(iterator, array, index, kind);
        self.release(mark);
        answer
    }

    /// Steps 6 to 15 of `%ArrayIteratorPrototype%.next`, with the array kept and the iterator
    /// held by the activation as its this value.
    fn array_iterator_next_steps(
        &mut self,
        iterator: ObjectRef,
        array: ObjectRef,
        index: f64,
        kind: ArrayIterationKind,
    ) -> Completion<Value> {
        // 6. Let index be iteratorObj.[[ArrayLikeNextIndex]]. 7. Let kind be
        // iteratorObj.[[ArrayLikeIterationKind]]. 8. If array has a [[TypedArrayName]] internal
        // slot, then a. Let taRecord be MakeTypedArrayWithBufferWitnessRecord(array, seq-cst).
        // b. If IsTypedArrayOutOfBounds(taRecord) is true, throw a TypeError exception. c. Let
        // length be TypedArrayLength(taRecord). 9. Else, let length be ?
        // LengthOfArrayLike(array).
        let length = if self.typed_array_record(array).is_some() {
            let witness = self.make_typed_array_witness(array)?;
            if witness.is_out_of_bounds() {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "the typed array is detached or out of bounds",
                ));
            }
            // A length is below 2^53, so the conversion is exact.
            witness.length() as f64
        } else {
            self.length_of_array_like(array)?
        };
        // 10. If index ≥ length, then set iteratorObj.[[IteratedArrayLike]] to undefined and
        // return CreateIteratorResultObject(undefined, true).
        if index >= length {
            self.update_array_iterator(iterator, |iterated, _| *iterated = None)?;
            return Ok(Value::Object(
                self.create_iter_result_object(Value::Undefined, true)?,
            ));
        }
        // 11. Set iteratorObj.[[ArrayLikeNextIndex]] to index + 1.
        self.update_array_iterator(iterator, |_, next_index| *next_index = index + 1.0)?;
        // 12. Let indexNumber be 𝔽(index).
        let index_number = Value::Number(index);
        let result = match kind {
            // 13. If kind is key, then let result be indexNumber.
            ArrayIterationKind::Key => index_number,
            // 14.a. Let elementKey be ! ToString(indexNumber). 14.b. Let elementValue be ?
            // Get(array, elementKey).
            ArrayIterationKind::Value | ArrayIterationKind::KeyValue => {
                let key = self.index_key(index)?;
                let element = self.get(array, key)?;
                match kind {
                    // 14.c. If kind is value, then let result be elementValue.
                    ArrayIterationKind::Value => element,
                    // 14.d. Else, let result be CreateArrayFromList(« indexNumber, elementValue
                    // »). No code runs while it is made, so elementValue needs no root.
                    _ => Value::Object(self.create_array_from_list(&[index_number, element])?),
                }
            }
        };
        // 15. Return CreateIteratorResultObject(result, false).
        Ok(Value::Object(
            self.create_iter_result_object(result, false)?,
        ))
    }

    /// Change the slots [[IteratedArrayLike]] and [[ArrayLikeNextIndex]] of the Array Iterator
    /// `iterator` by `change`; an object without them here is a broken invariant.
    fn update_array_iterator(
        &mut self,
        iterator: ObjectRef,
        change: impl FnOnce(&mut Option<ObjectRef>, &mut f64),
    ) -> Completion<()> {
        let changed = match &mut self.engine_object_mut(iterator)?.kind {
            ObjectKind::Ordinary(ordinary) => match &mut ordinary.data {
                OrdinaryData::ArrayIterator {
                    iterated,
                    next_index,
                    ..
                } => {
                    change(iterated, next_index);
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if changed { Ok(()) } else { Err(self.fault()) }
    }

    /// `%StringIteratorPrototype%.next ( )` (`#sec-%stringiteratorprototype%.next`): what
    /// GeneratorResume of the closure of `String.prototype[%Symbol.iterator%]` does
    /// (`#sec-string.prototype-%symbol.iterator%`, step 4), over the slots that hold its state.
    /// No code runs: the String is held by the iterator, the iterator by the activation.
    fn string_iterator_next(&mut self, this: Value) -> Completion<Value> {
        // GeneratorValidate: a this value that is not a String Iterator throws a TypeError.
        let slots = match this {
            Value::Object(iterator) => match &self.engine_object(iterator)?.kind {
                ObjectKind::Ordinary(ordinary) => match ordinary.data {
                    OrdinaryData::StringIterator { iterated, position } => {
                        Some((iterator, iterated, position))
                    }
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let Some((iterator, iterated, position)) = slots else {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "%StringIteratorPrototype%.next requires that 'this' be a String Iterator",
            ));
        };
        // A completed generator answers CreateIteratorResultObject(undefined, true).
        let Some(string) = iterated else {
            return Ok(Value::Object(
                self.create_iter_result_object(Value::Undefined, true)?,
            ));
        };
        // 4.a. Let length be the length of string. 4.c. Repeat, while position < length; after
        // it, 4.d. Return NormalCompletion(unused): the generator completes and drops string.
        let length = self.string_length(string)?;
        if position >= length {
            self.update_string_iterator(iterator, None, position)?;
            return Ok(Value::Object(
                self.create_iter_result_object(Value::Undefined, true)?,
            ));
        }
        // 4.c.i. Let codePoint be CodePointAt(string, position), which reads at most two code
        // units. 4.c.ii. Let nextIndex be position + codePoint.[[CodeUnitCount]]. 4.c.iii. Let
        // resultString be the substring of string from position to nextIndex.
        let units =
            self.string_units_in(string, position, position.saturating_add(2).min(length))?;
        let Some(code_point) = code_point_at(&units, 0) else {
            return Err(self.fault());
        };
        let Some(piece) = units.get(..code_point.code_unit_count) else {
            return Err(self.fault());
        };
        let piece = self.new_string_value(piece)?;
        // 4.c.iv. Set position to nextIndex.
        self.update_string_iterator(
            iterator,
            Some(string),
            position.saturating_add(code_point.code_unit_count),
        )?;
        // 4.c.v. Perform ? GeneratorYield(CreateIteratorResultObject(resultString, false)).
        Ok(Value::Object(
            self.create_iter_result_object(Value::String(piece), false)?,
        ))
    }

    /// Set the String and the position the String Iterator `iterator` holds; an object
    /// without them here is a broken invariant.
    fn update_string_iterator(
        &mut self,
        iterator: ObjectRef,
        string: Option<StringRef>,
        next: usize,
    ) -> Completion<()> {
        let changed = match &mut self.engine_object_mut(iterator)?.kind {
            ObjectKind::Ordinary(ordinary) => match &mut ordinary.data {
                OrdinaryData::StringIterator { iterated, position } => {
                    *iterated = string;
                    *position = next;
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if changed { Ok(()) } else { Err(self.fault()) }
    }
}

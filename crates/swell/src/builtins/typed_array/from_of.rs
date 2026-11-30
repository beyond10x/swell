//! `%TypedArray%.from ( source [ , mapper [ , thisArg ] ] )` and `%TypedArray%.of ( ...items )`
//! (ECMA-262 23.2.2.1 and 23.2.2.2, `#sec-%typedarray%.from` and `#sec-%typedarray%.of`): the
//! statics every concrete constructor inherits. Written by `story:typed-array-from-and-of`; the
//! functions are installed on `%TypedArray%` by [`install`], after the constructors' statics.
//!
//! The pinned clause makes each element with TypedArraySetElement (`#sec-typedarraysetelement`)
//! on the new typed array, which converts the value and writes it only when the index is valid
//! then, so a mapper or a `valueOf` that detaches or shrinks the buffer leaves the rest of the
//! loop writing nothing and reading no byte outside the buffer.
//!
//! The design is `docs/design/engine.md`, decision 3: the method of `@@iterator`, the
//! Iterator Record's [[Iterator]] and [[NextMethod]], the values of the list, the array-like
//! object, the new typed array and a mapped value are kept on the agent's kept stack until the
//! builtin returns, on every way out; the list of values is room of the kept stack charged by its
//! capacity before it grows (`Agent::reserve_kept`). The mapper, its this value and `source` are
//! held by the activation of the builtin. Each loop charges one step per element before its
//! work.

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::{BuiltinId, KeptRoom};
use crate::object::property::Key;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

use super::TypedArrayBuiltin;

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FromOfBuiltin {
    /// `%TypedArray%.from ( source [ , mapper [ , thisArg ] ] )` (23.2.2.1).
    From,
    /// `%TypedArray%.of ( ...items )` (23.2.2.2).
    Of,
}

/// The room the list of `from` leaves free above its last value, for what the call of `next` keeps
/// there while it runs (a few slots): the stack grows only through `Agent::reserve_kept`.
const LIST_MARGIN: usize = 64;

/// The mapper of `from` when mapping is true, and its this value; both are held by the
/// activation of `from`.
#[derive(Clone, Copy)]
struct Mapping {
    mapper: Option<Value>,
    this_arg: Value,
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file. What the steps keep, and the room the list of
    /// `from` grew, are ended on every way out.
    pub(crate) fn run_from_of_builtin(
        &mut self,
        id: FromOfBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        self.with_kept_room(|agent, room| match id {
            FromOfBuiltin::From => agent.typed_array_from(this, args, room),
            FromOfBuiltin::Of => agent.typed_array_of(this, args, room),
        })
    }

    /// Steps 1 and 2 of `from` and 2 and 3 of `of`: the this value, when it is a constructor.
    fn typed_array_static_constructor(
        &mut self,
        this: Value,
        message: &'static str,
    ) -> Completion<ObjectRef> {
        match this {
            Value::Object(constructor) if self.is_constructor(this)? => Ok(constructor),
            _ => Err(self.throw_error(ErrorKind::TypeError, message)),
        }
    }

    /// `%TypedArray%.from ( source [ , mapper [ , thisArg ] ] )` (`#sec-%typedarray%.from`).
    fn typed_array_from(
        &mut self,
        this: Value,
        args: &[Value],
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        let source = argument(args, 0);
        // 1. Let ctor be the this value. 2. If IsConstructor(ctor) is false, throw a TypeError
        // exception.
        let constructor = self
            .typed_array_static_constructor(this, "%TypedArray%.from: this is not a constructor")?;
        // 3. If mapper is undefined, then let mapping be false. 4. Else, if IsCallable(mapper) is
        // false, throw a TypeError exception; let mapping be true.
        let mapper = match argument(args, 1) {
            Value::Undefined => None,
            mapper if self.is_callable(mapper)? => Some(mapper),
            _ => {
                return Err(self.throw_error(
                    ErrorKind::TypeError,
                    "%TypedArray%.from: the mapper is not a function",
                ));
            }
        };
        let mapping = Mapping {
            mapper,
            this_arg: argument(args, 2),
        };
        // 5. Let usingIterator be ? GetMethod(source, %Symbol.iterator%).
        let Some(symbols) = self.well_known() else {
            return Err(self.fault());
        };
        match self.get_method(source, Key::Symbol(symbols.iterator))? {
            // 6. If usingIterator is not undefined, then
            Some(method) => {
                self.keep(method);
                self.typed_array_from_iterable(constructor, source, method, mapping, room)
            }
            // 7. NOTE: source is not an iterable object, so assume it is already an array-like
            // object.
            None => self.typed_array_from_array_like(constructor, source, mapping, room),
        }
    }

    /// Step 6 of `from`: the iterable path.
    fn typed_array_from_iterable(
        &mut self,
        constructor: ObjectRef,
        source: Value,
        method: Value,
        mapping: Mapping,
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        // 6.a. Let values be ? IteratorToList(? GetIteratorFromMethod(source, usingIterator)).
        // The values are the slots of the kept stack from `start`, in room charged by `room`.
        // Nothing closes the iterator when `next` throws: IteratorToList only steps it.
        let mut record = self.get_iterator_from_method(source, method)?;
        self.keep(Value::Object(record.iterator));
        self.keep(record.next_method);
        let start = self.kept.len();
        loop {
            self.charge_steps(1)?;
            let Some(value) = self.iterator_step_value(&mut record)? else {
                break;
            };
            // The room asked is the value and a margin for what the steps of `next` keep on the
            // stack above the list: a push into a full stack would grow it, uncharged, by
            // doubling, and the growth of the list would never be charged.
            self.reserve_kept(room, LIST_MARGIN)?;
            self.keep(value);
        }
        // 6.b. Let length be the number of elements in values.
        let length = self.kept.len() - start;
        // 6.c. Let targetObj be ? TypedArrayCreateFromConstructor(ctor, « 𝔽(length) »). A
        // length is below 2^53, so the conversion is exact.
        self.reserve_kept(room, 1)?;
        let target =
            self.typed_array_create_from_constructor(constructor, &[Value::Number(length as f64)])?;
        self.keep(Value::Object(target));
        // 6.d. Let k be 0. 6.e. Repeat, while k < length,
        for index in 0..length {
            self.charge_steps(1)?;
            // 6.e.i. Let kValue be values[k].
            let Some(&value) = self.kept.get(start + index) else {
                return Err(self.fault());
            };
            // 6.e.ii to 6.e.v. The mapped value, then ? TypedArraySetElement.
            self.typed_array_from_element(target, value, index, mapping, room)?;
        }
        // 6.f. Return targetObj.
        Ok(Value::Object(target))
    }

    /// Steps 8 to 13 of `from`: the array-like path.
    fn typed_array_from_array_like(
        &mut self,
        constructor: ObjectRef,
        source: Value,
        mapping: Mapping,
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        // 8. Let arrayLike be ! ToObject(source). It may be new, and the steps after run code.
        let array_like = self.to_object(source)?;
        self.reserve_kept(room, 2)?;
        self.keep(Value::Object(array_like));
        // 9. Let length be ? LengthOfArrayLike(arrayLike).
        let length = self.length_of_array_like(array_like)?;
        // 10. Let targetObj be ? TypedArrayCreateFromConstructor(ctor, « 𝔽(length) »).
        let target =
            self.typed_array_create_from_constructor(constructor, &[Value::Number(length)])?;
        self.keep(Value::Object(target));
        // 11. Let k be 0. 12. Repeat, while k < length, (an index is below the length of a
        // typed array that was made, which is below 2^53: the conversions are exact).
        let mut index = 0_usize;
        while (index as f64) < length {
            self.charge_steps(1)?;
            // 12.a, 12.b. Let propertyKey be ! ToString(𝔽(k)). Let kValue be ? Get(arrayLike,
            // propertyKey). Nothing runs between the Get and the mapper, which holds kValue.
            let key = self.index_key(index as f64)?;
            let value = self.get(array_like, key)?;
            // 12.c to 12.f. The mapped value, then ? TypedArraySetElement.
            self.typed_array_from_element(target, value, index, mapping, room)?;
            // 12.g. Set k to k + 1.
            index += 1;
        }
        // 13. Return targetObj.
        Ok(Value::Object(target))
    }

    /// The mapped value of `value` at `index` and its TypedArraySetElement on `target`: if
    /// mapping is true, let mappedValue be ? Call(mapper, thisArg, « kValue, 𝔽(k) »), else
    /// kValue; then ? TypedArraySetElement(targetObj, 𝔽(k), mappedValue). The call holds
    /// `value`; the mapped value is kept while the conversion runs code, which may detach or
    /// resize the buffer: TypedArraySetElement checks the index after it.
    fn typed_array_from_element(
        &mut self,
        target: ObjectRef,
        value: Value,
        index: usize,
        mapping: Mapping,
        room: &mut KeptRoom,
    ) -> Completion<()> {
        let mapped = match mapping.mapper {
            Some(mapper) => self.call_value(
                mapper,
                mapping.this_arg,
                &[value, Value::Number(index as f64)],
            )?,
            None => value,
        };
        self.reserve_kept(room, 1)?;
        let mark = self.keep(mapped);
        let set = self.typed_array_element_set(target, index, mapped);
        self.release(mark);
        set
    }

    /// `%TypedArray%.of ( ...items )` (`#sec-%typedarray%.of`). The items are held by the
    /// activation of `of`.
    fn typed_array_of(
        &mut self,
        this: Value,
        items: &[Value],
        room: &mut KeptRoom,
    ) -> Completion<Value> {
        // 1. Let length be the number of elements in items. 2. Let ctor be the this value. 3. If
        // IsConstructor(ctor) is false, throw a TypeError exception.
        let constructor = self
            .typed_array_static_constructor(this, "%TypedArray%.of: this is not a constructor")?;
        // 4. Let newObj be ? TypedArrayCreateFromConstructor(ctor, « 𝔽(length) »). A count of
        // arguments is below 2^53, so the conversion is exact.
        let target = self.typed_array_create_from_constructor(
            constructor,
            &[Value::Number(items.len() as f64)],
        )?;
        self.reserve_kept(room, 2)?;
        self.keep(Value::Object(target));
        // 5. Let k be 0. 6. Repeat, while k < length,
        for (index, &item) in items.iter().enumerate() {
            self.charge_steps(1)?;
            // 6.a. Let kValue be items[k]. 6.b. Perform ? TypedArraySetElement(newObj, 𝔽(k),
            // kValue). 6.c. Set k to k + 1. The conversion runs code with `item` held by the
            // activation.
            self.typed_array_element_set(target, index, item)?;
        }
        // 7. Return newObj.
        Ok(Value::Object(target))
    }
}

/// Define `from` (length 1) and `of` (length 0) on `%TypedArray%` (`target`) of the realm being
/// made, in this order.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, length, id) in [
        ("from", 1, FromOfBuiltin::From),
        ("of", 0, FromOfBuiltin::Of),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            length,
            BuiltinId::TypedArray(TypedArrayBuiltin::From(id)),
        )?;
    }
    Ok(())
}

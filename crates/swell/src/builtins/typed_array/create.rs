//! The abstract operations the typed array methods share (ECMA-262 23.2.4,
//! `#sec-typedarray-abstract-operations`, and 25.1.3, `#sec-abstract-operations-for-arraybuffer-objects`),
//! written by `story:typed-array-ground`. This module comment is their contract: the stories of
//! the method groups, `DataView` and `Atomics` call them and write none of their own.
//!
//! The functions, all methods of [`Agent`], with `ta` the object of a TypedArray and indices
//! `usize`:
//!
//! - `validate_typed_array(this: Value) -> Completion<TypedArrayWitness>`: ValidateTypedArray,
//!   `#sec-validatetypedarray`; a `TypeError` for a value that is no TypedArray and for one out
//!   of bounds or detached. The witness answers `object`, `array` (the slots), `length()`,
//!   `byte_length()` and `is_out_of_bounds()` (`object/typed_array.rs`).
//! - `typed_array_species_create(exemplar: ObjectRef, args: &[Value]) -> Completion<ObjectRef>`:
//!   TypedArraySpeciesCreate, `#sec-typedarrayspeciescreate`.
//! - `typed_array_create_from_constructor(ctor: ObjectRef, args: &[Value]) ->
//!   Completion<ObjectRef>`: TypedArrayCreateFromConstructor, `#sec-typedarraycreatefromconstructor`.
//! - `typed_array_create_same_type(exemplar: ObjectRef, length: usize) -> Completion<ObjectRef>`:
//!   TypedArrayCreateSameType, `#sec-typedarray-create-same-type`.
//! - `typed_array_element_get(ta: ObjectRef, index: usize) -> Completion<Value>` and
//!   `typed_array_element_set(ta: ObjectRef, index: usize, value: Value) -> Completion<()>`:
//!   TypedArrayGetElement and TypedArraySetElement, which charge no step (they are called inside
//!   loops that charge one per element); a get of an index that is not valid answers
//!   `undefined`, and a set converts `value` first (script may run: hold `ta` and `value`) and
//!   then writes only a valid index.
//! - `get_value_from_buffer(buffer: ObjectRef, byte_index: usize, element_type: ElementType,
//!   little_endian: bool) -> Completion<Value>` and `set_value_in_buffer(buffer: ObjectRef,
//!   byte_index: usize, element_type: ElementType, value: Value, little_endian: bool) ->
//!   Completion<()>`: GetValueFromBuffer and SetValueInBuffer, `#sec-getvaluefrombuffer` and
//!   `#sec-setvalueinbuffer`, the one byte decoding of the slice. The caller has checked that
//!   the range is in the buffer and that `value` is a Number or a BigInt of the type's content
//!   type; a range outside it, a detached buffer or another value is a broken invariant that
//!   ends the run in `Terminated(EngineFault)`. They charge nothing; a BigInt element makes a
//!   BigInt, which is charged.
//! - `relative_index(value: Value, length: usize, default: usize) -> Completion<usize>`: the
//!   steps `RelativeStart` and `RelativeEnd` of `slice`, `subarray`, `fill`, `copyWithin` and
//!   `set`: `undefined` is `default`; otherwise ToIntegerOrInfinity of `value`, a negative one
//!   counted from `length`, the result in `0..=length`.

use swell_num::bigint::BigInt;
use swell_num::element::{
    ElementType, decode_bigint_bits, decode_number, encode_bigint, encode_number,
};

use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::object::typed_array::TypedArrayWitness;
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, Value};

impl<H: Host> Agent<H> {
    /// ValidateTypedArray ( obj, order ) (`#sec-validatetypedarray`) with ValidateTypedArrayBounds
    /// (`#sec-validatetypedarraybounds`): the witness of a TypedArray that is in bounds.
    pub(crate) fn validate_typed_array(&mut self, this: Value) -> Completion<TypedArrayWitness> {
        // 1. Perform ? RequireInternalSlot(obj, [[TypedArrayName]]).
        let Value::Object(object) = this else {
            return Err(self.throw_error(ErrorKind::TypeError, "the value is not a TypedArray"));
        };
        if self.typed_array_record(object).is_none() {
            return Err(self.throw_error(ErrorKind::TypeError, "the object is not a TypedArray"));
        }
        // 2. Let taRecord be MakeTypedArrayWithBufferWitnessRecord(ta, order). 3. If
        // IsTypedArrayOutOfBounds(taRecord) is true, throw a TypeError exception.
        let witness = self.make_typed_array_witness(object)?;
        if witness.is_out_of_bounds() {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the TypedArray is detached or out of bounds",
            ));
        }
        Ok(witness)
    }

    /// TypedArraySpeciesCreate ( exemplar, argumentList ) (`#sec-typedarrayspeciescreate`).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the method stories of slice 13")
    )]
    pub(crate) fn typed_array_species_create(
        &mut self,
        exemplar: ObjectRef,
        args: &[Value],
    ) -> Completion<ObjectRef> {
        let Some(array) = self.typed_array_record(exemplar) else {
            return Err(self.fault());
        };
        // 1. Let defaultConstructor be the intrinsic object associated with the constructor name
        // exemplar.[[TypedArrayName]] in Table 71.
        let default = self.current_intrinsic(Intrinsic::TypedArrayConstructor(array.element))?;
        // 2. Let constructor be ? SpeciesConstructor(exemplar, defaultConstructor).
        let constructor = self.species_constructor(exemplar, default)?;
        // 3. Let result be ? TypedArrayCreateFromConstructor(constructor, argumentList).
        let result = self.typed_array_create_from_constructor(constructor, args)?;
        // 4. If result.[[ContentType]] is not exemplar.[[ContentType]], throw a TypeError
        // exception.
        let Some(made) = self.typed_array_record(result) else {
            return Err(self.fault());
        };
        if made.element.is_bigint() != array.element.is_bigint() {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the species constructor made a TypedArray of the other content type",
            ));
        }
        Ok(result)
    }

    /// TypedArrayCreateFromConstructor ( constructor, argumentList )
    /// (`#sec-typedarraycreatefromconstructor`): `constructor` is a constructor.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the method stories of slice 13")
    )]
    pub(crate) fn typed_array_create_from_constructor(
        &mut self,
        constructor: ObjectRef,
        args: &[Value],
    ) -> Completion<ObjectRef> {
        // 1. Let newTypedArray be ? Construct(constructor, argumentList).
        let Value::Object(new_array) = self.construct_value(constructor, args, None)? else {
            return Err(self.fault());
        };
        // 2. Let taRecord be ? ValidateTypedArray(newTypedArray, seq-cst).
        let witness = self.validate_typed_array(Value::Object(new_array))?;
        // 3. If the number of elements in argumentList is 1 and argumentList[0] is a Number,
        // then a. If IsTypedArrayOutOfBounds(taRecord) is true, throw a TypeError exception. b.
        // Let length be TypedArrayLength(taRecord). c. If length < ℝ(argumentList[0]), throw a
        // TypeError exception.
        if let [Value::Number(wanted)] = args
            && (witness.length() as f64) < *wanted
        {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "the constructor made a TypedArray shorter than the length asked",
            ));
        }
        // 4. Return newTypedArray.
        Ok(new_array)
    }

    /// TypedArrayCreateSameType ( exemplar, length ) (`#sec-typedarray-create-same-type`): a
    /// TypedArray of the element type of `exemplar` made by the intrinsic constructor of the
    /// type, whose length is at least `length`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the method stories of slice 13")
    )]
    pub(crate) fn typed_array_create_same_type(
        &mut self,
        exemplar: ObjectRef,
        length: usize,
    ) -> Completion<ObjectRef> {
        let Some(array) = self.typed_array_record(exemplar) else {
            return Err(self.fault());
        };
        // 1. Let constructor be the intrinsic object associated with the constructor name
        // exemplar.[[TypedArrayName]] in Table 71. 2. Let result be ?
        // TypedArrayCreateFromConstructor(constructor, « 𝔽(length) »).
        let constructor =
            self.current_intrinsic(Intrinsic::TypedArrayConstructor(array.element))?;
        // A length is below 2^53, so the conversion is exact.
        self.typed_array_create_from_constructor(constructor, &[Value::Number(length as f64)])
    }

    /// TypedArrayGetElement ( ta, index ) for an index of a loop (`#sec-typedarraygetelement`):
    /// `undefined` when the index is not valid. Charges nothing.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the method stories of slice 13")
    )]
    pub(crate) fn typed_array_element_get(
        &mut self,
        ta: ObjectRef,
        index: usize,
    ) -> Completion<Value> {
        // An index of a loop over a length below 2^53, so the conversion is exact.
        self.typed_array_get_element(ta, index as f64)
    }

    /// TypedArraySetElement ( ta, index, value ) for an index of a loop
    /// (`#sec-typedarraysetelement`): `value` is converted first, which may run script, and
    /// written only when the index is valid then. Charges nothing.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the method stories of slice 13")
    )]
    pub(crate) fn typed_array_element_set(
        &mut self,
        ta: ObjectRef,
        index: usize,
        value: Value,
    ) -> Completion<()> {
        // An index of a loop over a length below 2^53, so the conversion is exact.
        self.typed_array_set_element(ta, index as f64, value)
    }

    /// GetValueFromBuffer ( arrayBuffer, byteIndex, type, isTypedArray, order, isLittleEndian )
    /// (`#sec-getvaluefrombuffer`) of a buffer that is not shared: the bytes are read with
    /// [`Agent::read_bytes`] and decoded by the element codecs. A BigInt64 or BigUint64 element
    /// makes its BigInt with [`Agent::new_bigint`], which is charged.
    pub(crate) fn get_value_from_buffer(
        &mut self,
        buffer: ObjectRef,
        byte_index: usize,
        element_type: ElementType,
        little_endian: bool,
    ) -> Completion<Value> {
        // 6. Let rawValue be a List of elementSize containing, in order, the elementSize
        // sequence of bytes read from block starting at byteIndex.
        let Some(bytes) = self.read_bytes(buffer, byte_index, element_type.size()) else {
            return Err(self.fault());
        };
        // 8. Return RawBytesToNumeric(type, rawValue, isLittleEndian).
        if element_type.is_bigint() {
            let Some(bits) = decode_bigint_bits(element_type, bytes, little_endian) else {
                return Err(self.fault());
            };
            let value = if element_type == ElementType::BigInt64 {
                BigInt::from_i64(bits.cast_signed())
            } else {
                BigInt::from_u64(bits)
            };
            let Ok(value) = value else {
                return Err(self.terminate(Termination::MemoryBudget));
            };
            return Ok(Value::BigInt(self.new_bigint(value, false)?));
        }
        match decode_number(element_type, bytes, little_endian) {
            Some(number) => Ok(Value::Number(number)),
            None => Err(self.fault()),
        }
    }

    /// SetValueInBuffer ( arrayBuffer, byteIndex, type, value, isTypedArray, order,
    /// isLittleEndian ) (`#sec-setvalueinbuffer`) of a buffer that is not shared: `value`, a
    /// Number or a BigInt of the type's content type, is encoded by the element codecs and
    /// written with [`Agent::write_bytes`].
    pub(crate) fn set_value_in_buffer(
        &mut self,
        buffer: ObjectRef,
        byte_index: usize,
        element_type: ElementType,
        value: Value,
        little_endian: bool,
    ) -> Completion<()> {
        // 4. Let rawBytes be NumericToRawBytes(type, value, isLittleEndian).
        let mut raw = [0_u8; 8];
        let encoded = match value {
            Value::Number(number) => encode_number(element_type, number, little_endian, &mut raw),
            Value::BigInt(bigint) => match self.heap.bigint(bigint) {
                Ok(number) => encode_bigint(element_type, number, little_endian, &mut raw),
                Err(_) => None,
            },
            _ => None,
        };
        // 7. Store the individual bytes of rawBytes into block, starting at block[byteIndex].
        let written = match (encoded, raw.get(..element_type.size())) {
            (Some(()), Some(bytes)) => self.write_bytes(buffer, byte_index, bytes),
            _ => false,
        };
        if !written {
            return Err(self.fault());
        }
        Ok(())
    }

    /// SetValueInBuffer for a BigInt content type from a value that has no record
    /// ([`crate::builtins::bigint::BigIntValue::Owned`]): the same encoding and write as
    /// [`Agent::set_value_in_buffer`], without a BigInt made on the heap.
    pub(crate) fn set_bigint_value_in_buffer(
        &mut self,
        buffer: ObjectRef,
        byte_index: usize,
        element_type: ElementType,
        value: &BigInt,
        little_endian: bool,
    ) -> Completion<()> {
        let mut raw = [0_u8; 8];
        let encoded = encode_bigint(element_type, value, little_endian, &mut raw);
        let written = match (encoded, raw.get(..element_type.size())) {
            (Some(()), Some(bytes)) => self.write_bytes(buffer, byte_index, bytes),
            _ => false,
        };
        if !written {
            return Err(self.fault());
        }
        Ok(())
    }

    /// The `RelativeStart` and `RelativeEnd` steps of `slice`, `subarray`, `fill`, `copyWithin`
    /// and `set`: 1. Let relativeIndex be ? ToIntegerOrInfinity(value) (`undefined` is
    /// `default`). 2. If relativeIndex is -∞, let index be 0. 3. Else if relativeIndex < 0, let
    /// index be max(length + relativeIndex, 0). 4. Else, let index be min(relativeIndex,
    /// length).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the method stories of slice 13")
    )]
    pub(crate) fn relative_index(
        &mut self,
        value: Value,
        length: usize,
        default: usize,
    ) -> Completion<usize> {
        if value == Value::Undefined {
            return Ok(default.min(length));
        }
        let relative = self.to_integer_or_infinity(value)?;
        // A length is below 2^53, so the conversion is exact.
        let length = length as f64;
        let index = if relative < 0.0 {
            (length + relative).max(0.0)
        } else {
            relative.min(length)
        };
        // An integer from 0 to the length, so the cast is exact.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an integer from 0 to the length"
        )]
        Ok(index as usize)
    }
}

#[cfg(test)]
mod tests {
    use swell_num::element::ElementType;

    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
    use crate::host::outcome::Completion;
    use crate::host::{Abrupt, Cx, ErrorKind, HostCall};
    use crate::object::property::{Descriptor, Key};
    use crate::realm::intrinsics::Intrinsic;
    use crate::value::{ObjectRef, Value};

    /// A TypedArray of `element` and `length`, kept.
    fn make(agent: &mut Agent<NoHooks>, element: ElementType, length: f64) -> ObjectRef {
        let constructor = agent
            .current_intrinsic(Intrinsic::TypedArrayConstructor(element))
            .unwrap();
        let Value::Object(array) = agent
            .construct_value(constructor, &[Value::Number(length)], None)
            .unwrap()
        else {
            panic!("a typed array constructor made no object");
        };
        agent.keep(Value::Object(array));
        array
    }

    /// A constructor of the host whose steps are `steps`, named the species of its own
    /// `exemplar`'s constructor: `exemplar.constructor` is it and its `%Symbol.species%` is
    /// itself. Kept.
    fn species(
        agent: &mut Agent<NoHooks>,
        steps: crate::host::HostFn<NoHooks>,
        exemplar: ObjectRef,
    ) -> ObjectRef {
        let realm = agent.entry_realm.unwrap();
        let constructor = agent
            .create_host_function(realm, "Species", 1, steps, true, None)
            .unwrap();
        agent.keep(Value::Object(constructor));
        let symbols = agent.well_known().unwrap();
        let own = Descriptor::data(Value::Object(constructor), false, false, true);
        agent
            .define_own_property(constructor, Key::Symbol(symbols.species), own)
            .unwrap();
        let key = agent.name_key("exemplar").unwrap();
        let exemplar_data = Descriptor::data(Value::Object(exemplar), true, false, true);
        agent
            .define_own_property(constructor, key, exemplar_data)
            .unwrap();
        let key = agent.name_key("constructor").unwrap();
        let set = Descriptor::data(Value::Object(constructor), true, false, true);
        assert_eq!(agent.define_own_property(exemplar, key, set), Ok(true));
        constructor
    }

    /// Whether `answer` is a throw of a `TypeError`.
    fn is_type_error(agent: &mut Agent<NoHooks>, answer: Completion<ObjectRef>) -> bool {
        let Err(Abrupt::Throw(Value::Object(error))) = answer else {
            return false;
        };
        let expected = agent
            .current_intrinsic(Intrinsic::ErrorPrototype(ErrorKind::TypeError))
            .unwrap();
        agent.get_prototype_of(error).unwrap() == Some(expected)
    }

    /// The steps of a species constructor that makes a Uint8Array of length 2.
    fn short_result(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
        let agent = &mut *cx.agent;
        let constructor =
            agent.current_intrinsic(Intrinsic::TypedArrayConstructor(ElementType::Uint8))?;
        agent.construct_value(constructor, &[Value::Number(2.0)], None)
    }

    /// The steps of a species constructor that makes a BigInt64Array of length 4.
    fn wrong_content_type(cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
        let agent = &mut *cx.agent;
        let constructor =
            agent.current_intrinsic(Intrinsic::TypedArrayConstructor(ElementType::BigInt64))?;
        agent.construct_value(constructor, &[Value::Number(4.0)], None)
    }

    /// The steps of a species constructor that answers its own `exemplar`.
    fn the_exemplar(cx: &mut Cx<'_, NoHooks>, call: HostCall<'_>) -> Completion<Value> {
        let agent = &mut *cx.agent;
        let key = agent.name_key("exemplar")?;
        agent.get(call.callee, key)
    }

    /// `#sec-typedarraycreatefromconstructor`, step 3.c: a constructor that makes a TypedArray
    /// shorter than the length asked is a `TypeError`, and one that makes a long enough one is
    /// accepted.
    #[test]
    fn species_create_with_a_short_result_throws_a_type_error() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let exemplar = make(&mut agent, ElementType::Uint8, 8.0);
        species(&mut agent, short_result, exemplar);
        let answer = agent.typed_array_species_create(exemplar, &[Value::Number(4.0)]);
        assert!(is_type_error(&mut agent, answer));
        let made = agent
            .typed_array_species_create(exemplar, &[Value::Number(2.0)])
            .unwrap();
        agent.keep(Value::Object(made));
        assert_eq!(
            agent.typed_array_record(made).unwrap().array_length,
            Some(2)
        );
    }

    /// `#sec-typedarrayspeciescreate`, step 4: a result whose content type is not the
    /// exemplar's, a BigInt array for a Number array, is a `TypeError`.
    #[test]
    fn species_create_with_a_result_of_the_wrong_content_type_throws_a_type_error() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let exemplar = make(&mut agent, ElementType::Uint8, 8.0);
        species(&mut agent, wrong_content_type, exemplar);
        let answer = agent.typed_array_species_create(exemplar, &[Value::Number(4.0)]);
        assert!(is_type_error(&mut agent, answer));
    }

    /// `#sec-typedarrayspeciescreate`: a species constructor may answer the exemplar itself; the
    /// result is that object, with no copy.
    #[test]
    fn species_create_may_answer_the_exemplar_itself() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let exemplar = make(&mut agent, ElementType::Uint8, 8.0);
        species(&mut agent, the_exemplar, exemplar);
        let made = agent.typed_array_species_create(exemplar, &[Value::Number(4.0)]);
        assert_eq!(made, Ok(exemplar));
    }

    /// `#sec-typedarray-create-same-type`: an array of the exemplar's element type and the asked
    /// length. The clauses of `RelativeStart` and `RelativeEnd` are in
    /// `create_clauses::relative_index_follows_its_clause`, which holds every row this test had.
    #[test]
    fn create_same_type_makes_an_array_of_the_element_type_and_the_length() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        for (element, length) in [
            (ElementType::Float32, 5),
            (ElementType::BigInt64, 2),
            (ElementType::Uint8Clamped, 0),
        ] {
            let exemplar = make(&mut agent, element, 3.0);
            let same = agent
                .typed_array_create_same_type(exemplar, length)
                .unwrap();
            agent.keep(Value::Object(same));
            let record = agent.typed_array_record(same).unwrap();
            assert_eq!(record.element, element);
            assert_eq!(record.array_length, Some(length));
            assert_ne!(same, exemplar);
        }
    }
}

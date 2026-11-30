//! `at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString` and `toString` of
//! `%TypedArray.prototype%` (ECMA-262 23.2.3, `#sec-%typedarray%.prototype.at`,
//! `#sec-%typedarray%.prototype.includes`, `#sec-%typedarray%.prototype.indexof`,
//! `#sec-%typedarray%.prototype.lastindexof`, `#sec-%typedarray%.prototype.join`,
//! `#sec-%typedarray%.prototype.tolocalestring`, `#sec-%typedarray%.prototype.tostring`): the stub
//! of `story:typed-array-ground`, filled by `story:typed-array-search-and-join`. The six
//! functions are installed on `%TypedArray.prototype%` by [`install`], and `toString`, the
//! function object of `Array.prototype.toString`, by [`install_to_string`].
//!
//! Each method starts with ValidateTypedArray and reads the length once. What the pinned
//! clauses say about the script a method calls (a `valueOf` of `fromIndex`, a `toString` of the
//! separator, an element's `toLocaleString`) is followed as written: the length is the one read
//! at the start, the elements are read through TypedArrayGetElement, which answers `undefined`
//! for an index the buffer no longer holds, and `indexOf` and `lastIndexOf` skip such an index
//! (HasProperty). Every element a loop visits charges one step before it is read.
//!
//! Which walks make no value. A native loop has no safe point, so a value it made per element
//! would stay on the heap until the loop ended. The walks of a BigInt64Array or a BigUint64Array
//! therefore make no BigInt: `includes`, `indexOf` and `lastIndexOf` compare the 64 bits an
//! element holds (`swell_num::element::decode_bigint_bits`) with the 64 bits the search value
//! stands for, worked out once (`swell_num::element::encode_bigint`, after a check that the
//! value is in the range of the type, so that a BigInt out of range, a Number and every other
//! value match no element), and `join` writes the decimal text of the 64 bits (signed for
//! BigInt64, unsigned for BigUint64) into the builder, with the same charge as the text of a
//! Number element: a step per code unit and the builder's capacity. The elements of a Number
//! array are Numbers, which are no heap values. `toLocaleString` is the one walk that makes the
//! value: it calls a method of each element, and that call is a safe point (a builtin's entry,
//! `Agent::builtin_call`) at which a collection may run. The method is looked up on the
//! prototype of the element's type, which is what GetV finds on the wrapper object ToObject
//! would make; no wrapper is made, for a wrapper per element is garbage in the objects arena
//! that the byte count of the collector sees late.
//!
//! What a walk holds across script is on the kept stack, five values. Each already has a root
//! while script can run on it, and each keep stands for the day a safe point moves: the typed
//! array is the activation's `this`; the separator is the activation's argument when it is a
//! String, and the String `ToString` made of another value is used before a safe point is
//! reached again; the element is the receiver (`this`) of every call the walk makes on it, a
//! getter of `toLocaleString` included; the answer of that call is the `this` of the `toString`
//! or `valueOf` that `ToString` calls on it; and the String `ToString` made of the answer is
//! appended before the next safe point.

use swell_num::bigint::BigInt;
use swell_num::element::{ElementType, decode_bigint_bits, encode_bigint};

use crate::builtins::object::argument;
use crate::builtins::string::StringBuilder;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::builtin_function::BuiltinId;
use crate::object::typed_array::TypedArray;
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, StringRef, Value};

use super::TypedArrayBuiltin;

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchBuiltin {
    /// `%TypedArray%.prototype.at ( index )` (23.2.3.1).
    At,
    /// `%TypedArray%.prototype.includes ( searchElement [ , fromIndex ] )` (23.2.3.16).
    Includes,
    /// `%TypedArray%.prototype.indexOf ( searchElement [ , fromIndex ] )` (23.2.3.17).
    IndexOf,
    /// `%TypedArray%.prototype.lastIndexOf ( searchElement [ , fromIndex ] )` (23.2.3.20).
    LastIndexOf,
    /// `%TypedArray%.prototype.join ( separator )` (23.2.3.18).
    Join,
    /// `%TypedArray%.prototype.toLocaleString ( [ reserved1 [ , reserved2 ] ] )` (23.2.3.31).
    ToLocaleString,
}

/// The index `value` names, an integer from 0 to a length below 2^53.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an integer from 0 to a length of a typed array"
)]
fn index_of_number(value: f64) -> usize {
    value as usize
}

/// What the elements of a search are compared with.
#[derive(Clone, Copy)]
struct Search {
    /// The search value, which `includes` compares with an index the buffer lost
    /// (`undefined`) and the walks of a Number array compare with each element.
    value: Value,
    /// For a BigInt64Array or a BigUint64Array, the array and the 64 bits an element equal to
    /// the search value holds; `None` bits when no element is equal to it.
    bigint: Option<BigIntSearch>,
}

/// The target of a search of a BigInt array.
#[derive(Clone, Copy)]
struct BigIntSearch {
    /// The record of the array: element type, buffer and byte offset, which never change.
    array: TypedArray,
    /// The raw 64 bits of the BigInt of the search value, or `None` for a value that no element
    /// can equal: not a BigInt, or one outside the range of the element type.
    bits: Option<u64>,
}

/// The raw 64 bits the BigInt `value` stands for in an array of `kind` (BigInt64 or BigUint64),
/// or `None` where it is outside the range of the type, so no element equals it: from -2^63 to
/// 2^63 - 1 for BigInt64, from 0 to 2^64 - 1 for BigUint64. The bits are made by
/// `swell_num::element::encode_bigint` (the low 64 bits of the two's complement) and read back
/// by `decode_bigint_bits`, as an element is.
fn bigint_bits(kind: ElementType, value: &BigInt) -> Option<u64> {
    let in_range = if kind == ElementType::BigInt64 {
        value.bit_len() <= 63
            || (value.is_negative()
                && value.bit_len() == 64
                && value.limbs().first() == Some(&(1_u64 << 63)))
    } else {
        !value.is_negative() && value.bit_len() <= 64
    };
    if !in_range {
        return None;
    }
    let mut raw = [0_u8; 8];
    encode_bigint(kind, value, true, &mut raw)?;
    decode_bigint_bits(kind, &raw, true)
}

/// The most code units of the decimal text of a 64-bit integer: 20 digits and a sign.
const MOST_DECIMAL_UNITS: usize = 21;

/// The decimal text of the raw 64 bits `bits` of an element of `kind`, read as a signed integer
/// for BigInt64 and as an unsigned one for BigUint64: the code units and how many are used.
fn bigint_text(kind: ElementType, bits: u64) -> ([u16; MOST_DECIMAL_UNITS], usize) {
    let (negative, mut rest) = if kind == ElementType::BigInt64 {
        let signed = bits.cast_signed();
        (signed < 0, signed.unsigned_abs())
    } else {
        (false, bits)
    };
    let mut units = [0_u16; MOST_DECIMAL_UNITS];
    let mut count = 0;
    loop {
        let digit = u8::try_from(rest % 10).map_or(0, u16::from);
        if let Some(unit) = units.get_mut(count) {
            *unit = u16::from(b'0') + digit;
        }
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if negative && let Some(unit) = units.get_mut(count) {
        *unit = u16::from(b'-');
        count += 1;
    }
    if let Some(written) = units.get_mut(..count) {
        written.reverse();
    }
    (units, count)
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file.
    pub(crate) fn run_search_builtin(
        &mut self,
        id: SearchBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Let taRecord be ? ValidateTypedArray(obj, seq-cst).
        // 3. Let length be TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(this)?;
        let length = witness.length();
        // The array is the this value, which the activation holds; the script a method calls
        // may drop every other reference to it, so it is kept for the steps all the same.
        let mark = self.keep(Value::Object(witness.object));
        let answer = match id {
            SearchBuiltin::At => self.typed_array_at(witness.object, length, argument(args, 0)),
            SearchBuiltin::Includes => self.typed_array_includes(witness.object, length, args),
            SearchBuiltin::IndexOf => self.typed_array_index_of(witness.object, length, args),
            SearchBuiltin::LastIndexOf => {
                self.typed_array_last_index_of(witness.object, length, args)
            }
            SearchBuiltin::Join => self.typed_array_join(witness.object, length, argument(args, 0)),
            SearchBuiltin::ToLocaleString => {
                self.typed_array_join_elements(witness.object, length, None, true)
            }
        };
        self.release(mark);
        answer
    }

    /// Steps 4 and 5 of `at`: 4. Let k be ? ToAbsoluteIndex(index, length). 5. If k < 0 or k ≥
    /// length, return undefined. 6. Return TypedArrayGetElement(obj, 𝔽(k)). The conversion may
    /// run script, so the element is read from the array as it is then. A test of `k > length`
    /// instead of `k ≥ length` changes no answer: the element read at `k = length` is
    /// `undefined` too.
    fn typed_array_at(
        &mut self,
        object: ObjectRef,
        length: usize,
        index: Value,
    ) -> Completion<Value> {
        let k = self.to_absolute_index(index, length as f64)?;
        if k < 0.0 || k >= length as f64 {
            return Ok(Value::Undefined);
        }
        self.typed_array_element_get(object, index_of_number(k))
    }

    /// The target of a search for `value` in the array `object`: for a BigInt array the 64 bits
    /// the value stands for, worked out once, so that no element is made a BigInt to be
    /// compared.
    fn search_target(&mut self, object: ObjectRef, value: Value) -> Completion<Search> {
        let Some(array) = self.typed_array_record(object) else {
            return Err(self.fault());
        };
        if !array.element.is_bigint() {
            return Ok(Search {
                value,
                bigint: None,
            });
        }
        let bits = match value {
            Value::BigInt(bigint) => match self.heap.bigint(bigint) {
                Ok(number) => bigint_bits(array.element, number),
                Err(_) => return Err(self.fault()),
            },
            _ => None,
        };
        Ok(Search {
            value,
            bigint: Some(BigIntSearch { array, bits }),
        })
    }

    /// The raw 64 bits of the element `index` of the BigInt array `object` as the buffer holds
    /// it now (the bytes TypedArrayGetElement would make a BigInt of), `None` for an index the
    /// buffer no longer holds (IsValidIntegerIndex is false).
    fn typed_array_element_bits(
        &mut self,
        object: ObjectRef,
        array: TypedArray,
        index: usize,
    ) -> Completion<Option<u64>> {
        if !self.is_valid_integer_index(object, index as f64)? {
            return Ok(None);
        }
        let size = array.element.size();
        let Some(byte_index) = index
            .checked_mul(size)
            .and_then(|bytes| bytes.checked_add(array.byte_offset))
        else {
            return Err(self.fault());
        };
        let Some(bytes) = self.read_bytes(array.buffer, byte_index, size) else {
            return Err(self.fault());
        };
        match decode_bigint_bits(array.element, bytes, true) {
            Some(bits) => Ok(Some(bits)),
            None => Err(self.fault()),
        }
    }

    /// Steps 4 to 7 of `includes`: 4. If length = 0, return false. 5. Let k be ?
    /// ToClampedIndex(fromIndex, length). 6. Repeat, while k < length: let elementK be
    /// TypedArrayGetElement(obj, 𝔽(k)); if SameValueZero(searchElement, elementK) is true,
    /// return true. The length stays the one of the start: an element the buffer lost reads as
    /// `undefined`.
    fn typed_array_includes(
        &mut self,
        object: ObjectRef,
        length: usize,
        args: &[Value],
    ) -> Completion<Value> {
        if length == 0 {
            return Ok(Value::Boolean(false));
        }
        let search = self.search_target(object, argument(args, 0))?;
        let start = self.to_clamped_index(argument(args, 1), length as f64)?;
        let mut index = index_of_number(start);
        while index < length {
            self.charge_steps(1)?;
            if self.typed_array_includes_at(object, index, search)? {
                return Ok(Value::Boolean(true));
            }
            index += 1;
        }
        Ok(Value::Boolean(false))
    }

    /// The body of the loop of `includes`: whether `search` is SameValueZero to the element
    /// `index`, `undefined` for an index the buffer lost.
    fn typed_array_includes_at(
        &mut self,
        object: ObjectRef,
        index: usize,
        search: Search,
    ) -> Completion<bool> {
        let Some(big) = search.bigint else {
            let element = self.typed_array_element_get(object, index)?;
            return self.same_value_zero(search.value, element);
        };
        Ok(
            match self.typed_array_element_bits(object, big.array, index)? {
                Some(bits) => big.bits == Some(bits),
                None => search.value == Value::Undefined,
            },
        )
    }

    /// Steps 4 to 7 of `indexOf`: 4. If length = 0, return -1𝔽. 5. Let k be ?
    /// ToClampedIndex(fromIndex, length). 6. Repeat, while k < length: if HasProperty(obj,
    /// ToString(𝔽(k))) is true, let elementK be TypedArrayGetElement(obj, 𝔽(k)) and, if
    /// IsStrictlyEqual(searchElement, elementK) is true, return 𝔽(k). 7. Return -1𝔽.
    fn typed_array_index_of(
        &mut self,
        object: ObjectRef,
        length: usize,
        args: &[Value],
    ) -> Completion<Value> {
        if length == 0 {
            return Ok(Value::Number(-1.0));
        }
        let search = self.search_target(object, argument(args, 0))?;
        let start = self.to_clamped_index(argument(args, 1), length as f64)?;
        let mut index = index_of_number(start);
        while index < length {
            self.charge_steps(1)?;
            if self.typed_array_has_element(object, index, search)? {
                return Ok(Value::Number(index as f64));
            }
            index += 1;
        }
        Ok(Value::Number(-1.0))
    }

    /// Steps 4 to 7 of `lastIndexOf`: 4. If length = 0, return -1𝔽. 5. If fromIndex is not
    /// present, let k be length - 1; else let k be min(? ToAbsoluteIndex(fromIndex, length),
    /// length - 1). 6. Repeat, while k ≥ 0, as `indexOf` (a step per index), k - 1. 7. Return
    /// -1𝔽. An undefined `fromIndex` is present. Starting at `length` where fromIndex is not
    /// present changes no answer: the first index is not valid and is skipped.
    fn typed_array_last_index_of(
        &mut self,
        object: ObjectRef,
        length: usize,
        args: &[Value],
    ) -> Completion<Value> {
        if length == 0 {
            return Ok(Value::Number(-1.0));
        }
        let search = self.search_target(object, argument(args, 0))?;
        let last = length as f64 - 1.0;
        let mut index = match args.get(1) {
            Some(&from) => self.to_absolute_index(from, length as f64)?.min(last),
            None => last,
        };
        while index >= 0.0 {
            self.charge_steps(1)?;
            if self.typed_array_has_element(object, index_of_number(index), search)? {
                return Ok(Value::Number(index));
            }
            index -= 1.0;
        }
        Ok(Value::Number(-1.0))
    }

    /// The body of the loops of `indexOf` and `lastIndexOf`: whether the index `index` is one
    /// the array holds now (HasProperty) and its element IsStrictlyEqual `search`.
    fn typed_array_has_element(
        &mut self,
        object: ObjectRef,
        index: usize,
        search: Search,
    ) -> Completion<bool> {
        if let Some(big) = search.bigint {
            return Ok(
                match self.typed_array_element_bits(object, big.array, index)? {
                    Some(bits) => big.bits == Some(bits),
                    None => false,
                },
            );
        }
        if !self.is_valid_integer_index(object, index as f64)? {
            return Ok(false);
        }
        let element = self.typed_array_element_get(object, index)?;
        self.is_strictly_equal(search.value, element)
    }

    /// Steps 4 and 5 of `join`: 4. If separator is undefined, let sep be ","; else let sep be ?
    /// ToString(separator). 5. Return ? JoinIndexedProperties(obj, length, sep). The separator
    /// is kept, and read in place each time it is appended (`None` stands for ",").
    fn typed_array_join(
        &mut self,
        object: ObjectRef,
        length: usize,
        separator: Value,
    ) -> Completion<Value> {
        let separator = match separator {
            Value::Undefined => None,
            separator => Some(self.to_string(separator)?),
        };
        let mark = self.kept.len();
        if let Some(separator) = separator {
            self.keep(Value::String(separator));
        }
        let joined = self.typed_array_join_elements(object, length, separator, false);
        self.release(mark);
        joined
    }

    /// JoinIndexedProperties ( obj, length, separator [ , methodName ] )
    /// (`#sec-joinindexedproperties`) of a TypedArray: a step per index, the result bounded by
    /// `string_length` and charged to the memory budget before each piece is copied. `locale`
    /// is the methodName "toLocaleString", with LocalizedListSeparator
    /// (`#sec-localizedlistseparator`), which is "," here. The elements are read with
    /// TypedArrayGetElement, an index the buffer lost reads as `undefined` and appends nothing.
    fn typed_array_join_elements(
        &mut self,
        object: ObjectRef,
        length: usize,
        separator: Option<StringRef>,
        locale: bool,
    ) -> Completion<Value> {
        let Some(array) = self.typed_array_record(object) else {
            return Err(self.fault());
        };
        let mut result = StringBuilder::new();
        let mut index = 0;
        while index < length {
            self.charge_steps(1)?;
            // a. If k > 0, set R to the string-concatenation of R and sep.
            if index > 0 {
                match separator {
                    Some(separator) => self.append_string(&mut result, separator)?,
                    None => self.append_units(&mut result, &[u16::from(b',')])?,
                }
            }
            // b. Let element be ? Get(O, ! ToString(𝔽(k))). c. If element is neither undefined
            // nor null, append its String.
            self.append_typed_array_index(&mut result, object, array, index, locale)?;
            index += 1;
        }
        Ok(Value::String(self.finish_string(result)?))
    }

    /// Steps b to d of JoinIndexedProperties for the element `index`. Without a methodName a
    /// BigInt element is written from its 64 bits ([`bigint_text`]) and no BigInt is made.
    fn append_typed_array_index(
        &mut self,
        result: &mut StringBuilder,
        object: ObjectRef,
        array: TypedArray,
        index: usize,
        locale: bool,
    ) -> Completion<()> {
        if !locale && array.element.is_bigint() {
            if let Some(bits) = self.typed_array_element_bits(object, array, index)? {
                let (units, count) = bigint_text(array.element, bits);
                if let Some(text) = units.get(..count) {
                    self.append_units(result, text)?;
                }
            }
            return Ok(());
        }
        let element = self.typed_array_element_get(object, index)?;
        if !matches!(element, Value::Undefined | Value::Null) {
            self.append_typed_array_element(result, element, locale)?;
        }
        Ok(())
    }

    /// Step 4.d of JoinIndexedProperties: append ? ToString(element), or with a methodName
    /// ? ToString(? Invoke(element, "toLocaleString")). A BigInt element is new and the calls
    /// run script: the element is kept across them.
    fn append_typed_array_element(
        &mut self,
        result: &mut StringBuilder,
        element: Value,
        locale: bool,
    ) -> Completion<()> {
        let mark = self.keep(element);
        let appended = self.append_typed_array_element_steps(result, element, locale);
        self.release(mark);
        appended
    }

    /// The steps of [`Agent::append_typed_array_element`], with the element kept.
    fn append_typed_array_element_steps(
        &mut self,
        result: &mut StringBuilder,
        element: Value,
        locale: bool,
    ) -> Completion<()> {
        let string = if locale {
            let answer = self.invoke_element_method(element)?;
            // ToString may call the answer's own methods, which hold it as their this value; it
            // is kept across the call all the same.
            let mark = self.keep(answer);
            let string = self.to_string(answer);
            self.release(mark);
            string?
        } else {
            self.to_string(element)?
        };
        let mark = self.keep(Value::String(string));
        let appended = self.append_string(result, string);
        self.release(mark);
        appended
    }

    /// Invoke ( element, "toLocaleString" ) (`#sec-invoke`) of an element, a Number or a BigInt:
    /// the method is the one GetV finds, the property of the prototype of the element's type
    /// with the element as the receiver, and no wrapper object is made to look it up.
    fn invoke_element_method(&mut self, element: Value) -> Completion<Value> {
        let prototype = match element {
            Value::BigInt(_) => Intrinsic::BigIntPrototype,
            _ => Intrinsic::NumberPrototype,
        };
        let prototype = self.current_intrinsic(prototype)?;
        let key = self.name_key("toLocaleString")?;
        let method = self.internal_get(prototype, key, element)?;
        self.call_value(method, element, &[])
    }
}

/// Define the six functions of this file on `%TypedArray.prototype%` (`target`) of the realm
/// being made, in the order `at`, `includes`, `indexOf`, `lastIndexOf`, `join`,
/// `toLocaleString`.
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, length, id) in [
        ("at", 1, SearchBuiltin::At),
        ("includes", 1, SearchBuiltin::Includes),
        ("indexOf", 1, SearchBuiltin::IndexOf),
        ("lastIndexOf", 1, SearchBuiltin::LastIndexOf),
        ("join", 1, SearchBuiltin::Join),
        ("toLocaleString", 0, SearchBuiltin::ToLocaleString),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            length,
            BuiltinId::TypedArray(TypedArrayBuiltin::Search(id)),
        )?;
    }
    Ok(())
}

/// 23.2.3.34 %TypedArray%.prototype.toString ( ): "The initial value of the "toString"
/// property is %Array.prototype.toString%": the own property `toString` of `array_prototype`,
/// read once, defined on `target` as the same function object. The realm being made has no
/// intrinsics table until the walk ends, so the two prototypes are handed over by the walk.
pub(crate) fn install_to_string<H: Host>(
    agent: &mut Agent<H>,
    array_prototype: ObjectRef,
    target: ObjectRef,
) -> Completion<()> {
    let key = agent.name_key("toString")?;
    let Value::Object(to_string) = agent.get(array_prototype, key)? else {
        return Err(agent.fault());
    };
    agent.define_builtin_property(target, "toString", Value::Object(to_string))
}

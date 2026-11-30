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
//! (HasProperty). Every element a loop visits charges one step before it is read. What a method
//! holds across script (the typed array, the strings it reads) is on the kept stack.

use crate::builtins::object::argument;
use crate::builtins::string::StringBuilder;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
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
        // The array is the this value, which the caller holds; the script a method calls may
        // drop every other reference to it, so it is kept for the steps.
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
    /// run script, so the element is read from the array as it is then.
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
        let search = argument(args, 0);
        if length == 0 {
            return Ok(Value::Boolean(false));
        }
        let start = self.to_clamped_index(argument(args, 1), length as f64)?;
        let mut index = index_of_number(start);
        while index < length {
            self.charge_steps(1)?;
            let element = self.typed_array_element_get(object, index)?;
            if self.same_value_zero(search, element)? {
                return Ok(Value::Boolean(true));
            }
            index += 1;
        }
        Ok(Value::Boolean(false))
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
        let search = argument(args, 0);
        if length == 0 {
            return Ok(Value::Number(-1.0));
        }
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
    /// -1𝔽. An undefined `fromIndex` is present.
    fn typed_array_last_index_of(
        &mut self,
        object: ObjectRef,
        length: usize,
        args: &[Value],
    ) -> Completion<Value> {
        let search = argument(args, 0);
        if length == 0 {
            return Ok(Value::Number(-1.0));
        }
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
        search: Value,
    ) -> Completion<bool> {
        if !self.is_valid_integer_index(object, index as f64)? {
            return Ok(false);
        }
        let element = self.typed_array_element_get(object, index)?;
        self.is_strictly_equal(search, element)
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
    /// (`#sec-localizedlistseparator`), which is "," here. The elements are read with TypedArrayGetElement, an index the buffer
    /// lost reads as `undefined` and appends nothing.
    fn typed_array_join_elements(
        &mut self,
        object: ObjectRef,
        length: usize,
        separator: Option<StringRef>,
        locale: bool,
    ) -> Completion<Value> {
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
            // b. Let element be ? Get(O, ! ToString(𝔽(k))).
            let element = self.typed_array_element_get(object, index)?;
            // c. If element is neither undefined nor null, append its String.
            if !matches!(element, Value::Undefined | Value::Null) {
                self.append_typed_array_element(&mut result, element, locale)?;
            }
            index += 1;
        }
        Ok(Value::String(self.finish_string(result)?))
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
            let key = self.name_key("toLocaleString")?;
            let answer = self.invoke(element, key, &[])?;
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

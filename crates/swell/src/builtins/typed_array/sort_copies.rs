//! `sort`, `toReversed`, `toSorted` and `with` of `%TypedArray.prototype%` (ECMA-262 23.2.3.29,
//! `#sec-%typedarray%.prototype.sort`; 23.2.3.32, `#sec-%typedarray%.prototype.toreversed`;
//! 23.2.3.33, `#sec-%typedarray%.prototype.tosorted`; 23.2.3.36,
//! `#sec-%typedarray%.prototype.with`) with CompareTypedArrayElements (23.2.4.8,
//! `#sec-comparetypedarrayelements`) and SortIndexedProperties (`#sec-sortindexedproperties`),
//! written by `story:typed-array-sort-and-copies`. The functions are installed on
//! `%TypedArray.prototype%` by [`install`], in the order `sort`, `toReversed`, `toSorted`,
//! `with`.
//!
//! A sort reads the elements of the array into a [`ChargedVec`] of [`Item`]s, the raw numeric
//! each element holds, so that no handle is held across a comparator: a Number or a 64-bit
//! integer that a BigInt element stands for is made into a value only for the call of the
//! comparator, kept for the call, and for the write. The sort is a stable merge sort, bottom up,
//! through a second list of as many items, which is charged before the sort starts; a step is
//! charged for each element read (before the list is made), for each comparison, for each
//! element a pass moves and for each element written. A comparator may detach, shrink or grow the
//! buffer: the values are written with TypedArraySetElement, which checks the index against the
//! array as it is then.

use swell_num::bigint::BigInt;
use swell_num::element::{ElementType, decode_bigint_bits, decode_number};

use crate::builtins::object::argument;
use crate::heap::accounting::ChargedVec;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::object::builtin_function::BuiltinId;
use crate::object::typed_array::TypedArray;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

use super::TypedArrayBuiltin;

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortCopiesBuiltin {
    /// `%TypedArray%.prototype.sort ( comparator )` (23.2.3.29).
    Sort,
    /// `%TypedArray%.prototype.toReversed ( )` (23.2.3.32).
    ToReversed,
    /// `%TypedArray%.prototype.toSorted ( comparator )` (23.2.3.33).
    ToSorted,
    /// `%TypedArray%.prototype.with ( index, value )` (23.2.3.36).
    With,
}

/// An element a sort holds: the Number the element is, or the integer a BigInt element is. A list
/// of these holds nothing the collector needs to see.
#[derive(Clone, Copy, Debug)]
enum Item {
    /// An element of a type whose content type is Number.
    Number(f64),
    /// An element of `BigInt64Array`.
    Signed(i64),
    /// An element of `BigUint64Array`.
    Unsigned(u64),
}

/// The order of CompareTypedArrayElements ( x, y, comparator ) (23.2.4.8) with no comparator:
/// numeric, NaN last, `-0` before `+0`: -1, 0 or 1.
fn default_order(x: Item, y: Item) -> f64 {
    match (x, y) {
        (Item::Number(x), Item::Number(y)) => {
            // 2. If x is NaN and y is NaN, return +0. 3. If x is NaN, return 1. 4. If y is NaN,
            // return -1.
            if x.is_nan() {
                return if y.is_nan() { 0.0 } else { 1.0 };
            }
            if y.is_nan() {
                return -1.0;
            }
            // 5. If x < y, return -1. 6. If x > y, return 1. 7. If x is -0 and y is +0, return
            // -1. 8. If x is +0 and y is -0, return 1. 9. Return +0.
            if x < y {
                -1.0
            } else if x > y {
                1.0
            } else if x == 0.0 && y == 0.0 {
                match (x.is_sign_negative(), y.is_sign_negative()) {
                    (true, false) => -1.0,
                    (false, true) => 1.0,
                    _ => 0.0,
                }
            } else {
                0.0
            }
        }
        (Item::Signed(x), Item::Signed(y)) => ordering_value(x.cmp(&y)),
        (Item::Unsigned(x), Item::Unsigned(y)) => ordering_value(x.cmp(&y)),
        // The two elements of one array are of one type.
        _ => 0.0,
    }
}

/// -1, 0 or 1 for an ordering.
fn ordering_value(ordering: core::cmp::Ordering) -> f64 {
    match ordering {
        core::cmp::Ordering::Less => -1.0,
        core::cmp::Ordering::Equal => 0.0,
        core::cmp::Ordering::Greater => 1.0,
    }
}

/// The item at `index` of `list`; a place past its end is an engine bug.
fn item_at<H: Host>(agent: &mut Agent<H>, list: &[Item], index: usize) -> Completion<Item> {
    match list.get(index) {
        Some(&item) => Ok(item),
        None => Err(agent.fault()),
    }
}

/// Put `item` at `index` of `list`; a place past its end is an engine bug.
fn put_item<H: Host>(
    agent: &mut Agent<H>,
    list: &mut [Item],
    index: usize,
    item: Item,
) -> Completion<()> {
    match list.get_mut(index) {
        Some(slot) => {
            *slot = item;
            Ok(())
        }
        None => Err(agent.fault()),
    }
}

/// Step 4 of SortIndexedProperties ( obj, len, SortCompare, holes )
/// (`#sec-sortindexedproperties`): "Sort items using an implementation-defined sequence of calls
/// to SortCompare." A stable merge sort, bottom up, of `items` through `buffer`, a list of as
/// many items: each pass merges runs of `width` from one list into the other, the left item
/// first unless SortCompare answers that it is greater, so equal items keep their order. A step
/// for each comparison and for each element a pass moves; the sorted items end in `items`. An
/// abrupt completion of the comparator stops the sort where it stands.
fn merge_sort<H: Host>(
    agent: &mut Agent<H>,
    items: &mut [Item],
    buffer: &mut [Item],
    comparator: Value,
) -> Completion<()> {
    let count = items.len();
    if count < 2 {
        return Ok(());
    }
    let mut source = items;
    let mut target = buffer;
    let mut flipped = false;
    let mut width: usize = 1;
    while width < count {
        let mut low = 0;
        while low < count {
            let middle = low.saturating_add(width).min(count);
            let high = middle.saturating_add(width).min(count);
            let (mut left, mut right) = (low, middle);
            let mut out = low;
            while left < middle || right < high {
                agent.charge_steps(1)?;
                let take_right = if left == middle {
                    true
                } else if right == high {
                    false
                } else {
                    agent.charge_steps(1)?;
                    let x = item_at(agent, source, left)?;
                    let y = item_at(agent, source, right)?;
                    agent.compare_typed_array_elements(x, y, comparator)? > 0.0
                };
                let from = if take_right { &mut right } else { &mut left };
                let item = item_at(agent, source, *from)?;
                *from = from.saturating_add(1);
                put_item(agent, target, out, item)?;
                out = out.saturating_add(1);
            }
            low = high;
        }
        core::mem::swap(&mut source, &mut target);
        flipped = !flipped;
        width = width.saturating_mul(2);
    }
    // After an odd number of passes the sorted items are in the buffer: copied back, a step each.
    if flipped {
        for index in 0..count {
            agent.charge_steps(1)?;
            let item = item_at(agent, source, index)?;
            put_item(agent, target, index, item)?;
        }
    }
    Ok(())
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file; not inlined, so that the frame of
    /// `run_typed_array_builtin` does not grow with its arms.
    #[inline(never)]
    pub(crate) fn run_sort_copies_builtin(
        &mut self,
        id: SortCopiesBuiltin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            SortCopiesBuiltin::Sort => {
                // 1. If comparator is not undefined and IsCallable(comparator) is false, throw a
                // TypeError exception.
                let comparator = argument(args, 0);
                self.check_typed_array_comparator(comparator, "sort")?;
                self.typed_copies_scope(|agent| agent.typed_sort_steps(this, comparator))
            }
            SortCopiesBuiltin::ToSorted => {
                // 1. The same check as `sort`'s step 1.
                let comparator = argument(args, 0);
                self.check_typed_array_comparator(comparator, "toSorted")?;
                self.typed_copies_scope(|agent| agent.typed_to_sorted_steps(this, comparator))
            }
            SortCopiesBuiltin::ToReversed => {
                self.typed_copies_scope(|agent| agent.typed_to_reversed_steps(this))
            }
            SortCopiesBuiltin::With => self.typed_copies_scope(|agent| {
                agent.typed_with_steps(this, argument(args, 0), argument(args, 1))
            }),
        }
    }

    /// Run `body`, then drop what it kept, whatever its completion.
    fn typed_copies_scope(
        &mut self,
        body: impl FnOnce(&mut Self) -> Completion<Value>,
    ) -> Completion<Value> {
        let mark = self.kept.len();
        let answer = body(self);
        self.release(mark);
        answer
    }

    /// Step 1 of `sort` and `toSorted`: "If comparator is not undefined and IsCallable(comparator)
    /// is false, throw a TypeError exception."
    fn check_typed_array_comparator(&mut self, comparator: Value, method: &str) -> Completion<()> {
        if comparator != Value::Undefined && !self.is_callable(comparator)? {
            let message =
                alloc::format!("%TypedArray%.prototype.{method}: the comparator is not a function");
            return Err(self.throw_error(ErrorKind::TypeError, &message));
        }
        Ok(())
    }

    /// Steps 2 to 8 of `%TypedArray%.prototype.sort` (`#sec-%typedarray%.prototype.sort`), the
    /// comparator checked. `this` and the comparator are held by the activation.
    fn typed_sort_steps(&mut self, this: Value, comparator: Value) -> Completion<Value> {
        // 2. Let obj be the this value. 3. Let taRecord be ? ValidateTypedArray(obj, seq-cst).
        // 4. Let length be TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(this)?;
        let length = witness.length();
        // 7. Let sortedList be ? SortIndexedProperties(obj, length, sortCompare,
        // read-through-holes).
        let sorted = self.typed_sorted_items(witness.array, length, comparator)?;
        // 8. Let j be 0. 9. Repeat, while j < length, a. Perform ! TypedArraySetElement(obj, 𝔽(j),
        // sortedList[j]). The array is read again for each index: a comparator may have
        // detached, shrunk or grown the buffer.
        self.typed_sort_write_items(witness.object, &sorted)?;
        // 10. Return obj.
        Ok(this)
    }

    /// Steps 2 to 9 of `%TypedArray%.prototype.toSorted` (`#sec-%typedarray%.prototype.tosorted`),
    /// the comparator checked; the result array is kept from its creation.
    fn typed_to_sorted_steps(&mut self, this: Value, comparator: Value) -> Completion<Value> {
        // 3. Let taRecord be ? ValidateTypedArray(obj, seq-cst). 4. Let length be
        // TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(this)?;
        let length = witness.length();
        // 5. Let resultArray be ? TypedArrayCreateSameType(obj, length).
        let result = self.typed_array_create_same_type(witness.object, length)?;
        self.keep(Value::Object(result));
        // 7. Let sortedList be ? SortIndexedProperties(obj, length, sortCompare,
        // read-through-holes).
        let sorted = self.typed_sorted_items(witness.array, length, comparator)?;
        // 8. Let j be 0. 9. Repeat, while j < length, Perform ! TypedArraySetElement(resultArray,
        // 𝔽(j), sortedList[j]).
        self.typed_sort_write_items(result, &sorted)?;
        // 10. Return resultArray.
        Ok(Value::Object(result))
    }

    /// Steps 2 to 9 of `%TypedArray%.prototype.toReversed`
    /// (`#sec-%typedarray%.prototype.toreversed`); the result array is kept from its creation.
    fn typed_to_reversed_steps(&mut self, this: Value) -> Completion<Value> {
        // 2. Let taRecord be ? ValidateTypedArray(obj, seq-cst). 3. Let length be
        // TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(this)?;
        let length = witness.length();
        // 4. Let resultArray be ? TypedArrayCreateSameType(obj, length).
        let result = self.typed_array_create_same_type(witness.object, length)?;
        self.keep(Value::Object(result));
        // 5. Let k be 0. 6. Repeat, while k < length, a. Let from be length - k - 1. b. Let
        // fromValue be TypedArrayGetElement(obj, 𝔽(from)). c. Perform ! TypedArraySetElement(
        // resultArray, 𝔽(k), fromValue).
        for k in 0..length {
            self.charge_steps(1)?;
            let from = length.saturating_sub(k).saturating_sub(1);
            let mark = self.kept.len();
            let value = self.typed_array_element_get(witness.object, from)?;
            self.keep(value);
            let done = self.typed_array_element_set(result, k, value);
            self.release(mark);
            done?;
        }
        // 7. Return resultArray.
        Ok(Value::Object(result))
    }

    /// Steps 2 to 12 of `%TypedArray%.prototype.with` (`#sec-%typedarray%.prototype.with`): the
    /// value converted and the result array are kept.
    fn typed_with_steps(&mut self, this: Value, index: Value, value: Value) -> Completion<Value> {
        // 2. Let taRecord be ? ValidateTypedArray(obj, seq-cst). 3. Let length be
        // TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(this)?;
        let length = witness.length();
        // 4. Let actualIndex be ? ToAbsoluteIndex(index, length).
        let actual = self.to_absolute_index(index, length as f64)?;
        // 5. If obj.[[ContentType]] is bigint, let numericValue be ? ToBigInt(value). 6. Else,
        // let numericValue be ? ToNumber(value).
        let numeric = if witness.array.element.is_bigint() {
            Value::BigInt(self.to_bigint(value)?)
        } else {
            Value::Number(self.to_number(value)?)
        };
        self.keep(numeric);
        // 7. If IsValidIntegerIndex(obj, 𝔽(actualIndex)) is false, throw a RangeError exception:
        // the array as the conversions left it.
        if !self.is_valid_integer_index(witness.object, actual)? {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "%TypedArray%.prototype.with: the index is out of range",
            ));
        }
        // 8. Let resultArray be ? TypedArrayCreateSameType(obj, length).
        let result = self.typed_array_create_same_type(witness.object, length)?;
        self.keep(Value::Object(result));
        // 9. Let k be 0. 10. Repeat, while k < length, a. If k = actualIndex, let fromValue be
        // numericValue. b. Else, let fromValue be TypedArrayGetElement(obj, 𝔽(k)). d. Perform ?
        // TypedArraySetElement(resultArray, 𝔽(k), fromValue).
        for k in 0..length {
            self.charge_steps(1)?;
            let mark = self.kept.len();
            let from = if k as f64 == actual {
                numeric
            } else {
                self.typed_array_element_get(witness.object, k)?
            };
            self.keep(from);
            let done = self.typed_array_element_set(result, k, from);
            self.release(mark);
            done?;
        }
        // 11. Return resultArray.
        Ok(Value::Object(result))
    }

    /// SortIndexedProperties ( obj, len, SortCompare, read-through-holes )
    /// (`#sec-sortindexedproperties`) for a TypedArray: the `length` elements of the array
    /// described by `array`, which no script has touched yet, sorted. A step for each element
    /// is charged before the list of them is made, and the list and the buffer of the merge are
    /// charged to the memory budget by their capacity before they are made.
    fn typed_sorted_items(
        &mut self,
        array: TypedArray,
        length: usize,
        comparator: Value,
    ) -> Completion<ChargedVec<Item>> {
        self.charge_steps(u64::try_from(length).unwrap_or(u64::MAX))?;
        let mut items = self.new_charged_vec::<Item>(length)?;
        let size = array.element.size();
        for index in 0..length {
            let byte_index = index
                .checked_mul(size)
                .and_then(|bytes| bytes.checked_add(array.byte_offset));
            let Some(byte_index) = byte_index else {
                return Err(self.fault());
            };
            let item = self.typed_sort_read_item(array, byte_index)?;
            items.push(item).map_err(|_| self.fault())?;
        }
        if length >= 2 {
            let mut buffer = self.new_charged_vec::<Item>(length)?;
            for &item in &items {
                buffer.push(item).map_err(|_| self.fault())?;
            }
            merge_sort(self, &mut items, &mut buffer, comparator)?;
        }
        Ok(items)
    }

    /// The element of `array` at `byte_index` of its buffer, as the raw numeric of its type.
    fn typed_sort_read_item(&mut self, array: TypedArray, byte_index: usize) -> Completion<Item> {
        let element = array.element;
        let Some(bytes) = self.read_bytes(array.buffer, byte_index, element.size()) else {
            return Err(self.fault());
        };
        let item = match element {
            ElementType::BigInt64 => decode_bigint_bits(element, bytes, true)
                .map(|bits| Item::Signed(bits.cast_signed())),
            ElementType::BigUint64 => decode_bigint_bits(element, bytes, true).map(Item::Unsigned),
            _ => decode_number(element, bytes, true).map(Item::Number),
        };
        match item {
            Some(item) => Ok(item),
            None => Err(self.fault()),
        }
    }

    /// The value of `item`: a Number, or a BigInt that is made and charged.
    fn typed_sort_item_value(&mut self, item: Item) -> Completion<Value> {
        let made = match item {
            Item::Number(number) => return Ok(Value::Number(number)),
            Item::Signed(integer) => BigInt::from_i64(integer),
            Item::Unsigned(integer) => BigInt::from_u64(integer),
        };
        let Ok(made) = made else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        Ok(Value::BigInt(self.new_bigint(made, false)?))
    }

    /// Steps 8 and 9 of `sort` and 8 and 9 of `toSorted`: TypedArraySetElement(`target`, 𝔽(j),
    /// sortedList[j]) for each j, a step each. The value of a BigInt element is kept while it is
    /// written.
    fn typed_sort_write_items(&mut self, target: ObjectRef, sorted: &[Item]) -> Completion<()> {
        for (index, &item) in sorted.iter().enumerate() {
            self.charge_steps(1)?;
            let mark = self.kept.len();
            let value = self.typed_sort_item_value(item)?;
            self.keep(value);
            let done = self.typed_array_element_set(target, index, value);
            self.release(mark);
            done?;
        }
        Ok(())
    }

    /// CompareTypedArrayElements ( x, y, comparator ) (`#sec-comparetypedarrayelements`): with a
    /// comparator, ? ToNumber(? Call(comparator, undefined, « x, y »)) with NaN as +0; with
    /// none, [`default_order`]. The values of x and y are made for the call and kept for it.
    fn compare_typed_array_elements(
        &mut self,
        x: Item,
        y: Item,
        comparator: Value,
    ) -> Completion<f64> {
        if comparator == Value::Undefined {
            return Ok(default_order(x, y));
        }
        let mark = self.kept.len();
        let compared = self.typed_sort_call_comparator(x, y, comparator);
        self.release(mark);
        compared
    }

    /// The call of a comparator of CompareTypedArrayElements, what it keeps released by the
    /// caller.
    fn typed_sort_call_comparator(
        &mut self,
        x: Item,
        y: Item,
        comparator: Value,
    ) -> Completion<f64> {
        let x = self.typed_sort_item_value(x)?;
        self.keep(x);
        let y = self.typed_sort_item_value(y)?;
        self.keep(y);
        // 1. a. Let result be ? ToNumber(? Call(comparator, undefined, « x, y »)).
        let result = self.call_value(comparator, Value::Undefined, &[x, y])?;
        let result = self.to_number(result)?;
        // b. If result is NaN, return +0𝔽. c. Return result.
        Ok(if result.is_nan() { 0.0 } else { result })
    }
}

/// Define the functions of this file on `%TypedArray.prototype%` (`target`) of the realm being
/// made, in the order of their clauses: `sort` (length 1), `toReversed` (0), `toSorted` (1) and
/// `with` (2).
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    target: ObjectRef,
) -> Completion<()> {
    for (name, length, id) in [
        ("sort", 1, SortCopiesBuiltin::Sort),
        ("toReversed", 0, SortCopiesBuiltin::ToReversed),
        ("toSorted", 1, SortCopiesBuiltin::ToSorted),
        ("with", 2, SortCopiesBuiltin::With),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            length,
            BuiltinId::TypedArray(TypedArrayBuiltin::SortCopies(id)),
        )?;
    }
    Ok(())
}

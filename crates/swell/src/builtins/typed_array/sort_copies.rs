//! `sort`, `toReversed`, `toSorted` and `with` of `%TypedArray.prototype%` (ECMA-262 23.2.3.29,
//! `#sec-%typedarray%.prototype.sort`; 23.2.3.32, `#sec-%typedarray%.prototype.toreversed`;
//! 23.2.3.33, `#sec-%typedarray%.prototype.tosorted`; 23.2.3.36,
//! `#sec-%typedarray%.prototype.with`) with CompareTypedArrayElements (23.2.4.8,
//! `#sec-comparetypedarrayelements`) and SortIndexedProperties (`#sec-sortindexedproperties`),
//! written by `story:typed-array-sort-and-copies`. The functions are installed on
//! `%TypedArray.prototype%` by [`install`], in the order `sort`, `toReversed`, `toSorted`,
//! `with`.
//!
//! A sort reads the elements of the array into a [`ChargedVec`] of 64-bit words, the raw numeric
//! each element holds ([`pack`]), so that no handle is held across a comparator. The sort is a
//! stable merge sort, bottom up, through a second list of as many words, which is charged before
//! the sort starts; a step is charged for each element read (before the list is made), for each
//! comparison, for each element a pass moves and for each element written. A comparator may
//! detach, shrink or grow the buffer: the items are written as the bytes of the element, at the
//! indices that are valid as the array is then, which is what TypedArraySetElement does.
//!
//! A BigInt value (an object of the heap) is made in one place only,
//! `typed_sort_call_comparator`, as an argument of the call of a comparator; the encoders take a
//! transient number of `swell_num` that no collector sees. The budget holds there because a call
//! is a safe point: the garbage of the BigInts of the calls before it is collected there, whereas
//! a loop that makes a BigInt for each element and runs no call holds all of them until it ends
//! (a `BigInt64Array` of 65,536 elements under 4 MiB ended in `Terminated(MemoryBudget)` that
//! way). So the write of a sort, `toReversed` and `with` move the bytes of the elements (the
//! encoders of `set_value_in_buffer`, or a copy of the bytes) and make no value; `with` writes the
//! one converted value as a value. The lists of the sort hold 64 bits for each element, since
//! they count as live heap and so raise the size of the garbage a collection waits for (the
//! trigger is the larger of the live bytes and 1 MiB). The two `keep`s of the arguments of a
//! comparator (`keep(x)`, `keep(y)`) stay as a guard and no test can turn their removal red: the
//! activation's `this` and arguments already root the values, and no safe point lies between
//! their making and the call. The removal of the keep of the result of `toReversed` is equivalent
//! the same way: no call runs in its loop, so nothing collects there. So is the removal of the
//! NaN to +0 of the answer of a comparator: the merge asks only whether the answer is greater than
//! zero, which a NaN is not.

use swell_num::bigint::BigInt;
use swell_num::element::{
    ElementType, decode_bigint_bits, decode_number, encode_bigint, encode_number,
};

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

/// An element a sort works on: the Number the element is, or the integer a BigInt element is.
#[derive(Clone, Copy, Debug)]
enum Item {
    /// An element of a type whose content type is Number.
    Number(f64),
    /// An element of `BigInt64Array`.
    Signed(i64),
    /// An element of `BigUint64Array`.
    Unsigned(u64),
}

/// What the items of one array are; the lists of a sort hold them as 64 bits ([`pack`]), so that
/// the two lists of a sort take 16 bytes for each element and hold nothing the collector needs to
/// see.
#[derive(Clone, Copy, Debug)]
enum Content {
    /// The elements of a type whose content type is Number.
    Number,
    /// The elements of `BigInt64Array`.
    Signed,
    /// The elements of `BigUint64Array`.
    Unsigned,
}

/// The content of the elements of `element`.
fn content_of(element: ElementType) -> Content {
    match element {
        ElementType::BigInt64 => Content::Signed,
        ElementType::BigUint64 => Content::Unsigned,
        _ => Content::Number,
    }
}

/// The 64 bits a list holds for `item`.
fn pack(item: Item) -> u64 {
    match item {
        Item::Number(number) => number.to_bits(),
        Item::Signed(integer) => integer.cast_unsigned(),
        Item::Unsigned(integer) => integer,
    }
}

/// The item of `content` that `bits` hold, as [`pack`] made them.
fn unpack(content: Content, bits: u64) -> Item {
    match content {
        Content::Number => Item::Number(f64::from_bits(bits)),
        Content::Signed => Item::Signed(bits.cast_signed()),
        Content::Unsigned => Item::Unsigned(bits),
    }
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

/// The 64 bits at `index` of `list`; a place past its end is an engine bug.
fn item_at<H: Host>(agent: &mut Agent<H>, list: &[u64], index: usize) -> Completion<u64> {
    match list.get(index) {
        Some(&item) => Ok(item),
        None => Err(agent.fault()),
    }
}

/// Put `item` at `index` of `list`; a place past its end is an engine bug.
fn put_item<H: Host>(
    agent: &mut Agent<H>,
    list: &mut [u64],
    index: usize,
    item: u64,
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
    items: &mut [u64],
    buffer: &mut [u64],
    content: Content,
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
                    let x = unpack(content, item_at(agent, source, left)?);
                    let y = unpack(content, item_at(agent, source, right)?);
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
        // No script runs between the creation of the result and the end of the loop, so the bytes
        // of element `from` are what the Get and the Set of the clause move.
        for k in 0..length {
            self.charge_steps(1)?;
            let from = length.saturating_sub(k).saturating_sub(1);
            self.typed_copy_element(witness.object, from, result, k)?;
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
        // The one converted value is written as a value; the bytes of every other element are
        // copied.
        for k in 0..length {
            self.charge_steps(1)?;
            if k as f64 == actual {
                self.typed_array_element_set(result, k, numeric)?;
            } else {
                self.typed_copy_element(witness.object, k, result, k)?;
            }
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
    ) -> Completion<ChargedVec<u64>> {
        self.charge_steps(u64::try_from(length).unwrap_or(u64::MAX))?;
        let mut items = self.new_charged_vec::<u64>(length)?;
        let size = array.element.size();
        for index in 0..length {
            let byte_index = index
                .checked_mul(size)
                .and_then(|bytes| bytes.checked_add(array.byte_offset));
            let Some(byte_index) = byte_index else {
                return Err(self.fault());
            };
            let item = pack(self.typed_sort_read_item(array, byte_index)?);
            items.push(item).map_err(|_| self.fault())?;
        }
        if length >= 2 {
            let mut buffer = self.new_charged_vec::<u64>(length)?;
            for &item in &items {
                buffer.push(item).map_err(|_| self.fault())?;
            }
            let content = content_of(array.element);
            merge_sort(self, &mut items, &mut buffer, content, comparator)?;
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

    /// The value of `item`: a Number, or a BigInt that is made and charged. Called for the
    /// arguments of a comparator only.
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

    /// The byte index in the buffer of element `index` of `array`:
    /// (index x elementSize) + byteOffset.
    fn typed_element_byte_index(&mut self, array: TypedArray, index: usize) -> Completion<usize> {
        index
            .checked_mul(array.element.size())
            .and_then(|bytes| bytes.checked_add(array.byte_offset))
            .ok_or_else(|| self.fault())
    }

    /// NumericToRawBytes ( type, value, true ) (`#sec-numerictorawbytes`) of `item`, by the
    /// element codecs [`Agent::set_value_in_buffer`] takes: the bytes of the element in the first
    /// `size()` places of `raw`, with no value made.
    fn typed_sort_item_bytes(
        &mut self,
        element: ElementType,
        item: Item,
        raw: &mut [u8; 8],
    ) -> Completion<()> {
        let encoded = match item {
            Item::Number(number) => encode_number(element, number, true, raw),
            Item::Signed(integer) => match BigInt::from_i64(integer) {
                Ok(made) => encode_bigint(element, &made, true, raw),
                Err(_) => return Err(self.terminate(Termination::MemoryBudget)),
            },
            Item::Unsigned(integer) => match BigInt::from_u64(integer) {
                Ok(made) => encode_bigint(element, &made, true, raw),
                Err(_) => return Err(self.terminate(Termination::MemoryBudget)),
            },
        };
        match encoded {
            Some(()) => Ok(()),
            None => Err(self.fault()),
        }
    }

    /// Steps 8 and 9 of `sort` and 8 and 9 of `toSorted`: TypedArraySetElement(`target`, 𝔽(j),
    /// sortedList[j]) for each j, a step each. The bytes of the item are written where the index
    /// is valid as the array is then (a comparator may have detached or shrunk the buffer: the
    /// clause writes nothing there, and neither does this). No value is made.
    fn typed_sort_write_items(&mut self, target: ObjectRef, sorted: &[u64]) -> Completion<()> {
        let Some(array) = self.typed_array_record(target) else {
            return Err(self.fault());
        };
        let size = array.element.size();
        for (index, &item) in sorted.iter().enumerate() {
            self.charge_steps(1)?;
            // The index is below 2^53, so the conversion is exact.
            if !self.is_valid_integer_index(target, index as f64)? {
                continue;
            }
            let mut raw = [0_u8; 8];
            self.typed_sort_item_bytes(
                array.element,
                unpack(content_of(array.element), item),
                &mut raw,
            )?;
            let at = self.typed_element_byte_index(array, index)?;
            let written = match raw.get(..size) {
                Some(bytes) => self.write_bytes(array.buffer, at, bytes),
                None => false,
            };
            if !written {
                return Err(self.fault());
            }
        }
        Ok(())
    }

    /// TypedArraySetElement(`target`, 𝔽(`to`), TypedArrayGetElement(`source`, 𝔽(`from`))) for two
    /// arrays of one element type with no script run between the two, as the loops of
    /// `toReversed` and `with` have it: the bytes of the element are copied, no value is made. A
    /// `from` that is not valid reads as `undefined`, as the clause's Get does, and that is
    /// written as a value.
    fn typed_copy_element(
        &mut self,
        source: ObjectRef,
        from: usize,
        target: ObjectRef,
        to: usize,
    ) -> Completion<()> {
        let (Some(from_array), Some(to_array)) = (
            self.typed_array_record(source),
            self.typed_array_record(target),
        ) else {
            return Err(self.fault());
        };
        // The index is below 2^53, so the conversion is exact.
        if !self.is_valid_integer_index(source, from as f64)? {
            return self.typed_array_element_set(target, to, Value::Undefined);
        }
        let size = from_array.element.size();
        let from_at = self.typed_element_byte_index(from_array, from)?;
        let to_at = self.typed_element_byte_index(to_array, to)?;
        let mut raw = [0_u8; 8];
        let piece = raw.get_mut(..size);
        let bytes = self.read_bytes(from_array.buffer, from_at, size);
        let (Some(piece), Some(bytes)) = (piece, bytes) else {
            return Err(self.fault());
        };
        piece.copy_from_slice(bytes);
        if to_array.element.size() != size || !self.write_bytes(to_array.buffer, to_at, piece) {
            return Err(self.fault());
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

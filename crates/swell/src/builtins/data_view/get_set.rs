//! The `get` and `set` methods of `%DataView.prototype%` (`getBigInt64` to `setUint32`,
//! 25.3.4.5 to 25.3.4.26, `#sec-properties-of-the-dataview-prototype-object`), all through
//! GetViewValue (`#sec-getviewvalue`) and SetViewValue (`#sec-setviewvalue`) of 25.3.1.5 and
//! 25.3.1.6.
//!
//! The bytes are read and written by the one pair [`Agent::get_value_from_buffer`] and
//! [`Agent::set_value_in_buffer`] of `builtins/typed_array/create.rs`, with the byte order the
//! call names. A method touches at most 8 bytes and charges one step. The only allocation is
//! the BigInt of `getBigInt64` and `getBigUint64`, charged as [`Agent::new_bigint`] charges it.
//!
//! The view and the arguments are held by the activation of the call. Every conversion
//! (`ToIndex`, `ToNumber`, `ToBigInt`) can run script that detaches, shrinks or grows the
//! buffer, so the buffer, the offset and the length are read from the view after the last
//! conversion, never before it.

use super::DataViewBuiltin;
use crate::builtins::Method;
use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};
use swell_num::element::ElementType;

/// The builtins of this file, by their steps: the `get` and the `set` method of one element
/// type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GetSetBuiltin {
    /// `DataView.prototype.get<Type> ( byteOffset [ , littleEndian ] )` (25.3.4.5 to 25.3.4.15).
    Get(ElementType),
    /// `DataView.prototype.set<Type> ( byteOffset, value [ , littleEndian ] )` (25.3.4.16 to
    /// 25.3.4.26).
    Set(ElementType),
}

/// The methods of `%DataView.prototype%` between the accessors and `@@toStringTag`, in the order
/// of the clauses: the eleven `get` methods (each "length" 1), then the eleven `set` methods
/// (each "length" 2).
const METHODS: &[Method<GetSetBuiltin>] = &[
    ("getBigInt64", 1, GetSetBuiltin::Get(ElementType::BigInt64)),
    (
        "getBigUint64",
        1,
        GetSetBuiltin::Get(ElementType::BigUint64),
    ),
    ("getFloat16", 1, GetSetBuiltin::Get(ElementType::Float16)),
    ("getFloat32", 1, GetSetBuiltin::Get(ElementType::Float32)),
    ("getFloat64", 1, GetSetBuiltin::Get(ElementType::Float64)),
    ("getInt8", 1, GetSetBuiltin::Get(ElementType::Int8)),
    ("getInt16", 1, GetSetBuiltin::Get(ElementType::Int16)),
    ("getInt32", 1, GetSetBuiltin::Get(ElementType::Int32)),
    ("getUint8", 1, GetSetBuiltin::Get(ElementType::Uint8)),
    ("getUint16", 1, GetSetBuiltin::Get(ElementType::Uint16)),
    ("getUint32", 1, GetSetBuiltin::Get(ElementType::Uint32)),
    ("setBigInt64", 2, GetSetBuiltin::Set(ElementType::BigInt64)),
    (
        "setBigUint64",
        2,
        GetSetBuiltin::Set(ElementType::BigUint64),
    ),
    ("setFloat16", 2, GetSetBuiltin::Set(ElementType::Float16)),
    ("setFloat32", 2, GetSetBuiltin::Set(ElementType::Float32)),
    ("setFloat64", 2, GetSetBuiltin::Set(ElementType::Float64)),
    ("setInt8", 2, GetSetBuiltin::Set(ElementType::Int8)),
    ("setInt16", 2, GetSetBuiltin::Set(ElementType::Int16)),
    ("setInt32", 2, GetSetBuiltin::Set(ElementType::Int32)),
    ("setUint8", 2, GetSetBuiltin::Set(ElementType::Uint8)),
    ("setUint16", 2, GetSetBuiltin::Set(ElementType::Uint16)),
    ("setUint32", 2, GetSetBuiltin::Set(ElementType::Uint32)),
];

/// The name of the method's type, as the clause writes it after `get` and `set`: the text of an
/// error message. `Uint8Clamped` has no method; it answers the name of its constructor.
fn type_name(element: ElementType) -> &'static str {
    match element {
        ElementType::Int8 => "Int8",
        ElementType::Uint8 => "Uint8",
        ElementType::Uint8Clamped => "Uint8Clamped",
        ElementType::Int16 => "Int16",
        ElementType::Uint16 => "Uint16",
        ElementType::Int32 => "Int32",
        ElementType::Uint32 => "Uint32",
        ElementType::BigInt64 => "BigInt64",
        ElementType::BigUint64 => "BigUint64",
        ElementType::Float16 => "Float16",
        ElementType::Float32 => "Float32",
        ElementType::Float64 => "Float64",
    }
}

/// Define [`METHODS`] on `prototype`, a method each ({ [[Writable]]: true, [[Enumerable]]:
/// false, [[Configurable]]: true }).
pub(super) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    prototype: ObjectRef,
) -> Completion<()> {
    agent.define_group_methods(making, prototype, METHODS, |id| {
        BuiltinId::DataView(DataViewBuiltin::GetSet(id))
    })
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file (25.3.4.5 to 25.3.4.26): a `get` method is
    /// "Let view be the this value. Return ? GetViewValue(view, byteOffset, littleEndian,
    /// type)" (the one-byte types pass `true`: they have no `littleEndian` parameter), a `set`
    /// method the same with `SetViewValue` and its `value`.
    pub(super) fn run_get_set_builtin(
        &mut self,
        id: GetSetBuiltin,
        this: Value,
        args: &[Value],
    ) -> Completion<Value> {
        let index = argument(args, 0);
        match id {
            GetSetBuiltin::Get(element) => {
                let little_endian = if element.size() == 1 {
                    Value::Boolean(true)
                } else {
                    argument(args, 1)
                };
                get_view_value(self, this, index, little_endian, element)
            }
            GetSetBuiltin::Set(element) => {
                let little_endian = if element.size() == 1 {
                    Value::Boolean(true)
                } else {
                    argument(args, 2)
                };
                set_view_value(self, this, index, argument(args, 1), little_endian, element)?;
                Ok(Value::Undefined)
            }
        }
    }
}

/// The checks of GetViewValue and SetViewValue after the conversions (steps 5 to 11 and 7 to 13):
/// the view is read again now, since script of a conversion may have detached, shrunk or grown
/// its buffer. Answers the buffer and the index of the first byte, or the `TypeError` of a view
/// out of bounds, or the `RangeError` of an index past its end.
fn bytes_of_view<H: Host>(
    agent: &mut Agent<H>,
    view: ObjectRef,
    get_index: u64,
    element: ElementType,
    verb: &str,
) -> Completion<(ObjectRef, usize)> {
    // Let viewOffset be view.[[ByteOffset]]. Let viewRecord be
    // MakeDataViewWithBufferWitnessRecord(view, unordered). If IsViewOutOfBounds(viewRecord) is
    // true, throw a TypeError exception. Let viewSize be GetViewByteLength(viewRecord): the one
    // read of the view answers both (`None` is out of bounds).
    let Some(view_size) = agent.view_byte_length(view) else {
        let message = alloc::format!(
            "Cannot perform DataView.prototype.{verb}{} on a detached or out of bounds view",
            type_name(element)
        );
        return Err(agent.throw_error(ErrorKind::TypeError, &message));
    };
    let Some((buffer, view_offset)) = agent
        .data_view_ref(view)
        .map(|record| (record.buffer, record.byte_offset))
    else {
        return Err(agent.fault());
    };
    // Let elementSize be the Element Size value specified in Table 71 for Element Type type. If
    // getIndex + elementSize > viewSize, throw a RangeError exception. (getIndex is at most
    // 2^53 - 1, so the sum fits a u64.)
    let end = get_index.saturating_add(element.size() as u64);
    if end > u64::try_from(view_size).unwrap_or(u64::MAX) {
        return Err(agent.throw_error(
            ErrorKind::RangeError,
            "Offset is outside the bounds of the DataView",
        ));
    }
    // Let bufferIndex be getIndex + viewOffset. The index is below the view's size and the view
    // is inside the buffer, so the sum is a position in the block.
    let Some(buffer_index) = usize::try_from(get_index)
        .ok()
        .and_then(|index| index.checked_add(view_offset))
    else {
        return Err(agent.throw_error(
            ErrorKind::RangeError,
            "Offset is outside the bounds of the DataView",
        ));
    };
    Ok((buffer, buffer_index))
}

/// GetViewValue ( view, requestIndex, isLittleEndian, type ) (`#sec-getviewvalue`), for a
/// `view` that is any value. One step is charged; the BigInt of a 64-bit type is charged to the
/// memory budget by [`Agent::get_value_from_buffer`].
pub(crate) fn get_view_value<H: Host>(
    agent: &mut Agent<H>,
    view: Value,
    request_index: Value,
    is_little_endian: Value,
    element: ElementType,
) -> Completion<Value> {
    agent.charge_steps(1)?;
    // 1. Perform ? RequireInternalSlot(view, [[DataView]]). 2. Assert: view has a
    // [[ViewedArrayBuffer]] internal slot.
    let method = alloc::format!("DataView.prototype.get{}", type_name(element));
    let view = agent.data_view_of(view, &method)?;
    // 3. Let getIndex be ? ToIndex(requestIndex).
    let get_index = agent.to_index(request_index)?;
    // 4. Set isLittleEndian to ToBoolean(isLittleEndian).
    let little_endian = agent.to_boolean(is_little_endian)?;
    // 5. to 11. The bounds, read after the conversions.
    let (buffer, buffer_index) = bytes_of_view(agent, view, get_index, element, "get")?;
    // 12. Return GetValueFromBuffer(view.[[ViewedArrayBuffer]], bufferIndex, type, false,
    // unordered, isLittleEndian).
    agent.get_value_from_buffer(buffer, buffer_index, element, little_endian)
}

/// SetViewValue ( view, requestIndex, isLittleEndian, type, value ) (`#sec-setviewvalue`), for a
/// `view` that is any value. One step is charged. The conversion of `value` (3 and 4) runs
/// before `ToBoolean(isLittleEndian)` as the clause orders it; `ToBoolean` runs no script, so
/// the order cannot be seen.
pub(crate) fn set_view_value<H: Host>(
    agent: &mut Agent<H>,
    view: Value,
    request_index: Value,
    value: Value,
    is_little_endian: Value,
    element: ElementType,
) -> Completion<()> {
    agent.charge_steps(1)?;
    // 1. Perform ? RequireInternalSlot(view, [[DataView]]). 2. Assert: view has a
    // [[ViewedArrayBuffer]] internal slot.
    let method = alloc::format!("DataView.prototype.set{}", type_name(element));
    let view = agent.data_view_of(view, &method)?;
    // 3. Let getIndex be ? ToIndex(requestIndex).
    let get_index = agent.to_index(request_index)?;
    // 4. If IsBigIntElementType(type) is true, let numberValue be ? ToBigInt(value). 5. Else, let
    // numberValue be ? ToNumber(value). The BigInt is used before any allocation: nothing
    // below allocates until the bytes are written.
    let number = if element.is_bigint() {
        Value::BigInt(agent.to_bigint(value)?)
    } else {
        Value::Number(agent.to_number(value)?)
    };
    // 6. Set isLittleEndian to ToBoolean(isLittleEndian).
    let little_endian = agent.to_boolean(is_little_endian)?;
    // 7. to 13. The bounds, read after the conversions.
    let (buffer, buffer_index) = bytes_of_view(agent, view, get_index, element, "set")?;
    // 14. Perform SetValueInBuffer(view.[[ViewedArrayBuffer]], bufferIndex, type, numberValue,
    // false, unordered, isLittleEndian). 15. Return unused.
    agent.set_value_in_buffer(buffer, buffer_index, element, number, little_endian)
}

#[cfg(test)]
mod tests {
    use super::GetSetBuiltin;
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{self, NoHooks};
    use crate::value::Value;
    use crate::{Outcome, Parsed, Source};
    use swell_num::element::ElementType;

    /// The String that `source` answers, in a fresh agent and realm.
    fn answer(source: &str) -> alloc::string::String {
        let (mut agent, realm): (Agent<NoHooks>, _) = test_host::agent_with_realm();
        test_host::enter(&mut agent, &realm);
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(source), None)
        else {
            panic!("{source} did not parse");
        };
        let Ok(Outcome::Normal(root)) = agent.evaluate_script(&script) else {
            panic!("{source} did not complete");
        };
        let Ok(Value::String(string)) = agent.heap.roots.get(&root) else {
            panic!("{source} did not answer a String");
        };
        let units = agent.string_units_for_tests(string).unwrap();
        alloc::string::String::from_utf16_lossy(&units)
    }

    /// A `get` and a `set` charge one step each, whether they answer or throw: the counter of
    /// the agent moves by one over a direct call of the steps of each.
    #[test]
    fn each_method_charges_one_step() {
        let (mut agent, realm): (Agent<NoHooks>, _) = test_host::agent_with_realm();
        test_host::enter(&mut agent, &realm);
        let Ok(Parsed::Parsed(script)) = agent.parse_script(
            &realm,
            Source::Utf8("new DataView(new ArrayBuffer(8))"),
            None,
        ) else {
            panic!("the view did not parse");
        };
        let Ok(Outcome::Normal(root)) = agent.evaluate_script(&script) else {
            panic!("the view was not made");
        };
        let Ok(view) = agent.heap.roots.get(&root) else {
            panic!("the view is not in the root");
        };
        let zero = Value::Number(0.0);
        let past = Value::Number(8.0);
        for (id, args) in [
            (GetSetBuiltin::Get(ElementType::Int8), [zero, zero, zero]),
            (GetSetBuiltin::Get(ElementType::Int8), [past, zero, zero]),
            (GetSetBuiltin::Set(ElementType::Float64), [zero, zero, zero]),
            (GetSetBuiltin::Set(ElementType::Float64), [past, zero, zero]),
        ] {
            let before = agent.steps;
            let _ = agent.run_get_set_builtin(id, view, &args);
            assert_eq!(agent.steps - before, 1, "{id:?}");
        }
    }

    /// The view, its buffer and the value of a call are held across the script of a conversion
    /// that allocates (so that a collection at a safe point can run) and that detaches, shrinks
    /// or writes the buffer: the range check reads the buffer again after the script, and the
    /// BigInt that a `get` makes is read back whole.
    #[test]
    fn a_view_and_its_buffer_are_held_across_a_conversion_that_allocates_and_resizes() {
        let source = r#"
var out = [];
function churn() { var a = []; for (var i = 0; i < 40; i++) a.push({ i: i, s: 'x' + i }); return a.length; }
var b = new ArrayBuffer(8, { maxByteLength: 16 });
var v = new DataView(b, 2);
try { v.setInt32(0, { valueOf() { churn(); b.resize(4); return 1; } }); out.push('none'); } catch (e) { out.push(e.name); }
b.resize(8);
try { v.getUint8({ valueOf() { churn(); b.transfer(); return 0; } }); out.push('none'); } catch (e) { out.push(e.name); }
var c = new ArrayBuffer(16);
var w = new DataView(c);
w.setBigInt64(8, { valueOf() { churn(); return 2n ** 63n - 1n; } }, true);
out.push(String(w.getBigInt64(8, true)));
out.push(String(w.getBigUint64(8, true)));
out.push(String(w.getUint32(8, true)));
out.join(',')
"#;
        assert_eq!(
            answer(source),
            "RangeError,TypeError,9223372036854775807,9223372036854775807,4294967295"
        );
    }
}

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
//! The text of an error is made where it is thrown; a call that answers makes no String.
//! Two orders cannot be seen and no test tells them apart: `ToBoolean` runs no script, so the
//! bounds of a `get` may be read before or after it; and the `littleEndian` of a one-byte type
//! has no effect on its one byte.
//!
//! The view and the arguments are held by the activation of the call. Every conversion
//! (`ToIndex`, `ToNumber`, `ToBigInt`) can run script that detaches, shrinks or grows the
//! buffer, so the buffer, the offset and the length are read from the view after the last
//! conversion, never before it.

use super::DataViewBuiltin;
use crate::builtins::Method;
use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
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

/// `? RequireInternalSlot(view, [[DataView]])` (`#sec-requireinternalslot`) for the method
/// `verb` + the type's name: the DataView, or a `TypeError` whose text names the method. The
/// text is made where the error is thrown, so a call that answers allocates nothing for it.
fn this_view<H: Host>(
    agent: &mut Agent<H>,
    view: Value,
    verb: &'static str,
    element: ElementType,
) -> Completion<ObjectRef> {
    if let Value::Object(object) = view
        && agent.data_view_ref(object).is_some()
    {
        return Ok(object);
    }
    let message = alloc::format!(
        "DataView.prototype.{verb}{} requires that 'this' be a DataView",
        type_name(element)
    );
    Err(agent.throw_error(ErrorKind::TypeError, &message))
}

/// The `RangeError` of an index past the end of the view, naming the method; made where it is
/// thrown.
fn out_of_range<H: Host>(agent: &mut Agent<H>, verb: &'static str, element: ElementType) -> Abrupt {
    let message = alloc::format!(
        "DataView.prototype.{verb}{}: offset is outside the bounds of the DataView",
        type_name(element)
    );
    agent.throw_error(ErrorKind::RangeError, &message)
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
    verb: &'static str,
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
        return Err(out_of_range(agent, verb, element));
    }
    // Let bufferIndex be getIndex + viewOffset. The index is below the view's size and the view
    // is inside the buffer, so the sum is a position in the block.
    let Some(buffer_index) = usize::try_from(get_index)
        .ok()
        .and_then(|index| index.checked_add(view_offset))
    else {
        return Err(out_of_range(agent, verb, element));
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
    let view = this_view(agent, view, "get", element)?;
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
    let view = this_view(agent, view, "set", element)?;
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
    use crate::host::limits::Limits;
    use crate::value::Value;
    use crate::{Outcome, Parsed, Source, Termination};
    use swell_num::element::ElementType;

    /// The churn of a conversion: objects made while the conversion runs, so that a collection
    /// at a safe point has garbage to free and slots to reuse.
    fn churn_count() -> usize {
        if cfg!(feature = "collect-every-safe-point") {
            8
        } else {
            300
        }
    }

    /// The step of the loops over a table of edge values: every case in the default mode, every
    /// sixth with a collection at every safe point, where the bytes of a case do not depend on the
    /// collection and a script that makes this many calls costs seconds.
    fn stride() -> usize {
        if cfg!(feature = "collect-every-safe-point") {
            20
        } else {
            1
        }
    }

    /// The divisor of the iterations of a loop of a script (`DIV`): 1 in the default mode, 5 with
    /// a collection at every safe point, where each iteration costs far more.
    fn divisor() -> usize {
        if cfg!(feature = "collect-every-safe-point") {
            5
        } else {
            1
        }
    }

    /// The steps of the entry of the loop that must end in the step budget: 20,000 in the default
    /// mode and 4,000 with a collection at every safe point, where each call costs far more.
    fn steps_before_the_budget() -> u64 {
        if cfg!(feature = "collect-every-safe-point") {
            4_000
        } else {
            20_000
        }
    }

    /// The helpers of every script: `eq` and `thr` record a failed check in `fails`, which the
    /// script answers (empty when all held). `CHURN` and `STRIDE` are replaced by `run`.
    const PRELUDE: &str = r#"
var fails = []; var STRIDE = STRIDEN; var DIV = DIVN;
function eq(name, got, want) { if (!Object.is(got, want)) fails.push(name + ':' + String(got) + '!=' + String(want)); }
function thr(name, f, want) { var r; try { f(); r = 'none'; } catch (e) { r = e.name; } if (r !== want) fails.push(name + ':' + r + '!=' + want); }
function hex(u, n) { var s = ''; for (var i = 0; i < n; i++) s += (u[i] < 16 ? '0' : '') + u[i].toString(16); return s; }
function zero(u) { for (var i = 0; i < u.length; i++) u[i] = 0; }
function churn() { var a = []; for (var i = 0; i < CHURN; i++) a.push({ i: i, s: 'x' + i }); return a.length; }
"#;

    fn run(source: &str) -> alloc::string::String {
        let full = alloc::format!(
            "{}\ntry {{\n{}\n}} catch (e) {{ fails.push('THROW ' + e.name + ': ' + e.message); }}\nfails.join('|')",
            PRELUDE
                .replace("CHURN", &alloc::format!("{}", churn_count()))
                .replace("STRIDEN", &alloc::format!("{}", stride()))
                .replace("DIVN", &alloc::format!("{}", divisor())),
            source
        );
        let (mut agent, realm): (Agent<NoHooks>, _) = test_host::agent_with_realm();
        test_host::enter(&mut agent, &realm);
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(&full), None)
        else {
            panic!("{source} did not parse");
        };
        let outcome = agent.evaluate_script(&script);
        let Ok(Outcome::Normal(root)) = outcome else {
            match outcome {
                Ok(Outcome::Throw(_)) => panic!("threw: {source}"),
                Ok(Outcome::Terminated(why)) => panic!("terminated {why:?}"),
                _ => panic!("did not complete: {source}"),
            }
        };
        let Ok(Value::String(string)) = agent.heap.roots.get(&root) else {
            panic!("{source} did not answer a String");
        };
        let units = agent.string_units_for_tests(string).unwrap();
        alloc::string::String::from_utf16_lossy(&units)
    }

    fn clean(source: &str) {
        assert_eq!(run(source), "", "{source}");
    }

    #[test]
    fn set_converts_the_index_then_the_value_and_checks_the_view_after_both() {
        clean(
            r#"
var log = [];
function o(n, v) { return { valueOf() { log.push(n); return v; } }; }
function lg(name, want) { eq(name, log.join(), want); log = []; }
var b = new ArrayBuffer(8), v = new DataView(b);
v.setInt8(o('i', 0), o('v', 1)); lg('number', 'i,v');
v.setBigInt64(o('i', 0), { valueOf() { log.push('v'); return 1n; } }); lg('bigint', 'i,v');
thr('neg', () => v.setInt8(-1, o('v', 1)), 'RangeError'); lg('neg', '');
thr('negobj', () => v.setInt8(o('i', -1), o('v', 1)), 'RangeError'); lg('negobj', 'i');
thr('inf', () => v.setFloat64(Infinity, o('v', 1)), 'RangeError'); lg('inf', '');
thr('infobj', () => v.setBigInt64(o('i', Infinity), { valueOf() { log.push('v'); return 1n; } }), 'RangeError'); lg('infobj', 'i');
thr('2^53', () => v.setInt8(2 ** 53, o('v', 1)), 'RangeError'); lg('2^53', '');
thr('past', () => v.setInt8(o('i', 8), o('v', 1)), 'RangeError'); lg('past', 'i,v');
thr('pastBig', () => v.setBigInt64(o('i', 1), { valueOf() { log.push('v'); return 1n; } }), 'RangeError'); lg('pastBig', 'i,v');
var call = (f, t) => thr('this', () => f.call(t, o('i', 0), o('v', 1)), 'TypeError');
call(DataView.prototype.setInt8, {}); lg('this{}', '');
call(DataView.prototype.setInt8, undefined); lg('thisU', '');
call(DataView.prototype.setFloat32, b); lg('thisBuf', '');
call(DataView.prototype.setFloat64, new Uint8Array(8)); lg('thisTA', '');
call(DataView.prototype.setInt8, DataView.prototype); lg('thisProto', '');
call(DataView.prototype.setBigUint64, Object.create(v)); lg('thisInherit', '');
thr('thisGet', () => DataView.prototype.getInt8.call(DataView.prototype, o('i', 0)), 'TypeError'); lg('thisGetProto', '');
thr('thisGetNum', () => DataView.prototype.getInt32.call(5, o('i', 0)), 'TypeError'); lg('thisGetNum', '');
var b2 = new ArrayBuffer(8), v2 = new DataView(b2);
thr('detV', () => v2.setInt8(o('i', 0), { valueOf() { log.push('v'); b2.transfer(); return 1; } }), 'TypeError'); lg('detV', 'i,v');
var b3 = new ArrayBuffer(8), v3 = new DataView(b3);
thr('detI', () => v3.setInt8({ valueOf() { log.push('i'); b3.transfer(); return 0; } }, o('v', 1)), 'TypeError'); lg('detI', 'i,v');
var b4 = new ArrayBuffer(8), v4 = new DataView(b4);
thr('detPast', () => v4.setInt8({ valueOf() { log.push('i'); b4.transfer(); return 100; } }, o('v', 1)), 'TypeError'); lg('detPast', 'i,v');
var b5 = new ArrayBuffer(8), v5 = new DataView(b5);
thr('detBig', () => v5.setBigInt64({ valueOf() { log.push('i'); b5.transfer(); return 0; } }, { valueOf() { log.push('v'); return 7n; } }), 'TypeError'); lg('detBig', 'i,v');
var b6 = new ArrayBuffer(8), v6 = new DataView(b6);
b6.transfer();
thr('preDet', () => v6.setInt8(o('i', 0), o('v', 1)), 'TypeError'); lg('preDet', 'i,v');
thr('preDetNeg', () => v6.setInt8(o('i', -1), o('v', 1)), 'RangeError'); lg('preDetNeg', 'i');
thr('preDetPast', () => v6.setInt8(o('i', 100), o('v', 1)), 'TypeError'); lg('preDetPast', 'i,v');
thr('preDetGet', () => v6.getInt8(o('i', 0)), 'TypeError'); lg('preDetGet', 'i');
thr('preDetGetNeg', () => v6.getInt8(o('i', -1)), 'RangeError'); lg('preDetGetNeg', 'i');
thr('numToBig', () => v.setBigInt64(o('i', 0), 1), 'TypeError'); log = [];
thr('numToBigLog', () => v.setBigInt64(o('i', 0), { valueOf() { log.push('v'); return 1; } }), 'TypeError'); lg('numToBigLog', 'i,v');
thr('bigToNum', () => v.setInt8(o('i', 0), 1n), 'TypeError'); log = [];
thr('bigToNumObj', () => v.setInt8(o('i', 0), { valueOf() { log.push('v'); return 1n; } }), 'TypeError'); lg('bigToNumObj', 'i,v');
thr('bigToNumNegIdx', () => v.setInt8(-1, 1n), 'RangeError');
thr('numToBigNegIdx', () => v.setBigInt64(-1, 1), 'RangeError');
thr('bigPastIdxNum', () => v.setBigInt64(100, 1), 'TypeError');
thr('numPastIdxBig', () => v.setInt8(100, 1n), 'TypeError');
thr('undefToBig', () => v.setBigInt64(0, undefined), 'TypeError');
thr('nullToBig', () => v.setBigInt64(0, null), 'TypeError');
thr('symToBig', () => v.setBigInt64(0, Symbol()), 'TypeError');
thr('symToNum', () => v.setInt8(0, Symbol()), 'TypeError');
thr('badStrToBig', () => v.setBigInt64(0, '1.5'), 'SyntaxError');
thr('badStrToBig2', () => v.setBigInt64(0, 'x'), 'SyntaxError');
thr('index throws', () => v.setInt8({ valueOf() { throw new RangeError('x'); } }, o('v', 1)), 'RangeError'); lg('ithrow', '');
thr('value throws', () => v.setInt8(o('i', 0), { valueOf() { throw new SyntaxError('x'); } }), 'SyntaxError'); lg('vthrow', 'i');
thr('get index throws', () => v.getInt8({ valueOf() { throw new SyntaxError('x'); } }), 'SyntaxError');
thr('getthis', () => DataView.prototype.getInt8.call(b, o('i', 0)), 'TypeError'); lg('getthis', '');
thr('get past', () => v.getInt8(o('i', 8)), 'RangeError'); lg('getpast', 'i');
var b7 = new ArrayBuffer(8), v7 = new DataView(b7);
thr('getdet', () => v7.getInt8({ valueOf() { log.push('i'); b7.transfer(); return 0; } }), 'TypeError'); lg('getdet', 'i');
thr('getdetbig', () => new DataView(new ArrayBuffer(8)).getBigInt64({ valueOf() { return 8; } }), 'RangeError');
"#,
        );
    }

    #[test]
    fn every_type_encodes_its_edge_values_in_both_byte_orders() {
        clean(
            r#"
var b = new ArrayBuffer(16), v = new DataView(b), u = new Uint8Array(b);
function put(m, n, val, le) { zero(u); v[m](0, val, le); return hex(u, n); }
var int = [
  ['setInt8', 1, [[-128, '80'], [127, '7f'], [128, '80'], [-129, '7f'], [255, 'ff'], [256, '00'], [-0, '00'], [NaN, '00'], [Infinity, '00'], [-Infinity, '00'], [1.9, '01'], [-1.9, 'ff'], [-0.9, '00'], [2 ** 53, '00'], [2 ** 53 + 2, '02'], ['7', '07'], [true, '01'], [null, '00'], [undefined, '00'], ['0x10', '10'], [[5], '05']]],
  ['setUint8', 1, [[-128, '80'], [127, '7f'], [128, '80'], [-129, '7f'], [255, 'ff'], [256, '00'], [-1, 'ff'], [1e20, '00'], [4294967297, '01']]],
  ['setInt16', 2, [[-32768, '8000'], [32767, '7fff'], [32768, '8000'], [-32769, '7fff'], [65535, 'ffff'], [65536, '0000'], [-1, 'ffff'], [0.5, '0000'], [-0.5, '0000'], [NaN, '0000'], [-Infinity, '0000'], [4294967297, '0001']]],
  ['setUint16', 2, [[-32768, '8000'], [65535, 'ffff'], [65536, '0000'], [-1, 'ffff'], [65537, '0001'], [-65537, 'ffff']]],
  ['setInt32', 4, [[-2147483648, '80000000'], [2147483647, '7fffffff'], [2147483648, '80000000'], [-2147483649, '7fffffff'], [4294967295, 'ffffffff'], [4294967296, '00000000'], [-1, 'ffffffff'], [4294967295.9, 'ffffffff'], [2 ** 53, '00000000'], [2 ** 53 + 2, '00000002'], [-(2 ** 53) - 2, 'fffffffe'], [1e20, '63100000'], [Infinity, '00000000']]],
  ['setUint32', 4, [[-2147483648, '80000000'], [4294967295, 'ffffffff'], [4294967296, '00000000'], [4294967297, '00000001'], [-1, 'ffffffff'], [NaN, '00000000'], [-0, '00000000']]],
];
for (var k = 0; k < int.length; k++) {
  var m = int[k][0], n = int[k][1], cases = int[k][2];
  for (var j = 0; j < cases.length; j += STRIDE) {
    var val = cases[j][0], be = cases[j][1];
    var le = ''; for (var q = n - 1; q >= 0; q--) le += be.substr(q * 2, 2);
    eq(m + '(' + String(val) + ') default', put(m, n, val), be);
    eq(m + '(' + String(val) + ') false', put(m, n, val, false), be);
    eq(m + '(' + String(val) + ') true', put(m, n, val, true), n == 1 ? be : le);
  }
}
var f = [
  ['setFloat32', 4, [[1, '3f800000'], [-0, '80000000'], [Infinity, '7f800000'], [-Infinity, 'ff800000'], [3.4028234663852886e38, '7f7fffff'], [3.4028235677973366e38, '7f800000'], [3.4028235677973362e38, '7f7fffff'], [1.401298464324817e-45, '00000001'], [7.006492321624085e-46, '00000000'], [7.006492321624087e-46, '00000001'], [1e-46, '00000000'], [-1e-46, '80000000'], [1.1754943508222875e-38, '00800000'], [16777217, '4b800000'], [16777219, '4b800002'], [5e-324, '00000000']]],
  ['setFloat64', 8, [[1, '3ff0000000000000'], [-0, '8000000000000000'], [Infinity, '7ff0000000000000'], [-Infinity, 'fff0000000000000'], [5e-324, '0000000000000001'], [Number.MAX_VALUE, '7fefffffffffffff'], [0.1, '3fb999999999999a'], [-2, 'c000000000000000']]],
  ['setFloat16', 2, [[1, '3c00'], [-0, '8000'], [0, '0000'], [65504, '7bff'], [65519.99, '7bff'], [65520, '7c00'], [65536, '7c00'], [Infinity, '7c00'], [-Infinity, 'fc00'], [-65520, 'fc00'], [5.960464477539063e-8, '0001'], [2.98023223876953125e-8, '0000'], [2.9802322387695316e-8, '0001'], [6.103515625e-5, '0400'], [6.097555160522461e-5, '03ff'], [6.100535392761231e-5, '0400'], [1.00048828125, '3c00'], [1.00146484375, '3c02'], [1.0004882812509095, '3c01'], [1.0004882812490905, '3c00'], [0.5, '3800'], [-1, 'bc00'], [1e-10, '0000'], [2.9802322387695312e-8 * 3, '0002'], [1.5 * 5.960464477539063e-8, '0002'], [2.5 * 5.960464477539063e-8, '0002'], [3.5 * 5.960464477539063e-8, '0004']]],
];
for (var k = 0; k < f.length; k++) {
  var m = f[k][0], n = f[k][1], cases = f[k][2];
  for (var j = 0; j < cases.length; j += STRIDE) {
    var val = cases[j][0], be = cases[j][1];
    var le = ''; for (var q = n - 1; q >= 0; q--) le += be.substr(q * 2, 2);
    eq(m + '(' + String(val) + ') default', put(m, n, val), be);
    eq(m + '(' + String(val) + ') true', put(m, n, val, true), le);
  }
}
var big = [
  ['setBigInt64', [[0n, '0000000000000000'], [-1n, 'ffffffffffffffff'], [2n ** 63n - 1n, '7fffffffffffffff'], [2n ** 63n, '8000000000000000'], [-(2n ** 63n), '8000000000000000'], [-(2n ** 63n) - 1n, '7fffffffffffffff'], [2n ** 64n, '0000000000000000'], [2n ** 64n + 5n, '0000000000000005'], [2n ** 200n + 1n, '0000000000000001'], [-(2n ** 200n) - 1n, 'ffffffffffffffff'], ['18446744073709551617', '0000000000000001'], ['0x10000000000000002', '0000000000000002'], [true, '0000000000000001'], [false, '0000000000000000'], ['', '0000000000000000'], [' 12 ', '000000000000000c'], [-(2n ** 64n), '0000000000000000'], [-(2n ** 64n) - 1n, 'ffffffffffffffff']]],
  ['setBigUint64', [[-1n, 'ffffffffffffffff'], [2n ** 64n - 1n, 'ffffffffffffffff'], [2n ** 64n, '0000000000000000'], [2n ** 63n, '8000000000000000'], [-(2n ** 63n), '8000000000000000']]],
];
for (var k = 0; k < big.length; k++) {
  var m = big[k][0], cases = big[k][1];
  for (var j = 0; j < cases.length; j += STRIDE) {
    var val = cases[j][0], be = cases[j][1];
    if (be === '') continue;
    var le = ''; for (var q = 7; q >= 0; q--) le += be.substr(q * 2, 2);
    eq(m + '(' + String(val) + ') default', put(m, 8, val), be);
    eq(m + '(' + String(val) + ') true', put(m, 8, val, true), le);
  }
}
"#,
        );
    }

    #[test]
    fn every_type_reads_its_edge_bytes_in_both_byte_orders() {
        clean(
            r#"
var b = new ArrayBuffer(16), v = new DataView(b), u = new Uint8Array(b);
zero(u); u[0] = 255; u[1] = 255; u[2] = 255; u[3] = 255; u[4] = 255; u[5] = 255; u[6] = 255; u[7] = 255;
eq('gB64', v.getBigInt64(0), -1n); eq('gBU64', v.getBigUint64(0), 2n ** 64n - 1n);
eq('gB64 type', typeof v.getBigInt64(0), 'bigint');
zero(u); u[0] = 128;
eq('gB64min', v.getBigInt64(0), -(2n ** 63n)); eq('gBU64hi', v.getBigUint64(0), 2n ** 63n);
eq('gB64min le', v.getBigInt64(0, true), 128n); eq('gBU64 le', v.getBigUint64(0, true), 128n);
zero(u); u[7] = 128;
eq('le min', v.getBigInt64(0, true), -(2n ** 63n)); eq('le max u', v.getBigUint64(0, true), 2n ** 63n);
zero(u); u[0] = 0x80;
eq('gI8', v.getInt8(0), -128); eq('gU8', v.getUint8(0), 128); eq('gI8le', v.getInt8(0, false), -128); eq('gI8le2', v.getInt8(0, true), -128); eq('gU8 {}', v.getUint8(0, {}), 128);
eq('gI16', v.getInt16(0), -32768); eq('gI16le', v.getInt16(0, true), 128); eq('gU16', v.getUint16(0), 32768);
eq('gI32', v.getInt32(0), -2147483648); eq('gU32', v.getUint32(0), 2147483648); eq('gU32le', v.getUint32(0, true), 128);
eq('gI32le', v.getInt32(0, true), 128);
zero(u); u[0] = 0xff; u[1] = 0xff; u[2] = 0xff; u[3] = 0xff;
eq('gI32 -1', v.getInt32(0), -1); eq('gU32 max', v.getUint32(0), 4294967295); eq('gI16 -1', v.getInt16(0), -1); eq('gU16 max', v.getUint16(0), 65535);
eq('gI8 -1', v.getInt8(0), -1); eq('gU8 255', v.getUint8(0), 255);
zero(u); u[0] = 0x3f; u[1] = 0x80;
zero(u); u[0] = 0x3f; u[1] = 0x80; u[2] = 0; u[3] = 0;
eq('gF32 one', v.getFloat32(0), 1); eq('gF32 le', v.getFloat32(0, true), v.getFloat32(0, true));
zero(u); u[3] = 0x3f; u[2] = 0x80;
eq('gF32 one le', v.getFloat32(0, true), 1);
zero(u); u[0] = 0x3f; u[1] = 0xf0;
eq('gF64 one', v.getFloat64(0), 1);
zero(u); u[7] = 0x3f; u[6] = 0xf0;
eq('gF64 one le', v.getFloat64(0, true), 1);
zero(u); u[0] = 0x3c;
eq('gF16 one', v.getFloat16(0), 1);
zero(u); u[1] = 0x3c;
eq('gF16 one le', v.getFloat16(0, true), 1);
zero(u); u[0] = 0x80;
eq('gF16 -0', v.getFloat16(0), -0); eq('gF32 -0', v.getFloat32(0), -0); eq('gF64 -0', v.getFloat64(0), -0);
zero(u); u[0] = 0x7b; u[1] = 0xff;
eq('gF16 max', v.getFloat16(0), 65504);
zero(u); u[0] = 0x7c;
eq('gF16 inf', v.getFloat16(0), Infinity);
zero(u); u[1] = 0x01;
eq('gF16 sub', v.getFloat16(0), 5.960464477539063e-8);
zero(u); u[0] = 0xfc;
eq('gF16 -inf', v.getFloat16(0), -Infinity);
"#,
        );
    }

    #[test]
    fn nan_payloads_read_as_nan_and_little_endian_is_converted_with_to_boolean() {
        clean(
            r#"
var b = new ArrayBuffer(16), v = new DataView(b), u = new Uint8Array(b);
zero(u); u[0] = 0x7f; u[1] = 0xc0; u[2] = 0x12; u[3] = 0x34;
eq('nan32', v.getFloat32(0), NaN);
eq('nan32 is', Object.is(v.getFloat32(0), NaN), true);
zero(u); u[0] = 0x7f; u[1] = 0x80; u[3] = 1;
eq('snan32', Object.is(v.getFloat32(0), NaN), true);
zero(u); u[0] = 0xff; u[1] = 0xf8; u[7] = 5;
eq('nan64', Object.is(v.getFloat64(0), NaN), true);
zero(u); u[0] = 0x7f; u[1] = 0xf0; u[7] = 1;
eq('snan64', Object.is(v.getFloat64(0), NaN), true);
zero(u); u[0] = 0x7e; u[1] = 0x01;
eq('nan16', Object.is(v.getFloat16(0), NaN), true);
zero(u); u[0] = 0x7c; u[1] = 0x01;
eq('snan16', Object.is(v.getFloat16(0), NaN), true);
zero(u); u[1] = 0x7c; u[0] = 1;
eq('snan16le', Object.is(v.getFloat16(0, true), NaN), true);
v.setFloat32(0, NaN); eq('setnan32', Object.is(v.getFloat32(0), NaN), true);
v.setFloat64(0, NaN); eq('setnan64', Object.is(v.getFloat64(0), NaN), true);
v.setFloat16(0, NaN); eq('setnan16', Object.is(v.getFloat16(0), NaN), true);
v.setFloat32(0, NaN, true); eq('setnan32le', Object.is(v.getFloat32(0, true), NaN), true);
var lefn = [undefined, null, 0, -0, NaN, '', 0n, false];
var letr = [{}, [], 'a', 'false', '0', 1, -1, Infinity, true, Symbol(), 1n, function () {}, new Boolean(false), new Number(0), Object(0n)];
for (var i = 0; i < lefn.length; i++) { v.setUint16(0, 1, lefn[i]); eq('lefalse ' + String(lefn[i]), v.getUint16(0), 1); eq('lefalse get ' + String(lefn[i]), v.getUint16(0, lefn[i]), 1); }
for (var i = 0; i < letr.length; i++) { v.setUint16(0, 1, letr[i]); eq('letrue ' + typeof letr[i], v.getUint16(0, true), 1); eq('letrue be ' + typeof letr[i], v.getUint16(0), 256); eq('letrue get ' + typeof letr[i], v.getUint16(0, letr[i]), 1); }
v.setUint8(0, 9, true); eq('u8 le', v.getUint8(0), 9);
v.setUint8(0, 9, false); eq('u8 be', v.getUint8(0), 9);
v.setInt8(0, 9, { valueOf() { throw new Error('no'); } }); eq('u8 notconv', v.getInt8(0), 9);
eq('i8 notconv', v.getInt8(0, { valueOf() { throw new Error('no'); } }), 9);
v.setUint8(0, 0, 1, 2, 3);
eq('arity', DataView.prototype.setUint8.length + ',' + DataView.prototype.getUint8.length + ',' + DataView.prototype.setFloat64.length + ',' + DataView.prototype.getFloat64.length, '2,1,2,1');
eq('missing idx', v.getUint8(), v.getUint8(0));
eq('missing val', (v.setInt16(0), v.getInt16(0)), 0);
eq('missing bigint val', (function () { try { v.setBigInt64(0); return 'none'; } catch (e) { return e.name; } })(), 'TypeError');
eq('ret', v.setInt8(0, 1), undefined); eq('ret2', v.setBigInt64(0, 1n), undefined); eq('ret3', v.setFloat64(0, 1), undefined);
var sub = ['1', ' 2 ', '0.9', -0.5, NaN, undefined, null, true, false, [], {}, [1], 1.9, '1e0'];
eq('idx1', [v.getUint8('1') >= 0, v.getUint8(' 2 ') >= 0, v.getUint8(0.9) >= 0, v.getUint8(-0.5) >= 0, v.getUint8(NaN) >= 0, v.getUint8(undefined) >= 0, v.getUint8(null) >= 0, v.getUint8(true) >= 0, v.getUint8(false) >= 0, v.getUint8([]) >= 0, v.getUint8({}) >= 0, v.getUint8([1]) >= 0, v.getUint8(1.9) >= 0, v.getUint8('1e0') >= 0].join(), 'true,true,true,true,true,true,true,true,true,true,true,true,true,true');
zero(u); u[0] = 10; u[1] = 11; u[2] = 12;
eq('idxval', v.getUint8('1') + ',' + v.getUint8(1.9) + ',' + v.getUint8(true) + ',' + v.getUint8([2]) + ',' + v.getUint8(-0) + ',' + v.getUint8(-0.9), '11,11,11,12,10,10');
thr('idx sym', () => v.getUint8(Symbol()), 'TypeError');
thr('idx big', () => v.getUint8(1n), 'TypeError');
thr('idx -1', () => v.getUint8(-1), 'RangeError');
thr('idx -1.5', () => v.getUint8(-1.5), 'RangeError');
thr('idx 16', () => v.getUint8(16), 'RangeError');
thr('idx 16.5', () => v.getUint8(16.5), 'RangeError');
"#,
        );
    }

    #[test]
    fn views_check_offset_and_range_against_a_buffer_that_resizes_or_detaches() {
        clean(
            r#"
var b = new ArrayBuffer(10), u = new Uint8Array(b);
for (var i = 0; i < 10; i++) u[i] = 0xa0 + i;
var v = new DataView(b, 2, 8);
eq('u8 first', v.getUint8(0), 0xa2); eq('u8 last', v.getUint8(7), 0xa9);
thr('u8 8', () => v.getUint8(8), 'RangeError');
eq('u16 last', v.getUint16(6), 0xa8a9); thr('u16 7', () => v.getUint16(7), 'RangeError');
eq('u32 last', v.getUint32(4), 0xa6a7a8a9 >>> 0); thr('u32 5', () => v.getUint32(5), 'RangeError');
eq('f64 0', typeof v.getFloat64(0), 'number'); thr('f64 1', () => v.getFloat64(1), 'RangeError');
eq('b64 0', typeof v.getBigInt64(0), 'bigint'); thr('b64 1', () => v.getBigInt64(1), 'RangeError');
thr('b64 1u', () => v.getBigUint64(1), 'RangeError');
eq('f16 6', typeof v.getFloat16(6), 'number'); thr('f16 7', () => v.getFloat16(7), 'RangeError');
eq('f32 4', typeof v.getFloat32(4), 'number'); thr('f32 5', () => v.getFloat32(5), 'RangeError');
eq('off', hex(u, 2), 'a0a1');
v.setUint8(0, 1); v.setUint8(7, 2); eq('set offs', hex(u, 10), 'a0a101a3a4a5a6a7a802');
v.setUint16(6, 0xffff); eq('set16 end', hex(u, 10), 'a0a101a3a4a5a6a7ffff');
thr('set16 7', () => v.setUint16(7, 0), 'RangeError'); eq('no write', hex(u, 10), 'a0a101a3a4a5a6a7ffff');
v.setFloat64(0, 1); eq('set64 b', hex(u, 10), 'a0a13ff0000000000000');
thr('set64 1', () => v.setFloat64(1, 1), 'RangeError');
thr('set b64 1', () => v.setBigInt64(1, 1n), 'RangeError');
v.setBigUint64(0, 0x0102030405060708n); eq('setb64', hex(u, 10), 'a0a1' + '0102030405060708');
v.setBigInt64(0, 0x0102030405060708n, true); eq('setb64le', hex(u, 10), 'a0a1' + '0807060504030201');
for (var i = 0; i < 4; i++) eq('idx 2^k ' + i, (function () { try { v.getUint8([2 ** 32, 2 ** 32 - 1, 2 ** 53 - 1, 4294967296 * 4294967296][i]); return 'none'; } catch (e) { return e.name; } })(), 'RangeError');
var ixs = [2 ** 32, 2 ** 31, 2 ** 53 - 1, 2 ** 53 - 2, Number.MAX_SAFE_INTEGER, 1e15, 2 ** 52, 2 ** 40];
for (var i = 0; i < ixs.length; i++) {
  thr('get ' + ixs[i], () => v.getUint8(ixs[i]), 'RangeError');
  thr('get64 ' + ixs[i], () => v.getBigUint64(ixs[i]), 'RangeError');
  thr('set ' + ixs[i], () => v.setUint8(ixs[i], 1), 'RangeError');
  thr('setf ' + ixs[i], () => v.setFloat64(ixs[i], 1), 'RangeError');
}
var ixt = [2 ** 53, 2 ** 53 + 2, 2 ** 64, 2 ** 100, 1e300, Number.MAX_VALUE, Infinity, -1, -(2 ** 53), -Infinity, '9007199254740992', 18446744073709551615, 18446744073709551616];
for (var i = 0; i < ixt.length; i++) { thr('toindex ' + String(ixt[i]), () => v.getUint8(ixt[i]), 'RangeError'); thr('toindex set ' + String(ixt[i]), () => v.setUint8(ixt[i], 1), 'RangeError'); }
var log = [];
thr('2^53-1 converts value', () => v.setUint8(2 ** 53 - 1, { valueOf() { log.push('v'); return 1; } }), 'RangeError'); eq('log', log.join(), 'v');
var e0 = new DataView(b, 10);
thr('len0', () => e0.getUint8(0), 'RangeError'); thr('len0 set', () => e0.setUint8(0, 1), 'RangeError'); thr('len0 b', () => e0.getBigInt64(0), 'RangeError');
var e1 = new DataView(b, 4, 0);
thr('len0b', () => e1.getUint8(0), 'RangeError'); thr('len0b set', () => e1.setFloat32(0, 1), 'RangeError');
eq('last byte of buffer', new DataView(b, 9).getUint8(0), u[9]); eq('last byte of buffer u16', (function () { try { return new DataView(b, 9).getUint16(0); } catch (e) { return e.name; } })(), 'RangeError');
eq('last u16 at end', new DataView(b, 8).getUint16(0), (u[8] << 8) | u[9]); eq('last u64 at end', typeof new DataView(b, 2).getBigUint64(0), 'bigint');
thr('u64 at 1', () => new DataView(b, 2).getBigUint64(1), 'RangeError');

var rb = new ArrayBuffer(8, { maxByteLength: 16 }), ru = new Uint8Array(rb);
for (var i = 0; i < 8; i++) ru[i] = i + 1;
var lt = new DataView(rb, 4);
eq('lt 3', lt.getUint8(3), 8); thr('lt 4', () => lt.getUint8(4), 'RangeError');
rb.resize(12); eq('lt grown 7', (lt.setUint8(7, 77), lt.getUint8(7)), 77); thr('lt grown 8', () => lt.getUint8(8), 'RangeError');
eq('lt grown u32', lt.getUint32(4) >= 0, true); thr('lt grown u32 5', () => lt.getUint32(5), 'RangeError');
rb.resize(4); thr('lt zero', () => lt.getUint8(0), 'RangeError'); thr('lt zero set', () => lt.setUint8(0, 1), 'RangeError');
rb.resize(3); thr('lt oob', () => lt.getUint8(0), 'TypeError'); thr('lt oob set', () => lt.setUint8(0, 1), 'TypeError');
thr('lt oob set past', () => lt.setUint8(100, 1), 'TypeError'); thr('lt oob get past', () => lt.getUint8(100), 'TypeError');
thr('lt oob neg', () => lt.getUint8(-1), 'RangeError');
rb.resize(12); eq('lt back', lt.getUint8(7), 0);
var fx = new DataView(rb, 4, 4);
eq('fx last', (fx.setUint8(3, 5), fx.getUint8(3)), 5); thr('fx 4', () => fx.getUint8(4), 'RangeError');
rb.resize(7); thr('fx oob', () => fx.getUint8(0), 'TypeError'); thr('fx oob set', () => fx.setUint8(0, 1), 'TypeError');
rb.resize(8); eq('fx back', fx.getUint8(3), 0);
rb.resize(16); thr('fx still 4', () => fx.getUint8(4), 'RangeError');
rb.resize(8);
var lt2 = new DataView(rb);
thr('conv shrink', () => lt2.setUint8(5, { valueOf() { rb.resize(2); return 9; } }), 'RangeError');
rb.resize(8);
thr('conv shrink get', () => lt2.getUint8({ valueOf() { rb.resize(2); return 5; } }), 'RangeError');
rb.resize(8);
eq('conv grow', (lt2.setUint8(10, { valueOf() { rb.resize(16); return 9; } }), new Uint8Array(rb)[10]), 9);
rb.resize(8);
eq('conv grow get', (zero(new Uint8Array(rb)), rb.resize(8), lt2.getUint8({ valueOf() { rb.resize(16); new Uint8Array(rb)[12] = 44; return 12; } })), 44);
rb.resize(8);
thr('conv shrink oob', () => new DataView(rb, 6).setUint8(0, { valueOf() { rb.resize(4); return 1; } }), 'TypeError');
rb.resize(8);
var f6 = new DataView(rb, 2, 6);
thr('conv shrink fixed', () => f6.setUint8(0, { valueOf() { rb.resize(7); return 1; } }), 'TypeError');
rb.resize(8);
eq('conv shrink then grow back', (f6.setUint8(0, { valueOf() { rb.resize(4); rb.resize(8); return 3; } }), f6.getUint8(0)), 3);
thr('conv grow idx', () => f6.getUint8({ valueOf() { rb.resize(4); return 0; } }), 'TypeError');
rb.resize(8);
thr('bigint shrink', () => new DataView(rb).setBigInt64(0, { valueOf() { rb.resize(4); return 1n; } }), 'RangeError');
rb.resize(8);
eq('bigint grow', (new DataView(rb).setBigInt64(8, { valueOf() { rb.resize(16); return 3n; } }, true), new DataView(rb).getBigInt64(8, true)), 3n);
eq('bigint get grow', (function () { var d = new DataView(rb); rb.resize(8); return d.getBigInt64({ valueOf() { rb.resize(16); new DataView(rb).setBigInt64(8, 3n, true); return 8; } }, true); })(), 3n);
"#,
        );
    }

    #[test]
    fn the_22_methods_have_the_shape_of_the_clause() {
        clean(
            r#"
var names = ['getBigInt64', 'getBigUint64', 'getFloat16', 'getFloat32', 'getFloat64', 'getInt8', 'getInt16', 'getInt32', 'getUint8', 'getUint16', 'getUint32', 'setBigInt64', 'setBigUint64', 'setFloat16', 'setFloat32', 'setFloat64', 'setInt8', 'setInt16', 'setInt32', 'setUint8', 'setUint16', 'setUint32'];
var keys = Reflect.ownKeys(DataView.prototype);
var at = keys.indexOf('getBigInt64');
eq('order', keys.slice(at, at + 22).join(), names.join());
for (var i = 0; i < names.length; i++) {
  var n = names[i], f = DataView.prototype[n], d = Object.getOwnPropertyDescriptor(DataView.prototype, n);
  eq(n + ' type', typeof f, 'function');
  eq(n + ' length', f.length, n.charAt(0) === 'g' ? 1 : 2);
  eq(n + ' name', f.name, n);
  eq(n + ' w/e/c', [d.writable, d.enumerable, d.configurable].join(), 'true,false,true');
  eq(n + ' no prototype', Object.prototype.hasOwnProperty.call(f, 'prototype'), false);
  eq(n + ' own keys', Reflect.ownKeys(f).join(), 'length,name');
  thr(n + ' new', () => new f(), 'TypeError');
  thr(n + ' new Reflect', () => Reflect.construct(function () {}, [], f), 'TypeError');
  eq(n + ' proto', Object.getPrototypeOf(f), Function.prototype);
  eq(n + ' is ctor', (function () { try { Reflect.construct(String, [], f); return true; } catch (e) { return false; } })(), false);
  var ld = Object.getOwnPropertyDescriptor(f, 'length'), nd = Object.getOwnPropertyDescriptor(f, 'name');
  eq(n + ' length d', [ld.writable, ld.enumerable, ld.configurable].join(), 'false,false,true');
  eq(n + ' name d', [nd.writable, nd.enumerable, nd.configurable].join(), 'false,false,true');
  eq(n + ' extensible', Object.isExtensible(f), true);
}
eq('count', names.filter(function (n) { return DataView.prototype.hasOwnProperty(n); }).length, 22);
eq('no getUint8Clamped', DataView.prototype.hasOwnProperty('getUint8Clamped') || DataView.prototype.hasOwnProperty('setUint8Clamped'), false);
eq('no getFloat16 alias', Object.keys(DataView.prototype).length, 0);
eq('distinct', new Set(names.map(function (n) { return DataView.prototype[n]; })).size, 22);
var all = Reflect.ownKeys(DataView.prototype);
eq('keys', all.map(String).join(), 'constructor,buffer,byteLength,byteOffset,' + names.join() + ',Symbol(Symbol.toStringTag)');
"#,
        );
    }

    #[test]
    fn views_buffers_and_bigints_held_by_a_call_survive_every_collection() {
        let source = r#"
function mk(fill) { var b = new ArrayBuffer(16); var u = new Uint8Array(b); for (var i = 0; i < 16; i++) u[i] = fill; return new DataView(b); }
var big = { valueOf() { churn(); return '18446744073709551617'; } };
var idx = { valueOf() { churn(); return 0; } };
var d = mk(0x11);
d.setBigInt64(idx, big, true);
eq('new bigint from string', d.getBigInt64(0, true), 1n);
d.setBigUint64(idx, { valueOf() { churn(); return true; } });
eq('bool', d.getBigUint64(0), 1n);
eq('bool le', d.getBigUint64(0, true), 2n ** 56n);
d.setBigUint64(idx, { valueOf() { churn(); return '340282366920938463463374607431768211455'; } }, true);
eq('big string wrap', d.getBigUint64(0, true), 2n ** 64n - 1n);
var tmp = mk(0x22);
eq('temp get', mk(0x11).getUint32(idx), 0x11111111);
eq('temp get big', mk(0x33).getBigUint64(idx), 0x3333333333333333n);
eq('temp getBig neg', mk(0xff).getBigInt64(idx), -1n);
eq('temp get f64', mk(0).getFloat64(idx), 0);
var buf;
function mkd() { buf = null; var b = new ArrayBuffer(16); new Uint8Array(b)[1] = 0x7e; return new DataView(b); }
eq('temp get after drop', mkd().getUint8({ valueOf() { churn(); churn(); return 1; } }), 0x7e);
eq('call', DataView.prototype.getUint8.call(mk(0x44), idx), 0x44);
eq('apply', Reflect.apply(DataView.prototype.getUint16, mk(0x44), [idx, true]), 0x4444);
eq('bound', DataView.prototype.getUint32.bind(mk(0x55), idx)(), 0x55555555);
eq('bound2', Function.prototype.call.bind(DataView.prototype.getInt8)(mk(0x66), idx), 0x66);
eq('apply set ret', Reflect.apply(DataView.prototype.setBigInt64, mk(0x44), [idx, { valueOf() { churn(); return 5n; } }]), undefined);
eq('bound set', DataView.prototype.setFloat64.bind(mk(0), idx, { valueOf() { churn(); return 1.5; } })(), undefined);
var live = mk(0);
live.setFloat64(idx, { valueOf() { churn(); return 1.5; } }); eq('f64 back', live.getFloat64(0), 1.5);
live.setFloat32({ valueOf() { churn(); return 4; } }, { valueOf() { churn(); return 2.5; } }, true); eq('f32 back', live.getFloat32(4, true), 2.5);
live.setFloat16({ valueOf() { churn(); return 2; } }, { valueOf() { churn(); return 0.5; } }, true); eq('f16 back', live.getFloat16(2, true), 0.5);
var rb = new ArrayBuffer(16, { maxByteLength: 32 });
var rv = new DataView(rb);
rv.setBigInt64({ valueOf() { churn(); rb.resize(32); return 24; } }, { valueOf() { churn(); rb.resize(32); return '9'; } });
eq('grown set', rv.getBigInt64(24), 9n);
eq('grown get', rv.getBigUint64({ valueOf() { churn(); rb.resize(32); rb = null; return 24; } }), 9n);
var tr = new DataView(new ArrayBuffer(16));
var trb = tr.buffer;
thr('detach big', () => tr.setBigInt64({ valueOf() { churn(); trb.transfer(); trb = null; churn(); return 0; } }, { valueOf() { churn(); return '77'; } }), 'TypeError');
thr('detach get', () => tr.getBigInt64({ valueOf() { churn(); return 0; } }), 'TypeError');
var r2 = new DataView(new ArrayBuffer(16, { maxByteLength: 16 }));
var swapped = new ArrayBuffer(16);
thr('detach after churn', () => r2.getBigUint64({ valueOf() { churn(); r2.buffer.transfer(); churn(); return 0; } }), 'TypeError');
var hb = new ArrayBuffer(8, { maxByteLength: 16 });
var hv = new DataView(hb, 2);
thr('shrunk in the value', () => hv.setInt32(0, { valueOf() { churn(); hb.resize(4); return 1; } }), 'RangeError');
hb.resize(8);
thr('detached in the index', () => hv.getUint8({ valueOf() { churn(); hb.transfer(); return 0; } }), 'TypeError');
var wv = new DataView(new ArrayBuffer(16));
wv.setBigInt64(8, { valueOf() { churn(); return 2n ** 63n - 1n; } }, true);
eq('big wide', wv.getBigInt64(8, true), 2n ** 63n - 1n);
eq('big low', wv.getUint32(8, true), 4294967295);
"#;
        clean(source);
    }

    #[test]
    fn a_bigint_held_when_the_range_check_throws_is_freed_and_the_messages_name_the_method() {
        clean(
            r#"
var e = [];
for (var i = 0; i < 30 / DIV; i++) {
  try { new DataView(new ArrayBuffer(8)).setBigInt64(8, { valueOf() { churn(); return '5'; } }); } catch (x) { e.push(x.name); }
  try { new DataView(new ArrayBuffer(8)).getBigUint64({ valueOf() { return 1; } }); } catch (x) { e.push(x.name); }
}
eq('errors', e.length, 60 / DIV); eq('all range', e.filter(function (n) { return n === 'RangeError'; }).length, 60 / DIV);
var m = [];
for (var i = 0; i < 50 / DIV; i++) { var b = new ArrayBuffer(8); var d = new DataView(b); b.transfer(); try { d.setBigInt64(0, '9'); } catch (x) { m.push(x.message); } }
eq('msgs', m.length, 50 / DIV);
eq('msg text', m[0].indexOf('setBigInt64') >= 0, true);
function msg(f) { try { f(); return 'none'; } catch (x) { return x.name + ': ' + x.message; } }
var live = new DataView(new ArrayBuffer(8)), gone = new DataView(new ArrayBuffer(8));
gone.buffer.transfer();
var names = ['getFloat16', 'setBigUint64', 'getInt8', 'setUint32'];
for (var i = 0; i < names.length; i++) {
  var n = names[i], arg = n.indexOf('Big') >= 0 ? 1n : 1;
  eq(n + ' this', msg(() => DataView.prototype[n].call({}, 0, arg)), "TypeError: DataView.prototype." + n + " requires that 'this' be a DataView");
  eq(n + ' detached', msg(() => gone[n](0, arg)), 'TypeError: Cannot perform DataView.prototype.' + n + ' on a detached or out of bounds view');
  eq(n + ' past', msg(() => live[n](8, arg)), 'RangeError: DataView.prototype.' + n + ': offset is outside the bounds of the DataView');
}
"#,
        );
    }

    fn limits_with(steps: u64, memory: u64) -> Limits {
        Limits {
            steps_per_entry: steps,
            memory_bytes: memory,
            ..test_host::limits()
        }
    }

    #[test]
    fn a_loop_of_getbiguint64_ends_in_the_step_budget_not_a_fault() {
        let (mut agent, realm) =
            test_host::agent_with_realm_and(limits_with(steps_before_the_budget(), 1 << 24));
        test_host::enter(&mut agent, &realm);
        let source = "var v = new DataView(new ArrayBuffer(8)); v.setBigUint64(0, 2n ** 64n - 1n); for (;;) v.getBigUint64(0);";
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(source), None)
        else {
            panic!("parse");
        };
        match agent.evaluate_script(&script) {
            Ok(Outcome::Terminated(Termination::StepBudget)) => {}
            other => panic!("answered {other:?}"),
        }
    }

    #[test]
    fn a_loop_that_keeps_getbiguint64_results_ends_in_the_memory_budget() {
        // The BigInt of each `get` is charged: a loop that keeps them alive ends in the memory
        // budget. The budget is the realm's own bytes (read from an agent made first) and a
        // room that holds a few hundred BigInts, so that the loop is short with a collection
        // at every safe point too.
        let (probe, _probe_realm) = test_host::agent_with_realm();
        let realm_bytes = probe.heap_bytes().unwrap();
        let room = if cfg!(feature = "collect-every-safe-point") {
            24 << 10
        } else {
            256 << 10
        };
        let (mut agent, realm) =
            test_host::agent_with_realm_and(limits_with(1_000_000, realm_bytes + room));
        test_host::enter(&mut agent, &realm);
        let source = "var v = new DataView(new ArrayBuffer(8)); v.setBigUint64(0, 2n ** 64n - 1n); var keep = []; for (;;) keep.push(v.getBigUint64(0));";
        let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(source), None)
        else {
            panic!("parse");
        };
        match agent.evaluate_script(&script) {
            Ok(Outcome::Terminated(Termination::MemoryBudget)) => {}
            other => panic!("answered {other:?}"),
        }
    }

    #[test]
    fn a_loop_of_caught_range_errors_leaves_the_heap_as_it_was_after_a_collection() {
        let (mut agent, realm) = test_host::agent_with_realm();
        test_host::enter(&mut agent, &realm);
        let eval = |agent: &mut Agent<NoHooks>, source: &str| {
            let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(source), None)
            else {
                panic!("parse");
            };
            match agent.evaluate_script(&script) {
                Ok(Outcome::Normal(_)) => {}
                other => panic!("answered {other:?}"),
            }
        };
        eval(
            &mut agent,
            "var v = new DataView(new ArrayBuffer(8)); function loop(n) { for (var i = 0; i < n; i++) { try { v.getBigUint64(8); } catch (e) {} try { v.setFloat64(8, 1); } catch (e) {} try { v.setBigInt64(0, 1); } catch (e) {} try { v.getInt8(-1); } catch (e) {} } }",
        );
        eval(&mut agent, "loop(10);");
        eval(&mut agent, "loop(11);");
        let _ = agent.collect();
        let first = agent.live_bytes().unwrap();
        eval(&mut agent, "loop(90);");
        let _ = agent.collect();
        let second = agent.live_bytes().unwrap();
        eval(&mut agent, "loop(80);");
        let _ = agent.collect();
        let third = agent.live_bytes().unwrap();
        assert_eq!(first, second, "after 10 then 90 iterations");
        assert_eq!(second, third, "after 90 then 80 iterations");
    }

    #[test]
    fn a_loop_of_bigint_gets_and_sets_leaves_the_heap_as_it_was_after_a_collection() {
        let (mut agent, realm) = test_host::agent_with_realm();
        test_host::enter(&mut agent, &realm);
        let eval = |agent: &mut Agent<NoHooks>, source: &str| {
            let Ok(Parsed::Parsed(script)) = agent.parse_script(&realm, Source::Utf8(source), None)
            else {
                panic!("parse");
            };
            match agent.evaluate_script(&script) {
                Ok(Outcome::Normal(_)) => {}
                other => panic!("answered {other:?}"),
            }
        };
        eval(
            &mut agent,
            "var v = new DataView(new ArrayBuffer(8)); v.setBigUint64(0, 2n ** 64n - 1n); function loop(n) { for (var i = 0; i < n; i++) { v.getBigUint64(0); v.setBigInt64(0, '18446744073709551615'); } }",
        );
        eval(&mut agent, "loop(10);");
        eval(&mut agent, "loop(11);");
        let _ = agent.collect();
        let first = agent.live_bytes().unwrap();
        eval(&mut agent, "loop(90);");
        let _ = agent.collect();
        let second = agent.live_bytes().unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn reentrant_calls_a_proxy_this_and_a_transferred_fixed_length_buffer() {
        clean(
            r#"
var b = new ArrayBuffer(8), v = new DataView(b), u = new Uint8Array(b);
v.setUint8(0, { valueOf() { v.setUint8(0, 7); v.setUint8(1, 8); return 9; } });
eq('reentrant last write wins', hex(u, 2), '0908');
eq('reentrant get', v.getUint8({ valueOf() { v.setUint8(3, 1); return 3; } }), 1);
v.setInt16(2, { valueOf() { return v.getInt16(2) + 5; } }); eq('self read', v.getInt16(2), 6);
var depth = 0;
function deep() { return { valueOf() { if (depth++ < 3) v.setUint8(deep(), deep()); return 1; } }; }
v.setUint8(deep(), deep());
thr('proxy this', () => DataView.prototype.getUint8.call(new Proxy(v, {}), 0), 'TypeError');
thr('proxy this set', () => DataView.prototype.setUint8.call(new Proxy(v, {}), 0, 1), 'TypeError');
thr('subclass this ok', () => { class D extends DataView {} ; var d = new D(new ArrayBuffer(4)); d.setUint16(0, 258); if (d.getUint8(0) !== 1) throw new RangeError('x'); }, 'none');
var rb = new ArrayBuffer(8, { maxByteLength: 16 }), rv = new DataView(rb);
rv.setUint8(7, 5);
var fixed = rb.transferToFixedLength();
thr('after transfer', () => rv.getUint8(0), 'TypeError');
eq('new buffer', new DataView(fixed).getUint8(7), 5);
var sv = new DataView(fixed, 4, 4);
eq('sv', sv.getUint32(0), 5);
var g = Object.getOwnPropertyDescriptor(DataView.prototype, 'byteLength').get;
eq('byteLength agrees', g.call(sv), 4);
sv.setUint32(0, 0xdeadbeef); eq('u32 round', sv.getUint32(0), 0xdeadbeef); eq('i32 round', sv.getInt32(0), 0xdeadbeef | 0); eq('u32 le round', sv.getUint32(0, true), 0xefbeadde);
sv.setFloat32(0, 0.1); eq('f32 round', sv.getFloat32(0), Math.fround(0.1));
sv.setFloat32(0, 1e39); eq('f32 overflow', sv.getFloat32(0), Infinity);
sv.setFloat32(0, -1e39, true); eq('f32 neg overflow', sv.getFloat32(0, true), -Infinity);
sv.setFloat16(0, 70000); eq('f16 overflow', sv.getFloat16(0), Infinity);
sv.setFloat16(0, 0.1); eq('f16 0.1', sv.getFloat16(0), 0.0999755859375);
"#,
        );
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
}

//! The BigInt objects (ECMA-262 21.2, `#sec-bigint-objects`), written by
//! `story:bigint-constructor-and-prototype`: `%BigInt%` (`BigInt ( value )`,
//! `#sec-bigint-constructor-number-value`) with NumberToBigInt (`#sec-numbertobigint`),
//! `BigInt.asIntN` (`#sec-bigint.asintn`) and `BigInt.asUintN` (`#sec-bigint.asuintn`), and
//! `%BigInt.prototype%` (`#sec-properties-of-the-bigint-prototype-object`) with `constructor`,
//! `toLocaleString` (`#sec-bigint.prototype.tolocalestring`), `toString`
//! (`#sec-bigint.prototype.tostring`), `valueOf` (`#sec-bigint.prototype.valueof`) and
//! `[%Symbol.toStringTag%]`, by ThisBigIntValue (`#sec-thisbigintvalue`). ToBigInt
//! (`#sec-tobigint`) and StringToBigInt (`#sec-stringtobigint`) are here too. A BigInt object
//! (`#sec-properties-of-bigint-instances`) is an ordinary object whose data is
//! `OrdinaryData::BigInt`, made by ToObject (`ops/conversion.rs`).
//!
//! `toLocaleString` is `toString` with radix 10: 21.2.3.2 leaves its text to the
//! implementation, and ECMA-402 is not in the engine.
//!
//! Bounds, in the order of `ops/bigint.rs`. A conversion that makes a BigInt is limited by
//! `bigint_bits` before it computes, where the lower bound of its result's bit length is known
//! (NumberToBigInt from the Number's exponent, StringToBigInt from its digits after the String's
//! form is read, `asIntN` and `asUintN` by `as_n_bits`), and the record is limited again when it
//! is made; then it charges its steps and its temporaries by the cost functions of `swell-num`
//! through `bigint_charge`, credited when it returns. StringToBigInt charges a step per code unit
//! before the String's units are read. `toString` in a radix other than 10 converts as
//! `bigint_to_string` does in radix 10: `to_radix_cost` charged before the conversion, the
//! RangeError of `string_length` before the String is made, a step per code unit of the text.

use swell_num::bigint::{
    BigInt, Counter, as_int_n, as_n_bits, as_n_cost, as_uint_n, from_f64_cost,
    from_radix_digits_bits, from_radix_digits_cost, scan_string, scanned_value, to_radix_cost,
};
use swell_num::fmath;

use crate::builtins::object::argument;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, PreferredType, Termination};
use crate::object::ObjectKind;
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::realm::intrinsics::Making;
use crate::value::{BigIntRef, ObjectRef, StringRef, Value};
use alloc::format;

/// 2^53 − 1, the largest integer ToIndex answers.
const MAX_INDEX: f64 = 9_007_199_254_740_991.0;

/// The builtins of this module, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BigIntBuiltin {
    /// `BigInt ( value )` (21.2.1.1).
    Constructor,
    /// `BigInt.asIntN ( bits, bigint )` (21.2.2.1).
    AsIntN,
    /// `BigInt.asUintN ( bits, bigint )` (21.2.2.2).
    AsUintN,
    /// `BigInt.prototype.toLocaleString ( [ reserved1 [ , reserved2 ] ] )` (21.2.3.2).
    ToLocaleString,
    /// `BigInt.prototype.toString ( [ radix ] )` (21.2.3.3).
    ToString,
    /// `BigInt.prototype.valueOf ( )` (21.2.3.4).
    ValueOf,
}

/// `n` as a count of steps or bytes.
fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl<H: Host> Agent<H> {
    /// `%BigInt%` and `%BigInt.prototype%` of the realm being made.
    pub(crate) fn create_bigint_constructor(
        &mut self,
        making: Making,
    ) -> Completion<(ObjectRef, ObjectRef)> {
        // 21.2.3: "is an ordinary object", "is not a BigInt object; it does not have a
        // [[BigIntData]] internal slot", whose [[Prototype]] is %Object.prototype%.
        let prototype =
            self.ordinary_object_create(Some(making.object_prototype), OrdinaryData::Plain)?;
        // 21.2.2: [[Prototype]] %Function.prototype%; "length" 1 (21.2.1.1 has one parameter);
        // its "prototype" (21.2.2.3, { [[Writable]]: false, [[Enumerable]]: false,
        // [[Configurable]]: false }) and the prototype's "constructor" (21.2.3.1). It has
        // [[Construct]], so that IsConstructor answers true; a call with a NewTarget throws.
        let constructor = self.create_builtin_constructor(
            making,
            "BigInt",
            1,
            BuiltinId::BigInt(BigIntBuiltin::Constructor),
            prototype,
        )?;
        // 21.2.2.1 and 21.2.2.2, "length" 2 each.
        for (name, id) in [
            ("asIntN", BigIntBuiltin::AsIntN),
            ("asUintN", BigIntBuiltin::AsUintN),
        ] {
            self.define_builtin_method(making, constructor, name, 2, BuiltinId::BigInt(id))?;
        }
        // 21.2.3.2 to 21.2.3.4, "length" 0 each (none has a parameter that is not optional).
        for (name, id) in [
            ("toLocaleString", BigIntBuiltin::ToLocaleString),
            ("toString", BigIntBuiltin::ToString),
            ("valueOf", BigIntBuiltin::ValueOf),
        ] {
            self.define_builtin_method(making, prototype, name, 0, BuiltinId::BigInt(id))?;
        }
        // 21.2.3.5: "BigInt", { [[Writable]]: false, [[Enumerable]]: false, [[Configurable]]:
        // true }.
        self.define_to_string_tag(making, prototype, "BigInt")?;
        Ok((constructor, prototype))
    }

    /// The steps of the builtin `id` of this module.
    pub(crate) fn run_bigint_builtin(
        &mut self,
        id: BigIntBuiltin,
        this: Value,
        args: &[Value],
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            BigIntBuiltin::Constructor => self.bigint_constructor(argument(args, 0), new_target),
            BigIntBuiltin::AsIntN => as_n(self, args, true),
            BigIntBuiltin::AsUintN => as_n(self, args, false),
            // `#sec-bigint.prototype.tolocalestring`: the text of `toString` in radix 10.
            BigIntBuiltin::ToLocaleString => {
                let x = this_bigint_value(self, this, "BigInt.prototype.toLocaleString")?;
                Ok(Value::String(self.bigint_to_string(x)?))
            }
            BigIntBuiltin::ToString => {
                // 1. Let x be ? ThisBigIntValue(this value).
                let x = this_bigint_value(self, this, "BigInt.prototype.toString")?;
                // 2. If radix is undefined, let radixMV be 10. 3. Else, let radixMV be ?
                // SnapToInteger(radix, truncate, 2, 36).
                let radix = match argument(args, 0) {
                    Value::Undefined => 10,
                    radix => snap_radix(self, radix)?,
                };
                // 4. Return BigInt::toString(x, radixMV).
                Ok(Value::String(bigint_to_radix_string(self, x, radix)?))
            }
            // `#sec-bigint.prototype.valueof`: 1. Return ? ThisBigIntValue(this value).
            BigIntBuiltin::ValueOf => {
                this_bigint_value(self, this, "BigInt.prototype.valueOf").map(Value::BigInt)
            }
        }
    }

    /// `BigInt ( value )` (`#sec-bigint-constructor-number-value`).
    fn bigint_constructor(
        &mut self,
        value: Value,
        new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        // 1. If NewTarget is not undefined, throw a TypeError exception.
        if new_target.is_some() {
            return Err(self.throw_error(ErrorKind::TypeError, "BigInt is not a constructor"));
        }
        // 2. Let prim be ? ToPrimitive(value, number).
        let primitive = self.to_primitive(value, Some(PreferredType::Number))?;
        // 3. If prim is a Number, return ? NumberToBigInt(prim). 4. Return ? ToBigInt(prim).
        let bigint = match primitive {
            Value::Number(number) => self.number_to_bigint(number)?,
            other => self.to_bigint(other)?,
        };
        Ok(Value::BigInt(bigint))
    }

    /// NumberToBigInt ( number ) (`#sec-numbertobigint`), limited by `bigint_bits`: the bit
    /// length of an integral Number is read from its exponent and checked before the BigInt
    /// is computed (`from_f64_cost` charged), and the record is limited when it is made.
    pub(crate) fn number_to_bigint(&mut self, number: f64) -> Completion<BigIntRef> {
        // 1. If number is not an integral Number, throw a RangeError exception.
        if !number.is_finite() || fmath::trunc(number) != number {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "a Number that is not an integer cannot be converted to a BigInt",
            ));
        }
        // An integral Number is 0 or at least 1 in magnitude, a normal Number whose biased
        // exponent e gives it e − 1022 bits; 0 has e = 0 and 0 bits.
        let exponent = (number.to_bits() >> 52) & 0x7FF;
        self.bigint_check_bits(exponent.saturating_sub(1022))?;
        let charge = self.bigint_charge(from_f64_cost())?;
        // 2. Return ℤ(ℝ(number)).
        let mut counter = Counter::new();
        let value = match BigInt::from_f64(number, &mut counter) {
            Ok(Some(value)) => value,
            Ok(None) => return Err(self.fault()),
            Err(_) => return Err(self.terminate(Termination::MemoryBudget)),
        };
        let made = self.new_bigint(value, true);
        drop(charge);
        made
    }

    /// ToBigInt ( argument ) (`#sec-tobigint`), Table 12: undefined, null, a Number and a
    /// Symbol throw a TypeError; a Boolean is 0n or 1n; a BigInt is itself; a String is
    /// StringToBigInt of it, a SyntaxError when it answers undefined.
    #[expect(
        clippy::wrong_self_convention,
        reason = "the name is ECMA-262's; the operation calls into the agent, so it needs `&mut self`"
    )]
    pub(crate) fn to_bigint(&mut self, argument: Value) -> Completion<BigIntRef> {
        // 1. Let prim be ? ToPrimitive(argument, number).
        let primitive = self.to_primitive(argument, Some(PreferredType::Number))?;
        // 2. Return the value that prim corresponds to in Table 12.
        match primitive {
            Value::Undefined | Value::Null => Err(self.throw_error(
                ErrorKind::TypeError,
                "Cannot convert undefined or null to a BigInt",
            )),
            Value::Boolean(boolean) => {
                let Ok(value) = BigInt::from_u64(u64::from(boolean)) else {
                    return Err(self.terminate(Termination::MemoryBudget));
                };
                self.new_bigint(value, true)
            }
            Value::BigInt(bigint) => Ok(bigint),
            Value::Number(_) => {
                Err(self.throw_error(ErrorKind::TypeError, "Cannot convert a Number to a BigInt"))
            }
            Value::String(string) => match string_to_bigint(self, string)? {
                Some(bigint) => Ok(bigint),
                None => Err(self.throw_error(
                    ErrorKind::SyntaxError,
                    "the String is not an integer, so it cannot be converted to a BigInt",
                )),
            },
            Value::Symbol(_) => Err(self.throw_error(
                ErrorKind::TypeError,
                "Cannot convert a Symbol value to a BigInt",
            )),
            // ToPrimitive answers no object.
            Value::Object(_) => Err(self.fault()),
        }
    }
}

/// The BigInt ToBigInt answers for a caller that reads its bits and keeps no record of it: the
/// record of a BigInt the script already holds, or the value ToBigInt made of a Boolean or a
/// String, which no record holds.
pub(crate) enum BigIntValue {
    /// A BigInt the script held.
    Record(BigIntRef),
    /// A value of the conversion of a Boolean or a String, made with no record.
    Owned(BigInt),
}

impl<H: Host> Agent<H> {
    /// ToBigInt ( argument ) (`#sec-tobigint`) as [`Agent::to_bigint`] has it, with the same errors
    /// and charges, except that a Boolean and a String make no BigInt record: a loop over the
    /// elements of a typed array runs no call and so no collection, and a record for each of
    /// 2^16 elements would stay until the loop ends. A String's value is the one of
    /// `Agent::string_to_bigint` (its charge credited when the value is returned).
    #[expect(
        clippy::wrong_self_convention,
        reason = "the name is ECMA-262's; the operation calls into the agent, so it needs `&mut self`"
    )]
    pub(crate) fn to_bigint_value(&mut self, argument: Value) -> Completion<BigIntValue> {
        // 1. Let prim be ? ToPrimitive(argument, number).
        let primitive = self.to_primitive(argument, Some(PreferredType::Number))?;
        // 2. Return the value that prim corresponds to in Table 12.
        match primitive {
            Value::Undefined | Value::Null => Err(self.throw_error(
                ErrorKind::TypeError,
                "Cannot convert undefined or null to a BigInt",
            )),
            Value::Boolean(boolean) => match BigInt::from_u64(u64::from(boolean)) {
                Ok(value) => Ok(BigIntValue::Owned(value)),
                Err(_) => Err(self.terminate(Termination::MemoryBudget)),
            },
            Value::BigInt(bigint) => Ok(BigIntValue::Record(bigint)),
            Value::Number(_) => {
                Err(self.throw_error(ErrorKind::TypeError, "Cannot convert a Number to a BigInt"))
            }
            Value::String(string) => match self.string_to_bigint(string)? {
                Some((value, _charge)) => Ok(BigIntValue::Owned(value)),
                None => Err(self.throw_error(
                    ErrorKind::SyntaxError,
                    "the String is not an integer, so it cannot be converted to a BigInt",
                )),
            },
            Value::Symbol(_) => Err(self.throw_error(
                ErrorKind::TypeError,
                "Cannot convert a Symbol value to a BigInt",
            )),
            // ToPrimitive answers no object.
            Value::Object(_) => Err(self.fault()),
        }
    }
}

/// StringToBigInt ( string ) (`#sec-stringtobigint`): `None` for a String that is no
/// `StringIntegerLiteral`, whatever its length. A step per code unit is charged before its
/// units are read (`charged_units`); then its form is read (`scan_string`), the lower bound of
/// its value's bit length checked against `bigint_bits`, and the value's conversion charged by
/// `from_radix_digits_cost`, before the digits are converted (`scanned_value`): the two halves of
/// `swell_num::bigint::string_to_bigint`, with the limit and the charge between them. The record
/// is made limited.
fn string_to_bigint<H: Host>(
    agent: &mut Agent<H>,
    string: StringRef,
) -> Completion<Option<BigIntRef>> {
    let units = agent.charged_units(string)?;
    // 1. Let literal be ParseText(string, StringIntegerLiteral). 2. If literal is a List of
    // errors, return undefined.
    let Some(scanned) = scan_string(&units) else {
        return Ok(None);
    };
    let (lower, _) = from_radix_digits_bits(scanned.digits, scanned.radix);
    agent.bigint_check_bits(lower)?;
    let charge = agent.bigint_charge(from_radix_digits_cost(scanned.digits, scanned.radix))?;
    // 3. Let mv be the MV of literal. 4. Assert: mv is an integer. 5. Return ℤ(mv).
    let mut counter = Counter::new();
    let value = scanned_value(scanned, &units, &mut counter);
    drop(units);
    let Ok(value) = value else {
        return Err(agent.terminate(Termination::MemoryBudget));
    };
    let made = agent.new_bigint(value, true);
    drop(charge);
    made.map(Some)
}

/// `BigInt.asIntN ( bits, bigint )` (`#sec-bigint.asintn`, `signed`) and `BigInt.asUintN (
/// bits, bigint )` (`#sec-bigint.asuintn`): the lower bound of the result's bit length
/// (`as_n_bits`) checked against `bigint_bits` before computing, then `as_n_cost` charged, then
/// `as_int_n` or `as_uint_n`, the record made limited.
fn as_n<H: Host>(agent: &mut Agent<H>, args: &[Value], signed: bool) -> Completion<Value> {
    // 1. Set bits to ? ToIndex(bits).
    let bits = to_index(agent, argument(args, 0))?;
    // 2. Set bigint to ? ToBigInt(bigint).
    let bigint = agent.to_bigint(argument(args, 1))?;
    let (negative, value_bits, _) = agent.bigint_shape(bigint)?;
    let (lower, _) = as_n_bits(bits, value_bits, negative, signed);
    agent.bigint_check_bits(lower)?;
    let charge = agent.bigint_charge(as_n_cost(bits, value_bits, negative, signed))?;
    // asIntN: 3. Let mod be ℝ(bigint) modulo 2^bits. 4. If mod ≥ 2^(bits - 1), return ℤ(mod -
    // 2^bits); otherwise, return ℤ(mod). asUintN: 3. Return ℤ(ℝ(bigint) modulo 2^bits).
    let mut counter = Counter::new();
    let result = match agent.heap.bigint(bigint) {
        Ok(value) if signed => as_int_n(bits, value, &mut counter),
        Ok(value) => as_uint_n(bits, value, &mut counter),
        Err(_) => return Err(agent.fault()),
    };
    let Ok(result) = result else {
        return Err(agent.terminate(Termination::MemoryBudget));
    };
    let made = agent.new_bigint(result, true);
    drop(charge);
    made.map(Value::BigInt)
}

/// ToIndex ( value ) (`#sec-toindex`).
fn to_index<H: Host>(agent: &mut Agent<H>, value: Value) -> Completion<u64> {
    // 1. Let integer be ? ToIntegerOrInfinity(value).
    let integer = agent.to_integer_or_infinity(value)?;
    // 2. If integer is not in the inclusive interval from 0 to 2^53 - 1, throw a RangeError
    // exception.
    if !(0.0..=MAX_INDEX).contains(&integer) {
        return Err(agent.throw_error(
            ErrorKind::RangeError,
            "the number of bits must be an integer from 0 to 2^53 - 1",
        ));
    }
    // 3. Return integer: from 0 to 2^53 − 1, which the cast keeps exactly.
    Ok(integer as u64)
}

/// SnapToInteger ( radix, truncate, 2, 36 ) (`#sec-snaptointeger`).
fn snap_radix<H: Host>(agent: &mut Agent<H>, radix: Value) -> Completion<u32> {
    // 1. Let number be ? ToNumber(arg).
    let number = agent.to_number(radix)?;
    // 2. If number is one of NaN, +∞𝔽, or -∞𝔽, throw a RangeError exception.
    if !number.is_finite() {
        return Err(agent.throw_error(ErrorKind::RangeError, "the radix must be a finite number"));
    }
    // 3. Let mv be ℝ(number). 4. Set mv to truncate(mv). 5. mv is an integer. 6, 7. If mv < 2
    // or mv > 36, throw a RangeError exception.
    let mv = fmath::trunc(number);
    if !(2.0..=36.0).contains(&mv) {
        return Err(agent.throw_error(ErrorKind::RangeError, "the radix must be from 2 to 36"));
    }
    // 8. Return mv: an integer from 2 to 36, which the cast keeps exactly.
    Ok(mv as u32)
}

/// ThisBigIntValue ( value ) (`#sec-thisbigintvalue`), for the method `method`.
fn this_bigint_value<H: Host>(
    agent: &mut Agent<H>,
    value: Value,
    method: &str,
) -> Completion<BigIntRef> {
    match value {
        // 1. If value is a BigInt, return value.
        Value::BigInt(bigint) => return Ok(bigint),
        // 2. If value is an Object and value has a [[BigIntData]] internal slot, then a.
        // Assert: value.[[BigIntData]] is a BigInt. b. Return value.[[BigIntData]].
        Value::Object(object) => {
            if let ObjectKind::Ordinary(ordinary) = &agent.engine_object(object)?.kind
                && let OrdinaryData::BigInt(bigint) = ordinary.data
            {
                return Ok(bigint);
            }
        }
        _ => {}
    }
    // 3. Throw a TypeError exception.
    Err(agent.throw_error(
        ErrorKind::TypeError,
        &format!("{method} requires that 'this' be a BigInt"),
    ))
}

/// BigInt::toString ( x, radix ) (`#sec-numeric-types-bigint-tostring`): radix 10 by
/// `bigint_to_string`; another radix in the same order: `to_radix_cost` charged before the
/// conversion, a text longer than `string_length` a RangeError before the String is made, a
/// step per code unit of the text.
fn bigint_to_radix_string<H: Host>(
    agent: &mut Agent<H>,
    x: BigIntRef,
    radix: u32,
) -> Completion<StringRef> {
    if radix == 10 {
        return agent.bigint_to_string(x);
    }
    let (_, _, limbs) = agent.bigint_shape(x)?;
    let charge = agent.bigint_charge(to_radix_cost(limbs, radix))?;
    let mut counter = Counter::new();
    let text = match agent.heap.bigint(x) {
        Ok(number) => number.to_radix(radix, &mut counter),
        Err(_) => return Err(agent.fault()),
    };
    let Ok(text) = text else {
        return Err(agent.terminate(Termination::MemoryBudget));
    };
    let length = to_u64(text.len());
    if length > agent.limits.string_length {
        return Err(agent.throw_error(
            ErrorKind::RangeError,
            "the string would be longer than string_length",
        ));
    }
    agent.charge_steps(length)?;
    let Ok(text) = core::str::from_utf8(&text) else {
        return Err(agent.fault());
    };
    let string = agent.new_string_str(text);
    drop(charge);
    string
}

//! Testing and comparison operations (ECMA-262 7.2, `#sec-testing-and-comparison-operations`):
//! IsCallable, IsConstructor, IsArray, SameValue, SameValueZero, IsLooselyEqual,
//! IsStrictlyEqual and IsLessThan. SameValueNonNumber compares two BigInts by value
//! (`story:bigint-values-and-literals`); the steps of IsLooselyEqual and IsLessThan for a BigInt,
//! against a String through StringToBigInt, against a Number exactly and against a BigInt, are
//! `story:bigint-comparison-and-loose-equality`'s. Written by `story:object-model-and-realms`.
//!
//! Two Strings are compared in place, with no copy. Equality charges a step per code unit past
//! [`FREE_CODE_UNITS`], IsLessThan a step per code unit of the shorter String, each before a
//! unit is read (`docs/design/engine.md`, "The step budget"). An order of two BigInts, or of a
//! BigInt and a Number, charges a step per limb read past the first, before the limbs are read.
//! StringToBigInt charges a step per code unit before it reads them, limits its value by
//! `bigint_bits` (the lower bound of its length before it computes, the exact length after)
//! and charges its conversion before it computes it, and holds the value as a
//! temporary of `swell-num`, not a record of the heap, until its comparison returns.

use core::cmp::Ordering;

use swell_num::bigint::{
    BigInt, Counter, cmp_f64_cost, from_radix_digits_bits, from_radix_digits_cost, scan_string,
    scanned_value,
};

use crate::heap::accounting::Charge;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{Host, PreferredType, Termination};
use crate::object::builtin_function::{Behaviour, BuiltinFunction};
use crate::object::{KindTag, ObjectKind};
use crate::value::{BigIntRef, ObjectRef, StringRef, Value};

/// The code units of a String that a comparison of two Strings, or the String made a property
/// key, reads without a step of its own; past them, a step per code unit
/// (`docs/design/engine.md`, "The step budget").
pub(crate) const FREE_CODE_UNITS: usize = 32;

/// Number::sameValue (`#sec-numeric-types-number-sameValue`).
pub(crate) fn number_same_value(x: f64, y: f64) -> bool {
    (x.is_nan() && y.is_nan()) || (x == y && x.is_sign_negative() == y.is_sign_negative())
}

impl<H: Host> Agent<H> {
    /// IsCallable (`#sec-iscallable`).
    pub(crate) fn is_callable(&mut self, value: Value) -> Completion<bool> {
        match value {
            Value::Object(object) => self.has_call(object),
            _ => Ok(false),
        }
    }

    /// IsConstructor (`#sec-isconstructor`).
    pub(crate) fn is_constructor(&mut self, value: Value) -> Completion<bool> {
        match value {
            Value::Object(object) => self.has_construct(object),
            _ => Ok(false),
        }
    }

    /// IsArray (`#sec-isarray`): a Proxy answers IsArray of its [[ProxyTarget]] (step 3), a
    /// revoked one a TypeError, in a loop with a step per Proxy.
    pub(crate) fn is_array(&mut self, value: Value) -> Completion<bool> {
        let Value::Object(mut object) = value else {
            return Ok(false);
        };
        loop {
            match self.kind_of(object)? {
                KindTag::Array => return Ok(true),
                KindTag::Proxy => {
                    self.charge_steps(1)?;
                    object = self.proxy_target(object)?;
                }
                _ => return Ok(false),
            }
        }
    }

    /// A step per code unit of `length` past [`FREE_CODE_UNITS`], before the units are read; none
    /// for `length` of at most that.
    pub(crate) fn charge_code_units(&mut self, length: usize) -> Completion<()> {
        match length.checked_sub(FREE_CODE_UNITS) {
            Some(past) if past > 0 => self.charge_steps(u64::try_from(past).unwrap_or(u64::MAX)),
            _ => Ok(()),
        }
    }

    /// Whether two Strings have the same code units (SameValueNonNumber,
    /// `#sec-samevaluenonnumber`, step 5). One String, or two of different lengths, answer
    /// without a step; otherwise a step per code unit past [`FREE_CODE_UNITS`] is charged before
    /// a unit is read, and the two records are compared in place.
    pub(crate) fn string_equals(&mut self, x: StringRef, y: StringRef) -> Completion<bool> {
        if x == y {
            return Ok(true);
        }
        let length = self.string_length(x)?;
        if self.string_length(y)? != length {
            return Ok(false);
        }
        self.charge_code_units(length)?;
        let equal = match (
            self.heap.strings.get(x.handle),
            self.heap.strings.get(y.handle),
        ) {
            (Ok(x), Ok(y)) => Some(x.equals_string(y)),
            _ => None,
        };
        equal.ok_or_else(|| self.fault())
    }

    /// SameValueNonNumber (`#sec-samevaluenonnumber`), for values of one type.
    fn same_value_non_number(&mut self, x: Value, y: Value) -> Completion<bool> {
        Ok(match (x, y) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Boolean(x), Value::Boolean(y)) => x == y,
            (Value::String(x), Value::String(y)) => self.string_equals(x, y)?,
            (Value::Symbol(x), Value::Symbol(y)) => x == y,
            (Value::Object(x), Value::Object(y)) => x == y,
            (Value::BigInt(x), Value::BigInt(y)) => self.bigint_equal(x, y)?,
            _ => false,
        })
    }

    /// SameValue (`#sec-samevalue`).
    pub(crate) fn same_value(&mut self, x: Value, y: Value) -> Completion<bool> {
        match (x, y) {
            (Value::Number(x), Value::Number(y)) => Ok(number_same_value(x, y)),
            _ => self.same_value_non_number(x, y),
        }
    }

    /// SameValueZero (`#sec-samevaluezero`).
    pub(crate) fn same_value_zero(&mut self, x: Value, y: Value) -> Completion<bool> {
        match (x, y) {
            (Value::Number(x), Value::Number(y)) => Ok((x.is_nan() && y.is_nan()) || x == y),
            _ => self.same_value_non_number(x, y),
        }
    }

    /// CanBeHeldWeakly (`#sec-canbeheldweakly`), `story:weak-map-and-weak-set`: an Object, or
    /// a Symbol that is not in the GlobalSymbolRegistry (a well-known Symbol can be held
    /// weakly). A Symbol whose record is gone is a broken invariant.
    pub(crate) fn can_be_held_weakly(&mut self, value: Value) -> Completion<bool> {
        match value {
            // 1. If v is an Object, return true.
            Value::Object(_) => Ok(true),
            // 2. If v is a Symbol and KeyForSymbol(v) is undefined, return true.
            Value::Symbol(symbol) => match self.heap.symbols.get(symbol.handle) {
                Ok(record) => Ok(!record.registered),
                Err(_) => Err(self.fault()),
            },
            // 3. Return false.
            _ => Ok(false),
        }
    }

    /// IsStrictlyEqual (`#sec-isstrictlyequal`).
    pub(crate) fn is_strictly_equal(&mut self, x: Value, y: Value) -> Completion<bool> {
        match (x, y) {
            // Number::equal: NaN is not equal to itself, +0 equals -0.
            (Value::Number(x), Value::Number(y)) => Ok(x == y),
            _ => self.same_value_non_number(x, y),
        }
    }

    /// IsLooselyEqual (`#sec-islooselyequal`), as a loop: each turn converts one side, so it
    /// ends within three turns.
    pub(crate) fn is_loosely_equal(&mut self, x: Value, y: Value) -> Completion<bool> {
        let (mut x, mut y) = (x, y);
        loop {
            let same_type = core::mem::discriminant(&x) == core::mem::discriminant(&y);
            if same_type {
                return self.is_strictly_equal(x, y);
            }
            match (x, y) {
                // B.3.6.3 (`#sec-IsHTMLDDA-internal-slot`), in both orders: an Object with
                // [[IsHTMLDDA]] and null or undefined are equal. Any other pair with an Object
                // goes on as before.
                (Value::Object(object), Value::Undefined | Value::Null)
                | (Value::Undefined | Value::Null, Value::Object(object))
                    if self.is_html_dda(object)? =>
                {
                    return Ok(true);
                }
                (Value::Undefined | Value::Null, Value::Undefined | Value::Null) => {
                    return Ok(true);
                }
                (Value::Number(_), Value::String(string)) => {
                    y = Value::Number(self.string_to_number(string)?);
                }
                (Value::String(string), Value::Number(_)) => {
                    x = Value::Number(self.string_to_number(string)?);
                }
                (Value::Boolean(_), _) => x = Value::Number(self.to_number(x)?),
                (_, Value::Boolean(_)) => y = Value::Number(self.to_number(y)?),
                // 7 and 8. A BigInt and a String: StringToBigInt of the String; undefined is not
                // equal, otherwise the two BigInts are compared by value (IsStrictlyEqual).
                (Value::BigInt(bigint), Value::String(string))
                | (Value::String(string), Value::BigInt(bigint)) => {
                    let Some((value, charge)) = self.string_to_bigint(string)? else {
                        return Ok(false);
                    };
                    let equal = self.bigint_order_with(bigint, &value)? == Ordering::Equal;
                    drop(charge);
                    return Ok(equal);
                }
                // 13. A BigInt and a Number: equal when the Number is finite and ℝ of the two is
                // one value; `cmp_f64` answers `None` for NaN and an order for ±∞.
                (Value::BigInt(bigint), Value::Number(number))
                | (Value::Number(number), Value::BigInt(bigint)) => {
                    return Ok(self.bigint_number_order(bigint, number)? == Some(Ordering::Equal));
                }
                (
                    Value::String(_) | Value::Number(_) | Value::BigInt(_) | Value::Symbol(_),
                    Value::Object(_),
                ) => {
                    let keep = self.keep(x);
                    let primitive = self.to_primitive(y, None);
                    self.release(keep);
                    y = primitive?;
                }
                (
                    Value::Object(_),
                    Value::String(_) | Value::Number(_) | Value::BigInt(_) | Value::Symbol(_),
                ) => {
                    let keep = self.keep(y);
                    let primitive = self.to_primitive(x, None);
                    self.release(keep);
                    x = primitive?;
                }
                _ => return Ok(false),
            }
        }
    }

    /// Whether `object` has an [[IsHTMLDDA]] internal slot (`#sec-IsHTMLDDA-internal-slot`,
    /// B.3.6): the flag of the record in the behaviour of a host function, the only object that
    /// has the slot (`Cx::new_html_dda_function`; a host object made by `new_host_object` never
    /// has it). Read by `typeof`, ToBoolean and IsLooselyEqual, nowhere else.
    pub(crate) fn is_html_dda(&mut self, object: ObjectRef) -> Completion<bool> {
        Ok(match &self.engine_object(object)?.kind {
            ObjectKind::BuiltinFunction(BuiltinFunction {
                behaviour:
                    Behaviour::Host {
                        data: Some(host), ..
                    },
                ..
            }) => host.is_html_dda,
            _ => false,
        })
    }

    /// IsLessThan (`#sec-islessthan`): `None` for undefined (a NaN operand).
    pub(crate) fn is_less_than(
        &mut self,
        x: Value,
        y: Value,
        left_first: bool,
    ) -> Completion<Option<bool>> {
        let (px, py) = if left_first {
            let px = self.to_primitive(x, Some(PreferredType::Number))?;
            let keep = self.keep(px);
            let py = self.to_primitive(y, Some(PreferredType::Number));
            self.release(keep);
            (px, py?)
        } else {
            let py = self.to_primitive(y, Some(PreferredType::Number))?;
            let keep = self.keep(py);
            let px = self.to_primitive(x, Some(PreferredType::Number));
            self.release(keep);
            (px?, py)
        };
        if let (Value::String(px), Value::String(py)) = (px, py) {
            // 3. Both Strings: the code units compared in order; a prefix is less. The shorter
            // length is charged before a unit is read, and the records are compared in place.
            let compared = self.string_length(px)?.min(self.string_length(py)?);
            self.charge_steps(u64::try_from(compared).unwrap_or(u64::MAX))?;
            let less = match (
                self.heap.strings.get(px.handle),
                self.heap.strings.get(py.handle),
            ) {
                (Ok(x), Ok(y)) => Some(x.cmp_string(y) == Ordering::Less),
                _ => None,
            };
            return less.map(Some).ok_or_else(|| self.fault());
        }
        // 4 and 5. A BigInt and a String: StringToBigInt of the String; undefined answers
        // undefined.
        match (px, py) {
            (Value::BigInt(px), Value::String(py)) => {
                let Some((ny, charge)) = self.string_to_bigint(py)? else {
                    return Ok(None);
                };
                let less = self.bigint_order_with(px, &ny)? == Ordering::Less;
                drop(charge);
                return Ok(Some(less));
            }
            (Value::String(px), Value::BigInt(py)) => {
                let Some((nx, charge)) = self.string_to_bigint(px)? else {
                    return Ok(None);
                };
                let less = self.bigint_order_with(py, &nx)? == Ordering::Greater;
                drop(charge);
                return Ok(Some(less));
            }
            _ => {}
        }
        // 7 to 14. ToNumeric of each, px first: primitives, so no call into script.
        let nx = self.to_numeric(px)?;
        let ny = self.to_numeric(py)?;
        match (nx, ny) {
            (Value::Number(nx), Value::Number(ny)) => {
                if nx.is_nan() || ny.is_nan() {
                    return Ok(None);
                }
                Ok(Some(nx < ny))
            }
            (Value::BigInt(nx), Value::BigInt(ny)) => {
                Ok(Some(self.bigint_order(nx, ny)? == Ordering::Less))
            }
            // A BigInt and a Number: NaN answers undefined, -∞ is below and +∞ above every
            // BigInt, and otherwise ℝ of the two are compared (`cmp_f64`).
            (Value::BigInt(nx), Value::Number(ny)) => Ok(self
                .bigint_number_order(nx, ny)?
                .map(|order| order == Ordering::Less)),
            (Value::Number(nx), Value::BigInt(ny)) => Ok(self
                .bigint_number_order(ny, nx)?
                .map(|order| order == Ordering::Greater)),
            _ => Err(self.fault()),
        }
    }

    /// StringToBigInt (`#sec-stringtobigint`) of `string`, for IsLooselyEqual and IsLessThan:
    /// `None` for undefined, otherwise the value as a temporary of `swell-num`, not a record of
    /// the heap, with the charge of that temporary, which the caller holds until its comparison
    /// returns. A step per code unit is charged before the units are read; a String that is no
    /// `StringIntegerLiteral` answers `None` whatever its length, so the form is read before the
    /// limit; then the lower bound of the value's bit length, from its digits after their
    /// leading zeros, is checked against `bigint_bits` (a RangeError, which the clause does not
    /// word: the limit of `docs/design/host-interface.md`, decision 3, governs); then the steps,
    /// the scratch and the result of `from_radix_digits_cost` are charged, before the value is
    /// computed. After the value is computed its exact bit length is checked against
    /// `bigint_bits` too, with the same RangeError, as `docs/design/engine.md`, decision 6,
    /// orders ("compares the exact length after"): the lower bound can be below it by a few bits
    /// a chunk of digits. On that path, as on every path out, the temporary's charge is credited
    /// when it drops.
    pub(crate) fn string_to_bigint(
        &mut self,
        string: StringRef,
    ) -> Completion<Option<(BigInt, Charge)>> {
        let units = self.charged_units(string)?;
        let Some(scanned) = scan_string(&units) else {
            return Ok(None);
        };
        let (lower, _) = from_radix_digits_bits(scanned.digits, scanned.radix);
        self.bigint_check_bits(lower)?;
        let charge = self.bigint_charge(from_radix_digits_cost(scanned.digits, scanned.radix))?;
        let Ok(value) = scanned_value(scanned, &units[..], &mut Counter::new()) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        self.bigint_check_bits(value.bit_len())?;
        Ok(Some((value, charge)))
    }

    /// The steps of an order of two BigInts of the signs and limb counts `x` and `y`, before
    /// their limbs are read: a step per limb past the first when the two have one sign and one
    /// length; none otherwise, since the signs or the lengths tell the order.
    fn charge_bigint_order(&mut self, x: (bool, u64), y: (bool, u64)) -> Completion<()> {
        if x == y {
            self.charge_steps(x.1.saturating_sub(1))?;
        }
        Ok(())
    }

    /// The order of the values of two BigInt records (BigInt::lessThan,
    /// `#sec-numeric-types-bigint-lessThan`): one record answers without a step; otherwise the
    /// steps of [`Agent::charge_bigint_order`] before the limbs are read.
    fn bigint_order(&mut self, x: BigIntRef, y: BigIntRef) -> Completion<Ordering> {
        if x == y {
            return Ok(Ordering::Equal);
        }
        let (x_negative, _, x_limbs) = self.bigint_shape(x)?;
        let (y_negative, _, y_limbs) = self.bigint_shape(y)?;
        self.charge_bigint_order((x_negative, x_limbs), (y_negative, y_limbs))?;
        let order = match (self.heap.bigint(x), self.heap.bigint(y)) {
            (Ok(x), Ok(y)) => Some(x.cmp(y)),
            _ => None,
        };
        order.ok_or_else(|| self.fault())
    }

    /// The order of the value of the record `x` and the temporary `y`, the value of
    /// StringToBigInt: the steps of [`Agent::charge_bigint_order`] before the limbs are read.
    fn bigint_order_with(&mut self, x: BigIntRef, y: &BigInt) -> Completion<Ordering> {
        let (x_negative, _, x_limbs) = self.bigint_shape(x)?;
        let y_limbs = u64::try_from(y.limbs().len()).unwrap_or(u64::MAX);
        self.charge_bigint_order((x_negative, x_limbs), (y.is_negative(), y_limbs))?;
        match self.heap.bigint(x) {
            Ok(x) => Ok(x.cmp(y)),
            Err(_) => Err(self.fault()),
        }
    }

    /// The order of the value of the record `x` and the Number `y`, exactly (`cmp_f64`): `None`
    /// for NaN. For a finite Number a step per limb `cmp_f64_cost` reads past the first is
    /// charged before the limbs are read (at most 15: a value of more than 16 limbs is above
    /// every finite Number by its length); NaN and ±∞ read none. The charge is the upper bound of
    /// the cost, as the design precharges: it is made also when the signs or the bit lengths
    /// decide the order and no limb past the first is read.
    fn bigint_number_order(&mut self, x: BigIntRef, y: f64) -> Completion<Option<Ordering>> {
        if y.is_finite() {
            let (_, _, limbs) = self.bigint_shape(x)?;
            self.charge_steps(cmp_f64_cost(limbs).limb_ops.saturating_sub(1))?;
        }
        match self.heap.bigint(x) {
            Ok(x) => Ok(x.cmp_f64(y, &mut Counter::new())),
            Err(_) => Err(self.fault()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::host::hooks::test_host::{agent_with_realm, agent_with_realm_and, enter, limits};
    use crate::host::limits::Limits;
    use crate::host::outcome::{Abrupt, Termination};
    use crate::object::string::copies;
    use crate::value::Value;
    use alloc::vec;
    use swell_num::bigint::{BigInt, from_radix_digits_bits, from_radix_digits_cost};

    /// SameValue, SameValueZero and IsStrictlyEqual differ on NaN and the signed zeros
    /// (`#sec-samevalue`, `#sec-samevaluezero`, `#sec-isstrictlyequal`); two Strings of the
    /// same code units are the same value; IsArray is true for an Array only.
    #[test]
    fn same_value_family_and_is_array() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let (nan, zero, minus) = (
            Value::Number(f64::NAN),
            Value::Number(0.0),
            Value::Number(-0.0),
        );
        assert_eq!(agent.same_value(nan, nan), Ok(true));
        assert_eq!(agent.same_value(zero, minus), Ok(false));
        assert_eq!(agent.same_value_zero(nan, nan), Ok(true));
        assert_eq!(agent.same_value_zero(zero, minus), Ok(true));
        assert_eq!(agent.is_strictly_equal(nan, nan), Ok(false));
        assert_eq!(agent.is_strictly_equal(zero, minus), Ok(true));
        let a = Value::String(agent.new_string_str("a").unwrap());
        let b = Value::String(agent.new_string_str("a").unwrap());
        assert_eq!(agent.same_value(a, b), Ok(true));
        assert_eq!(agent.is_strictly_equal(a, Value::Number(1.0)), Ok(false));
        let array = agent.array_create(0.0, None).unwrap();
        assert_eq!(agent.is_array(Value::Object(array)), Ok(true));
        let wrapper = agent.to_object(Value::Boolean(true)).unwrap();
        assert_eq!(agent.is_array(Value::Object(wrapper)), Ok(false));
        assert_eq!(agent.is_array(a), Ok(false));
        assert_eq!(agent.is_constructor(Value::Object(array)), Ok(false));
        assert_eq!(agent.is_constructor(a), Ok(false));
    }

    /// The code units of the long Strings of the tests below.
    const LONG: usize = 1_000_000;

    /// IsLessThan (`#sec-islessthan`, step 3) compares two Strings in place: `"a" < s` with `s`
    /// of 1,000,000 code units answers true, and no copy of a String's units was made.
    #[test]
    fn is_less_than_copies_nothing() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let a = Value::String(agent.new_string_str("a").unwrap());
        let s = Value::String(agent.new_string_value(&vec![0x61; LONG]).unwrap());
        agent.keep(a);
        agent.keep(s);
        copies::reset();
        assert_eq!(agent.is_less_than(a, s, true), Ok(Some(true)));
        assert_eq!(copies::longest(), 0);
    }

    /// StringToBigInt (`#sec-stringtobigint`) in IsLessThan and IsLooselyEqual holds the
    /// temporary of its value, charged by `from_radix_digits_cost` (its scratch and result, 8
    /// bytes a limb), while the comparison runs, and gives it back when the comparison
    /// returns: a String of 10,000 significant digits compared with `1n` holds that charge's
    /// bytes more than a String of as many code units with one significant digit, by `<` and by
    /// `==`, and after either the bytes charged are those before.
    #[test]
    fn the_temporary_of_string_to_bigint_is_held_while_it_compares() {
        const DIGITS: usize = 10_000;
        let (mut agent, realm) = agent_with_realm_and(Limits {
            bigint_bits: 1 << 20,
            ..limits()
        });
        enter(&mut agent, &realm);
        let digits = Value::String(agent.new_string_value(&vec![0x31; DIGITS]).unwrap());
        let mut units = vec![0x30; DIGITS];
        units[DIGITS - 1] = 0x31;
        let zeros = Value::String(agent.new_string_value(&units).unwrap());
        let one = Value::BigInt(
            agent
                .new_bigint(BigInt::from_u64(1).unwrap(), false)
                .unwrap(),
        );
        agent.keep(digits);
        agent.keep(zeros);
        agent.keep(one);
        // The most bytes charged while one comparison runs, above the bytes charged before it;
        // after it the bytes charged are those before.
        let mut held = |less: bool, string: Value, answer: bool| -> u64 {
            let before = agent.heap.accounting.used();
            agent.heap.accounting.reset_high_water();
            let answered = if less {
                agent.is_less_than(string, one, true)
            } else {
                agent.is_loosely_equal(one, string).map(Some)
            };
            assert_eq!(answered, Ok(Some(answer)));
            assert_eq!(agent.heap.accounting.used(), before);
            agent.heap.accounting.high_water() - before
        };
        let bytes = |n: u64| {
            let cost = from_radix_digits_cost(n, 10);
            (cost.scratch_limbs + cost.result_limbs) * 8
        };
        let temporary = bytes(DIGITS as u64) - bytes(1);
        assert_eq!(
            held(true, digits, false) - held(true, zeros, false),
            temporary
        );
        assert_eq!(
            held(false, digits, false) - held(false, zeros, true),
            temporary
        );
    }

    /// StringToNumber (`#sec-stringtonumber`) charges a step per code unit before it copies
    /// them: `+s` of 1,000,000 code units with 1,000 steps left ends in
    /// `Terminated(StepBudget)`, and no copy of its units was made.
    #[test]
    fn string_to_number_is_charged_before_its_copy() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let s = Value::String(agent.new_string_value(&vec![0x31; LONG]).unwrap());
        agent.keep(s);
        copies::reset();
        agent.limits.steps_per_entry = agent.steps + 1_000;
        assert_eq!(
            agent.to_number(s),
            Err(Abrupt::Terminated(Termination::StepBudget))
        );
        assert_eq!(copies::longest(), 0);
    }

    /// The steps of one call, measured with no budget; then the same call with one
    /// step less ends in `Terminated(StepBudget)` and holds no byte after, and with exactly
    /// those steps answers again.
    macro_rules! refused_one_short {
        ($agent:ident, $call:expr, $answer:expr, $least:expr) => {{
            $agent.limits.steps_per_entry = u64::MAX;
            let before = $agent.steps;
            assert_eq!($call, Ok($answer), "the call with no budget");
            let n = $agent.steps - before;
            assert!(n >= $least, "{} steps, at least {}", n, $least);
            let used = $agent.heap.accounting.used();
            $agent.limits.steps_per_entry = $agent.steps + n - 1;
            assert_eq!(
                $call,
                Err(Abrupt::Terminated(Termination::StepBudget)),
                "{} steps less one",
                n
            );
            assert_eq!(
                $agent.heap.accounting.used(),
                used,
                "bytes after the refusal"
            );
            $agent.limits.steps_per_entry = $agent.steps + n;
            assert_eq!($call, Ok($answer), "{} steps", n);
            $agent.limits.steps_per_entry = u64::MAX;
            n
        }};
    }

    /// Each comparison of a value of 10,000 limbs passes with its own steps and is
    /// refused one step short: two BigInts of one value, a BigInt and a finite Number by `<`
    /// and by `==`, a BigInt and a String's temporary by `<` and by `==`. An order the signs or
    /// the lengths decide charges no step ("none otherwise").
    #[test]
    fn each_order_is_refused_one_step_short() {
        const LIMBS: usize = 10_000;
        let (mut agent, realm) = agent_with_realm_and(Limits {
            bigint_bits: 1 << 20,
            memory_bytes: 1 << 26,
            ..limits()
        });
        enter(&mut agent, &realm);
        let limbs = vec![u64::MAX; LIMBS];
        let a = Value::BigInt(
            agent
                .new_bigint(BigInt::from_limbs(&limbs, false).unwrap(), false)
                .unwrap(),
        );
        agent.keep(a);
        let b = Value::BigInt(
            agent
                .new_bigint(BigInt::from_limbs(&limbs, false).unwrap(), false)
                .unwrap(),
        );
        agent.keep(b);
        let n = Value::BigInt(
            agent
                .new_bigint(BigInt::from_limbs(&limbs, true).unwrap(), false)
                .unwrap(),
        );
        agent.keep(n);
        let c = Value::BigInt(
            agent
                .new_bigint(BigInt::from_u64(1).unwrap(), false)
                .unwrap(),
        );
        agent.keep(c);
        let m = Value::BigInt(
            agent
                .new_bigint(BigInt::from_limbs(&limbs[..1_000], false).unwrap(), false)
                .unwrap(),
        );
        agent.keep(m);
        let mut text = vec![0x30, 0x78];
        text.extend_from_slice(&vec![0x66; 16_000]);
        let s = Value::String(agent.new_string_value(&text).unwrap());
        agent.keep(s);
        let half = Value::Number(1.5);
        let units = 16_002;
        let both = refused_one_short!(agent, agent.is_less_than(a, b, true), Some(false), 9_999);
        let number = refused_one_short!(agent, agent.is_less_than(a, half, true), Some(false), 15);
        let equal_number = refused_one_short!(
            agent,
            agent.is_loosely_equal(a, half).map(Some),
            Some(false),
            15
        );
        let string = refused_one_short!(
            agent,
            agent.is_less_than(s, m, true),
            Some(false),
            units + 999
        );
        let equal_string = refused_one_short!(
            agent,
            agent.is_loosely_equal(m, s).map(Some),
            Some(true),
            units + 999
        );
        let short_string =
            refused_one_short!(agent, agent.is_less_than(c, s, false), Some(true), units);
        assert_eq!(
            string - short_string,
            999,
            "the limbs of the temporary: steps {both} {number} {equal_number} {string} {equal_string} {short_string}"
        );
        let before = agent.steps;
        assert_eq!(agent.is_less_than(n, a, true), Ok(Some(true)));
        let signs = agent.steps - before;
        let before = agent.steps;
        assert_eq!(agent.is_less_than(c, a, true), Ok(Some(true)));
        let lengths = agent.steps - before;
        assert_eq!(signs, lengths, "an order the signs decide");
    }

    /// The temporary of StringToBigInt is given back on every path out: a refused
    /// memory charge of the temporary (the String's copy fits, the temporary does not, and with
    /// exactly its bytes it fits), a refused step charge after the code units, an interrupt; the
    /// bytes charged after each are those before, and the next comparison answers.
    #[test]
    fn the_temporary_is_given_back_on_every_path_out() {
        const DIGITS: usize = 40_000;
        let (mut agent, realm) = agent_with_realm_and(Limits {
            bigint_bits: 1 << 20,
            memory_bytes: 1 << 26,
            ..limits()
        });
        enter(&mut agent, &realm);
        let t = Value::String(agent.new_string_value(&vec![0x31; DIGITS]).unwrap());
        agent.keep(t);
        let one = Value::BigInt(
            agent
                .new_bigint(BigInt::from_u64(1).unwrap(), false)
                .unwrap(),
        );
        agent.keep(one);
        agent.limits.steps_per_entry = u64::MAX;
        let before = agent.heap.accounting.used();
        let cost = from_radix_digits_cost(DIGITS as u64, 10);
        let temporary = (cost.scratch_limbs + cost.result_limbs) * 8;
        let copy = 2 * DIGITS as u64;
        agent
            .heap
            .accounting
            .set_limit(before + copy + temporary - 1);
        assert_eq!(
            agent.is_less_than(t, one, true),
            Err(Abrupt::Terminated(Termination::MemoryBudget))
        );
        assert_eq!(
            agent.heap.accounting.used(),
            before,
            "after the memory refusal"
        );
        agent.heap.accounting.set_limit(before + copy + temporary);
        assert_eq!(agent.is_loosely_equal(one, t), Ok(false));
        assert_eq!(agent.heap.accounting.used(), before, "after the answer");
        agent.heap.accounting.set_limit(1 << 26);
        agent.limits.steps_per_entry = agent.steps + DIGITS as u64;
        assert_eq!(
            agent.is_less_than(one, t, true),
            Err(Abrupt::Terminated(Termination::StepBudget))
        );
        assert_eq!(
            agent.heap.accounting.used(),
            before,
            "after the step refusal"
        );
        agent.limits.steps_per_entry = u64::MAX;
        agent.interrupt_handle().interrupt();
        assert_eq!(
            agent.is_loosely_equal(t, one),
            Err(Abrupt::Terminated(Termination::Interrupted))
        );
        assert_eq!(agent.heap.accounting.used(), before, "after the interrupt");
        assert_eq!(agent.is_less_than(one, t, true), Ok(Some(true)));
        assert_eq!(
            agent.heap.accounting.used(),
            before,
            "after the last answer"
        );
        // The RangeError of `bigint_bits`: one bit under the lower bound it is thrown before
        // the temporary is charged, at the lower bound after the value is computed, since the
        // exact length is above it. Each keeps only its error charged; the first throw makes
        // whatever the realm makes once for an error.
        let (lower, _) = from_radix_digits_bits(DIGITS as u64, 10);
        let mut thrown = |bits: u64| -> u64 {
            agent.limits.bigint_bits = bits;
            let start = agent.heap.accounting.used();
            assert!(matches!(
                agent.is_less_than(t, one, true),
                Err(Abrupt::Throw(_))
            ));
            agent.heap.accounting.used() - start
        };
        thrown(lower - 1);
        let before_the_charge = thrown(lower - 1);
        let after_the_value = thrown(lower);
        assert_eq!(
            after_the_value, before_the_charge,
            "the bytes kept after the RangeError of the exact length"
        );
    }

    /// With `bigint_bits` 1,000, the String of 2^1000 (302 digits, lower
    /// bound 997) throws after its value is computed: the steps charged before the throw are its
    /// code units and the limb operations of its conversion, no more; one step less ends in
    /// `Terminated(StepBudget)` and one byte less of the temporary in
    /// `Terminated(MemoryBudget)`, each with the bytes charged before. The String of 2^1000 - 1
    /// answers with the same steps: the exact check charges no step of its own.
    #[test]
    fn the_exact_length_path_is_charged_once() {
        const P1000: &str = "10715086071862673209484250490600018105614048117055336074437503883703510511249361224931983788156958581275946729175531468251871452856923140435984577574698574803934567774824230985421074605062371141877954182153046474983581941267398767559165543946077062914571196477686542167660429831652624386837205668069376";
        let (mut agent, realm) = agent_with_realm_and(Limits {
            bigint_bits: 1_000,
            ..limits()
        });
        enter(&mut agent, &realm);
        let over: alloc::vec::Vec<u16> = P1000.encode_utf16().collect();
        let mut at = over.clone();
        at[301] = u16::from(b'5');
        let s = Value::String(agent.new_string_value(&over).unwrap());
        agent.keep(s);
        let t = Value::String(agent.new_string_value(&at).unwrap());
        agent.keep(t);
        let one = Value::BigInt(
            agent
                .new_bigint(BigInt::from_u64(1).unwrap(), false)
                .unwrap(),
        );
        agent.keep(one);
        let cost = from_radix_digits_cost(302, 10);
        let steps = 302 + cost.limb_ops;
        let temporary = (cost.scratch_limbs + cost.result_limbs) * 8;
        agent.limits.steps_per_entry = u64::MAX;
        let before = agent.steps;
        assert!(matches!(
            agent.is_less_than(s, one, true),
            Err(Abrupt::Throw(_))
        ));
        assert_eq!(agent.steps - before, steps, "steps before the RangeError");
        let used = agent.heap.accounting.used();
        agent.limits.steps_per_entry = agent.steps + steps - 1;
        assert_eq!(
            agent.is_loosely_equal(one, s),
            Err(Abrupt::Terminated(Termination::StepBudget))
        );
        assert_eq!(agent.heap.accounting.used(), used, "after the step refusal");
        agent.limits.steps_per_entry = u64::MAX;
        agent
            .heap
            .accounting
            .set_limit(used + 2 * 302 + temporary - 1);
        assert_eq!(
            agent.is_less_than(one, s, true),
            Err(Abrupt::Terminated(Termination::MemoryBudget))
        );
        assert_eq!(
            agent.heap.accounting.used(),
            used,
            "after the memory refusal"
        );
        agent.heap.accounting.set_limit(1 << 24);
        let before = agent.steps;
        assert_eq!(agent.is_less_than(t, one, true), Ok(Some(false)));
        assert_eq!(agent.steps - before, steps, "steps of the answer");
        assert_eq!(agent.heap.accounting.used(), used, "after the answer");
    }
}

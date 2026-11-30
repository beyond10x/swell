//! The runtime semantics of the ES5 operators (ECMA-262 13): ApplyStringOrNumericBinaryOperator
//! (`#sec-applystringornumericbinaryoperator`), the Number operations of 6.1.6.1
//! (`#sec-numeric-types-number-add` and beside it) that the ES5 operators use, the results of
//! `typeof` (`#sec-typeof-operator`), and string concatenation bounded by `string_length`: a
//! result longer than the bound throws a `RangeError` before it is allocated (decision 2).
//! Equality and the relational comparison are `ops/testing.rs`. Written by
//! `story:object-model-and-realms`.
//!
//! `**` (Number::exponentiate, 6.1.6.1.3, `#sec-numeric-types-number-exponentiate`) is not an
//! ES5 operator: its result is implementation-approximated, and it is the one function
//! `swell_num::math::exponentiate` that `Math.pow` calls too (`story:exponentiation-operator`).

use super::conversion::{number_to_int32, number_to_uint32};
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::value::{StringRef, Value};
use swell_num::fmath;

/// A binary operator of ApplyStringOrNumericBinaryOperator: ES5's set and `**`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Exponentiate,
    LeftShift,
    SignedRightShift,
    UnsignedRightShift,
    BitwiseAnd,
    BitwiseXor,
    BitwiseOr,
}

/// The Number operation of `operator` (6.1.6.1, Table 2).
pub(crate) fn number_operation(operator: BinaryOperator, x: f64, y: f64) -> f64 {
    let shift = number_to_uint32(y) % 32;
    match operator {
        // Number::add, ::subtract, ::multiply and ::divide are IEEE 754-2019 operations
        // rounding to nearest, ties to even, which f64 arithmetic is.
        BinaryOperator::Add => x + y,
        BinaryOperator::Subtract => x - y,
        BinaryOperator::Multiply => x * y,
        BinaryOperator::Divide => x / y,
        // Number::remainder truncates like C's fmod, which `fmath::fmod` computes in Rust, with the
        // clause's NaN, infinity and zero cases.
        BinaryOperator::Remainder => fmath::fmod(x, y),
        // Number::exponentiate (6.1.6.1.3, `#sec-numeric-types-number-exponentiate`): the
        // function of `swell-num` that `Math.pow` calls, its special cases in the clause's order.
        BinaryOperator::Exponentiate => swell_num::math::exponentiate(x, y),
        BinaryOperator::LeftShift => f64::from(number_to_int32(x).wrapping_shl(shift)),
        BinaryOperator::SignedRightShift => f64::from(number_to_int32(x) >> shift),
        BinaryOperator::UnsignedRightShift => f64::from(number_to_uint32(x) >> shift),
        BinaryOperator::BitwiseAnd => f64::from(number_to_int32(x) & number_to_int32(y)),
        BinaryOperator::BitwiseXor => f64::from(number_to_int32(x) ^ number_to_int32(y)),
        BinaryOperator::BitwiseOr => f64::from(number_to_int32(x) | number_to_int32(y)),
    }
}

/// Number::unaryMinus (`#sec-numeric-types-number-unaryMinus`).
pub(crate) fn number_unary_minus(x: f64) -> f64 {
    -x
}

/// Number::bitwiseNOT (`#sec-numeric-types-number-bitwiseNOT`).
pub(crate) fn number_bitwise_not(x: f64) -> f64 {
    f64::from(!number_to_int32(x))
}

impl<H: Host> Agent<H> {
    /// ApplyStringOrNumericBinaryOperator (`#sec-applystringornumericbinaryoperator`): `+` of
    /// a String concatenates; otherwise the Number operation of two Numbers, the BigInt
    /// operation of two BigInts (`Agent::bigint_operation`), and a TypeError for one of each.
    pub(crate) fn apply_string_or_numeric_binary_operator(
        &mut self,
        left: Value,
        operator: BinaryOperator,
        right: Value,
    ) -> Completion<Value> {
        let (left, right) = if operator == BinaryOperator::Add {
            let keep = self.keep(right);
            let left_primitive = self.to_primitive(left, None);
            self.release(keep);
            let left_primitive = left_primitive?;
            let keep = self.keep(left_primitive);
            let right_primitive = self.to_primitive(right, None);
            self.release(keep);
            let right_primitive = right_primitive?;
            if matches!(left_primitive, Value::String(_))
                || matches!(right_primitive, Value::String(_))
            {
                let keep = self.keep(right_primitive);
                let left_string = self.to_string(left_primitive);
                self.release(keep);
                let left_string = left_string?;
                let keep = self.keep(Value::String(left_string));
                let right_string = self.to_string(right_primitive);
                self.release(keep);
                let right_string = right_string?;
                return Ok(Value::String(self.concatenate(left_string, right_string)?));
            }
            (left_primitive, right_primitive)
        } else {
            (left, right)
        };
        let keep = self.keep(right);
        let left_number = self.to_numeric(left);
        self.release(keep);
        let left_number = left_number?;
        // A BigInt the left operand's `valueOf` made is held by no other root while the right
        // operand's runs.
        let keep = self.keep(left_number);
        let right_number = self.to_numeric(right);
        self.release(keep);
        let right_number = right_number?;
        match (left_number, right_number) {
            (Value::Number(x), Value::Number(y)) => {
                Ok(Value::Number(number_operation(operator, x, y)))
            }
            // Step 7: the BigInt operation of Table 2.
            (Value::BigInt(x), Value::BigInt(y)) => {
                Ok(Value::BigInt(self.bigint_operation(operator, x, y)?))
            }
            // Step 5: the two types differ.
            (Value::BigInt(_), Value::Number(_)) | (Value::Number(_), Value::BigInt(_)) => {
                Err(self.throw_error(
                    ErrorKind::TypeError,
                    "Cannot mix BigInt and other types, use explicit conversions",
                ))
            }
            // ToNumeric answers a Number or a BigInt.
            _ => Err(self.fault()),
        }
    }

    /// The concatenation of two Strings (the `+` of 13.15.3 step 1.c and of 13.8.1). A result
    /// longer than `string_length` throws a `RangeError` before it is allocated; a step per
    /// code unit copied. The units are copied once, from both Strings into the new one
    /// ([`Heap::new_string_concat`](crate::heap::Heap::new_string_concat)). Before it, the bytes
    /// of a buffer of both Strings' units in 16 bits are charged and given back, as when the
    /// units were copied through such a buffer: the budget refuses where it did, and the most
    /// the heap reads is the same
    /// (`story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner`).
    pub(crate) fn concatenate(
        &mut self,
        left: StringRef,
        right: StringRef,
    ) -> Completion<StringRef> {
        let length = self
            .string_length(left)?
            .saturating_add(self.string_length(right)?);
        let length_units = length;
        let length = u64::try_from(length).unwrap_or(u64::MAX);
        if length > self.limits.string_length {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the string would be longer than string_length",
            ));
        }
        self.charge_steps(length)?;
        drop(self.hold_as_reserved::<u16>(length_units)?);
        match self.heap.new_string_concat(left, right) {
            Some(Ok(string)) => Ok(string),
            Some(Err(_)) => Err(self.terminate(Termination::MemoryBudget)),
            None => Err(self.fault()),
        }
    }

    /// The result of `typeof` (`#sec-typeof-operator-runtime-semantics-evaluation`, Table 41).
    pub(crate) fn type_of(&mut self, value: Value) -> Completion<&'static str> {
        Ok(match value {
            Value::Undefined => "undefined",
            Value::Null => "object",
            Value::Boolean(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Symbol(_) => "symbol",
            Value::BigInt(_) => "bigint",
            Value::Object(object) => {
                // B.3.6.1 (`#sec-IsHTMLDDA-internal-slot`): "undefined" for an Object with
                // [[IsHTMLDDA]].
                if self.is_html_dda(object)? {
                    "undefined"
                } else if self.has_call(object)? {
                    "function"
                } else {
                    "object"
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{BinaryOperator, number_bitwise_not, number_operation, number_unary_minus};
    use crate::host::agent::Agent;
    use crate::host::hooks::test_host::{
        NoHooks, agent_with_realm, agent_with_realm_and, enter, limits,
    };
    use crate::host::outcome::{Abrupt, Completion};
    use crate::host::{Cx, ErrorKind, HostCall};
    use crate::object::ordinary::OrdinaryData;
    use crate::realm::intrinsics::Intrinsic;
    use crate::value::{ObjectRef, Value};
    use alloc::string::String;

    /// `value`, held by a root for the rest of the test, so that a collection at a safe point
    /// (the feature `collect-every-safe-point`) keeps it.
    fn held(agent: &mut Agent<NoHooks>, value: Value) -> Value {
        core::mem::forget(agent.heap.roots.add(value));
        value
    }

    fn string(agent: &mut Agent<NoHooks>, text: &str) -> Value {
        let string = Value::String(agent.new_string_str(text).unwrap());
        held(agent, string)
    }

    fn text(agent: &mut Agent<NoHooks>, value: Value) -> String {
        let Value::String(string) = value else {
            panic!("{value:?} is not a String");
        };
        String::from_utf16(&agent.string_units_for_tests(string).unwrap()).unwrap()
    }

    /// A `valueOf` answering 7.
    fn seven(_cx: &mut Cx<'_, NoHooks>, _call: HostCall<'_>) -> Completion<Value> {
        Ok(Value::Number(7.0))
    }

    /// An ordinary object whose `valueOf` answers 7.
    fn object_of_seven(agent: &mut Agent<NoHooks>, realm: &crate::value::Realm) -> ObjectRef {
        let handle = agent.heap.roots.get_realm(&realm.0).unwrap();
        let value_of = agent
            .create_host_function(handle, "valueOf", 0, seven, false, None)
            .unwrap();
        let prototype = agent.intrinsic(handle, Intrinsic::ObjectPrototype).unwrap();
        let object = agent
            .ordinary_object_create(Some(prototype), OrdinaryData::Plain)
            .unwrap();
        let key = agent.name_key("valueOf").unwrap();
        agent
            .create_data_property(object, key, Value::Object(value_of))
            .unwrap();
        held(agent, Value::Object(object));
        object
    }

    /// IsLooselyEqual (`#sec-islooselyequal`): each step of the clause, and its symmetry.
    #[test]
    fn loose_equality_table() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let seven = Value::Object(object_of_seven(&mut agent, &realm));
        let other = Value::Object(object_of_seven(&mut agent, &realm));
        let one = string(&mut agent, "1");
        let one_again = string(&mut agent, "1");
        let empty = string(&mut agent, "");
        let blank = string(&mut agent, " \t\n\u{A0}\u{3000}");
        let zero = string(&mut agent, "0");
        let seven_text = string(&mut agent, "7");
        let n = Value::Number;
        let b = Value::Boolean;
        let cases = [
            (Value::Undefined, Value::Null, true),
            (Value::Undefined, Value::Undefined, true),
            (Value::Null, n(0.0), false),
            (Value::Undefined, b(false), false),
            (Value::Null, b(false), false),
            (n(1.0), one, true),
            (one, one_again, true),
            (n(f64::NAN), n(f64::NAN), false),
            (n(0.0), n(-0.0), true),
            (empty, n(0.0), true),
            (blank, n(0.0), true),
            (b(true), n(1.0), true),
            (b(false), zero, true),
            (b(true), one, true),
            (b(true), n(2.0), false),
            (seven, n(7.0), true),
            (seven, seven_text, true),
            (seven, b(true), false),
            (seven, seven, true),
            (seven, other, false),
            (seven, Value::Null, false),
            (one, Value::Null, false),
        ];
        for (x, y, expected) in cases {
            assert_eq!(agent.is_loosely_equal(x, y), Ok(expected), "{x:?} == {y:?}");
            assert_eq!(agent.is_loosely_equal(y, x), Ok(expected), "{y:?} == {x:?}");
        }
    }

    /// ApplyStringOrNumericBinaryOperator (`#sec-applystringornumericbinaryoperator`) and
    /// IsLessThan (`#sec-islessthan`): `+` concatenates when either primitive is a String and
    /// adds otherwise, after ToPrimitive; the other operators are the Number operations;
    /// relational comparison compares Strings by code units and other values as Numbers, NaN
    /// answering undefined.
    #[test]
    fn addition_and_relational() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let seven = Value::Object(object_of_seven(&mut agent, &realm));
        let a = string(&mut agent, "a");
        let two = string(&mut agent, "2");
        let n = Value::Number;
        let add = BinaryOperator::Add;

        assert_eq!(
            agent.apply_string_or_numeric_binary_operator(n(1.0), add, n(2.0)),
            Ok(n(3.0))
        );
        let sum = agent
            .apply_string_or_numeric_binary_operator(a, add, n(1.0))
            .unwrap();
        assert_eq!(text(&mut agent, sum), "a1");
        let sum = agent
            .apply_string_or_numeric_binary_operator(n(1.0), add, two)
            .unwrap();
        assert_eq!(text(&mut agent, sum), "12");
        let sum = agent
            .apply_string_or_numeric_binary_operator(seven, add, a)
            .unwrap();
        assert_eq!(text(&mut agent, sum), "7a");
        assert_eq!(
            agent.apply_string_or_numeric_binary_operator(seven, add, n(1.0)),
            Ok(n(8.0))
        );
        assert_eq!(
            agent.apply_string_or_numeric_binary_operator(Value::Boolean(true), add, Value::Null),
            Ok(n(1.0))
        );
        let undefined_sum = agent
            .apply_string_or_numeric_binary_operator(Value::Undefined, add, n(1.0))
            .unwrap();
        assert!(matches!(undefined_sum, Value::Number(x) if x.is_nan()));
        assert_eq!(
            agent.apply_string_or_numeric_binary_operator(two, BinaryOperator::Multiply, seven),
            Ok(n(14.0))
        );

        for (operator, x, y, expected) in [
            (BinaryOperator::Subtract, 1.0, 3.0, -2.0),
            (BinaryOperator::Divide, 1.0, 0.0, f64::INFINITY),
            (BinaryOperator::Divide, -1.0, 0.0, f64::NEG_INFINITY),
            (BinaryOperator::Remainder, 7.0, 3.0, 1.0),
            (BinaryOperator::Remainder, -7.0, 3.0, -1.0),
            (BinaryOperator::Remainder, 5.5, f64::INFINITY, 5.5),
            (BinaryOperator::LeftShift, 1.0, 31.0, -2_147_483_648.0),
            (BinaryOperator::LeftShift, 1.0, 33.0, 2.0),
            (BinaryOperator::SignedRightShift, -8.0, 1.0, -4.0),
            (
                BinaryOperator::UnsignedRightShift,
                -1.0,
                0.0,
                4_294_967_295.0,
            ),
            (BinaryOperator::BitwiseAnd, 5.0, 3.0, 1.0),
            (BinaryOperator::BitwiseXor, 5.0, 3.0, 6.0),
            (BinaryOperator::BitwiseOr, 5.0, 3.0, 7.0),
            (BinaryOperator::Exponentiate, 2.0, 10.0, 1024.0),
            (BinaryOperator::Exponentiate, f64::NAN, 0.0, 1.0),
            (BinaryOperator::Exponentiate, -0.0, -3.0, f64::NEG_INFINITY),
        ] {
            assert_eq!(
                number_operation(operator, x, y),
                expected,
                "{operator:?} {x} {y}"
            );
        }
        assert!(number_operation(BinaryOperator::Remainder, 1.0, 0.0).is_nan());
        assert!(number_operation(BinaryOperator::Remainder, -0.0, 1.0).is_sign_negative());
        assert!(number_operation(BinaryOperator::Exponentiate, 1.0, f64::INFINITY).is_nan());
        assert!(number_operation(BinaryOperator::Exponentiate, -8.0, 1.0 / 3.0).is_nan());
        assert_eq!(number_unary_minus(0.0).to_bits(), (-0.0_f64).to_bits());
        assert_eq!(number_bitwise_not(5.0), -6.0);

        let ten = string(&mut agent, "10");
        let nine = string(&mut agent, "9");
        let ab = string(&mut agent, "ab");
        assert_eq!(agent.is_less_than(n(1.0), n(2.0), true), Ok(Some(true)));
        assert_eq!(agent.is_less_than(a, ab, true), Ok(Some(true)));
        assert_eq!(agent.is_less_than(ab, a, true), Ok(Some(false)));
        assert_eq!(agent.is_less_than(ten, nine, true), Ok(Some(true)));
        assert_eq!(agent.is_less_than(ten, n(9.0), true), Ok(Some(false)));
        assert_eq!(agent.is_less_than(seven, n(8.0), false), Ok(Some(true)));
        assert_eq!(agent.is_less_than(a, n(1.0), true), Ok(None));
        assert_eq!(agent.is_less_than(n(f64::NAN), n(1.0), true), Ok(None));

        assert_eq!(agent.type_of(Value::Null), Ok("object"));
        assert_eq!(agent.type_of(seven), Ok("object"));
        let Value::Object(seven_object) = seven else {
            unreachable!()
        };
        let key = agent.name_key("valueOf").unwrap();
        let value_of = agent.get(seven_object, key).unwrap();
        assert_eq!(agent.type_of(value_of), Ok("function"));
        assert_eq!(agent.type_of(a), Ok("string"));
        assert_eq!(agent.type_of(Value::Undefined), Ok("undefined"));
    }

    /// Decision 2, `string_length`: a concatenation whose result would be longer than the
    /// bound throws a `RangeError` before the String is allocated; one exactly at the bound is
    /// made.
    #[test]
    fn concatenation_past_string_length_is_range_error() {
        let mut limits = limits();
        limits.string_length = 4;
        let (mut agent, realm) = agent_with_realm_and(limits);
        enter(&mut agent, &realm);
        let realm = agent.heap.roots.get_realm(&realm.0).unwrap();
        let ab = string(&mut agent, "ab");
        let cd = string(&mut agent, "cd");
        let cde = string(&mut agent, "cde");
        let sum = agent
            .apply_string_or_numeric_binary_operator(ab, BinaryOperator::Add, cd)
            .unwrap();
        assert_eq!(text(&mut agent, sum), "abcd");

        let strings_before = agent.heap.strings.slot_count();
        let thrown = agent.apply_string_or_numeric_binary_operator(ab, BinaryOperator::Add, cde);
        let Err(Abrupt::Throw(Value::Object(error))) = thrown else {
            panic!("{thrown:?}");
        };
        let range_error = agent
            .intrinsic(realm, Intrinsic::ErrorPrototype(ErrorKind::RangeError))
            .unwrap();
        assert_eq!(agent.get_prototype_of(error), Ok(Some(range_error)));
        // The only String made is the error's message: the String of 5 code units is not.
        assert_eq!(agent.heap.strings.slot_count(), strings_before + 1);
        let number_sum = agent.apply_string_or_numeric_binary_operator(
            Value::Number(12.0),
            BinaryOperator::Add,
            cde,
        );
        assert!(matches!(number_sum, Err(Abrupt::Throw(_))));
    }

    /// Decision 3, the memory budget: a concatenation holds the bytes of a buffer of both
    /// Strings' units in 16 bits while it makes the String, then gives them back, as it did when
    /// it copied the units through such a buffer. The most the heap reads during it is the
    /// reading before plus that buffer, and after it the reading before plus the String. With
    /// room for the String but not for that buffer it ends in `Terminated(MemoryBudget)` and
    /// makes no String: the budget refuses where it refused before the units were copied once
    /// (`story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner`).
    #[test]
    fn concatenation_holds_a_buffer_of_both_strings_while_it_copies() {
        let make = |memory: u64| {
            let mut limits = limits();
            limits.memory_bytes = memory;
            let (mut agent, realm) = agent_with_realm_and(limits);
            enter(&mut agent, &realm);
            let left = string(&mut agent, &"a".repeat(600));
            let right = string(&mut agent, &"b".repeat(400));
            (agent, realm, left, right)
        };
        let (mut agent, _realm, left, right) = make(limits().memory_bytes);
        let before = agent.heap.bytes();
        let growth = agent.heap.strings.growth_bytes();
        agent.heap.accounting.reset_high_water();
        let sum = agent
            .apply_string_or_numeric_binary_operator(left, BinaryOperator::Add, right)
            .unwrap();
        assert_eq!(agent.heap.accounting.high_water() - before, 2 * 1000);
        assert_eq!(agent.heap.bytes() - before, growth + 1000);
        assert_eq!(text(&mut agent, sum).len(), 1000);
        assert!(
            growth + 1000 < 2 * 1000,
            "the String alone fits the room below"
        );

        let (mut agent, _realm, left, right) = make(before + 2 * 1000 - 1);
        assert_eq!(agent.heap.bytes(), before);
        let strings_before = agent.heap.strings.slot_count();
        let refused =
            agent.apply_string_or_numeric_binary_operator(left, BinaryOperator::Add, right);
        assert!(
            matches!(
                refused,
                Err(Abrupt::Terminated(crate::host::Termination::MemoryBudget))
            ),
            "{refused:?}"
        );
        assert_eq!(agent.heap.strings.slot_count(), strings_before);
    }

    // The concatenation against the path before it.

    use alloc::format;

    /// A String record of `units` in the form asked (Latin-1, or 16-bit units whatever they
    /// are), held by a root for the rest of the test.
    fn string_record(
        agent: &mut Agent<NoHooks>,
        units: &[u16],
        latin1: bool,
    ) -> crate::value::StringRef {
        use crate::heap::string::HeapString;
        let (record, bytes) = if latin1 {
            let bytes: alloc::vec::Vec<u8> =
                units.iter().map(|&u| u8::try_from(u).unwrap()).collect();
            (
                HeapString::Latin1(bytes.into_boxed_slice()),
                units.len() as u64,
            )
        } else {
            (HeapString::Utf16(units.into()), 2 * units.len() as u64)
        };
        let string = agent.heap.new_string_record(record, bytes).unwrap();
        held(agent, Value::String(string));
        string
    }

    /// What a concatenation of `left` and `right` did: its outcome, the steps, the heap's
    /// reading after it and its high water during it against the reading before, the strings
    /// made, the form of the new record, and whether it is the String of the same units made
    /// another way under `===` and as a property key (its atom).
    fn concat_reading(
        agent: &mut Agent<NoHooks>,
        left: crate::value::StringRef,
        right: crate::value::StringRef,
    ) -> String {
        use crate::heap::string::HeapString;
        let mut units = agent.string_units_for_tests(left).unwrap();
        units.extend(agent.string_units_for_tests(right).unwrap());
        agent.steps = 0;
        agent.termination = None;
        let before = agent.heap.bytes();
        let made_before = agent.heap.strings.slot_count();
        agent.heap.accounting.reset_high_water();
        let result = agent.concatenate(left, right);
        let high = agent.heap.accounting.high_water() - before;
        let after = agent.heap.bytes() as i64 - before as i64;
        let made = agent.heap.strings.slot_count() - made_before;
        let steps = agent.steps;
        let outcome = match result {
            Ok(string) => {
                held(agent, Value::String(string));
                let form = match agent.heap.strings.get(string.handle) {
                    Ok(HeapString::Latin1(_)) => "latin1",
                    Ok(HeapString::Utf16(_)) => "utf16",
                    Err(_) => "stale",
                };
                agent.heap.accounting.set_limit(1 << 24);
                agent.termination = None;
                let reference = agent.new_string_value(&units).unwrap();
                held(agent, Value::String(reference));
                let equal = agent
                    .is_strictly_equal(Value::String(string), Value::String(reference))
                    .unwrap();
                let atom = agent.heap.intern_string(string).unwrap().unwrap();
                let reference_atom = agent.heap.intern_string(reference).unwrap().unwrap();
                let same_units = agent.string_units_for_tests(string).unwrap() == units;
                format!(
                    "ok {form}, equal {equal}, same atom {}, same units {same_units}",
                    atom.handle == reference_atom.handle
                )
            }
            Err(Abrupt::Throw(_)) => String::from("throw"),
            Err(other) => format!("{other:?}"),
        };
        format!("{outcome}, steps {steps}, heap {after:+}, high +{high}, strings made {made}")
    }

    /// A case of [`concatenation_readings_print`]: its name, the left side's units and whether
    /// they are Latin-1, the right side's and whether they are.
    type ConcatCase<N> = (N, alloc::vec::Vec<u16>, bool, alloc::vec::Vec<u16>, bool);

    /// Prints the readings of a concatenation for pairs of every kind of String, then at every
    /// byte of the memory budget from the reading before to one that lets it through (equal
    /// readings of neighbouring budgets on one line), each refusal followed by a concatenation
    /// on the same agent; for the comparison with the path before it, planted back as a mutant.
    /// It asserts what both paths hold: a refusal makes no String and leaves the reading as it
    /// was, the agent concatenates after it, and an answer is the String of both sides' units.
    #[test]
    fn concatenation_readings_print() {
        let mut limits = limits();
        limits.string_length = 40;
        let (mut agent, realm) = agent_with_realm_and(limits);
        enter(&mut agent, &realm);
        let latin =
            |n: usize| -> alloc::vec::Vec<u16> { (0..n).map(|i| 0x61 + (i % 26) as u16).collect() };
        let wide = |n: usize| -> alloc::vec::Vec<u16> {
            (0..n).map(|i| 0x3B1 + (i % 20) as u16).collect()
        };
        let low16 =
            |n: usize| -> alloc::vec::Vec<u16> { (0..n).map(|i| 0xE0 + (i % 31) as u16).collect() };
        let mut pairs: alloc::vec::Vec<ConcatCase<String>> = alloc::vec![
            ("empty+empty".into(), latin(0), true, latin(0), true),
            ("empty+latin1".into(), latin(0), true, latin(3), true),
            ("latin1+empty".into(), latin(3), true, latin(0), true),
            ("empty16+wide".into(), latin(0), false, wide(3), false),
            ("latin1+latin1".into(), latin(4), true, latin(5), true),
            ("latin1+wide".into(), latin(4), true, wide(5), false),
            ("wide+latin1".into(), wide(4), false, latin(5), true),
            ("low16+latin1".into(), low16(4), false, latin(5), true),
            ("latin1+low16".into(), latin(4), true, low16(5), false),
            ("low16+low16".into(), low16(4), false, low16(5), false),
            ("low16+wide".into(), low16(4), false, wide(5), false),
            ("wide+wide".into(), wide(4), false, wide(5), false),
            (
                "lead|trail".into(),
                alloc::vec![0x61, 0xD83D],
                false,
                alloc::vec![0xDE00, 0x62],
                false
            ),
            (
                "trail|lead".into(),
                alloc::vec![0xDE00],
                false,
                alloc::vec![0xD83D],
                false
            ),
            (
                "lone|latin1".into(),
                alloc::vec![0xD800],
                false,
                latin(2),
                true
            ),
            ("length 39".into(), latin(20), true, latin(19), true),
            ("length 40".into(), latin(20), true, latin(20), true),
            ("length 41".into(), latin(20), true, latin(21), true),
            ("length 41 wide".into(), wide(20), false, latin(21), true),
        ];
        for total in [1usize, 15, 16, 17, 40] {
            let half = total / 2;
            pairs.push((
                format!("{total} latin1"),
                latin(half),
                true,
                latin(total - half),
                true,
            ));
            pairs.push((
                format!("{total} wide"),
                wide(half),
                false,
                wide(total - half),
                false,
            ));
            pairs.push((
                format!("{total} low16+latin1"),
                low16(half),
                false,
                latin(total - half),
                true,
            ));
        }
        for (case, left, left_latin1, right, right_latin1) in &pairs {
            let left = string_record(&mut agent, left, *left_latin1);
            let right = string_record(&mut agent, right, *right_latin1);
            let reading = concat_reading(&mut agent, left, right);
            std::println!("adv-concat {case}: {reading}");
            if reading.starts_with("ok") {
                assert!(
                    reading.contains("equal true, same atom true, same units true"),
                    "{case}: {reading}"
                );
            }
        }
        agent.limits.string_length = 1 << 20;
        let budgets: [ConcatCase<&str>; 6] = [
            ("latin1 8+9", latin(8), true, latin(9), true),
            ("wide 8+9", wide(8), false, wide(9), false),
            ("low16 8+latin1 9", low16(8), false, latin(9), true),
            ("latin1 3+4", latin(3), true, latin(4), true),
            ("latin1 500+500", latin(500), true, latin(500), true),
            ("latin1 500+wide 500", latin(500), true, wide(500), false),
        ];
        for (case, left, left_latin1, right, right_latin1) in &budgets {
            let left = string_record(&mut agent, left, *left_latin1);
            let right = string_record(&mut agent, right, *right_latin1);
            let mut run: Option<(u64, String)> = None;
            let mut room = 0u64;
            loop {
                agent.heap.accounting.set_limit(1 << 24);
                let before = agent.heap.bytes();
                let slots = agent.heap.strings.slot_count();
                agent.heap.accounting.set_limit(before + room);
                let reading = concat_reading(&mut agent, left, right);
                agent.heap.accounting.set_limit(1 << 24);
                agent.termination = None;
                let passed = reading.starts_with("ok");
                if !passed {
                    assert_eq!(agent.heap.bytes(), before, "{case} +{room}: {reading}");
                    assert_eq!(agent.heap.strings.slot_count(), slots, "{case} +{room}");
                    let x = string(&mut agent, "x");
                    let y = string(&mut agent, "y");
                    let joined = agent
                        .apply_string_or_numeric_binary_operator(x, BinaryOperator::Add, y)
                        .unwrap();
                    assert_eq!(text(&mut agent, joined), "xy", "{case} +{room}");
                }
                match &run {
                    Some((_, last)) if *last == reading => {}
                    Some((from, last)) => {
                        std::println!("adv-concat-budget {case} +{from}..+{}: {last}", room - 1);
                        run = Some((room, reading));
                    }
                    None => run = Some((room, reading)),
                }
                if passed {
                    break;
                }
                room += 1;
                assert!(room < 1 << 14, "{case}: no budget lets it through");
            }
            if let Some((from, last)) = run {
                std::println!("adv-concat-budget {case} +{from}..: {last}");
            }
        }
    }

    /// `Agent::hold_as_reserved` charges what `Agent::reserve_vec` charges for the same count
    /// in an empty list, while held and after: for 0, 1, 15, 16, 17 and 1,000 with room, a
    /// count whose doubled size the budget refuses and whose own size it takes, and one it
    /// refuses both.
    #[test]
    fn hold_as_reserved_charges_what_reserve_vec_charges() {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let mut cases: alloc::vec::Vec<(usize, u64)> = alloc::vec::Vec::new();
        for count in [0usize, 1, 15, 16, 17, 1000] {
            cases.push((count, 1 << 20));
        }
        // 5 units: doubled to 16 (32 bytes) refused, its own 10 bytes taken; then neither.
        cases.extend([(5, 31), (5, 10), (5, 9), (5, 0), (1000, 1999), (1000, 2000)]);
        for (count, room) in cases {
            let reading = |agent: &mut Agent<NoHooks>, hold: bool| {
                agent.termination = None;
                agent.heap.accounting.set_limit(1 << 24);
                let before = agent.heap.bytes();
                agent.heap.accounting.set_limit(before + room);
                let (answer, held_bytes) = if hold {
                    let held = agent.hold_as_reserved::<u16>(count);
                    let bytes = agent.heap.bytes() - before;
                    (format!("{:?}", held.as_ref().map(|_| ())), bytes)
                } else {
                    let mut list = crate::heap::accounting::ChargedVec::<u16>::new();
                    let reserved = agent.reserve_vec(&mut list, count);
                    let bytes = agent.heap.bytes() - before;
                    (format!("{reserved:?}"), bytes)
                };
                let left = agent.heap.bytes() - before;
                agent.heap.accounting.set_limit(1 << 24);
                (answer, held_bytes, left)
            };
            let held = reading(&mut agent, true);
            let reserved = reading(&mut agent, false);
            assert_eq!(held, reserved, "{count} units with {room} bytes of room");
        }
    }
}

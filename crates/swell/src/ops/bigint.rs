//! The BigInt operations of the engine (ECMA-262 6.1.6.2,
//! `#sec-ecmascript-language-types-bigint-type`; `docs/design/engine.md`, decisions 3, 4 and 6;
//! `docs/design/host-interface.md`, decision 3, `bigint_bits`). Written by
//! `story:bigint-values-and-literals`: a BigInt record made from a value of `swell-num`
//! ([`Agent::new_bigint`]), the record of a constant of the code ([`Agent::bigint_constant`]),
//! the limit and the charge of an operation before it computes ([`Agent::bigint_check_bits`],
//! [`Agent::bigint_charge`]), the reader of a record ([`Agent::bigint_shape`]),
//! BigInt::unaryMinus (`#sec-numeric-types-bigint-unaryMinus`), BigInt::toString in radix 10
//! (`#sec-numeric-types-bigint-tostring`) and BigInt::equal (`#sec-numeric-types-bigint-equal`).
//! Added by `story:bigint-arithmetic-and-bitwise-operators`: the BigInt operations of the
//! binary operators ([`Agent::bigint_operation`], Table 2 of
//! `#sec-applystringornumericbinaryoperator`), BigInt::bitwiseNOT ([`Agent::bigint_not`]) and
//! the 1n that `++` and `--` add or subtract ([`Agent::bigint_increment`]).
//!
//! Bounds. An operation is charged before it computes, from the cost functions of `swell-num`,
//! which bound it by its operands' lengths alone (`swell_num::bigint::Cost`), in the order the
//! engine charges a String it builds (`Agent::concatenate`): the limit first, the lower bound of
//! the result's bit length against `bigint_bits`, a `RangeError` above it; then a step per limb
//! operation (decision 3); then the scratch and the result as one temporary of 8 bytes a limb
//! (decision 4), held while the operation runs and given back when it returns. The record of a
//! result is charged by the room of its limbs with its slot before it is stored. A copy and a
//! comparison charge a step per limb past the first. A literal's BigInt is not limited: a value
//! from source text is bounded by the memory budget, as a String from source text is
//! (`docs/design/host-interface.md`, section 2, under the table of limits); every BigInt
//! computed at run time is. A step or memory refusal ends the run before the record is made.

use swell_num::bigint::{
    Alloc, BigInt, Bitwise, Cost, Counter, Division, Power, add_bits, add_cost, bitwise_bits,
    bitwise_cost, div_bits, div_cost, mul_bits, mul_cost, neg_cost, pow_bits, pow_cost, rem_bits,
    rem_cost, shift_bits, shift_cost, sub_bits, sub_cost, to_radix_cost,
};

use super::operators::BinaryOperator;
use crate::heap::accounting::{Charge, OverBudget};
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host, Termination};
use crate::value::{BigIntRef, StringRef};

/// `n` as a count of steps, bytes or bits.
fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Why an operation of [`Agent::bigint_operation`] made no value.
enum Refusal {
    /// A zero divisor (6.1.6.2.5 and .6, step 1): a RangeError.
    ByZero,
    /// A negative exponent (6.1.6.2.3, step 1): a RangeError.
    NegativeExponent,
    /// The allocator refused a reservation: `Terminated(MemoryBudget)`.
    Alloc,
    /// A stale handle, or an operator with no BigInt operation: `Terminated(EngineFault)`.
    Fault,
}

impl From<Alloc> for Refusal {
    fn from(_: Alloc) -> Refusal {
        Refusal::Alloc
    }
}

impl From<Division> for Refusal {
    fn from(division: Division) -> Refusal {
        match division {
            Division::ByZero => Refusal::ByZero,
            Division::Alloc => Refusal::Alloc,
        }
    }
}

impl From<Power> for Refusal {
    fn from(power: Power) -> Refusal {
        match power {
            Power::NegativeExponent => Refusal::NegativeExponent,
            Power::Alloc => Refusal::Alloc,
        }
    }
}

/// The lower bound of the bit length of the result of `a operator b` and the operation's cost,
/// from the operands' lengths and signs (and for `**` and the shifts the exponent's or the
/// shift's value) alone, by the bound and cost functions of `swell-num`; `None` for `>>>`,
/// which has no BigInt operation.
fn lower_bound_and_cost(operator: BinaryOperator, a: &BigInt, b: &BigInt) -> Option<(u64, Cost)> {
    let (x, y) = (a.bit_len(), b.bit_len());
    let (p, q) = (to_u64(a.limbs().len()), to_u64(b.limbs().len()));
    let (x_negative, y_negative) = (a.is_negative(), b.is_negative());
    let same_sign = x_negative == y_negative;
    let bitwise = |op| {
        (
            bitwise_bits(op, x, x_negative, y, y_negative),
            bitwise_cost(p, q),
        )
    };
    let ((lower, _), cost) = match operator {
        BinaryOperator::Add => (add_bits(x, y, same_sign), add_cost(p, q)),
        BinaryOperator::Subtract => (sub_bits(x, y, same_sign), sub_cost(p, q)),
        BinaryOperator::Multiply => (mul_bits(x, y), mul_cost(p, q)),
        BinaryOperator::Divide => (div_bits(x, y), div_cost(p, q)),
        BinaryOperator::Remainder => (rem_bits(x, y), rem_cost(p, q)),
        BinaryOperator::Exponentiate => (pow_bits(a, b), pow_cost(a, b)),
        BinaryOperator::LeftShift => (shift_bits(a, b, true), shift_cost(a, b, true)),
        BinaryOperator::SignedRightShift => (shift_bits(a, b, false), shift_cost(a, b, false)),
        BinaryOperator::BitwiseAnd => bitwise(Bitwise::And),
        BinaryOperator::BitwiseXor => bitwise(Bitwise::Xor),
        BinaryOperator::BitwiseOr => bitwise(Bitwise::Or),
        BinaryOperator::UnsignedRightShift => return None,
    };
    Some((lower, cost))
}

/// The BigInt operation of `operator` (Table 2) on `a` and `b`, by `swell-num`.
fn compute(
    operator: BinaryOperator,
    a: &BigInt,
    b: &BigInt,
    counter: &mut Counter,
) -> Result<BigInt, Refusal> {
    match operator {
        BinaryOperator::Add => Ok(a.add(b, counter)?),
        BinaryOperator::Subtract => Ok(a.sub(b, counter)?),
        BinaryOperator::Multiply => Ok(a.mul(b, counter)?),
        BinaryOperator::Divide => Ok(a.div(b, counter)?),
        BinaryOperator::Remainder => Ok(a.rem(b, counter)?),
        BinaryOperator::Exponentiate => Ok(a.pow(b, counter)?),
        BinaryOperator::LeftShift => Ok(a.shl(b, counter)?),
        BinaryOperator::SignedRightShift => Ok(a.shr(b, counter)?),
        BinaryOperator::BitwiseAnd => Ok(a.and(b, counter)?),
        BinaryOperator::BitwiseXor => Ok(a.xor(b, counter)?),
        BinaryOperator::BitwiseOr => Ok(a.or(b, counter)?),
        BinaryOperator::UnsignedRightShift => Err(Refusal::Fault),
    }
}

impl<H: Host> Agent<H> {
    /// The RangeError of a BigInt longer than `bigint_bits`.
    fn bigint_too_long(&mut self) -> Abrupt {
        self.throw_error(
            ErrorKind::RangeError,
            "the BigInt would have more bits than bigint_bits",
        )
    }

    /// A BigInt record of `value`. With `limited`, a magnitude of more bits than `bigint_bits`
    /// throws a RangeError before the record is made. The record is charged by the room of its
    /// limbs, with the arena's growth, before it is stored; over the budget the run ends in
    /// `Terminated(MemoryBudget)`.
    pub(crate) fn new_bigint(&mut self, value: BigInt, limited: bool) -> Completion<BigIntRef> {
        if limited && value.bit_len() > self.limits.bigint_bits {
            return Err(self.bigint_too_long());
        }
        match self.heap.new_bigint_record(value) {
            Ok(bigint) => Ok(bigint),
            Err(OverBudget) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// The limit of an operation, before it computes: a RangeError, whose message names
    /// `bigint_bits`, when `lower`, the lower bound of the bit length of its result, is above
    /// `bigint_bits`.
    pub(crate) fn bigint_check_bits(&mut self, lower: u64) -> Completion<()> {
        if lower > self.limits.bigint_bits {
            return Err(self.bigint_too_long());
        }
        Ok(())
    }

    /// The charge of an operation of `cost`, before it computes: a step per limb operation,
    /// then its scratch and its result as one temporary of 8 bytes a limb, which the answer
    /// holds and gives back when it drops, as the operation returns. Over the step budget the
    /// run ends in `Terminated(StepBudget)`, over the memory budget in
    /// `Terminated(MemoryBudget)`, with nothing held.
    pub(crate) fn bigint_charge(&mut self, cost: Cost) -> Completion<Charge> {
        self.charge_steps(cost.limb_ops)?;
        let limbs = cost.scratch_limbs.saturating_add(cost.result_limbs);
        match self.heap.accounting.hold(limbs.saturating_mul(8)) {
            Ok(charge) => Ok(charge),
            Err(OverBudget) => Err(self.terminate(Termination::MemoryBudget)),
        }
    }

    /// The reader of a record: the sign of the BigInt `value`, its bit length and its number of
    /// limbs; `Terminated(EngineFault)` for a stale handle.
    pub(crate) fn bigint_shape(&mut self, value: BigIntRef) -> Completion<(bool, u64, u64)> {
        match self.heap.bigint(value) {
            Ok(number) => Ok((
                number.is_negative(),
                number.bit_len(),
                to_u64(number.limbs().len()),
            )),
            Err(_) => Err(self.fault()),
        }
    }

    /// The BigInt of a constant of the code, the limbs of a literal's value
    /// (`Instruction::BigInt`): a step per limb copied past the first, and the bytes of the
    /// record asked of the budget, before the copy is made; the record by
    /// [`Agent::new_bigint`], not limited.
    pub(crate) fn bigint_constant(&mut self, limbs: &[u64]) -> Completion<BigIntRef> {
        let length = to_u64(limbs.len());
        self.charge_steps(length.saturating_sub(1))?;
        let bytes = length
            .saturating_mul(8)
            .saturating_add(self.heap.bigints.growth_bytes());
        if self.heap.accounting.check(bytes).is_err() {
            return Err(self.terminate(Termination::MemoryBudget));
        }
        let Ok(value) = BigInt::from_limbs(limbs, false) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        self.new_bigint(value, false)
    }

    /// BigInt::unaryMinus (`#sec-numeric-types-bigint-unaryMinus`): -0n is 0n. The lower bound
    /// of the bit length of -x is the bit length of x, checked against `bigint_bits`; the copy
    /// is charged by `neg_cost` before it is made, and the record is limited.
    pub(crate) fn bigint_negate(&mut self, value: BigIntRef) -> Completion<BigIntRef> {
        let (_, bits, limbs) = self.bigint_shape(value)?;
        self.bigint_check_bits(bits)?;
        let charge = self.bigint_charge(neg_cost(limbs))?;
        let mut counter = Counter::new();
        let negated = match self.heap.bigint(value) {
            Ok(number) => number.neg(&mut counter),
            Err(_) => return Err(self.fault()),
        };
        let Ok(negated) = negated else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        let made = self.new_bigint(negated, true);
        drop(charge);
        made
    }

    /// BigInt::toString(x, 10) (`#sec-numeric-types-bigint-tostring`), the String of ToString
    /// (`#sec-tostring`): the decimal text, `-` before a negative value. The conversion is
    /// charged by `to_radix_cost` before it runs, and a step per code unit of the text before
    /// the String is made, as `Number.prototype.toString` charges; a text longer than
    /// `string_length` is a RangeError, as a concatenation's is (`Agent::concatenate`).
    pub(crate) fn bigint_to_string(&mut self, value: BigIntRef) -> Completion<StringRef> {
        let (_, _, limbs) = self.bigint_shape(value)?;
        let charge = self.bigint_charge(to_radix_cost(limbs, 10))?;
        let mut counter = Counter::new();
        let text = match self.heap.bigint(value) {
            Ok(number) => number.to_radix(10, &mut counter),
            Err(_) => return Err(self.fault()),
        };
        let Ok(text) = text else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        let length = to_u64(text.len());
        if length > self.limits.string_length {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the string would be longer than string_length",
            ));
        }
        self.charge_steps(length)?;
        let Ok(text) = core::str::from_utf8(&text) else {
            return Err(self.fault());
        };
        let string = self.new_string_str(text);
        drop(charge);
        string
    }

    /// BigInt::equal (`#sec-numeric-types-bigint-equal`): whether two BigInts have one value,
    /// for SameValueNonNumber (`#sec-samevaluenonnumber`, step 2). One record, or two of
    /// different signs or lengths, answer without a step; otherwise a step per limb compared
    /// past the first, before the limbs are read.
    pub(crate) fn bigint_equal(&mut self, x: BigIntRef, y: BigIntRef) -> Completion<bool> {
        if x == y {
            return Ok(true);
        }
        let (x_negative, _, x_limbs) = self.bigint_shape(x)?;
        let (y_negative, _, y_limbs) = self.bigint_shape(y)?;
        if x_negative != y_negative || x_limbs != y_limbs {
            return Ok(false);
        }
        self.charge_steps(x_limbs.saturating_sub(1))?;
        let equal = match (self.heap.bigint(x), self.heap.bigint(y)) {
            (Ok(x), Ok(y)) => Some(x == y),
            _ => None,
        };
        equal.ok_or_else(|| self.fault())
    }

    /// The BigInt operation of `operator` on `x` and `y` (Table 2 of
    /// `#sec-applystringornumericbinaryoperator`, `story:bigint-arithmetic-and-bitwise-operators`):
    /// `>>>` is a TypeError (BigInt::unsignedRightShift, `#sec-numeric-types-bigint-unsignedRightShift`)
    /// before anything else. Otherwise, before the operation computes: the lower bound of its
    /// result's bit length against `bigint_bits`, a RangeError above it; its steps; its result
    /// and its scratch as one temporary ([`Agent::bigint_charge`]): limit, steps, memory, the
    /// order of `Agent::concatenate`. Then the operation of `swell-num`: a zero divisor is a
    /// RangeError (`#sec-numeric-types-bigint-divide`, `#sec-numeric-types-bigint-remainder`,
    /// step 1), a negative exponent a RangeError (`#sec-numeric-types-bigint-exponentiate`, step
    /// 1), a reservation the allocator refuses `Terminated(MemoryBudget)`. The record is made by
    /// [`Agent::new_bigint`], limited, so a result whose exact length is above `bigint_bits`
    /// throws the RangeError there; the temporary is given back after. The steps of the whole
    /// operation are charged and the interrupt is read before it computes, and nothing reads
    /// the interrupt while it computes.
    pub(crate) fn bigint_operation(
        &mut self,
        operator: BinaryOperator,
        x: BigIntRef,
        y: BigIntRef,
    ) -> Completion<BigIntRef> {
        if operator == BinaryOperator::UnsignedRightShift {
            return Err(self.throw_error(
                ErrorKind::TypeError,
                "BigInts have no unsigned right shift, use >> instead",
            ));
        }
        let bounds = match (self.heap.bigint(x), self.heap.bigint(y)) {
            (Ok(a), Ok(b)) => lower_bound_and_cost(operator, a, b),
            _ => None,
        };
        let Some((lower, cost)) = bounds else {
            return Err(self.fault());
        };
        self.bigint_check_bits(lower)?;
        let charge = self.bigint_charge(cost)?;
        let mut counter = Counter::new();
        let result = match (self.heap.bigint(x), self.heap.bigint(y)) {
            (Ok(a), Ok(b)) => compute(operator, a, b, &mut counter),
            _ => Err(Refusal::Fault),
        };
        let value = match result {
            Ok(value) => value,
            Err(refusal) => {
                drop(charge);
                return Err(match refusal {
                    Refusal::ByZero => self.throw_error(ErrorKind::RangeError, "Division by zero"),
                    Refusal::NegativeExponent => {
                        self.throw_error(ErrorKind::RangeError, "Exponent must be non-negative")
                    }
                    Refusal::Alloc => self.terminate(Termination::MemoryBudget),
                    Refusal::Fault => self.fault(),
                });
            }
        };
        let made = self.new_bigint(value, true);
        drop(charge);
        made
    }

    /// BigInt::bitwiseNOT (`#sec-numeric-types-bigint-bitwiseNOT`): −x − 1, with the lower
    /// bound of `bitwise_bits` checked against `bigint_bits` and `bitwise_cost` charged before
    /// it computes, as [`Agent::bigint_operation`] does; the record is limited.
    pub(crate) fn bigint_not(&mut self, x: BigIntRef) -> Completion<BigIntRef> {
        let (negative, bits, limbs) = self.bigint_shape(x)?;
        let (lower, _) = bitwise_bits(Bitwise::Not, bits, negative, 0, false);
        self.bigint_check_bits(lower)?;
        let charge = self.bigint_charge(bitwise_cost(limbs, 0))?;
        let mut counter = Counter::new();
        let value = match self.heap.bigint(x) {
            Ok(number) => number.not(&mut counter),
            Err(_) => return Err(self.fault()),
        };
        let Ok(value) = value else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        let made = self.new_bigint(value, true);
        drop(charge);
        made
    }

    /// `++` (`up`) and `--` of a BigInt (`#sec-postfix-increment-operator` and beside it):
    /// BigInt::add or BigInt::subtract of 1n, through [`Agent::bigint_operation`]. The 1n is
    /// the record of a constant ([`Agent::bigint_constant`]), which no safe point separates from
    /// its use.
    pub(crate) fn bigint_increment(&mut self, x: BigIntRef, up: bool) -> Completion<BigIntRef> {
        let one = self.bigint_constant(&[1])?;
        let operator = if up {
            BinaryOperator::Add
        } else {
            BinaryOperator::Subtract
        };
        self.bigint_operation(operator, x, one)
    }
}

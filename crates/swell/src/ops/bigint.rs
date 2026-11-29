//! The BigInt operations of the engine (ECMA-262 6.1.6.2,
//! `#sec-ecmascript-language-types-bigint-type`; `docs/design/engine.md`, decisions 3, 4 and 6;
//! `docs/design/host-interface.md`, decision 3, `bigint_bits`). Written by
//! `story:bigint-values-and-literals`: a BigInt record made from a value of `swell-num`
//! ([`Agent::new_bigint`]), the record of a constant of the code ([`Agent::bigint_constant`]),
//! the limit and the charge of an operation before it computes ([`Agent::bigint_check_bits`],
//! [`Agent::bigint_charge`]), the reader of a record ([`Agent::bigint_shape`]),
//! BigInt::unaryMinus (`#sec-numeric-types-bigint-unaryMinus`), BigInt::toString in radix 10
//! (`#sec-numeric-types-bigint-tostring`) and BigInt::equal (`#sec-numeric-types-bigint-equal`).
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

use swell_num::bigint::{BigInt, Cost, Counter, neg_cost, to_radix_cost};

use crate::heap::accounting::{Charge, OverBudget};
use crate::host::agent::Agent;
use crate::host::outcome::{Abrupt, Completion};
use crate::host::{ErrorKind, Host, Termination};
use crate::value::{BigIntRef, StringRef};

/// `n` as a count of steps, bytes or bits.
fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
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
}

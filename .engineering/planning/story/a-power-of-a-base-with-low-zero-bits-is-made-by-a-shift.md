---
format: aep.planning-md/3
id: story:a-power-of-a-base-with-low-zero-bits-is-made-by-a-shift
kind: story
status: draft
title: A BigInt power of a base with low zero bits is made by a shift
summary: BigInt::pow multiplies untrimmed operands so that its count equals its cost; for a base of 2 that is about twice the limbs of the value and 3 to 5 times its limb operations. Backlog, from the second adversary pass on the unit of the powers, shifts and bit operations of wave big-3.
revision: 1
---
## Context

`BigInt::pow` of `swell-num` (`crates/num/src/bigint/pow.rs`,
`story:swell-num-bigint-powers-shifts-and-bits`) multiplies untrimmed operands whose lengths
the base's bit length b and the exponent decide alone: base^k is held in ⌈b·k / 64⌉ limbs,
zero limbs at the top included, in two buffers of the length of the last product. That form
makes the count of limb operations equal to `pow_cost`, a function of the base's bit length
and the exponent alone, which the engine charges before it computes.

Where |base| is near 2^(b − 1) the operands are longer than the value. Read by the second
adversary pass on that story (`review-result:adversary-bigpow-pass-2`) and held by the test
`a_power_of_2_works_on_twice_the_limbs_of_its_value`: `2n ** 1000n` keeps 32 limbs of room
for a value of 16 limbs and counts 3 to 5 times the limb operations of the value's own
lengths. `2n ** n` is a usual way to write a large BigInt.

Not measured: the time of a power of 2 in the engine against another engine; the cost of
bases 10 and 16.

## Change

A power of a base whose low bits are zero is made from the power of its odd part and one
left shift: base = odd × 2^t, base^k = odd^k × 2^(t·k). For a base that is a power of two the
odd part is 1 and the power is one shift. `pow_cost` and `pow_bits` stay functions the engine
can evaluate before it computes, without a pass over more of the base than the story names
(the count of low zero bits of the base is an argument, or the fast path is taken only for a
base of one limb): the story's first step is to decide that form and to write it into
decision 6 of `docs/design/engine.md`. The count of limb operations stays equal to the cost,
and the peak equal to the sum of the buffers.

## Acceptance

- `2n ** 1000n` keeps no more room than `result_limbs` of its cost, and that cost's
  `result_limbs` is the limbs of the value plus at most one.
- The tests of `bigint_ops::` hold with the new cost: counted ≤ cost ≤ 2 × counted + 64,
  the peak as a sum of buffers, each bit bound reached, the ends of `u64`.
- The cost function ends within a number of steps polylogarithmic in its arguments, held by
  the test of the story's form.
- A power of an odd base costs what it costs before the change.

## Out of scope

- The engine's operators and their charges (`story:bigint-arithmetic-and-bitwise-operators`).
- Another multiplication method.

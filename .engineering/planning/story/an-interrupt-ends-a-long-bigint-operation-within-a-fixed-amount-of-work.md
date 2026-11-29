---
format: aep.planning-md/3
id: story:an-interrupt-ends-a-long-bigint-operation-within-a-fixed-amount-of-work
kind: story
status: draft
title: An interrupt ends a long BigInt operation within a fixed amount of work
summary: One BigInt operation reads the interrupt once, before it computes; a division at bigint_bits 2^20 ran 1,982 ms in a debug build. Backlog, found by the adversary of the BigInt arithmetic unit of wave big-3.
revision: 2
---
## Context

Found by the adversary of `story:bigint-arithmetic-and-bitwise-operators` (wave big-3,
slice 12) on 2026-11-29, in its first pass, on the unit's branch at `777b3993`.

- One BigInt operation (`Agent::bigint_operation`, `crates/swell/src/ops/bigint.rs`)
  compares the lower bound of its result with `bigint_bits`, charges the steps of the
  whole operation from its cost, which reads the interrupt, and then computes in
  `swell-num` without a further read.
- `docs/design/host-interface.md`, section 12, bounds the delay of an interrupt in a
  parse by a constant amount of work (a read per 4,096 code units and per 4,096 nodes).
  Nothing bounds it inside one BigInt operation but `bigint_bits`.
- Measured by the adversary in one pool job at `bigint_bits` 2^20, opt-level 0, at a load
  of about 27 on the build node: a value of 2^20 bits divided by one of 2^19 bits charged
  134,266,891 steps and ran 1,982 ms; the remainder of the same pair 1,699 ms; a product
  of two values of 2^19 bits 338 ms; a power with a result of 2^20 bits 343 ms. No
  reading of a release build was made.
- The work of `/` and `%` grows with the square of the length. A host that sets
  `bigint_bits` higher has only `memory_bytes` and the step budget to bound one
  operation, and the step budget is spent before the operation runs, not during it.
- The same holds for the conversions of the other units of slice 12 that charge once and
  then compute: StringToBigInt, `BigInt.prototype.toString` in every radix,
  `BigInt.asIntN` and `BigInt.asUintN`. Measured by the adversary of
  `story:bigint-constructor-and-prototype` on the build node, on that unit's branch at
  `0e42719d`: `toString` of a value of 8,192 limbs charged 69.8 million steps and ran
  0.763 s in radix 10, and 70.9 million steps and 0.564 s in radix 2; from 4,096 to
  8,192 limbs the time and the steps grow fourfold (`to_radix` of
  `crates/num/src/bigint/radix.rs` is quadratic in every radix).

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: the long loops of `swell-num`'s
integers (the schoolbook product, the division, the radix conversions) read a poll the
engine hands them between chunks of a fixed amount of limb work, so an interrupt ends one
operation as it ends a parse; the steps stay charged before the operation. That is a
change of `swell-num`'s interface and of section 12 of the host-interface design, so the
session that decides for the operator rules on it before it is planned. A second
direction to weigh with numbers: a lower default of `bigint_bits`.

## Acceptance

To be written when the story is planned. At least: a test sets the interrupt during one
division at the default `bigint_bits` and the run ends in `Terminated(Interrupted)` after
at most a stated amount of limb work, with every charge credited and the agent usable; no
step count of a script the gate's tests count changes; a release-build reading of the
four operations above is in the story; the sentence in the doc comment of
`bigint_operation` that says what is so today changes with it.

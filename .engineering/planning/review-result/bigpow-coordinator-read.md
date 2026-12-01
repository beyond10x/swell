---
format: aep.planning-md/3
id: review-result:bigpow-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigpow after two adversary passes: ready to merge'
relations:
- reviews: story:swell-num-bigint-powers-shifts-and-bits
revision: 1
---
Coordinator's read of the unit `bigpow` (`story:swell-num-bigint-powers-shifts-and-bits`,
wave big-3, slice 12, order 2) after two adversary passes and two corrections, 2026-11-28.
Verdict: ready to merge into the wave branch.

What the unit is. Three files of `swell_num::bigint` on the core of
`story:swell-num-bigint-core`: `pow.rs` (the power by left-to-right binary exponentiation),
`shift.rs` (`shl`, `shr`) and `bitwise.rs` (`and`, `or`, `xor`, `not` on the infinite two's
complement in one pass, `as_int_n`, `as_uint_n`), each operation with its cost function and
its bounds of the result's bit length. The engine does not use them yet.

The branch `impl/bigpow`, base `64def947`, head `3fc50893`, four commits; 8 files, 2,971
lines added and 5 removed; the library is 870 lines in three files, the test file
`crates/num/tests/bigint_ops.rs` 2,047:

- `3976bf9a`, the unit's work (7 files, 1,784 lines added).
- `f671282f`, correction 1 (5 files, 940 lines added and 185 removed).
- `9c316258`, correction 2 (3 files, 438 lines added and 26 removed).
- `3fc50893`, the coordinator's: the sentences of decision 6 in `docs/design/engine.md` on
  these operations.

Read by the coordinator: `shift.rs` whole (the left shift, the right shift with the floor
of a negative value, the three early returns), the small-base path and the product loop of
`pow.rs`, the library diff of both corrections whole (the bounds of `bitwise_bits` and the
doc), and each tightened bound against the two's complement by hand.

Pass 1 (on `3976bf9a`): green, 7 cases, none failing, 8 findings; no defect of the
library. 9 mutants passed the unit's 11 tests: five in the shifts of values of two limbs or
more (no test read their value), one that loosened the bound of a negative value shifted
right by its bit length, one that dropped the count of `0n ** e`, two that loosened an upper
bound of `bitwise_bits` for one order of the operands. Four notes: lower bounds of
`bitwise_bits` that are loose, the core's shared tests not joined, the `mod` lines sorted by
the formatter, and the untrimmed operands of a power. Correction 1 took the 7 cases, keyed
the reach tables by operation, signs and order, tightened five bounds of `bitwise_bits`,
added a test that holds the peak of each operation as the sum of its buffers, and wrote
the doc sentences. Ruled by the coordinator: the unit's tests stay in `bigint_ops.rs` and
the core's three shared tests are not grown; the `mod` lines stay where the formatter
sorts them; the power keeps its untrimmed operands, since its cost is a function of the
base's bit length and the exponent alone and its count equals the cost.

Pass 2 (on `f671282f`): green, 4 cases, none failing, 6 findings; the 8 findings of pass 1
closed. Every pair of values of up to 9 bits, both signs, lies within the bounds of
`bitwise_bits`; 33 mutants, of which 6 passed the unit's tests: two tightened bounds
loosened by one (the pair of two zeros reached the key of equal lengths) and four that
dropped a `free` of the counter (the tests read only the peak of a new counter). Four
notes: lower bounds still loose at some pairs of lengths, `as_n_bits` not read at the ends
of `u64`, the doc of `shr` without the sentence on the limit, one doc line of 132 columns.
Correction 2 took the 4 cases, gave the pair of two zeros a key of its own, made the
run-twice case hold every public operation and every path that holds a buffer (6 more
mutants of a dropped `free`, each failing it), and wrote in the doc of `bitwise_bits`, key
by key, whether its bounds are reached at every pair of lengths; the exhaustive case
asserts those words. Ruled by the coordinator: the loose lower bounds stay; a lower bound is
a bound to refuse by.

On the head of correction 2 (`9c316258`), by the unit's runs: `bigint_ops::` 25 passed, the
story's filter 85 passed, `swell-num --test main` 238 passed, `--lib` 8; the CPU seconds of
the 25 tests alone sum to 2.416 in the default mode and 2.464 at the full count, the
longest 0.400; clippy, `forbid-unsafe-check`, `libm-check`, `nostd-build`, `test-main.sh
check` and the formatter exit 0. The mutants of both passes and of both corrections that
fail a test by an assertion: S1 to S7, S13, S14, P1 to P3, L1, L5, P8a to P8d, F1 to F6.

What the unit leaves for others:

- The untrimmed operands of a power cost a base near a power of two: `2n ** 1000n` keeps
  32 limbs of room for a value of 16 and counts 3 to 5 times the limb operations of the
  value's own lengths (pass 2). A backlog draft holds it.
- `pow`, `shl`, `shr` by a negative count and `as_uint_n` of a negative value reserve what
  their arguments ask and have no limit: `as_uint_n(2^32, −1n)` reserves 2^26 limbs. The
  stories of the engine that call them compare the lower bit bound with `bigint_bits`
  first; their briefs say so.
- The story's acceptance names "the 16 of `bigint::`"; the core has 60.

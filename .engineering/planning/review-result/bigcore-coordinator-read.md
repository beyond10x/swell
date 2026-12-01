---
format: aep.planning-md/3
id: review-result:bigcore-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit bigcore after two adversary passes: ready to merge'
relations:
- reviews: story:swell-num-bigint-core
revision: 1
---
Coordinator's read of the unit `bigcore` (`story:swell-num-bigint-core`, wave big-3, slice
12, order 1) after two adversary passes and two corrections, 2026-11-28. Verdict: ready to
merge into the wave branch.

What the unit is. `swell_num::bigint`: a signed integer of any length (a sign on a
magnitude of 64-bit limbs), with addition, subtraction, schoolbook and Karatsuba
multiplication, division by Knuth's algorithm D, the text in every radix from 2 to 36 both
ways, the reading of a String and of a literal, and the conversions to and from a Number.
Every buffer is reserved first and a refusal is a value; every operation has a cost
function of its operands' lengths alone and bounds of its result's bit length. The engine
does not use it yet.

The branch `impl/bigcore`, base `191775ed`, head `c4561caf`, seven commits; 13 files, 6,622
lines added and 7 removed; the library is 2,336 lines in six files, the test file 3,906:

- `c535fa46`, the unit's work.
- `5eef3603`, `0c65441a`, `e06733e3` and `c4561caf`, the coordinator's: the paragraph of
  decision 6 in `docs/design/engine.md`, written with the unit's numbers and corrected
  after each pass.
- `88a48da6`, correction 1 (8 files, 2,982 lines added and 427 removed).
- `bf90e790`, correction 2 (4 files, 1,157 lines added and 78 removed; 98 changed lines in the
  library).

Read by the coordinator: the library diff of correction 2 whole (`radix.rs`, `text.rs`, the
doc of `Counter`), and the design paragraph against the code and the pinned draft
(SnapToInteger, clause 7.1.6, read in the draft).

Pass 1 (on `5eef3603`): red, 19 cases, 2 failing, 10 findings. The findings: cost functions
that recurse without a memo and do not end at 2^63; operators that can overflow; a text
charged by its length and not by its digits; a result that keeps more room than its limbs;
the add-back charge of the division and `scratch_limbs` held by no test; the upper bound of
`add_bits` for opposite signs one too high; the design's list of `RangeError`s short of two
entries; the conversions to a Number without a counter. All taken with correction 1 but
one, by the coordinator's ruling: each product is not chosen by its count, the threshold
stays one length. Correction 1 changed signatures: a text is read in two calls (a scan and
the value of the scan), the Number conversions take the counter, and the counter follows
the limbs held at once.

Pass 2 (on `e06733e3`): the 10 findings of pass 1 closed; 8 cases, 2 failing, 8 findings.
What was found and what was done with each:

1. `scanned_value` panicked for a radix outside 2 to 36 in a `Scanned` a caller wrote by
   hand (its fields are public). Taken: such a scan gives 0n with no reservation and no
   limb operation; the other functions of the text take such a radix as 2 or 36.
2. The step bounds of the cost functions were 27 and 3 times the measured maxima, so two
   mutants passed. Taken: each function has a bound of its own, at most twice the most
   steps it takes, and both mutants fail by an assertion.
3. `to_radix_len` answered a finite length below the real one from about 2^59 limbs on.
   Taken: the lengths are computed in `u128` and answer `u64::MAX` where they pass `u64`.
4. A buffer of up to half the peak could go untold. Taken: for `div_rem`, `mul`,
   `to_radix` and `scanned_value` a test holds the peak as the sum of the buffers, and the
   mutant fails it.
5. An `Alloc` after a buffer was told leaves it counted. Not changed in code, by the
   coordinator's ruling: only an allocator failure between two reservations reaches it, the
   peak of a counter used again is then too high and never too low, and the doc of
   `Counter` says so.
6. A `pub const fn` named `*_cost` passed the check of the cost functions. Taken.
7. Two sentences of the design paragraph. Taken by the coordinator (`c4561caf`).
8. 13 tests of `crates/num/tests/to_string.rs`, a file the unit does not touch, take 1.507
   to 2.279 CPU seconds at their full count. No defect, by the coordinator's reading of
   the repository's rule: a test stays under 2.5 CPU seconds at its full count and under
   1.5 in the default mode, where each of the 13 takes at most 0.13.

The adversary's 27 cases of both passes are in the tests, none weakened; two of pass 2
were split so that each test stays under the bounds. The mutants of both passes fail a
test each (pass 1: T14b, S1 to S3, R1 to R3, R6, R7; pass 2: P1, P2, P3, P6, P7, K1b, X6
and the radix guard).

What the unit says is not proved: the step bound of the value's cost counts a level that
is cut twice only once; it holds on every argument the tests read, `u64::MAX` and every
radix included, and the test fails if a count passes it.

The readings, on the build node, from the unit's runs on `bf90e790`:

- The story's filter of `swell-num --test main`: `121 tests run: 121 passed, 92 skipped`,
  in the default mode and with `SWELL_FULL_COUNTS=1`; `--lib`: `8 tests run: 8 passed`.
- CPU seconds of each of the 60 tests of `bigint::` alone: in the default mode the sum is
  8.944 and the longest 0.824; at the full count 21.710 and 1.370.
- `cargo fmt --all --check`, `task clippy`, the check of the generated `tests/main.rs`,
  `nostd-build`, `forbid-unsafe-check` and `libm-check` exit 0.

What the read leaves open. The gate and the whole test262 run are read on the wave branch
after the merge. The epic's sentence on 32-bit limbs is stale (the code has 64-bit limbs,
as the story's Context says); it is rewritten at the close of the slice. The story's body
gains a section on what was delivered.

```findings
[]
```

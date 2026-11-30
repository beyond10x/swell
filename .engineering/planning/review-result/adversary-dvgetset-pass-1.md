---
format: aep.planning-md/3
id: review-result:adversary-dvgetset-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit dvgetset: no wrong answer; 8 of 18 mutants passed the unit''s two tests, the method''s name was built on every call, 2 mutants are equivalent; corrected'
relations:
- reviews: story:data-view-get-and-set
revision: 1
---
Adversary pass 1 on the unit dvgetset of wave big-4, on impl/dvgetset at bc6a3357 (before the correction 87b629ec), 2026-11-30.
The adversary's own report follows as it was given.

unit: dvgetset
verdict: green
cases: executed 2→14, red 0
origin: introduced 3, pre-existing 0, undecided 0
wrote-outside-worktree: the work directory `adversary-1` beside the unit's brief (logs, scripts and a copy of my cases)
needs-coordinator: no

No defect found in the implementation. In the 14 library tests with the filter `get_set` (the 2 unit tests plus my 12), nothing went red against the head; the part run and `cargo fmt --all -- --check` are green. The unit's two tests are thin: 8 of my 18 mutants survive them. My cases are not left in the tree, since the brief also asks for a clean tree and none of them fails.

**Finding 1 (warning, introduced).** The unit's two tests catch only 10 of my 18 mutants (10 killed, 8 survive them). Both mutants and my cases are measured below.
- The 8 are: offset dropped, value converted before index, `this` checked after the conversions, `setInt8` length 1, `getFloat16` mapped to Float32, `getBigInt64` mapped to BigUint64, index masked to 32 bits, a RangeError before the TypeError of a detached view.
- My cases catch all 8; the test262 part run presumably catches them too, but the gate does not run it.
- Reaches: a later edit of `get_set.rs` that passes the gate.

**Finding 2 (note, introduced).** `get_set.rs:204` and `:232` build the method name with `alloc::format!` on every call, success path included.
- That is one transient Rust `String` of about 30 bytes per call, not charged to the budget.
- The story ("nothing is allocated but the BigInt") and the module doc (line 8) say otherwise.
- The name is needed only on the error path of `data_view_of` and `bytes_of_view`. Pass the verb and the type to `data_view_of` and format there, or build the string lazily.
- Reaches: every `get` and `set` call. The size is bounded and constant, so nothing else leaks.

**Finding 3 (note, introduced).** Two mutants survive every test and are equivalent, not gaps.
- Bounds read before the conversions in `get_view_value`: `ToBoolean` runs no script, so the order cannot be seen.
- `littleEndian` of a one-byte type read from the arguments: it has no effect on one byte.
- Reaches: nothing.

## What held

- **Handles across safe points (item 1).** No allocation or collection on the success path between the last conversion and the write; only the error paths allocate, and they drop the held value.
  - Cases ran with a collection at every safe point: a new BigInt from a String, Boolean or Object, index and value objects that churn, a temporary view whose only buffer reference is the view, and `.call`, `Reflect.apply` and bound-function receivers.
  - Also covered: a resize or detach in the conversion, and a grow that writes the target byte from inside the `valueOf`.
  - Everything passed.
- **Clause order (item 2).** Logs of the `valueOf` calls match the clause for one Number type and one BigInt type.
  - A non-DataView `this` throws before any conversion; a negative or infinite index throws `RangeError` before the value is converted.
  - A detached view throws `TypeError` after both conversions; an index past the end throws `RangeError`.
  - `setBigInt64` with a Number and `setInt8` with a BigInt throw `TypeError` after ToIndex.
- **Edge values (item 3).** Every integer type wraps correctly, byte for byte, in both byte orders.
  - Float32 and Float64: `-0`, `NaN` and the infinities, plus Float32 overflow and subnormal ties.
  - Float16: rounding ties, subnormals and the double-rounding trap `1 + 2^-11 + 2^-40` (needs `3c01`).
  - BigInt: values over 64 bits wrap, and String and Boolean values convert.
  - NaN payloads read back as NaN.
  - `littleEndian` as an object, String, `0`, `''`, `0n`, a Symbol and a wrapper object.
- **Views (item 4).** An index of `2^32`, `2^53 - 1`, `2^53` and `1e300` gives `RangeError`, with no wrap.
  - Last-byte elements, a length-0 view, and a length-tracking and a fixed view over a buffer that grows and shrinks between calls and inside a conversion.
  - After `transferToFixedLength`, the old view throws `TypeError`.
- **Budgets and cost (item 5).** One step per call; I found no work that grows with an argument. A `getBigUint64` loop ends in `StepBudget`. A loop that keeps its BigInts under a 2 MiB budget ends in `MemoryBudget`. A caught-`RangeError` loop and a BigInt get/set loop leave `live_bytes` equal after a collection.
- **Shape (item 6).** All 22 methods have the right name and length, are writable, non-enumerable and configurable, have no `prototype`, are not constructors, and sit in the clause's key order.

## Mutants (item 7)

18 planted in `get_set.rs`, each run alone and restored. Each line gives the unit test that fails, then whether my cases also fail. U1 is `each_method_charges_one_step`, U2 is `a_view_and_its_buffer_are_held_across_a_conversion_that_allocates_and_resizes`.

| Mutant | Unit tests that fail | My cases |
|---|---|---|
| get byte order flipped | U2 | fail |
| set byte order flipped | U2 | fail |
| end check `>=` | U2 | fail |
| element size ignored | U2 | fail |
| `set` bounds read before the conversions | U2 | fail |
| ToNumber for a BigInt type | U2 | fail |
| `set` step dropped | U1 | none |
| `get` step dropped | U1 | none |
| detached view gives `RangeError` | U2 | fail |
| `set` ignores `littleEndian` | U2 | fail |
| `get` ignores `littleEndian` | U2 | fail |
| view offset dropped | none | fail |
| value converted before index | none | fail |
| `this` checked after the conversions | none | fail |
| `setInt8` length 1 | none | fail |
| `getFloat16` is Float32 | none | fail |
| `getBigInt64` is BigUint64 | none | fail |
| index masked to 32 bits | none | fail |
| RangeError before a detached TypeError | none | fail |
| `get` bounds before the conversions; one-byte `littleEndian` from the arguments | none | none (both equivalent) |

The table has 21 rows; the first, third, sixth and seventh rows of mutants M4b and M7 are the two equivalents of Finding 3 and the rest are the 16 non-equivalent mutants above, plus the three variants of byte order, `set` bounds and `littleEndian`.

## Cases added

All in `get_set.rs`, in the module `adversary_tests`, as 12 tests:
- `adversary_set_order_of_conversions_and_checks`
- `adversary_values_at_the_edges`
- `adversary_nan_payloads_and_little_endian_conversion`
- `adversary_views_offsets_and_resizing`
- `adversary_shape_of_the_22_methods`
- `adversary_a_set_with_new_bigint_survives_churn_and_every_collection`
- `adversary_error_paths_of_the_bounds_collect_nothing_they_need`
- `adversary_a_loop_of_getbiguint64_ends_in_the_step_budget_not_a_fault`
- `adversary_a_loop_of_getbiguint64_under_a_small_memory_budget_ends_in_a_budget`
- `adversary_a_caught_rangeerror_loop_leaks_nothing`
- `adversary_a_bigint_get_loop_leaks_nothing`
- `adversary_reentrancy_proxy_this_and_fixed_length_transfer`

They are removed from the tree and kept in `get_set.rs.withtests` in the work directory `adversary-1`.

In the collect mode `adversary_values_at_the_edges` and the memory-budget loop are `cfg`-gated out: they took 13 s and over 60 s there.

Times are nextest wall seconds. No test over 1 s in the default mode, apart from the memory-budget loop at 0.7 s. In the collect mode the slowest is `adversary_a_set_with_new_bigint_survives_churn_and_every_collection` at 1.1 s.

## Commands and results

- Unit tests, default mode: `each_method_charges_one_step` 0.009 s, `a_view_and_its_buffer_are_held...` 0.025 s.
- Unit tests, collect mode (`--features collect-every-safe-point --cargo-profile collect`): 0.017 s and 0.278 s.
- My filter `get_set`, default: `16 tests run: 16 passed, 429 skipped`.
- My filter `get_set`, collect: `14 tests run: 14 passed, 402 skipped`.
- Part run on the head: `passed 1197 bound 1197 B 739 F 458 R 0`, `check.sh` exit 0, `test262-refused 0`.
- `cargo fmt --all -- --check`: no output.
- `git status --short`: empty (shown after restoring the head file).

## Not attacked

- A `document.all`-like host object as `littleEndian`: the library test host has no hook for it.
- `SharedArrayBuffer`: not in the realm on this base.
- The ground files (`create.rs` byte pair, the codecs): used as given, nothing found.
- `task test-realm-sizes` and its 14 red runs: not re-run.

```findings
- file: crates/swell/src/builtins/data_view/get_set.rs
  line: 253
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Eight of eighteen planted mutants (offset dropped, value before index, this check after conversions, setInt8 length 1, getFloat16 as Float32, getBigInt64 as BigUint64, index masked to 32 bits, RangeError before detached TypeError) survive the unit two tests and are caught only by my cases or the part run the gate does not run.'
- file: crates/swell/src/builtins/data_view/get_set.rs
  line: 204
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'get_view_value and set_view_value (lines 204 and 232) build the method name with alloc::format! on every call, success included, one uncharged transient String per call, against the story and module doc that say only the BigInt is allocated; format it only on the error path.'
- file: crates/swell/src/builtins/data_view/get_set.rs
  line: 211
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'Two mutants survive every test and are equivalent (bounds read before ToBoolean in get_view_value, and littleEndian of a one-byte type read from the arguments) because ToBoolean runs no script and a single byte has no order.'
```

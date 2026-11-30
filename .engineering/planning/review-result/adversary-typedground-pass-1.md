---
format: aep.planning-md/3
id: review-result:adversary-typedground-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit typedground: no wrong answer in 16 cases; 17 of 52 mutants passed the unit''s tests; the text of HOST-232 named one side of its boundary; corrected'
relations:
- reviews: story:typed-array-ground
revision: 1
---
Adversary pass 1 on the unit typedground of wave big-4, on impl/typedground at 03990720 (before the correction d8ee2ff1), 2026-11-30.
The adversary's own report follows as it was given.

unit: typedground (story `typed-array-ground`, head `03990720`, base `da7eb749`)
verdict: green
cases: executed 38→54, red 0
origin: introduced 10, pre-existing 1, undecided 0
wrote-outside-worktree: adversary-1 (the work directory beside the unit's brief: scripts, logs, saved copies of the planted files)
needs-coordinator: yes

No case of mine is red on the unit's tree, and I found no defect in the implementation. The unit's own tests are thin, though: 18 of my 52 mutants survive them. Whether my cases are folded in, and the generated registry lines below, are for the coordinator.

## 1. `git --no-pager diff --stat`

```
 crates/swell/src/builtins/typed_array/mod.rs | 2 ++
 crates/swell/tests/main.rs                   | 4 ++++
 2 files changed, 6 insertions(+)
```

- Only test files changed. Every file of the implementation is byte-identical to `03990720`; `git status` shows nothing else modified.
- Untracked: `crates/swell/src/builtins/typed_array/adversary_create.rs`, `crates/swell/tests/adversary_typed_array_scripts.rs`, `crates/swell/tests/adversary_typed_array_budgets.rs`.
- `mod.rs` gets the line `#[cfg(test)] mod adversary_create;`, with a new `mod adversary_create;` line before `pub(crate) mod accessors;`.
- `main.rs` gets two registrations, `adversary_typed_array_scripts` and `adversary_typed_array_budgets`. `main.rs` is a generated registry, so a regeneration drops them.

## 2. Cases added (16, all green on the unit's tree)

- **`adversary_create.rs`, library, 8:** `adversary_validate_typed_array_follows_its_clauses`, `adversary_create_from_constructor_and_species_create_follow_their_clauses`, `adversary_create_same_type_uses_the_intrinsic_of_the_current_realm`, `adversary_the_element_helpers_at_and_past_the_length`, `adversary_a_byte_index_past_the_block_is_a_fault`, `adversary_values_of_the_buffer_in_both_byte_orders`, `adversary_bigint_values_of_the_buffer`, `adversary_relative_index_follows_its_clause`.
- **`adversary_typed_array_scripts.rs`, 4:**
  - `adversary_handles_across_safe_points`
  - `adversary_a_resizable_buffer_through_the_witness`
  - `adversary_the_ordinary_paths_that_meet_a_typed_array`
  - `adversary_the_constructor_clauses_and_their_order`
- **`adversary_typed_array_budgets.rs`, 4:**
  - `adversary_the_memory_budget_sweep_of_each_form`
  - `adversary_the_step_counts_are_linear_in_the_elements`
  - `adversary_the_keys_of_a_long_typed_array_end_at_a_budget`
  - `adversary_repeated_attempts_do_not_grow_the_heap`

**Red output.** None on the unit's tree. The reds of my first runs were wrong expectations of mine, which I fixed in the case:
- `-0.99` of 10 gives index 0 (`left: Ok(0)  right: Ok(10)`).
- A length-tracking array at offset 16 of a 40-byte buffer is `24/24/16`.
- `join` is not on `%TypedArray%.prototype` in this unit (slice 13), so I read through `Array.prototype.join`.
- `length` is not reachable through a plain-object prototype.
- The memory-sweep window and a 4-steps-an-element bound were mine.

**Mutants (52 planted, one build each).** Each file was put back and compared with `cmp`; every log says "identical to the saved copy", and the tree has no mutant left.

| Result | Mutants |
|---|---|
| Killed by the unit's tests: 34 | m01 m02 m05 m06 m07 m10 m13 m14 m15 m16 m17 m18 m19 m20 m21 m22 m23 m25 m26 m27 m30 m31 m32 m34 m35 m36 m37 m38 m39 m40 m41 m42 m49 m52 |
| Survive the unit's tests: 18 | m03 m04 m08 m09 m11 m12 m24 m28 m29 m33 m43 m44 m45 m46 m47 m48 m50 m51 |

My first set of cases killed 12 of the 18. I added cases for m12, m24, m47, m50 and m51, which killed those five. m46 survives and is equivalent.

| Mutant | Change | First killer of mine | Part-run test262 case that covers it |
|---|---|---|---|
| m03 | `typed_array.rs:116`: tracking length rounds up | `adversary_validate_typed_array_follows_its_clauses` | `TypedArray/prototype/length/resizable-array-buffer-auto.js` (resizes to `BPE*3-1`) |
| m04 | `typed_array.rs:130`: tracking byteLength | `adversary_validate_typed_array_follows_its_clauses` | `.../byteLength/resizable-array-buffer-auto.js` |
| m08 | `typed_array.rs:305`: `NaN` first-unit filter dropped | `adversary_the_ordinary_paths_that_meet_a_typed_array` | none found |
| m09 | `typed_array.rs:299`: 24-unit key cutoff | `adversary_the_ordinary_paths_that_meet_a_typed_array` | none found |
| m11 | `typed_array.rs:200`: fixed length over a resizable buffer | `adversary_a_resizable_buffer_through_the_witness` | none found |
| m12 | `typed_array.rs:385`: `writable:false` define accepted | `adversary_the_ordinary_paths_that_meet_a_typed_array` | `internals/DefineOwnProperty/key-is-numericindex-desc-not-writable.js` |
| m24 | `typed_array.rs:179`: detached buffer treated as byte length 0 | `adversary_a_resizable_buffer_through_the_witness` | none found |
| m28 | `constructor.rs:298`: offset at the buffer end | `adversary_validate_typed_array_follows_its_clauses` | none found |
| m29 | `constructor.rs:282`: detached check removed | `adversary_the_constructor_clauses_and_their_order` | `ctors/buffer-arg/detachedbuffer.js` |
| m33 | `constructor.rs:63`: prototype read before ToIndex | `adversary_the_constructor_clauses_and_their_order` | none found |
| m43 | `array.rs:138`: typed array holds indices in its list | `adversary_the_ordinary_paths_that_meet_a_typed_array` | none found |
| m44 | `array_buffer/mod.rs:72`: `isView` false for a typed array | `adversary_the_ordinary_paths_that_meet_a_typed_array` | `ArrayBuffer/isView/arg-is-typedarray*.js` |
| m45 | `constructor.rs:55`: prototype not kept | `adversary_the_constructor_clauses_and_their_order` (collect mode) | none: the part run is default mode |
| m47, m48, m50, m51 | `constructor.rs:369`, `375`, `423`, `422`: list, array, `next` and iterator not kept | `adversary_handles_across_safe_points` (collect mode); m47, m50, m51 only after my new cases | none: the part run is default mode |
| m46 | `constructor.rs:366`: `method` not kept | none | not applicable (equivalent) |

I checked the coverage of those cases by name and content only (I read the m03 case); I did not re-run the part.

m46 is equivalent because the root of `method` is not needed after the call. The two `expect(dead_code)` notes are in finding 8.

## 3. Suite runs (nextest verbatim, one test thread where I timed)

```
my cases, default:   Summary [   7.715s] 16 tests run: 16 passed, 2664 skipped
my cases, collect:   Summary [  50.551s] 16 tests run: 16 passed, 2609 skipped
unit filter, default: Summary [   3.502s] 38 tests run: 38 passed, 2642 skipped
unit filter, collect: Summary [  24.928s] 37 tests run: 37 passed, 2588 skipped
lib typed_array|array_buffer: Summary [   0.137s] 12 tests run: 12 passed, 342 skipped
whole -p swell --test main, default: Summary [  27.594s] 2323 tests run: 2323 passed, 3 skipped
```

- No test is red, so there was nothing to check against the base `da7eb749` and I built no base worktree.
- The unit filter ran one test fewer in collect mode (37 against 38); I did not look into which.
- I did not measure CPU, because the brief bans CPU timing. The times below are wall seconds at one test thread on a loaded host.
- **Unit's 12 `typed_array_*` tests:** default every one at or under 0.40 s, collect the slowest 1.97 s (`each_internal_method_of_a_typed_array_charges_its_step`).
- **My cases, default:** the sweep 5.7 s, steps 0.96 s, repeat 0.59 s, everything else at most 0.08 s. The sweep is over 5 s.
- **My cases, collect:** over the brief's 2 s ceiling (wall, not CPU):

| Case | Wall seconds |
|---|---|
| sweep | 14.4 |
| handles | 12.2 |
| ordinary paths | 7.2 |
| constructor clauses | 6.7 |
| resizable witness | 2.8 |
| repeat | 2.3 |
| steps | 2.2 |

- Sizes in collect mode are reduced: N is 2^7 against 2^11 in default, and the sweep step is 512 against 256.

## 4. Findings

1. **`typed_array.rs:179` (m24), introduced, warning.**
   - A detached buffer counted as byte length 0 leaves an empty or offset-0 array on it in bounds, so `values()` and `new TA(src)` stop throwing.
   - The unit's tests do not reach it, and I found no part-run case for it.
   - My resizable-witness case covers it (detached empty, at-end and tracking arrays).
2. **`typed_array.rs:200` (m11), introduced, warning.**
   - IsTypedArrayFixedLength is false for a fixed-length array on a resizable buffer. No test of the unit or the part run (by name) reaches it. My resizable-witness case does.
3. **`typed_array.rs:299` and `:305` (m08, m09), introduced, note.**
   - The first-unit filter of `NaN` keys and the 24-unit cutoff of canonical numeric keys are untested in the unit and, as far as I found, in the part run. My ordinary-paths case covers both.
4. **`typed_array.rs:116`, `:130`, `:385` and `constructor.rs:282` (m03, m04, m12, m29), introduced, note.**
   - The unit's tests do not reach them. The part run's named cases do (resizable `length` and `byteLength`, `DefineOwnProperty` `not-writable`, `detachedbuffer`).
5. **`constructor.rs:55`, `:369`, `:375`, `:422`, `:423` (m45, m47, m48, m50, m51), introduced, warning.**
   - The unit's tests run in both modes and still miss unrooted handles: the prototype, the hidden list, the new array, the iterator and `next`.
   - Triggers: script between two steps of an iterator, or between conversions of a list with later elements.
   - My handles and constructor cases kill all five in collect mode.
   - No implementation defect: I found no unrooted handle that matters.
6. **`constructor.rs:63` (m33), introduced, warning.**
   - Reading the prototype before ToIndex of the length survives; my constructor-clauses case kills it.
7. **`array.rs:138`, `array_buffer/mod.rs:72` (m43, m44), introduced, note.**
   - Typed array holding its indices in the list, and `isView` false for it, survive the unit's tests.
   - m44 is covered by `ArrayBuffer/isView/arg-is-typedarray*.js`; I found no case for m43.
8. **`create.rs:167` and `:180`, introduced, note.**
   - `typed_array_element_get` and `typed_array_element_set` have an unconditional `#[expect(dead_code)]`, while their siblings use `cfg_attr(not(test), ...)`.
   - The unit's tests never call them. My test does, which raises the build warning "this lint expectation is unfulfilled".
   - If my cases are folded in, change both to `cfg_attr(not(test), expect(...))`.
9. **`constructor.rs:140`, `typed_array.rs:164`, introduced, note.**
   - Measured by the sweep at `STEP` 128, default mode, 8192 elements.
   - For `length`, `array-like` and the two typed-array forms, the budget just under the need (the need minus 128 bytes) ends in `Terminated(MemoryBudget)`; below that it is a `RangeError`. The buffer fits but the record allocation fails.
   - The HOST-232 text only names the byte length against what is left of the budget.
10. **`constructor.rs:378`, pre-existing, note.**
    - The iterable form of `new Float64Array(array)` needs about 390 bytes of transient heap per element: need 3,223,958 bytes at 8192 elements. A short budget always ends in `Terminated(MemoryBudget)`, never `RangeError` (0 of 44 budgets).
    - `Array.from` (3,224,022) and `new Set` (3,092,950) behave the same, so the cause is the engine's iteration, not the unit.
    - The heap after a collection holds more bytes than before and does not grow on repetition (`adversary_repeated_attempts_do_not_grow_the_heap`).
11. **`typed_array.rs:471`, introduced, note, not exercisable here.**
    - `u32::try_from(length).unwrap_or(u32::MAX)` would list too few indices for a length of 2^32 or more. That needs a buffer of 4 GiB or more.

## 5. Attacked and could not break

- Handles across safe points, in both modes: fresh prototype from a getter in every argument form, valueOf and getters that run script, BigInt reads, failing elements.
- The witness over a resizable buffer: every state of the buffer, shrinking or detaching valueOf in write, define and set, the Array Iterator after out of bounds.
- Ordinary paths: `for in`, spread, `Object.assign`, `JSON.stringify`, a typed array as prototype, a Proxy over one.
- Constructor clauses and their order, and their attributes.
- The helpers of `create.rs`, in both byte orders.
- Step counts are linear in the elements and every step budget ends cleanly.
- The memory sweep, and the keys of a 2^22 array under small budgets.

## 6. Paths written outside the worktree

Only inside `adversary-1`, in the work directory beside the unit's brief:
- Scripts: `run-cases.sh`, `run-filter.sh`, `mutate.sh`, `run-mutants.sh`, `run-mutants2.sh`, `run-final.sh`, `fix1.sh`.
- Logs: `cases*.log`, `collect*.log`, `mine-*.log`, `unit-*.log`, `final-*.log`, `mut-*.log`, `mutants*.tsv`.
- Saved copies: `mut-*.orig`, `mod.rs.orig`, `main.rs.orig`.

The pool built on a remote node and synced the tree there; that is the pool's own output, not a path I wrote.

```findings
- file: crates/swell/src/object/typed_array.rs
  line: 179
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A mutant that reads a detached buffer as byte length 0 survives the unit tests, so an empty or offset-0 array on a detached buffer is in bounds and values() does not throw; no part-run case found.'
- file: crates/swell/src/object/typed_array.rs
  line: 200
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A mutant that makes a fixed-length array on a resizable buffer fixed length survives the unit tests; no part-run case found.'
- file: crates/swell/src/object/typed_array.rs
  line: 305
  category: boundary
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The NaN first-unit filter (line 305) and the 24-unit key cutoff (line 299) are untested by the unit; mutants survive and no part-run case found.'
- file: crates/swell/src/object/typed_array.rs
  line: 116
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Mutants of the tracking length (116) and byteLength (130), of a writable:false define (385) and of the detached check of new TA(buffer) (constructor.rs:282) survive the unit tests; the part run covers them by named cases.'
- file: crates/swell/src/builtins/typed_array/constructor.rs
  line: 369
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Mutants that do not keep the prototype (55), list (369), new array (375), iterator (422) or next method (423) survive the unit tests in collect mode; no unrooted handle that matters was found, the tests miss script between iterator steps and element conversions.'
- file: crates/swell/src/builtins/typed_array/constructor.rs
  line: 63
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A mutant that reads the prototype from NewTarget before ToIndex of the length survives the unit tests; no part-run case found.'
- file: crates/swell/src/object/array.rs
  line: 138
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Mutants that make a typed array hold its indices in the list (array.rs:138) or isView false for it (array_buffer/mod.rs:72) survive the unit tests.'
- file: crates/swell/src/builtins/typed_array/create.rs
  line: 167
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The unconditional expect(dead_code) on typed_array_element_get (167) and typed_array_element_set (180) is unfulfilled once a test calls them, unlike the cfg_attr(not(test)) of their siblings.'
- file: crates/swell/src/builtins/typed_array/constructor.rs
  line: 140
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'With a budget 128 bytes under the need the buffer fits but the record allocation ends in Terminated(MemoryBudget) instead of a RangeError; the HOST-232 text names only the byte length.'
- file: crates/swell/src/builtins/typed_array/constructor.rs
  line: 378
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'The iterable form needs about 390 bytes of transient heap per element and always ends in Terminated(MemoryBudget) when short (Array.from and new Set do the same).'
- file: crates/swell/src/object/typed_array.rs
  line: 471
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'Converting the length with unwrap_or(u32::MAX) would list too few indices for a length of 2^32 or more, which needs a buffer of 4 GiB or more and cannot be exercised here.'
```

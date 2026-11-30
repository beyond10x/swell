---
format: aep.planning-md/3
id: review-result:adversary-taset-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit taset: a source on the target''s own buffer over the budget ended the agent where the clause throws a RangeError; two steps an element where the story orders one; eight mutants held by no test; corrected'
relations:
- reviews: story:typed-array-set
revision: 1
---
Adversary pass 1 on the unit taset of wave big-4, on impl/taset at 248fac08 (before the correction 4fe30076), 2026-11-30.
The adversary's own report follows as it was given.

unit: taset
verdict: red
cases: executed 6→19, red 1
origin: introduced 13, pre-existing 0, undecided 0
wrote-outside-worktree: the directory `adversary-1` beside the unit's brief (scratch only: logs, scripts, copies of my cases)
needs-coordinator: yes (my cases are kept out of the tree; see "Cases")

The head is `248fac08`, and `git status --short` is empty at the end. Findings 1 to 3 are the ones to read first.

## Findings

1. **Memory, array-like path (the coordinator's item), warning, introduced.**
   - `new BigInt64Array(65536).set(Array(65536).fill('7'))` ends in `Terminated(MemoryBudget)` under a budget of 4 MiB above the arrays. The same happens with `.fill(true)`. The heap had risen by 2.36 MB when it ended.
   - The loop `set.rs:146-161` calls `typed_array_element_set`, which calls `to_bigint` (`object/typed_array.rs:278`). That makes one BigInt per String or Boolean element, and the loop has no safe point (they are only at call entry and dispatch, `host/agent.rs:1618`).
   - Typed-array sources are fine, so there is no blocker. BigInt64 and BigUint64 sources move bytes (`same_bytes`, `set.rs:214-229`), and every other element type converts through `f64` (`set.rs:231-272`). The heap rose by 1.3 to 1.7 KB for each of these cases:
     - BigInt64 into BigUint64, and the reverse;
     - the same type on another buffer;
     - the same type on one buffer, overlapping;
     - BigInt64 into BigUint64 on one buffer;
     - a plain Array of one repeated BigInt, which also answers.
   - My case `adversary_bigint_sources_under_a_memory_budget` is the one red case on the head.

2. **Memory, own-buffer list, warning, introduced.**
   - The list at `set.rs:239` takes 8 bytes per element, where the draft's CloneArrayBuffer clones `len × size` bytes.
   - An over-budget list ends the agent in `Terminated(MemoryBudget)`, which script cannot catch. The ground makes a script-sized request a `RangeError` with the agent alive (`heap/accounting.rs:511`, `try_new_charged_vec`), and the draft throws a `RangeError` where the clone cannot be made.
   - Measured: a buffer of 2^23 bytes under 64 MiB, `try { new Int8Array(b).set(new Uint8Array(b)) } catch (e) {}`, gives `Terminated(MemoryBudget)`. The agent state stays `Alive`. The unit's test pins this answer (`typed_array_set.rs:115-125`).
   - Judgement: a `RangeError` over a byte clone, or the `try_` form, is the ground's rule. I changed nothing.

3. **Steps, contract-drift, warning, introduced.**
   - The story orders one step an element. `set.rs:149` and `set.rs:153` charge two.
   - Per element, a plain `{length: n}` costs 3, a filled Array 2 and an Array with holes 4. The third step on a plain object is the prototype hop of `Get`, not the write, as the unit's test comment says (`typed_array_set.rs:65-69`).
   - CPU seconds, story test alone, five runs, default mode:

     | Budget | Committed charge | One step in the loop |
     |---|---|---|
     | 2^20 | 1.11 to 1.24 | 1.22 to 1.93 (3 of 5 over 1.5) |
     | 2^19 | 0.44 to 0.59 | 0.61 to 0.95 |
     | 2^18 | 0.19 to 0.29 | 0.32 to 0.44 |

   - With one step, a budget of 2^18 keeps the test under 1.0 s comfortably and 2^19 only marginally. The charge is not the lever for the test's time.

4. **Mutants that nothing of the unit catches, warning, introduced.**
   - The gate and the part run both pass these:
     - M3, the target's byte offset dropped (`set.rs:204-206`).
     - M5, the list skipped for a source before the target (`set.rs:237`).
     - M6, the source length read twice (`set.rs:120`).
     - M7, the RangeError and TypeError checks swapped (`set.rs:189-199`).
   - Only my model test (`adversary_bytes_equal_the_model`) or my order test (`adversary_order_of_the_checks`) catches them. The part run was run on these four and on M18 only.
   - These are caught by my cases, not by the unit's:
     - M20, the list used only for a source at or before the target (`set.rs:237`).
     - M22, the list not given back, by `adversary_the_own_buffer_list_is_given_back_on_every_way_out`.
     - M18, the index built with the source size. The part run catches it (`typedarray-arg-set-values-diff-buffer-other-type.js` and `...same-buffer-other-type.js`); the unit's six tests do not.
   - M4 (a byte copy for equal sizes, so Float32 into Int32) fails one unit test only by accident: `set_from_the_targets_own_buffer_charges_its_list_and_both_loops`, because Int8 and Uint8 become a byte copy there.

5. **The unit's claim about the ToObject wrapper is wrong, warning, introduced.**
   - Removing `agent.keep(Value::Object(source))` (`set.rs:121`) goes red in the collect mode.
   - The script defines `length` and indices 0 to 2 as accessors on `Number.prototype`. Each returns `{ valueOf() { churn(); … } }`, and then `t.set(5, 1)` runs. The case is `adversary_keeps_the_wrapper_and_the_value_across_collections`.
   - The unit's String source never runs script between two reads, so its test cannot catch this.

6. **The other two passing mutants are infeasible, note.**
   - M15, the keep of the element value (`set.rs:157`). `to_primitive` (`ops/conversion.rs:99-128`) has no safe point between `get_method` and `call_value`. The call holds the object as `this`, so the object is never unreferenced across a collection.
   - M16, the keep of the target (`set.rs:63`). The target is the `this` of the activation, as the comment at `set.rs:61` says.
   - Both stayed green in the collect mode, including with an added case (a `Symbol.toPrimitive` getter that answers a fresh function).

7. **The `target_offset == +Infinity` tests are redundant, note.** At `set.rs:139` and `set.rs:189` the sum is already `+Infinity`, which is greater than the length. M19, with them removed, is an equivalent mutant: no test fails.

## Items of the brief

1. **Order of the checks.** The code matches the pinned draft:
   - Offset conversion (`set.rs:80`) comes first, then the negative-offset RangeError, then target validation, then the source.
   - In SetTypedArrayFromTypedArray the RangeError (draft steps 13 and 14) comes before the TypeError (step 15), as in `set.rs:189-199`.
   - A BigInt source of length 2 into a Number target of length 1 gives RangeError, with or without an offset of `Infinity`. The same source of length 1 into a target of length 2 gives TypeError.
   - A `valueOf` that detaches the target, detaches the source, or makes either out of bounds gives TypeError. One that shrinks the target gives RangeError. One that grows it passes, and the length is read after the conversion.
   - All seven errors come from the realm of `set`, checked with a function of one realm called from another.
   - `this` that is no typed array throws before the offset is converted (the `valueOf` is called 0 times).
   - Sources:
     - `undefined` and `null` give TypeError, after the negative-offset RangeError.
     - A String, a Number, a function, a Proxy over an Array and a Proxy with a `get` trap that answers fresh objects work.
     - A Proxy over a typed array gives TypeError.
   - A `length` getter that detaches the target gives no error. The target's length is read before it (stale), so a getter that grows it gives RangeError and one that shrinks it writes only the indices that are still valid. Every getter is still called.
2. **Bytes against the model.**
   - `adversary_bytes_equal_the_model`: 104 pairs, 5 cases each, 520 in all, fixed seed, one buffer and two, random offsets and bit patterns. The pairs are the 10×10 pairs of the ten non-BigInt types (Float16 included) and the 2×2 of the two BigInt types. All pass.
   - NaN payloads are kept for the same type. Tables for the modulo and the clamp of `Uint8ClampedArray`, ties, `-0`, infinities and the BigInt edges all pass. A source of another type with a NaN gives a NaN.
3. **Faults.** Each `Err(agent.fault())` and each unchecked add is unreachable, from the code:
   - **Byte index and count** (`set.rs:204`, `set.rs:217`): `target_offset` is at most `target_length` after the range check, so the product stays inside the buffer, which is below 2^53 bytes.
   - **A read that answers no Number** (`set.rs:292`): BigInt sources go to the byte copy, and the content types match.
   - **`base + k`, `write += target_size`, `byte_index += size`**: each stays at or below the end of a validated range, and no script runs between the checks and the copy in the typed path.
   - Tried: a target at the end of its buffer, tracking arrays on a resizable buffer, an empty source at an offset equal to the target's length, and an array-like of length 2^53 - 1 (RangeError). All behave as the draft says.
4. **Steps.** The count of three is a plain object's (two in the loop, one hop in `Get`); see finding 3. All six paths end in the step budget and leave the agent usable: array-like, other type, same-type bytes, BigInt-pair bytes, own-buffer read loop, own-buffer same-type bytes.
5. **Memory.**
   - After 20 warm-up calls, 100 calls and 500 calls each leave `heap_bytes()` up by 10752 bytes (live 0) after two collections. There is no per-call leak. This held for 500 calls ended by the step budget in the read loop, 500 in the write loop, and 500 that complete.
   - M11, the list made at length 0, ends in `StepBudget` instead of `MemoryBudget`. The unit's own-buffer test catches it.
   - The over-budget answer is in finding 2.
6. **Handles.** Findings 5 and 6.
7. **Mutants.** In default mode; ids as in findings 4 to 7:

| Mutant | Unit test that fails |
|---|---|
| M1, content-type check dropped | `set_reads_an_overlapping_source_as_it_was_and_throws_the_errors_of_the_clause` |
| M2, `>=` for `>` | three of the unit's tests |
| M3, target byte offset dropped | none (only mine; the part run passes) |
| M4, byte copy for equal sizes | own-buffer test, by accident |
| M5, list skipped for a source before the target | none (only mine; the part run passes) |
| M6, source length read twice | none (only mine; the part run passes) |
| M7, RangeError and TypeError swapped | none (only mine; the part run passes) |
| M8, one conversion before the loop | keeps test, and mine |
| M9, charge dropped in the conversion loop | `set_from_a_typed_array_of_another_type_charges_a_step_per_element` |
| M10, write step by the source size | overlap test |
| M11, list at length 0 | own-buffer test |
| M12, M13, one loop charge dropped | `each_element_set_from_an_array_like_costs_the_same_steps` only (the story's test stays green) |
| M17, own-buffer path never taken | own-buffer test and overlap test |
| M18, index built with the source size | none (the part run catches it) |
| M23, M24, a charge dropped in a list loop | own-buffer test |

   - M14 and M22 are caught by my cases only (findings 4 and 5).
   - M19 is equivalent (finding 7).
8. **Shape.**
   - `length` 1, `name` "set", no `prototype`, and `new` throws.
   - The attributes are writable true, enumerable false, configurable true.
   - The own keys of `%TypedArray.prototype%` have `set` after `values` and before `@@toStringTag`, matching `realm_places.txt`. The test `builtins_symbol_values::the_realm_places_file_equals_the_walk` passes.
9. **Runs.**
   - The part run on the head: `passed 3114 bound 3114 B 3012 F 102 R 0`, check exit 0.
   - `cargo fmt --all -- --check`: exit 0.
   - CPU seconds of the unit's six tests alone, in the order of the unit's list:

     | Test | Default (5 runs) | Collect (3 runs) |
     |---|---|---|
     | `set_from_a_long_array_like_ends_in_the_step_budget` | 1.11 to 1.24 | 0.10 to 0.13 |
     | `each_element_set_from_an_array_like_costs_the_same_steps` | 0.058 to 0.071 | 0.013 |
     | `set_from_a_typed_array_of_another_type_charges_a_step_per_element` | 0.136 to 0.16 | 0.015 to 0.023 |
     | `set_from_the_targets_own_buffer_charges_its_list_and_both_loops` | 0.139 to 0.163 | 0.013 to 0.018 |
     | `set_keeps_the_values_and_the_source_its_conversions_hold_across_collections` | 0.010 to 0.022 | 0.075 to 0.077 |
     | `set_reads_an_overlapping_source_as_it_was_and_throws_the_errors_of_the_clause` | 0.010 to 0.021 | 0.026 to 0.027 |

## Cases

- The file is `crates/swell/tests/adversary_typed_array_set.rs`, 13 tests. It is kept in the `adversary-1/cases` directory beside the brief, together with `main.rs.with-adversary`. I removed it from the tree and took out the `mod adversary_typed_array_set;` line, so that the tree ends clean.
- To run it, copy the file back and add that `mod` line to `crates/swell/tests/main.rs`.
- Red on the head: `adversary_bigint_sources_under_a_memory_budget` (finding 1). The other 12 pass on the head.
- In the collect mode the model test runs 20 cases (a case there takes about 0.1 s; 832 took 80 s). The BigInt test returns at once there, since the item asks for the default mode.
- Tests over 1 s of CPU, default mode, alone:

  | Test | CPU seconds |
  |---|---|
  | `adversary_bytes_equal_the_model` | 1.0 to 1.4 |
  | `adversary_bigint_sources_under_a_memory_budget` | 1.4 to 1.5 (at the limit; cases at or under 1.5) |
  | `adversary_the_own_buffer_list_is_given_back_on_every_way_out` | 1.2 |
  | `adversary_story_test_budget_19` and `adversary_story_test_budget_18` | 0.4 to 0.6 and 0.2 to 0.3 |

## Commands run

All through the pool.
- nextest on the unit's tests, mine and the places test, default mode: 20 run, 19 passed, 1 failed (finding 1).
- nextest in the collect mode on the same filter: baseline exit 0.
- 21 default-mode mutants and 4 collect-mode ones (summaries in the `mut` and `mut2` directories).
- The part run on the head, and on M3, M5, M6, M7 and M18: M3, M5, M6 and M7 gave `passed 3114 bound 3114 B 3012 F 102 R 0`, check exit 0; M18 gave `failing` lines.
- The CPU timing runs on the build node.
- `cargo fmt --all -- --check`: exit 0.

## Not attacked

- Realm sizes (`task test-realm-sizes`).
- The full gate and `COLLECT_GATE_COUNT` (read from the names only: the unit adds one matching test, 651 to 652).
- `SharedArrayBuffer`, which is out of scope in the story.
- Mutants of `copy_data_block_bytes` itself (only read).
- The `create.rs` change (one `expect(dead_code)` removed).

```findings
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 146
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'An array-like of 65536 Strings or Booleans into a BigInt64Array ends in Terminated(MemoryBudget) under 4 MiB above the arrays because to_bigint makes a BigInt per element and the loop has no safe point; typed-array sources are byte copies or f64 and rise 1.7 KB at most.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 239
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The own-buffer list takes 8 bytes per element and an over-budget list ends the agent in MemoryBudget (an 8 MiB buffer under 64 MiB), where the draft clones len times size bytes and throws a RangeError and the ground makes a script-sized request a RangeError with the agent alive.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 149
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The array-like loop charges two steps where the story orders one; one step in the loop measured 1.22 to 1.93 CPU seconds on the story test at 2^20, while a budget of 2^18 keeps it under 0.45 s with one step, so the charge is not the lever.'
- file: crates/swell/tests/typed_array_set.rs
  line: 65
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The test comment says the third step of an element is charged by the write, but it is the prototype hop of Get on a missing key (a filled Array costs 2, one with holes 4), so the pinned 3 is brittle.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 204
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The target byte offset dropped from the target byte index (M3) fails no test of the unit and not the part run of test262; the index built with the source size (M18) fails only the part run; the model case catches both.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 237
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The own-buffer list skipped for a source before the target (M5) or used only at or before it (M20) fails no test of the unit and not the part run for M5; only the model case catches it.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 189
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Swapping the RangeError length check and the TypeError content-type check (M7) passes the unit tests and the part run; only the order case (a BigInt source of length 2 into a Number target of length 1) catches it.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 120
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The source length read twice (M6) passes the unit tests and the part run; the case with a length getter that counts its calls catches it.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 214
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A byte copy for element types of equal size (M4, Float32 into Int32) is caught by one unit test only by accident (Int8 and Uint8 become a byte copy), not by a test of a float into an integer type.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 246
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Not giving the own-buffer list back (M22, mem::forget) fails no test of the unit; the heap-delta case over 500 calls ended in each loop catches it, and the heap rise is constant at 10752 bytes for 100 and for 500 calls on the head.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 121
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The unit says no script can catch the removed keep of the ToObject wrapper (M14) but a Number source with accessors on Number.prototype whose elements run script makes it red in the collect mode.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 157
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'The removed keep of the element value (M15) and of the target (M16, line 63) cannot go red: no safe point lies between the Get and the end of the conversion (ops/conversion.rs to_primitive), the call holds its this, and the target is the this of the activation.'
- file: crates/swell/src/builtins/typed_array/set.rs
  line: 139
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'The target_offset == f64::INFINITY test (also at line 189) is redundant because the sum with +Infinity already exceeds the length, so removing it (M19) is an equivalent mutant.'
```

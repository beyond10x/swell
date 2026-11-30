---
format: aep.planning-md/3
id: review-result:adversary-tasearch-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tasearch: the walks of a BigInt array made one BigInt an element and ended in the memory budget; ten mutants passed the unit''s two tests; corrected'
relations:
- reviews: story:typed-array-search-and-join
revision: 1
---
Adversary pass 1 on the unit tasearch of wave big-4 with its addendum, on impl/tasearch at c9910d20 (before the correction c6aada28), 2026-11-30.
The adversary's own report follows as it was given.

unit: tasearch (story typed-array-search-and-join), branch `impl/tasearch`, head `c9910d20`, base `faebee43`
verdict: red (one case of mine fails: a BigInt64Array search of 2^19 elements ends in `Terminated(MemoryBudget)` at 64 MiB)
cases: executed 2→9 (default mode; the 2 of the unit, 7 of mine), red 1
origin: introduced 2, pre-existing 1, undecided 0
wrote-outside-worktree: 1 directory, `adversary-1` beside the unit's brief (generators, logs, copies of my cases). Inside the worktree only gitignored output: `.out/test262-adv`, a re-sorted `.out/part.cases.txt` and `target/`.
needs-coordinator: yes (finding 1 decision; two `mod` lines I added to the generated `tests/main.rs`; story text on the length)

## 1. `git --no-pager diff --stat`

```
 crates/swell/tests/main.rs | 4 ++++
 1 file changed, 4 insertions(+)
```
`git status --short` shows `M crates/swell/tests/main.rs`, `?? crates/swell/tests/adversary_tasearch_probes.rs` and `?? crates/swell/tests/adversary_tasearch_table.rs`. Every path is a test file. No implementation file changed: `search.rs` is byte-identical to the head, and `git diff --quiet HEAD -- crates/swell/src taskfiles crates/swell/tests/fixtures` is clean. The unit's own diff is still `8 files changed, 445 insertions(+), 19 deletions(-)`.

The tree is therefore not empty-clean: the brief says to leave the cases in the tree, so I left them. Copies are in `adversary-1/cases-copy`. To clean up: delete the two files and the two `mod adversary_tasearch_*` lines (with their `#[cfg]` lines) in `main.rs`.

## 2. Cases added

Both files are in `crates/swell/tests/`. I wrote each case before its first run, and every case also ran alone.

- **`adversary_tasearch_table.rs`**, `adversary_tasearch_clauses_against_reference_answers`
  - 24 scripts and the exact String each must answer. The answers come from node 22, except the two Float16 cases, which I computed by hand.
  - Covered: item 1 (fromIndex table, `lastIndexOf(x)` against `(x, undefined)`, length 0 without a `valueOf` call, order of `valueOf`, `this` validated before conversion, `at` table); item 2 (resize, shrink, grow, detach in `fromIndex`, the `at` index and the `join` separator; `toLocaleString` element methods that shrink, throw, answer an object with a throwing `toString`, answer a Symbol); item 3 (SameValueZero against strict equality, NaN payloads in Float32, Float64 and Float16, BigInt against Number, 64-bit edges, `join` of every element type against `Array.prototype.join`, null/Symbol/lone-surrogate separators); item 4 (identity, attributes, replaced `Array.prototype.toString` and `join`); item 8 (`length`, `name`, no `prototype`, not constructors).
  - Green now. It skips itself under `collect-every-safe-point`, where it ran about 50 s.
- **`adversary_tasearch_probes.rs`**
  - `adversary_a_bigint_walk_does_not_exhaust_the_budget_for_a_small_array`: **red**.
  - `adversary_join_with_a_long_separator_ends_like_array_join`: green.
  - `adversary_join_charges_the_steps_array_join_charges`: green.
  - `adversary_join_gives_its_charge_back_on_every_way_out`: green.
  - `adversary_what_the_walks_hold_survives_a_collection_at_every_safe_point`: green.
  - `adversary_to_string_is_the_array_prototype_function_of_each_realm`: green.
  - The last test makes the realm twice, the second after the first had `Array.prototype.toString` and `join` replaced.

Red output of the failing case, run alone (`run8.log` in `adversary-1`, written before any wider run):
```
assertion `left == right` failed: includes
  left: Terminated(MemoryBudget)
 right: Normal("false")
FAIL [   1.930s] adversary_tasearch_probes::adversary_a_bigint_walk_does_not_exhaust_the_budget_for_a_small_array
```

Times alone on the node:

| Test | Default | Collect |
|---|---|---|
| unit test 1 (`index_of_over_a_long_typed_array_ends_in_the_step_budget`) | 0.06-0.09 s | 0.38 s |
| unit test 2 (`a_search_method_holds_what_it_reads_across_script_that_resizes_the_buffer`) | 0.02 s | 0.36 s |
| my table | 0.19-0.30 s | skipped |
| my charge test | 2.4 s | skipped |
| my BigInt case | 1.9 s | skipped |
| my steps test | 0.7 s | skipped |
| my long-separator test | 0.45 s | skipped |
| my `holds` test | 0.02 s | 1.2 s |
| my `toString` realm test | 0.03 s | 0.17 s |

No test is over 5 s. Two are over 1.5 s in default mode, the charge test and the BigInt case; the BigInt case is red anyway.

## 3. Suite runs (after the cases existed)

- Default: `cargo nextest run --locked -p swell --no-fail-fast -E 'test(adversary_tasearch) | test(typed_array_search::)'` gave `9 tests run: 8 passed, 1 failed`, exit 100. The one failure is the BigInt case.
- Collect: the same filter with `--features collect-every-safe-point` gave `Summary [2.173s] 8 tests run: 8 passed`, exit 0. This ran before I added the BigInt case, which returns early in this mode.
- Part run on the head: `passed 3243 bound 3243 B 3012 F 231 R 0`, `check exit 0`, job exit 0.
- `cargo fmt --all -- --check`: exit 0. A first check showed diffs only in my own new files; I formatted them, and the unit's files were clean.
- Mutant batches: `mutants.log` and `mutants2.log`. The first batch has 22 rows; the 5 collect-mode rows of it were slow and are superseded by the second batch.

## 4. Findings

1. **Warning, introduced.** `crates/swell/src/builtins/typed_array/search.rs:123` and `:198`.
   - Measured: `includes`, `indexOf`, `lastIndexOf` and `join` on a BigInt array allocate one BigInt per element with no collection until the walk ends.
   - Numbers: about 128 bytes per element. At 2^18 the heap grows 33.5 MB, and `join('')` grows 46 MB. At 2^19 elements (a 4 MiB array) every one of the four ends in `Terminated(MemoryBudget)` at 64 MiB. A Float64Array of 2^20 elements is `Normal` (+8 MB).
   - Why: the engine collects only at safe points (`docs/design/engine.md`, "Collector"), and there is none inside the native loop.
   - Reached by: any script calling these methods on a BigInt64Array or BigUint64Array of about 2^19 elements or more under a 64 MiB budget; the budget scales the limit.
   - Origin: these walks are new. The allocation is the ground's `typed_array_element_get`.
   - Fix I would make, not applied: compare the raw 64 bits with the search BigInt without allocating in the three searches.
2. **Warning, introduced.** `crates/swell/tests/typed_array_search.rs:64`.
   - Of the 15 non-equivalent mutants I planted, the unit's two tests kill 8 (the mutant names are in part 5).
   - These 10 survive both of its tests and are killed only by my table or the part run, which the gate does not run:
     - `lastIndexOf` treating undefined as absent;
     - `at` with the index clamped, or without the negative check;
     - the length-0 answer after the conversion, in `includes`, `indexOf` and `lastIndexOf`;
     - `includes` and `indexOf` starting at 0;
     - `lastIndexOf` without `min(…, length - 1)`;
     - `join(undefined)` with "undefined" as separator.
   - Reached by: nothing at run time. This is a gap in the gate.
3. **Note, pre-existing.** `.engineering/planning/story/typed-array-search-and-join.md`.
   - The story says the length is read again after the `fromIndex` conversion. The pinned draft (ecma262.txt at the pin, §23.2.3) says otherwise.
   - `includes` quoted: "Let length be TypedArrayLength(taRecord). If length = 0, return false. Let k be ? ToClampedIndex(fromIndex, length). Repeat, while k < length, Let elementK be TypedArrayGetElement(obj, 𝔽(k))…".
   - `indexOf` and `lastIndexOf` have the same shape, with HasProperty before each element. The one length is read before the conversion.
   - The unit follows the draft; the story text is wrong, and my table confirms the behaviour.

## 5. Attacked and not broken

- **Mutants.** Unit test 2 means `a_search_method_holds_what_it_reads_across_script_that_resizes_the_buffer`; unit test 1 means `index_of_over_a_long_typed_array_ends_in_the_step_budget`; the rest are mine.

  | Mutant | Killed by |
  |---|---|
  | `includes` strict equality | unit test 2 |
  | `indexOf` SameValueZero | unit test 2 |
  | separator converted before validation | unit tests 1 and 2 |
  | first separator before the first element | unit test 2 |
  | `toLocaleString` calling `toString` of the element | unit test 2 |
  | `toLocaleString` name key set to `toString` | unit test 2 |
  | `join` appending an undefined element | unit test 2 |
  | `includes` without its per-element step | unit test 1 |
  | `lastIndexOf` undefined as absent | table only |
  | `at` clamped | table only |
  | `at` without the negative check | table only |
  | length-0 after conversion (three methods) | table only |
  | `includes` starting at 0 | table only |
  | `indexOf` starting at 0 | table only |
  | `lastIndexOf` without `min` | table only |
  | `join(undefined)` separator "undefined" | table only |

  Two mutants are equivalent: `lastIndexOf` starting at `length` (the first index is invalid and skipped, one extra step) and `at` with `k > length` (the element read already answers `undefined`).
- **Handles, the four survivors (item 6).** I planted the four unit mutants (element, answer, String, typed array not kept) and a fifth (separator not kept) in collect mode, with my `holds` probe on top of the unit's tests. All five stay green, so they are equivalent:
  - The typed array and the element are the `this` of an activation, which `trace_roots` marks (`object/builtin_function.rs:446-449`). After `invoke` the element is not read again (`search.rs:281-297`).
  - The answer is the `this` of its own `toString` and `valueOf` calls (`ops/conversion.rs:131-153`); no safe point lies between those calls.
  - The String is held across `append_string`, which runs no script.
  - The separator is not read again after its conversion: the elements are primitives and `toLocaleString` passes `None`.
- **Budgets (item 5).** 2^16 elements, separator 2^10 units, same call on `Array join` / generic on the typed array / typed `join`:
  - steps limit: `Terminated(StepBudget)` in 15.2 / 16.4 / 12.5 ms;
  - 8 MiB memory limit: `Terminated(MemoryBudget)` in 45.9 / 45.8 / 43.8 ms;
  - `string_length` 2^16: `RangeError` in 1.9 / 1.9 / 1.7 ms;
  - no fault in any variant, and the agent stays alive.
  - `t.join('ab')` on 1000 elements finishes at 4038 steps, `Array.prototype.join.call(t, 'ab')` at 5044: one step an element less, as the story says.
  - Charge given back: 7 rounds (`toLocaleString` throwing at the 50th element, separator throw, result over `string_length`, step budget in `join` and in `toLocaleString`, and the Array equivalents). I ran 6 blocks of 50 calls, 300 per round, not 500. Per round, `live_bytes()` stays 389162 and `heap_bytes()` is identical between blocks 5 and 6.
- **`install_to_string`.** A fault is unreachable. `Array.prototype.toString` is a data property defined by `create_array_constructor` (`builtins/array/mod.rs:151`). `array_prototype_method` (`realm/intrinsics.rs:934`) has the same shape 7 lines later. The setup closure runs after the intrinsics (`realm/mod.rs:384`), and nothing in between writes `Array.prototype`.
- **Shape and attributes.** `length` 1/1/1/1/1/0 and `name` match; no `prototype`; not constructors. `toString` is `{writable true, enumerable false, configurable true}` and keeps the first function after `Array.prototype.toString` and `join` were replaced. A call reads `this.join`. The second realm has its own function.
- **Not attacked:** the own-key order of the seven keys beyond what `the_realm_places_file_equals_the_walk` holds; `test-realm-sizes` and the whole gate; the red collect test the unit reports as already red on the base.

## 6. Paths written outside the worktree

Only the `adversary-1` directory beside the unit's brief. Gitignored output inside the worktree: `.out/test262-adv` and `.out/part.cases.txt`.

```findings
- file: crates/swell/src/builtins/typed_array/search.rs
  line: 198
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'includes, indexOf, lastIndexOf and join over a BigInt64Array allocate one BigInt (about 128 bytes) per element with no safe point in the native loop, so 2^19 elements (a 4 MiB array) end in Terminated(MemoryBudget) at 64 MiB where a Float64Array of 2^20 does not; adversary_a_bigint_walk_does_not_exhaust_the_budget_for_a_small_array is red'
- file: crates/swell/tests/typed_array_search.rs
  line: 64
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'ten mutants (lastIndexOf undefined as absent, at clamped or without the negative check, length-0 answer after the conversion in three methods, includes and indexOf starting at 0, lastIndexOf without min, join(undefined) separator) pass both unit tests and only the part run or adversary_tasearch_clauses_against_reference_answers kills them'
- file: .engineering/planning/story/typed-array-search-and-join.md
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'the story says the length is read again after the fromIndex conversion; the pinned draft reads it once before it, as the unit implemented'
```


## Addendum to pass 1 (the same adversary, the same head)

Item 10 (the coordinator's extra item) is a confirmed `blocker`: all five methods fail it on both BigInt array types. The earlier report stands except where this addendum changes it, and the new case is red.

## 10. The element-making walk (BigInt64Array and BigUint64Array of 65,536 elements)

**Code read first.** All five walks make a value an element; none compares the bytes.
- `typed_array_includes` (`search.rs:123`) calls `typed_array_element_get`.
- `typed_array_has_element` (`search.rs:198`) does the same for `indexOf` and `lastIndexOf`; it is called from the loops at `:150` and `:179`.
- `typed_array_join_elements` (`search.rs:249`) does it for `join` and `toLocaleString`.
- That function reaches `get_value_from_buffer`, which makes a BigInt with `new_bigint`. There is no safe point inside the loops.

**Case (new, red).** `adversary_a_whole_bigint_walk_fits_four_mebibytes_above_the_array`, in `crates/swell/tests/adversary_tasearch_probes.rs`.
- Setup per kind: `var t = new BigInt64Array(65536)` (and `BigUint64Array`).
- The memory budget is the heap that holds the array plus 4 MiB.
- The call is `t.<method>.length`, with every element 0 and the search value `1n`, so the walk is whole.
- It runs in the default mode and is skipped with `collect-every-safe-point`.
- Run alone, it failed after 0.81 s.

**Result.** Every method ends in `Terminated(MemoryBudget)` on both array types:

| Method | Outcome | Heap rise |
|---|---|---|
| `t.includes(1n)` | `Terminated(MemoryBudget)` | +2,098,552 |
| `t.indexOf(1n)` | `Terminated(MemoryBudget)` | +2,098,548 |
| `t.lastIndexOf(1n)` | `Terminated(MemoryBudget)` | +2,098,564 |
| `t.join('')` | `Terminated(MemoryBudget)` | +3,907,952 |
| `t.toLocaleString()` | `Terminated(MemoryBudget)` | +2,997,546 (BigUint64Array: +2,997,542) |

The other three BigUint64Array rows match the BigInt64Array rows to within a few bytes. The heap rise is read after the walk was cut off by the budget, so it is the minimum the walk needed.

This is the same defect as finding 1 and the same lines, now at the coordinator's size and budget.
- `join` and `toLocaleString` also make one String an element, which Number arrays do too. The BigInt per element is the new cost.
- `at` makes one BigInt per call and is not affected.
- What reaches it: any script calling these methods on a BigInt array of 65,536 elements, 512 KiB of array, under a 4 MiB budget above it.
- Origin: introduced. The walks are new; the allocation comes from the ground's `typed_array_element_get`.
- Fix I would make, not applied: compare the raw 64 bits against the search BigInt in the three searches, without making a value. `join` and `toLocaleString` need the BigInt only for its text.

The earlier verdict is unchanged (red); only the cases line moves. The tree state is as before: search.rs is byte-identical to the head, `cargo fmt --all -- --check` exits 0, and `git status --short` lists only `M crates/swell/tests/main.rs` and the two `adversary_tasearch_*` files in `crates/swell/tests/`. A copy of the probes file is in `adversary-1/cases-copy`. I wrote no new path outside the worktree, only into the `adversary-1` directory.

Header update: `cases: executed 2→10 (default mode; the 2 of the unit, 8 of mine), red 2`, `origin: introduced 3, pre-existing 1, undecided 0`.

```findings
- file: crates/swell/src/builtins/typed_array/search.rs
  line: 198
  category: boundary
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'includes, indexOf, lastIndexOf, join and toLocaleString over a BigInt64Array or BigUint64Array of 65536 elements make a BigInt an element at search.rs:123, :198 and :249 with no safe point, and each ends in Terminated(MemoryBudget) under 4 MiB above the array (heap +2.1 MB or more); adversary_a_whole_bigint_walk_fits_four_mebibytes_above_the_array is red'
- file: crates/swell/src/builtins/typed_array/search.rs
  line: 198
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the same walk over 2^19 BigInt elements ends in Terminated(MemoryBudget) at 64 MiB where a Float64Array of 2^20 does not; adversary_a_bigint_walk_does_not_exhaust_the_budget_for_a_small_array is red'
- file: crates/swell/tests/typed_array_search.rs
  line: 64
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'ten mutants (lastIndexOf undefined as absent, at clamped or without the negative check, length-0 answer after the conversion in three methods, includes and indexOf starting at 0, lastIndexOf without min, join(undefined) separator) pass both unit tests and only the part run or adversary_tasearch_clauses_against_reference_answers kills them'
- file: .engineering/planning/story/typed-array-search-and-join.md
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'the story says the length is read again after the fromIndex conversion; the pinned draft reads it once before it, as the unit implemented'
```

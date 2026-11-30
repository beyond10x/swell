---
format: aep.planning-md/3
id: review-result:adversary-tamap-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tamap: no wrong answer; thisArg, the index and the kept-room charge of filter were held by no test of the unit, three lines no cheap test can hold; corrected'
relations:
- reviews: story:typed-array-map-and-filter
revision: 1
---
Adversary pass 1 on the unit tamap of wave big-4, on impl/tamap at 6dd2e104 (before the correction f1b24450), 2026-11-30.
The adversary's own report follows as it was given.

unit: tamap
verdict: green
cases: executed 5→19, red 0
origin: introduced 5, pre-existing 0, undecided 0
wrote-outside-worktree: the work directory `adversary-1` beside the unit's brief (logs, probes, the saved case file `adversary_tamap.rs`, mutant scripts)
needs-coordinator: no

No blocker. The head is `6dd2e104`. `map_filter.rs` was restored after every mutant. `git status --short` at the end is empty, and `cargo fmt --all -- --check` exits 0.

**What I did with my cases.** Your instruction was a clean tree, so I did not leave them in it. The 14 cases are saved as `adversary_tamap.rs` in `adversary-1`. To run them, copy that file to `crates/swell/tests/` and run `sh taskfiles/test-main.sh write`. All 14 pass on the head in both modes, so no case is red.

**Findings** (all introduced by the unit's commit)

1. `thisArg` of `filter` (`map_filter.rs:88`) and of `map` (`:167`) is pinned by none of the five tests.
   - Planting `Value::Undefined` in place of `this_arg`, in each method, left all five tests green.
   - My `adversary_arguments_of_the_callback` and `adversary_callbacks_of_every_kind_under_collection` go red on it.
   - Of the gate's tests, only the part run's cases `callbackfn-arguments-with-thisarg.js` and `callbackfn-this.js` should catch it. I did not run the part on the mutant.
2. The per-element kept-room charge (`:82`, `agent.reserve_kept(room, 1)?`) has no test.
   - With the line removed, the kept stack grows uncharged and all five tests stay green. The rules ask for one test per promised charge.
   - My `adversary_the_kept_room_is_charged` goes red on it. It takes 8,192 elements in a Uint8Array under a memory budget of 30,000 bytes above the array. The run ends in `Terminated(MemoryBudget)`, the agent stays `Alive`, and the heap returns to its prior reading.
3. The reservation for the result slot (`:105`, `reserve_kept(room, 1)` before `keep(result)`) survives everything, my cases included.
   - It only matters when `captured` equals the kept capacity. Showing that needs a memory-budget search over about 30 fresh agents, which is far over the 1.5 CPU-second limit. No cheap case exists.
4. Two kept handles are held with no safe point to guard them. They survive both modes, the collect mode included.
   - The result of `filter` across the copy (`:106`, `keep(result)` replaced by `keep(undefined)`) changes nothing.
   - The answer of `map` across its conversion (`:172`, `keep(mapped)` replaced by `kept.len()`) changes nothing. The `valueOf` or getter that runs holds the object as its `this`.
   - I took both as equivalent mutants. They are harmless, but the file comment claims they guard something.
5. The unit measured wall seconds only, as its report says. CPU seconds (user plus system of the child) are in the runs below. This is a note: no test is over budget.

**Mutants** (one planted at a time; the unit's five tests and my cases ran on each)

| Mutant | Killed by |
|---|---|
| `filter` takes the rejected values | `a_collection_in_a_callback_keeps_the_values_map_and_filter_hold` (the unit's) |
| release of a rejected value dropped | the same test |
| `filter` result made with the first length | the same test |
| copy reads `base + n + 1` | `a_callback_that_shrinks_or_detaches_the_buffer_is_read_again`, the same test |
| `map` writes the element instead of the answer | the same two tests |
| `thisArg` not passed, `filter` or `map` | none of the unit's tests (finding 1) |
| index off by one, `filter` or `map` | only `a_callback_that_shrinks_or_detaches_the_buffer_is_read_again`, by chance |
| species call of `map` after the walk | `a_callback_that_shrinks_or_detaches_the_buffer_is_read_again`, `a_collection_in_a_callback_keeps_the_values_map_and_filter_hold` |
| result of `map` unkept (collect mode) | four of the unit's tests |
| per-element kept-room charge removed | only my `adversary_the_kept_room_is_charged` |
| result-slot reservation removed | nothing (finding 3) |
| result of `filter` unkept, mapped value unkept (collect mode) | nothing (finding 4) |

- The species-late mutant is not a pure move. I added a pass of callbacks before the species call, so the real thing may differ.
- The unit's three charge mutants (the visit step of each method and the copy step of `filter`) I did not repeat. Its tests pin those at 2 steps per element for `map` and 3 for `filter`.

**Items attacked**
- **Item 1, kept stack:** nested `filter`, `map`, `Array.prototype.sort` with a comparator and `JSON.stringify` to depth 50, on the same and on another array, a host function that allocates, and a throw at each of the 6 elements. A second `filter` always matched the model. The results are in the "Runs" section below.
- **Item 1, leak fuzz:** I ran 141 builtins that throw or catch inside the callback, on BigInt and Float64 arrays, to see if one leaves a slot behind. None did. The 142nd snippet is an infinite iterator I wrote by mistake, so it ran out of steps.
- **Item 1, fault path:** I found no script path to `Err(agent.fault())` for a missing slot.
- **Items 2 and 3, clause order and species:**
  - `this` is validated before the callback, `map` calls the species constructor before the first callback, and `filter` calls it after the last.
  - A shorter result gives `TypeError` and a longer one keeps its extra values.
  - Another element type converts each value, and the other content type gives `TypeError`.
  - The source itself, a view of the source's buffer, and a species that shrinks or detaches the result all behave as the draft orders.
  - A callback that shrinks the source gives `undefined` past the buffer. `filter` copies it as NaN in Float, 0 in an integer array and `TypeError` in BigInt. This is what the draft orders, and the engine agrees.
  - A callback that shrinks or detaches the result of `map` skips the write without a throw.
  - A `valueOf` that throws, detaches or shrinks the result, and a BigInt into a Number array or the reverse, all behave as the draft orders. The `TypeError` leaves the earlier elements written.
- **Item 4, handles:** a bound function, a Proxy with an `apply` trap, a host function, and `Reflect.apply` with `this`, all in the collect mode.
- **Item 5, budgets:** step budget on a long array for each method, interrupt, and the memory budget on a Uint8 and on a BigInt array. After 125 rounds of four calls, the readings after two collections are identical across two passes (396,576 live and 853,385 heap bytes). The first, unwarmed comparison differed in heap bytes, which was a one-time arena growth; live bytes were equal.
- **Item 7, shape:** `length` 1 and `name`, no `prototype`, not constructors, attributes `{writable: true, enumerable: false, configurable: true}`, and the key order `…values, filter, map`, which agrees with `realm_places.txt`.

**Runs**
- `cargo nextest run … -E 'test(/^adversary_tamap::/) | test(/^typed_array_map_filter::/)'`, default mode: 19 passed.
- The same, before my last scaling edits: `18 tests run: 18 passed`. The final 14 cases were then re-run in the timing job, all `exit=0`.
- CPU seconds (user plus system) of each test alone, from a pool job on the build node.

| Test | Default | Collect |
|---|---|---|
| `map_over_a_long_typed_array_ends_in_the_step_budget` | 0.03 | 0.45 |
| `each_element_of_map_costs_the_same_steps` | 0.03 | 0.27 |
| `each_element_of_filter_costs_the_same_steps` | 0.01 | 0.31 |
| `a_collection_in_a_callback_keeps_the_values_map_and_filter_hold` | 0.01 | 0.27 |
| `a_callback_that_shrinks_or_detaches_the_buffer_is_read_again` | 0.01 | 0.02 |

  - At `SWELL_FULL_COUNTS=1` the figures are the same within 0.05 s (collect: 0.32, 0.20, 0.34, 0.18, 0.00).
  - My heaviest cases: `adversary_nothing_stays_after_500_calls` 0.77 CPU seconds in default mode and 1.19 in collect mode; `adversary_a_long_bigint_array_ends_in_the_memory_budget` 0.94 in collect mode; the two kept-stack cases 1.09 and 1.17 in collect mode. Nothing is over 5 s.
  - 76 of 76 runs ended `exit=0`.
- Part run, one pool job (31 s run): `sh docs/plan/slice-13/check.sh … .out/test262-part/runs.tsv` printed `passed 3186 bound 3186 B 3012 F 174 R 0`, exit 0, with no `failing`, `regressed` or `missing` line. The fresh `runs.tsv` is byte-identical to the unit's.
- `cargo fmt --all -- --check`: exit 0.

**Not attacked**
- `SharedArrayBuffer`-backed arrays (slice 14).
- Species constructors from another realm.
- The whole gate, `test-realm-sizes` and `slow-tests`.
- A forge run.
- The `a_collection_in_a_callback…` test's behaviour under the `collect` profile on CI.
- The `test262` cases outside the part.
- Clause order for async or generator callbacks, beyond their plain return values.

```findings
- file: crates/swell/src/builtins/typed_array/map_filter.rs
  line: 88
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'thisArg of filter (line 88) and of map (line 167) is pinned by none of the five tests; replacing it with undefined leaves them green, and only test262 cases callbackfn-arguments-with-thisarg and callbackfn-this (not run on the mutant) are expected to catch it.'
- file: crates/swell/src/builtins/typed_array/map_filter.rs
  line: 82
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The per-element kept-room charge (reserve_kept) is pinned by none of the five tests (removing it leaves them green); a 8192-element Uint8Array filter under a memory budget of the array plus 30000 bytes ends in Terminated(MemoryBudget) with it and Normal without it.'
- file: crates/swell/src/builtins/typed_array/map_filter.rs
  line: 105
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The reserve_kept call for the result slot of filter survives every test including mine, since only a memory-budget search at the kept capacity boundary can show it, and that exceeds the CPU limit of a test.'
- file: crates/swell/src/builtins/typed_array/map_filter.rs
  line: 106
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: 'Unkeeping the result of filter across the copy (line 106) or the mapped value of map across its conversion (line 172) survives all runs with a collection at every safe point; no safe point separates the holders, so the mutants look equivalent.'
- file: crates/swell/tests/typed_array_map_filter.rs
  line: 1
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'CPU seconds of the five tests alone are 0.01-0.03 in the default mode and 0.02-0.45 in the collect mode (same at SWELL_FULL_COUNTS=1), all under the 1.5 and 2 second limits; the unit reported wall seconds only.'
```

---
format: aep.planning-md/3
id: review-result:adversary-dataview-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit dataview: no wrong answer; the unit had no test of its own, 19 mutants passed every test of the gate, the collector''s layout test listed no site for the new kind; corrected'
relations:
- reviews: story:data-view-ground
revision: 1
---
Adversary pass 1 on the unit dataview of wave big-4, on impl/dataview at ec267f42 (before the correction 182f0e93), 2026-11-30.
The adversary's own report follows as it was given.

**Report: adversary pass 1 on the unit `dataview` (story data-view-ground), commit `ec267f42`, change `74d2511e..ec267f42`**

```
unit: dataview (story data-view-ground), tree at ec267f42 plus my uncommitted adversary cases
verdict: nothing found
cases: executed 33→33 default / 32→32 collect (the brief's main filter), red 0 on the unit; see note
origin: introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory (scratch, listed in part 6)
needs-coordinator: none
```

**On the cases line.** The 33 and 32 are my filter before and after. I wrote the cases before running anything, and the unit has no test of its own, so there was no earlier suite run to quote. No case of mine went red on the unit. The only red results were two bad assertions of mine, fixed before the final runs (see part 2). A "cases red" count of 0 is the real result. The one `introduced` row below is a note about a missing test, not a code defect.

**1. `git --no-pager diff --stat`**
```
 crates/swell/src/object/data_view.rs | 204 ++++++++++++++++++++
 crates/swell/tests/main.rs           |   2 +
 (new, untracked) crates/swell/tests/adversary_data_view.rs
```
Charter note: `object/data_view.rs` is an implementation file. All 204 lines are one appended `#[cfg(test)] mod adversary_tests`, which the brief (item 4) asked for there. No line of the unit's code was changed in the tree. Every mutant was planted by `run-mutants.sh` and put back, and the diff above was taken after the last one.

**2. Cases added, with the red output captured when each was written**
- `crates/swell/tests/adversary_data_view.rs` has 15 cases. All 15 passed on the unit's code on the first run, except two assertions of mine that were wrong:
  - `box_is_charged` expected at least 200 bytes per plain `{}`. Plain objects carry no owned bytes, so that bound was mine and wrong. First run: `1000 plain objects: 1214439 then 1231047`. I changed it to `with_plain > base`.
  - `memory_budget_sweep` expected a completing budget inside its window. First run: `no budget of the sweep let the script run`. I changed it to bisect for the edge first, then sweep the 1,024 bytes below it and 64 above in steps of 16.
- Both fixes are in my files only, and neither is a finding.
- What each case asserts:
  - `order_of_effects`: offset, detach, byteLength and prototype-read order, shown by a log.
  - `second_round_after_the_prototype_read`: steps 11 to 14, with Proxy, bound and non-object-prototype NewTargets.
  - `byte_length_values`: undefined, null, NaN, -0, "3", 1.9, 2^53, Symbol, BigInt, -1, true and an object.
  - `edges_of_the_buffer`: offsets at and past the end, 2^53 - 1, Infinity, -0.5.
  - `resizable_views_follow_the_buffer`: auto views, fixed views, a 0-length view at the end, and a detached buffer.
  - `constructor_arguments_and_subclass`: calling without `new`, bad buffers, subclassing.
  - `accessors_reject_other_this`: 11 kinds of `this` times 3 accessors, plus names, length, `set`, enumerable, configurable, and `new` on the getter.
  - `shape_and_keys`: own-key order, attributes, `toStringTag`, `isView`.
  - `cross_realm`: two realms in one agent.
  - `keeps_its_buffer_alive`: collections, plus the bytes of a 2^20 buffer held and given back.
  - `collect_during_the_prototype_read`
  - `dropped_views_return_their_bytes`
  - `box_is_charged`
  - `memory_budget_sweep`
  - `step_budget_sweep`
- `crates/swell/src/object/data_view.rs`, module `adversary_tests`, has 5 cases, all green:
  - `adversary_a_sum_past_usize_max_is_out_of_bounds`
  - `adversary_views_at_the_edges_of_the_buffer`
  - `adversary_a_shrunk_or_detached_buffer_puts_views_out`
  - `adversary_a_handle_that_is_no_view_or_no_buffer`
  - `adversary_the_kind_keeps_the_record_at_its_size`
- `tests/main.rs` has one `mod adversary_data_view;` line, uncommitted.
- The two view functions answer as follows:
  - A sum or offset past `usize::MAX` is out of bounds, with no panic and no wrap.
  - A handle that is no DataView is out of bounds with no length.
  - A view whose buffer handle is no ArrayBuffer reads as a detached buffer, so out of bounds with no length.
  - An `auto` view at its offset gives `Some(0)`, and one byte short gives `None`.
- Sizes at the head: `ObjectKind` 96, `ObjectRecord` 208, `DataView` 40. The `ObjectRecord` pin of 208 is in `object/generator.rs` and `object/async_generator.rs` and holds. I could not read `ObjectKind` on the base without moving the tree, so the 96 is the head's reading only.

**3. Runs** (all in the `slot --here --timeout 30m sh -c 'cargo …'` form, one job at a time)
- First run of my main cases: `15 tests run: 13 passed, 2 failed` (the two assertions of mine above).
- `cargo nextest run -p swell --lib --test main -E 'test(/adversary_/)'`: `20 tests run: 19 passed, 1 failed`. The red one was my size case, which I wrote with a deliberately wrong value to read the sizes (no `println!` in the no_std lib). I then set it to `(96, 208, 40)`.
- Default mode, `filters.sh ""`:
  - main (`adversary_data_view::` | `builtins_symbol_values::` | `array_buffer`): `33 tests run: 33 passed`, exit 0.
  - lib (`data_view` | `array_buffer` | `keeps_the_object_record`): `7 passed`, exit 0.
  - `-p swell-test262`: `101 tests run: 101 passed`, exit 0.
- Collect mode, `--features collect-every-safe-point`:
  - main: `32 tests run: 32 passed`, exit 0.
  - lib: `7 passed`, exit 0.
  - I did not repeat `-p swell-test262` in this mode; the feature belongs to `swell` only, and the 101 passed again in the same job.
- Times:
  - My cases in the collect mode, run alone, 2 at a time: 15 passed in 9.8 s.
  - Over 1 s each: `accessors_reject_other_this` 3.1 s, `memory_budget_sweep` 2.5 s, `box_is_charged` 1.6 s, `edges_of_the_buffer` 1.6 s, `collect_during_the_prototype_read` 1.6 s, `dropped_views_return_their_bytes` 1.5 s.
  - The two over 2 s are over the 2 s collect-mode target of the brief but under the 5 s rule. The first collect run, before I cut the loop counts, had one case at 17 s; I reduced the counts.
  - Default mode: slowest `memory_budget_sweep` 1.3 s.
- The test262 link was void from 04:03 to 04:24. My `-p swell-test262` runs came after it was restored, so no repeat was needed.
- Mutants (20 planted by `run-mutants.sh`, each followed by `cargo nextest run -p swell --test main -E 'test(/^adversary_data_view::/)'`, and with `--lib` for `object/data_view.rs`). 19 killed. Survivor: `mfixed-fixed-auto`, 15 of 15 passed, exit 0. Per mutant:

| mutant | killed by |
|---|---|
| step 4 removed | `order_of_effects` |
| step 11 removed | `second_round_after_the_prototype_read` |
| step 12 read stale | `second_round_after_the_prototype_read` |
| step 6 removed | `order_of_effects` |
| step 6 `>=` | `edges_of_the_buffer`, `resizable_views_follow_the_buffer` |
| step 9b removed | `order_of_effects` |
| step 13 removed | `second_round_after_the_prototype_read` |
| step 13 `>=` | 3 cases |
| step 14 removed | `second_round_after_the_prototype_read` |
| resizable buffer given a fixed length | 3 cases |
| `byteLength` answers the stored value out of bounds | `resizable_views_follow_the_buffer` |
| `byteOffset` answers the stored value out of bounds | `resizable_views_follow_the_buffer` |
| `data_view_of` accepts an ArrayBuffer | `accessors_reject_other_this` |
| box charge multiplied by 0 | `box_is_charged` |
| `is_view` false | `cross_realm`, `shape_and_keys` |
| auto length without the offset subtracted | 6 cases |
| `DataView::trace` empty | `keeps_its_buffer_alive`, `collect_during_the_prototype_read` |
| `IsViewOutOfBounds`, `start >=` | 5 cases |
| `IsViewOutOfBounds`, `end >=` | 10 cases |

**4. Findings as text**
- `crates/swell/src/heap/collect.rs:514`, introduced, CONFIRMED, warning, category judgement.
  - What was measured: `mark_phase_calls_every_site_of_the_layout` lists a trace site for every `ObjectKind` in `KIND_SITES`. It names neither `ArrayBuffer::trace` nor `DataView::trace`, and `grep` finds neither word in that file.
  - What reaches it: the unit added a kind with its own `trace` and no test that proves the collector calls it. With `DataView::trace` emptied, only my uncommitted cases go red. No test in the gate does, and the unit's diff has no test.
  - Fix: add the DataView kind, and the ArrayBuffer kind already missing, to that layout test and to `KIND_SITES`.
- The same fact holds for every behaviour mutant above:
  - Nothing in the unit's diff names DataView behaviour.
  - Other than the fixtures, the only DataView mentions in older tests are the realm-places fixture and the `1 + 3` realm-size pins.
  - The 19 killed mutants would therefore pass the gate's test steps and be caught only by test262.
  - The unit's own report says "the story adds no test", so this is the stated state, not a hidden gap.
  - I did not run the older suite against each mutant (not allowed on this host), so this rests on the `grep` and the unit's diff.
  - Fix: take my 15 integration cases and 5 lib cases, or the part of them you want, into the unit.

**5. Attacked and could not break**
- Constructor:
  - Order of effects (offset, detach check, length, prototype read) matches the pinned clause 25.3.2.1.
  - Steps 11 to 14 hold with detach, shrink to below the offset, shrink to the offset (an `auto` view of length 0), shrink to the end, and grow.
  - `byteLength` conversions and the 2^53 edge, the call without `new`, and subclassing hold.
  - Bad arguments (null, plain object, DataView, Proxy of an ArrayBuffer) are refused.
  - Cross-realm buffer and NewTarget behave as specified.
- Accessors:
  - All three throw on each of the 11 other kinds of `this`.
  - Names, lengths, attributes and own-key order match.
  - `+0` is answered for a view out of bounds (pinned draft 25.3.4.2 and 25.3.4.3, read in `.cache/ecma262`).
  - Detached, shrunk and regrown buffers are handled correctly.
- Collector and bytes:
  - The buffer survives collections, and 2^20 bytes are held then given back.
  - 1,000 views dropped return the heap to its reading.
  - The box is charged: removing the charge turns `box_is_charged` red.
- Budgets: the memory and step sweeps show no fault (outcomes are only `ok`, `Terminated(limit)` or the buffer's `RangeError`), and the agent stays `Alive`.
- Equivalent mutant: `mfixed-fixed-auto` survives because a fixed buffer given `auto` cannot be told apart through a script. Its length cannot change, and detaching puts both forms out of bounds. Verdict INFEASIBLE, not a gap.
- Not attacked:
  - `ObjectKind` size on the base (not measurable without moving the tree).
  - The get and set methods (a stub).
  - `task test-realm-sizes`, `task test262` and a part run (forbidden by the brief).
  - A host that detaches inside `valueOf` through a host function other than `transfer`.

**6. Paths written outside the worktree** (all under `<scratch>/wave4/dataview/adversary-1/`)
- Scripts: `run-mutants.sh`, `filters.sh`.
- Logs: `run1.log`, `run2.log`, `filters-default.log`, `filters-collect.log`, `collect-mine.log`, `mutant-*.log`, `driver.out`, `mutants-summary.txt`.
- Leftover backups `orig.m*` (20 files): the mutated files were restored from them, and the coordinator may delete them.

```findings
- file: crates/swell/src/heap/collect.rs
  line: 514
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the layout test mark_phase_calls_every_site_of_the_layout lists no trace site for the DataView kind (nor the ArrayBuffer kind), so emptying DataView::trace is caught by no gate test; the unit added no test for DataView and only my uncommitted adversary_data_view cases fail on that mutant and 18 others
```

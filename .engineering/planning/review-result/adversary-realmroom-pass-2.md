---
format: aep.planning-md/3
id: review-result:adversary-realmroom-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit realmroom, round 2: all 21 tests green at every size run, four tests weaker than before the round; corrected'
relations:
- reviews: story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm
revision: 1
---
Adversary pass 2 on the unit realmroom of wave big-4, on impl/realmroom at 72dc23c0 (round 2, before the correction 6640cbbb and the head 5f115b5d), 2026-11-30.
The adversary's own report follows as it was given.

unit: realmroom (round 2, pass 2), head `72dc23c0`
verdict: red
cases: executed 3021→3023, red 0
origin: introduced 4, pre-existing 3, undecided 0
wrote-outside-worktree: `<scratch>/wave4/realmroom/adversary-2` (my work directory, as the brief says)
needs-coordinator: yes (items 1 and 2 below decide whether the unit's rule, "live bytes and also the reuse check", applies to the two tests it skipped)

Short answer: no test got weaker in a way that makes it fail to catch a leak of charged bytes, except where the warm-up hides a leak that happens only on the first call. Two tests (`await_using`, `typed_array_map_filter`) lost their catch of "a heap that reuses no freed slot". All 21 tests (24 test functions, with the four `from`/`of` sweeps) are green at every size I ran, in both modes.

The tree is clean: `git status --short` prints nothing. My cases are kept as a patch in `adversary-2/adversary-cases.patch` (not in the tree) and the mutant switches are gone.

### Cases added (uncommitted, reverted, in the patch)
- `crates/swell/tests/await_using_declarations.rs`, `adversary_the_runs_of_await_using_scopes_reuse_their_slots`: runs `viaForHead` and `viaBreak` six times inside `assert_the_runs_reuse_their_slots`.
- `crates/swell/tests/typed_array_map_filter.rs`, `adversary_the_rounds_of_filter_and_map_reuse_their_slots`: six rounds of `filter` and `map` inside the same helper (the loop is 1 call in collect mode).
- Both green on the head at k = 0, 17 and 512 in both modes. Both red in the default mode under "no freed slot is reused": `support/host.rs:600`, `the runs grew the heap: [648963, 652547, 881923, ...]`. In the collect mode only the `filter` case is red (the `await_using` one has too few passes there).

### Findings

**F1. `await_using_declarations.rs:656`, `the_heap_returns_after_every_way_out_of_an_await_using_scope`, introduced.**
- Under a heap that reuses no freed slot (planted at `heap/arena.rs` `free_index`: the push onto the free list is skipped), the text before round 2 was red at `:698`: `["normalEnd: 927382 -> 1500822", "viaBreak: 2418322 -> 2647698", ...]`, in both modes.
- The head is green in both modes.
- The test's claim is "the box, the progress and the list are credited". The reuse of slots was only a side effect of its `heap_bytes()` reading. The leak mutants stay red (the unit's own). The test now breaks the rule in `AGENTS.md` ("`live_bytes()` and then also checks that the runs reuse their slots").
- My case above catches it.

**F2. `typed_array_map_filter.rs:541`, `the_heap_after_many_calls_is_where_it_was`, introduced.**
- Same mutant: the old text was red at `:611`, `left: (434303, 2419571) right: (434303, 1429363)`, in both modes. The head is green.
- The test used to compare `(live, heap)`. It now compares only the live half, and prints the heap.
- Same remedy as F1 (my case).

**F3. The warm-up hides a leak on the first call, introduced.** Two shapes:
- `uint8_array_base64.rs:1110`, `with_room`: the warm-up runs `call` itself, the work whose leak the band test catches. With 20,000 B charged and never credited at the first `fromBase64` list of each agent (`builtins/typed_array/base64.rs`, `run_from_base64`), the old text was red in both modes (`the_memory_budget_refuses_the_list_of_a_decoder_and_the_buffer_each_in_its_band`). The head is green in both modes. At 4,096 B both texts are green, because the bands are wide.
- `typed_array_map_filter.rs:634` and `:680` (the two `filter` tests): the warm-up runs a small `filter`. With 4,096 B charged at the first `reserve_kept` of each agent, the old text was red (`filter_charges_...` in both modes at `:665`, `a_long_bigint_array_filtered_...` in the collect mode). The head is green for both.
- What reaches it: a charge made once per agent at the first call of a decoder or of `filter`/`map`. A leak on every call is still caught (the unit's own mutants).

**F4. `bigint_arithmetic.rs:1235`, `a_long_result_over_the_limit_is_refused_before_any_charge`, pre-existing.**
- "Charged before the check and credited after" (in `bigint_check_bits`: `charge(lower/8)` then `credit` of the same, before the RangeError): the head is green in both modes.
- The text before round 2 was red only by accident, at `:1298` `a | 1n: ... 19 steps, 636576 -> 696074`. That is the 59,498 B arena doubling the unit names, not a detection. So the collection before each entry does not weaken the test, and the test never could see this defect.
- A leak of 20,000 B (`:1298` on the head, "2019 steps" style output) and 150 steps before the refusal are both red, in both texts.
- Nothing before or after the entry can read a charge that is credited inside it. Only a memory budget just above the base, where the refusal must still be a RangeError, would see it.

**F5. `typed_array_from_of.rs:499`, the `array` sweep, pre-existing.**
- Confirmed: the sweep prints `MMMMM` in the default mode at no padding, k = 17 and k = 512, so no budget point reaches a completion. The points are unchanged by round 2.
- In the collect mode it prints `MN`.
- The other three sweeps reach both sides: `array-like` `MRRNNN` (default) and `RN` (collect); `reused` `MMMNNN` and `MN`; `of` `MMMNNN` and `MN`.

**F6. `tagged_templates.rs:460`, `many_sites_end_at_the_memory_budget`, note (pre-existing).**
- The budget line (`:489`) alone does catch a defect: a site's charge credited back only under a small budget (limit below 64 MiB) is red there, `left: Normal("1000") right: Terminated(MemoryBudget)`, in both modes.
- A site charged twice (a leaked 4,096 B per site) is green. The room is half of what the sites add to the live reading, so any uniform change of the charge moves the probe and the budget together. I did not run this mutant on the text before round 2. By reading, the calibration is unchanged, so I record it as pre-existing.

### Items 1, 2, 3, 4, 5, 6, 7, 8: results
1. No freed slot reused (default / collect, text before → head):
   - Red before and green now: `await_using` (both modes), `map_filter::the_heap_after_many_calls` (both modes), `map_filter::a_long_bigint_array_filtered` (default only; its old red was the control after the termination needing an arena growth, not the claim).
   - Green before and now (claim is "nothing stays charged", not "the room is reused"): `weak_ref::a_request_is_served_once_and_not_lost`, `using_scope_exits::a_termination_inside_scopes_credits_their_lists`, `map_and_set::a_set_of_10000_keys_...`, `builtins_function::functions_in_a_loop_...`. They lack the helper, so they do not follow the AGENTS.md rule to the letter (note only).
   - Red under the mutant on the head: `array_buffer` x2, `disposable_stack`, `sort_copies`, `uint8` band and encoder (both modes), plus `map_filter` `filter_charges` and the bigint one (collect only). Some of these (`uint8`) break because the room is not there, not because a reuse was checked.
2. See F3.
3. See F4.
4. See F6.
5. No mutant had been planted for these three. Mine:
   - `budgets::a_resized_charge_fits_where_a_replacement_does_not`: resize charged as a replacement (charge the new size, credit the old) is red (`budgets.rs`, both modes). A 4,096 B overshoot of the budget in `charge_held` is red too.
   - `list_steps::a_refused_compile_leaves_the_agent_at_its_base`: 64 B charged on a refused compile is red in both modes.
   - `builtins_iterator_ground::iterator_from_memory_budget_sweep`: red only for a 65,536 B overshoot of the budget; green for 4,096 B and green when the refused wrapper is turned into a RangeError (that path was not reached by the sweep's points). Weak for small overshoots; not found weaker by round 2.
6. See F5.
7. Sizes (the task `test-realm-sizes` is by `SWELL_TEST_REALM_FUNCTIONS=<k>`, the unit's list is "4 11 17 38 64 128 200"; I ran the 24 plus the encoder band test, a test that `with_room` now also feeds, 25 tests):
   - Default mode: k = 11 to 40 every size, 100, 200, 300, 512, 1,024: every run `25 tests run: 25 passed` (24 for k = 11 to 18, before I added the encoder test). Red: none.
   - Collect mode at k = 17, 100, 512 (test profile, not opt-level 1): `Summary [16.812s] 25 tests run: 25 passed`, `[18.842s]`, `[28.795s]`. Red: none.
   - The test `a_stack_disposes_...` and the others at k = 4: not rerun (the unit ran k = 1 to 10 and 400).
8. CPU alone, user + sys: the collect profile (opt-level 1) with the collect feature: `from_of::...reuses_its_result...` 1.02 s, `map_filter::the_heap_after_many_calls...` 0.89 s, `map_filter::a_long_bigint_array_filtered...` 0.68 s; sum of 25 tests 4.11 s. Default mode at opt-level 0: 0.65, 0.54 (`await_using`), 0.48 (`list_steps`); sum 4.51 s. None over 1.5 s default or 2 s collect. No test over 5 s.

### Commands run (all through the pool, one job at a time)
- Head, no padding: `cargo nextest run --locked -p swell --profile default --test main -E <25 names>`: `Summary [1.402s] 24 tests run: 24 passed, 2997 skipped`.
- Mutant "no freed slot reused", head: `25 tests run: 19 passed, 6 failed` (default), `18 passed, 7 failed` (collect). Same mutant on the text before round 2 (the 17 files from `54b67612`): `20 passed, 5 failed` in both modes.
- Mutants 2 to 13 (switch `SWELL_ADV`, one build): all lines in `adversary-2/adv-summary.txt`.
- Not attacked: encoder-band test beyond the sizes above, the test `a_refused_second_list_gives_the_first_back` and `every_way_out_of_a_sort_credits_its_lists` for first-call-only leaks, k = 1 to 10 and 400 (the unit ran them), the collect mode at opt-level 1 for k = 100 and 512, the whole lane.
- Not done: no push, no edit under `.engineering/`; the unit's `report-r2.md` line "the `array` sweep ends `MMMMM`" is correct for the default mode only.

```findings
- file: crates/swell/tests/await_using_declarations.rs
  line: 656
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the_heap_returns_after_every_way_out_of_an_await_using_scope no longer fails when the heap reuses no freed slot (old text red at :698 in both modes, now green), and it does not use assert_the_runs_reuse_their_slots as the AGENTS.md rule says'
- file: crates/swell/tests/typed_array_map_filter.rs
  line: 541
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the_heap_after_many_calls_is_where_it_was compares only live bytes now, so a heap that reuses no freed slot (old text red at :611 in both modes) passes; the reuse check of the helper is not run'
- file: crates/swell/tests/uint8_array_base64.rs
  line: 1110
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the warm-up of with_room runs the call itself, so 20,000 B charged and never credited at the first decoder list of each agent turns the band test from red (old text, both modes) to green'
- file: crates/swell/tests/typed_array_map_filter.rs
  line: 634
  category: mutant
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'the warm-up filter in filter_charges_the_room_of_the_values_it_takes_to_the_memory_budget (and the bigint test at :680) hides 4,096 B charged and never credited at the first reserve_kept of each agent; the old text was red in the default and collect modes'
- file: crates/swell/tests/bigint_arithmetic.rs
  line: 1235
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'a refused result charged before the check and credited after is green in both texts (the old text was red only at the 59,498 B arena doubling); only a memory budget just above the base can see it'
- file: crates/swell/tests/typed_array_from_of.rs
  line: 499
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'the array sweep prints MMMMM in the default mode at no padding, k = 17 and k = 512, so no budget point reaches a completion; it prints MN in the collect mode, and the other three sweeps reach both a refusal and a completion'
- file: crates/swell/tests/tagged_templates.rs
  line: 460
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'the budget line at :489 catches a site that is not charged under a small budget (red in both modes), but a site charged twice is green because the room is half of what the sites add to the live reading; this second part was not run on the old text'
```

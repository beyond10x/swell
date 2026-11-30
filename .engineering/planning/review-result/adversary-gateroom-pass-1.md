---
format: aep.planning-md/3
id: review-result:adversary-gateroom-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit gateroom: no test failed for an arm of the pass after marking that the flag does not cover; one false sentence in a gate script; the acceptance bar of 96 s not met at CPU ratio 0.90; corrected in two extensions'
relations:
- reviews: story:the-gate-test-steps-keep-room-under-their-budget-on-the-forge
revision: 1
---
Adversary pass 1 on the unit gateroom of wave big-4, on impl/gateroom at 8b6b4400 (before the two extensions and the head 80e69404), 2026-11-30.
The adversary's own report follows as it was given.

unit: gateroom, head `8b6b4400` on base `ce8b09cb`, tree `swell-adv-gateroom`; findings cover that commit.
verdict: NEEDS-CHANGE (one missing guard test, one false sentence in the gate script's comment; nothing red in the code)
cases: executed 120→137 in the default mode, 113→130 in the collect mode, red 0 at the head (my first reds were my own wrong assumptions, fixed before the suite); 7 mutants red
origin: introduced 3 / pre-existing 1 / undecided 0
wrote-outside-worktree: yes, 80 files, all in `<scratch>/wave4/gateroom/adversary-1/` (list at part 6)
needs-coordinator: no

**1. `git --no-pager diff --stat`**
```
 crates/swell/tests/builtins_map_and_set.rs      | 129 +++++++++++
 crates/swell/tests/builtins_weak_collections.rs | 290 ++++++++++++++++++++++++
 2 files changed, 419 insertions(+)
```
Every path is a test file, and no existing line was removed. While the mutants and the base run were in the tree, the 11 `src` files and `Taskfile.yml` were swapped, then put back. A byte compare and `git diff` against `8b6b4400` show them clean, and `git status --short` shows only the two files above.

**2. Cases added, 17 tests, all green at the head**

Default mode: 1.6 s at most for any one. Collect mode: under 1.1 s each.

Names carry the `adversary_` prefix.
- `builtins_weak_collections.rs`
  - `adversary_chain_*` (8 tests). A chain of N entries, N = 1,000 in the default mode and 10 in the collect mode, with only the head held.
    - It runs in 8 orders:
      - the table before the key;
      - the key before the table;
      - inserted forward;
      - inserted in reverse;
      - the table held by the head;
      - a closure;
      - a holder declared after;
      - a holder declared before.
    - It asserts the walk answers N after two collections.
    - After the head is dropped it asserts `live_bytes()` falls by at least the keys and equals a control.
    - The control built the same chain with the head never held: 413,795 against 413,869, and 296,747 against 296,821 when the table hangs on the head.
    - A check on `heap_bytes()` read the same before and after the drop, because an arena keeps its capacity. I used `live_bytes()`.
  - `adversary_one_pended_entry_is_released_in_every_order`. There is exactly one `pend` per collection. The key is held by a holder declared before or after the table, an Array element, a Symbol, or a generator register. A microtask closure is run through `perform_microtask_checkpoint`.
  - `adversary_tables_that_hold_each_other_live_and_die_together`. Two tables hold each other's keys. One table's value is the table, and one table is its own key. A WeakSet sits beside them.
  - `adversary_the_flag_covers_every_arm_of_the_pass_after_marking`. It reads `../src/heap/collect.rs` with `include_str!`. It fails when the kinds named under `mark.tables = true` differ from the kinds the pass acts on.
- `builtins_map_and_set.rs`
  - `adversary_cursors_of_*` (5 tests):
    - a Map subclass;
    - a Proxy's target;
    - a property of a holder;
    - a Set;
    - a generator-local Map.
    - Each uses twin agents, N iterators dropped against 1, and one collect. Then it checks that `live_bytes()` differ by less than N/2 cursor places. The answers after delete-during-iteration, `clear` and growth past a rehash must be the same.
  - `adversary_a_live_iterator_keeps_its_cursor_and_its_map`. A Map held only by its live iterator, and a Set iterator suspended in a generator.

Red output: none to quote against the head. My first run of the chain test failed on `heap_bytes()` (`869050 built, 869050 dropped`), and a second failure came from my control. Both were my assumptions, and both were fixed before the suite ran. The probe run showed `live_bytes()` of 411,868 after the drop against 411,657 for a chain whose head was never held, so there is no leak. A base-equivalent mutant (flags always true) gave the same readings, 413,795.

**3. Suite runs**
- `cargo nextest run --locked -p swell --test main -E 'test(/adversary_/)'`: first run 4 passed, 1 failed; the fix run 5 of 5 passed, before the cases were split into 17.
- Filter `binary_id(swell) & test(/collect|weak|ephemeron/) | binary_id(swell::main) & (test(/^builtins_weak_collections::/) | test(/^builtins_map/) | test(/^builtins_set/))`:
  - default mode: `137 tests run: 137 passed`.
  - collect mode: `130 tests run: 130 passed, 115.4 s`.
- Mutants against that filter, each in both modes. Every mutant is killed in both modes and was restored by byte compare.

| mutant | default | collect | killed by |
|---|---|---|---|
| 1. `pended` never set | 16 red | 17 red | the unit's lib tests (`a_chain_of_ephemerons_is_kept_exactly_as_far_as_its_first_key_is_reachable`, `one_table_chain_of_1000_entries`) and my cases |
| 2. `pended` set only by the second `pend` | 2 red | 4 red | the unit's `a_symbol_key_marked_after_its_map_was_traced_keeps_its_value` and my single-pend case |
| 3. `tables` only for `Collection` | 14 red | 15 red | the unit's lib tests |
| 4. `tables` only for `WeakCollection` | 7 red | 7 red | the unit's `abandoned_iterators_release_their_cursors_at_collect` and my cursor cases |
| 5. `tables` never set | red | 21 red | the unit's lib tests |
| 6. `if mark.pended` inverted | 16 red | 17 red | the unit's lib tests and my chain cases |
| 8. an arm added to the pass (a `Proxy` arm), flag unchanged | 1 red | 1 red | only my flag test |

- `cargo nextest run -p swell --lib --features collect-every-safe-point --test-threads 1`: `312 tests run: 312 passed, 81.2 s`.
- `cargo nextest run -p swell --lib -E 'test(/^heap::/)'`: `41 passed`.
- `slot --timeout 30m task test-stack-profiles`, run once, exit 0:
  - `test-stack-profiles release: 1 test binaries: 7 passed, 0 failed, 53 skipped`
  - `test-stack-profiles stack-debug: 1 test binaries: 7 passed, 0 failed, 53 skipped`
- The same 7 stack tests at opt-level 1 (cargo profile `collect`): `7 tests run: 7 passed`.
- Gate script with the plant (the collect run's list handed as `--skip <name>` arguments), run once with `slot sh tests/gate/test-realm-sizes-hands-nextest-a-long-list-of-tests.sh`: it printed `...: ok`, exit 0, so the defect was not refused.
  - The planted collect run's argument line was 148,628 bytes at the head.
  - Base's script with the same plant at 20,000 tests, run once, also printed `ok`; its line was 1,490,630 bytes. That is under the 2,097,152 limit, so it was not refused at the base either.
  - The Taskfile was put back by byte compare.

**4. Judgement findings**

1. **No test of the tree fails when the pass gets an arm the flag does not cover.**
   - **Measured:** mutant 8 — an extra `ObjectKind::Proxy(_) => 0` arm in the `visit_marked_mut` closure, flag unchanged — left all 136 other tests green; only my source-reading `adversary_the_flag_covers_every_arm_of_the_pass_after_marking` failed. `crates/swell/src/heap/collect.rs:381`.
   - **What reaches it:** the WeakRef and finalization-registry units add arms to that pass.
   - **Why it matters:** the kind list is written twice, in the `matches!` at line 377 and in the closure of `collect`. An arm added to one and not the other leaves a marked WeakMap or Map skipped while it has work (stale entries, leaked cursors).
   - **What the flag must cover:** every `ObjectKind` the pass acts on, and nothing else is needed for correctness.
   - **Fix named:** one predicate (an `ObjectKind` method) used by both the flag and the closure, or keep my test.
   - **Origin:** introduced.
2. **The gate script's comment is false.** `tests/gate/test-realm-sizes-hands-nextest-a-long-list-of-tests.sh:27` says a form that splits the list over several arguments "is refused there at any N". The planted many-argument form printed `ok` at the head with 2,000 names, and at the base with 20,000 names (1.49 MB). The environment form is refused by the equal-`envbytes` check, and the single-argument form by the 4,096-byte limit. Nothing refuses a list split over many short arguments until the total passes the exec limit, which the base's 20,000-name run did not reach either. What reaches it: a task that hands the list as many `--skip` or `-E` arguments. Origin: the sentence is introduced; the missing refusal is pre-existing. The removal of the 20,000 run loses no refusal that the 2,000 run keeps.
3. **Two collect-mode lib tests take 20 to 26 s alone, not 3.2 s and 2.5 s.**
   - **Measured:** `object::builtin_function::tests::holders_give_the_kept_stack_back_its_room_across_a_call` (`builtin_function.rs:1579`) took 26.4 s alone at the head and 34.6 s on base sources; `object::string::tests::the_step_totals_of_the_sites_held_across_a_call_are_unchanged` (`string.rs:895`) took 19.9 s alone at the head and 22.4 s on base sources.
   - **Conditions:** wall seconds on the loaded node, `--test-threads 1`. I took no CPU timing.
   - **Against the report:** the report's two tests over their bound (head 2.12 s and 1.63 s) are not these two. The nearest in my run were 1.60 s and 1.64 s.
   - **Rule:** both are over the rule's 5 s and they are pre-existing, so the unit did not slow them.
4. **The story's acceptance is not met.** `gate-time test-steps` at or under 96 s is the bar; the report itself says CPU ratio 0.90 (target 0.72) and a projected 116 s. Introduced as a shortfall, not a defect. Not a failing case.

**5. Attacked and not broken**
- `pended`: the key marks at push and pops later, so a key unmarked at table trace time is always popped after the flag is set. Chains in 8 orders, one `pend`, a Symbol key, a generator register, a microtask closure, tables holding each other's keys, a table as its own key and a table as its own value all hold.
- `tables`: every marked object is popped through the `Item::Object` arm, so no marked table escapes the flag. This held for a subclass, a Proxy target, a property, a Set, a generator local and a live iterator.
- `CollectReport` and the credited bytes do not move: `released` was 0 when no table was marked, as before.
- `calls = None`: the only readers are the two lib tests that use a `Mark` of their own (`collect.rs:726`, `module/mod.rs:427`), and both still see `Some`. The field exists under `cfg(test)` only, so the non-test build is unchanged.
- `#[inline]`: the collector-only ones (`Mark`, `Workspace`, `trace`, `marked_for`) are off any interpreter recursion. `Arena::get`, `Arena::slot` and `KeyedList::iter` are called from interpreter paths. The stack tests pass at release, stack-debug and opt-level 1 (all 7 each).
- `heap` lib tests pass in both modes (41 in default; the 312 of the collect run include them). The goldens and pins are untouched (the diff touches only `src` and the gate script).

I did not attack the real E2BIG limit (2 MB of arguments with the real environment). Taskfile `ARG_MAX` behaviour on a runner with a smaller stack limit is untested. I also did not run `task check-runner`, `task test262` or the whole workspace.

**6. Paths written outside the worktree**
All 80 files, in `<scratch>/wave4/gateroom/adversary-1/`:
- Scripts: `mutate.sh`, `mutrun.sh`, `mutall.sh`, `srcswap.sh`, `basetwo.sh`, `plant-gate.sh`, `mypid.sh`.
- Originals and base copies: `collect.rs.orig`, `Taskfile.yml.orig`, `base-gate.sh`.
- Parts: `weak.rs.part`, `map.rs.part`, `flag.rs.part`, `wrap-weak.rs.part`, `wrap-map.rs.part`, `probe.rs.part`, `weak-tests.before-probe`.
- Run logs: `run-default-1..5.log`, `run-collect-1..5.log`, `run-m7-eph.log`, `run-probe.log`, `mut-*.log` and `mut-*.summary`, `restore-*.txt`, `lib-*.log`, `lib-done.txt`, `lib-two*.log`, `stack-profiles.log`, `stack-opt1.log`, `gate-head-plant.log`, `gate-base-plant.log`, `base-swap.txt`, `head-swap.txt`, `basetwo.done`, `mutall.progress`.

Inside the tree, build output and `.out/gate-tests/` are git-ignored.

```findings
- file: crates/swell/src/heap/collect.rs
  line: 381
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: no test of the tree fails when the pass after marking gets an arm the Mark::tables flag does not cover (planted Proxy arm left 136 of 137 tests green), so the WeakRef and registry arms can be added without the flag; adversary_the_flag_covers_every_arm_of_the_pass_after_marking is the missing guard, or one shared predicate for both lists.
- file: tests/gate/test-realm-sizes-hands-nextest-a-long-list-of-tests.sh
  line: 27
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the added comment says a form that splits the list over several arguments is refused at any N, but a planted many-argument form (148,628 bytes at the head, 1,490,630 at the base) printed ok in both scripts; only the one-argument and the environment forms are refused.'
- file: crates/swell/src/object/builtin_function.rs
  line: 1579
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: this collect-mode lib test and string.rs:895 took 26.4 s and 19.9 s alone on the head (34.6 s and 22.4 s on base sources, wall seconds on the loaded node), far over the 5 s rule and not the two tests of 3.2 s and 2.5 s that the report names.
- file: .engineering/planning/story/the-gate-test-steps-keep-room-under-their-budget-on-the-forge.md
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the acceptance bar of gate-time test-steps at or under 96 s is not met, since the unit reaches CPU ratio 0.90 against a target of 0.72 and projects about 116 s.
```

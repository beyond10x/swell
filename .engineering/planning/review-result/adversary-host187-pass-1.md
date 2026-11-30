---
format: aep.planning-md/3
id: review-result:adversary-host187-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit host187: no leak; the ceiling''s text claimed every size of the realm and holds in a window of the global''s own properties and for one spread of the definitions; a sentence on sizing a memory budget was false; corrected'
relations:
- reviews: story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm
revision: 1
---
Adversary pass 1 on the unit host187 of wave big-4, on impl/host187 at 0b8588db (before the correction 9a400b80), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: host187, the bindings-realm ceiling (BINDINGS_REALM_LIVE_BYTES), branch impl/host187, head 0b8588db, base 54bb4890; findings cover that head plus my uncommitted test cases
verdict: NEEDS-CHANGE (warnings; the unit's own claims on the sizes it ran hold, but "at every size" does not)
cases: executed 31→34 (filter `host_objects::`, both modes; 8 `#[ignore]` probes besides), red 3 (each red in both modes)
origin: introduced 5 / pre-existing 2 / undecided 0
wrote-outside-worktree: 1 directory, the work directory `adversary-1` named in the brief (scripts, logs, copies of the files I mutated)
needs-coordinator: the changelog text in the unit's for-coordinator file carries the false formula of finding 2; fix it before it enters CHANGELOG.md
```

## 1. Diff stat (proof of what I touched)

`git --no-pager diff --stat` of the worktree, uncommitted:

```
 crates/swell/tests/host_objects.rs | 541 +++++++++++++++++++++++++++++++++++++
 1 file changed, 541 insertions(+)
```

Every mutated implementation file and the design document were put back and checked with `cmp` against copies taken before. No non-test path is changed.

## 2. Cases added

All are in `crates/swell/tests/host_objects.rs`, in a trailing `mod adversary` with the line `host_objects::adversary::…`. The module has `adv_build`, a copy of `build_bindings` made by `sed` from the unit's text. It takes k, a pre-hook, and switches for the shape of the definitions and for dropped roots. It uses `pad_realm` directly, so one process can sweep k.

Red cases, each red in the default mode and in the collect mode. These are the first runs of each case, taken before any suite run:

- `adversary_the_ceiling_holds_when_the_host_binds_449_globals_before_the_reading`: `the realm raised live_bytes() by 337408, over 330240` (:3535).
- `adversary_the_changelogs_sentence_sizes_a_memory_budget_that_holds_the_build_at_k_400`: `memory_bytes 1305846 = heap_bytes() 808609 + (heap_bytes() - live_bytes() 641612) + BINDINGS_REALM_LIVE_BYTES: PANIC(… Terminated(MemoryBudget))`.
- `adversary_the_ceiling_holds_when_the_287_members_are_defined_on_one_prototype`: `the realm raised live_bytes() by 337540, over 330240` (:3571).

Ignored probes (`--run-ignored only`, sizes through `ADV_K`, `ADV_J`, `ADV_N`): `adversary_probe_k`, `_j`, `_count`, `_other`, `_seeds`, `_budget`, `_shape`, `_drop`.

## 3. Runs

The pool jobs ran one at a time; the scripts that loop do not carry the `slot` prefix.

- `cargo nextest run -p swell --test main -E 'test(/^host_objects::/) - test(/adversary/)'`
  - Default mode: `Summary [0.344s] 31 tests run: 31 passed`, exit 0.
  - Collect mode (`--features collect-every-safe-point`, collect profile): `31 passed`, exit 0.
  - `host_187` alone: 0.072 s default, 0.022 s collect (nextest wall; I took no CPU timing). The test's own run-time line was not re-read.
- `slot --timeout 30m task host-requirements-check`: `235 requirement(s), 235 line(s): 232 test, 3 pending, 0 omitted`, exit 0.
- `slot task host-surface-check`: exit 201, as expected until the changelog is written. It names exactly `BINDINGS_REALM_HEAP_BYTES`, `BINDINGS_REALM_LIVE_BYTES` and `HOST-187`: `3 of 79 changed name(s) since 0.12.0 not named`.
- `cargo fmt --all -- --check`: exit 1. Its three diffs are all in my appended code (`host_objects.rs:3049`, `:3336`, `:3405`). The unit's lines are clean.
- The two red tests the unit names, run alone on this head. The unit's three files touch neither test, and the engine is the same as on the base, so the head stands in for both.
  - `generators::return_and_throw_complete_a_suspended_start_generator_without_running_it` at k=64:
    - Red 5 of 5 in the default mode at opt-level 0 and 5 of 5 at opt-level 1, always with `throw: 590661 -> 644558` (`generators.rs:162`).
    - Green 5 of 5 in the collect mode when run alone.
  - `determinism::a_killed_child_fails_the_parent` at k=128: green 15 of 15 (five runs in each of three modes). It is a flake under load, not a size effect.

## 4. Findings

**F1. The ceiling does not hold at every size of the global object.**
- Measured:
  - With j data properties defined on the global after `create_realm`, the rise of `live_bytes()` steps at four windows:

    | j | rise | step over 287,232 |
    |---|---|---|
    | 1 to 14 | 293,504 | +6,272 |
    | 65 to 78 | 299,776 | +12,544 |
    | 193 to 206 | 312,320 | +25,088 |
    | 449 to 462 | 337,408 | +50,176 |

  - The first j over 330,240 is 449, over by 7,168. The pattern is the same in both modes and with host-function values. At k=11 the first j is 448. The next window opens at the next power of two (1,024 own keys), where the step doubles again.
  - `Reflect.ownKeys(globalThis).length` is 50 on this head (51 with padding), so 449 more properties are needed.
- The 6,272 of the unit is confirmed as the global's list and index map. It is a window of 14 below each power of two, not "one more property".
- The doc comment (`limits.rs:97`, "at every size of the realm `create_realm` made") and the HOST-187 text are true only for a global whose own properties at the reading stay out of 499 to 512 (and 1,011 to 1,024, and so on).
- The margin of an eighth (36,736) covers the windows at 64, 128 and 256, not 512.
- What reaches it: a host that binds about 450 or more of its own globals before it builds its bindings. A browser's window is of that size.
- The old heap ceiling also failed at j=449 (542,847 over 506,112), so the behaviour is the same on the base; the claim is new text.
- Suggested change (not applied): state the window in the doc comment and the design, or take the reading so that the global's capacity does not enter it.

**F2. The changelog's advice for sizing a reservation is false at some sizes.**
- Measured: the unit's changelog text says to read `heap_bytes()` less `live_bytes()` after `create_realm` and add the constant. As a formula, `heap_after <= heap_before + (heap_before - live_before) + BINDINGS_REALM_LIVE_BYTES`:
  - fails at k = 383, 384, 400 and 512 in both modes, and k=127 and 128 pass only with the room added;
  - fails at j = 65 to 68 and 341 to 580 (undefined values, k=0), and at the sampled j = 285 to 385 with host-function values.
- At k=400: heap_before 808,609, live 641,612, heap_after 1,427,518, formula 1,305,846, over by 121,672. A `memory_bytes` of that formula ends in `Terminated(MemoryBudget)` at k = 383, 384, 400 and 512.
- With `memory_bytes` = heap_before plus the constant alone, the build ends in the memory budget at k = 0 to 6, 127, 128, 200 and 383 to 512.
- The doc comment's own claim `heap_after − heap_before <= rise + heap_before` held in all 944 default-mode rows.
- A bound a host can compute and that held in every row: `heap_after <= 2 × heap_before` (highest ratio 1.93, at j=1, k=0).
- What reaches it: the changelog entry (the coordinator's file) and `limits.rs:106` ("sizes a reservation reads … the room already free"), which invites the formula.
- Suggested change: replace the sentence. Do not tell a host to add the constant to the free room.

**F3. The ceiling depends on how the 600 definitions are spread, not only on their count.**
- Measured: with 300 host functions, 40 host objects and 600 definitions, the 287 members defined on one prototype object with distinct names raise `live_bytes()` by 337,540 at k=0 and 343,812 at k=11 and k=200, over 330,240. Putting the 273 data properties on one other object stays under, at 291,952 and 298,224.
- What reaches it: HOST-187 reads "a realm with 300 host functions and 40 host objects whose properties are defined", with no distribution.
- Origin: the base's heap ceiling was fitted to the same test shape, and the engine is unchanged.

**F4. The test does not enforce "two collections" or "rooted".** Both are mutants that stay green at k=0 and k=200.
- Removing the two collections after the last definition (`host_objects.rs:1446-1447`): green. The rise is then 305,398 or 311,670, 18,166 more of garbage, and the ceiling still passes with 18,570 to spare.
- Removing the two collections before the first reading: green. Live bytes after `create_realm` read the same before and after the collections at every k run.
- Dropping the roots of the 40 host objects before the second reading (`:1445`): green. The rise falls 87,741, because the 27 other host objects are reachable from nothing else. Dropping the roots of the functions changes nothing, since every function is reachable from the global.
- HOST-187's words "every host function, every host object and the global rooted" and "two collections" are stronger than the one `<=` assertion.

**F5. Measured numbers in prose are checked by nothing.**
- The design (`host-interface.md:1872-1873`) and `limits.rs:105` quote 398,621, 534,941 and 618,909. They are true now. I planted 999,999 in place of 534,941 in the design: 31 of 31 tests green. They will drift as the realm grows, because only the constant's own value is compared.

**F6. A changelog entry already in [Unreleased] names the removed constant as present** (`CHANGELOG.md:1082-1131`, "unchanged"). The release notes will then say "unchanged" in one place and "removed" in another. The planning-store stories that say "HOST-187 reads `BINDINGS_REALM_HEAP_BYTES`" also go stale. I did not touch either.

**F7. Pre-existing:** the generators test is red at k=64 in both default parts (5 of 5), as above. The unit named it; it is not in `host_objects`, and its code is unchanged by the unit.

## 5. Attacked and not broken

- **Item 1:** k = 0 to 40, 48, 64, 96, 128, 192, 200, 256, 384, 400, 512, 768 and 1,024, in both modes.
  - The rise is 287,232 at k=0 and 293,504 at every other k, identical in the two modes.
  - The heap rise takes values from 190,877 to 618,909.
  - The unit's numbers at k = 0, 11, 64, 128, 200 and 400 reproduce.
- **Item 3:** the rise does not move with 0 to 10,000 interned keys kept or dropped, with 10,000 dropped objects, or with 10,000 dropped Strings, at k=0 and k=200. It does not move across four pairs of seeds either, in both modes.
  - A concentrated shape is F3. Boundaries of tables other than per-object property lists did not show up in live bytes.
- **Item 6:** the constant at 293,503, 287,232 and 330,241 is red (at k=0 only the design-text test for 293,503 and 287,232; `host_187` is red at k=200). `live_after` read from `heap_bytes()` is red (477,996 at k=0).
  - 64, 128 and 256 bytes a host function never credited are red at k=0 and k=200 in the second half (and for 128 and 256 also in the ceiling at k=200).
  - The same for a property definition, via `make_room`, 64 / 128 / 256 bytes: red in all six runs, ceiling and second half.
  - A host object holding 256 more bytes (credited) leaves `host_187` green, at 303,744. `host_186_a_host_function_charges_every_byte` goes red, so the per-item ceiling catches it.
  - No leak got past both the ceiling and the second half.
- **Item 5:** the design-text test is red for 330,241, for an unquoted name, and for a second quotation with 506,112. It is green for `330240` without a comma, which is the same value. The old name left in the design would not be caught, since it is no longer compared. The three globals are still bound after both readings, in `run_scripts`.
- **Item 7:** no file outside the allowed ones names the old constant (`crates/cli`, `conformance/ess`, `website/`, `README.md`, `AGENTS.md`, `docs/` outside `docs/plan/`).

Not attacked: `task test-realm-sizes` as a whole, the whole workspace, test262, and the base commit (no base worktree; origins come from the unit's diff touching no engine code).

## 6. Paths written outside the worktree

The work directory `adversary-1` beside the unit's brief only. It holds scripts, logs and copies of the files I mutated. The pool wrote its usual `target/` output inside the worktree.

## 7. Findings

```text
- file: crates/swell/src/host/limits.rs
  line: 97
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The rise of live_bytes() passes 330,240 once the global object has 499 to 512 own properties at the reading (337,408 at 449 more than the 50 it has now; steps of 6,272, 12,544, 25,088 and 50,176 at each power of two), so "at every size of the realm" is false.
- file: crates/swell/src/host/limits.rs
  line: 106
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: Reading heap_bytes() less live_bytes() and adding the constant does not bound heap_bytes(): at k=400 the formula gives 1,305,846 and the build ends in MemoryBudget at heap_after 1,427,518, and the same fails at k=383 to 512 and at j=65 to 68 and 341 to 580; only heap_after <= 2 x heap_before held in every row.
- file: crates/swell/tests/host_objects.rs
  line: 1294
  category: property
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: The 287 members defined on one prototype object (same 300 functions, 40 objects, 600 definitions) raise live_bytes() by 337,540 to 343,812, over 330,240, so the ceiling is fitted to one distribution of the definitions.
- file: crates/swell/tests/host_objects.rs
  line: 1446
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Removing the two collections after the last definition, or the two before the first reading, leaves host_187 green at k=0 and k=200 (rise 305,398 and 311,670 without them, under 330,240), so HOST-187's "two collections" is not enforced.
- file: crates/swell/tests/host_objects.rs
  line: 1445
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the roots of the 40 host objects before the second reading lowers the rise by 87,741 and leaves every test green, and dropping the function roots changes nothing, so "every host function, every host object and the global rooted" is not enforced.
- file: docs/design/host-interface.md
  line: 1872
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The measured heap rises 398,621 and 534,941 here and 534,941 and 618,909 in limits.rs:105 are compared with nothing (a planted 999,999 left 31 of 31 tests green) and go stale as the realm grows.
- file: CHANGELOG.md
  line: 1082
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Entries already under [Unreleased] at lines 1082 to 1131 call BINDINGS_REALM_HEAP_BYTES "unchanged" and name it as the bound, while the same release removes it.
- file: crates/swell/tests/generators.rs
  line: 162
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: return_and_throw_complete_a_suspended_start_generator_without_running_it is red 5 of 5 at k=64 in both default parts ("throw: 590661 -> 644558", a heap_bytes() comparison across an arena growth) and green alone in the collect mode; the unit's diff does not touch it.
```

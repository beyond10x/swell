---
format: aep.planning-md/3
id: review-result:adversary-realmjson-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit realmjson: the eleven tests hold at every realm size from 0 to 400; the JSON test passed a charge made once for each agent that its base caught; corrected'
relations:
- reviews: story:bigint-json-number-and-joined-cases
revision: 1
---
Adversary pass 1 on the unit realmjson of wave big-4, on impl/realmjson at f0c5f0c2 (before the correction d9f19925 and b111325e), 2026-11-30.
The adversary's own report follows as it was given.

unit: realmjson (wave big-4, `impl/realmjson` at `f0c5f0c2`, base `a8247f02`), pass 1
verdict: NEEDS-CHANGE (the JSON test no longer catches a once-per-agent leak that the base catches; nothing else of the eleven is red at any size)
cases: executed 11→13 (the eleven corrected tests plus my two helper cases), red 0 (one case went red under a planted fault, see 2)
origin: introduced 3 / pre-existing 5 / undecided 0
wrote-outside-worktree: yes, see 6
needs-coordinator: discard the scratch worktree `swell-adv-realmjson` (merge of `impl/realmjson` still uncommitted there); decide whether `adversary_helpers.rs` and its `main.rs` line stay in the unit

## 1. `git --no-pager diff --stat`

```
 crates/swell/tests/main.rs | 2 ++
 1 file changed, 2 insertions(+)
```
Untracked and kept: `crates/swell/tests/adversary_helpers.rs`. `git status --short` ends as ` M crates/swell/tests/main.rs` and `?? crates/swell/tests/adversary_helpers.rs`. The engine is unmutated and my `adv-*.sh` scripts are removed from the tree.

## 2. Cases I added

`crates/swell/tests/adversary_helpers.rs`, point 6. Each parses a script first, calls the helper for `COUNT = 24` slots, collects, then reads the rise of `heap_bytes()` over one run.
- `adversary_object_slots_left_free_take_the_objects_of_a_script` runs 24 chained objects and asserts rise < 12,000. It is green at k = 0..400 in opt0 and collect.
  - The control without the helper doubles the object arena at k = 82..105: `rise 120064 without the helper, 5376 with it`.
- `adversary_string_slots_left_free_take_the_strings_of_a_script` runs 12 turns of two Strings and asserts rise < 8,000. It is green at k = 0..400.
  - The control doubles the String arena at k = 137..148: `rise 57384 without the helper, 40 with it`.

Planted fault: the helper called with `COUNT - 1` makes the object case red at k = 82, at `adversary_helpers.rs:43:5`:
```
k=82 adversary objects: realm_functions 82, rise 120064 without the helper, 120064 with it
k=82 mode=opt0 exit=100
```
I restored the file afterwards. The helpers' loops cannot end in the memory budget at these sizes, because every k from 0 to 400 passed with `unwrap`. The objects stay reachable through the host's roots, because a collection after the call keeps the free slots. A promise test is green at every k.

## 3. The runs

Point 1, mutants. The one build is selected at run time by `ADV_MODE` and `ADV_SITES`; "base" means the base's ten test files on the same mutated engine.
- Once-per-agent 4096-byte leak at `JSON.stringify` entry:
  - base is red at `builtins_bigint_json_and_number.rs:1582` (live_bytes != before, "not all credited") in opt0 and collect, at k = 0 and 100;
  - head is green in both modes.
- Per-run 256-byte leak and charge-left-out on the JSON test are red on head.
- Frame never credited (mode 5) on the whole `generators::` module: red on head at `generators.rs:355` and `:571`, at k = 0, 100, 200. On base it is red at `:568`.
- Frame credited twice (mode 6) on the whole `generators::` module: green in opt0 and collect, k = 0, 100, 200. The unmutated control (mode 0) is green.
- Per-element group credit of 100 bytes (mode 4), map and weak tests, collect, k = 0..260: red 0.
- Per-element group credit of 200 bytes (mode 7), same range: red 8, all `builtins_weak_collections.rs:340:9`, at k = 58, 59, 60, 61, 62, 63, 64, 65.

Point 3, the eleven tests, each as its own process, k = 0..400 step 1 plus k = 1000 and 2000:
```
opt0     done mode=opt0 sizes=151/150/100/2    red 0   (all exit 0)
opt1     done mode=opt1 sizes=151/150/100/2    red 0
collect  done mode=collect sizes=151/150/100/2 red 0
```
No red of the eleven at any k, so the new constants are not fitted to a size.

Point 4, scratch worktree: the wave tip `982cfd7b` with `impl/realmjson` merged uncommitted, which has more constructors than the base. The eleven tests at k = 4 11 17 38 64 128 200 and k = 0..200, in all three modes, all exit 0 (`done mode=… sizes=7` and `sizes=201`, red 0). No red of the eleven at any k or mode.

Point 8:
```
slot --timeout 30m task test-realm-sizes   (unit head, exit 0)
realm-sizes 200 collect: 452 passed, 0 failed, 1735 skipped in 2.9 s, slowest proxy::memory_budget_in_a_trap_at_depth_leaves_no_count_and_no_bytes 0.4 s
realm-sizes 200 default: 429 tests at opt-level 1, 50 at opt-level 0
realm-sizes: 0 run(s) red
```
The log has no red line. Every size's lines show `0 failed`.

Point 7, CPU seconds of each test alone, user plus sys, minimum of five runs. The host load average was about 40 on 20 cores, so the minimum is the reading.

| test | default base→head | collect base→head | full counts base→head |
|---|---|---|---|
| bigint step | 0.03→0.03 | 0.01→0.00 | 0.03→0.02 |
| bigint refused | 0.02→0.02 | 0.01→0.03 | 0.03→0.02 |
| classes | 0.40→0.38 | 0.13→0.14 | 1.70→1.72 |
| proxy | 0.10→0.08 | 0.09→0.10 | 0.08→0.09 |
| termination | 0.03→0.02 | 0.06→0.11 | 0.02→0.03 |
| private eval | 0.65→0.65 | 0.02→0.02 | 0.62→0.70 |
| private 8-byte | 1.32→1.39 | not built | 1.31→1.38 |
| map | 0.14→0.15 | 0.10→0.15 | 0.14→0.15 |
| weak | 0.31→0.32 | 0.04→0.04 | 0.31→0.32 |
| generators | 0.00→0.01 | 0.03→0.02 | 0.01→0.01 |
| json | 0.06→0.06 | 0.04→0.05 | 0.06→0.07 |
| sum (minimum) | 3.06→3.11 | 0.53→0.66 | 4.31→4.51 |
| sum (median) | 3.61→3.22 | not taken | not taken |

- Over its bound: none. The bounds are 1.5 default, 2 collect, 2.5 full counts.
  - The 8-byte test is the closest, at 1.39 of 1.5 on head. Its five head runs were 1.43, 1.39, 1.41, 1.83 and 1.60, so two of five exceed 1.5 under load. The base's one-shot run was 1.32 and the head's one-shot run was 2.00 on the loaded host.
- Slower by more than 0.2 s: none.
- The 8-byte test is the only one near its bound. Its `prepare` runs twice (probe and agent), 5 ms for the agent and about 22 ms for the probe, which is about 2 % of the test. The sweep is about 0.55 s (38 %). The 1000-run loop at the end is about 0.85 s (59 %), and it exists on base too.
- The least sweep that still visits every budget, measured at k = 0:
  - Round 2048 takes 192 iterations (115 before the construction, 77 ending in it, 0 answered) and never answers.
  - Round 2560 takes 236 iterations (97 before, 131 ending in the construction, 8 answered).
  - The least sweep is the ending and answered range of the last round: 139 of 428 iterations, found by bisecting the start.

## 4. Findings

1. `builtins_bigint_json_and_number.rs:1551` — NEEDS-CHANGE, introduced.
   - `prepare` runs the entry once before `before` is read. A once-per-agent permanent 4096-byte charge at the first `JSON.stringify` (mode 1) is now green on head; base is red at line 1582 (k = 0 and 100, opt0 and collect).
   - The per-run leak and the charge-left-out mutants stay red on head.
   - Fix: keep the warm run for the arena growth, and also check a fresh agent's first entry, with a bound on the first entry's net charge.
2. `builtins_weak_collections.rs:340` (map test the same) — CONFIRMED, introduced, note.
   - `room / 400` slots is fitted to the measured 451 bytes a turn. A turn of about 251 bytes (mode 7) reddens the test at k = 58..65 of 261 without any leak; 351 bytes (mode 4) is green.
   - A change that makes a group element cheaper needs the divisor lowered.
3. `private_methods.rs:2221` — CONFIRMED, introduced, note. The 8-byte test is 1.39 s of the 1.5 s default bound on a quiet host (1.83 s under load); 0.11 s of margin.
4. `generators.rs:355` — CONFIRMED, pre-existing, warning.
   - `a_completed_generator_holds_no_frame` says "credited once" but only asserts `suspended - completed >= FRAME_FLOOR` and `completed - freed < FRAME_FLOOR`.
   - Credited twice (mode 6) is green on the whole module, on head and on the engine under the base's files.
5. `bigint_arithmetic.rs:634` and `:1267` — CONFIRMED, pre-existing, warning. A tolerance of 16,000 bytes hides a 256-byte per-run leak at the named path; the unit left it unchanged.
6. `termination.rs:433` — CONFIRMED, pre-existing, note. `AFTER_FILL_ROOM` of 16 KiB hides a 256-byte per-run leak at the memory termination.
7. `proxy.rs:674` and `:1345` — CONFIRMED, pre-existing, note. `after <= before` stays green when each hit credits 256 bytes too many (mode 3); the map test has the same shape.
8. `private_methods.rs:314` — CONFIRMED, pre-existing, note. The direct-eval test returns early in the collect mode, and the 8-byte test is `cfg(not(collect))` at line 2219. The lane's collect rows cover them only up to that point.

Point 2, changed literals: none was loosened or shortened. The unit's only new constants are `room / 400`, 128 warm names, 128 free Strings and 24 and 12 slots in my cases. `AFTER_FILL_ROOM` (16 KiB), `FRAME_FLOOR` (16 × 200), the 16,000 tolerance, `1 << 18` and `64 << 10` are unchanged. The one changed measure is `heap_bytes()` to `live_bytes()` in `generators.rs`.

Point 5:
- `heap_bytes()` is the accounting's `used`. `live_bytes()` is `used` minus the room: free arena slots with their workspace and empty table buckets.
- A suspended generator's frame is charged in `used` and is not room, so it is in `live_bytes()`.
- Never credited is red (mode 5). Credited twice is green (finding 4, pre-existing).

## 5. Attacked and not broken

- The eleven tests at every k from 0 to 400 in collect, opt1 and opt0, at 1000 and 2000, and on the wave-tip engine at 4..200 and the lane sizes.
- The per-run 256-byte leak and the charge-left-out mutants on the JSON test (red on head).
- Frame never credited (red).
- The helpers' promise at every k from 0 to 400, both modes.
- The lane itself, red 0.
- CPU: no test over its bound by minimum or median, none slower by more than 0.2 s.

## 6. Paths written outside the worktree

- `<scratch>/wave4/realmjson/adversary-1/`: scripts, logs, and copies of files (`adversary_helpers.rs.keep`, `.final`, `private_methods.merged.rs`, `private_methods.instrumented.rs`).
- `<trees>/swell-adv-realmjson`: the scratch worktree.
  - The merge is staged and uncommitted.
  - Untracked: `adv-one.sh`, `adv-sweep2.sh`, `adv-timing.sh`.
  - The instrumented `private_methods.rs` is put back to the merged text.
- Build output under `target/` of both trees, on the pool node.

```findings
- file: crates/swell/tests/builtins_bigint_json_and_number.rs
  line: 1551
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'prepare runs the JSON.stringify entry once before the base is read, so a once-per-agent 4096-byte permanent charge at the first call (mode 1) is green on head. The base is red at line 1582 in opt0 and collect at k=0 and 100. Keep the warm run for the arena growth and add a fresh-agent first-entry check.'
- file: crates/swell/tests/builtins_weak_collections.rs
  line: 340
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'room/400 slots is fitted to the measured 451 bytes a turn. A turn of about 251 bytes (mode 7) reddens the test at k=58..65 of 261 in collect without any leak; 351 bytes (mode 4) is green. The map test has the same helper call.'
- file: crates/swell/tests/private_methods.rs
  line: 2221
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The 8-byte test takes 1.39 CPU s of the 1.5 s default bound on a quiet host (runs of 1.60 and 1.83 under load); base 1.32. The warm runs are about 2 percent of it, the 1000-run loop about 59 percent.'
- file: crates/swell/tests/generators.rs
  line: 355
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'a_completed_generator_holds_no_frame claims the frame is credited once but only bounds the fall from below; frame credited twice (mode 6) is green on the whole generators module on head and on the base files.'
- file: crates/swell/tests/bigint_arithmetic.rs
  line: 634
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: 'A tolerance of 16,000 bytes (also at line 1267) hides a per-run 256-byte leak at the named path; unchanged by the unit.'
- file: crates/swell/tests/termination.rs
  line: 433
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'AFTER_FILL_ROOM of 16 KiB hides a per-run 256-byte leak at the memory termination; unchanged by the unit.'
- file: crates/swell/tests/proxy.rs
  line: 674
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'after <= before (also line 1345, and the map test) stays green when each hit credits 256 bytes too many (mode 3).'
- file: crates/swell/tests/private_methods.rs
  line: 314
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'The direct-eval test returns early in the collect mode and the 8-byte test is cfg(not(collect)) at line 2219, so the lane collect rows cover them only up to the early return.'
```

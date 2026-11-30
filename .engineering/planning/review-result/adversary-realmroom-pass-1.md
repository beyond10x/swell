---
format: aep.planning-md/3
id: review-result:adversary-realmroom-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit realmroom: the probe of the using loop ran the loop it checks, one sweep was red at two sizes the lane does not run, four tests moved to live bytes no longer saw a heap that reuses no slot; corrected'
relations:
- reviews: story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm
revision: 1
---
Adversary pass 1 on the unit realmroom of wave big-4, on impl/realmroom at a6c1ecbe (before the correction 13b00096 and the head 4e6974e6), 2026-11-30.
The adversary's own report follows as it was given.

unit: realmroom, head `a6c1ecbe` plus my two uncommitted `adversary_*` cases
verdict: NEEDS-CHANGE
cases: executed 3167→3169, red 0
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 (the work directory `adversary-1` beside the unit's brief); also the managed trees `swell-adv-realmroom` and `swell-adv-realmroom-b`, both finished with the `worktree` CLI
needs-coordinator: the choice of ceiling for HOST-187 (the unit's own open item, item 8 below); nothing else

**Short version:** two of the unit's changed tests do not hold what the story promises.
- The `using` loop test no longer catches the leak it is named for, because its probe runs that loop.
- The weak_ref memory sweep fails at realm sizes 1 and 512 in both modes; the lane does not run those sizes.

A third, smaller problem: four tests that moved to `live_bytes()` no longer see a heap that never reuses a freed slot. The old forms caught that defect at the unit's start `27a57fb7`. Everything else in the brief held up (items 6 to 9 below).

### 1. Diff of the tree

```
 crates/swell/tests/eval_private_names.rs | 31 +++++++++++++++++++++++++
 crates/swell/tests/using_declarations.rs | 39 ++++++++++++++++++++++++++++++++
 2 files changed, 70 insertions(+)
```

Only test files. While the jobs ran, the mutant switch below was in 12 files of `crates/swell/src` plus a new `src/adv.rs`. I took it out with `git apply -R`. The HOST-187 probe test is removed, and so is the `adv_work/` directory.

The mutants were planted in the unit's tree and put back, as your brief says. The adversary skill says never to change a file under attack, even briefly; I followed the brief. How it worked: a temporary module `adv.rs` read the variables `SWELL_ADV`, `SWELL_ADV_BYTES` and `SWELL_ADV_ARENA` while a test ran, so one build served every mutant:
- 1: no arena reuses a freed slot (the free list is skipped).
- 2: an arena grows to 3x its size instead of 2x.
- 10+p: a charge of `SWELL_ADV_BYTES` that is never given back, only at the first pass of point p in an agent.
- 20+p: the same charge at every pass of point p.
- 41 to 45: the unit's M1, M8, M12, M16 and M22.

The points p: 1 `create_weak_ref`, 2 `create_html`, 3 `allocate_array_buffer`, 4 `regexp_compile_kept`, 5 `replace_with_call_frame`, 6 `generator_resume_abrupt`, 7 the throw exit of `dispose_resources_instruction`.

### 2. Cases added (written before anything ran)

- `crates/swell/tests/using_declarations.rs:528` `adversary_a_loop_of_using_scopes_leaves_no_charge_after_the_loop`
  - Runs one parsed copy of the unit's `using` loop 3 times and checks that `live_bytes()` after run 2 equals run 3.
  - Green on the head. First red output, mode 27 (each throw exit keeps 4096 B), the case run in its own process:
    `using_declarations.rs:554:5: assertion left == right failed: a run of the loop left bytes charged: [2408678, 4456678, 6504678]`
  - Also red at 64 B and at 8192 B per exit.
- `crates/swell/tests/eval_private_names.rs:1264` `adversary_a_loop_of_evals_reuses_the_slots_it_frees`
  - 6 runs of `c.loop(100)`; checks that `heap_bytes()` after a collection is the same after run 3 and run 6.
  - Green on the head. First red output, mode 1 (no arena reuses a freed slot):
    `eval_private_names.rs:1286:5: ... the runs grew the heap: [658373, 810949, 886725, 886725, 886725, 1038277]`
  - Also red when only the script arena or only the environment arena skips reuse.
- Both are green at all 14 extra sizes in both modes. CPU: 0.32 s and 0.24 s in the default mode, 0.07 s and 0.00 s in the collect mode.

### 3. Runs (after the cases existed)

- `cargo nextest run --locked -p swell` (head with my cases, mutants removed): `Summary [27.286s] 3169 tests run: 3169 passed, 3 skipped`, exit 0.
- Collect mode, the lane's arguments: `Summary [33.759s] 3109 tests run: 3109 passed, 8 skipped`, exit 0.

### 4. Findings

**F1, blocker, introduced.** The probe of `using_declarations.rs:219` runs the very loop the test checks.
- With mode 27 at 4096 B per throw exit, the probe leaks about 2 MB, which lands in its base. The agent under test leaks the same amount, and `a_loop_of_using_scopes_credits_the_list_at_every_exit` stays green at 64, 4096 and 8192 B.
- The old form at `27a57fb7` went red at 4096 B: `using_declarations.rs:229` returned `Terminated(MemoryBudget)`.
- This is the M22 pattern again, and it breaks the unit's own proposed rule in `for-coordinator.md`: "A probe never runs the work whose leak the test catches".
- What reaches it: any per-pass list or charge that is never given back. In the whole run under mode 27, `using_scope_exits::the_heap_returns_after_every_way_out_of_a_scope` still catches it, besides my case.
- Fix to name: the probe should not run the loop (or should take only the free room it grew), or the test should also assert what my case asserts.

**F2, blocker, introduced.** `builtins_weak_ref_checkpoints::memory_budget_sweep_returns_the_counter` is red at k = 1 and k = 512, in the default mode and with a collection at every safe point (4 red runs out of 28).
- The final check at `:391` fails through `:80`: `typeof new WeakRef({}).deref()` gives `Terminated(MemoryBudget)` instead of `Normal("\"object\"")`.
- The probe ran only SETUP, `w = 0` and a checkpoint. The loop and the final script grow an arena that the probe never grew.
- The old form at `27a57fb7` passes at k = 0, 1, 2, 3, 5, 7, 8, 23, 50, 90, 100, 150, 256, 300 and 512, though that realm is smaller than the head's.
- What reaches it: the next unit that adds anything to the realm and so moves its size.

**F3, warning, introduced.** Moving `eval_private_names.rs:1243` to `live_bytes()` hides a heap that never reuses a freed slot.
- Under mode 1, the old `a_loop_of_500_evals_with_100_names_keeps_nothing` at `27a57fb7` was red at `:1247` (`[614791, 766431, 917983]`). The new form is green.
- My case catches it at every size, without reading a constant fitted to the realm.

**F4, warning, introduced.** The same loss in `array_buffer_limits.rs:716` (`buffer_bytes_are_charged_and_given_back`), `:1032` (`a_transfer_cut_by_the_step_budget…`) and `tail_calls.rs:899` (`a_spread_tail_recursion…`).
- Under mode 1 the old forms were red: `:773`, `:1041` and `tail_calls.rs:884`.
- The spread test was also red under mode 2 (an arena grows past what it needs).
- The new forms are green under both. No case added for these.

**F5, note, introduced.** The warm-up in `builtins_weak_ref_checkpoints.rs:418` (`step_budget_sweep_returns_the_counter`) hides a leak that happens only in an agent's first WeakRef.
- With mode 11 at 4096 B, the old form was red at `:415`; the new form is green.
- A one-time charge at first use looks the same as a legitimate lazily built table, so this is the price of the warm-up rather than a bug.

### 5. Items 1 to 9: what I checked and the results

**1. The `live_bytes()` reading.** Mode 1 (no reuse of freed slots) and mode 2 (over-growth), old form at `27a57fb7` k = 0 compared with the head:

| item | test | mode 1 old → new | mode 2 old → new |
|---|---|---|---|
| 1 | list_steps | green → green | green → green |
| 6 | eval 500 | red → green (F3) | green → green |
| 8 | buffer_bytes | red → green (F4) | green → green |
| 11 | transfer same length | green → green | green → green |
| 12 | transfer cut | red → green (F4) | green → green |
| 16 | caller | green → green | green → green |
| 20 | regexp compile refused | green → green | green → green |
| 24 | spread | red → green (F4) | red → green (F4) |

- (c), a credit that is skipped: `live_bytes()` is `used` minus the arenas' free room, so a skipped credit moves both readings the same.
- Measured with mode 23: the head is red for items 8, 9, 11 and 12, as the old forms were.

**2. Every probe, one line each.** Whether the work under test runs in it:

| probe | what it runs | work under test in it? |
|---|---|---|
| weak_ref `:307` | SETUP, checkpoint, JOB (JOB only queues the job) | no |
| weak_ref `:347` | SETUP, `w = 0`, checkpoint | no (see F2) |
| iterator_statics `:58` | setup plus the `chunks(3)`/`windows(3)` controls | no |
| date_zone `:1222` | nothing | no |
| using `:219` | the whole loop | **yes (F1)** |
| array_buffer `:863` | SWEEP once | yes, but the leak check compares two runs of one agent, so M6 is still red |
| array_buffer `:1277` | EDGE_WARM | no |
| disposable `:170`, `:251`, `:874` | the setups (`:251` also runs `forEach(Boolean)` and `fns = null`) | no |
| tail_calls `:310` | FRAME_SETUP and `d` | no |
| tail_calls `:335` | `f(0)`, no tail call | no |
| string_transform `:928` | SETUP | no |
| list_steps `:136` | nothing | no |
| list_steps `:169` | the script | only for the rooms that answer; no leak is read there |
| regexp `attempt_ready` | parses `r.compile(lp)`, does not run it | no |
| regexp `:1063` | the compile loop | yes, but it takes only the free room the loop grew, so M22 is red |
| `disposal.rs:2674`, `:2681` | the work (`room_of`) | yes, only to set the sweep's range; the test checks faults, not bytes, as before |

**3. Warm-ups.** First pass only at 4096 B / every pass at 64 B:
- Item 2: old red / new green (F5); every pass red in both.
- Items 5, 22, 23: the first-pass leak was invisible to the old forms too; every pass red in both.
- Item 19: red in both, both ways.
- Item 10 checks the shape of the outcomes, not leaks: green in both, both ways.
- Item 27: green in both, both ways. `FRAME_FLOOR` and the completed `return` absorb 64 B, the same as the old form.

**4. The slack constants.**
- The `using` test: a leak of a quarter of `LIST_ROOM` per round (4096 B) was red in the old form and is green now at any size (F1).
- At half (8192 B) both forms are green. That is an artifact of my mutant: its charge is refused once the budget is full.
- I planted nothing for the other base-plus-constant tests. `date_zone` sizes its list to the room left, so any leak per round over 64 KiB fails the next round. The disposable and weak_ref termination tests check no leak, old or new.

**5. Sizes 1, 2, 3, 5, 7, 8, 23, 50, 90, 100, 150, 256, 300 and 512, both modes.**
- Red: only the test in F2, at k = 1 and 512 in both modes. Every other run green, with no Compiling lines.
- The default mode used the test profile (opt-level 0), not the lane's opt-level 1.

**6. The library helper.**
- `mod test_host` is `#[cfg(test)]` (`hooks.rs:615`).
- `high_water` and `reset_high_water` are `#[cfg(test)]` (`heap/accounting.rs:339` and `:345`), and existed before the unit (`d2d59fed`).
- The diff over `1844b324` touches only `tests/`, `disposal.rs` and `hooks.rs`. No `conformance/` file, gate file or source-scan file changed.

**7. The unit's mutants planted again.**
- M1: red at `:428` and `:378`.
- M8: red at `:886` and `:266`.
- M12: red at `regexp_objects.rs:1282`. The report names `:1276`, a line from before the later commits.
- M16: red at `list_steps.rs:151` ("room 18000").
- M22: red at `:1088`.
- My own mutants are the ones in the tables above.

**8. The two tests the unit did not change.**
- HOST-187 probe. "Free room after" is what the arenas hold free once the build ends:

| k | heap rise | live rise | free room after |
|---|---|---|---|
| 0 | 398,621 | 305,398 | 178,084 |
| 128 | 347,549 | 311,670 | 250,380 |
| 200 | 534,941 | 311,670 | 456,068 |
| 400 | 618,909 | 311,670 | 474,236 |

  The ceiling is 506,112. The excess is arena free room, not a leak. Option A (count `live_bytes()`) is the one a host can rely on.
- `determinism::a_killed_child_fails_the_parent`: 20 of 20 passed at k = 17 and 20 of 20 at k = 0, in one pool job.

**9. Runs.**
- Whole runs: as in part 3.
- The collect gate's filter keeps 652 tests: the 651 of `COLLECT_GATE_COUNT` plus my eval case. No kept test was lost.
- `cargo fmt --all -- --check`: exit 0. The first run failed only on my own case, which I then formatted.
- CPU, five slowest of the 28:

| mode | five slowest (seconds) |
|---|---|
| default | edge 1.15, chunk 0.82, eval 500 0.60, regexp memory 0.46, list_steps 0.45 |
| collect | loop_of_use 0.24, edge 0.19, weak_ref termination 0.18, regexp memory 0.14, list_steps 0.14 |
| full counts | chunk 0.82, edge 0.78, list_steps 0.74, regexp memory 0.46, spread 0.43 |

  All are under the bounds. The edge test is 1.15 s against the unit's 0.71 s, read on a loaded build node.

**Not covered:**
- The whole suite under mode 1. I stopped that job at 21 minutes on a loaded node. So whether any other test guards the free list (F3, F4) is not measured.
- No mutant ran in the collect mode.
- Under mutant 27 the whole run also failed `source_scan::host_2…`. That came from my switch's environment read and is gone with the switch.

### 6. Paths outside the worktree

- The work directory `adversary-1` beside the unit's brief: logs, `schema.patch`, `adv.rs`, `host187-probe.patch` and the scripts.
- The managed trees `swell-adv-realmroom` and `swell-adv-realmroom-b`, both clean and finished with `worktree finish --discard-cache`.

```findings
- file: crates/swell/tests/using_declarations.rs
  line: 219
  category: mutant
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the probe runs the loop of using scopes under test, so a charge each throw exit keeps (4096 B, red in the old form at line 229) lands in the base and the test stays green
- file: crates/swell/tests/builtins_weak_ref_checkpoints.rs
  line: 391
  category: boundary
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: memory_budget_sweep_returns_the_counter ends its final check in Terminated(MemoryBudget) at realm sizes 1 and 512 in both modes, because its probe leaves out the scripts the agent parses after the setup
- file: crates/swell/tests/eval_private_names.rs
  line: 1243
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: reading live_bytes() hides a heap that never reuses a freed slot, which the old heap_bytes() form caught at line 1247 and the case adversary_a_loop_of_evals_reuses_the_slots_it_frees catches at every size
- file: crates/swell/tests/array_buffer_limits.rs
  line: 716
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: buffer_bytes_are_charged_and_given_back, a_transfer_cut_by_the_step_budget_leaves_no_capacity_charged and tail_calls a_spread_tail_recursion (line 899) no longer fail when freed slots are never reused, where their old forms did
- file: crates/swell/tests/builtins_weak_ref_checkpoints.rs
  line: 418
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the warm-up run of step_budget_sweep_returns_the_counter hides a charge kept only at the first WeakRef of an agent, which the old form caught at line 415
```

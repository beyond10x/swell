---
format: aep.planning-md/3
id: review-result:adversary-close16-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit close16: red, five findings in the determinism corpus (no room at a realm of 400 functions, a checkpoint that changes older items, four mutants that pass); corrected'
relations:
- reviews: story:slice-16-conformance-close
revision: 1
---
Adversary pass 1 on the unit close16 of wave big-4, part 1 of 2, on impl/close16 at 30a913fe (before the correction 054075e8), 2026-11-30.
The adversary's own report follows as it was given.

unit: close16 (part 1 of 2, adversary pass 1)
verdict: red
cases: executed 8→8 (`determinism::`), red 0 in the tree as left; 22 size runs and 11 mutant runs red on the unit's head
origin: introduced 5, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave4/close16/adversary-1 (logs, mutant notes, `dump.rs`, `run.sh`, chain scripts)
needs-coordinator: yes (findings 1 to 3)

I left no case in the tree: `git status --short` is empty and the engine diff is empty. My only added case is `adversary_transcript_dump`, which prints the transcript through a panic. Its source is in `adversary-1/dump.rs`, and `adversary-1/determinism.head+dump.rs` holds the file with it appended. Every mutant was planted in the engine source of my tree and reverted with `git checkout`.

**Findings** (all introduced by 30a913fe)

1. **Red at a realm size outside the lane.** `determinism::host_133_same_calls_same_hooks_same_outcomes` is red at k=400 in both modes. The base text is green at k=400 in both modes, and 8 of 8 pass at every size of the lane `test-realm-sizes` and at k = 1, 2, 3.
   - Default mode, k=400, `determinism.rs:1254`: `the transcript has no line "print deref gone,…,gone,o…"`. The transcript shows `27: terminated MemoryBudget; steps 516; heap 1337752`, with 1000 pins.
   - Collect mode, k=400: `the transcript has no line "print deref gone,gone,gone,object"`, with `27: terminated MemoryBudget; steps 48` and `28: terminated MemoryBudget; steps 9`.
   - Extra reds: default is green up to 370 and red at 385, 395, 410 and 450. Collect is red at 395 and 400 but green at 385, 410 and 450.
   - Cause: the probe in `corpus_setup` stops before the two entries, so their room is not probed. This is the `AGENTS.md` rule "never a constant fitted to one size of the realm", and it was not met.
   - Reached by: `SWELL_TEST_REALM_FUNCTIONS` at those sizes. The lane's largest size is 200, so no lane run reaches it.
2. **The checkpoint changes the collect field of the older items.** `run_item` at `determinism.rs:1149-1153`.
   - Items 0 to 26 differ from the base text only in the first number of `collect <before> <after>`. Steps, `heap`, `print` and hook lines are identical.
   - Default mode: 1 line of 27 changes, item 19: `collect 1257408 1255638` became `collect 1255638 1255638`.
   - Collect mode: 26 of 27 lines change. Items 13, 15, 17, 18, 19, 21 and 22 used to show garbage freed by the driver's `collect()` (for example item 13: `755862 755559`, now `755559 755559`).
   - The checkpoint's own safe point (`collect_pending` after a termination, every safe point in collect mode) collects first, so the driver's collection no longer shows what an entry left behind.
   - No job that used to stay pending is now run: no hook, `print` or steps line changed.
3. **Orderings that no assertion fixes.** `weak_references_are_read` at `determinism.rs:1273-1275` checks `a-late`, `b0` and `b1` for existence only, and the job numbering at 1284-1301 only checks hook against run.
   - Mutant "cells of a registry with exactly two cells swapped in `begin_cleanup`": 8 of 8 pass in both modes. The transcript confirms `print cleanup b1` before `b0`.
   - Mutant "cleanup jobs handed to the host in reverse slot order, in `enqueue_cleanup_jobs`": 8 of 8 pass in both modes. The transcript confirms job 1 became `a-late`.
   - The slot order of the two registries already differs between modes: job 1 is `b0,b1` in default and `a-late` in collect, and nothing asserts either.
4. **Mutants that survive on a live Symbol and an empty registry.** All pass 8 of 8 in both modes.
   - A Symbol target of `WeakRef` and of a registry cell that is always cleared, even when live (`weak_ref.rs` and `finalization_registry.rs`, `clear_unmarked`). Both entries' Symbols are dropped, so no live Symbol target exists.
   - `unregister` answering `true` on an empty registry (`Ok(removed > 0 || read == 0)`). No call is made on an empty registry.
5. **Stale figure in a comment.** `determinism.rs:638` says the first script spends "about 60 for each object and 150 besides".
   - The transcript shows 2239 steps for 50 objects in default mode (about 42 each) and 223 steps for 2 objects in collect mode.
   - The unit's estimate of 205 was off by 18. The margin is 77 steps of 300.

**Item 1, mutants the tests catch** (all in `host_133`, default and collect)
- The cleanup job is never handed to the host (`flagged > usize::MAX` in `agent.rs`): `the transcript has no line "print cleanup 0"`.
- The callback is run for no cell (`job.rs`): `no line "print cleanup 0"`.
- The callback is run for one cell only (`break` in the walk): `no line "print cleanup 2"` in default, `no line "print cleanup sym"` in collect.
- The held value of the first cell is swapped with the second: `the callbacks of one job run in registration order` (`determinism.rs:1266`).
- The cells are in reverse registration order: the same message.
- `WeakRef` traces its Object target strongly, so `deref()` answers the object: `no line "print deref gone,…"`.
- Symbol targets are never collected (`WeakRef` and cell): the same `deref` line is missing.
- `unregister` answers `true` for every token: `no line "print unregister true false false"`.

**Item 2b.** `pin` held the chain of `setup.pins` host objects (377 in default mode, 403 in collect mode, brand 133). Only the entry's own script and the setup code mention `pin`. Nothing reads it after `pin = null`, so I found nothing there.

**Item 3, steps.**

| Entry | Default (limit 40,000) | Collect (limit 300) |
|---|---|---|
| Item 27 | 2239 | 223 |
| Item 28 | 1270 | 166 |
| Job steps | 561, 22, 11 | 33, 11, 22 |

Item 27 reads 223 at every k up to 300.

**Item 4.** In collect mode with 2 objects, item 28 keeps two jobs (jobs 1 and 2). The helper asserts the same lines as in default mode: `deref gone,gone,gone,object`, `cleanup 0`, `1`, `sym`, `a-late`, `b0`, `b1`, and `unregister true false false`. It makes fewer ordering comparisons, one pair of numbers instead of 49.

**Item 5.** CPU of the test alone in `slot bash`, user plus sys, 5 runs each, on the build node with the test binary run `--exact --test-threads 1`:
- Default mode: 0.43 to 0.45 s, bound 1.5.
- Collect mode: 0.30 to 0.32 s, bound 2.
- The unit read 0.78 and 0.55, so I did not reproduce its figures. I did not find which build or method differs.

**Commands run** (`cargo nextest run --locked -p swell --test main --no-fail-fast`; collect mode adds `--features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect`)
- Transcript dumps, head and base, both modes (`adversary_transcript_dump`): exit 100 by design.
- Eleven mutant pairs (default and collect), filter `determinism::`:

| Mutant | Result |
|---|---|
| m1, m2a, m2b, m3, m4, m5a, m6a, m7 | 7 passed, 1 failed (`host_133`) |
| m5b, m6b, m7b, m7c | 8 passed |

- `SWELL_TEST_REALM_FUNCTIONS` runs, filter `determinism::`: k = 4, 11, 17, 38, 64, 128, 200, 1, 2, 3 are 8 of 8 in both modes. At k=400 default is 7 passed, 1 failed (`Summary [0.518s]`) and collect is 7 passed, 1 failed (`[0.266s]`).
- Further sizes with filter `host_133`: k = 330, 350, 370 are green in both modes. k=385, 395, 410 and 450 are in finding 1. Base text at k=400: 8 of 8 in both modes.
- CPU measure: `slot bash .out/adv-measure.sh default` and `collect`, then the file removed.

I did not run `task test-realm-sizes` itself, the whole workspace, the slow lane or the gate. I did not run the base at k=385 to 450 except 400, and I did not attack `unregister` while a job runs, a `Job` dropped without `run_job`, or two jobs of one registry in one collection. The `$262.gc` runner test was not attacked either.

```findings
- file: crates/swell/tests/determinism.rs
  line: 659
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'host_133 is red at k=400 in both modes and at k=385 to 450 in default mode (MemoryBudget in item 27 with 1000 pins); the base text is green at k=400, and the room of the two entries is not probed by corpus_setup.'
- file: crates/swell/tests/determinism.rs
  line: 1149
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The microtask checkpoint added to run_item makes its own safe point collect first, so the driver collect line of 1 of 27 older items in default mode and 26 of 27 in collect mode loses the garbage it used to report (item 19 default: 1257408 1255638 became 1255638 1255638).'
- file: crates/swell/tests/determinism.rs
  line: 1273
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Swapping two cells of a two-cell registry (b1 before b0) and handing the cleanup jobs in reverse slot order both leave host_133 green in both modes, because the held values a-late, b0 and b1 are checked for existence only and job numbers only against the hook order.'
- file: crates/swell/tests/determinism.rs
  line: 659
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'A Symbol target of WeakRef or of a registry cell that is always cleared even when live, and unregister answering true on an empty registry, leave host_133 green in both modes because both entries drop their Symbols and never call unregister on an empty registry.'
- file: crates/swell/tests/determinism.rs
  line: 638
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The comment says the first script spends about 60 steps per object and 150 besides, but the transcript reads 2239 steps at 50 objects in default mode and 223 at 2 objects in collect mode, not the 205 the unit estimated.'
```

---
format: aep.planning-md/3
id: review-result:adversary-slowroom-pass-3
kind: review-result
status: active
title: 'Adversary pass 3 on the unit slowroom, round 2: green, 120 cases, none failing, 4 findings, 1 planted order the tests missed'
relations:
- reviews: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
revision: 1
---
Adversary pass 3 on the unit slowroom, on impl/slowroom at 58f7a5af (round 2, before the correction 09f55386), 2026-11-30.
The adversary's own report follows as it was given.

Findings are ready. The tree is clean (`git status --short` shows nothing).

```
unit: slowroom2 (round 2 of slow-test262-keeps-room-under-its-bound-on-the-slower-runner)
verdict: green
cases: executed 120→120, red 0
origin: introduced 3, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave4/slowroom2/adversary-3 (logs, Taskfile.orig copy, failbin/cargo stub)
needs-coordinator: no
```

No attack broke the round. I added no case. The findings below are one gap in the order check, three stale texts and one missing floor on yardstick runs.

**Attack 1, the order.**
- In the lane's `cmds`, `build-test262-runner` comes after `gate-time-start` and `slow-runner`. The first `gate-time` call closes the part `slow-test262`, so the build is inside its clock.
- `slow-test262` builds nothing a second time. `taskfiles/test262.yml:119` runs `cargo build --locked --release -q -p swell-test262`. The lane runs the same call without `-q`. Neither sets `RUSTFLAGS`, the profile, the features or the target directory, so cargo finds the build fresh.
- Run alone (`task slow-test262`), the part still builds its runner at line 119.
- I ran `task slow` with a `cargo` stub that fails with 101. The log shows `build-test262-runner: cargo build failed, exit 101`, and the lane stops at that step, so the defer is never registered. No background build starts and no `slow-collect-stop` line is printed. Task's own exit code is 201, as for any lane failure. Nothing here is a finding.

**Attack 2, the self-test.**
- `slot --timeout 30m task gate-selftest` ended with `gate-selftest: 120 passed, 0 failed`.
- I planted each wrong order, ran only `tests/gate/slow-collect-builds-beside-the-lane-and-ends-with-it.sh` through `slot sh`, and put `Taskfile.yml` back each time. Results:
  - Build after `slow-collect-start`: case 3a FAIL ("task slow did not build the release runner of test262, without RUSTFLAGS, before the background builds").
  - Build missing: the same FAIL.
  - Build twice, before and after `slow-collect-start`: `ok`. The stub log had 2 `runner build` lines.
- The stub matches exactly `"$*" = "build --locked --release -p swell-test262"`. The `-q` call at `taskfiles/test262.yml:119` and the other `cargo build` calls fall to the old "only cargo nextest is planted" exit 2, as before. No call is mislogged.

**Attack 3, the yardstick.**
- The loop ends within about 1 s of the stop file (one-second steps).
- The reading is accepted with 1 run. `taskfiles/slow-yardstick.sh` fails only on zero runs, and `slow-yardstick-check` has no floor or spread check. At 12 s of sleep the build node's roughly 310 s count gives about 24 runs. Nothing breaks at 24, but nothing guards a lower count.
- The bound 1839.5 was read under the 4 s cadence (commit `fed97efe`). The round did not read it again at 12 s. I could not measure whether that moves the ratio.

**Attack 4, the digest.**
- The `taskfiles/test262.yml` diff is one summary line ("4 s" → "12 s"). No command, variable or list changed.
- `conformance/test262/expected.txt` is byte-identical to the base (no diff).
- `task test262-sources` prints `6bdeddbe…ac971c`, the committed digest. It only hashes, so no pool job was needed. The digest sources do not include `slow-yardstick.sh` or `Taskfile.yml`.

**Attack 5, the texts.**
- No gate script checks the length or wording of a `desc` or `summary`.
- The added lines hold no decision number, host name or person. The one long joined line is about 130 characters, and 14 other lines in `Taskfile.yml` are over 300.

**Findings**
1. Case 3a compares only the first `runner build` line with the first `build start` line. A second release build after `slow-collect-start` goes unseen (planted, exit 0). The second build is a fresh no-op, but the lane would then take cargo's directory lock against the background builds. Introduced; warning.
2. `AGENTS.md:1198` still says "one run, then 4 s of sleep". The round changed the sleep to 12 s and left this text. Introduced; warning.
3. The `desc` of `build-test262-runner` (`Taskfile.yml:1458`) says "before the clock". The lane now runs it inside the clock of `slow-test262`, as the summary says. Introduced; note.
4. The yardstick reading has no floor on the run count, and the round cut the cadence about threefold without reading the bound again. Origin: the missing floor is pre-existing; the lower count comes from this round. Note.

```findings
- file: tests/gate/slow-collect-builds-beside-the-lane-and-ends-with-it.sh
  line: 164
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Case 3a compares only the first runner build with the first background build, so a second release build placed after slow-collect-start passes (planted, exit 0, two runner build lines in the stub log); count the lines too.'
- file: AGENTS.md
  line: 1198
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'AGENTS.md still states the yardstick loop as one run then 4 s of sleep while taskfiles/slow-yardstick.sh now sleeps 12 s.'
- file: Taskfile.yml
  line: 1458
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The desc of build-test262-runner still says before the clock, while the lane now calls it inside the clock of slow-test262.'
- file: taskfiles/slow-yardstick.sh
  line: 43
  category: boundary
  severity: note
  verdict: NEEDS-CHANGE
  origin: pre-existing
  message: 'The reading is accepted with a single run (no floor on runs, no spread check) and the bound 1839.5 was read under the 4 s cadence, so the 12 s cadence with about 24 runs on the build node is unverified against it.'
```

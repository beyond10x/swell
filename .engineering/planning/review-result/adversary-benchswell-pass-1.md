---
format: aep.planning-md/3
id: review-result:adversary-benchswell-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit benchswell: every failure of the engine read as a refusal; a commit of two lines was accepted; a second run of the day kept the first run''s rows; an unquoted path; the image digest from another read than the copy; an older job''s record taken; corrected'
relations:
- reviews: story:swell-in-the-benchmarks
revision: 1
---
Adversary pass 1 on the unit benchswell of wave big-4, on impl/benchswell at 194845e9 (before the correction 6c6c902f), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: benchswell
verdict: red
cases: executed 19→27, red 6
origin: introduced 7, pre-existing 2, undecided 0
wrote-outside-worktree: <scratch>/wave4/benchswell/adversary-1/ (copies of my cases, item1.sh, mutate.sh, mutants.tsv, timing.sh, timing*.out, mut-*.out)
needs-coordinator: no
```

`git diff --stat` of tracked files is empty. `git status --short` shows only my 8 untracked `tests/gate/adversary-bench-*.sh`. Every mutant was put back after its run; the run printed "restored" for each.

**Findings**

1. **A crash, a timeout or a missing result becomes `refused` for `swell` and `swell-head`.** `bench/run.sh:501` sets `fail_status=refused` for every failure of those two engines. My planted binary gave `refused` for exit 0 with no `done` line, for a kill by signal 9 and for a run over the bound. The text "failed: exit -, signal 9, timed out 1" sits in the reason, but the status reads as the engine's choice. Case `adversary-bench-job-gives-an-engine-that-dies-no-refusal` is red at `bench-v8/Splay` (exit 0, no `done` line); the signal and timeout rows were not reached. The schema has no `failed` state, so the brief's "a failure is `failed`" is not what the code or schema do. Fix: `refused` only for the engine's own first-line refusal, `not-measured` otherwise. Reached by the documented `all` and `job` run of `swell-head` on any commit that panics, hangs or is killed. Introduced.

2. **A commit of two lines is accepted, and the "not a full commit id" branch has no self-test.** `run.sh:517` pipes the value to `grep -Eq '^[0-9a-f]{40}$'`, which matches per line. With a first line of 40 hex digits plus a second line, all 4 rows come out `measured`, with `version` "commit 01234567\nsecond l" and a `build.commit` that holds the newline. `adversary-bench-job-refuses-a-commit-of-two-lines` is red. No unit test covers 39 digits, 41 digits or upper case. Deleting the check (M10) or accepting upper case (M11) leaves all 19 unit tests green; my green case `adversary-bench-job-refuses-a-commit-that-is-not-40-hex-digits` kills both. A 40-digit commit with a trailing newline is accepted, because `$(...)` strips it. Introduced.

3. **A second `all` on the same UTC day silently reuses the first run's rows.** `run.sh:801` skips any job whose log already has `== rows end`, and the skip ignores `BENCH_SWELL_HEAD_BIN` and `BENCH_SWELL_HEAD_COMMIT`. A run without the variables (rows `not-measured`) followed by a corrected run on the same day assembles the old rows, and starts no job. The RUNBOOK does not mention it. `adversary-bench-all-runs-again-for-another-commit-the-same-day` is red: the second run issued only `prepare`. The skip logic is older; the unit's `swell-head` inputs are what make it reachable. Introduced.

4. **A binary path with a blank stops `all`.** `run.sh:790` and `:806` put `$with_engines` (`env BENCH_SWELL_HEAD_BIN=<path> ...`) unquoted. `env` takes the second word as the command and `prepare` dies with "env: 'bin/swell': No such file or directory". `all` ends with "prepare failed", not with `not-measured` rows. A `*` in the path would be globbed. `adversary-bench-all-gives-a-binary-path-with-a-space-to-its-jobs` is red. Introduced.

5. **`build.sh` checks the copy against a different read of the file than the one in the image digest.** The digest takes `sha256sum "$f"` at `build.sh:40`. The loop at `:75` reads again and `:78` checks the copy against that second read. A file rewritten between the two reads gives `image-<digest of A>` holding binary B. `adversary-bench-image-refuses-a-binary-that-changes-while-it-is-copied` is red. The cached image then makes a later run with A die with "the image's binary is not the file the run was given". Introduced.

6. **A job with no record of its own can take an older job's record, and its rows come out `loaded: false`.** `run.sh:803` sets `since=0`, and `wait_idle` leaves it at 0 when no read of the node's list succeeded. `neighbours_once` then picks the newest job with the same argv and `started_ms >= 0`, which is an earlier day's job. That job has `ended_ms > 0` and no neighbours, so the rows read as measured alone. `adversary-bench-all-does-not-take-an-old-record-for-the-job` is red: the `bench-v8` rows are `loaded: false` with no reason. It needs the node's list unreadable for the whole idle wait. Introduced.

7. **Mutant M1 survives all 19 unit tests.** Removing the `check` of the copy at `build.sh:78` fails none of them. My green case `adversary-bench-image-refuses-a-corrupt-copy` (a planted `cp` that corrupts the copy) kills it. Introduced.

8. **Note, pre-existing: `node_state` has no time bound.** `run.sh:664` calls `sh -c "$BENCH_NODE_STATE"` without a timeout, so a hung ssh blocks `all` past `IDLE_WAIT_S`. I did not run it.

9. **Note, partly introduced.** In both result files the `engines` array pins engines that have no rows in that file: `swell` 0.12.0 in the `swell-head` file, and all the other engines in both. The `commit` field of each file is the harness commit (`c4bd10de`), not the engine commit `edc4ae6c`. A refused geomean row has `runs: 5` and `values: []` (pre-existing, `run.sh:332` and `:349`). The report says 20 `bench-*.sh` self-tests; there are 19 `bench-*` files, plus `site-data-reads-a-bench-result-file`.

**Items with no defect found**
- **Item 1:**
  - Row counts: 13 measured and 15 refused for `swell`, and 28 measured for `swell-head`.
  - Every non-measured row has no values; every measured row has its samples; `loaded` is false on every row.
  - Recomputed figures match the report: bench-v8 geomean 275.4 ms (0.12.0) and 267.5 ms (head), are-we-fast-yet geomean 403.5 ms (head), empty-script start 1,463.5 and 1,483.0 µs, binary sizes 3,660,104 and 4,701,032 bytes.
  - `swell-head` rows carry commit `edc4ae6c…`, sha256 `68658979…fc9ffd3` and `release: false`.
  - `bench/schema/validate.jq` passes both files.
  - The `harness_digest` of each file equals the one recomputed from `baa31eea` and `c4bd10de`.
  - No row of another engine is in the second file.
- **Item 4:** Havlak has 2 iterations in `iterations.tsv`; all 5 samples were taken, so no row is `measured` from fewer samples. A benchmark over the 600 s process bound in the timed run becomes `refused` (see finding 1).
- **Item 5:** `wait_idle` gives the same result under a `de_DE.utf8` locale (checked with `awk`). A job whose record never arrives costs at most 6 polls and then `all` goes on, with the rows `unwatched`. A failed job makes `all` exit non-zero through `assemble` and keeps the other logs.
- **Item 7:** M2 to M9 are each killed by a named unit test, as listed under Commands.
- **Item 9:** the grep over the added lines gives no hit. The kernel string "amzn2023" and the CPU model are node type only.
- **Item 10:** the RUNBOOK commands and flags exist. The `swell-head` rows come out as promised; the same-day rerun (finding 3) is the exception.

**Cost (item 8, CPU seconds user+sys of each test)**
- The 19 `bench-*.sh` sum to 10.88 CPU s. The unit's new tests are at most 1.07 s (`bench-job-marks-swell-head-not-measured-without-its-binary`).
- The one over 1.5 s is `bench-schema-check-refuses-a-row-without-version-or-runs` at 2.42 s; it is not one of the unit's new files.
- My 8 cases sum to 1.81 CPU s.

**Cases added** (all in `<trees>/swell-impl-benchswell/tests/gate/`)
- Red (6):
  - `adversary-bench-job-gives-an-engine-that-dies-no-refusal.sh`
  - `adversary-bench-job-refuses-a-commit-of-two-lines.sh`
  - `adversary-bench-all-runs-again-for-another-commit-the-same-day.sh`
  - `adversary-bench-all-gives-a-binary-path-with-a-space-to-its-jobs.sh`
  - `adversary-bench-image-refuses-a-binary-that-changes-while-it-is-copied.sh`
  - `adversary-bench-all-does-not-take-an-old-record-for-the-job.sh`
- Green (2, they kill mutants):
  - `adversary-bench-job-refuses-a-commit-that-is-not-40-hex-digits.sh`
  - `adversary-bench-image-refuses-a-corrupt-copy.sh`

**Commands** (all as `slot --here …` while the node was full)
- Each case was run alone first. Result lines:
  - `FAIL a commit of two lines was taken: 4 ["measured","commit 01234567\nsecond l",…]`
  - `FAIL bench-v8/Splay: the engine ended without its result … ["refused","failed: exit 0, signal -, timed out 0: no output"]`
  - `FAIL second: … did not run again: … sh bench/run.sh prepare|`
  - `FAIL all failed … prepare failed`
  - `FAIL a row of a job with no record of its own … {"m":"bench-v8/empty-script","l":false,"r":null}`
  - `FAIL the image of the digest of sha256 c6dea35a… holds a binary of sha256 64b1e26f…`
  - The two green cases printed `ok`.
- `slot --here sh -c` runs of `timing.sh`, which ran the 19 unit tests and my cases one after the other. The last run gave `ok 21, RED 6`.
- `slot --here --timeout 30m sh mutate.sh 1 4`, `1 1`, `5 9` and `10 11`:

| Mutant | Result |
|---|---|
| M1 no check of the copy | survives all 19 unit tests; killed by my corrupt-copy case |
| M2 missing variable goes on | killed by `bench-job-marks-swell-head-not-measured-without-its-binary` |
| M3 reason text changed | killed by `bench-job-marks-swell-head-not-measured-without-its-binary` |
| M4 `refused` for every engine | killed by `bench-job-names-the-engine-error-of-a-failed-benchmark` |
| M5 `wait_idle` with `date` | killed by `bench-all-starts-a-job-after-the-wait-when-the-node-stays-busy` |
| M6 `assemble` adds placeholders | killed by `bench-assemble-takes-swell-head-rows-from-its-jobs` |
| M7 `BENCH_JOB_TOKENS` ignored | killed by `bench-all-runs-only-the-configurations-named` |
| M8 no re-read | killed by `bench-all-reads-the-node-again-when-the-record-of-a-job-is-late` |
| M9 `all` runs every configuration | killed by `bench-all-runs-only-the-configurations-named` |
| M10 commit check removed | survives all 19; killed by my 40-hex case |
| M11 upper case accepted | survives all 19; killed by my 40-hex case |

- I started one `slot` job before the build-node notice. It queued for the node, and I killed its client (PID 3189990) so the job was cancelled. Nothing ran on the node.

**Not attacked**
- Symlink, relative-path, directory and unreadable-file inputs for `BENCH_SWELL_HEAD_BIN` (read only: a directory gives `not-measured`, an unreadable file stops the build at `cp`).
- An empty binary, which needs the real `swell-bench-exec`.
- A leading `-` or a `*` in the path.
- A locale with a decimal comma beyond `awk`.
- A missing `/proc/uptime`.
- A hung `BENCH_NODE_STATE`.
- Any benchmark run, the node, and real image builds.

```findings
- file: bench/run.sh
  line: 501
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'Every failure of swell and swell-head (no done line at exit 0, a kill by signal, a run over the bound) is marked refused, which reads as the engine''s choice; case adversary-bench-job-gives-an-engine-that-dies-no-refusal is red at bench-v8/Splay.'
- file: bench/run.sh
  line: 517
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The commit check greps line by line, so a first line of 40 hex digits plus a second line is accepted and rows are measured with a build.commit that holds a newline (adversary-bench-job-refuses-a-commit-of-two-lines is red).'
- file: tests/gate/bench-job-marks-swell-head-not-measured-without-its-binary.sh
  line: 1
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'No unit test covers a commit that is not 40 hex digits: removing the check or accepting upper case leaves all 19 unit tests green (killed only by adversary-bench-job-refuses-a-commit-that-is-not-40-hex-digits).'
- file: bench/run.sh
  line: 801
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'A second all on the same UTC day keeps the logs of the first run whatever BENCH_SWELL_HEAD_BIN and BENCH_SWELL_HEAD_COMMIT now are, so a rerun with a corrected commit assembles the old rows and starts no job (adversary-bench-all-runs-again-for-another-commit-the-same-day is red); the RUNBOOK does not say so.'
- file: bench/run.sh
  line: 790
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The unquoted $with_engines splits BENCH_SWELL_HEAD_BIN at a blank (and globs a star), so all stops at prepare with an env error and not with a clear line naming the path (adversary-bench-all-gives-a-binary-path-with-a-space-to-its-jobs is red).'
- file: bench/image/build.sh
  line: 78
  category: concurrency
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The digest takes the sha256 at line 40 but the copy is checked against a second read at line 75, so a file changed between them lands under image-<digest of the first read> with another binary (adversary-bench-image-refuses-a-binary-that-changes-while-it-is-copied is red).'
- file: tests/gate/bench-image-copies-the-swell-head-binary-and-checks-its-sha.sh
  line: 1
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Removing the check of the copy at build.sh:78 fails none of the 19 unit tests because the test uses the real cp; adversary-bench-image-refuses-a-corrupt-copy kills it with a planted cp.'
- file: bench/run.sh
  line: 803
  category: concurrency
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'When the node list was unreadable at the idle check, since stays 0 and neighbours_once takes an older job with the same argv as the record of the job, so its rows come out loaded: false instead of unwatched (adversary-bench-all-does-not-take-an-old-record-for-the-job is red).'
- file: bench/run.sh
  line: 664
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: pre-existing
  message: 'node_state runs BENCH_NODE_STATE with no time bound, so a hung read blocks all past IDLE_WAIT_S; read only, no case written.'
- file: bench/run.sh
  line: 332
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'A refused or not-measured geomean row carries runs: N with values: [] and the result files pin engines (swell in the swell-head file, all others in both) that have no row in the file.'
```

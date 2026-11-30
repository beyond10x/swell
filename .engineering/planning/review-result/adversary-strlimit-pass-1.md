---
format: aep.planning-md/3
id: review-result:adversary-strlimit-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit strlimit: no case fails by the lower limit; a behaviour test was missing; corrected'
relations:
- reviews: story:string-length-limit-before-the-memory-budget
revision: 1
---
Adversary pass 1 on the unit strlimit of wave big-4, on impl/strlimit at 596620b7 (before the correction f896343d), 2026-11-29.
The adversary's own report follows as it was given.

Unit: strlimit. The change holds and I found no case that regresses. The one gap is a missing behaviour test, which I added.

```
unit: strlimit
verdict: green
cases: executed 1→5 in the unit's test filter, red 0 (the four cases I added pass on the head; one is a control that is meant to end in Budget)
origin: introduced 1, pre-existing 2, undecided 0
wrote-outside-worktree: <scratch>/wave4/strlimit/adversary-1/ (gen.sh, cmp.sh, grep1.sh to grep4.sh, adv-part.log, adv2.log)
needs-coordinator: no
```

**Finding 1: no behaviour test.** The unit's test compares two constants. It goes red if `string_length` is put back or `memory_bytes` is lowered. It stays green if the engine stops keeping the premise, for example a builder that charges more per unit. A script run through the runner's own table costs 0.18 s in a debug nextest run. It passes on the head. With the base table (`string_length` 2^30) the same script ends as `Budget`, in 0.30 s. I added the passing case and the controls (see "Cases I added"). Origin: introduced.

**Finding 2: nothing outside the part fails.**
- **Candidate search.** I grepped the pinned checkout for `repeat(`, `padStart`, `padEnd`, `join`, doubling loops, `fromCharCode.apply`, shifts and powers from 2^26 up, `2147483647` and similar. The largest legitimate Strings are:
  - the four `unicode-braced` and `unicode-class-braced` files, which build `"0".repeat(2^24)`, 16M units;
  - `JSON/parse-mega-huge-array.js`, 4M units;
  - `regress-610026.js`, 2^21 units, which ends in Budget on the base and is not in this unit's list (it belongs to another story).
  
  None needs more than 2^26 units.
- **My own run.** The part list holds none of them, so I ran 1,726 files in one job: `staging/sm/String`, `RegExp`, `JSON`, `regress`, `Symbol`, `built-ins/Array/prototype/join`, `built-ins/String` and `built-ins/JSON`. Against the base run it reads `after-runs 3415 regressed 0 gained 2 budget 2`.
- **What changed.** The two gained runs are `replace-math.js`. The two Budget runs are `regress-610026.js`, as above. Origin of any regression: none.

**Finding 3: the premise holds, with two limits.**
- **Arithmetic.** HOST-20 states `memory_bytes >= 8 x string_length` and the unit's table meets it exactly (2^29 = 8 x 2^26). Strings are flat, with no ropes. `StringBuilder` is a `Vec<u16>` charged at 2 bytes a unit. `append_units` throws the `RangeError` before it charges.
- **128 MiB is the worst case.** A String of 2^26 units costs 128 MiB only in the 16-bit form. Decision 5 stores Latin-1 Strings at 1 byte a unit, which is 64 MiB. The unit's comment reads as always 2 bytes a unit.
- **Runner-limit paths.** 24 of 27 cases, each building a String past 2^26 units, end in a `RangeError` under the runner's limits. They cover `+`, `concat`, `padEnd`/`padStart`, `repeat`, `join`, `replace`, template literals, `JSON.stringify`, `encodeURIComponent`, `toUpperCase` and `new Function`.
- **The three exceptions:**
  - `T.replaceAll("x", T)` ends in `Budget`: the match-position list of 2^26 entries is charged first. The base, with `string_length` at 2^30, ends in `Budget` there too. Pre-existing, note.
  - `new RegExp(T)` with `T` of 2^26 units ends in `Budget` from compiling the pattern. No `RangeError` is owed.
  - My `Array(2^26+1).join()` case expected an error wrongly: the result is exactly 2^26 units, which is allowed.
- **Four live Strings.** Holding four Strings of 2^26 units ends in `Budget` when the fourth is made. No `RangeError` is owed there.
- **The shell's default breaks the premise.** `crates/cli/src/args.rs` still has `string_length` 2^30 with `memory_bytes` 512 MiB, and the digest does not cover it. Pre-existing, outside this story.

**Finding 4: the digest.** `taskfiles/test262.yml` (`test262-sources`) lists `crates/<dir>/src/` of every crate the runner depends on, so `crates/test262/src/run.rs` is a source. The step `test262-check` (`Taskfile.yml:175-177`) therefore fails with "the sources digest ... differs from ... in `expected.digest`". `crates/test262/tests/run.rs` is not a source. No other gate step reads the digest, except the self-built digests in `tests/gate/*`. The coordinator's join regenerates the expected file. The slice 19 line in `expected.txt` will also change, since `replace-math.js` goes from Budget to Passed.

**Cases I added** (uncommitted)
- `crates/test262/tests/run.rs`: the helpers `adversary_doubling` and `adversary_tree`, and four tests:
  - `adversary_a_doubled_string_under_the_runner_limits_is_a_range_error` (0.18 s)
  - `adversary_the_ratio_scaled_down_still_ends_in_a_range_error` (0.05 s)
  - `adversary_control_the_old_ratio_scaled_down_ends_in_the_budget` (0.04 s)
  - `adversary_control_the_base_table_ends_in_the_budget` (0.30 s)
- `crates/test262/tests/fixtures/adversary_string_limit/test/language/budget/doubling.js`.

All of these are wall times inside a pool job on a busy host. They are far under 60 s, but I did not measure CPU seconds, so I have no 1.5 CPU s figure. I tried a three-Strings-live join case and dropped it: it took 52 s and passed, so it is neither a finding nor a keepable case.

The 28 release-mode cases I wrote to probe finding 3 live only in `.out/test262-adv2/` (untracked), generated by `adversary-1/gen.sh`.

**Commands**
- `sh docs/plan/slice-19/part.sh ... .out/test262-adv` gave `part: 1726 files`.
- `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count ...` on that part exited 0. Its slice 19 line reads `test262-slice 19 280 527 0 0 280 248 31 1`, with `test262-errors 0`.
- `sh adversary-1/cmp.sh <worktree> .out/test262-adv/runs.tsv` printed `after-runs 3415 regressed 0 gained 2 budget 2`.
- The same count command on the 27 probe cases exited 0; the outcomes are in finding 3.
- `cargo nextest run --locked -p swell-test262 -E 'test(adversary) | test(the_runner_limits_keep)'` gave `5 tests run: 5 passed, 87 skipped`.

**Not attacked**
- The full 44,809-case run.
- The module and Intl/Temporal directories.
- `escape`, which is undefined in this engine.
- CPU timing on the workstation.
- A mutant of `reserve_vec_within` or `finish_string`. Only the table values were varied, through the test's limits.

```findings
- file: crates/test262/tests/run.rs
  line: 241
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The unit test compares two constants and stays green if the engine stops keeping HOST-20''s premise; a script through run::LIMITS that doubles a String and must end in a RangeError (0.18 s in a debug test build, Budget on the base table) is missing, see the adversary_* cases.'
- file: crates/test262/src/run.rs
  line: 73
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The comment says a String of 2^26 units is 128 MiB, which is the 16-bit form only; Latin-1 Strings (decision 5) cost 64 MiB, and the builder charges 2 bytes a unit.'
- file: crates/swell/src/builtins/string/replace.rs
  line: 303
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'replaceAll with a 2^26-unit String and substitution of the same length ends in Terminated(MemoryBudget) from the match-position list before any RangeError, on the base as well.'
- file: crates/cli/src/args.rs
  line: 22
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: 'The shell crates/cli default keeps string_length 2^30 with memory_bytes 512 MiB, so HOST-20''s premise does not hold for it, and the digest does not cover it.'
- file: conformance/test262/expected.digest
  line: 1
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The gate step test262-check is red on this head for the digest alone, because crates/test262/src/run.rs is a source of expected.digest; the coordinator''s join regenerates it.'
```

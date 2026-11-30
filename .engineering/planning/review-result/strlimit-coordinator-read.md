---
format: aep.planning-md/3
id: review-result:strlimit-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit strlimit after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:string-length-limit-before-the-memory-budget
revision: 1
---
Coordinator's read of the unit `strlimit`
(`story:string-length-limit-before-the-memory-budget`, wave big-4, slice 19) after one
adversary pass and one correction, 2026-11-29. Verdict: ready to merge into the wave
branch.

What the unit is. The runner's limit of a String's length goes from 2^30 to 2^26 code
units, so that the memory budget of 512 MiB is 8 bytes per unit of the limit, the premise
of HOST-20: a String too long for the budget is a `RangeError`, and the run does not end
on the memory budget. Two commits on the base `db0886e9`, `596620b7` and the correction
`f896343d`: 3 files, 79 lines added and 4 removed (`crates/test262/src/run.rs`,
`crates/test262/tests/run.rs` and the fixture `string-limit`). The lane of `swell-test262`
goes from 87 to 90 tests. The part run of 403 files reads `passed 403 bound 403 B 402 F 1
R 0`: `staging/sm/String/replace-math.js` goes from `Budget` to `Passed`.

Pass 1 (on `596620b7`): green, with one finding the unit introduced and notes.

- The unit's test compared two constants and would stay green if the engine stopped
  keeping the premise. Corrected: two tests run a script that doubles a String through
  the runner's own functions, one under the runner's limits (printed as passed, the
  `RangeError` caught) and one control under the old limit (printed as `Budget`).
- The comment said a String of 2^26 units is 128 MiB; that is the 16-bit form. Corrected
  in one sentence.
- No case outside the part fails: the adversary searched the pinned checkout for cases
  that build a long String (the longest is 2^24 units) and ran 1,726 files of its own
  choice against the base run: 0 regressed, 2 gained.
- 24 of 27 scripts of the adversary that build a String past the limit end in a
  `RangeError`. `replaceAll` with a substitution of 2^26 units ends on the memory budget,
  on the base too: a backlog draft. A pattern of that length given to `new RegExp` ends on
  the memory budget; no `RangeError` is owed.
- The shell's default limits do not keep the ratio; older than the unit: a backlog draft.

Read by the coordinator on `f896343d`: the diff of both commits. Not run by the
coordinator: the gate and the full run. The digest of the expected file is stale on this
head because the runner's source changed; the join regenerates the expected file, where
the line of slice 19 gains one passing case.

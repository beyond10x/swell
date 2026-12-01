---
format: aep.planning-md/3
id: story:slow-wait-counts-its-bound-in-whole-seconds
kind: story
status: draft
title: The lane's wait for its builds ends at its bound and not a second before
summary: 'A self-test of the lane slow failed once in the gate on the build node: slow_wait counts its bound in whole seconds and ended about 3 s into a bound of 4 s. Backlog, from the gate of the join of order 2 of wave big-3.'
revision: 1
---
## Context

The gate's self-test `tests/gate/slow-collect-a-lane-reads-only-its-own-build.sh` failed once
on the build node on 2026-11-28, on the wave branch `wave/big-3` at `46286852`, in the gate
of the join of two units that write `crates/syntax/` and `crates/compiler/` only:

    slow-collect-a-lane-reads-only-its-own-build: FAIL slow-tests did not print the wait
    for opt1 and a line naming the build lib, the 4 s in sum, the seconds waited in sum and
    those for lib

and the planted lane's own output:

    slow-tests: the build opt1 that the lane started wrote no status within 4 s of waiting
    for the lane's builds in sum, 4 s waited, 4 s of them for the build opt1

`gate-selftest: 118 passed, 1 failed`; every other step of that gate passed. The gate before
it, on `a5388472`, read `gate-selftest: 119 passed, 0 failed`.

Read from the files the run left (case 4, "sum": `SLOW_COLLECT_WAIT=4`, a stub build `opt1`
that sleeps 3 s, a build `lib` that hangs):

- `opt1.start` was written at second 30.832, the stub's `Finished` line at 33.838 and
  `opt1.end` and `opt1.status` at 34.837: 4.005 s after the start for a build of 3 s. The
  loop of `slow-collect-start` (`Taskfile.yml`) polls its build with `sleep 1`, so it sees
  the end of a build up to 1 s late.
- `slow_wait` (`Taskfile.yml`, `SLOW_WAIT`) counts in whole seconds: `began=$(date +%s)` and
  `[ $(( $(date +%s) - began )) -lt "$left" ]`, with `sleep 1` between two reads. A wait
  that begins late in a second ends when the clock's whole second is 4 above the one it
  began in, which is as little as 3 s and a few hundredths after it began. The line it
  prints then says `4 s waited`.

Inferred, not measured: the case fails when the wait begins in the last hundredths of a
second and its three sleeps drift past the next whole second, which a loaded node makes more
likely. One failure is on hand; the rate is not measured.

The lane's own bound (`SLOW_COLLECT_WAIT` of the lane `slow`) is read by the same loop: a
wait there can end up to 1 s before its bound and report the bound as waited.

## Change

`slow_wait` measures its wait on the clock with fractions (`date +%s.%N`, as the self-tests
and `slow-collect-start` do) and ends at its bound and not before; the seconds it prints and
sums in `.out/slow-tests-waited` stay whole numbers. The poll of `slow-collect-start` and of
`slow_wait` is short enough that case 4 of the self-test holds with the room its numbers
name (a build of 3 s inside a bound of 4 s), or the case's numbers are set from the two
polls with the derivation in its comment.

## Acceptance

- The self-test, run 200 times in a row on the build node in one pool job that names its
  time, fails in none of them; the count and the longest run are in the story's evidence.
- A planted `slow_wait` that counts in whole seconds again fails a case of the self-test in
  at least one of 200 runs, or a case that pins the start of the wait to the end of a second
  fails it at once.
- `gate-selftest` passes with the count of the day and its time in the gate's test steps is
  no larger than before by more than 1 s.

## Out of scope

- The bounds of the lane `slow` and of its parts.
- The other self-tests of the lane.

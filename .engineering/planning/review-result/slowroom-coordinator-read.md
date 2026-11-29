---
format: aep.planning-md/3
id: review-result:slowroom-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit slowroom after two adversary passes: ready to merge'
relations:
- reviews: story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner
revision: 1
---
Coordinator's read of the unit `slowroom`
(`story:slow-test262-keeps-room-under-its-bound-on-the-slower-runner`, wave big-3) after
two adversary passes and two corrections, 2026-11-29. Verdict: ready to merge into the
wave branch. The story's acceptance is a reading on the forge, which the push makes.

Why the unit exists. The forge read the part `slow-test262` of the lane `slow` at 624.0
s against its bound of 600 on `286cc708` (run 46247667714, an AMD EPYC 7763 of 4 cores),
with every test passed. The order was to cut the part's run time, not to raise the
bound.

The branch `impl/slowroom`, base `4d04d8c5` on the wave branch, head `fed97efe`; against
`286cc708` 24 files, 3,456 lines added and 123 removed. Its commits:

- `c89a51a9`, part 1: the plain loop of the interpreter (`interp/plain.rs`: the
  instructions that touch only the frame's operand stack, local slots and index run in
  one borrow of the frame), one copy for a string concatenation, a fused greedy loop of
  `swell-regexp` over one class.
- `b9715254`, part 2, made in a second tree beside pass 1 and merged by `b65e7a30`: the
  two backtrack entries of a fused loop held in the room of one and charged as two; the
  plain loop entered only at a plain instruction that another follows; the store of an
  element into the room of an Array's dense storage in the plain loop.
- `d77dca8e`, `c2509d0e`, `c97568b7`, `43aab9f8`, `69f24f02`: correction 1 (the 15 cases
  of pass 1, the rulings, a first form of the local catch, a test of the interrupt). It
  was begun by one implementor and finished by a second that took the tree over after
  the first was stopped from outside.
- `0e04f3b4`, `fed97efe`: correction 2 (the 8 cases of pass 2, the local catch in its
  second form).

What it measured, on the build node. The whole test262 count with 4 workers, the base
runner and the head runner at the same time in one pool job: 1,479.2 CPU seconds against
963.8, a ratio of 0.652 (two earlier pairs 0.658 and 0.651); slice 05, the
property-escape cases, 1,077.3 s of summed run time against 522.8. The lane `slow` on the
last head: 381.3 s of 900, `slow-test262` 209.4 of 600. The run lines of test262 are
byte for byte the base's (85,556 lines) and `expected.txt` is unchanged: no result
moved. Inferred, not measured: 0.652 of the forge's 624.0 s is about 407 s, under the
story's 480.

Pass 1 (on `c89a51a9`): red, 15 cases added, none failing, 7 findings, all of the unit;
it found no input where a new path answers differently from the path before it. The
findings: the entry of the plain loop cost instructions it handed back; the unit's plain
test compared the dispatch with itself in the collect mode and ran 2.4 s there; five
planted defects passed the unit's tests (a push with no room for three instructions, a
due collection not read, a write to an uninitialized slot) and one guard, of a full
kept stack, could not be told from its absence.

Rulings of correction 1, as built: the cases join; each of the mutants fails a named
test; the guard stays and has its test (IsLessThan keeps a value on the kept stack); the
lib tests that compare the plain loop on and off are compiled only without
`collect-every-safe-point`, where the loop runs nothing, and one test asserts that; the
idle calls of the plain loop fell from 13,977 of 17,636 to 300 of 921 on a workload of
calls and property reads; an interrupt left set by a clock hook reached through a getter
is read by the plain store (a host function cannot leave it set).

Pass 2 (on `69f24f02`): red, 8 cases added, none failing, 5 findings, none of them a
wrong answer: the plain store, the entry by kind and the paired entries answer as the
dispatch and as the fused loop switched off at every step, grant and byte it tried
(frozen, sealed and fixed Arrays, accessors and indices on the prototypes, exotic
chains, keys, every fill of the storage). The findings: the safe point moved behind the
plain loop, which the unit had called equivalent, is not (a stretch can drop the last
reference to an object) and no test of the unit caught it; the local catch read its
count against a script run by the engine under test, so a planted slowdown of 20.4 %
moved its line down, from 1,376.8 to 992.6; near the bound the load decides; the planted
script of the check missed three mutants; a failing run of the fixed work passed as "not
read".

Rulings of correction 2, as built: the 8 cases join and the move of the safe point fails
three tests; the fixed work is `swell-test262 yardstick` (`crates/test262/src/yardstick.rs`,
integer mixing over a table of 1 MiB, nothing of an engine crate), the script and the
build of the CLI are gone from the part; a failing run fails the check; the planted
script holds seven mutants of the check.

The local catch, as it stands. `slow-yardstick slow-test262 <ratio> of 1839.5`: the
count's CPU seconds over the mean CPU seconds of one run of the fixed work beside it.
Five readings, each one pool job: `286cc708` with the subcommand read 1,913.1 at a low
load and 2,310.4 at a high one; the head 1,217.4 and 1,454.3; the head with the planted
slowdown 1,449.5 at a low load. The bound is the base's low reading scaled by 600 /
624.0. Both base readings are over it and both head readings under it. My reading of the
slowdown's line, which the unit left to me: it is 19.1 % over the head's low reading,
the pass measured the slowdown's real growth at 20.4 % in two counts at one load, and
the count's raw CPU seconds of the same two readings differ by 1.1 % only because their
loads differ; the line moved the right way by about the right amount. It is one reading,
and the ratio moves about 20 % between a low and a high load: the line errs to red under
load (at the high load it refuses code the forge would read above about 497 s), never to
green, and the task's summary says that a red line is read again at a lower load. That
precision is what a shared machine gives; I take it.

No third pass, by the wave's budget of two. What I read on `fed97efe` myself: the tree
is clean; `adversary` appears in none of the three test files; no line adds `unsafe`,
no manifest changed, no Python; `yardstick.rs` whole (no `use` of an engine crate); the
scan for private names over the diff against the main branch reads 0. The unit's runs on
that head: the filters 69 passed in the default mode and 8 with collections; the library
tests of `swell` 334 and 308; `swell-regexp` 80; `swell-test262` 87; fmt, clippy,
`test-main.sh check` and `forbid-unsafe-check` exit 0; `gate-selftest` 120 passed;
`task slow` exit 0 with `slow-yardstick slow-test262 1217.7 of 1839.5`. CPU seconds
alone, lowest of three: no test of the unit over 0.82 s. Not run by the unit on the last
head and mine at the merge: the stack lane (it exited 0 on `43aab9f8`; the commits after
it change tests and the runner only) and the gate.

Not done, and stated: no row of an Array of another realm in the plain store's cases
(the lib harness has one realm per agent).

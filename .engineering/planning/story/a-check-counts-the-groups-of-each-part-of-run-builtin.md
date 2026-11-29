---
format: aep.planning-md/3
id: story:a-check-counts-the-groups-of-each-part-of-run-builtin
kind: story
status: draft
title: A check of the gate counts the groups of each part of run_builtin
summary: The rule of at most nine groups of BuiltinId in a part of run_builtin is prose only; a tenth group in part d passed the gate. Backlog, found by the adversary of the BigInt constructor unit of wave big-3.
revision: 1
---
## Context

`Agent::run_builtin` (`crates/swell/src/object/builtin_function.rs`) picks one of several
parts (`run_builtin_part_a` and the ones after it, each `#[inline(never)]`) and makes one
call, so that a route through a builtin passes a small frame of dispatch. The rule that
keeps the frame of a part small is prose: the doc comment of `run_builtin` says that each
part holds the arms of at most nine groups of `BuiltinId`, and `AGENTS.md` says that a new
group goes into the last part while that part holds fewer than nine and into a new part
after that.

Nothing counts the groups. The compiler forces each part's `match` to name every variant
(no part has a `_` arm), and the lane of the stack profiles reads the stack a route needs,
but a tenth group in a part passes the gate:

- The unit of `story:bigint-constructor-and-prototype` of wave big-3 put the BigInt group
  into part d as its tenth group. The unit's tests and the partition test passed on that
  head.
- The unit's own doc comment then said "at most nine groups" and, five lines later, "Part
  d holds ten groups". The adversary of the unit found the contradiction; a correction
  moved the group to part e.
- The second pass of that adversary searched the tests, the tasks and the fixtures for a
  check of the count and found none.

The rule exists because a part that grows makes the frame of every builtin of that part
larger: adding two arms to the undivided `run_builtin` grew its frame from 1,360 to 1,424
bytes in the profile `stack-debug`, and a route through `toJSON` at depth 1,000 overflowed
the stack bound of a test (`AGENTS.md`, the paragraph on the stack lane).

## Change

A check of the gate reads `crates/swell/src/object/builtin_function.rs` and fails when a
part of `run_builtin` runs the arms of more than nine groups of `BuiltinId`, or when the
doc comment's count of a part differs from what the part holds. It prints one line with
the count of each part. A planted script holds the refusal with a tenth group planted
into a part.

## Acceptance

- With a tenth group planted into one part of `run_builtin`, the gate fails with a line
  that names the part and its count; on the head it prints the count of each part and
  passes.
- The check is a source scan in the gate's check steps, outside the clock of the test
  steps, and adds no test binary.
- The sentence of `AGENTS.md` on the parts of `run_builtin` names the check.

## Out of scope

- The size of a part's frame in bytes: the lane of the stack profiles reads the stack a
  route needs.
- A change of the number nine.

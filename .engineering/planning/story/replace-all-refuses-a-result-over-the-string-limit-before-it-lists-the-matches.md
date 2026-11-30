---
format: aep.planning-md/3
id: story:replace-all-refuses-a-result-over-the-string-limit-before-it-lists-the-matches
kind: story
status: draft
title: replaceAll refuses a result over the String limit before it lists the matches
summary: replaceAll with a long substitution ends on the memory budget from its list of match positions, where a RangeError of the String limit is owed. Older than wave big-4. Backlog.
revision: 1
---
## Context

Found by the adversary of `story:string-length-limit-before-the-memory-budget` (wave
big-4, slice 19) on 2026-11-29, on the unit's branch cut from the wave branch at
`db0886e9`.

- The runner's limit of a String's length is 2^26 code units with a memory budget of 512
  MiB, so that a String too long for the budget is refused with a `RangeError` (HOST-20).
  The adversary built 27 scripts that make a String past the limit; 24 end in a
  `RangeError`.
- `T.replaceAll("x", T)` with `T` of 2^26 units ends on the memory budget: the list of
  the match positions is charged before the length of the result is known
  (`crates/swell/src/builtins/string/replace.rs`). The same script ends on the memory
  budget on the base, with the old limit, so the defect is older than the unit.
- A pattern of 2^26 units given to `new RegExp` ends on the memory budget in the
  compile of the pattern. No `RangeError` is owed there; it is named here so that it is
  not found twice.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: `replaceAll` (and `replace` with
a global pattern, if it shares the list) computes the length of the result from the count
of the matches as it finds them and throws the `RangeError` of the String limit as soon
as the length passes the limit, before the list grows further.

## Acceptance

To be written when the story is planned. At least: a script under limits in the ratio of
the runner's (a memory budget of 8 bytes per unit of the String limit) whose `replaceAll`
would make a String past the limit ends in a `RangeError` the script catches, with the
agent alive; the test stays under 1.5 CPU seconds, by small limits in the same ratio.

---
format: aep.planning-md/3
id: review-result:recompile-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit recompile after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-regexp-compile
revision: 1
---
Coordinator's read of the unit `recompile` (`story:annexb-regexp-compile`, wave big-4,
slice 18) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. `RegExp.prototype.compile` of Annex B, with the two slots of the legacy
RegExp features that the story orders: [[Realm]] and [[LegacyFeaturesEnabled]] of
RegExpAlloc, kept in the record of a RegExp object. `compile` throws a `TypeError` for an
object of another realm or of a subclass, makes the new program before it touches the
object, then stores source, flags and program at once and moves the charged bytes by the
difference. Two commits on the base `c4a79e4a`: `cf164d0a` and `de4319e9` (the
correction). 6 files, 1241 added lines, 40 removed; 1048 of the added lines are tests.

Pass 1 (on `cf164d0a`): no wrong answer. 17 cases written, 1 red; two findings.

- A mutant that skips `set_owned`, the write of the record's owned bytes after the
  program is replaced, passed the unit's three tests: every test ended holding the program
  the object was made with. A RegExp compiled to a program of another size and then
  collected would credit the wrong amount (15,488 bytes in the pass's case).
- The record traced its [[Realm]]: a RegExp whose prototype chain is cut kept the realm
  it was made in alive (254,671 bytes in the pass's case). The trace is not needed:
  `compile` only compares the handle, and a handle carries the generation of its slot.
  Nothing in ordinary code reaches it; the pass rates it a note.

Attacked and not broken: the clause order of `compile` (the receiver, a RegExp pattern
with flags, `lastIndex` that is not writable); a refusal of the memory budget and of the
step budget at every limit near the need leaves the object as it was or fully compiled;
a loop of compiles keeps both byte readings to the byte; a budget near the base ends a
compile loop as a loop of `new RegExp` does.

Correction (`de4319e9`, 2 files: `object/regexp.rs` and the test file, 860 added lines, 6
removed): the cases of the pass are the unit's, renamed and cut to the weight bounds (one
repeat dropped; the strings of one case cut from 100,000 to 5,000 characters, since it
ran out of steps in the plain profile). The realm handle is no longer traced, with a new
test, `compile_on_a_regexp_of_a_collected_realm_throws_a_type_error`. Three mutants each
fail a named test: the skipped `set_owned`, the credit of the old program removed, and a
realm check that ignores the generation.

Results the unit reports on `de4319e9`: the filter `regexp_objects::` 39 passed in the
plain profile, in the lane's default mode and with a collection at every safe point; the
library filter 4 passed; `swell-test262` 87 passed; `cargo fmt` and clippy exit 0; the
part run reads `passed 24 bound 24 B 0 F 24 R 0`. The heaviest case reads 1.26 s wall in
the plain profile under load. The unit read wall times, no CPU seconds.

Not done by the unit: a second run of `task test-realm-sizes` after the correction (the
correction adds no place). Older tests it names red there at size 200, none its own and
none edited: `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge`
(default) and `builtins_bigint_json_and_number::json_stringify_at_the_memory_budget`
(collect).

Outside the story's writes: `Arena::set_owned` in `crates/swell/src/heap/arena.rs` (the
owned bytes of a slot had no writer).

Read by the coordinator on `de4319e9`: the reports and the diff stat. Not run by the
coordinator: the gate and the full run. For the merge: the realm gains one place; the
places file and the sizes line are regenerated on the merged tree. The text for the
engine document is the coordinator's to write.

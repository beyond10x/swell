---
format: aep.planning-md/3
id: review-result:htmldda-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit htmldda after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-html-dda
revision: 1
---
Coordinator's read of the unit `htmldda` (`story:annexb-html-dda`, wave big-4, slice 18)
after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge into the
wave branch.

What the unit is. The [[IsHTMLDDA]] internal slot (B.3.6, `#sec-IsHTMLDDA-internal-slot`)
as a flag of a host function: `Cx::new_html_dda_function` makes a host function as
`Cx::new_host_function` does (never a constructor) with the flag set; a host object made
by `new_host_object` never has it. `typeof` answers `"undefined"` for such an object,
ToBoolean `false`, and `==` with `null` or `undefined` `true` in both orders; every other
operation sees an ordinary function (`===`, `Object.is`, `??`, `?.`, a default parameter,
GetMethod). The runner gains `$262.IsHTMLDDA`. `a ?? b`, `a ??= b` and each `?.` no
longer compile to `== null`, which such an object satisfies. Four commits on the base
`c4a79e4a`, the wave branch merged in between: `19252c8b`, `d407d538` (the pass's cases),
`6a4326e2` (the merge) and `db186ebf` (the correction). Against the wave branch at the
merge: 24 files, 1305 added lines, 153 removed.

Pass 1 (on `19252c8b`): no case the code gets wrong; one cost, one mutant gap, one dead
arm, one note.

- Cost: the strict test of `??` and of each `?.` was 9 instructions where the base had 4.
  At 100,000 turns: `o ?? 0` 2.4M steps to 2.9M, `o?.a?.b` 3.1M to 3.9M, `o?.a?.b ?? 0`
  3.5M to 4.8M.
- Mutant gap: with either strict test of `??` or of `?.` removed, the unit's three swell
  tests passed and only the compiler's goldens went red.
- Dead arm: `is_html_dda` had an arm for a host object, which nothing can set.
- Note, not acted on: the heap read that ToBoolean of an Object gained adds no step, and
  its CPU cost could not be told from noise.

Correction (`db186ebf`): one instruction, `JumpIfNullish(t)` (`[v] -> [v]`, jumps when
`v` is `undefined` or `null`, reads no slot), at every site of the nullish test: `??`,
`??=`, and each `?.` through `chain_check`, the arm for a call of a call inside an open
chain included. Steps per turn after it: `o ?? 0` 22 (24 on the base), `o?.a?.b` 25
(31), `o?.a?.b ?? 0` 27 (35); a test pins the base's counts as ceilings. Six goldens
are regenerated, only the sequences of `??` and `?.` change. The dead arm is gone. The
pass's cases are the unit's (eight kept, one dropped as a repeat). Five mutants were
planted: the instruction testing `undefined` only, testing `null` only and reading the
slot each fail swell tests; one `?.` made 6 steps dearer fails the step test; one made 2
steps dearer fails only a golden, because it stays under the base's count.

Results the unit reports on `db186ebf`: the filter `host_objects:: | host_overrides:: |
language:: | package(swell-compiler) | package(swell-test262)` 283 passed in the default
mode, its swell part 126 passed with a collection at every safe point; `host_objects::`
31 passed in each mode after the last edit of a test; `cargo fmt` and clippy exit 0; the
slowest new test 0.46 s. The part run: `test262-slice 18 34 68 0 0 34 34 0 0`,
`passed 34 bound 34 B 10 F 24 R 0`. Two cases of `staging/sm` pass in both modes:
`expressions/nullish-coalescing.js` and `generators/yield-star-throw-htmldda.js`.

Read by the coordinator on `db186ebf`: the diff of `ops/testing.rs` (`is_html_dda`, the
arm of IsLooselyEqual), `interp/parameters.rs` and `interp/dispatch.rs` (the new
instruction), the stat of the diff against the wave branch, and the reports. Not run by
the coordinator: the gate and the full run. For the merge: a golden with `??` or `?.`
that a later unit adds is regenerated at its merge; the requirement lines HOST-115 and
HOST-320 and the texts of the design documents are the coordinator's.

---
format: aep.planning-md/3
id: review-result:glhoist-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit glhoist after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-global-code-hoisting
revision: 1
---
Coordinator's read of the unit `glhoist` (`story:annexb-global-code-hoisting`, wave big-4,
slice 18) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. B.3.2.2: a block function of a non-strict script gets a `var` binding
of the global environment in GlobalDeclarationInstantiation
(`Agent::global_block_functions` in `script.rs`), over `Code::annex_b` and the frame's
bits of the function-code unit. Commits on the base `95223f46` (the function-code unit
before its correction): `c41eca00` (the unit), `c4352c53` (the correction) and `e6388d08`
(the wave branch at `2b7e34e9` taken, with the eval-code unit on it).

Pass 1 (on `c41eca00`): 19 cases, none red; 14 mutants planted in `script.rs`.

- 2 failed a test of the unit, 1 failed only the unit's test262 part (a deletable
  binding).
- 11 passed both: the step of the function loop and of the `var` loop, the set not
  seeded from either list, `HasLexicalDeclaration` or `CanDeclareGlobalVar` not asked, a
  second binding of a name in the set, the bit set before the checks, the call placed
  after step 15, the charge of the set and its credit.

Attacked and not broken: the attributes, the values and the one binding for each name;
the order of the traps of a Proxy global against the draft; a throw at every trap call;
an interrupt from a trap; a script run from a trap or from a function; 50 names across
collections forced from traps; the charge on every exit; the steps of a script without a
block function, equal on base and head.

Correction (`c4352c53`). The pass's 19 cases are the unit's, in a file of their own
(`crates/swell/tests/block_functions_global.rs`), with one more: a script of 10,000
blocks ends at the step budget (2,500 with a collection at every safe point). The story
names 100,000; the parse of that many ends on the memory budget of the test before the
script runs. The growth of the set's table at the 113th name is one named constant
(`TABLE_GROWTH`, 128 buckets of 13 bytes). The three step pins of a script without a
block function (22, 25, 28) stay numbers. All 14 mutants fail a named test of the unit.

The merge of the wave branch (`e6388d08`): one conflict, in `block_functions.rs`, where
the eval-code unit had added 31 tests: the wave's file with the unit's two tests, its two
changed expectations and one import. The table test
`block_function_tables::script_eval_and_function_constructor_code_answer_as_before`
gains `"function"` for three script entries. The third read `"number"`: the script
redefines the value of a property that the instantiation made, the property stays
writable, and the store at the declaration takes, as the draft has it. No pin of either
unit moved.

Results the unit reports on `e6388d08`: the filter in the default mode, 277 passed; with
a collection at every safe point, 291 passed; the library filter 16 passed; `cargo fmt`
and clippy exit 0. The part run reads `test262-slice 18 153 153 0 0 153 153 0 0` and
`check.sh` `passed 153 bound 153 B 80 F 73 R 0`: the base run already passed 50 cases
more of the list than the story counted. Each of the 22 tests alone: at most 0.84 CPU
seconds in the default mode and 1.19 with a collection at every safe point.

Not done by the unit: the whole of `swell --test main` after the merge, `task
test-realm-sizes`, `task gate-selftest-check` and a full run of test262 (the last three
ordered not to run).

Read by the coordinator on `e6388d08`: the reports, the pass, the diff stat against the
wave head (5 files), the three moved entries against the draft. Not run by the
coordinator: the gate and the full run. With this merge the three stories of B.3.2 are on
the wave branch; the omission line of the section is the close's to change.

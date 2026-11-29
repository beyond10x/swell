---
format: aep.planning-md/3
id: review-result:importmeta-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit importmeta after two adversary passes: ready to merge'
relations:
- reviews: story:import-meta
revision: 1
---
Coordinator's read of the unit `importmeta` (`story:import-meta`, wave big-3, slice 11,
order 5) after two adversary passes and two corrections, 2026-11-29. Verdict: ready to
merge into the wave branch.

What the unit is. `import.meta` in module code: the instruction `ImportMeta` of the
compiler, its arm in the dispatch, and `crates/swell/src/module/import_meta.rs`, which makes
the object at the first evaluation in a module (a step, `host_get_import_meta_properties`,
the check of every returned handle, the properties defined, a step,
`host_finalize_import_meta`) and keeps it in the module record; and the lift of the parser's
hold `import.meta`.

The branch `impl/importmeta`, base `1c35ca30`, head `b660d544`, four commits; 18 files,
1,413 lines added and 47 removed; 164 lines added under `crates/swell/src`,
`module/import_meta.rs` 162 lines, `crates/swell/tests/import_meta.rs` 1,069 with 15 tests:

- `50b064e8`, the unit's work (14 files, 749 lines added and 32 removed; the story sized it
  at about 450).
- `fc2da164`, the expectations of `crates/syntax/tests/import_call.rs` and the doc sentences
  on the hold after its lift (3 files).
- `f18fbea4`, correction 1 (5 files, 597 lines added and 54 removed).
- `b660d544`, correction 2 (1 file, 113 lines added and 7 removed).

Before the passes, a ruling on the unit's first report, which was red by two tests of
`crates/syntax/tests/import_call.rs` that expected the hold the story lifts: that file
joined the unit's writes for the expectations of its own hold, with the doc sentences on
that hold in `crates/syntax/src/lib.rs` and `crates/syntax/src/parser/statement.rs`.

Pass 1 (on `fc2da164`): red, 9 cases, 1 failing, 3 findings. The failing case: an
interrupt set inside `host_finalize_import_meta` ended the run, and the object was kept, so
the next evaluation called no hook, where an interrupt set inside the properties hook kept
none. Two mutants passed the unit's tests: the check of a returned key (the unit's test of
HOST-224 held the value only) and the `running()` read after the finalize hook.

The coordinator's ruling, which correction 1 built: a termination inside either hook keeps
no object, whatever ends the run. `check_interrupt()` is read after `running()` after both
hooks, as the hook of the private names does, and after the properties hook before a
`Throw` is answered. Correction 1 also took the 9 cases, made the test of HOST-224 a loop
over a stale key, a stale value, a foreign key and a foreign value at each of three
positions, and added a test of a properties list that passes the memory budget (10,000
pairs; the charged bytes after a collection equal those before the evaluation). Its table
names 11 mutants, each failing a test by an assertion.

Pass 2 (on `f18fbea4`): red by one finding, no failing case; the 3 findings of pass 1
closed. The fold of correction 1 had dropped the budget that ends at the step before the
finalize hook with no property, so a mutant that charges that step after the call passed
all tests (HOST-211 has that rule for a clock hook). The adversary planted 7 mutants (3 of
the unit's table, among them the read of the interrupt after the properties hook, and 4 of
its own); 6 failed the tests the unit names. It also found the line the unit could not: on
a `Throw` with the read removed, the `catch` block runs five instructions until the step
charge of a property store reads the flag (`charge_steps`), which is why the unit's test
compares the steps of
both paths. On the head no script code runs after a hook that set the interrupt, on any of
the five paths it listed; the flag is cleared where it is read; the next entry calls both
hooks and keeps the object.

Correction 2 took the adversary's two cases
(`a_budget_at_the_step_before_the_finalize_hook_ends_before_it`,
`an_interrupt_an_agent_call_in_a_hook_consumed_ends_the_run`) and changed the test file
only.

No third pass: the budget of a unit is two. In its place the coordinator read the diff of
correction 2 whole and compared the two cases with the adversary's copies. Found: the first
case is taken line for line; the second keeps its one assertion and every expected value,
and its own host state and hooks are folded into the file's (`Meta`, `meta_agent`), with
the answer of the properties row set to `Nothing` where the adversary's hook answered an
empty list. The mutant of the finding, by the unit's log read by the coordinator: `34 tests
run: 33 passed, 1 failed`, the first of the two cases, `left: ("StepBudget", ["properties",
"finalize"])` against `right: ("StepBudget", ["properties"])`. No line of the library
changed after pass 2.

On the head (`b660d544`), by the unit's runs, in the default mode and with a collection at
every safe point: the filters `import_meta`, `hooks`, `modules`, `misuse` 135 passed in
both; clippy, the formatter and `test-main.sh check` exit 0; `test-stack-profiles` 7 passed
in release and in stack-debug. On `f18fbea4`, which differs by the test file only: `--lib`
298 and 294; the syntax, compiler and runner crates 276 passed; `host-requirements-check`:
`224 requirement(s), 224 line(s): 201 test, 23 pending, 0 omitted`; `host-surface-check`:
`54 change(s) since 0.12.0, each named`; the part run `test262-slice 11 6 6 0 0 6 6 0 0`
and `check.sh`: `passed 6 bound 6 B 1 F 5 R 0`. CPU seconds alone: the 17 tests of
correction 1 sum to 0.30 in the default mode and 0.86 with a collection at every safe
point, the highest the memory test at 0.18 and 0.30; the two of correction 2 read 0.02 and
0.06 at most. Sizes, held by a library test: `ImportMetaState` 16 bytes, `ModuleRecord` 208
(192 on the base), `Instruction` 12 as on the base.

Not done by any pass or by this read:

- The part run, `--lib`, the three other crates and the requirements check were not run
  again on `b660d544`; the wave's gate and its full run on the merged head run each.
- No mutant drops the memory charge of a property: that charge is older code of
  `create_data_property`.
- After HOST-224 the other agent is read `Alive`; no test uses it further.
- The String key shapes of the HOST-224 loop fault in `key_of` with or without the key
  check, so the key check is held by the Symbol case alone.
- `test-realm-sizes` and the timing of the fuzz parts were not run; the unit adds nothing
  to the realm and no operation to the fuzz.

What the unit leaves for others:

- `story:dynamic-import`: `Instruction::ImportMeta` is the last variant; a new instruction
  needs its line in `Instruction::target` of `crates/compiler/src/bytecode.rs`, which has no
  wildcard, and none in `disasm.rs`, whose match ends in one.
- `story:module-determinism-and-emulated-loading`: each of the two hook calls costs one
  step and each property one step; a second read in the same module calls no hook.
- `story:slice-11-conformance-close`: the line of `conformance/test262/later-parts.tsv`
  that names the message "import.meta is not supported before slice 11" is stale, the
  message is gone.
- The story's text sizes the change at about 450 lines and counts 5 tests; the section "As
  delivered" holds what is true.

---
format: aep.planning-md/3
id: review-result:modlink-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit modlink after two adversary passes: ready to merge'
relations:
- reviews: story:module-linking-and-evaluation
revision: 1
---
Coordinator's read of the unit `modlink` (`story:module-linking-and-evaluation`, wave big-3,
slice 11, order 4) after two adversary passes and two corrections, 2026-11-29. Verdict:
ready to merge into the wave branch.

What the unit is. Link() and Evaluate() of a source text module record: the module
environment with its import bindings (`crates/swell/src/module/link.rs`: InnerModuleLinking,
InitializeEnvironment, ResolveExport, GetExportedNames), the evaluation walk with its cycle
roots and the module body's frame (`module/evaluate.rs`), the slot kind of an import and its
readers, the entry points `link` and `evaluate_module` of the agent and of `Cx`, the two
reads `module_terminated` and `module_evaluation_error`, and the runner's module run to its
end (load, link, evaluate, the checkpoint, the judgement of the promise). A module with a
top-level `await`, a namespace import, `import.meta`, a JSON module and `import()` are the
stories of orders 5 and 6.

The branch `impl/modlink`, base `4f56200b`, head `a1dcf26e`, four commits; 57 files, 6,240
lines added and 139 removed; 1,879 lines added under `crates/swell/src`, `module/link.rs`
962 lines, `module/evaluate.rs` 465, `crates/swell/tests/modules.rs` 5,474:

- `d8ed0db9`, the unit's work (30 files, 2,607 lines added and 116 removed; the story sized
  it at about 1,800).
- `db45a743`, correction 1 (40 files, 2,519 lines added and 177 removed).
- `aaeece29`, correction 2 (7 files, 1,334 lines added and 74 removed).
- `a1dcf26e`, the coordinator's: HOST-74 and the paragraph "Module evaluation" of decision
  10 in `docs/design/host-interface.md`, the line of the table of the status errors, and
  item 6 of "Modules" in `docs/design/engine.md`, as the second ruling below has them.

Before the passes, a ruling on the unit's first report, which was red by one case of 122:
`test/language/module-code/instn-named-bndng-dflt-star.js` imports `x, * as ns`, which the
parser refuses until the namespace story lifts it. The scan had given the case to this
story by its directory. The case moved to the list of `story:module-namespace-objects` (this
story's list 121, that one 71); the bound of this unit stayed "every case of its list".

Pass 1 (on `d8ed0db9`): red, 21 cases, 2 failing, 13 findings, one a blocker. An evaluation
that a budget ended before its first module was marked kept the pending promise of
[[TopLevelCapability]] on a `Linked` module, and every later `evaluate_module` answered that
promise and ran no body (12 bytes of room through the agent, 6 steps left through `Cx`). 12
mutants passed the unit's tests: the check of HOST-44 for another module, [[DFSAncestorIndex]]
in both walks, each of the four step charges of linking, the step of a module visit of the
evaluation, the step of GetExportedNames, two wrong judgements of the runner, and the mark
through an import slot. Correction 1 dropped the capability on every way out that is not the
draft's, so that a terminated evaluation leaves each module in one of three states: `Linked`
with no promise kept, `Evaluating` with `module_terminated` set, or `Evaluated`. It took the
21 cases, added a sweep of the step budget through the agent and through `Cx` and a sweep of
the memory budget, tests of each step count by its number, moved [[DFSAncestorIndex]] off
the record into a list of each walk (`ModuleRecord` 200 to 192 bytes), and formatted its
files. Ruled by the coordinator there: the two reads of the design, which no story owned,
are built by this unit; the mark through an import slot stays, with a comment that names the
other path; the story's sentence on `eval("var x")` beside an import is wrong and the code
follows the draft.

Pass 2 (on `db45a743`): red, 16 cases and one library test, 2 failing, 8 findings, no
blocker; the 13 findings of pass 1 closed. With a stride of 1 on both paths (164 terminated
budgets through the agent, 198 through `Cx`) every terminated evaluation left the three
states, and at every room of the memory sweep the charged bytes after a collection were
those before the call. Its findings: an importer loaded after a termination could never be
linked and answered `ModuleStatus { found: Unlinked }` where HOST-74 said
`ModuleTerminated`; `link` of the top of a `Linked` chain of 100 cost 1 step before a
termination in the agent and 200 after; no test held the two step charges of the walk for a
marked module; `fuzz::host_3_` never reached the module reads; the `SyntaxError` of `link`
was of the module's realm where the promise of `evaluate_module` is of the current realm;
and three notes (a branch no test reaches yet, two arms the walk covered, an evaluation at
the re-entry bound).

The coordinator's ruling on the first two, which correction 2 built, and which takes back
part of a ruling of correction 1 (that one had `link` refuse a graph that reaches a marked
module): `ModuleTerminated` is the answer of `evaluate_module` alone. `link` makes no walk
for a marked module; `link` of a marked module answers `ModuleStatus { found: Evaluating }`
as for any module that is evaluating, and an importer of one links. `evaluate_module` checks
the handle, then `EvaluationInProgress`, then the status: `New`, `Unlinked` and `Linking`
answer `ModuleStatus`; a marked module answers `ModuleTerminated` with no walk; an
`Evaluated` module answers its promise with no walk, since every module below it ended its
evaluation; a `Linked` module is walked for a marked module only after a termination in the
agent, the walk enters `Linked` modules only and spends one step for each module and each
request (199 for a chain of 100). HOST-74 lost the words "or of a module importing it" and
says this; the changelog names it as changed.

Correction 2 also took the 16 cases and the library test of the sizes, gave the walk a test
of its steps by their number, made every sequence of `fuzz::host_3_` start with a module
that both agents and a `Cx` read (`op_first_module`, which draws nothing from the
generator), and makes the `SyntaxError` of `link` in the current realm.

No third pass: the budget of a unit is two. In its place the coordinator read the library
diff of correction 2 whole (338 lines: `host/agent.rs`, `host/mod.rs`, `module/evaluate.rs`,
`module/link.rs`, `module/mod.rs`) against the nine rulings, and the two entry points on the
head. Found: `Agent::link` and `Cx::link` call `linkable(status)` and no walk;
`reaches_terminated` answers false with no step unless a termination happened in the agent
and the module is `Linked`, and its loop passes every module whose status is not `Linked`
after the check of the mark; both forms of `evaluate_module` check in the order of the
ruling; the comments of the cycle-root branch and of the re-entry bound say what the rulings
ask. Nothing against a ruling. The mutants of correction 2 that fail a test by an assertion,
by the unit's runs: `reachstep`, `reachreq`, `reachevaluated` (the test of the walk's
steps), `evalterm` (10 tests), and a `panic!` in each of the six module reads (all 8 parts
of `fuzz::host_3_`).

On the head of correction 2 (`aaeece29`), by the unit's runs, in the default mode and with
a collection at every safe point: `modules::` 92 passed in both; `misuse | fuzz::host_3_ |
termination | budgets | eval` 60; `faults::` 3; `--lib` 298 and 294; the doc test `host_150`
passed; `swell-test262 --test main` 72 passed, `run::` 36; the part run `test262-slice 11
125 125 0 0 125 121 4 0` (the 4 are cases of later stories the list pulls in) and
`check.sh`: `passed 419 bound 419 B 298 F 121 R 0`; clippy, the formatter and `test-main.sh
check` exit 0; `host-requirements-check`: `224 requirement(s), 224 line(s): 198 test, 26
pending, 0 omitted`, 9 pending for slice 11; `test-stack-profiles` 7 passed in release and
in stack-debug. CPU seconds alone: every case of `modules::` under 0.15 in the default mode
but one at 0.820; with a collection at every safe point the highest are the sweep through
`Cx` 1.722, the case of two cycles 1.573 and the sweep through the agent 1.424, under the
bound of 2. Sizes, held by library tests: `ModuleRecord` 192 bytes (112 on the base),
`LinkState` 80; `SlotValue` 16, `Frame` 224 and `EnvironmentRecord` 168 as on the base.

Not done by any pass or by this read:

- Five checks of the unit ran before its last two edits (a change of the fuzz test alone
  and one comment) and were not run again on `aaeece29`: the part run, `check.sh`, the
  host-requirements check, the host-surface check and the CPU table of the cases of
  `modules::`. The wave's gate and its full run of test262 on the merged head run each of
  them but the CPU table.
- The eight parts of `fuzz::host_3_` read 0.910 to 1.165 CPU seconds alone in the default
  mode (the least of three rounds at a load of 32 on 32 cores; 0.761 to 1.193 before the
  correction), and one single reading of part 3 under that load was 1.572, over the bound
  of 1.5. The gate's CPU line on the merged head is the judge; `story:json-modules` adds
  operations to the same test and is told to time the parts before and after.
- The sweeps of the step budget take a budget every 7 steps; the run at every step was made
  once by the adversary on `db45a743` and is not in the gate. The comment of `SWEEP_STRIDE`
  asks the next change of `evaluate.rs` to repeat it by hand.
- The ScriptOrModule of a job queued by module code: no `import()` and no `import.meta`
  exist yet to read it. `story:dynamic-import` and `story:import-meta` are the first that
  can.
- The cycle-root branch of `module_evaluation_error` is reached by no test: a body that
  throws gives every module of the stack its own error. `story:top-level-await` reaches it
  (a cycle whose root a job rejects) and its brief asks for the test and a mutant.

What the unit leaves for others:

- `story:module-namespace-objects`: `Agent::resolve_export` answers `Binding { module, slot
  }`, `Namespace(handle)`, `Null` or `Ambiguous`; `Agent::exported_names` walks star exports
  last to first, so nothing but that story's sort may read its order; a namespace import
  faults in `initialize_environment` until that story writes it; a new link error goes
  through `link_error(message)`.
- `story:top-level-await`: [[HasTLA]] is read from the compiled `async_slot`, and `Some`
  faults today; the section "Which call runs" of `evaluate.rs` rests on the premise that no
  marked module lies below an `EvaluatingAsync` or `Evaluated` one, and a path that breaks
  it widens the walk; a way out that is not the draft's drops the capability.
- `story:json-modules`: the four methods of `SyntheticState` are stubs.
- A body entered past the re-entry bound leaves its module `Evaluated` with a `RangeError`
  for good, as the draft has it for a body that throws.
- No task of the gate runs the formatter's check; the unit's files are formatted. A backlog
  draft is the place for that gap.
- The story's text sizes the change at about 1,800 lines, counts 29 tests of `modules::`
  and says `eval("var x")` beside an import is a `SyntaxError`; the section "As delivered"
  holds what is true.

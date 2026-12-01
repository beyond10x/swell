---
format: aep.planning-md/3
id: review-result:esstarget-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit esstarget after two adversary passes: ready to merge, one part of the acceptance not met'
relations:
- reviews: story:ess-target-module-commands
revision: 1
---
Coordinator's read of the unit `esstarget` (`story:ess-target-module-commands`, wave big-3,
slice 11, order 6) after two adversary passes and two corrections, 2026-11-29. Verdict:
ready to merge into the wave branch, with one part of the story's acceptance not met and
named below.

What the unit is. The ESS conformance target (`conformance/ess/src/target.rs`) runs the
module commands of the model over the Rust interface: `ParseModule`,
`LoadRequestedModules`, `FinishLoadingImportedModule`, `LinkModule` and `EvaluateModule`,
and the two awaited steps `HostLoadImportedModule` and `AsyncModuleExecutionSettled`; a
third planted-defect test (a target whose link does nothing) is checked by the step
`conform-engine`, whose floor is 24 passed scenarios and whose maximum is 36 unsupported.

The branch `impl/esstarget`, base `11b6b0bc`, head `34fe3c43`, three commits; 4 files,
2,243 lines added and 181 removed, 30 unit tests of the target and 3 planted-defect tests:

- `62064344`, the unit's work (3 files, 1,418 lines added and 92 removed; 21 tests, 16 on
  the base).
- `9dc3f026`, correction 1 (2 files, 560 lines added and 90 removed; 29 tests).
- `34fe3c43`, correction 2 (1 file, 273 lines added and 7 removed; 36 tests).

Pass 1 (on `62064344`): red, 9 cases, 6 failing, 13 findings (8 of the unit, 5 older, one
of the older a limit of the model's toolchain), 3 mutants of the target passing the suite.
The failing cases: a failed finish on a faulted agent and a load awaited after a fault each
ended in an adapter error; a held module and a held load named with another agent answered
`no-module` and `no-load`; no request with an import attribute could load; the await of
the settle ran a script's queued promise job with no command.

The coordinator's rulings, which correction 1 built:

1. A finish on a faulted agent answers `faulted` before the target makes a thrown value.
2. A handle the scenario holds, named with another agent, is `unsupported` (HOST-153), as
   the target already answers a script of another agent (HOST-45). The story's sentence
   that sent it to `no-module` "as `no-script` is answered" did not hold against the code
   it pointed at; `no-module` and `no-load` stay for an id nobody holds.
3. `ConformanceHost` names `type` as a supported import attribute, so a JSON request
   reaches the hook, is awaited with its attributes, and its finish with a source text
   module reaches the refusal of HOST-64.
4. The load record keeps what the await needs: `ParseModule` gives each module its
   `module_id` as [[HostDefined]], the hook records the referrer's id, and the await makes
   no call into the agent.
5. The checkpoint the await of `AsyncModuleExecutionSettled` makes stays, as the story
   orders it: the authored scenario states no checkpoint before its await, and the unit
   edits no scenario. The target's documentation says what that checkpoint does beyond the
   model.
6. A rejected graph stays `unsupported`, with a reason that names HOST-58 and HOST-61.
7. The adversary's eight green cases join the unit.

Pass 2 (on `9dc3f026`): red, 6 new cases, 1 failing, 3 findings, 1 mutant passing the
unit's tests. All of pass 1's findings on the target were closed and no taken case was
weakened. The failing case: a load already finished, finished again on a faulted agent,
answered `no-load` where the model answers `faulted`. The mutant: the faulted check moved
before `no-load` failed no test of the unit. A note: a module of another agent named on a
faulted agent answered `unsupported` where the interface answers `Faulted` first
(HOST-48).

Correction 2 (`34fe3c43`), read by the coordinator in place of a third pass:

- The order of `FinishLoadingImportedModule` is now: a load id the scenario never held
  answers `no-load`; an unknown agent `no-agent`; a faulted agent `faulted`, for a held load
  and for one a finish took before (the scenario keeps the set of those, as the model keeps
  the row); then, on an agent that is alive, a load finished before answers `no-load`. The
  coordinator read it in the 40 library lines of `git diff 9dc3f026..34fe3c43`. The
  mutant that forgets the finished loads fails
  `a_finished_load_finished_again_on_a_faulted_agent_is_faulted`.
- The mutant of pass 2 (the faulted check before `no-load`) fails
  `an_unknown_load_on_a_faulted_agent_is_no_load`.
- The three module commands answer `faulted` on a faulted agent before they read whose
  module it is (HOST-48); the mutant that puts the check after the other-agent arm fails
  `a_module_of_another_agent_on_a_faulted_agent_is_faulted`. An id nobody holds still
  answers `no-module` when not forced.
- The six cases of pass 2 are taken under the unit's names; no `adversary` name is left
  in the file (`grep -c` prints 0).
- One pool job on the head: `task suite` exit 0 (`60 scenario(s) (10 authored), 41
  refusal(s)`), `conform-engine: 3 test binaries: 36 passed, 0 failed, 0 ignored`, the
  three `planted defect refused` lines, `60 scenarios: 24 passed, 0 failed, 0 error, 36
  unsupported`, the step's wall time 2,016 ms (1,802 on the base), clippy and the
  formatter exit 0. The test of the planted link alone read 1.036, 0.985 and 0.913 CPU
  seconds.

The acceptance. `task suite` and `task conform-engine` exit 0 with `60 scenarios: 24
passed, 0 failed, 0 error, 36 unsupported` (18 and 42 on the base), the three `planted
defect refused` lines and 36 tests; the floor and the maximum read 24 and 36; the
formatter and clippy exit 0; the branch changes four files (the story's three and the
crate documentation of `conformance/ess/src/lib.rs`, given by ruling). The six scenarios
that pass anew: `module-with-top-level-await`, the `no-module` case of each of
`LoadRequestedModules`, `LinkModule` and `EvaluateModule`, and `ParseModule` `no-agent` and
`no-realm`.

Not met, and why the unit merges all the same. The story asks that each of the seven
commands is executed and each of the four events is emitted by at least one passed
scenario. `HostLoadImportedModule`, `FinishLoadingImportedModule`, `ModuleLoadRequested`
and `ModuleLoadEnded` are in no step of the suite. For three of them no scenario can be
written with ess 0.97.4: synthesis writes no load step, and an authored awaited
`HostLoadImportedModule` is refused (ESS-AUTHOR-045, ESS-AUTHOR-019).
`FinishLoadingImportedModule` can be authored with the outcome `no-load` (the adversary's
probe validates and passes on the target), but a scenario file is outside the story's
writes and needs an admission. Unit tests of the target hold all four. The 27 synthesized
module scenarios that stay `unsupported` parse in a realm of another agent (HOST-31): the
model's `ParseModule` has no `foreign-realm` guard, and with the guard synthesis arranges
no `parsed` at all (ESS-SYNTH-003, the comment above the command in
`spec/domains/host.yaml`); the target's answer is right.

What the passes found outside the unit's writes is filed as one backlog draft,
`story:the-module-scenarios-hold-the-settle-and-the-finish`: the stated checkpoint before
the settle and a target that then makes none; a step that sees whether the module
settled (a target whose settle reads no status passes the scenario today); the empty
`events` list that checks nothing; the outcomes no passed scenario holds (`evaluated`,
`already-linked`, `already-loaded`, `loading`, `not-linked`, `threw`, `memory-budget`); the
authored `no-load` scenario; and the two limits of the toolchain.

Left as it is, by ruling: each planted-defect test runs the shipped suite twice (the
helper is older than the unit); the test of the planted link read 0.883 to 0.923 CPU
seconds alone for the unit and 1.110 to 1.293 for the adversary on a loaded node, under
the bound of 1.5. A module command on a faulted agent with the agent's own module answers
`faulted`, which the model gives only as a forced outcome; no scenario arranges it. A load
whose referrer is an `import()` call has no test: the parser refuses `import()` on this
base, and the unit of `story:dynamic-import` lifts that.

---
format: aep.planning-md/3
id: review-result:modrecords-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit modrecords after two adversary passes: ready to merge'
relations:
- reviews: story:module-records-loading-and-module-runs
revision: 1
---
Coordinator's read of the unit `modrecords` (`story:module-records-loading-and-module-runs`,
wave big-3, slice 11, order 3) after two adversary passes and two corrections, 2026-11-28.
Verdict: ready to merge into the wave branch.

What the unit is. The module record of the engine (`crates/swell/src/module/mod.rs`) with
its arena kind and trace, the ScriptOrModule component of two kinds in every place that held
a script's handle, the loading of a module graph on a work stack of the agent
(`module/loading.rs`: LoadRequestedModules, InnerModuleLoading, ContinueModuleLoading,
FinishLoadingImportedModule), the entry points of section 9 of the host interface with their
`Cx` and `HookCx` forms, the empty state types that the stories of orders 4 and 5 fill, and
the runner's module run with its loader. No module links or runs yet.

The branch `impl/modrecords`, base `2833261f`, head `bff56cba`, five commits; 71 files,
6,024 lines added and 227 removed; 2,060 lines added under `crates/swell/src`,
`module/loading.rs` 802 lines, `module/mod.rs` 501, `crates/swell/tests/modules.rs` 2,377:

- `98aeaa93`, the unit's work (40 files, 3,707 lines added and 200 removed; the story sized
  it at about 2,200).
- `2e22036d`, the counts of the runner's fixture tree in five files outside the story's
  writes, brought in by a ruling: the fixture `test/built-ins/Object/negative-parse.js` (flag
  `module`, a parse negative) passes now, so 14 tests that count that tree read one pass
  more.
- `9522c871`, correction 1 (5 files, 1,381 lines added and 81 removed).
- `4544e88d`, correction 2 (34 files, 1,127 lines added and 152 removed, 25 of the files a
  fixture tree of the runner).
- `bff56cba`, the coordinator's: HOST-59 as the loader now holds it, the paragraph of
  section 9 with the rejected form, and `module_ref` in the `Cx` block of section 4 of
  `docs/design/host-interface.md`.

Read by the coordinator: the unit's patch of the five fixture counts before the ruling; the
library diff of correction 2 whole (`loading.rs`, `host/agent.rs`, `host/mod.rs`,
`module/mod.rs`) and the test of HOST-59; the seven `#[expect]` attributes of the change
(three `clippy::result_large_err` and two `clippy::type_complexity` for signatures the
design states, one `clippy::disallowed_methods` on a reservation charged before it grows,
one `dead_code` on `LoadPayload::Dynamic` for `story:dynamic-import`; two more `dead_code`
on `ScriptOrModule::module()` and its variant `Module`, which the linking story deletes);
the six stub files of `module/`; the runner's judgement of a module case
(`crates/test262/src/run.rs`, `run_module` and `parse_judged`).

Pass 1 (on `2e22036d`): red, 11 cases, 4 failing, 8 findings, one a blocker. The graph's
promise was made and settled through calls, so a step budget could leave the modules
`Unlinked` with the promise pending, a finish at the re-entry bound faulted the agent, and
`load_requested_modules` threw at `reentry_depth` 0 against HOST-39; at the nesting bound
the hook calls came in another order; 5 of 8 mutants passed the unit's 13 tests (three
steps, two charges), and two more were held by the pass's cases only. Correction 1 made the
promise a promise object of the current realm's `%Promise.prototype%`, settled by
FulfillPromise and RejectPromise with no call; kept the finishes at the bound on a list in
their order; took the 11 cases; added sweeps of the step budget and of the memory budget
for a fulfilment and a rejection (after every terminated call the graph is whole or
untouched), tests of each charge and of the marks. Ruled by the coordinator: the draft's
two calls are `!` calls of functions no code but the loader reaches, so the direct form is
the draft's; the `#[expect]` attributes stay with their reasons.

Pass 2 (on `9522c871`): red, 8 cases, 1 failing, 6 findings, one a blocker; the 8 findings
of pass 1 closed. A host that keeps its requests and finishes all it holds inside one hook
call got the hook calls `a, b, x, y` and a graph left pending at `reentry_depth` 0 and 1,
and `a, b, x, y, z` and a loaded graph at 64: a continuation ran at once below the bound
and after the hook at it. Five notes: two mutants of the runner held by no test of the
unit, one part of the fuzz test over 1.5 s once in three runs by wall time on a loaded
node, a mutant that is probably equivalent, and what `Capability` leaves to
`story:dynamic-import`. The pass confirmed the sizes the unit reports, the realm of the
graph's promise, and that no sequence of host calls settles a graph twice.

The coordinator's decision on the blocker, which correction 2 built: a walk of the loader
never nests. A finish made by host code that a walk called (the hook, and what it runs)
leaves its continuation for that walk, at every depth; a finish with no walk below runs its
walk before it returns. Nothing of a load counts against `reentry_depth`, the Rust stack
does not grow with the graph (`docs/design/engine.md`, decision 3, "Modules", item 1), and
the same host gets the same hook calls at every `reentry_depth`. HOST-59 lost the words
"before the hook returns" and says this. What differs from the draft's recursion: a host
that finishes several requests in one hook call, or reads the graph after its finish in the
same call, sees the hook calls and the effects of those finishes after its call returns.
Correction 2 also took the 8 cases (the case of the pass's blocker with the value the
decision gives at depths 0, 1 and 64), gave the runner a fixture tree of 15 module cases
and a test of a specifier that leaves the case's directory, changed the parse-negative
fixture to an error of the module grammar only (`var await;`), and gave the module
operations a smaller share of the fuzz test's rolls.

No third pass: the budget of a unit is two. In its place the coordinator read the library
diff of correction 2 whole (81 lines of `loading.rs`: `may_nest` is `!self.walking`, the
flag is set and put back in `walk_from` alone, which the two entries of a walk call) and
the four mutants the unit planted in it, each failing a test by an assertion: a finish
under a walk that nests, `take_left` reversed, `take_left` after a module's last request,
the flag not put back after a termination.

What pass 2 did not reach, done by the coordinator: 12 of the story's 193 cases parsed by
`swell_syntax::parse_module` in a probe (not committed), among them three with
`import.meta`, three with a top-level `await` and one with `import()`, which are held
constructs: each answers one error of the kind `Grammar` on the line of the construct the
case aims at. `parse_judged` passes a negative case on the kind `Grammar` alone, so a
refusal of a held construct or the nesting limit cannot pass one.

On the head of correction 2 (`4544e88d`), by the unit's runs, in the default mode and with
a collection at every safe point: `modules::` 37 passed in both; `misuse::` 9; `fuzz::host_3_
| collect:: | scripts:: | budgets::` 52; `faults::` 2; `--lib` 295 and 291; the doc test
`host_62` 1; `swell-test262 --test main` 68 passed, `run::` 32; the part run `test262-slice
11 205 205 0 0 205 193 12 0` and `check.sh`: `passed 1178 bound 1178 B 985 F 193 R 0`;
clippy, the formatter and `test-main.sh check` exit 0; `host-requirements-check`: `224
requirement(s), 224 line(s): 187 test, 37 pending, 0 omitted`, 20 pending for slice 11;
`test-stack-profiles` 7 passed in release and in stack-debug. CPU seconds alone: the longest
new test of `modules::` 0.189 in the default mode and 0.235 with a collection at every safe
point; the eight parts of `fuzz::host_3_` 0.66 to 1.08 in the default mode over three runs
each. Sizes, held by a library test: `Frame` 224, `EcmascriptFunction` 96, `SlotNames` 32,
`EnvironmentRecord` 168, `ObjectRecord` 208, a job entry 160 (each as on the base),
`ScriptOrModule` and its `Option` 12, `ModuleRecord` 112, `FinishError` 168.

The mutants of both passes and of both corrections that fail a test by an assertion: M1 to
M4 and M6 to M14, R5a, R5b, the four of correction 2, MH, MF, ML, MR1, MR2, N1, N3, P1, P2;
M5 (the mark of [[LoadedModules]]) in the mode with a collection at every safe point only,
which the gate runs.

Not done by any pass or by this read: a build of the base for the sizes and for the times
of the fuzz parts (the sizes "as on the base" rest on the unit's probe and on the type's
size, 12 bytes for either kind of handle); the unit wrote its code before its tests, so the
mutants are the proof that each test can fail.

What the unit leaves for others:

- `Agent::scoped_scripts` and `Agent::scoped_modules` grow by one uncharged handle for each
  parse inside an outermost entry; the first was there before the unit. A backlog draft
  holds it.
- `load_requested` starts a walk and is reached today only where no walk runs.
  `story:dynamic-import` reaches it from ContinueDynamicImport, also under a walk (an
  `import()` in code a load hook runs): it leaves the load to that walk or shows that the
  case cannot stand. Its promise is settled through `Capability { promise }`: a rejection
  by RejectPromise, a namespace through the steps of a promise resolve function, since a
  namespace can export `then`.
- The linking story deletes the two `dead_code` expects on `ScriptOrModule::module()` and
  the variant `Module`, replaces the runner's line `a module run is not linked before
  story:module-linking-and-evaluation`, and moves HOST-157.
- The story's text names the test of HOST-59 by its first name and sizes the change at
  about 2,200 lines; the section "As delivered" holds what is true.

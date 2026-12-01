---
format: aep.planning-md/3
id: story:module-linking-and-evaluation
kind: story
status: implemented
title: link and evaluate_module of a graph without top-level await; the runner judges resolution and runtime negatives of module runs
summary: InnerModuleLinking, ResolveExport, GetExportedNames, InitializeEnvironment and synchronous evaluation on explicit work stacks; the import slot kind of the environment, read through by slot and by name; the runner links, evaluates and judges; HOST-38, 40, 42-44, 74, 75, 97, 98, 150, 157. Order 4; 122 cases.
relations:
- decomposes: epic:slice-11-modules
- depends_on: story:module-records-loading-and-module-runs
- depends_on: story:modules-design-text
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: crates/swell/src/compile_fail.rs
- confidence: cited
  path: crates/swell/src/dynamic_code.rs
- confidence: cited
  path: crates/swell/src/env/global.rs
- confidence: cited
  path: crates/swell/src/env/mod.rs
- confidence: cited
  path: crates/swell/src/host/agent.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
- confidence: cited
  path: crates/swell/src/interp/class.rs
- confidence: cited
  path: crates/swell/src/interp/dispatch.rs
- confidence: cited
  path: crates/swell/src/interp/frame.rs
- confidence: cited
  path: crates/swell/src/interp/lexical.rs
- confidence: cited
  path: crates/swell/src/interp/parameters.rs
- confidence: cited
  path: crates/swell/src/interp/private.rs
- confidence: inferred
  path: crates/swell/src/module/evaluate.rs
- confidence: inferred
  path: crates/swell/src/module/json.rs
- confidence: inferred
  path: crates/swell/src/module/link.rs
- confidence: inferred
  path: crates/swell/src/module/mod.rs
- confidence: cited
  path: crates/swell/tests/faults.rs
- confidence: cited
  path: crates/swell/tests/fuzz.rs
- confidence: cited
  path: crates/swell/tests/misuse.rs
- confidence: inferred
  path: crates/swell/tests/modules.rs
- confidence: cited
  path: crates/test262/src/run.rs
- confidence: inferred
  path: crates/test262/tests/fixtures/modules-link
- confidence: cited
  path: crates/test262/tests/run.rs
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:07Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:07Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-28T23:50:13Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":1,"review_outcome":3,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 11 brings modules (`epic:slice-11-modules`; `docs/design/engine.md`, section 12, item 11). This story links and evaluates a module graph whose modules have no top-level `await`: `Agent::link` and `Agent::evaluate_module` of `docs/design/host-interface.md` section 9, and the runner's module run to its end. It builds on the records, loading, the ScriptOrModule component of two kinds and the runner's loader of `story:module-records-loading-and-module-runs`, after which a module case that is not a parse negative ends failed with the cause `a module run is not linked before story:module-linking-and-evaluation`.

The count. 122 cases (122 runs, every one a module run) are this story's (`docs/plan/slice-11/story-module-linking-and-evaluation.cases.txt`): 89 that link and run, 29 whose `negative` is a `resolution` `SyntaxError` (an import of a name the target does not export, an ambiguous star export, a cycle of indirect exports: `#sec-resolveexport`, `#sec-source-text-module-record-initialize-environment` step 7), and 4 with a `runtime` negative (`Test262Error` 2, `TypeError` 1, `ReferenceError` 1: an import binding read before its initialization). Every one fails on the base on "a module run is not made before slice 11". The cases with a namespace import, top-level `await`, `import.meta`, a JSON module or `import()` are the lists of orders 5 and 6.

How a name reaches its binding today, and why an import slot must read through (decided): the compiler resolves a name it can see to a slot (`GetLocal`, `GetEnv { hops, slot }`, `crates/compiler/src/bytecode.rs` lines 116 and 120, and their checked and set forms), but code compiled for a direct `eval` looks up by name at run time every name the eval code does not bind (`crates/compiler/src/resolve.rs` lines 48 and 49: "in eval code, a reference that the eval code does not bind is looked up by name"), through `Agent::resolve_name` (`crates/swell/src/env/mod.rs` line 640) and the slot names of each record (`SlotNames::find`, line 117); so an import binding cannot be a copy made at InitializeEnvironment: every read, by slot or by name, follows the import slot to the target module's binding at the time of the read.

Design it follows: `host-interface.md` section 9 (`link`, `evaluate_module`), decision 10 (a termination of linking leaves the graph `Unlinked`, HOST-75; of evaluation leaves each evaluating module at `Evaluating` with `module_terminated`, HOST-74; a broken invariant inside `parse_module` or `link`, HOST-157), decision 13 (`module_status`), decision 1 (`HookCx` has no call that evaluates a module, HOST-150); ECMA-262 16.2.1.6 (`#sec-moduledeclarationlinking`, `#sec-InnerModuleLinking`, `#sec-moduleevaluation`, `#sec-innermoduleevaluation`, `#sec-resolveexport`, `#sec-getexportednames`, `#sec-source-text-module-record-initialize-environment`, `#sec-source-text-module-record-execute-module`, `#sec-module-environment-records`); `engine.md` decision 11, "`negative`" (`resolution`: "module loading or linking must fail with it"); and the paragraphs `**Modules.**` and `**Module records.**` of `engine.md` (`story:modules-design-text`): the explicit work stacks and the charge of each walk, the module body's own frame, the import slot kind.

## What later stories reuse

Link and evaluation over `LinkState` (`crates/swell/src/module/link.rs`); ResolveExport and GetExportedNames, which `story:module-namespace-objects` calls and `story:json-modules` answers for the synthetic kind; InnerModuleEvaluation (`crates/swell/src/module/evaluate.rs`) with the async part left at its sync values ([[HasTLA]] false, read from the code's `async_slot`, `None` until `story:top-level-await`; [[AsyncEvaluationOrder]] unset, read from the `AsyncState` the records story made empty), which `story:top-level-await` completes; the module body's frame, whose ScriptOrModule component is the module; the import slot kind; the runner's judgement of `resolution` and `runtime` for a module run, which every later story's cases use.

## Domain relations

- Module → its environment: one to one, owned, made by InitializeEnvironment at `link` and kept for the module's life — inferable (inferred from ECMA-262 `#sec-source-text-module-record-initialize-environment` and `#sec-cyclic-module-records`, field [[Environment]]; no ess/1 document declares it: `swell.host.Module` in `spec/domains/host.yaml` holds no environment).
- Module → [[CycleRoot]]: many to one, a module of the same strongly connected component, set at evaluation — inferable (inferred from `#sec-innermoduleevaluation` step 16; no ess/1 document declares it).
- Module status: the lifecycle `New` → `Unlinked` → `Linked` → `Evaluated` of `swell.host.Module` (`spec/domains/host.yaml`, transitions `load`, `link`, `evaluate`); the states `linking` and `evaluating` are `UNMAPPED` there (line 237: they hold only inside one call), and the engine's `ModuleStatus` (`crates/swell/src/host/outcome.rs` line 84) has them.

## Change

Failing tests first: the tests below and the runner's fixture cases are written before the code and fail on the base.

- `crates/swell/src/module/link.rs` (the file the records story created, with `LinkState` empty): `LinkState` gets its fields (the environment, [[DFSIndex]], [[DFSAncestorIndex]], [[CycleRoot]], [[EvaluationError]], [[TopLevelCapability]], `module_terminated`) and their trace; `link` (InnerModuleLinking over an explicit work stack, Tarjan's indices, one step per module visited, charged before; on a throw every module of the stack goes back to `Unlinked`), ResolveExport (its resolveSet and the star-export search, `ambiguous` and `null` as the draft has them, one step per (module, name) pair visited), GetExportedNames (its exportStarSet, one step per module visited), both written for the source-text kind; for a record whose `synthetic` is set, ResolveExport, GetExportedNames, the link step and the evaluation step each call a method of `SyntheticState` that this story adds to `crates/swell/src/module/json.rs` (`exported_names`, `resolve_export`, `link`, `evaluate`), answering as a synthetic module with no export does (no name; `null`; nothing to do), so that `story:json-modules` fills `json.rs` and writes no line of `link.rs` or `evaluate.rs`; and InitializeEnvironment (the module environment of the layout `story:module-code-compiles` gives, each import slot set to the binding ResolveExport answered, a `SyntaxError` for an import that resolves to `null` or `ambiguous`, the functions instantiated with the module as their ScriptOrModule component, the lexical bindings uninitialized; the environment charged to the memory budget).
- `crates/swell/src/module/evaluate.rs` (new): `evaluate_module` (InnerModuleEvaluation over an explicit work stack; ExecuteModule runs the body as the entry of a frame of its own whose ScriptOrModule component is the module, `this` undefined, the realm the module's; [[EvaluationError]] kept and answered again to every later evaluation; the promise of the top-level capability made with `Cx::new_promise_capability`, kept in the cycle root's [[TopLevelCapability]] of `LinkState` (`#sec-moduleevaluation`, steps 4 to 6), and settled before the call returns; a later `evaluate_module` of a module whose graph is evaluated answers that stored promise, the same object, not a new one; `story:top-level-await` reads the field and does not move it). Its `mod` line in `module/mod.rs`.
- The import slot kind (this story owns it): `crates/swell/src/env/mod.rs`, `SlotKind` (line 101) gets `Import`, the slots of `EnvironmentRecord` (line 269) hold for an import slot the target environment and slot (a variant of `SlotValue`, `crates/swell/src/interp/frame.rs` line 88, with its trace), and one function of `env/mod.rs` reads and writes a slot of a declarative record following an import slot to its target, an uninitialized target a `ReferenceError` (`#sec-module-environment-records-getbindingvalue-n-s`), a write a `TypeError` (an import binding is immutable); the readers go through it: `get_env` and its checked and set forms (`crates/swell/src/interp/dispatch.rs` lines 426 and 596 and the functions from line 771), `crates/swell/src/interp/lexical.rs` line 210, and the GetBindingValue and SetMutableBinding of a name found by `resolve_name` (`env/mod.rs` line 640). These hunks of `env/mod.rs` do not touch the three hunks of `SlotNames.script` the records story wrote. The new kind and the new variant break every match of the two types that has no wildcard, each listed here with the arm it gets (found on the base by `grep -rn 'SlotKind::' crates/swell/src` and `grep -rn 'SlotValue::PrivateName' crates/swell/src`, the last arm of every such match): `SlotKind`: `env/mod.rs` lines 174 to 180 (the kind of a slot from its `SlotName`, where a slot the layout marks as an import gets `Import`), 763 to 766 (`set_declarative_binding`: an import binding is immutable, the arm of `Const`) and 853 to 866 (SetMutableBinding of a name `resolve_name` found: an import binding a `TypeError`, `#sec-module-environment-records`), and `crates/swell/src/dynamic_code.rs` lines 853 to 863 (direct `eval`'s check of a var name against the bindings around it: an import binding is lexical, a `SyntaxError` for a `var` of its name, as `Let` and `Const` are); `SlotValue`: `interp/frame.rs` lines 97 to 107 (`value`, `None` for an import slot; the trace marks the target environment), `interp/dispatch.rs` line 752, `interp/lexical.rs` lines 170, 197, 217, 229, 241 and 255, `env/mod.rs` lines 470, 818 and 859, `env/global.rs` line 262, `interp/class.rs` lines 519, 545 and 566, `interp/private.rs` line 76 and `interp/parameters.rs` line 32: in each of these an import slot answers as the slot it points to does through the one function above, or, where no import slot can stand (a slot of a function's frame, of a class scope or of a private record, of the global record), an engine fault in the arm of `PrivateName` beside it. `interp/class.rs`, `interp/parameters.rs` and `dynamic_code.rs` are files the records story wrote; their hunks there (lines 149 and 311, 98, 613) are apart from these.
- Entry points (`crates/swell/src/host/agent.rs`, after `module_status`; the `Cx` forms in `crates/swell/src/host/mod.rs`): `link(&mut self, module) -> Result<Outcome<()>, HostError>` (`Err(ModuleStatus { found })` for `New`, HOST-42) and `evaluate_module(&mut self, module) -> Result<Outcome<Root>, HostError>` (`Err(ModuleStatus { found })` for `New` and `Unlinked`, HOST-43; `Err(EvaluationInProgress)` from a host function called by module code during an evaluation, HOST-44; `Err(ModuleTerminated)` for a graph a termination left, HOST-74). `HookCx` gets neither (HOST-150, a `compile_fail` test). `FaultPoint` (`agent.rs` line 252) gets `Link` after the `ParseModule` of the records story, and the injected fault ends `link` with `Terminated(EngineFault)` (HOST-157, whose line moves here); the match without a wildcard of `host_71_injected_fault_at_each_call_faults_the_agent` (`crates/swell/tests/faults.rs` line 122 on the base) gets the arm of `Link` and the point its list.
- `swell-test262`: `crates/test262/src/run.rs`, the module run after loading (the line `a module run is not linked before story:module-linking-and-evaluation` of `story:module-records-loading-and-module-runs` goes): a rejected load or a `Throw` of `link` is judged against a `negative` of phase `resolution` (`Negative::Resolution`, line 308 on the base, by `parse_kind` of the thrown value, line 421), and fails a run without one; then `evaluate_module`, a microtask checkpoint, and the promise: `Fulfilled` passes a case without a `negative`, `Rejected` is judged as a `runtime` negative is for a script (`describe`, line 657) and fails one without; a module case with the flag `async` is judged by what `print` received after the checkpoint (`judge_async`, line 607). A fixture tree of this story's own, `crates/test262/tests/fixtures/modules-link/` (new; `harness/assert.js`, `harness/sta.js`), with 3 cases under `test/language/module-code/`: `links.js` (imports `x` from `./links_FIXTURE.js`, which exports it; passes), `unresolvable.js` (`negative` `resolution` `SyntaxError`, imports a name the fixture does not export; passes), `throws.js` (`negative` `runtime` `Test262Error`, body `throw new Test262Error()`; passes). 2 new tests in `crates/test262/tests/run.rs`: `a_module_graph_links_and_runs`, `a_resolution_negative_passes_on_the_link_error`; and in the records story's `a_fixture_is_loaded_and_is_no_case` the one expectation of `loads.js` changes from the failure on the cause above to a pass.
- Tests, each in both collection modes, in `crates/swell/tests/modules.rs`, 16 new: `host_38_a_throwing_body_rejects_the_promise`, `host_40_an_import_of_a_missing_export_throws_a_syntax_error_and_stays_unlinked`, `host_42_link_of_a_new_module_answers_module_status`, `host_43_evaluate_of_a_new_or_unlinked_module_answers_module_status`, `host_44_evaluate_inside_an_evaluation_answers_evaluation_in_progress`, `host_74_a_terminated_evaluation_leaves_evaluating_and_module_terminated`, `host_75_a_terminated_link_leaves_unlinked_and_a_larger_budget_links`, `host_97_status_through_parse_load_link_and_evaluate`, `host_98_a_host_function_in_the_body_reads_evaluating`, `a_cycle_of_three_modules_links_and_evaluates_once`, `an_import_read_before_its_initialization_throws_a_reference_error`, `a_long_chain_of_modules_ends_link_in_step_budget` (a chain of 500 modules: the walk does not grow the Rust stack, and a small `steps_per_entry` ends it), `a_star_export_cycle_resolves_to_null`, `a_direct_eval_in_module_code_reads_an_import` (`eval("x")` in the body and in a function of the module, after the target module changed `x`: the new value), `a_second_evaluate_answers_the_same_promise` (two `evaluate_module` calls of one evaluated module answer roots of one promise: the two roots read with `Cx::get` are one `Value::Object`, equal by `==`), and `a_closure_made_in_module_code_runs_after_the_evaluation_ended` (a function the module exports, called by the host after `evaluate_module` returned and after a collection, finds its compiled code through its ScriptOrModule component and reads an import through to its current value). `crates/swell/tests/faults.rs`, 1 new: `host_157_injected_fault_in_parse_module_or_link_faults_the_agent` (with the feature `fault-injection`; it injects at both points). `crates/swell/src/compile_fail.rs`: `host_150_hook_cx_cannot_evaluate_a_module` (`compile_fail,E0599`). `crates/swell/tests/misuse.rs` (`host_48`, the helper `agent_entries_refuse_foreign`) and `crates/swell/tests/fuzz.rs` (`host_3` and its parts): `link` and `evaluate_module` among their calls.
- Rules (the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Rules" and "Commands and the gate"): no `unsafe` (`#![forbid(unsafe_code)]`), no third-party crate, no panic, no `unwrap`, `expect` or unchecked indexing in library code; every loop of the change (a walk of a module graph, of a list of entries, of a namespace's names) is charged to the step budget and every allocation to the memory budget, and a new limit gets a test that reaches it; a builtin's module and comments cite its clause. Time ("Tests stay fast"): a single test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s; the unit times each test before it adds it and names in its report every test over 5 s with its time; one integration-test binary per crate (a new test file is a module of the crate's `tests/main.rs`, written again by `sh taskfiles/test-main.sh write`); an expensive product several tests read (a parsed corpus, a fixture tree, a built part of the test262 checkout) is made once, as a committed file or one shared fixture, never per test and never in a `static`; no test makes a network request or a model call. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time with `slot --timeout` or `SLOT_TIMEOUT`, at most 30 minutes; a script that only measures, probes or waits starts without the `slot` prefix. No Python in anything committed (tools, tasks, gates, tests, helpers): Rust or POSIX sh. The unit runs the tests of its own change, never the whole gate and never a whole-workspace test run; intermediate files go in the scratch directory; no `cd ... &&` with a write or a delete.
- Report: the sum of the CPU seconds of the story's new tests in the default mode and in the mode `collect-every-safe-point` (each test run alone, user plus system), and the wall seconds of its part run when it has one; no story bounds the CPU seconds of a whole gate.
- Generated files: the generated `tests/main.rs` of every crate and `website/data/status.json` are in no story's scope. A unit that adds a test module writes `tests/main.rs` again with `sh taskfiles/test-main.sh write`; a unit that meets a conflict in a generated file takes either side and writes it again; the coordinator writes both again on the join (`sh taskfiles/test-main.sh write`, `slot --local task site-data`).
- Line numbers are those of `f962c324`; anchors are found by name.
- Size: about 1,800 lines (link, ResolveExport, GetExportedNames and InitializeEnvironment 600, evaluation 300, the import slot and its readers 150, the runner 150, the tests and fixtures 600): one unit.

## Requirements

HOST-38, HOST-40 (`host-interface.md` lines 648, 652), HOST-42 to HOST-44 (lines 709 to 713), HOST-74, HOST-75 (lines 1083, 1085), HOST-97, HOST-98 (lines 1551, 1553), HOST-150 (line 122) and HOST-157 (line 1077): their 11 lines of `conformance/host/requirements.txt` move from `pending slice 11` to `HOST-<n> test swell::modules::host_<n>_...` (HOST-150 `swell::doc::compile_fail::...`, HOST-157 `swell::faults::...`). For the coordinator (this story does not write `CHANGELOG.md` or `conformance/host/surface.txt`): under `### Host interface` of `## [Unreleased]`, `Agent::link`, `Agent::evaluate_module`, `Cx::link`, `Cx::evaluate_module`, `FaultPoint::Link` and the 11 `HOST-<n>` lines; the unit runs `slot task host-surface-check` and reports the lines it prints. The coordinator writes `website/data/status.json` again on the join.

Writes: `crates/swell/src/module/link.rs`, `crates/swell/src/module/evaluate.rs` (new), `crates/swell/src/module/mod.rs` (one `mod` line), `crates/swell/src/module/json.rs` (the four methods of `SyntheticState` named above), `crates/swell/src/env/mod.rs` (the import slot hunks named above), `crates/swell/src/interp/{frame,dispatch,lexical,class,private,parameters}.rs`, `crates/swell/src/env/global.rs` and `crates/swell/src/dynamic_code.rs` (the `SlotValue` variant, the slot readers and the arms named above), `crates/swell/src/host/{agent,mod}.rs`, `crates/swell/src/compile_fail.rs`; `crates/swell/tests/{modules,faults,misuse,fuzz}.rs`; `crates/test262/src/run.rs`, `crates/test262/tests/run.rs`, `crates/test262/tests/fixtures/modules-link/` (new); `conformance/host/requirements.txt` (11 lines). Not written: `crates/syntax/`, `crates/compiler/` (the layout is `story:module-code-compiles`'s), `crates/swell/src/heap/` (the record and its trace are the records story's), the other files of `crates/swell/src/module/` (`namespace.rs`, `async_eval.rs`, `import_meta.rs`, `dynamic.rs`, `loading.rs`), `spec/`, `conformance/ess/`, `docs/design/`, `CHANGELOG.md`.

The only story of order 4. It depends on `story:module-records-loading-and-module-runs` and `story:modules-design-text`.

## Acceptance

Run by the binaries of this change, each in both collection modes: `cargo nextest run --locked -p swell --test main -E 'test(/^modules::/)'` runs 29 tests (13 on the join the unit starts from, none on the base) and exits 0; `cargo nextest run --locked -p swell --test main -E 'test(/^misuse::/) | test(/^fuzz::host_3_/) | test(/^termination::/) | test(/^budgets::/) | test(/^eval::/)'` exits 0; `cargo nextest run --locked -p swell --features fault-injection --test main -E 'test(/^faults::/)'` runs 3 tests (2 on that join, 1 on the base) and exits 0; `cargo nextest run --locked -p swell --lib` exits 0 and `cargo test --locked -p swell --doc host_150` runs 1 test and exits 0; `cargo nextest run --locked -p swell-test262 --test main` exits 0 and `-E 'test(/^run::/)'` runs 32 tests (30 on that join, 28 on the base); `find crates/test262/tests/fixtures/modules-link/test -name '*.js' ! -name '*_FIXTURE*' | wc -l` prints `3` (`0` before). `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check` exits 0 and `grep -c 'pending slice 11$' conformance/host/requirements.txt` prints `9` (`20` on that join). `git grep -n 'is not linked before story:module-linking-and-evaluation' -- crates` prints nothing. `slot task clippy` exits 0.

test262. The full run is not the unit's. In one pool job on the build node: `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-11/run-part.sh docs/plan/slice-11/story-module-linking-and-evaluation.cases.txt docs/plan/slice-11/guard-async.cases.txt`; then on the workstation, with the base run of the join the unit starts from copied to `.out/test262-base/runs.tsv`, `sh docs/plan/slice-11/check.sh docs/plan/slice-11/story-module-linking-and-evaluation.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` exits 0 and prints `passed <P> bound 420 B 298 F 122 R 0` with `<P>` at least 420. The formula: `B` counts every case of the part that passes on the base run read, a pulled-in case once its owner has landed, and the bound is `B + F - R`; the part holds 423 cases: the 122 of the list, all failing on the base; the 298 of `guard-async.cases.txt` (`Promise.all`, `resolve`, `then`, `await`, `async function`), all passing, which the module run's checkpoint must not change; and 3 cases of later lists that a file of the list names by `./` (2 of `story:module-namespace-objects`, 1 of `story:dynamic-import`), whose owners have not landed on this story's join, so the line is the same there and on `f962c324`.

## Out of scope

Namespace objects and `import * as` (`story:module-namespace-objects`); top-level `await`, the async parts of evaluation and HOST-99 (`story:top-level-await`); `import.meta` (`story:import-meta`); JSON modules and the synthetic kind's ResolveExport (`story:json-modules`); `import()` (`story:dynamic-import`); the ESS target (`story:ess-target-module-commands`); determinism over modules, HOST-159 (`story:module-determinism-and-emulated-loading`).

## As delivered

Delivered on `impl/modlink` at `a1dcf26e` (base `4f56200b`; `d8ed0db9` the work, `db45a743`
and `aaeece29` two corrections, `a1dcf26e` the design's words on HOST-74), after two
adversary passes (`review-result:adversary-modlink-pass-1`,
`review-result:adversary-modlink-pass-2`) and the coordinator's read
(`review-result:modlink-coordinator-read`). Where the code differs from the text above, the
code holds, and the stories that build on it read this list:

- Size: 57 files, 6,240 lines added (the text above: about 1,800), 1,879 of them under
  `crates/swell/src`; `crates/swell/tests/modules.rs` holds 92 tests (37 on the base; the
  text above counts 29), the runner's `run::` 36 (32 on the base).
- The list of cases is 121, not 122: `test/language/module-code/instn-named-bndng-dflt-star.js`
  imports a namespace beside a default and moved to the list of
  `story:module-namespace-objects`.
- The text above says `eval("var x")` in module code beside an import `x` is a
  `SyntaxError`. It is not: module code is strict, so the eval declares `x` in its own
  variable environment (`#sec-evaldeclarationinstantiation`, step 3 runs for an eval that
  is not strict). The code follows the draft, and the `SlotKind::Import` arm of
  `dynamic_code.rs` is reached by no module code.
- Entry points: `Agent::link`, `Agent::evaluate_module`, `Cx::link`, `Cx::evaluate_module`
  (`HookCx` has neither, HOST-150), `FaultPoint::Link`, and, beyond the text above, the two
  reads the design declares beside `module_status`: `Agent::module_terminated` and
  `Agent::module_evaluation_error` (the module's own [[EvaluationError]], else its cycle
  root's, as a new root that is not charged), both also on `Cx` and `HookCx` taking a
  `ModuleRef`.
- `link`: answers `ModuleStatus` for a module that is `New`, `Linking` or `Evaluating`, a
  module a terminated evaluation left included, and never `ModuleTerminated`; an importer
  of a marked module links. A link error is a `SyntaxError` of the current realm
  (`link_error(message)`) and puts every module of the stack back to `Unlinked`; a `link`
  that a budget ended puts every module the call changed back to `Unlinked` (HOST-75).
  Steps: one for each module InnerModuleLinking visits and one for each request it reads,
  one for each pair of a module and a name ResolveExport visits, one for each slot of an
  environment and each function InitializeEnvironment makes; `link` of a `Linked` module 1.
- `evaluate_module` checks the handle, then `EvaluationInProgress` (HOST-44, of any
  module), then the status: `ModuleStatus` for `New`, `Unlinked` and `Linking`;
  `ModuleTerminated` for a module a terminated evaluation left `Evaluating`, with no walk;
  the promise of an `Evaluated` module, with no walk; for a `Linked` module, and only after
  a termination in the agent, a walk for a marked module that enters `Linked` modules only
  and spends one step for each module and each request (199 for a chain of 100), a hit
  answering `ModuleTerminated` with no code run. HOST-74 changed its words with this unit
  (it said "or of a module importing it"): an importer that is `New` or `Unlinked` answers
  its status, and `link` of it links it. The section "Which call runs" of
  `module/evaluate.rs` holds the order and the reason of each cut.
- An evaluation that ends in `Terminated` leaves each module of the graph in one of three
  states: `Linked` with no [[TopLevelCapability]] kept, `Evaluating` with
  `module_terminated` set, or `Evaluated`. No promise is left pending: every way out that
  is not the draft's drops the capability (`drop_capability`). Steps of an evaluation: one
  for each module visited and each request read, then the body's (an empty body 3): a lone
  module with an empty body 4, each further module of a chain 5.
- The promise of [[TopLevelCapability]] is made and settled with no call, as the loader's
  is: a promise object of the current realm's `%Promise.prototype%` (`new_promise_object`),
  settled by `fulfill_promise` and `reject_promise`. `evaluate_module` answers no `Throw`
  (HOST-38); a script that patched `Promise` changes nothing.
- A module body runs in `run_module_frame` (`module/evaluate.rs`): the environment and the
  variable environment are the module environment, `this` is undefined, there is no
  function, the ScriptOrModule component is the module, the code is strict. A body entered
  past the re-entry bound never runs: the `RangeError` is kept as [[EvaluationError]], the
  promise rejects, and the module stays `Evaluated` with that error for good. [[HasTLA]]
  is read from the compiled `async_slot` in `evaluation_done`; `Some` faults until
  `story:top-level-await`.
- `ModuleRecord` is 192 bytes (112 on the base), `LinkState` 80: `environment`,
  `dfs_index`, `cycle_root`, `evaluation_error`, `top_level_capability`,
  `module_terminated`, `visited_by`. [[DFSAncestorIndex]] is not on the record: each walk
  keeps it in a charged list (`dfs_indices`, `new_dfs_index`, `lower_ancestor` in
  `module/link.rs`). The library test
  `module::sizes::module_record_and_link_state_keep_the_reported_sizes` holds both sizes.
  `SlotValue` (16 bytes), `Frame` (224) and `EnvironmentRecord` (168) kept theirs. The
  agent gained the fields `evaluating`, `evaluation_terminated` and `module_walks`. Link,
  ResolveExport, GetExportedNames and InnerModuleEvaluation run on charged stacks of their
  own call, not on a list the agent holds; the Rust stack does not grow with the graph.
- An import is a slot of its own kind (`SlotKind::Import`, `SlotValue::Import(ImportTarget)`)
  read through `Agent::through_import(target, ImportAccess)`, which is `#[inline(never)]`;
  every write to an import is a `TypeError` of the module's realm, a read before the
  target's initialisation a `ReferenceError`. No branch stands before an existing match of
  a slot's readers but one, inside the arm of a constant name. The collector's mark
  through an import slot is redundant with the path over the module record and stays, with
  a comment that says so.
- For `story:module-namespace-objects`: `Agent::resolve_export(module, ExportName) ->
  Completion<Resolution>` with `Resolution::{Binding { module, slot }, Namespace(Handle),
  Null, Ambiguous}`; `Agent::exported_names(module) -> Completion<ChargedVec<ExportName>>`
  walks star exports last to first where the draft goes depth first, so nothing but that
  story's sort may read its order, and it carries a `dead_code` expect until that story
  calls it; a namespace import faults in `initialize_environment` until then.
- For `story:json-modules`: `SyntheticState` has four stub methods (`exported_names`
  answers `&[]`, `resolve_export` `None`, `link` and `evaluate` `Ok(())`).
- Tests of the requirements: HOST-38, HOST-40, HOST-42, HOST-43, HOST-44, HOST-74, HOST-75,
  HOST-97, HOST-98, HOST-150 (a `compile_fail` doc test on `HookCx` and a compiling twin on
  `Cx`) and HOST-157; 9 lines of `conformance/host/requirements.txt` stay pending for slice
  11.
- The runner (`crates/test262/src/run.rs`, `run_module(negative, asynchronous)`): loads,
  links, evaluates, runs the checkpoint and judges the promise. A `resolution` negative is
  judged at the load's rejection or at the `Throw` of `link`, by the error's name; a
  `runtime` negative on a rejected promise (a fulfilled one fails it); an asynchronous
  case goes to `judge_async`. Fixture trees: `modules-link` (3 cases) and
  `modules-link-phases`.
- `crates/swell/tests/fuzz.rs`: every sequence of `fuzz::host_3_` starts with
  `op_first_module`, which parses one module for each agent, reads it through both agents
  and a `Cx` and drops it, and draws nothing from the generator. The eight parts take 0.910
  to 1.165 CPU seconds each alone in the default mode (the least of three rounds on a
  loaded node); one single reading of part 3 under that load was 1.572.
- The sweeps of the step budget take a budget every 7 steps (`SWEEP_STRIDE`); a run at
  every step was made once on `db45a743` and is repeated by hand at the next change of
  `module/evaluate.rs`.
- Not done: no test reaches the cycle-root branch of `module_evaluation_error`
  (`story:top-level-await` does); the ScriptOrModule of a job queued by module code is read
  by nothing yet; no task of the gate runs the formatter's check.

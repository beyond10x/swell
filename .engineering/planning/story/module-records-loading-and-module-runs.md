---
format: aep.planning-md/3
id: story:module-records-loading-and-module-runs
kind: story
status: implemented
title: Module records, parse_module and the load hand-over with its LoadRequest token; the runner parses module cases and loads from the case's directory
summary: The module record in crates/swell/src/module/ with an empty state file per later part, its arena and trace; the ScriptOrModule component of two kinds at every site; the LoadRequest payload as a sum; parse_module, load_requested_modules, finish_loading_imported_module, module_status and the reads; the runner's module run and loader; HOST-39, 56-63, 67, 76, 138, 153. Order 3; 193 cases.
relations:
- decomposes: epic:slice-11-modules
- depends_on: story:module-syntax-and-early-errors
- depends_on: story:import-call-and-import-meta-syntax
- depends_on: story:module-code-compiles
- depends_on: story:modules-design-text
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: crates/swell/src/compile_fail.rs
- confidence: cited
  path: crates/swell/src/dynamic_code.rs
- confidence: cited
  path: crates/swell/src/env/mod.rs
- confidence: cited
  path: crates/swell/src/heap/collect.rs
- confidence: cited
  path: crates/swell/src/heap/mod.rs
- confidence: cited
  path: crates/swell/src/heap/roots.rs
- confidence: cited
  path: crates/swell/src/host/agent.rs
- confidence: cited
  path: crates/swell/src/host/hooks.rs
- confidence: cited
  path: crates/swell/src/host/jobs.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
- confidence: cited
  path: crates/swell/src/host/outcome.rs
- confidence: cited
  path: crates/swell/src/interp/arrow.rs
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
  path: crates/swell/src/interp/templates.rs
- confidence: cited
  path: crates/swell/src/lib.rs
- confidence: inferred
  path: crates/swell/src/module/async_eval.rs
- confidence: inferred
  path: crates/swell/src/module/dynamic.rs
- confidence: inferred
  path: crates/swell/src/module/import_meta.rs
- confidence: inferred
  path: crates/swell/src/module/json.rs
- confidence: inferred
  path: crates/swell/src/module/link.rs
- confidence: inferred
  path: crates/swell/src/module/loading.rs
- confidence: inferred
  path: crates/swell/src/module/mod.rs
- confidence: inferred
  path: crates/swell/src/module/namespace.rs
- confidence: cited
  path: crates/swell/src/object/ecmascript_function.rs
- confidence: cited
  path: crates/swell/src/script.rs
- confidence: cited
  path: crates/swell/src/value.rs
- confidence: cited
  path: crates/swell/tests/faults.rs
- confidence: cited
  path: crates/swell/tests/fuzz.rs
- confidence: cited
  path: crates/swell/tests/misuse.rs
- confidence: inferred
  path: crates/swell/tests/modules.rs
- confidence: cited
  path: crates/swell/tests/support/host.rs
- confidence: cited
  path: crates/test262/src/host.rs
- confidence: cited
  path: crates/test262/src/run.rs
- confidence: inferred
  path: crates/test262/tests/fixtures/modules-load
- confidence: cited
  path: crates/test262/tests/run.rs
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:08Z", actor: "human:operator", revision: 10, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:08Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-28T19:00:49Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":1,"review_outcome":3,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 11 brings modules (`epic:slice-11-modules`; `docs/design/engine.md`, section 12, item 11; governing decisions 9, 10, 11, 3 and 13). This story makes module records and their loading: `Agent::parse_module`, `load_requested_modules` and `finish_loading_imported_module` of `docs/design/host-interface.md` section 9 ("Modules, and the load hand-over", line 885 on the base), with the `LoadRequest` token, and the runner's module runs up to the end of loading. On the base (`f962c324`) the host interface declares the types and no entry point: `pub struct Module(Root)` with `#[expect(dead_code, reason = "modules: slice 11")]` (`crates/swell/src/value.rs` line 102), `ModuleRef` (line 118), `Referrer`, `ImportAttribute` and `LoadRequest` (`crates/swell/src/host/hooks.rs` lines 53 to 114; line 70: "the referrer and of the payload come with slice 11"), `SUPPORTED_IMPORT_ATTRIBUTES` defaulting to `&[]` (line 176), `HostError::ModuleStatus`, `ModuleTerminated`, `EvaluationInProgress` and `ModuleStatus` (`crates/swell/src/host/outcome.rs` lines 63 to 84). The heap has no arena of modules (`crates/swell/src/heap/mod.rs` lines 306 to 313: strings, symbols, private names, objects, realms, environments, scripts). The ScriptOrModule component of a frame (`crates/swell/src/interp/frame.rs` line 175, `script: Handle`, traced as `Item::Script` at line 284), of a function object (`crates/swell/src/object/ecmascript_function.rs` line 66, traced at line 123), of the slot names of an environment (`crates/swell/src/env/mod.rs` line 94, `SlotNames.script`, traced at line 305, copied at line 566) and of a queued job (`crates/swell/src/host/jobs.rs` line 92, set at line 247) is a script's handle only. The runner fails every module run at once (`crates/test262/src/run.rs` lines 238 to 241, "a module run is not made before slice 11"), and its host keeps no load request (`crates/test262/src/host.rs` line 101).

The count. 193 cases (193 runs) are this story's (`docs/plan/slice-11/story-module-records-loading-and-module-runs.cases.txt`): every one has the flag `module` and a parse `SyntaxError` as its `negative` (180 under `language/module-code/` and `language/import/`, `export/`; 13 that use `import()` or `import.meta` in a module), and every one fails on the base on "a module run is not made before slice 11". They pass once the runner parses the case as a module and judges the parse; the grammar and early errors are `story:module-syntax-and-early-errors`'s and `story:import-call-and-import-meta-syntax`'s. Loading is shown by the tests of the host interface (13 requirements) and by the runner's own fixture tree; the cases that load and run a module graph need linking and are `story:module-linking-and-evaluation`'s.

Design it follows: `host-interface.md` section 9 (the `LoadRequest` token, neither `Clone` nor `Copy`; `parse_module`, `load_requested_modules`, `finish_loading_imported_module`, `module_host_defined`, `requested_modules`; `FinishError` and `FinishErrorKind`; parse, finish and the reads also on `HookCx` and `Cx` by decision 5's rule; "A dropped `LoadRequest` releases its roots at the next safe point"), decisions 6 (misuse), 10 (a termination of loading, HOST-76; a broken invariant, HOST-157) and 13 (`module_status`, the reads); ECMA-262 16.2.1.6.1.1 (`#sec-LoadRequestedModules`, `#sec-InnerModuleLoading`, `#sec-ContinueModuleLoading`, `#sec-FinishLoadingImportedModule`, the GraphLoadingState Record); `engine.md` decision 11, the bullets "Modules" (line 3561) and "`negative`"; and the paragraphs `**Modules.**` and `**Module records.**` of `engine.md` and the bullet "Modules" of section 11 as `story:modules-design-text` writes them. Decided there, and built here as decided: a new arena `modules` beside `scripts`, with `Item::Module` and its entry in `KIND_SITES`; the walks on an explicit work stack of the agent, charged to the memory budget; one step per module visited and one per request read, charged before each; the ScriptOrModule component a handle of two kinds; the loader's resolution against the referring module's directory, one module per resolved path, every load finished inside the hook.

## What later stories reuse

- The module record, `crates/swell/src/module/mod.rs`: its realm, [[Status]], [[RequestedModules]] (read from the compiled code's requests) and [[LoadedModules]], [[HostDefined]], the compiled code, the template objects of its sites, and one field per later part, each of a type of its own in a file of its own that this story creates empty, with a `trace` the record's trace calls: `module/link.rs` (`LinkState`: the environment, [[DFSIndex]], [[DFSAncestorIndex]], [[CycleRoot]], [[EvaluationError]], [[TopLevelCapability]], the flag `module_terminated`; filled by `story:module-linking-and-evaluation`), `module/namespace.rs` (`NamespaceState`; `story:module-namespace-objects`), `module/async_eval.rs` (`AsyncState`: [[AsyncEvaluationOrder]], [[AsyncParentModules]], [[PendingAsyncDependencies]], and [[HasTLA]] read from the code's `async_slot`; `story:top-level-await`), `module/import_meta.rs` (`ImportMetaState`; `story:import-meta`), `module/json.rs` (`SyntheticState`, the field `synthetic: Option<SyntheticState>`, `None` for a source-text module; `story:json-modules`), and `module/dynamic.rs` (ContinueDynamicImport; `story:dynamic-import`). Why this form and not a field with `#[expect(dead_code)]` per later field: every field this story declares is read by this story (the empty state types by the trace, which reads each of them), so `cargo clippy -- -D warnings` (`Taskfile.yml` line 1229) has nothing to warn of, no story deletes an attribute another story's text names, and each story of order 5 writes its own file and adds no field to the record; with an attribute per field the struct of the record would be the one hunk every story of order 5 edits (one attribute of that kind remains, on `LoadPayload::Dynamic`, below).
- The ScriptOrModule component: `ScriptOrModule` (`module/mod.rs`), a handle of a script or of a module, in every place that holds the script's handle today, with the read of the compiled code and of the template objects of either kind; `story:module-linking-and-evaluation` makes the first frame and the first functions whose component is a module, `story:top-level-await`, `story:import-meta` and `story:dynamic-import` read it.
- The payload of a `LoadRequest`: `LoadPayload` (`module/loading.rs`), a sum of the two kinds the draft has, `Graph` (the GraphLoadingState Record of `load_requested_modules`) and `Dynamic` (the PromiseCapability Record of `import()`), by which `finish_loading_imported_module` chooses its continuation: `Graph` continues InnerModuleLoading (ContinueModuleLoading), `Dynamic` calls `continue_dynamic_import` of `module/dynamic.rs`. Before it, FinishLoadingImportedModule step 1 (the referrer's [[LoadedModules]], HOST-63) dispatches on the kind of the referrer, in `module/loading.rs`: the arm `Referrer::Module` keeps the module in the module record's [[LoadedModules]] (this story's); the arms `Referrer::Script` and `Referrer::Realm` answer `Terminated(EngineFault)`, as `continue_dynamic_import` does (only an `import()` has such a referrer, and none exists before `story:dynamic-import`, which fills both arms). This story constructs `Graph` only; the variant `Dynamic` carries `#[expect(dead_code, reason = "story:dynamic-import")]`, which that story deletes when it constructs one, and `continue_dynamic_import` answers `Terminated(EngineFault)` (no such payload can exist before that story: a broken invariant, decision 10) until that story writes its body.
- The arena and its trace, the entry points of loading, `FaultPoint::ParseModule`, the `LoadRequest` roots, and the runner's loader and module run.

## Domain relations

- Module → Realm: many to one, references, set at `parse_module` and never changed — inferable (`spec/domains/host.yaml`, entity `swell.host.Module`, relation `realm`, `references`, cardinality one, via `realm_id`).
- Module load (a `LoadRequest` the host holds) → its referring module: many to one, references; the load lives from the hook call until `finish_loading_imported_module` consumes it or the host drops it — inferable (`spec/domains/host.yaml`, entity `swell.host.ModuleLoad`, relation `referrer_module`, and its lifecycle `Requested` → `Finished` | `Failed`).
- Module → the module loaded for each of its requests ([[LoadedModules]]): one to many, set once per (request, attributes) and never replaced (HOST-63: the referrer keeps its first module) — inferable (inferred from ECMA-262 `#sec-FinishLoadingImportedModule` step 1, and `docs/design/host-interface.md` line 965, HOST-63; no ess/1 document declares it: `swell.host.Module` has no relation to another module).
- Module → its [[HostDefined]]: one to zero or one, the host's value, the same `Rc` the host gave — inferable (inferred from `host-interface.md` line 883, HOST-55, and `crates/swell/src/script.rs` line 101, the script's; the model marks it `UNMAPPED`, `spec/domains/host.yaml` line 761).

## Change

Failing tests first: the tests below and the runner's fixture tree are written before the code and fail on the base.

- `swell`, the record. `crates/swell/src/module/` (new directory; its `mod module;` line in `crates/swell/src/lib.rs`): `mod.rs` with `ModuleRecord`, `ScriptOrModule` and their `trace`; `loading.rs` with the GraphLoadingState Record, `LoadPayload` and the walk; and the files of the later parts named in "What later stories reuse", each with its empty state type (`#[derive(Default)]`) and an empty `trace`. `parse_module` parses with `swell_syntax::parse_module_with` and compiles with `swell_compiler::compile_module_with` at parse time, as `crates/swell/src/script.rs` does for a script (`Compiled`), under the same ledger. `crates/swell/src/heap/mod.rs`: the arena `modules: Arena<ModuleRecord>` after `scripts` (line 313), in `new` (after line 353), and in each sum of the ledger after the line of `scripts` (lines 380, 399, 416, 428, 449, 466). `crates/swell/src/heap/collect.rs`: `Item::Module(Handle)` after `Item::Script` (enum `Item`, lines 57 to 68), its workspace after that of `scripts` (lines 111 and 132), its arms in the two matches of the workspaces (after lines 145 and 218), its pop after that of `scripts` (line 300), its trace after line 343, its sweep after line 414, and `"module/mod.rs ModuleRecord::trace"` in `KIND_SITES` after `"script.rs ScriptRecord::trace"` (line 503). `crates/swell/src/heap/roots.rs`: `Held::Module` after `Held::Script` (line 47), `get_module` after `get_script` (line 160), its trace after line 219. `crates/swell/src/value.rs` line 102: the `expect(dead_code)` goes.
- `swell`, the ScriptOrModule component (one owner at or before linking: this story, since the arena and `Item::Module` land here): the field becomes a `ScriptOrModule` at `interp/frame.rs` line 175 (its trace, line 284, marks `Item::Script` or `Item::Module`), `object/ecmascript_function.rs` line 66 (an `Option<ScriptOrModule>`; trace at line 123), `env/mod.rs` line 94 (`SlotNames.script`; trace at line 305, the copy at line 566: these three hunks only) and `host/jobs.rs` line 92 (the job's active script or module, set at line 247); and every reader passes it on or reads the code through it: `interp/arrow.rs` line 31, `interp/parameters.rs` line 98, `interp/class.rs` lines 149 and 311, `interp/lexical.rs` lines 95 and 132, `interp/templates.rs` line 29 (the template objects of the site, read from the script's or the module's record), `interp/dispatch.rs` lines 1439 and 1596, `dynamic_code.rs` line 613; and every place that builds one, each building the script kind (found on the base by `grep -rn 'script: [a-z_.]*,$' crates/swell/src` and the shorthand `script,`): `script.rs` line 639 (the frame of a script), `dynamic_code.rs` lines 541 and 576 (the frame and the slot names of eval code; `EvalStart::Code` at lines 413, 643 and 680 holds eval's own script record and stays a script's handle), `object/ecmascript_function.rs` lines 246, 430, 511 and 695, `host/jobs.rs` lines 119, 252 and 348, and the copies already named (`interp/lexical.rs` 95 and 132, `interp/parameters.rs` 98, `interp/dispatch.rs` 1439, `env/mod.rs` 566). Every handle made on the base stays of the script kind, so no test of a script changes.
- `swell`, the entry points (`crates/swell/src/host/agent.rs`, after `script_host_defined`, lines 711 to 720; `crates/swell/src/host/mod.rs`, the `Cx` and `HookCx` forms after `Cx::parse_script`, line 1010): `parse_module(&mut self, realm, source, host_defined) -> Result<Parsed<Module>, HostError>`, `load_requested_modules(&mut self, module, host_defined) -> Result<Outcome<Root>, HostError>` (the promise of the graph, through the `Cx::new_promise_capability` of slice 10), `finish_loading_imported_module(&mut self, request: LoadRequest, result: Result<&Module, &Root>) -> Result<Outcome<()>, FinishError>`, `module_host_defined`, `requested_modules`, and `module_status(&self, module) -> Result<ModuleStatus, HostError>` (the read of decision 13). `HookCx` gets `parse_module`, `finish_loading_imported_module` and the reads, never a call that links or evaluates. `FaultPoint::ParseModule` after `FaultPoint::ParseScript` (`host/agent.rs` line 253), fired in `parse_module` as `ParseScript` is in `parse_script`; `crates/swell/tests/faults.rs` matches `FaultPoint` without a wildcard in `host_71_injected_fault_at_each_call_faults_the_agent` (line 122), which gets the arm of `ParseModule` and the point in its list (line 93). The modules `HookCx::parse_module` hands out during a job are held until it ends, as the scripts of `Cx::parse_script` are (`scoped_scripts`, `host/agent.rs` line 207, traced at line 1087, cut back at the end of a job in `host/jobs.rs` line 306): a list `scoped_modules` beside it at each of the three places. `LoadRequest` (`hooks.rs` line 69) holds the roots of its referrer and of its `LoadPayload`, released when it is consumed or dropped; `FinishError` and `FinishErrorKind` (`Faulted`, `StaleHandle`, `ForeignHandle`, `ModuleMismatch`, `NotJsonModule`) in `hooks.rs` after `LoadRequest`. InnerModuleLoading runs on an explicit work stack of the agent, one step per module visited and one per request read, charged before each; a request with an attribute key not in `SUPPORTED_IMPORT_ATTRIBUTES` makes no hook call and rejects the graph's promise with a `SyntaxError` (HOST-58). `NotJsonModule` is answered by the check `story:json-modules` adds; in this story every module is of the source-text kind. A held construct in a module (`namespace import`, `top-level await`, `import.meta` until their stories lift them) answers the one refusal of the held source, through the path `parse_script` takes; no test of this story reads `Agent::refusals` for it, since every hold of the slice is lifted within the slice and such a test would be rewritten by the story that lifts the hold.
- `swell-test262`, the module run. `crates/test262/src/run.rs` lines 238 to 241: a run of a case with the flag `module` evaluates the harness scripts as it does for any case, then parses the case with `Agent::parse_module`; a case whose `negative` is a parse `SyntaxError` is judged on the parse as a Script case is (`parse_kind`, line 421; a refusal or the nesting limit fails it); otherwise `load_requested_modules` with the case's `[[HostDefined]]`, a microtask checkpoint, and the promise's state: `Rejected` fails the run (`negative` `resolution` is judged by `story:module-linking-and-evaluation`), `Fulfilled` ends the run as failed with the cause `a module run is not linked before story:module-linking-and-evaluation` (that story replaces this line). `crates/test262/src/host.rs` line 101: the loader of decision 11 as `story:modules-design-text` states it: the specifier `./name` (or `./dir/name`, `../name`) resolved against the directory of the referring module's file, within the directory of the case; the file read once per run (one module per resolved path in a map of the run, so a cycle loads each file once); a `.json` file finished with a thrown `SyntaxError` and the cause `a JSON module is not loaded before story:json-modules` recorded (`story:json-modules` replaces this); a missing file finished with a thrown `Error` naming the path; every load finished inside the hook (`cx.finish_loading_imported_module`). The module documentation (`run.rs` line 17, `host.rs` line 83) changes with it.
- Runner fixtures: a fixture tree of this story's own, `crates/test262/tests/fixtures/modules-load/` (new; the later stories each add a tree of their own, so no two stories write one tree), counted by `count_tree("modules-load", &[])` of `crates/test262/tests/run.rs` with the shared `design.md` and `features.txt`: `harness/assert.js`, `harness/sta.js`, and 3 cases: `test/language/module-code/parse-error.js` (flag `module`, `negative` parse `SyntaxError`, `export default 1; export default 2;`), `loads.js` (flag `module`, `import "./loads_FIXTURE.js";`, with `loads_FIXTURE.js` beside it) and `missing.js` (flag `module`, `import "./absent_FIXTURE.js";`). 2 new tests in `crates/test262/tests/run.rs`: `a_module_case_with_a_parse_negative_passes_on_its_parse` and `a_fixture_is_loaded_and_is_no_case` (the run lines hold `parse-error.js`, `loads.js` and `missing.js` and no `_FIXTURE` file; `loads.js` fails on the cause of the line above, which `story:module-linking-and-evaluation` turns into a pass, editing this one expectation; `missing.js` fails on the thrown `Error`).
- Tests of the host interface, each in both collection modes, in a new module `crates/swell/tests/modules.rs` (a host of `crates/swell/tests/support/host.rs` that records each `LoadRequest` and finishes it when the test says), 13: `host_39_load_requested_modules_never_throws`, `host_56_one_hook_call_per_request_in_order`, `host_57_the_request_carries_specifier_attributes_referrer_and_host_defined`, `host_58_an_unsupported_attribute_rejects_with_a_syntax_error_and_calls_no_hook`, `host_59_a_load_finished_inside_the_hook_continues_before_it_returns`, `host_60_the_last_load_makes_the_graph_unlinked_and_fulfils`, `host_61_a_thrown_finish_rejects_and_later_finishes_change_nothing`, `host_63_a_second_module_for_one_request_answers_module_mismatch`, `host_67_a_dropped_request_leaves_the_promise_pending_and_is_collected`, `host_76_a_memory_budget_ends_loading_and_leaves_the_graph_new`, `host_138_parse_module_reaches_parser_nesting`, `a_graph_of_many_modules_ends_in_step_budget` (a chain of 200 modules with `steps_per_entry` too small: `Terminated(StepBudget)`, and the same graph with a larger budget fulfils: the walk is charged), `a_cycle_of_modules_loads_each_once`. `crates/swell/tests/misuse.rs`, 1 new: `host_153_a_module_or_request_of_another_agent_is_foreign`; `host_48_a_faulted_agent_answers_faulted_everywhere` (line 937 on the base) gets the new calls, the helper `agent_entries_refuse_foreign` (line 754) the calls that take a module or a request, `host_102_reads_change_nothing_and_call_no_hook` (line 1103) `module_status`, `module_host_defined` and `requested_modules`. `crates/swell/tests/faults.rs`, 1 new: `a_fault_in_parse_module_faults_the_agent` (feature `fault-injection`; the requirement HOST-157 names both `parse_module` and `link`, so its line moves with `story:module-linking-and-evaluation`, whose test injects at both). `crates/swell/tests/fuzz.rs`, `host_3_no_entry_point_read_or_hook_panics` (line 2240) and its parts 2 to 8: the new calls among its operations. `crates/swell/src/compile_fail.rs`: `host_62_a_load_request_cannot_be_finished_twice` (`compile_fail,E0382`, in the form of `host_4`, line 107). A unit test in `module/mod.rs`: `both_kinds_of_script_or_module_are_traced` (a collection with only a frame's `ScriptOrModule::Module` keeps the record). That a function made in module code finds its compiled code after the module's evaluation ended is shown by `story:module-linking-and-evaluation`, the first story in which module code runs.
- Rules (the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Rules" and "Commands and the gate"): no `unsafe` (`#![forbid(unsafe_code)]`), no third-party crate, no panic, no `unwrap`, `expect` or unchecked indexing in library code; every loop of the change (a walk of a module graph, of a list of entries, of a namespace's names) is charged to the step budget and every allocation to the memory budget, and a new limit gets a test that reaches it; a builtin's module and comments cite its clause. Time ("Tests stay fast"): a single test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s; the unit times each test before it adds it and names in its report every test over 5 s with its time; one integration-test binary per crate (a new test file is a module of the crate's `tests/main.rs`, written again by `sh taskfiles/test-main.sh write`); an expensive product several tests read (a parsed corpus, a fixture tree, a built part of the test262 checkout) is made once, as a committed file or one shared fixture, never per test and never in a `static`; no test makes a network request or a model call. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time with `slot --timeout` or `SLOT_TIMEOUT`, at most 30 minutes; a script that only measures, probes or waits starts without the `slot` prefix. No Python in anything committed (tools, tasks, gates, tests, helpers): Rust or POSIX sh. The unit runs the tests of its own change, never the whole gate and never a whole-workspace test run; intermediate files go in the scratch directory; no `cd ... &&` with a write or a delete.
- Report: the sum of the CPU seconds of the story's new tests in the default mode and in the mode `collect-every-safe-point` (each test run alone, user plus system), and the wall seconds of its part run when it has one; no story bounds the CPU seconds of a whole gate.
- Generated files: the generated `tests/main.rs` of every crate and `website/data/status.json` are in no story's scope. A unit that adds a test module writes `tests/main.rs` again with `sh taskfiles/test-main.sh write`; a unit that meets a conflict in a generated file takes either side and writes it again; the coordinator writes both again on the join (`sh taskfiles/test-main.sh write`, `slot --local task site-data`).
- Line numbers are those of `f962c324`; anchors are found by name.
- Size: about 2,200 lines (the record, the arena and the trace 450, the ScriptOrModule component 200, loading and the entry points 550, the runner 250, the tests and fixtures 750): one unit; a unit that finds the diff larger reports it before it splits anything.

## Requirements

HOST-39, HOST-56 to HOST-61, HOST-63, HOST-67 (`host-interface.md` lines 650, 951 to 961, 965, 973), HOST-62 (line 963, a `compile_fail` test), HOST-76 (line 1087), HOST-138 (line 332) and HOST-153 (line 717): their 13 lines of `conformance/host/requirements.txt` move from `pending slice 11` to `HOST-<n> test swell::modules::host_<n>_...` (HOST-153 `swell::misuse::...`, HOST-62 `swell::doc::compile_fail::...`). HOST-157 stays pending (above). For the coordinator, in the change that merges this story (this story does not write `CHANGELOG.md` or `conformance/host/surface.txt`): under `### Host interface` of `## [Unreleased]`, the names `Agent::parse_module`, `Agent::load_requested_modules`, `Agent::finish_loading_imported_module`, `Agent::module_host_defined`, `Agent::requested_modules`, `Agent::module_status`, their `Cx` and `HookCx` forms, `LoadRequest::{referrer, specifier, attributes, host_defined, is_dynamic}`, `FinishError`, `FinishErrorKind`, `FaultPoint::ParseModule`, and the 13 `HOST-<n>` lines; the unit runs `slot task host-surface-check` and reports the lines it prints. The coordinator writes `website/data/status.json` again on the join.

Writes: `crates/swell/src/module/{mod,loading,link,namespace,async_eval,import_meta,json,dynamic}.rs` (new), `crates/swell/src/{lib,value,script,compile_fail,dynamic_code}.rs`, `crates/swell/src/heap/{mod,collect,roots}.rs`, `crates/swell/src/host/{agent,mod,hooks,outcome,jobs}.rs`, `crates/swell/src/interp/{frame,arrow,parameters,class,lexical,templates,dispatch}.rs` (the hunks named above), `crates/swell/src/object/ecmascript_function.rs`, `crates/swell/src/env/mod.rs` (the three hunks of `SlotNames.script`); `crates/swell/tests/modules.rs` (new), `crates/swell/tests/{misuse,fuzz,faults}.rs`, `crates/swell/tests/support/host.rs`; `crates/test262/src/{run,host}.rs`, `crates/test262/tests/run.rs`, `crates/test262/tests/fixtures/modules-load/` (new); `conformance/host/requirements.txt` (13 lines). Checked against the code on `f962c324`: `Item` and `Held` are matched without a wildcard in `collect.rs` and `roots.rs` only, `FaultPoint` in `tests/faults.rs` only, and `Referrer` in no file of `crates/swell/src` (the new matches are this story's own); `KIND_SITES` is a slice, so its length line does not move. Two files this story creates are written again by `story:module-linking-and-evaluation`, serially (it depends on this story): it adds four methods after the empty `SyntheticState` in `module/json.rs`, and changes one expectation (that of `loads.js`) of `a_fixture_is_loaded_and_is_no_case` in `crates/test262/tests/run.rs`. Not written: `crates/syntax/`, `crates/compiler/` (orders 1 and 2), `spec/`, `conformance/ess/`, `docs/design/` (`story:modules-design-text`), `CHANGELOG.md`, `conformance/host/surface.txt`.

The only story of order 3. It depends on `story:module-code-compiles` (the code of a module), `story:module-syntax-and-early-errors` and `story:import-call-and-import-meta-syntax` (the grammar its cases are judged on) and `story:modules-design-text` (the paragraphs it builds to).

## Acceptance

Run by the binaries of this change, each in both collection modes (the second with `--features collect-every-safe-point`): `cargo nextest run --locked -p swell --test main -E 'test(/^modules::/)'` runs 13 tests (none on the base: the module does not exist) and exits 0; `cargo nextest run --locked -p swell --test main -E 'test(/^misuse::/)'` runs 9 tests (8 on the base: 13 in `modules::` and 1 in `misuse::` are new) and exits 0; `cargo nextest run --locked -p swell --test main -E 'test(/^fuzz::host_3_/) | test(/^collect::/) | test(/^scripts::/) | test(/^budgets::/)'` exits 0; `cargo nextest run --locked -p swell --features fault-injection --test main -E 'test(/^faults::/)'` runs 2 tests (1 on the base) and exits 0; `cargo nextest run --locked -p swell --lib -E 'test(both_kinds_of_script_or_module_are_traced)'` runs 1 test and `cargo nextest run --locked -p swell --lib` exits 0; `cargo test --locked -p swell --doc host_62` runs 1 test and exits 0; `cargo nextest run --locked -p swell-test262 --test main` exits 0 and `-E 'test(/^run::/)'` runs 30 tests (28 on the base, `grep -c '#\[test\]' crates/test262/tests/run.rs` prints `28` there and `30` after); `find crates/test262/tests/fixtures/modules-load/test -name '*.js' ! -name '*_FIXTURE*' | wc -l` prints `3` (`0` on the base, where the tree does not exist). `slot --timeout 30m task -d . -t taskfiles/host-requirements.yml host-requirements-check` exits 0 and `grep -c 'pending slice 11$' conformance/host/requirements.txt` prints `20` (`33` on the join the unit starts from, where `story:modules-design-text` added HOST-224; `32` on `f962c324`). `git grep -n 'a module run is not made before slice 11' -- crates` prints nothing. `slot task clippy` exits 0.

test262. The full run is not the unit's. In one pool job on the build node: `slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-11/run-part.sh docs/plan/slice-11/story-module-records-loading-and-module-runs.cases.txt docs/plan/slice-11/guard-syntax.cases.txt`; then on the workstation, with the base run of the join the unit starts from copied to `.out/test262-base/runs.tsv`, `sh docs/plan/slice-11/check.sh docs/plan/slice-11/story-module-records-loading-and-module-runs.cases.txt .out/test262-base/runs.tsv .out/test262-result/runs.tsv` exits 0 and prints `passed <P> bound 1178 B 985 F 193 R 0` with `<P>` at least 1178. The formula: `check.sh` counts in `B` every case of the part that passes on the base run it reads and in `F` the cases of the list that fail there, and the bound is `B + F - R`; the part holds 1,190 cases: the 193 of the list (all failing on the base), the 985 of `guard-syntax.cases.txt` (all passing) and 12 cases of later lists that a file of the list names by `./` (9 of `story:module-linking-and-evaluation`, 2 of `story:module-namespace-objects`, 1 of `story:dynamic-import`); `B` counts a pulled-in case once its owner has landed, and none has on the join this story starts from, so the line is the same there and on `f962c324`.

## Out of scope

Linking, evaluation, the import slot kind of the environment, `negative` `resolution` and `runtime` of a module case, the HOST-157 line (`story:module-linking-and-evaluation`); module namespace objects (`story:module-namespace-objects`); top-level `await` (`story:top-level-await`); `import.meta` (`story:import-meta`); JSON modules and `parse_json_module` (`story:json-modules`); a load requested by `import()`, a script or realm referrer, HOST-55, HOST-65 and HOST-66 (`story:dynamic-import`); the ESS target's module commands (`story:ess-target-module-commands`); the command-line host's module loader (`story:cli-module-loader`).

## As delivered

Delivered on `impl/modrecords` at `bff56cba` (base `2833261f`; `98aeaa93` the work,
`2e22036d` the counts of the runner's fixture tree, `9522c871` and `4544e88d` two
corrections, `bff56cba` the design's words on HOST-59 and `module_ref`), after two adversary
passes (`review-result:adversary-modrecords-pass-1`,
`review-result:adversary-modrecords-pass-2`) and the coordinator's read
(`review-result:modrecords-coordinator-read`). Where the code differs from the text above,
the code holds, and the stories that build on it read this list:

- Size: 71 files, 6,024 lines added (the text above: about 2,200), 2,060 of them under
  `crates/swell/src`; `crates/swell/tests/modules.rs` holds 37 tests (the text above: 13).
- `ScriptOrModule` (`crates/swell/src/module/mod.rs`) is an enum of 12 bytes, `Script {
  index, generation }` or `Module { index, generation }`; the agent's key is read from the
  heap. `Frame` (224 bytes), `EcmascriptFunction` (96), `SlotNames` (32),
  `EnvironmentRecord` (168), `ObjectRecord` (208) and a job entry (160) kept their sizes;
  the library test `the_types_that_hold_a_script_or_module_keep_their_sizes` holds them.
  `ScriptOrModule::module()` and the variant `Module` carry `cfg_attr(not(test),
  expect(dead_code))` until `story:module-linking-and-evaluation` makes the first module
  frame and deletes both.
- `ModuleRecord` (112 bytes): the `pub(crate)` fields `realm`, `compiled`, `templates`,
  `status`, `loaded: Vec<Option<Handle>>` (one entry for each request, in the order of the
  code's requests), `visited_by`, `link: LinkState`, `namespace`, `async_eval`,
  `import_meta`, `synthetic`; `host_defined` is private and read through `host_defined()`.
  `LinkState`, `NamespaceState`, `AsyncState`, `ImportMetaState` and `SyntheticState` are
  empty structs with a `trace` the record's trace calls, each in the file of the story that
  fills it (`link.rs`, `namespace.rs`, `async_eval.rs`, `import_meta.rs`, `json.rs`);
  `module/dynamic.rs` holds `continue_dynamic_import`, which faults until
  `story:dynamic-import` writes it.
- The graph's promise is made and settled with no call: a promise object of the current
  realm's `%Promise.prototype%` (`new_promise_object`), rooted in the graph's state,
  settled by `fulfill_promise` and `reject_promise` (`crates/swell/src/ops/promise.rs`).
  The draft's NewPromiseCapability and its two resolving functions are `!` calls that no
  code but the loader reaches. So `load_requested_modules` answers no `Throw` at any
  `reentry_depth` (HOST-39), no step is spent for the settle, and a script that patched
  `Promise` changes nothing. `Capability` is `{ promise: Root }` and holds no resolving
  function; `LoadPayload` is `{ Graph(Rc<GraphLoadingState>), Dynamic(Capability) }`.
- A walk of the loader never nests (HOST-59, whose words changed with this unit). A finish
  made by host code that a walk called (the hook `host_load_imported_module`, and what it
  runs) leaves its ContinueModuleLoading on `Agent::load_left`; the walk takes the list
  when the host code returns to it, the finishes in their order, each with its whole
  subtree before the next and all before the next request of the module whose hook call it
  was. A finish with no walk below (`Agent::walking` false) runs its walk before it
  returns. Nothing of a load counts against `reentry_depth`. For a host that finishes,
  inside a hook call, only the request of that call, the hook calls come in the order of
  the draft's recursion; a host that finishes several requests in one hook call, or reads
  the graph after its finish in the same call, sees the hook calls and the effects of
  those finishes after its call returns. `load_requested` (the engine's
  LoadRequestedModules) starts a walk and is reached only where none runs.
- Steps and bytes: one step for each module visited, one for each request read and one for
  each module that becomes `Unlinked`, each charged before it is spent; a graph of three
  modules in a chain loads at 7 steps. The work stack, the list of continuations, the
  graph's record with [[Visited]], [[LoadedModules]] and the copy of a request's specifier
  and attributes are charged to the memory budget. A call that a budget ends leaves the
  graph in one of two states: every module `New`, the promise pending and the graph ended
  (HOST-76), or every module `Unlinked` and the promise fulfilled; a rejection likewise
  (pending, or rejected with the value).
- Entry points: `Agent::parse_module`, `load_requested_modules`,
  `finish_loading_imported_module`, `module_host_defined`, `requested_modules`,
  `module_status`; on `Cx` and `HookCx` `parse_module`, `finish_loading_imported_module`,
  `module_host_defined`, `requested_modules`, `module_status` and, beyond the text above,
  `module_ref` (the scoped handle of a `Module` the host kept; the design names it now).
  `load_requested_modules` is the agent's alone. `FinishError` (168 bytes) hands the
  request back; `FinishErrorKind` is `Faulted`, `StaleHandle`, `ForeignHandle`,
  `ModuleMismatch` or `NotJsonModule`. `FaultPoint::ParseModule`.
- Tests of the requirements: HOST-39, HOST-56 to HOST-63, HOST-67, HOST-76, HOST-138 and
  HOST-153 (13 lines of `conformance/host/requirements.txt`; 20 lines stay pending for
  slice 11). The test of HOST-59 is
  `host_59_a_finish_under_a_walk_continues_when_the_hook_returns_one_outside_before_it_returns`
  (the text above names its first form). HOST-157 stays pending until a module links.
- The runner (`crates/test262/src/run.rs`, `run_module`): a case with the flag `module` is
  parsed by `parse_module`; a parse negative is judged by `parse_judged`, which passes on an
  error of the grammar alone (a refusal of a held construct and the nesting limit fail the
  run); otherwise the graph is loaded and the run fails on the line `a module run is not
  linked before story:module-linking-and-evaluation` (`NOT_LINKED`), which that story
  replaces, with the expectation of `loads.js` in `a_fixture_is_loaded_and_is_no_case`.
  The loader (`crates/test262/src/host.rs`: `load`, `resolve`, `ModulePath` as the
  module's [[HostDefined]], `ModuleCase`) resolves `./` and `../` against the referring
  file inside the case's directory, keeps one module for each path, finishes every load
  inside the hook, and rejects a specifier that leaves the case's directory. Fixture trees:
  `modules-load` (3 cases, with a `features.txt`, which every tree needs) and
  `module-cases` (15 cases).
- Outside the writes of the text above, by a ruling of the coordinator: the counts of the
  fixture tree `crates/test262/tests/fixtures/tree` in
  `crates/test262/tests/{expected,runner,sections}.rs` and
  `crates/test262/tests/fixtures/{expected,expected-changed-count}.txt`.
- `crates/swell/tests/fuzz.rs`: the three module operations take one share of each roll (1
  of 25 at the top level, 1 of 37 of a `Cx`, 1 of 13 of a `HookCx`); the eight parts of
  `fuzz::host_3_` take 0.66 to 1.08 CPU seconds each alone in the default mode.
- Not done: the lists `Agent::scoped_scripts` and `Agent::scoped_modules` are not charged
  (`story:the-scoped-lists-of-an-entry-are-charged`, a draft).

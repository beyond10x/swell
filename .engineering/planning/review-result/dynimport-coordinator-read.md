---
format: aep.planning-md/3
id: review-result:dynimport-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit dynimport after two adversary passes: ready to merge'
relations:
- reviews: story:dynamic-import
revision: 1
---
Coordinator's read of the unit `dynimport` (`story:dynamic-import`, wave big-3, slice 11,
order 6) after two adversary passes and two corrections, 2026-11-29. Verdict: ready to
merge into the wave branch.

What the unit is. `import()` parses everywhere (`swell_syntax::HOLDS` is empty), compiles
to one instruction, `ImportCall`, and runs EvaluateImportCall and ContinueDynamicImport
(`crates/swell/src/module/dynamic.rs`): a pending promise, the specifier's `ToString` and
the options read with every error a rejection, the load hook called with a request whose
`is_dynamic()` is true and whose referrer is the active script or module or the current
realm, and after the finish the load, link and evaluation of the module's graph, the
promise settled with the namespace. HOST-55, HOST-65 and HOST-66 have their tests. The
test262 runner loads a dynamic request of a script or of a realm beside the case's file,
and its clock moves.

The branch `impl/dynimport`, base `11b6b0bc`, head `1d20b1e3`, three commits; 52 files,
4,058 lines added and 310 removed, of them 18 files under `crates/swell/src` with 1,206
lines added and 113 removed:

- `6aa74c17`, the unit's work (43 files, 2,236 lines added and 285 removed).
- `d3fea74b`, correction 1 (16 files, 1,480 lines added and 116 removed).
- `1d20b1e3`, correction 2 (5 files, 436 lines added and 3 removed).

Pass 1 (on `6aa74c17`): red, 14 new cases, 2 failing, 9 findings (8 of the unit, 1 older),
18 mutants planted, of which 6 passed the unit's 13 tests. The failing cases: an `import()`
in eval code or in a `Function` body that a promise job calls with no frame of its own got
the realm as its referrer, where the draft gives the script that queued the job (the
job's ScriptOrModule was kept by the queue and read by nothing); and the entries of
collected scripts stayed in one list of the realm, so after 20 scripts that each made one
`import()` the next one spent 20 steps more and the heap kept 1,904 bytes more. The six
mutants: one specifier from two referrers found without its referrer; the options read
before the specifier's `ToString`; the trace of the loaded list; the trace of the module of
the settling closures; the trace of the active script of dynamic code; the step per frame
of the walk. The ninth finding was the unit's own: the story's check exited 1 on one case,
`await-import-evaluation.js`, which loops until `Date.now()` moved 100 ms, while the
runner's clock answered 0 at every read.

The coordinator's rulings, which correction 1 built:

1. GetActiveScriptOrModule reads the running job: when the frames above those below the
   running entry of the queue give nothing, the answer is that entry's ScriptOrModule, and
   the realm only when that is empty or no job runs. A promise job's component is what was
   active when it was queued; a host microtask has none.
2. An entry of [[LoadedModules]] lives as long as its referrer: a script record and a
   module record each hold their own list in a box, made at the first such request and
   freed with the record, its bytes given back; the realm keeps a list for its own calls
   only. The record's trace keeps the modules of its entries alive. No constant of an
   older test is edited.
3. The adversary's 14 cases join the unit.
4. The runner's clock answers 0 at the first read of a run and 1 ms more at every read
   after, one count for every realm of the run. The operator chose this over moving the
   one case to the list of cases closed later; the adversary's probe of this clock read
   no run failing anew over 1,238 runs that read the clock, and 2 passing anew (the case
   named above, in both modes).
5. Each test binary's own count in the report.

A departure from the story's text that stands: an attribute key the host does not list in
`SUPPORTED_IMPORT_ATTRIBUTES` rejects the promise of an `import()` with a `TypeError` and
no hook call (the pinned draft, EvaluateImportCall), where the story named a `SyntaxError`
as a static request gives it (HOST-58). The test is
`an_unsupported_attribute_rejects_with_a_type_error`.

Pass 2 (on `d3fea74b`): no failing case among 9 new ones; the nine findings of pass 1
closed and the six mutants each failing a test of the unit. Four findings: the report said
a script record keeps its size, and it is 80 bytes where it was 72; a mutant that leaves a
module's own list out of its trace passed the unit's 29 tests; a mutant by which a host
microtask keeps the component of the job around it passed them; a queued job's component
left out of the trace failed the unit's tests only with a collection at every safe point.
The adversary's cases fail each of the three mutants.

Correction 2 (`1d20b1e3`), read by the coordinator in place of a third pass, in `git diff
d3fea74b..1d20b1e3`:

- Under `crates/swell/src` two files change, 8 lines added and 2 removed: a doc comment of
  `module/dynamic.rs` and one of `module/mod.rs` that now give both sizes, and one
  assertion in the library test
  `module::sizes::module_record_and_link_state_keep_the_reported_sizes`, which states 80
  bytes for a script record beside the 296 of a module record. The script record stays at
  80: one pointer for its list and nothing more until its first `import()`. The tests that
  state a room (HOST-189 and HOST-190 with 3 KiB among them) pass unchanged.
- The 9 cases of pass 2 are tests of the unit under its own names, 373 lines added to
  `dynamic_import.rs` and none removed; the assertions are those the adversary wrote
  (checked against its text). `dynamic_import::` has 38 tests.
- Each mutant, planted alone against the whole filter `dynamic_import::` in the default
  mode, fails a named test: a module's own list not traced
  (`an_entry_is_kept_while_its_script_or_module_lives`), a host microtask keeping the
  outer job (`a_job_queued_by_a_host_microtask_has_no_script`), a queued job's component
  not traced (`a_script_held_only_by_its_queued_job_outlives_a_collection`), the job's
  component not read (5 tests).
- `json_modules::a_json_request_of_import_takes_only_a_json_module` holds a request with
  `type: "json"` made by `import()`: finished with a source text module the finish answers
  `NotJsonModule` (HOST-64) with the request handed back and the promise stays pending
  through a checkpoint; finished then with a JSON module it fulfils with a namespace whose
  one export `default` is the value; an `import()` without the attribute finished with a
  JSON module takes it. None of the three differs from a static request.
- The doc comment of the runner's kept modules (`crates/test262/src/host.rs`, `loaded`)
  says why a handle can outlive its module now that a script's list goes with the script,
  and that a handle carries the generation of its slot, so the read before each use
  answers an error for a stale one and the file is parsed anew. No code changes there.

The acceptance, on `1d20b1e3`. The test binary of the crate `swell` runs 2,048 tests in
the default mode and 2,020 with a collection at every safe point, all passed (2,009 in the
default mode on the base); its library tests 307 and 303; `swell-test262 --test main` 77; clippy
and the formatter exit 0; `sh taskfiles/test-main.sh check` exits 0;
`host-requirements-check` reads `225 requirement(s), 225 line(s): 207 test, 18 pending`.
On `d3fea74b`, from which the head differs in tests, doc comments and one assertion: `swell-syntax
--test main` 133, `swell-compiler --test main` 38, `task test-realm-sizes` 0 runs red, and
the story's part run `test262-slice 11 496 906 0 0 496 496 0 0` with the check `passed 794
bound 794 B 311 F 483 R 0`, exit 0. The step sweep of the unit read 0.54 to 0.55 CPU
seconds alone in the default mode; no other test of the unit read over 0.10.

Left as it is. No test holds the sorting of several attributes of one `import()`: no test
host names two keys, and a second host type would compile the engine once more in the
test binary. Not attacked and not held: a finish made from another agent, a JSON module or
a `type` mismatch through the runner's host, and runner cases in nested directories. The
test of the ESS target has no load whose referrer is an `import()`; it goes to the story
that closes the slice's conformance.

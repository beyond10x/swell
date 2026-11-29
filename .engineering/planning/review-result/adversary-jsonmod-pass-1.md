---
format: aep.planning-md/3
id: review-result:adversary-jsonmod-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit jsonmod: red, 11 cases, 1 failing, 11 findings, 3 mutants the tests miss'
relations:
- reviews: story:json-modules
revision: 1
---
Adversary pass 1 on the unit jsonmod of wave big-3, on impl/jsonmod at 69d920d5 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

The unit is red: one of my cases fails (HOST-75, the unit's open point (a)). On top of that, three charges or invariants and the second early pass have no unit test that goes red when they are removed.

```
unit: jsonmod
verdict: red
cases: executed 5→15 (json_modules), 37→38 (run::), red 1
origin: introduced 10, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/jsonmod/adversary-1
needs-coordinator: yes
```

**Findings**

1. **HOST-75 broken.** Red case `adversary_host_75_a_terminated_link_leaves_a_json_module_unlinked` (json_modules.rs:1129); it fails at :1185 in both modes.
   - At 9 steps the JSON module is left `Linked` while the root and `m.js` go back to `Unlinked`.
   - `evaluate_module(json)` then answers Fulfilled and the JSON module becomes `Evaluated`. A second `link(root)` answers `Terminated(StepBudget)`.
   - A larger budget can't be tried on the same agent: `Limits` are fixed at `Agent::new`.
   - Cause: json.rs:93 sets `Linked`; link.rs:422 never puts a synthetic module on the list it undoes.
   - Reached by `Agent::link`. Origin introduced. The fix needs link.rs or the HOST-75 wording, both outside the story.
2. **UTF-8 copy charge has no test.** Mutant M2 (json.rs:188, copy made without a charge) leaves all 6 of the unit's tests green. My `adversary_the_utf8_copy_is_charged` goes red: least room for UTF-8 and UTF-16 both 53,840 bytes, against 150,004 and 53,840 without the mutant. Origin introduced.
3. **Credit of the parser's charges has no test.** Mutant M3 (parse.rs:293, credit removed) leaves the unit's lib and json_modules tests green. My `adversary_parse_json_module_leaves_no_charge_behind` goes red: 7,629,111 bytes after against 7,625,415 before. Origin introduced.
4. **"Environment made once" has no test.** Mutant M7 (json.rs:86, a new environment at every link) leaves all unit tests green, `two_imports_of_one_json_module_share_one_value` included. My `adversary_an_importer_linked_before_a_relink_reads_the_value` goes red. Origin introduced.
5. **Second early pass not held in the runner.** Mutant M5 (json.rs:73, every name resolves) leaves `run::a_json_module_loads_its_value` (run.rs:1055) and `the_module_cases…` green. The start facts asked a runner test to hold each reason. My `named.js` in `adversary_json_modules_load_by_path_and_kind` goes red ("the graph linked; a SyntaxError was expected at resolution"). Origin introduced.
6. **Design text out of date.** `docs/design/engine.md:3732` says "`.json` is a JSON module" and "one module per resolved path". The runner now picks the kind by the `type` attribute and keeps one module per path and kind, as the story asks. The design file is the coordinator's. Origin introduced.
7. **Error message names JSON.parse.** A JSON module that is not JSON throws "JSON.parse: the text is not JSON at code unit N" (parse.rs:332); my comparison test confirms the text is identical to `JSON.parse`'s. Unit's open point (b). Origin introduced.
8. **Dead field.** `RunnerHost::load_cause` is never set; its branch at test262 `run.rs:738` is dead. Unit's open point (c). Origin introduced.
9. **Charge order differs from `JSON.parse`.** For UTF-8, `copied_source` (json.rs:188) counts and copies the text and charges memory before the step per code unit. `JSON.parse` charges the steps first. So a text over both budgets ends in `MemoryBudget`, not `StepBudget`.
   - Where the new entry grows a buffer with no charge: `scoped_modules.push` (host/mod.rs:514). It copies the same pattern in `scoped_parse_module` (:428).
   - Origin introduced.
10. **Fuzz draws changed.** `op_module` went from below(6) to below(7) (fuzz.rs:2388), the `Cx` module operation from below(5) to below(6), the hook's from 12+below(3) to 12+below(4).
    - Each old operation is drawn less: 1/6 to 1/7, 1/5 to 1/6, 1/3 to 1/4 of its share.
    - Every fixed seed that reaches a module draw follows a new stream from there, so the old sequences are lost.
    - Origin introduced.
11. **Departure from the draft.** The draft's Link (`#sec-smr-Link`) makes a new environment at every Link; the unit keeps the first. A script can see this only in one place: an importer evaluated earlier, while another graph has linked the module but not evaluated it. The draft reads `undefined` there, the engine reads the value. Initialization at link and the value set at Evaluate match the draft; no script can see the difference, since the importer's body always runs after the JSON module's visit. The departure is written only in the json.rs header comment (json.rs:23), not in the design. Origin introduced.

**Other answers to the brief**
- **Same as `JSON.parse`:** both entries give the same answers for every case I listed in attack 1: escapes, lone surrogates (escaped and raw UTF-16), `-0`, `1e400`, `1E-400`, a long digit string, BOM, U+00A0, U+2028, an empty text, trailing commas, comments, duplicate keys, `__proto__`, and nesting at 1000 and 1001. The JSON parser has no nesting limit, so neither entry fails at depth.
- **No code runs, right realm:** patched `JSON.parse`, setters and `Object.defineProperty` are never called. Values and the thrown `SyntaxError` belong to the realm given.
- **Request without `type` finished with a JSON module:** answers `Normal(())`. The draft and the design are silent on this.
- **Same specifier with and without `type`:** two requests, two hook calls, two modules. `type` written twice is a parse error. `type: "css"` reaches the hook. An unsupported key rejects the graph and calls no hook.
- **Export paths:** `export *` re-exports neither `default` nor a key of the value; `export { default as j }` works.
- **JSON module on its own:** link and evaluate are refused while it is `New`; a second `evaluate_module` returns the same promise.
- **Library diff:** 362 added lines under crates/swell/src read. No `unsafe`, no new dependency, no unchecked index or overflow; `unwrap` only inside the `#[cfg(test)]` module.
- **test262 cases:** all 10 cases read; 8 run assertions, 2 are negatives with `$DONOTEVALUATE`. The 3 planted copies fail and their unplanted twins pass.

**Mutants** (all put back; `git status --short` shows only my cases)

| mutant | unit test that went red | survives the unit's tests? |
|---|---|---|
| M1 parse.rs:289, no step per code unit | lib `a_json_module_spends_a_step…` | no |
| M2 UTF-8 copy uncharged | none | yes (finding 2) |
| M3 parser charges not credited | none | yes (finding 3) |
| M4 HOST-64 check never refuses | `host_64…` | no |
| M5 every name resolves | `a_json_module_exports…` (runner tests stay green) | no (finding 5) |
| M6 evaluate sets no value | exports, two_imports | no |
| M7 new environment at every link | none | yes (finding 4) |
| M8 parse not in the realm given | `an_invalid…` | no |
| M9 MemoryBudget swallowed | `a_large…` | no |
| M10a invalid JSON loads as `{}` | `run::a_json_module_loads_its_value` | no |
| M10b `type: "json"` served as source text | `run::a_json…`, `the_module_cases…` | no |
| M11 panic in `Agent::parse_json_module` | misuse host_31, host_45, host_48; fuzz base, parts 2, 4, 5, 6, 8 | no |
| M12 panic in `Cx::parse_json_module` | misuse host_30, host_31; fuzz part 6 | no |
| M13 panic in `HookCx::parse_json_module` | misuse host_30, host_31; fuzz parts 3, 8 | no |

**Cases added** (uncommitted)

In `crates/swell/tests/json_modules.rs`:
- `adversary_parse_json_module_answers_as_json_parse`
- `adversary_parse_json_module_runs_no_script_code`
- `adversary_a_json_module_is_of_the_realm_given`
- `adversary_parse_json_module_leaves_no_charge_behind`
- `adversary_the_utf8_copy_is_charged`
- `adversary_a_json_module_through_export_star_and_a_reexport`
- `adversary_a_json_module_alone_loads_links_and_evaluates`
- `adversary_host_75_a_terminated_link_leaves_a_json_module_unlinked` (red)
- `adversary_one_specifier_with_and_without_type_json_is_two_requests`
- `adversary_an_importer_linked_before_a_relink_reads_the_value`
- helpers `adv_*`

In `crates/test262/tests/run.rs`:
- `adversary_json_modules_load_by_path_and_kind`, with the fixture tree `crates/test262/tests/fixtures/adversary-json/` (13 cases, 6 fixture files)

**Commands and results**
- `json_modules::` filter: 15 run, 14 passed, 1 failed (the HOST-75 case), in both modes.
- Acceptance filter (modules, builtins_json_parse, misuse, fuzz::host_3_): 125/125 default, 125/125 collect.
- `--lib`: 299/299 default, 295/295 collect.
- `swell-test262 --test main`: 74/74. `host_types::`: 31/31.
- host-requirements-check: `224 requirement(s), 224 line(s): 199 test, 25 pending, 0 omitted`, exit 0.
- `slot task host-surface-check`: exit 201, `3 of 57 changed name(s) since 0.12.0 not named` (the three `parse_json_module` names).
- `slot --timeout 30m task clippy`: exit 0. `cargo fmt --all -- --check`: exit 0. `sh taskfiles/test-main.sh check`: exit 0.
- `find` commands: 2 and 2. `grep -c '^HOST-64 pending slice 11$'`: 0. `^HOST-64 test`: 1. `git grep 'is not loaded before story:json-modules'`: nothing. No `Cargo.toml` or `Cargo.lock` change.

**Timings** (CPU seconds, least of 3 rounds, on the build node)
- Unit's tests: the largest is `a_large_json_module_ends_in_memory_budget`, 0.105 default and 0.112 collect; the others 0.008–0.011 default.
- `run::a_json_module_loads_its_value`: 0.016 CPU, 0.016 s wall.
- Fuzz parts in the default mode: 0.640, 0.771, 0.906, 0.906, 0.833, 0.746, 0.842, 0.830. All under 1.5 and within 0.025 of the unit's after-table.
- My tests over 1 s: `adversary_parse_json_module_answers_as_json_parse` 3.16 CPU in the collect mode (0.047 default). Sum of my tests: 1.18 default, 4.60 collect.
- A first version of that test with a 10,000-deep array timed out at 60 s in the collect mode. The collect mode collects at every instruction, and the script looped over the deep value; that is the test's cost, not the unit's. I shrank the test.

**Rule breach on my side:** I edited `json_modules.rs` once while a pool job of mine was running. The job only read the file, and its checksum after the job matched the edit.

**Not attacked:** dynamic import, namespace objects of a JSON module, the stack lane, `test-realm-sizes`, `task slow`, a test262 part run of my own (I relied on the unit's `part.log` and check line), the `Interrupted` path, and stale or foreign realms beyond what `misuse.rs` already covers.

```findings
- file: crates/swell/src/module/json.rs
  line: 93
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'A link that ends in Terminated after it reached a JSON module leaves that module Linked while HOST-75 asks Unlinked, and evaluate_module then evaluates it alone (red case adversary_host_75_a_terminated_link_leaves_a_json_module_unlinked)'
- file: crates/swell/src/module/json.rs
  line: 188
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Removing the memory charge of the UTF-8 copy leaves every test of the unit green, only adversary_the_utf8_copy_is_charged goes red'
- file: crates/swell/src/builtins/json/parse.rs
  line: 293
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Removing the credit of the parser charges in json_parse_module_text leaves every test of the unit green, only adversary_parse_json_module_leaves_no_charge_behind goes red'
- file: crates/swell/src/module/json.rs
  line: 86
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Making a new environment at every link of a JSON module leaves every test of the unit green including two_imports_of_one_json_module_share_one_value, only adversary_an_importer_linked_before_a_relink_reads_the_value goes red'
- file: crates/test262/tests/run.rs
  line: 1055
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'No runner test of the unit holds the link SyntaxError reason of json-named-bindings.js, since with every name resolving the runner tests of the unit stay green and only the adversary named.js case fails'
- file: docs/design/engine.md
  line: 3732
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'The design says a .json file is a JSON module and one module per resolved path, while the runner now chooses the kind by the type attribute and keeps one module per path and kind'
- file: crates/swell/src/builtins/json/parse.rs
  line: 332
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The SyntaxError of a JSON module that is not JSON names JSON.parse in its message, the same text as JSON.parse'
- file: crates/test262/src/run.rs
  line: 738
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'RunnerHost load_cause is never set since the unit, so this branch and the field are dead'
- file: crates/swell/src/module/json.rs
  line: 188
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'A UTF-8 source is counted and copied with its memory charged before the step per code unit, the reverse of JSON.parse, and scoped_modules grows with no charge as in scoped_parse_module'
- file: crates/swell/tests/fuzz.rs
  line: 2388
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The module draws widened from 6 to 7, 5 to 6 and 3 to 4, so each old module operation is drawn less often and every fixed seed that reaches a module draw follows a new sequence from there'
- file: crates/swell/src/module/json.rs
  line: 23
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Unlike the draft Link the environment of a JSON module is not made again at a later link, a departure written only in the module comment and not in the design'
```

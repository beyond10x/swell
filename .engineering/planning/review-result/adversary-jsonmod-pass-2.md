---
format: aep.planning-md/3
id: review-result:adversary-jsonmod-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit jsonmod: red by 1 warning and 4 notes, 7 cases, none failing, 1 mutant the tests miss'
relations:
- reviews: story:json-modules
revision: 1
---
Adversary pass 2 on the unit jsonmod of wave big-3, on impl/jsonmod at 96b4b8f5 (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

unit: jsonmod
verdict: red
cases: executed 18→25, red 0
origin: introduced 4, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave3/jsonmod/adversary-2
needs-coordinator: yes

The code does what rulings 1, 3, 4 and 6 ask. All 25 cases pass on `96b4b8f5` in both collection modes, plus every acceptance run I did. I gave red for one reason: one rule of ruling 1 has no test of the unit's. A mutant that breaks it passes all 16 of the unit's tests, and only my new case catches it. The coordinator decides whether to take my cases and whether to add one sentence to the docs (finding 2).

**Findings**
1. **Ruling 1's "a JSON module linked before the call is not touched" has no unit test** (warning, introduced).
   - Mutant: the status check at `link.rs:427` removed, so every JSON module the walk reaches is pushed onto the undo list.
   - It passes all 16 of the unit's tests. Only `adversary2_a_json_module_linked_before_stays_linked` fails (json_modules.rs:1530): another graph had linked the JSON module, and a terminated link set it back to `Unlinked`.
2. **After a link throws, a JSON module the call made `Linked` stays `Linked`** (note, introduced).
   - The root and the modules on the stack go back to `Unlinked`; a module whose component was linked stays `Linked`. This matches the spec (Link step 4 resets only the stack). A second `link` throws the same error and leaves the same statuses.
   - Neither engine.md decision 3 "Modules" item 2 nor `link.rs` "Termination" (line 39) says this for a JSON module. "Modules whose component was linked stay `Linked`" covers it only if a JSON module counts as its own component.
3. **The "push before the link" mutant is equivalent** (note, introduced).
   - All 22 `json_modules` tests pass under it. When the module is pushed it is still `Unlinked`, so the undo writes `Unlinked` over `Unlinked`.
   - No test can tell it apart, so this is not a gap.
4. **The comparison test's doc mentions a nesting limit that does not exist** (note, introduced).
   - json_modules.rs:665 says "at and past the parser's nesting limit of `limits()`". The JSON parser has no nesting limit (parse.rs:9-10), and depths 1000 and 1001 both parse.
   - The wording came from my pass-1 case and the unit kept it.
5. **A dropped `HostBytes` is credited only at the next collection or host charge** (note, pre-existing).
   - An allocation over the budget ends in `MemoryBudget` without crediting it first. My sweeps failed in the default mode until they collected after `drop(eaten)`; in the collect mode they passed.
   - This is engine behaviour, not this story's.

**Pass-1 findings**
1. HOST-75 (JSON module left `Linked`): closed. `link.rs:427-432`, held by the unit's two host_75 tests and my stride-1 sweeps.
2. M2 (UTF-8 copy charge untested): closed. `the_utf8_copy_is_charged`, :964.
3. M3 (parser credit untested): closed. `parse_json_module_leaves_no_charge_behind`, :907.
4. M7 (environment made once untested): closed. `an_importer_linked_before_a_relink_reads_the_value`, :1442.
5. M5 (runner did not catch it): closed. run.rs:1233.
6. engine.md runner text: closed. The paragraph says what host.rs does: the attribute picks the kind, `css` gets a TypeError, no attribute means source text, one module per path and kind.
7. "JSON.parse:" message for a module: closed.
   - All 13 `json_syntax_error` sites (parse.rs:366 to :781) format with `parser.caller`.
   - The RangeError at :723 names no caller, for both callers. The `JSON.rawJSON` message at :1098 is reachable only from `json_raw_json_with`.
8. `load_cause`: closed. `grep -rn load_cause crates` prints nothing; run.rs lost only the branch and its doc sentences, host.rs only the field.
9. Charge order: stands by ruling.
10. Fuzz draws: stands by ruling.
11. Draft Link departure only in a code comment: closed. Item 2 matches the code: json.rs reuses the environment, and the undo in `link.rs` resets the status only.

**Attack 1: my cases as the unit took them**
- **Runner case:** diffs from my saved copy only in the renames and the `JSON module` prefix. The fixture tree is byte-identical apart from comment lines.
- **The 10 swell cases:** the assertions, bounds and expected notes are the same as pass 1.
- **The two folded unit tests:** what `a_json_module_exports_its_value_as_default` lost is still held:
  - the empty `requested_modules` check at :1107;
  - `evaluate_module` of the JSON module (same promise, fulfilled, no error) at :1081-1104.
  - `an_invalid_json_module_answers_a_syntax_error` keeps its assertions with `script()`.
- **Comparison test:**
  - It still compares all 40 texts by their answer, and the two messages by their tail (:710-715).
  - Values are compared for texts under 1,000 units, as in pass 1; the deep texts were never value-compared.

**Ruling 1 details**
- **Termination inside `SyntheticState::link`:** the module stays `Unlinked`, and the heap bytes after a collection equal those before the call at every room.
  - The last 16 rooms end in the environment's charge: with the reserve removed, exactly 16 rooms end the link.
- **Interrupt:** it can only be hit at the start of `link`, because no code runs inside the walk to set it. There it ends in `Terminated(Interrupted)` with the module `Unlinked`, and the next link links.
  - The undo handles every `Terminated` reason the same way (link.rs:310).
- **After an undone link:** the next link links everything and the importer reads the value.
- **"Environment made first" after an undo:** cannot be observed, because no importer keeps the first environment once the graph is undone. M7 covers the relink case.

**Mutants** (each run once on `json_modules::` in the default mode, then put back and md5-checked)

| mutant | result | tests that fail |
|---|---|---|
| undo removed (link.rs:427 `if true`) | 5 fail | unit: :1185, :1248; mine: 3 |
| reserve removed (link.rs:430) | 6 fail | unit: `a_json_module_alone…` and the comparison test (:241, EngineFault), sweep :1336; mine: 3 |
| push before link | 22 pass | equivalent (finding 3) |
| status check removed | 1 fails | only mine, :1530 (finding 1) |
| ruling 6: no-`type` request refuses a JSON module | 1 fails | `host_64…` :365 |

**Cases added (uncommitted)**
- `crates/swell/tests/json_modules.rs`, 6 tests:
  - `adversary2_host_75_the_unit_sweep_at_a_stride_of_one` (the unit's sweep graph, both import orders, every byte of room)
  - `adversary2_host_75_a_json_module_reached_twice`
  - `adversary2_a_json_module_linked_before_stays_linked`
  - `adversary2_a_link_ended_inside_the_json_module_leaves_nothing`
  - `adversary2_a_link_error_leaves_the_json_module_linked`
  - `adversary2_the_position_is_the_same_for_both_callers` (BOM, raw surrogate pairs, a lone surrogate, the empty text; the same N through UTF-8 and UTF-16)
- Helpers: `adversary2_graph`, `adversary2_after_end`, `adversary2_after_link`, `adversary2_by_steps`, `adversary2_by_room`.
- `crates/test262/tests/run.rs`: `adversary2_a_rejected_load_is_judged_by_the_error_name`, with the new fixture tree `crates/test262/tests/fixtures/adversary2-rejected/` (6 cases). A missing file, a text that is not JSON, and `type: "css"` each pass the negative that names their error and fail one that names another.

**Commands**
- `json_modules::` default: `22 tests run: 22 passed`; collect: `22 passed`.
- `modules|builtins_json_parse|misuse|fuzz::host_3_` default: `125 passed`; collect: `125 passed`.
- `swell --lib` default: `299 passed`; collect: `295 passed`.
- `-p swell-test262 --lib --test main`: `84 passed`.
- `slot --timeout 30m task clippy`: exit 0. A first run exited 201 on my own case (`explicit_counter_loop`); I fixed the case and ran it again.
- `cargo fmt --all -- --check`: exit 0.
- `sh taskfiles/test-main.sh check`: `9 crate(s) … OK`.
- host-requirements-check: `224 requirement(s) … 199 test, 25 pending`.
- `task test-stack-profiles`: exit 0.
- `slot task host-surface-check`: exit 201. Its only complaint is `Agent::`, `Cx::` and `HookCx::parse_json_module` ("3 of 57 changed name(s) … not named").
- `git diff --name-only 1c35ca30..HEAD`: the story's writes, the files the rulings name, and the fixture trees. No `unsafe`, `unwrap`, `expect`, `panic!`, index or arithmetic operator in the library lines of `df4969c5..HEAD`; no manifest changes.

**CPU seconds, each test alone, 3 rounds, build node (32 cores)**

| test | mode | readings | bound |
|---|---|---|---|
| `parse_json_module_leaves_no_charge_behind` | default | 0.73 0.77 1.25 | 1.5 |
| `parse_json_module_answers_as_json_parse` | collect | 1.21 1.24 1.18 | 2 |
| `…reached_twice` | default / collect | 2.34–2.35 / 2.48–2.89 | — |
| `…stride_of_one` | default / collect | 1.80–1.83 / 1.79–2.06 | — |
| `…linked_before…` | default / collect | 1.20–1.28 / 1.44–1.67 | — |
| my other cases | both | ≤ 0.28 | — |

Both unit readings are under their bounds, and none of my tests is over 5 s.

**Not attacked**
- An interrupt in the middle of the walk: no test can trigger it deterministically.
- A separate text for each of the 13 parser error sites: they all go through one function, and 34 invalid texts went through both callers.
- Fuzz: `fuzz.rs` did not change.
- "Pushed once": cannot be observed; the status-check mutant is the observable form of it.

```findings
- file: crates/swell/src/module/link.rs
  line: 427
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: With the status check removed, a JSON module linked before the call is undone by a terminated link, and no unit test fails; only adversary2_a_json_module_linked_before_stays_linked catches it.
- file: crates/swell/src/module/link.rs
  line: 39
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: After a link that throws, a JSON module the call made Linked stays Linked, which neither engine.md decision 3 item 2 nor the Termination section of link.rs states for a JSON module.
- file: crates/swell/src/module/link.rs
  line: 430
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: Pushing the JSON module before its link is an equivalent mutant, because the undo writes Unlinked over a module that is still Unlinked.
- file: crates/swell/tests/json_modules.rs
  line: 665
  category: contract-drift
  severity: note
  verdict: NEEDS-CHANGE
  origin: introduced
  message: The comparison test's doc names a nesting limit of the JSON parser, which has none, and both deep texts parse.
- file: crates/swell/src/host/host_bytes.rs
  line: 44
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: A dropped HostBytes is credited only at the next collection or host charge, so an allocation right after the drop can still end in MemoryBudget.
```

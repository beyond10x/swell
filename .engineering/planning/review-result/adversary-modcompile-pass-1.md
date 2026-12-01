---
format: aep.planning-md/3
id: review-result:adversary-modcompile-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit modcompile: green, 11 cases, five mutants no test caught, the slot order against the design'
relations:
- reviews: story:module-code-compiles
revision: 1
---
Adversary pass 1 on the unit modcompile of wave big-3, on impl/modcompile at aae15afa (the unit's commit 05f2ea63..aae15afa), 2026-11-28.
The adversary's own report follows as it was given.

unit: modcompile
verdict: green
cases: executed 31→42, red 0
origin: introduced 6, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/modcompile/adversary-1 (scripts, logs, saved copies)
needs-coordinator: yes

The compiled code is correct for every form I tried, and all 11 of my cases pass on the unit's head. The gaps are in the tests. Five mutants that change behaviour pass all 31 of the unit's tests, and my cases catch each one. One more finding is a drift from the design text, and only the coordinator can settle it.

**Findings**

1. **No unit test compiles an exported declaration's code.** I made `export let a = 1`, `export const`, `export var` and `export class` compile to nothing (`crates/compiler/src/statement.rs:148`, adding `ExportDeclaration::Declaration(_)` to the "compile to nothing" arm). All 31 unit tests stay green. Mine catches it: `adversary_an_exported_declaration_compiles_as_the_declaration` (exit 100). It is reached by the most common module form. Introduced.
2. **The lexical and const marks on the module slot names are never checked.** These are the marks in `scopes[scope]` (`lib.rs:439`); no `.disasm` line prints them and no unit test reads them. Mutant A1 made every slot plain; mutant A5 made `*default*` of an expression plain (`resolve.rs:884`). Both pass the unit's tests. My `adversary_slot_marks_follow_initialize_environment` catches both. They decide which slots start uninitialized, which the linking story relies on. Introduced.
3. **A class slot's uninitialized state is not tested when a function reads it.** Mutant A2 makes the class slot plain (`resolve.rs:909`), so `f(); class C {} function f() { return C; }` reads `C` with an unchecked `GetEnv`. It passes the unit's tests; `adversary_a_class_read_from_a_hoisted_function_is_checked` catches it. Introduced.
4. **A read inside its own declaration is not tested.** Mutant A4 changes `end: node.span.end` to `node.span.start` (`resolve.rs:934`), so `let x = x;` and `const a = b, b = 1;` read without a check. It passes the unit's tests; `adversary_a_read_inside_its_own_declaration_is_checked` catches it. Introduced.
5. **The namespace paths are dead and untested.** These are `ModuleSlot::NamespaceImport` (`resolve.rs:827`), `ModuleImportName::Namespace` (`lib.rs:419`, `508`) and the disassembler's `import-namespace` and `namespace` text. No source reaches them, because the parser still refuses those forms, and no unit or library test does either. Mutant D6 (namespace slot changed to `Import`) passes the unit's tests. My `adversary_namespace_entries_compile_where_no_source_reaches` edits a parsed tree to reach them, and they compile correctly. Introduced.
6. **The slot order differs from the design text.** `docs/design/engine.md`, "Module records", item 3, says "the imports first, then the other names in source order". The code puts all `var` names before the lexical names (`resolve.rs:858`), so `let c; var a;` gives `a` the lower slot. Nothing depends on the order. The unit reported this deviation itself. Either the design text changes (a coordinator file) or the code computes the order. Introduced.

**Cases added** (uncommitted, all in `<trees>/swell-impl-modcompile/crates/compiler/tests/compile.rs`; none over 1 s; the sum is about 0.71 s):
- `adversary_slot_marks_follow_initialize_environment`
- `adversary_an_exported_declaration_compiles_as_the_declaration`
- `adversary_a_class_read_from_a_hoisted_function_is_checked`
- `adversary_a_read_inside_its_own_declaration_is_checked`
- `adversary_default_naming_only_for_an_anonymous_function_definition`
- `adversary_every_assignment_to_an_import_throws_after_its_value`
- `adversary_top_level_names_resolve_to_their_slots_from_every_depth`
- `adversary_a_script_and_eval_code_have_no_module_part`
- `adversary_namespace_entries_compile_where_no_source_reaches`
- `adversary_module_part_lines_stay_one_line`
- `adversary_ten_thousand_entries_stop_at_a_small_memory_limit` (0.626 s, the longest)

No `.js`/`.disasm` pairs and no `#[cfg(test)]` module were added. `git diff --stat` on `crates/*/src` is empty.

**What I checked that holds (no finding)**
- **Module environment, form by form:** checked against InitializeEnvironment, the slot kinds match the clause.
  - `var a; function a() {}` is refused by the parser ("lexical declaration of a conflicts…"), and so are two imports of one name ("duplicate lexical declaration of a").
  - Code at the top level does not see a function declared inside a block: `bf` compiles to `GetGlobal "bf"`.
  - A bare `import "n"` adds a request and no slot.
  - `import {a}…; export {a}` becomes an indirect entry `export "a" request 0 "a"`, with no local slot.
  - `export {a as b, a as c}` gives one slot and two local exports.
  - `export default (0, function(){})` keeps the empty name.
  - For `export default class { static name() {} }`, `MakeClassConstructor` comes before `DefineClassMethod "name"`.
- **The three corrections (brief item 2) are held**, though the report does not name the tests:
  - `an_import_slot_comes_before_every_local_slot` has the same 20 rows as `module_scope_against_the_draft_lists`.
  - `export_default_names_an_anonymous_function_default` covers the function, generator, async function, async generator and class forms.
  - Mutants that kill them: B1 (top-level functions left among the `var` names), B2a and B2b (imports reversed or left out), B3a and B3b (`*default*` renamed, or used for a named class).
- **Assignments to an import:** all 13 forms compile to `AssignConstEnv 0 0` after the right-hand side is evaluated (`??=` only on the nullish path). Import reads and `typeof` use `GetEnvChecked`. `typeof y` before `let y` is checked.
- **Direct eval in a module** compiles as it does in a strict script (`CallEval`, and named environments for block bindings). Reading module bindings by name is the linking story's work (its test `a_direct_eval_in_module_code_reads_an_import`).
- **`this` inside a top-level arrow** compiles to `This`. Line 123 of the linking story sets the module frame's `this` to undefined.
- **Scripts and the base sources are unchanged:** the 18 changed source files are all added `module-*` files. In `resolve.rs`, the lines changed in `resolve` (619) and `resolve_with` (signature, `lexical`, `body`, and `ast` = `r.ast`, which is `&script.ast`, line 590) are refactors. The nearest hunk ends at line 1032 and `Expr::NewTarget` is at line 2078.
- **Safety review:** I read about 900 added library lines and found no panic, `unwrap`, `expect`, unchecked index or overflowing arithmetic.
- **Slot count limit:** the slot count is bounded only by `checked_add`, which returns `TooMany("environment slots")`. A script's locals have the same bound, and the memory budget is reached first.
- **Equivalent mutants:**
  - C13 (credit on error) changes nothing, because the meter credits everything on a stop.
  - D5 (the duplicate-name check in `module_slot`) cannot be reached by a parsed tree.
  - So the refusal test has no mutant specific to it. It is killed only by mutants that stop the module compiling (B2b, B3a).

**Commands and results**
- `cargo nextest run --locked -p swell-compiler --test main adversary_probe_prints --no-capture` → exit 0. This was a temporary probe; I removed it.
- Timing probe, inside one pool job on the build node (removed afterwards); roughly linear:

  | Entries | Imports | Exports |
  |---|---|---|
  | 5k | 0.0378 s | 0.0473 s |
  | 10k | 0.0791 s | 0.1016 s |
  | 20k | 0.1729 s | 0.2529 s |

- `cargo nextest run --locked -p swell-compiler --lib --test main --no-fail-fast` (baseline with my cases) → `42 tests run: 42 passed`.
- `mutants.sh` (25 mutants, one pool job each; results in `adversary-1/mutants.out`):
  - Caught only by my cases: A1–A5 and D6.
  - Caught by the unit's tests: B1, B2a, B2b, B3a, B3b, C1, C3–C12 and C14.
  - Per named test: `a_module_binds_nothing_on_the_global_object` by C1, B1 and C7; `an_import_slot…` by B2a; `export_default_names…` by C3.
  - Per source:
    - import-bindings: B2a, C4
    - export-default-expression: B3a
    - export-default-anonymous-function: C5
    - export-default-anonymous-class: C6
    - hoisted-function: C7
    - lexical-and-var: C8, B3b
    - this-is-undefined: C9
    - assign-to-import: C10
    - export-from-compiles-to-nothing: C11
  - Per library test: capacity by C12; polls by C14.
  - Survived everything: C13 and D5, both equivalent.
- `sh docs/plan/slice-11/check.sh … .out/test262-base/runs.tsv .out/test262-result/runs.tsv` → `passed 985 bound 985 B 985 F 0 R 0`. The unit's `part-run.log` says `part: 985 files` and `no case of slice 11 in the part`.
- Acceptance on the unit's head, with my cases set aside (`accept.out`):

  | Command | Result |
  |---|---|
  | `-E 'test(/^compile::/)'` | `21 tests run: 21 passed` |
  | `--lib` | `10 tests run: 10 passed` |
  | `cargo nextest run --locked -p swell --no-run` | exit 0 |
  | `slot --timeout 30m task clippy` | exit 0, 0 warning or error lines |
  | `cargo fmt --all --check` | exit 0 |
  | `sh taskfiles/test-main.sh check` | exit 0 |

  - Counts read from git on HEAD: `#[test]` count 21, 286 files (268 on the base), 9 `tla -` lines.
  - No `unsafe` was added and no manifest or lockfile changed.
  - The diff touches only the story's files.
- Final run, with my cases put back and run through `cargo fmt -p swell-compiler` → `42 tests run: 42 passed`.

**Not attacked:** how the engine runs module code (no engine runs it yet), the CPU of the `collect-every-safe-point` mode, a part run of my own, and clippy on my added cases.

```findings
- file: crates/compiler/src/statement.rs
  line: 152
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Making export of a let, const, var or class declaration compile to nothing passes all 31 unit tests, since no source or test compiles the code of an exported declaration; adversary_an_exported_declaration_compiles_as_the_declaration catches it.'
- file: crates/compiler/src/lib.rs
  line: 439
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The lexical and const marks of the module slot names in scopes[scope] are printed by no disasm line and read by no unit test, so making every slot plain (or the default slot of an expression plain, resolve.rs 884) passes; adversary_slot_marks_follow_initialize_environment catches both.'
- file: crates/compiler/src/resolve.rs
  line: 909
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Making a class slot plain turns the read of a class from a hoisted function into an unchecked GetEnv and passes all unit tests; adversary_a_class_read_from_a_hoisted_function_is_checked catches it.'
- file: crates/compiler/src/resolve.rs
  line: 934
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Ending a top-level let or const at its start instead of its end makes let x = x read unchecked and passes all unit tests; adversary_a_read_inside_its_own_declaration_is_checked catches it.'
- file: crates/compiler/src/resolve.rs
  line: 827
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The namespace import slot kind and the Namespace import name of import and indirect entries are reached by no source and no unit test, so changing the namespace slot kind passes; adversary_namespace_entries_compile_where_no_source_reaches reaches them through an edited parsed tree and they compile correctly.'
- file: crates/compiler/src/resolve.rs
  line: 858
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The design text (engine.md, Module records, item 3) puts the imports first and then the other names in source order, while the code puts every var name before the lexical names, so let c; var a; gives a the lower slot; the design text (coordinator file) or the order needs to change.'
```

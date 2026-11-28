---
format: aep.planning-md/3
id: review-result:adversary-modcompile-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit modcompile: green, 2 cases, 15 mutants caught, three poll steps no test held'
relations:
- reviews: story:module-code-compiles
revision: 1
---
Adversary pass 2 on the unit modcompile of wave big-3, on impl/modcompile at 3c2f45bc (correction 1, the diff aae15afa..3c2f45bc, and what pass 1 left), 2026-11-28.
The adversary's own report follows as it was given.

unit: modcompile
verdict: green
cases: executed 42→44, red 0
origin: introduced 2, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/modcompile/adversary-2 (scripts, logs, saved copies)
needs-coordinator: no

All 6 findings of pass 1 are closed on head `3c2f45bc`. Two new findings, both introduced by the unit: three poll steps that no test of the head holds, and a wording note on the `const` mark of import slots. Both new cases pass on the head, and each new finding's mutant fails one of them.

**New findings**
1. **Three poll steps have no test on the head.** I removed each of these `m.visit()?;` lines in turn:
   - `statement.rs:100`, the loop over the module's items;
   - `lib.rs:495`, the local exports loop;
   - `lib.rs:503`, the indirect exports loop.

   Each mutant passes all 42 tests of the head. My `adversary2_the_loops_over_items_and_exports_poll` catches all three (exit 100 each). It compiles 12,288 `export {};` items, 12,288 local exports and 12,288 indirect exports. The rule "for every charge of a step … one test goes red when that charge is removed" is not met for these loops. Introduced.
2. **The comment for the `const` mark does not fit import slots.** `disasm.rs:41-42` defines `const` as `lexical` plus immutable, that is, "created uninitialized … until the body initializes it". The draft's InitializeEnvironment step 7 makes an import (CreateImportBinding, "record that the binding is initialized") and a namespace import (CreateImmutableBinding then InitializeBinding) already initialized at link time, and the body never initializes them. The code and the marks themselves are consistent: every import read is checked anyway. Only the comment needs a line for import slots. Introduced.

**The 6 findings of pass 1**
- **1, exported declaration: closed.** A3 fails `an_exported_declaration_compiles_as_the_declaration`.
- **2, slot marks: closed.**
  - A1 fails `slot_marks_follow_initialize_environment`, `namespace_entries_compile_where_no_source_reaches`, `disassembly_matches_for_each_source` (5 sources) and my new slot-line case.
  - A5 fails `slot_marks…`, `disassembly_matches…` (export-default-expression) and the slot-line case.
- **3, class slot: closed.** A2 fails `slot_marks…`, `a_class_read_from_a_hoisted_function_is_checked`, `disassembly_matches…` (lexical-and-var) and the slot-line case.
- **4, read inside its own declaration: closed.** A4 fails `a_read_inside_its_own_declaration_is_checked`.
- **5, namespace paths: closed.** D6 fails `namespace_entries_compile_where_no_source_reaches`. Its comment names `story:module-namespace-objects`, and it asserts both disassembly lines plus `import-namespace "ns" const`.
- **6, slot order: closed** by ruling 3 and `a94f6668`. More detail under item 4 below.

**Checks that hold (no finding)**
- **Item 1, the taken-over cases:** all 11 are kept with their sources and assertions unchanged, and two disassembly assertions now also check the mark. `marked_slots` reads the marks from `Code::scopes` (`is_lexical`, `is_constant`), not from the disassembly text. The odd-character case still has the literal `é` and U+2028, as my pass-1 file did.
- **Item 3, marks against the clause:** read in the pinned draft. IsConstantDeclaration is false for a function declaration, a class declaration and every ExportDeclaration, including `export default AssignmentExpression`. Step 24 initializes only functions (`funcObj`). So these marks are right: a nameless default function `plain`, the `*default*` of an expression or of a nameless class `lexical`, `var` and function `plain`, `let` and class `lexical`, `const` `const`. All 9 `.disasm` files match this.
  - Disassembler mutants that print a wrong mark for one kind all fail the head's tests: K1 import as `lexical`, K2 class as `plain`, K3 function as `lexical`.
  - A kind and its mark can disagree in the code, for example a `Var` slot marked lexical. Nothing refuses that, but the line prints the kind and the mark as they are, so a reader of the `.disasm` sees it.
- **Item 4, the design sentence holds.** Function slots sit among the lexical names at their source position (`function "h"` is slot 4, after `class "C"`). `*default*` sits at the position of its export item. Both are LexicallyDeclaredNames in the draft. O1 (`var` names sorted) fails `an_import_slot_comes_before_every_local_slot`. O2 (lexical names first) fails that test, `slot_marks…`, `a_module_binds_nothing…`, `disassembly_matches…` and the slot-line case.
- **Item 6, the other new mutants:** N4 removes the `Pop` after the `*default*` store (`statement.rs:169`) and fails `disassembly_matches…` (export-default-expression). N1 to N3 are finding 1.

**Cases added** (uncommitted, in `<trees>/swell-impl-modcompile/crates/compiler/tests/compile.rs`):
- `adversary2_slot_lines_carry_the_mark_of_every_kind` (0.006 s): the slot lines for every kind, including a nameless default function and a nameless class.
- `adversary2_the_loops_over_items_and_exports_poll` (0.446 s).

**Commands and results**
- Mutant run: `adversary-2/mutants.sh` (15 mutants, one pool job each, results in `adversary-2/mutants.out`). Every mutant exits 100, and `git status` afterwards shows only `M crates/compiler/tests/compile.rs`.
- On the head, with my cases set aside (`adversary-2/accept.out`):

  | Command | Result |
  |---|---|
  | `cargo nextest run --locked -p swell-compiler --lib --test main` | `42 tests run: 42 passed` |
  | `--lib` alone | `10 tests run: 10 passed` |
  | `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --no-run` | exit 0 |
  | `slot --timeout 30m task clippy` | exit 0 (`--all-targets -D warnings`, so the committed test file is included) |
  | `cargo fmt --all --check` | exit 0 |
  | `sh taskfiles/test-main.sh check` | exit 0 |

- Test times in that run: the per-test times of the 42 tests sum to 2.054 s, and the longest is 0.463 s. These are nextest's own wall times per test process; I did not measure CPU time.
- Final run with my cases in place: `44 tests run: 44 passed`. `cargo fmt -p swell-compiler -- --check` exits 0, and `git diff --stat -- crates/compiler/src` is empty.
- Diff and counts on the head:
  - `git diff --name-only 05f2ea63..HEAD`: the five `src` files, `tests/compile.rs`, the 18 `module-*` sources, and `docs/design/engine.md`.
  - The sources diff touches 18 files, all `module-*`.
  - `#[test]` count in `compile.rs`: 32; files in `crates/compiler/tests/sources`: 286; `tla -` lines: 9.
  - No `unsafe` added.

**Not attacked:** how the engine runs module code (no engine runs it yet), a part run (no Script's code changed), and CPU time on the workstation.

```findings
- file: crates/compiler/src/statement.rs
  line: 100
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'Removing the visit of the loop over the module items (statement.rs 100), of the local exports loop (lib.rs 495) or of the indirect exports loop (lib.rs 503) passes all 42 tests of the head; adversary2_the_loops_over_items_and_exports_poll catches each.'
- file: crates/compiler/src/disasm.rs
  line: 41
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The comment defines const as lexical and immutable, that is created uninitialized until the body initializes it, while InitializeEnvironment step 7 and CreateImportBinding create import and namespace bindings already initialized at link time and the body never initializes them; the comment needs a line for import slots.'
```

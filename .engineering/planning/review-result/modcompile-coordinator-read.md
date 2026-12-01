---
format: aep.planning-md/3
id: review-result:modcompile-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit modcompile after two adversary passes: ready to merge'
relations:
- reviews: story:module-code-compiles
revision: 1
---
Coordinator's read of the unit `modcompile` (`story:module-code-compiles`, wave big-3,
slice 11, order 2) after two adversary passes and two corrections, 2026-11-28. Verdict:
ready to merge into the wave branch.

What the unit is. `swell_compiler::compile_module` and `compile_module_with` compile the
tree of a module into a `Code` whose field `module` (`ModuleCode`) holds the layout of the
module environment (one slot per top-level name, each with its kind), the module requests,
the slot each import entry fills and each local export names, the indirect and star
exports, the functions InitializeEnvironment instantiates, and `async_slot`, `None` for
every module until top-level `await` is compiled. Every top-level name resolves to its
slot of the module environment and never to the global object; an assignment to an import
compiles to the `TypeError` of a `const`; `this` at the top level compiles to `undefined`;
`export default` stores into `*default*` and names an anonymous function definition
`default`. Import declarations and `export ... from` compile to nothing. No engine runs
the code yet.

The branch `impl/modcompile`, base `05f2ea63`, head `d8b43ad2`, four commits:

- `aae15afa`, the unit's work: 24 files, 1,633 lines added and 55 removed (6 files changed
  under `crates/compiler/`, 9 sources with their disassembly new).
- `a94f6668`, the coordinator's: item 3 of "Module records" in `docs/design/engine.md`
  says the slot order as the compiler makes it.
- `3c2f45bc`, correction 1: the 11 cases of pass 1 taken into the tests, the slot line of
  the disassembly with the mark of its slot, the 9 disassembly files written again.
- `d8b43ad2`, correction 2: the 2 cases of pass 2 taken into the tests, 2 more tests, a
  comment, and one line of library code: the loop of `resolve_module_with` that marks each
  binding of the module environment as captured visits each binding. The unit found it by
  reading all 19 loops of the module step over a list whose length a source sets; each of
  the 19 fails a test when its visit is removed (the unit's mutant run, every mutant with
  exit 100 and the tree put back).

Read by the coordinator: `resolve_module_with` of `crates/compiler/src/resolve.rs` whole
(the slots in the order of the steps 7, 21 and 24 of InitializeEnvironment; the three
places where `Module::scope` is completed from the tree: top-level function names taken
out of the var names, import bindings from the import entries, `*default*` from the
default export items), the diff of `crates/compiler/src/statement.rs`, and every removed
line of `resolve.rs`: `resolve_with` takes the body and the lexical names in place of the
script, with no change of what it does for a Script.

Pass 1 (on `aae15afa`): green, 11 cases, none failing, 6 findings. What stood: the module
environment form by form against InitializeEnvironment of the pinned draft; the three
completions of the scope, each held by a test and failing under a mutant; all 13 forms of
an assignment to an import throw after the right-hand side is evaluated; reads of an
import and `typeof` of one are checked; a Script and eval code have no module part and
the 268 sources of the base keep their disassembly; cost grows linearly to 20,000 imports
and exports, and 10,000 entries under a small memory limit end with the compiler's stop;
no panic, `unwrap`, `expect`, unchecked index or overflowing operator in about 900 library
lines read. What was found: five mutants that every test of the unit let pass (an
exported declaration compiled to nothing; the lexical and const marks of the slots; a
class slot read from a hoisted function; a read inside its own declaration; the namespace
paths, which no source reaches while the parser holds them), and the slot order against
the design text. Taken with correction 1; on the order the design text follows the code,
and a test holds the order.

Pass 2 (on `3c2f45bc`): green, 2 cases, none failing, 2 findings. The 6 findings of pass 1
are closed; the 11 cases were taken over with no assertion changed; the marks of the
slots are read from `Code::scopes` and agree with the clause for every kind (a nameless
default function plain; `*default*` of an expression or of a nameless class lexical);
function slots and `*default*` sit among the lexical names at their source position, as
the design sentence says. What was found: three poll steps that no test held (the loops
over the module's items, the local exports and the indirect exports) and the comment of
the mark `const`, which did not fit an import slot. Taken with correction 2.

The readings, on the build node, from the unit's and the adversary's runs:

- `swell-compiler --lib --test main`: 25 tests on the base (18 and 7), 46 on the head
  (36 and 10), all passed; the per-test times of the 42 tests of `3c2f45bc` sum to
  2.054 s, the longest 0.463 s.
- The part run over the guard list of the syntax, by the unit on `aae15afa`: `passed 985
  bound 985 B 985 F 0 R 0`; no case of slice 11 is in the part. No code a Script reaches
  changed after: the diff of `crates/compiler/src` from `aae15afa` to the head is the slot
  line of the disassembly, comments, a test of the library and the one visit inside
  `resolve_module_with` (read by the coordinator).
- `cargo nextest run --locked -p swell --no-run`, `cargo fmt --all --check`, `task clippy`
  and the check of the generated `tests/main.rs` exit 0 on the head.

What the read leaves open. The gate and the whole test262 run are read on the wave branch
after the merge, with the other unit of this order. The frame of a module body must have
`this` undefined, since an arrow function and a direct `eval` at the top level read the
frame's `this`: the story that makes the first module frame
(`story:module-linking-and-evaluation`) names it. The story's body gains a section on what
was delivered.

```findings
[]
```

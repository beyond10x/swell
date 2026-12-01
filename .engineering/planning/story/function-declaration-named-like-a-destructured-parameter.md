---
format: aep.planning-md/3
id: story:function-declaration-named-like-a-destructured-parameter
kind: story
status: active
title: A function with pattern parameters and a declaration named like a parameter parses and runs
summary: 'parse_script ends in EngineFault for function f(a,[x,y],b,[w,z],c){function b(){}}: fix in compiler/resolve.rs function_body; order 1; 1 case.'
relations:
- decomposes: epic:slice-19-staging
scope:
- confidence: inferred
  path: crates/compiler/src/function.rs
- confidence: cited
  path: crates/compiler/src/resolve.rs
- confidence: inferred
  path: crates/swell/tests/language/function-declaration-named-like-a-parameter-with-patterns.js
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:20:49Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:20:49Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 19 to pass. One case fails on a defect of FunctionDeclarationInstantiation (`#sec-functiondeclarationinstantiation`, steps 27 and 28, the parameter bindings of a function whose parameter list is not simple), a part of slices 1 to 3: `test/staging/sm/extensions/regress-591450.js` holds the one statement `function f(a,[x,y],b,[w,z],c) { function b() { } }` and ends both runs in `parse: Terminated(EngineFault)`: the parse of the script does not answer a parse tree or a SyntaxError, it ends in the engine's own fault, which no source may cause (design decision 13, "never a panic, an abort or a hang"; the same shape as a fault the engine must not raise).

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`): 2 runs, both on the message above; the case reads no token of a slice 13 to 18 (`docs/plan/slice-19/scan.tsv`, key `story-function-declaration-named-like-a-destructured-parameter`). The decomposition cannot run the engine; it read the code. The two lines of `crates/swell/src/host/agent.rs` that answer `Parsed::Terminated(Termination::EngineFault)` (lines 745 and 835 on `ce8b09cb`) are the exits of `parse_script` for a compile error that is not a user error. The first suspect is not `function_body`: a pattern without an expression does not make `has_parameter_expressions` true (`ast.rs`, ContainsExpression: an initializer, or a pattern default), so for `function f(a,[x,y],b,[w,z],c){function b(){}}` the branch of `function_body` (`crates/compiler/src/resolve.rs`, line 2499) that makes a scope of its own for the `var` names is not taken. The path read is: `Resolver::function` (`resolve.rs`, lines 2372 to 2416) declares each parameter with `LexicalData` because the list is not simple, then declares the `var` names of the body, among them `b`; `declare_as` returns early because `b` exists, so `Site::Declaration(d)` of the function `b` resolves to the lexical, checked binding of the parameter; the code generator (`crates/compiler/src/function.rs`, lines 122 to 139, the loop over `f.scope.functions`) accepts only `Binding::Local` or `Binding::Env` there and answers `malformed("a function declaration's binding")`, which `parse_script` ends as `EngineFault`. The unit confirms it by the probe below and finds the `CompileError` for certain.

## Domain relations

- None new.

## Change

Failing test first: `crates/swell/tests/language/function-declaration-named-like-a-parameter-with-patterns.js` (first line `// sec-functiondeclarationinstantiation: normal true`, the script `function f(a,[x,y],b,[w,z],c) { function b() { } } f(1,[2,3],4,[5,6],7); typeof f === "function"` and the variants the unit needs to pin the defect: the declaration named like a pattern's parameter, like a parameter after the pattern, like `arguments`, and a call that reads `b` as the function, not as the argument). The files of `crates/swell/tests/language/` are run by the existing `language.rs` in both modes and both collection modes, so no Rust file and no line of the generated `crates/swell/tests/main.rs` is written. It fails on the base with `Terminated(EngineFault)`.

- Probe, in the session scratch directory and not committed: the same statement through the `swell` command-line shell (`crates/cli`), reducing it (drop `c`, drop the second pattern, drop the first pattern, make the first pattern a simple parameter) until one parameter change turns the fault into a pass; the reduction names the case. A probe that measures runs without the `slot` prefix.
- `crates/compiler/src/resolve.rs`: the fix goes into `Resolver::function` (line 2372 on `ce8b09cb`: the declaration of the parameters and of the `var` names, so that the function declaration `b` and the parameter `b` are one binding that the declaration may set, step 28 of the clause: the binding of a `var` name that is also a parameter name starts with the parameter's value, and the declaration then replaces it in the step that instantiates functionsToInitialize) or `function_body` (line 2494) if the probe names it, and into `crates/compiler/src/function.rs` (the loop at lines 122 to 139 that stores a function declaration) if the binding the resolver gives is right and the store refuses it; the unit adds no function, field or variant outside these.
- The fix answers the right value, not only no fault: `function f(a,[x,y],b){ function b(){} return typeof b } f(1,[2,3],4)` is `"function"`, and `function f(a,[x,y],b){ var b; return typeof b } f(1,[2,3],4)` is `"number"` (step 28.f.i.3 copies the parameter's value for a `var` that no function declaration names).
- A change of the emitted code regenerates the goldens `crates/compiler/tests/sources/*.disasm` of the sources that hold a function with a pattern parameter that exist on the unit's base; goldens that other units of the wave add are regenerated on the join by the coordinator's join unit, by the rule of this change; the report names the sources its rule can affect.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: one language script, with 3 to 5 statements (under 1.5 CPU seconds alone in both modes; the report gives the time).

## Requirements

No host requirement; none is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/compiler/src/resolve.rs` (inside `Resolver::function`, line 2372, or `function_body`, line 2494, whichever the probe names; `push_list` and `push_lexical_list`, line 1162, and the `Walk` variant of a cursor are the hunks of `story:a-script-of-millions-of-statements-fits-the-memory-budget`, which may write the same file: the two stories add at different functions and a unit that meets the other's hunk keeps it), `crates/compiler/src/function.rs` (the store of a function declaration, lines 122 to 139), `crates/swell/tests/language/function-declaration-named-like-a-parameter-with-patterns.js` (new), `crates/compiler/tests/sources/*.disasm` (only the regenerated goldens). Neighbours: `story:using-declarations-run` of slice 15 writes `function_body` (the disposal around the top-level scope of the body) and `story:tail-calls-replace-the-frame` of slice 17 writes `compile_function` in `function.rs`; whichever merges later keeps both hunks. Order 1, built at the same time as the other four stories of order 1 (`story:optional-chain-evaluation-defect`, `story:string-length-limit-before-the-memory-budget`, `story:a-script-of-millions-of-statements-fits-the-memory-budget`, `story:exclude-case-rule-line`), with no edge between them. Not written: `conformance/`, `docs/`, `crates/test262`, `crates/syntax`.

## Acceptance

The script of the change passes in both modes and both collection modes through the existing binaries: `cargo nextest run --locked -p swell --test main -E 'test(/^language::/) | test(/^parameters::/) | test(/^fuzz::/)'` and the same with `--features collect-every-safe-point`, each exits 0; it fails on the base of the story with `Terminated(EngineFault)`. `cargo nextest run --locked -p swell-compiler` exits 0 with the goldens regenerated. `slot task clippy` and `slot task forbid-unsafe-check` exit 0.

test262, the part run (never the full run): with `CHECKOUT` the directory `.cache/test262/<commit of conformance/test262/PIN>`, `cat docs/plan/slice-19/story-function-declaration-named-like-a-destructured-parameter.cases.txt docs/plan/slice-19/guard-parameters.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` (the list is 1 case; the guard is the 668 cases outside slice 19 whose every run passes in the base run under `language/statements/function` and `language/function-code`; 669 cases, 1,066 runs over the base run), `sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt`, then in the background `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job; the report names its wall seconds), and with the base run the coordinator made copied to `.out/test262-base/runs.tsv`: `sh docs/plan/slice-19/check.sh docs/plan/slice-19/story-function-declaration-named-like-a-destructured-parameter.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the base run restricted to the part it exits 1, prints 2 lines `failing` with `parse: Terminated(EngineFault)` and `passed 668 bound 668 B 668 F 1 R 1`). A guard case that passed and fails is this story's to fix. On the join the coordinator's full run, made in parts, passes the same check over the whole run.

## Out of scope

A parameter-scope change beyond the one the probe names; Annex B function-in-block rules (slice 18); the parser (`crates/syntax`) unless the probe shows the fault is raised there; any other case of slice 19.

## As delivered

Delivered on 2026-11-29 by the unit `fnparam` (`impl/fnparam`, one commit `0859ef8d` on the
base `db0886e9`), read by one adversary pass and by the coordinator.

- The cause was not in the resolver, the story's first suspect: the binding the resolver
  gives is right. The store loop of the function declarations in `compile_function`
  (`crates/compiler/src/function.rs`) took a local and an environment binding only; it
  now takes a lexical binding at a local or an environment slot as well, unchecked,
  because every parameter is initialized before the declarations are stored.
- `crates/compiler/src/resolve.rs` is not changed, so the story of slice 15 that writes
  `function_body` there meets no hunk of this one.
- One language script:
  `crates/swell/tests/language/function-declaration-named-like-a-parameter-with-patterns.js`
  (the case of the story, a declaration named like a name of a pattern, a read through a
  closure, a `var` of the name that keeps the parameter's value).
- No golden of the compiler changed: no golden source has this form.
- The part run of the story's 669 files: `passed 669 bound 669 B 668 F 1 R 0`;
  `staging/sm/extensions/regress-591450.js` passes in both modes.

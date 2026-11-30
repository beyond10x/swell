---
format: aep.planning-md/3
id: story:optional-chain-evaluation-defect
kind: story
status: active
title: The optional chain of test/staging/sm/expressions/optional-chain.js evaluates as the clause says
summary: Locate the link of a ?. chain that throws 'not a function' in compiler/expression.rs and fix it; language script; part run; order 1; 1 case.
relations:
- decomposes: epic:slice-19-staging
scope:
- confidence: cited
  path: crates/compiler/src/expression.rs
- confidence: inferred
  path: crates/swell/src/interp/dispatch.rs
- confidence: inferred
  path: crates/swell/tests/language/optional-chain-evaluation-defect.js
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T22:20:49Z", actor: "human:operator", revision: 6, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-29T22:20:49Z", actor: "human:operator", revision: 7, executor: "agent:coordinator"}
---
## Context

The epic asks every run of slice 19 to pass. One case of `test/staging/sm/` fails on a defect of the optional chain (`?.`, ECMA-262 `#sec-optional-chains`), a part of slices 1 to 3 that the cases of `test/language/expressions/optional-chaining/` do not reach: `test/staging/sm/expressions/optional-chain.js` (1 run, `flags: noStrict`) throws `TypeError: the value is not a function` outside every `assert.throws`, so some call in the file that must succeed or short-circuit is evaluated as a plain call of a non-function.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (its line `test262-slice 19 1072 1994 0 0 1072 617 453 2` equals `conformance/test262/expected.txt` there): the case reads no token of a slice 13 to 18 (`docs/plan/slice-19/scan.tsv`, key `story-optional-chain-evaluation-defect`, the scan `docs/plan/slice-19/scan.awk`). The decomposition cannot run the engine, so the link that fails is not located; the file holds about 150 statements of chains. The unit locates it first, by a probe, and fixes what it finds.

Suspects, from the text of the file, in the order the unit tries them (each is one statement the unit runs alone):

- `eval?.('greet("world")')`: an optional call of the global `eval` is an indirect call, `#sec-optional-chaining-evaluation` does not make it a direct eval.
- `greet.call?.({ suffix: '!' }, 'world')`, `greet?.call(...)`, `greet.apply?.(...)`, `({}).call?.(...)`: an optional call whose callee is a member keeps the member's object as `this`, and short-circuits when the member is `undefined`.
- `(o0.a?._b)().c`, `(o0.a?._b)?.().c`, `(o0.a?.b?.())?.().c`: a parenthesized chain as the callee of a call keeps its reference (`this`).
- `null?.()().a['b']`, `({a:{b:undefined}}).a.b?.()()()`, `null?.a['b']().c`: a short-circuit skips the whole rest of the chain, calls and indexes included.
- `delete` of a chain (`delete undefined?.()`, `delete o2.z?.()`, `delete ({}).a?.b?.b`) and `(delete[1]?.r[...])`.
- `o1.x?.()` and `null?.(o1.x)`: a getter runs once, and arguments of a short-circuited call are not evaluated.

## Domain relations

- None new.

## Change

Failing test first: the probe (below) names the statement; the unit writes it as a script `crates/swell/tests/language/optional-chain-<what it checks>.js` (one script per defect found; first line `// sec-optional-chains: normal true`, the script compares with `===` and answers `true`; the files of `crates/swell/tests/language/` are run by the existing `language.rs` in both modes and both collection modes, so no Rust file and no line of the generated `crates/swell/tests/main.rs` is written) and it fails on the base.

- Probe, in the session scratch directory and not committed: a prefix bisection by top-level statement of `.cache/test262/<commit of conformance/test262/PIN>/test/staging/sm/expressions/optional-chain.js`. The statements of the file depend on earlier ones (`const o0`, `o1`, `o2`, the two test functions and their calls), so each probe file is the harness (`harness/sta.js`, `harness/assert.js`), then the first k top-level statements of the case; the smallest k at which the run throws `the value is not a function` names the statement, and that statement alone, with the declarations it reads, is the reduction. Run each with the `swell` command-line shell (`crates/cli`, package `swell-cli`, through the cargo shim). A probe that measures runs without the `slot` prefix; every build goes through the shim.
- `crates/compiler/src/expression.rs`: the arm `Expr::Call { callee, arguments } | Expr::OptionalCall { callee, arguments }` (line 679 to 707 on `ce8b09cb`, ending in `Instruction::Call(n)` and `CallEval(n)`), the arms `Expr::OptionalChain`, `Expr::OptionalMember` and `Expr::OptionalIndex` (lines 656 to 678) and `callee` (line 1606, its arms for the chain links at lines 1614 to 1650) are the places the suspects touch; the unit edits inside the function or arm the probe names and adds no function, variant or field outside it. If the defect is in the interpreter, `crates/swell/src/interp/` and the opcode's arm, the unit says so in its report and edits the arm that holds it.
- Neighbour: `story:tail-calls-replace-the-frame` of slice 17 writes the same arm `Expr::Call | Expr::OptionalCall` (the tail marks on `Call` and the `TaggedTemplate` arm; its tail rule covers `a?.()` and `a?.b()`). Whichever merges later keeps both hunks, and a change of how an optional call emits carries the tail marks with it; the join test of the tail rule (a `return` of an optional call in strict code) is the check that it did.
- Exit: if the case still fails after the first fix, on a second defect, the unit fixes that too when it is in the same file (`expression.rs`) and says so; otherwise it reports the statement and its first failure and stops.
- A change of the emitted code regenerates the goldens `crates/compiler/tests/sources/*.disasm` of the sources that hold an optional chain that exist on the unit's base (on `ce8b09cb` `optional-chain.js` and `direct-eval-call.js`), by the command the compiler's tests print; the report names them. Goldens that other units of the wave add (a tail call source of slice 17, an Annex B call target of slice 18, the `using` pairs of slice 15) are regenerated on the join by the coordinator's join unit, by the rule of this change; the report says which sources its rule can affect.
- Design text: none is needed. If the unit finds the clause that decides a link, it writes one sentence for `docs/design/engine.md` into `for-coordinator.md` in its scratch directory; no acceptance reads it.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: one language script per defect found (at least 1, each under 1.5 CPU seconds alone in both modes; the report gives the count and each time).

## Requirements

No host requirement; none is pending for slice 19. No number of 340 to 349 is taken.

Writes: `crates/compiler/src/expression.rs` (inside the function the probe names; no other story of slice 19 writes it; the stories of slices 13 to 18 add arms elsewhere in it, and slice 17's tail-call story writes the arm `Expr::Call | Expr::OptionalCall`, as the Change says), `crates/swell/tests/language/optional-chain-*.js` (new), `crates/compiler/tests/sources/*.disasm` (only the regenerated goldens), `crates/swell/src/interp/` (only if the probe puts the defect there). Order 1, built at the same time as the other four stories of order 1 (`story:function-declaration-named-like-a-destructured-parameter`, `story:string-length-limit-before-the-memory-budget`, `story:a-script-of-millions-of-statements-fits-the-memory-budget`, `story:exclude-case-rule-line`), with no edge between them and no shared file in slice 19. Not written: `conformance/`, `docs/`, `crates/test262`, `crates/syntax`.

## Acceptance

The language scripts of the change pass in both modes and both collection modes through the existing binaries: `cargo nextest run --locked -p swell --test main -E 'test(/^language::/)'` and the same with `--features collect-every-safe-point`, each exits 0; the new scripts fail on the base of the story (the report says which statement and which message). `slot task clippy` and `slot task forbid-unsafe-check` exit 0.

test262, the part run (the unit runs the runner on a part, never the full run): with `CHECKOUT` the directory `.cache/test262/<commit of conformance/test262/PIN>`, `cat docs/plan/slice-19/story-optional-chain-evaluation-defect.cases.txt docs/plan/slice-19/guard-optional-chain.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` (the list is 1 case; the guard is the 240 cases outside slice 19 whose every run passes in the base run under `language/expressions/` `optional-chaining`, `call`, `delete`, `tagged-template` and `coalesce`; 241 cases, 435 runs over the base run), `sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt`, then in the background `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job; the report names its wall seconds), and with the base run the coordinator made copied to `.out/test262-base/runs.tsv`: `sh docs/plan/slice-19/check.sh docs/plan/slice-19/story-optional-chain-evaluation-defect.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the base run restricted to the part it exits 1, prints 1 line `failing` with `threw TypeError: the value is not a function` and `passed 240 bound 240 B 240 F 1 R 1`). A guard case that passed and fails is this story's to fix. On the join, the coordinator's full run, made in parts, passes the same check over the whole run.

## Out of scope

Annex B and the other slices' features that the 448 later cases need; the `delete` of a super reference and other cases of `test/language` that pass; the optional chain in `eval` code or a class field beyond what the probe finds; any other case of slice 19.

## As delivered

Delivered on 2026-11-30 by the unit `optchain` (`impl/optchain`, two commits `b05e7c03` and
`2f068cc2` on the base `db0886e9`), read by one adversary pass and by the coordinator.

- One new arm in `callee()` of `crates/compiler/src/expression.rs`: a callee that is a
  call or an optional call, while an optional chain is open, is evaluated first, then
  `Undefined` and `Bury(1)` put the this value under the function. With no chain open
  the code of a call of a call is the code of the base.
- One language script,
  `crates/swell/tests/language/optional-chain-call-of-a-short-circuited-call.js` (17
  comparisons), and one golden source of the compiler,
  `crates/compiler/tests/sources/call-of-a-call-outside-a-chain.js` with its
  disassembly, which fails when the arm is taken outside a chain.
- No other golden changed.
- The part run of the story's 241 cases: `passed 241 bound 241 B 240 F 1 R 0`.

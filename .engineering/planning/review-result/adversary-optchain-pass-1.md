---
format: aep.planning-md/3
id: review-result:adversary-optchain-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit optchain: no defect; the guard of the new arm had no test; corrected'
relations:
- reviews: story:optional-chain-evaluation-defect
revision: 1
---
Adversary pass 1 on the unit optchain of wave big-4, on impl/optchain at b05e7c03 (before the correction 2f068cc2), 2026-11-30.
The adversary's own report follows as it was given.

```
unit: optchain (story optional-chain-evaluation-defect), branch impl/optchain, head b05e7c03, base db0886e9
verdict: CONFIRMED (one mutant of the unit's change survives its whole suite; no defect found in the change itself)
cases: executed 49→49 language tests and 57→57 swell-compiler tests; red 0 on head (my cases are new scripts and one new golden source inside existing tests, so the counts do not move)
origin: introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, listed in part 6
needs-coordinator: none
```

**1. `git --no-pager diff --stat`**

The output is empty. No tracked file differs, so no implementation file is touched.

I planted six mutants of `crates/compiler/src/expression.rs` in the tree, one pool run each (compiler and language tests). After every one I restored the file and the diff was empty again. The unit's head file is saved in the work directory.

Untracked files (mine):
- `crates/compiler/tests/sources/adversary_call_of_call_outside_chain.js`
- `crates/compiler/tests/sources/adversary_call_of_call_outside_chain.disasm`
- `crates/swell/tests/language/adversary_optchain_member_callees_and_this.js`
- `crates/swell/tests/language/adversary_optchain_with_binding.js` (sloppy only)
- `crates/swell/tests/language/adversary_optchain_private_super_new_spread.js`
- `crates/swell/tests/language/adversary_optchain_delete_typeof_targets.js`
- `crates/swell/tests/language/adversary_optchain_arguments_functions_eval.js`

**2. Cases added**

The language scripts put each expression in operand position (`[7, EXPR, 8]`). An arrow body `() => EXPR` returns only the top of the stack, so a stray value left under it would pass unseen. The first version of my scripts used that form. On the base only one of my scripts went red, so I rewrote them. Each reports the labels of failed probes as a string.

| Script | What it asserts | Now |
|---|---|---|
| member_callees_and_this | `n?.().m()`, `n?.()[k]()`, `n?.(1)(2)(3).x.y`, `o.f?.()()` and `o?.m()()` this values, parenthesised chains | green |
| with_binding | `with (w) { m?.()() }`: inner this is `w`, outer has none; `nul?.()()`, `typeof` | green |
| private_super_new_spread | `n?.().#p()()`, `super.m?.()()`, `f?.(super.m()())()`, `new X()()` in args, `new (n?.a)()`, spread args | green |
| delete_typeof_targets | `delete n?.()().a` and with a live chain, `typeof`, and SyntaxError for invalid targets (`n?.()() = 1`, `n?.()`x``, `new n?.()()`) | green |
| arguments_functions_eval | `o2?.b(cc()())` keeps the outer this, arrows and functions in args, `eval?.()` and direct eval, `import()`, generator yield in args, `super()?.q?.()()` | green |
| golden source `adversary_call_of_call_outside_chain` | `f()();`, `a?.b;`, `f()();` compile as `Undefined, Undefined, GetGlobal f, Call 0, Call 0` (the base's shape, since the base's default arm is unchanged) | green on head, red on mutant `always` |

Red output on the base (unit's `callee()` arm reverted):
```
adversary_optchain_arguments_functions_eval.js (sloppy|strict, sec-optional-chains): expected Normal("true"), found Terminated(EngineFault)
adversary_optchain_{member_callees_and_this,delete_typeof_targets,private_super_new_spread,with_binding}.js: found Terminated(EngineFault)
optional-chain-call-of-a-short-circuited-call.js (sloppy|strict): found Terminated(EngineFault)
language tests: 49 run, 43 passed, 6 failed
```

Red output on the mutant `always` (golden only; the language run is green):
```
FAIL swell-compiler::main compile::disassembly_matches_for_each_source
swell-compiler: 57 tests run: 56 passed, 1 failed
```

My cases were never run alone. The harness cannot select one script, so the first run of them was the whole `language::` set (run1: 48 passed, 1 failed). That failure was my own wrong expectation in `e7`, which I fixed.

**3. Suite runs, after the cases existed**

All in `<scratch>/wave4/optchain/adversary-1/`.

| Command | Result |
|---|---|
| `cargo nextest run --locked -p swell --test main -E 'test(/^language::/)'` (run2) | `Summary [1.619s] 49 tests run: 49 passed, 2164 skipped` |
| `cargo nextest run --locked -p swell-compiler` (golden2-head, with my golden) | `Summary [1.691s] 57 tests run: 57 passed, 0 skipped` |
| `SWELL_SCRIPT_TIMES=1 ... --no-capture`, default mode | `49 passed`, exit 0 |
| same with `--features collect-every-safe-point` | `Summary [91.257s] 49 tests run: 49 passed, 2136 skipped`, exit 0 |

The golden test ran: it is the test `disassembly_matches_for_each_source`. No golden source holds a call of a call in a chain. The only sources with `?.` are `optional-chain.js` and `direct-eval-call.js`, and neither has one.

CPU per script run, from `SWELL_SCRIPT_TIMES=1`:

| Script | Default mode | Collect mode |
|---|---|---|
| unit's script (sloppy / strict) | 0.009 / 0.011 s | 0.215 / 0.220 s |
| my scripts | at most 0.03 s | 0.26 to 1.38 s |

My heaviest scripts take 2.3 to 2.7 s over both modes, so their parts would exceed the brief's 2 s collect-mode bound if committed. That is why I list them as adversary cases to trim or drop, not to commit.

Mutants run (language and compiler tests each):

| Mutant | Result |
|---|---|
| `base` (arm removed) | killed by the unit's script and by mine |
| `nobury` (`Bury(1)` deleted) | killed by the unit's script and by mine |
| `callonly` (arm for `Call` only) | killed by the unit's script and by mine |
| `optonly` (arm for `OptionalCall` only) | killed by the unit's script and by mine |
| `always` (the `!self.chains.is_empty()` guard dropped) | survived the unit's tests (49 and 57 green); killed only by my golden |

**4. Findings**

- `crates/compiler/src/expression.rs:1705`, CONFIRMED, introduced, warning.
  - Measured: with the guard removed, all of the unit's tests stay green (49 language, 57 compiler). My golden `adversary_call_of_call_outside_chain` goes red with the mutant (`56 passed, 1 failed`) and passes on head.
  - The unit's claim that the code is the same when no chain is open therefore had no test.
  - What reaches it: any `f()()` outside a chain would take 2 extra instructions per call of a call, with the same stack values. That affects step counts and the bytecode goldens that later units regenerate, not values.
  - Fix named: commit the golden source with its `.disasm`. I did not apply it.

No defect in the change itself. Every form from the brief gave a correct value or the expected error (`SyntaxError` or `TypeError`), with no `EngineFault`, panic or wrong value. I ran the forms against the head only.

**5. Attacked and not broken**

- Member, index and private callees after a short-circuited call; `super` members.
- `new` and spread arguments; `delete` and `typeof` of such chains; invalid targets and tagged templates.
- A chain inside the arguments of an open chain (the outer this survives); arrows and functions in arguments; parenthesised callees.
- `eval` as callee (direct and `eval?.`); `import()` and `super()` in a chain; `with` bindings; a generator with `yield` in an argument.
- Operand-position stack balance, on both the short-circuit and the normal path, in both modes.
- This values of `o.m?.()()` and `o?.m().n()`.
- No golden changed on head.
- Reading the code, `chains` is only a flag for the new arm. Each Call callee leaves `[this, f]` on the stack either way. I did not read `chains` as per function; I only saw that `function.rs:456` hands it on.

I did not attack: the test262 part run and `check.sh`, clippy and forbid-unsafe, the interplay with the tail-call unit's hunk, and a measured step count (only inferred from the disassembly). I did not test a chain across `async`/`await` or a real `import()` resolution.

**6. Paths written outside the worktree**

One directory: `<scratch>/wave4/optchain/adversary-1/`. It holds the logs (`run1.log`, `run2.log`, `mut1.log`, `golden1.log`, `golden2-head.log`, `times-*.log`, `mut-*`), `mutants.sh` and `expression.rs.head` / `expression.rs.keep` (copies of the unit's file).

Inside the worktree I wrote only the seven untracked files above, plus `target/` build output.

```findings
- file: crates/compiler/src/expression.rs
  line: 1705
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'dropping the `!self.chains.is_empty()` guard of the new `callee()` arm leaves all 49 language and 57 compiler tests green, so the claim that code with no chain open is unchanged is untested; a golden source of `f()(); a?.b; f()();` (adversary_call_of_call_outside_chain) kills the mutant'
```

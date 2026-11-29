---
format: aep.planning-md/3
id: review-result:adversary-fnparam-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit fnparam: nothing found; 43 scripts and two mutants'
relations:
- reviews: story:function-declaration-named-like-a-destructured-parameter
revision: 1
---
Adversary pass 1 on the unit fnparam of wave big-4, on impl/fnparam at 0859ef8d, 2026-11-29.
The adversary's own report follows as it was given.

```
unit: fnparam (story function-declaration-named-like-a-destructured-parameter), branch impl/fnparam head 0859ef8d, base db0886e9
verdict: nothing found
cases: executed 60→60 tests (language scripts 302→345; the 43 new scripts are inside the 60 tests), red 0 on the head
origin: introduced 0 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/fnparam/adversary-1`
needs-coordinator: none
```

I found no defect in the unit and attacked every point of the brief except step and memory charge. Details below.

**1. Diff stat.** `git --no-pager diff --stat` of the worktree is empty. Tracked files are unchanged. Only 43 untracked files `crates/swell/tests/language/adversary_*.js` were added, so no non-test path changed.

I planted `crates/compiler/src/function.rs` three times for the base and the two mutants. I saved the head copy first and copied it back after each run. `git diff --quiet HEAD -- crates/compiler/src` confirmed the restore each time.

**2. Cases added.** Each is a language script `crates/swell/tests/language/adversary_<name>.js`. Each runs in both modes unless it is marked sloppy-only. All 43 are green on the head. They are written to the unit's script form (first line is the expected completion). The generator is `adversary-1/gen.sh` in my work directory.

- **Two environments (9):** `two_env_closure`, `two_env_pattern_initializer`, `two_env_arguments`, `two_env_pattern_name`, `two_env_var_and_function`, `two_env_var_only`, `two_env_assign_after_store`, `two_env_body_closure_sees_function`, `generator_expressions`. They assert the closure made in a parameter initializer sees the parameter (`number`) while the body sees the function. They cover `arguments[1]`, a `{b}` pattern, `var b` with the function, and an assignment after the store.
- **One environment (1):** `one_env_closure_in_body` asserts the function is seen in both places.
- **Store before initialization (6):** `tdz_parameter_read`, `tdz_parameter_read_pattern`, `initializer_recursion`, `initializer_recursion_pattern`, `computed_key_leak`, `nested_default_leak`, `rest_default_leak`. They assert a TDZ read still throws `ReferenceError`. They also assert that a closure leaked from a computed key, a nested default or a rest default sees the parameter, so the resolver counts those as parameter expressions.
- **Function kinds and callers (9):** `generator`, `async_function`, `async_generator`, `generator_and_async_declarations`, `methods_and_friends` (method, setter, class constructor, static method, arrow, `new Function`), `method_kinds_named_like_parameter`, `derived_constructor_named_like_parameter`, `function_named_like_itself`, `function_named_like_pattern_name`.
- **Repeated and special names (5):** `last_declaration_wins`, `rest_parameter_named`, `default_function_parameter_declared`, `var_and_function_named_like_pattern_name`, `arguments_with_function_named_like_parameter`.
- **`arguments` and `eval` (6, sloppy-only where marked):** `arguments_declaration_no_expressions`, `arguments_declaration_with_expressions`, `arguments_eval_named_parameter`, `dynamic_scopes_named_like_parameter` (sloppy), `eval_function_named_like_parameter` (sloppy), `eval_var_named_like_parameter` (sloppy), `eval_in_parameter_expression` (sloppy).
- **Other stores and early errors (4):** `var_pattern_stores_into_parameter`, `var_pattern_stores_two_env`, `class_named_like_parameter` (a class, `let` or `const` named like a parameter gives `SyntaxError`), `block_function_named_like_parameter`.
- **Fixes to my own expectations.** Before my final runs I corrected six of my own expectations, not the engine's. Two wrong values (the recursion case, and `typeof q` after an eval in a parameter initializer) and a `use strict` conflict with a parameter named `arguments` are my errors. I dropped the labelled-function case because the engine refuses it before slice 18 (`labelled function declaration is not supported before slice 18`).
- **Red on the base:** 15 of my scripts, 28 mode runs, answer `Terminated(EngineFault)`. They are the ones that reach the `Lexical` arm. The two-environment, TDZ and `var` cases pass on the base too. Planting the base's `function.rs` gave exit 100 with `found Terminated(EngineFault)`.

**3. Suite runs, after the cases existed.**
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell --test main -E 'test(/^language::/) | test(/^parameters::/)'`: exit 0, `60 tests run: 60 passed` (3.8 s).
- The same with `--features collect-every-safe-point`: exit 0, `60 tests run: 60 passed` (55.8 s).
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell-compiler`: exit 0, `57 tests run: 57 passed`.
- Mutants planted in the worktree and put back, each run with `-E 'test(/^language::/)'`:
  - Lexical `Local` arm `SetLocal(n)` changed to `SetLocal(n+1)`: exit 100. The unit's script fails in both modes (`found "true;number,number;..."`) and 12 of my scripts fail.
  - Lexical `Env` arm `hops` changed to `hops+1`: exit 100. The unit's script fails in both modes (`found Terminated(EngineFault)`) and 3 of my scripts fail.

**4. Findings.** None.
- Item 1, two environments: no wrong answer on head or base. The two-environment cases never reach the new arm, because the resolver gives the body names their own scope there.
- Item 2, unchecked store: no store before initialization. Every parameter list that holds an expression gets the second environment, even through computed keys, nested defaults and rest defaults.
- Item 3: the rest of the "other kinds" list gives the right value on the head: generator, async, async generator, last wins, the function's own name, `arguments`, strict and sloppy.
  - Block-level functions: the head answers `number,function,number` for `function f([x], b) { { function b() {} } return typeof b; }`, `g` (the same function read inside the block) and `h` (the same with `a = 1`). This means no hoisting over a parameter name. The base's answer was not read separately, since the base fails all the scripts of that file only on the cases that reach the `Lexical` arm.
- Item 4: the other `malformed(` sites reachable from a pattern parameter hold: `var` stores of patterns, `for-in`/`for-of` into a parameter, `arguments`, `eval` stores, and class or `let` redeclaration (an early error). Nothing answers `malformed`.

**5. Attacked and not broken.**
- Mapped and unmapped `arguments` next to a declaration.
- `eval`, `with` and an arrow `eval` in the body.
- `eval` in a parameter initializer.
- Derived constructors, setters, `new Function`.
- Both collection modes.
- The unit's own script catches both mutants (this is where its value shows).

**Not attacked.**
- Annex B hoisting (slice 18 and refused or absent here; the labelled-function form is refused outright).
- Modules and class static blocks.
- The step and memory charge of the new arms, beyond reading that they emit the same `SetLocal` and `SetEnv` instructions as the old arms.
- test262 part runs.
- CPU seconds per script. Only wall times were seen: a part with seven scripts runs in 0.16 s in the default mode, so my one-line scripts are far under 1.5 s.

**6. Paths written outside the worktree.** All under `<scratch>/wave4/fnparam/adversary-1/`:
- `gen.sh`
- `function.rs.head`
- `m1.rs`
- `m2.rs`
- `head-language.log`
- `head-default.log`
- `head-collect.log`
- `base-language.log`
- `m1-language.log`
- `m2-language.log`
- `final-default.log`
- `final-collect.log`
- `compiler.log`

Inside the worktree I left the 43 untracked `adversary_*.js` files in `crates/swell/tests/language/`.

I ran one heredoc into the shell by mistake, early on. It was an empty `cat > /dev/null` and had no effect. A second one, a `cat >> gen.sh`, was blocked by the guard hook.

```findings
[]
```

---
format: aep.planning-md/3
id: review-result:adversary-cliloader-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit cliloader: red, 39 cases, 4 failing, 9 findings, 3 mutants the unit''s tests miss'
relations:
- reviews: story:cli-module-loader
revision: 1
---
Adversary pass 1 on the unit cliloader of wave big-3, on impl/cliloader at 6de5f28e (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: cliloader
verdict: red
cases: executed 28→67, red 4
origin: introduced 8, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave3/cliloader/adversary-1/ (logs, `mutants.sh`, `base-collect.sh`, `shell.rs.head`, `keep/`)
needs-coordinator: yes (F1 and F8 need a ruling on which exit status an imported file gets for a parse error, a nesting error or a read failure; F2 needs a ruling on blocking reads under `--timeout`)

**Result:** 4 of my 39 cases fail on head `6de5f28e`, and 3 planted mutants pass all 12 of the unit's tests. Every case runs in default mode and in collect mode.

**What held:**
- **The map:** one module per file, with GC at every safe point. It held for a self-import, five spellings of one path, one specifier in two directories, a directory symlink, a file symlink, and the root reached again by `..` or by a symlink. Each body runs once and no handle went stale.
- **Load errors:** each exits 1 with one line on stderr: a missing file, a directory, no read permission, an absolute path, a URL, an empty specifier, `.`, `..`, a NUL, a very long specifier, a climb above `/`, a symlink loop, a syntax error.
- **Top-level `await`:** the print order follows the draft. A rejected promise exits 1, and so does a dependency that never settles, with its line.
- **`import()`:** it stays pending from a dependency, from eval, from a promise job and from a script file. With an attribute it rejects with a `TypeError`.
- **Limits:** steps exit 3, memory 4, depth 5, timeout 6. That covers module bodies and the loading itself (a 200-module chain, a 2.4 MB import, interrupts at 1, 3, 10 and 30 ms).
- **Arguments:** `--module` given twice, flags after the file, and a root file that is not UTF-8 or is a directory (exit 64). The usage text and the page's table name the same flags.
- **The ruling** matches the engine: a static import with an attribute is refused with a `SyntaxError` before the hook.
- **The defence line** "imports did not finish loading" was never printed, by any case or mutant.

**Findings:**
- **F1** — an import with too much nesting exits 1, not 5. With `--nesting 20`, an imported file 50 levels deep gives `swell: uncaught SyntaxError: nesting deeper than parser_nesting (20) (1:18)`. The usage text and the page say 5 for `parser_nesting`; the root file does give 5. Code: `crates/cli/src/shell.rs:156`; case `crates/cli/tests/shell.rs:674`. Origin: introduced.
- **F2** — `--timeout` does not end a run that is stuck reading an import. An import of a FIFO blocks in `fs::read` inside the hook. With `--timeout 100` the process was still running after 3 s and the test killed it. Code: `shell.rs:137`; case `shell.rs:1296`. Origin: introduced.
- **F3** — a lone surrogate loads a different file. `String::from_utf16_lossy` turns `import "./\uD800.mjs"` into the name `\u{FFFD}.mjs`, so that file loads and the run exits 0 with `wrong file\nroot\n`. Code: `shell.rs:119`; case `shell.rs:788`. Origin: introduced.
- **F4** — `--memory` does not limit what the loader reads. An import of `/dev/zero` with `--memory 8000000`, in a process capped at about 400 MB of address space, grew to that cap. It ended with exit 1 `cannot load "…dev/zero": out of memory`, not 4. Without the cap it would use up the build node's memory. The unit already said the shell charges no host bytes. Code: `shell.rs:137`; case `shell.rs:1315`. Origin: introduced.
- **F5** — the unit's tests never check the exit status of a rejected evaluation. A mutant that returns 0 for a rejected evaluation promise passes all 12. My cases at `shell.rs:907`, `860` and `884` catch it. Code: `shell.rs:332`. Origin: introduced.
- **F6** — the unit's tests do not check that the root path is canonical. A mutant using the path as given (`main.rs:80`) passes all 12, because the tests pass canonical absolute paths. My case at `shell.rs:595` catches it (it runs the root as `m/../m/root.mjs`). Origin: introduced.
- **F7** — the unit's tests never import a file that fails to parse. A mutant that drops the parse error (`shell.rs:156` → `None`) passes all 12. My case at `shell.rs:646` catches it. Origin: introduced.
- **F8** — two statements on the page are wrong for imports. "An `import()` stays pending" is false with an attribute: it rejects with a `TypeError`. The exit table (2 for a syntax error, 64 for a file that cannot be read or is not UTF-8) does not say that an imported file gives 1. Page: `website/docs/embedding.md:233` and `:261`–`:266`. Origin: introduced.
- **F9** — `a_memory_budget_exits_4` times out in collect mode on the base's code too, so the unit's claim is confirmed. The test waits for the child process to exit 4 once `memory.js` has filled the 8,000,000-byte heap; with a full collection at every safe point it does not get there within 60 s. Also in collect mode: `a_step_budget_ends_a_loop_with_status_3` took 36.2 s. Test: `crates/cli/tests/shell.rs:145`. Origin: pre-existing.

**My cases:** 39 tests, all named `adversary_*`, uncommitted in `<trees>/swell-impl-cliloader/crates/cli/tests/shell.rs` (lines 446 to the end). They write their module files at run time under `CARGO_TARGET_TMPDIR`, so I added 0 static fixtures. The 4 red ones:
- `adversary_a_nesting_limit_in_an_imported_file_exits_5`
- `adversary_a_lone_surrogate_does_not_load_another_file`
- `adversary_an_import_of_a_fifo_is_interrupted_after_the_timeout`
- `adversary_an_import_of_dev_zero_ends_with_the_memory_budget`

**Times:** in default mode every case takes under 0.3 s, except the FIFO case at 3.0 s, which is its own kill limit. In collect mode, `adversary_a_loop_in_a_module_ends_with_the_step_budget` takes 2.5 s and the FIFO case 3.0 s; the rest are under 1 s. The 2,000-module chain the brief asked for runs and exits 0 in 0.66 s in default mode but 18.6 s in collect mode, so the case now uses 200 modules.

**Commands:**
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell-cli --test main --no-fail-fast` → `67 tests run: 63 passed, 4 failed` (`run-2.log`, `mutant-baseline.log`).
- The same with `--features swell/collect-every-safe-point`, before I shrank my slow cases → `67 tests run: 60 passed, 4 failed, 3 timed out`. Timed out: `a_memory_budget_exits_4` and two of my cases (since shrunk). No identity or GC failure.
- The same, collect mode, `-E 'test(/adversary_/)'`, after shrinking → `39 tests run: 35 passed, 4 failed`.
- `sh adversary-1/base-collect.sh` (the base `5f09f906`'s four files, collect mode, one test) → `TIMEOUT [ 60.002s] … a_memory_budget_exits_4`. Files put back.
- `sh adversary-1/mutants.sh`, results in `adversary-1/mutants.log`:

| mutant | killed by the unit's tests? |
|---|---|
| map keyed by the specifier as written | yes (the cycle test) |
| referrer's directory replaced by the current directory | yes |
| keep condition inverted for static requests | yes |
| no checkpoint after the evaluation | yes (the TLA test) |
| any specifier accepted | yes (the bare-specifier test) |
| rejected evaluation exits 0 | no; caught by my cases |
| root path not canonical | no; caught by my cases |
| imported parse error dropped | no; caught by my cases |

- `git status --short` after every plant: ` M crates/cli/tests/shell.rs` only.

**Not attacked:**
- Hard links. Two hard links to one file give two modules; that is the story's "one module per canonical path", so I did not count it.
- File races (the file changing between the path check and the read).
- An unbounded number of `import()` requests the shell keeps (that keeping existed on the base).
- A FIFO as the root file (`swell fifo` already hung on the base).
- A Windows path form.
- I could not see the page's example run on its own: it has no output, and the unit's `main.mjs` test covers it.

```findings
- file: crates/cli/src/shell.rs
  line: 156
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'With --nesting 20 an imported file nested 50 deep exits 1 with "uncaught SyntaxError: nesting deeper than parser_nesting", where the usage text and the page name exit 5 for parser_nesting.'
- file: crates/cli/src/shell.rs
  line: 137
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: An import of a FIFO blocks in fs::read inside the load hook, and the run was still running 3 s after --timeout 100, so the timeout does not bound a module run.
- file: crates/cli/src/shell.rs
  line: 119
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The specifier is converted with from_utf16_lossy, so import "./\uD800.mjs" loads the file named U+FFFD.mjs and the run exits 0 instead of failing the load.
- file: crates/cli/src/shell.rs
  line: 137
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The loader reads an imported file with no bound from --memory; an import of /dev/zero with --memory 8000000 grew to a 400 MB address-space cap and exited 1 with out of memory, not 4.
- file: crates/cli/src/shell.rs
  line: 332
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: A mutant that makes a rejected evaluation promise exit 0 passes all 12 of the unit's tests, because no test has a module body that throws.
- file: crates/cli/src/main.rs
  line: 80
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A mutant that keeps the root's path as given instead of canonical passes all 12 of the unit's tests, because every test passes a canonical absolute path.
- file: crates/cli/src/shell.rs
  line: 156
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A mutant that drops the parse error of an imported file passes all 12 of the unit's tests, because no test imports a file that does not parse.
- file: website/docs/embedding.md
  line: 233
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The page says an import() stays pending, but one with an attribute rejects with a TypeError, and its exit table (2 syntax error, 64 unreadable or not UTF-8) does not say that an imported file gives exit 1.
- file: crates/cli/tests/shell.rs
  line: 145
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: a_memory_budget_exits_4 times out at 60 s in the collect-every-safe-point mode on the base's four files too, and a_step_budget_ends_a_loop_with_status_3 takes 36.2 s in that mode.
```

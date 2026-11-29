---
format: aep.planning-md/3
id: review-result:adversary-cliloader-pass-2
kind: review-result
status: active
title: 'Adversary pass 2 on the unit cliloader: red, 16 cases, 3 failing, 7 findings, 2 mutants the unit''s tests miss'
relations:
- reviews: story:cli-module-loader
revision: 1
---
Adversary pass 2 on the unit cliloader of wave big-3, on impl/cliloader at 5c025f31 (correction 1 and what pass 1 left), 2026-11-29.
The adversary's own report follows as it was given.

unit: cliloader
verdict: red
cases: executed 69→85, red 3
origin: introduced 6, pre-existing 1, undecided 0
wrote-outside-worktree: <scratch>/wave3/cliloader/adversary-2/ (logs, `mutants.sh`, `acceptance.sh`, `shell.rs.head`, `shell.rs.mine`, `mine-renamed.rs`, `takeover.diff`)
needs-coordinator: yes. The order's collect-mode filter `-E 'not test(=a_memory_budget_exits_4)'` matches nothing: the test's name is `shell::a_memory_budget_exits_4`, so it ran and timed out at 60 s. The filter that works is `not test(=shell::a_memory_budget_exits_4)`. P2 and P3 also need a call on ruling 1.

**Result:** pass 2 on head `5c025f31` is red. The head itself passes in default mode, 69 of 69. 3 of my 16 new cases fail, and 2 of the correction's mutants pass all 69 of the unit's tests.

**Pass-1 findings:**
- **F1** closed: an imported file nested too deep exits 5 (`a_nesting_limit_in_an_imported_file_exits_5`).
- **F2** closed for imports: a FIFO, or a link to one, is refused with `not a regular file` in 0.03 s. A FIFO named on the command line is in the backlog.
- **F3** closed: lone high, lone low and reversed surrogates are refused with `the specifier is not well-formed Unicode`.
- **F4** closed for devices and for files over the budget. A sparse 16 GiB file exits 4 in 0.13 s without being read. With `--memory max` the charge is accepted, and the read stopped only at my 400 MB address-space cap: exit 1 `out of memory`. The budget the user sets is the only limit.
- **F5, F6, F7** closed, each mutant run once:

  | mutant | tests that now fail |
  |---|---|
  | rejected evaluation exits 0 | `a_module_body_that_throws_exits_1`, `a_rejected_top_level_await_exits_1`, `a_root_that_throws_after_its_dependency_awaited_exits_1`, `a_deep_recursion_in_a_module_exits_5` |
  | root path as given | `the_root_under_another_spelling_runs_once` |
  | parse error of an import dropped | `an_imported_file_with_a_syntax_error_exits_1_with_its_message`, `a_nesting_limit_in_an_imported_file_exits_5` |

- **F8** closed, apart from P7 below.
- **F9** open, older, in the backlog. Confirmed again: `a_memory_budget_exits_4` times out at 60 s, and `a_step_budget_ends_a_loop_with_status_3` takes 32.7 s in collect mode.

**How the unit took over my 39 cases** (`adversary-2/takeover.diff`): no assertion was weakened. Apart from what rulings 1, 3 and 4 state for the four red cases, the changes are renames and formatting. With `--steps 400` the step-budget case still ends inside the loop: it asserts stdout `start\n` and the budget's line, and the module has only the `print` before the loop.

**Findings:**
- **P1** — a file under `/proc` loads as an empty module, with no error. `/proc/version` reached by a relative specifier, or through a link, is a regular file of length 0 that has content. The loader charges 0 bytes, reads 0 with `take(0)`, and the run exits 0 printing `root`. `import { x } from "…/proc/self/status"` gives `no export named x`. Before the correction the content was read. A file that grows between the length check and the read is cut the same way, without a word; I could not make that race happen on demand, and `/proc` is the case that can be reproduced. Code: `crates/cli/src/shell.rs:188`; case: `crates/cli/tests/shell.rs:1568`. Origin: introduced.
- **P2** — status 5 is read from the message text. `-e "throw new SyntaxError('nesting deeper than parser_nesting (7)')"` exits 5, with the line `swell: uncaught SyntaxError: nesting deeper than parser_nesting (7) at 1:1`, though no nesting limit was reached. Code: `shell.rs:435`; case: `shell.rs:1452`. Origin: introduced.
- **P3** — the same holds for the `RangeError`, so the two behave alike. `throw new RangeError('frame_depth exceeded')` exits 5 with `swell: uncaught RangeError: frame_depth exceeded at 1:1`. This was already so on the base. Code: `shell.rs:434`; case: `shell.rs:1462`. Origin: pre-existing.
- **P4** — no test of the unit's 69 catches the Unicode check moved after `resolve`. Under that mutant a bare lone surrogate is refused with the bare-specifier reason instead. My case at `shell.rs:1658` catches it. Code: `shell.rs:123`. Origin: introduced.
- **P5** — no test of the unit's 69 catches `take` removed, but it can be tested, contrary to the unit's report. Without `take`, `/proc/version` is read, the import fails with a `SyntaxError`, and my P1 case turns green. Code: `shell.rs:188`. Origin: introduced.
- **P6** — "the charge dropped before the parse" is a mutant no test can catch. A dropped charge is given back only at the next host charge or after a GC sweep (`crates/swell/src/host/host_bytes.rs`), so `drop(charge)` at `shell.rs:171` has no visible effect where it stands. The comment's "given back after the parse" in effect means "at the next import's charge or the next sweep". The effective behaviour is right: my cases at `shell.rs:1814`, `1829` and `1841` pass. Origin: introduced.
- **P7** — sentences on the page and in `--help` that the binary does not hold:
  - Row 1 says an imported file that "cannot be loaded" exits 1, but one longer than the budget exits 4 (the unit's test `an_import_longer_than_the_memory_budget_has_left_exits_4_unread`).
  - Row 5 says the `parser_nesting` error exits 5 "in `eval` code", but eval in a promise job (script or module) exits 0 with nothing on stderr. The shell drops rejected jobs.
  - Row 5 also gives 5 for a `SyntaxError` the script throws itself (P2).
  - Where: `website/docs/embedding.md:260`, `:264`; `crates/cli/src/args.rs:53`, `:58`. Origin: introduced.

**What held under attack:**
- **Ruling 1:** exit 5 with one line each for `new Function`, eval in a module, eval after `await`, and an import of the deep file reached from two importers. Exit 0 when the error is caught, in a promise job, or in an `import()` that stays pending. `new RegExp` with 5000 nested groups exits 5. `JSON.parse` of 5000 nested arrays succeeds.
- **Ruling 3, links:** links to a FIFO, to `/dev/null` and to a directory are refused with `not a regular file`. A dangling link gives `No such file or directory (os error 2)`. An empty file loads as an empty module.
- **Ruling 3, the charge:** under `--memory 8000000`, measured with comment-only files to within 1,000 bytes:
  - The largest file that loads as an import is 2,531,250 bytes. As the root module it is 3,797,851.
  - While both live, the engine keeps about 2 bytes per byte and the loader charges 1 more.
  - A file of half the budget (4,000,000 bytes) does not load, even as the root module.
  - A chain of 3 imports of 950,000 bytes loads; one import of 2,850,000 does not.
- **Leaks:** each error path gives the charge back when it drops. Every load error, interrupt or step budget ends the run, so no later import in the same run could show a leak.
- **Ruling 4:** a surrogate pair naming 😀.mjs loads, and a file named U+FFFD loads when imported by that name. A NUL gives `swell: uncaught TypeError: cannot load "./a\0.mjs": file name contained an unexpected NUL byte`.

**Mutants of the correction** (`adversary-2/mutants.log`):

| mutant | caught by the unit's 69? |
|---|---|
| file opened before the metadata check | yes: the FIFO case |
| charge made after the read | yes: the too-long case |
| status 5 for every `SyntaxError` | yes: 4 tests |
| status 5 only for imports, not eval | yes: the eval case |
| charge of half the length | yes: the too-long case |
| Unicode check after `resolve` | no (P4) |
| `take` removed | no (P5) |
| charge dropped before the parse | no; no test can catch it (P6) |

**My cases:** 16 tests named `adversary2_*`, uncommitted, at `<trees>/swell-impl-cliloader/crates/cli/tests/shell.rs` lines 1432 to the end. The 3 red: `…nesting_words_exits_1` (1452), `…frame_depth_words_exits_1` (1462), `…proc_file_is_not_loaded_as_an_empty_module` (1568). `adversary2_probe_the_largest_file_that_loads_under_8000000` is a measuring probe and takes 2.4 s; it is the only one of my cases over 1 s, and I did not run it in collect mode. The other 15 take under 0.3 s in either mode.

**Commands** (the head's checks ran with my file set aside and put back after; `git status --short` shows only ` M crates/cli/tests/shell.rs`):
- `SLOT_TIMEOUT=30m cargo nextest run --locked -p swell-cli --test main` → `69 tests run: 69 passed, 0 skipped`, exit 0. No test over 1 s.
- The same with `--features swell/collect-every-safe-point -E 'not test(=a_memory_budget_exits_4)'` → `69 tests run: 68 passed, 1 timed out`. The timeout is `a_memory_budget_exits_4` at 60.1 s, which the filter did not exclude. Over 1 s: `a_step_budget_ends_a_loop_with_status_3` at 32.7 s.
- `cargo fmt --all -- --check` → exit 0.
- `cargo clippy --locked -p swell-cli --all-targets -- -D warnings` → `Finished`, exit 0.
- `grep -c adversary crates/cli/tests/shell.rs` → 0 on the head, 44 with my cases.
- `git diff --name-only 5f09f906..HEAD` → 18 paths, all under `crates/cli/` plus `website/docs/embedding.md`.
- No `unsafe`, `.unwrap(` or `.expect(` in `crates/cli/src`. The only dependencies are `swell` and `swell-syntax`, both path crates of the repository.
- With my cases: default lane `84 tests run: 81 passed, 3 failed`, plus the last case alone (`3 tests run: 3 passed`). Collect mode on my cases without the probe: `15 tests run: 12 passed, 3 failed`.

**Not attacked:**
- A file that grows or shrinks between the length check and the read: the binary has no pause between the two calls that a test could use without a FIFO.
- A socket.
- The root file's own read.
- A Windows path form.

```findings
- file: crates/cli/src/shell.rs
  line: 188
  category: boundary
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: A regular file of metadata length 0 that has content (/proc/version, reached by a relative specifier or a link) is read with take(0) and loads silently as an empty module, the run exiting 0, where before the correction its content was read.
- file: crates/cli/src/shell.rs
  line: 435
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: A SyntaxError that a script throws itself with the words of the parser_nesting message exits 5 although no nesting limit was reached, because status 5 is read from the message.
- file: crates/cli/src/shell.rs
  line: 434
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: A RangeError that a script throws itself with the message frame_depth exceeded exits 5 the same way, which was already so on the base.
- file: crates/cli/src/shell.rs
  line: 123
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Moving the well-formed Unicode check after resolve passes all 69 of the unit's tests and is caught only by the adversary case of a bare lone surrogate.
- file: crates/cli/src/shell.rs
  line: 188
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Removing take(length) passes all 69 of the unit's tests although it is observable through a /proc file, so the unit's claim that it cannot be tested does not hold.
- file: crates/cli/src/shell.rs
  line: 171
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the charge before the parse instead of after cannot be caught, because a dropped HostBytes is credited only at the next host charge or sweep, so the charge is in effect held until the next import or sweep whatever the place of the drop.
- file: website/docs/embedding.md
  line: 260
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Row 1 says an import that cannot be loaded exits 1 while one longer than the budget exits 4, and row 5 says a nesting error in eval code exits 5 while one in a promise job exits 0 and a SyntaxError a script throws with those words exits 5.
```

---
format: aep.planning-md/3
id: review-result:slice-17-round-1-panel
kind: review-result
status: active
title: 'Slice 17, round 1: the four plan critics and the read of the revision'
relations:
- reviews: story:slice-17-conformance-close
- reviews: story:tail-calls-replace-the-frame
revision: 1
---
## What was read

The draft stories of slice 17 (tail calls) on the plan branch, read once by the four plan
critics on 2026-11-29; the decomposer revised on their findings (head `d569f486` of the
plan branch) and the coordinating session read the revision.

## The scope critic

needs-revision

1. `story:tail-calls-replace-the-frame`, Change item 3, last sentence (blocking). The story hands the `using` blocker to slice 15 ("slice 15's compile of `using` raises the same blocker around the block; no `using` exists on the base").
   - Evidence: `AGENTS.md` fixes the delivery order `...,13,14,15,16,17,...`, so slice 17 lands after slice 15's `using`. The story's own base then holds `using`. I found no mention of tail calls in slice 15's plan. Its `plan-15/report.md` does not exist yet, and `plan/slice-15` has no commit past `ce8b09cb`.
   - Result: a `return f()` inside a `using` block would be marked as a tail call and the disposal would silently not run. No test or list names this.
   - Settle: say that if `using` exists on the story's base, this story adds the blocker and a row of `a_call_is_a_tail_call_only_where_the_draft_says`. If it does not, the story tells the coordinator to add an edge from slice 15's `using` story. Add `test/language/statements/using/` and `test/language/statements/await-using/` to `guard-dirs.txt`. They have 60 passing runs in the base.

2. `story:tail-calls-replace-the-frame`, Acceptance, check (a) (note). The text says the base run "restricted to the same cases" prints `passed 38722 bound 38722 B 38722 F 34 R 34`.
   - Evidence: I restricted the base run to the 3,899 part cases and ran `check.sh`: `passed 3865 bound 3865 B 3865 F 34 R 34`. 38722 holds only for the whole file, as in the Change item "Failing tests first". Both the 3865 and the 3,864 + 1 are consistent.
   - Settle: give both outputs, one for the whole file and one for the part. A unit that sees 3865 will otherwise think the check is broken.

3. `story:tail-calls-replace-the-frame`, guard, Acceptance (b) (note). The guard is 3,864 cases under 33 directories.
   - Evidence: the base has 36,077 passing strict runs, and tail calls are live in all of them, including strict harness code. Directories absent from the guard hold many passing runs: `statements/class/` 8,691, `expressions/class/` 8,076, `expressions/object/` 2,252, `built-ins/Promise/` 1,280, `statements/function/` 783, `expressions/function/` 484, `Function/prototype/bind/` 200. All are strict-method or callback code with `return x.m()`.
   - A regression there is found only by the close's check (3), and nothing says who owns it (item 4).
   - Settle: add class, object, function, Promise and bind to `guard-dirs.txt`, with the 8.3 % part run re-measured, or state that the full run on the join is the guard for them.

4. `story:slice-17-conformance-close`, Acceptance (3) (note). It catches any run that passed at the start and fails now, but the Change section routes only slice-17 cases back to story 1. A regressed run outside slice 17 has no owner. Settle: add one sentence, "a regressed run goes back to `story:tail-calls-replace-the-frame`". The same sentence covers epic acceptance 2 (no pass count lower), which has no named check in the close; (3) implies it.

5. `story:tail-calls-replace-the-frame`, HOST numbers (note). Story 1 takes "the next free three" after HOST-225, and the test names carry the number (`host_226_...`). Other slices' stories do the same, so two slices will collide on the same names in `requirements.txt` and `main.rs`. Settle: the coordinator gives each slice a number range, or the names drop the number.

6. `story:tail-calls-replace-the-frame`, front-matter `scope` (note). `Writes` names "the `.disasm` files a mark changes" and the `tests/sources` files; the `scope` list has only `tail-calls.js` and `.disasm`. `crates/swell/tests/main.rs` is generated and named only as "not written". Settle: add `crates/compiler/tests/sources/*.disasm` to `scope`.

7. `story:slice-17-conformance-close`, Change, `sections.txt` (note). It says "after the `[[Call]]` section (line 92)". Line 91 is the `section` line, line 92 the `path`, and the `omit` is line 93. Settle: say "after line 93".

8. `story:tail-calls-replace-the-frame`, size (note). The story is large: compiler mark and `disasm`, interpreter replacement, five limits, the design text, three requirements and six tests. A clean cut exists: compiler plus `Tail*` read as plain `Call*`, then the replacement and limits. The decomposer's argument for one story holds, because the first half changes no test262 outcome. I do not ask for a cut.

Checked and right:
- Coverage and the counts. I extracted 6 promises from the epic: strict-code replacement, no other construct, the two "Open" questions, constraints, and acceptance 1 to 6. All 6 trace to an item. The close has no gap against the epic. Reach is limited to the HOST requirements (Q7).
- `lists.sh` prints `slice 35 lists 35 incoming 0`. `guard.sh` output is byte-identical to the committed guard (3,864 lines).
- 3,864 + 35 = 3,899 unique cases and 7,079 runs. The 18 `sections.txt` prefixes give 6+2+1+2+1+1+2+1+2+1+4+2+1+1+3+3+1+1 = 35.
- A scan of the pinned checkout finds exactly the 35 cases plus `harness/tcoHelper.js` for `tcoHelper`.
- 18 + 16 = 34 failing, all `frame_depth exceeded`; 31 `onlyStrict` + 4 `noStrict` = 35 runs. The base slice line reads `35 35 0 0 35 1 34 0`.
- Overlapping `path` lines across sections are allowed by `sections.rs`. HOST-225 is the last requirement. `tail_calls` sorts between `tagged_templates` and `template_literals` in `main.rs`.

Out of my lane: the checkability of the six-test timing claims (acceptance critic) and the ordering of the close behind the other slices' closes (parallel-safety critic).

Open questions, my view:
- Q1: A. The marking is syntactic. A run-time check of `Call` then `Return` cannot see the try and finally blockers.
- Q2: A. Choosing B would let `f(){return f()}` be unbounded by steps and break epic acceptance 6.
- Q3: A. The epic is strict function code only and says nothing on spread. B would narrow the promise.
- Q4: A. B loses the caller's frame on a memory error.
- Q5: A.
- Q6: A. The epic does not ask for changes to builtins or Proxy. The two `omit` lines record it where the gate reads it, as the epic requires.
- Q7: A is acceptable. The epic requires tests, not requirements, but story 1 also adds `docs/design/host-interface.md` wording on `frame_depth`, and a changed meaning needs a requirement. Finding 5 follows from this choice.

I wrote nothing in the repository.


## The acceptance critic

needs-revision

1. `story:tail-calls-replace-the-frame` — Acceptance, test262 (a) — blocking. The story quotes the wrong output for the base run restricted to the part.
   - The text reads: "over the decomposition's base run, restricted to the same cases, it exits 1, prints 34 lines `failing` and `passed 38722 bound 38722 B 38722 F 34 R 34`". 38722 is the full-run count. It comes out only when the after file is the whole base run.
   - Evidence: I cut `runs.tsv` to the 3,899 cases of `story-tail-calls.cases.txt` plus `guard-calls.cases.txt`, which is 7,079 runs. `cd <wt> && sh docs/plan/slice-17/check.sh docs/plan/slice-17/story-tail-calls.cases.txt .out/test262-base/runs.tsv <cut file>` printed `passed 3865 bound 3865 B 3865 F 34 R 34`. With the whole base copied as the after file it printed `passed 38722 bound 38722 B 38722 F 34 R 34`.
   - The Change item "Failing tests first" uses the full-run form, so 38722 is right there. The acceptance sentence must read `passed 3865 bound 3865 B 3865 F 34 R 34`. After the fix the part run reads P 3899 against bound 3899, which I added up: 3865+34-0.

2. `story:tail-calls-replace-the-frame` — Acceptance, "six tests ... pass in both collection modes", and Change item 8 — blocking. The test sizes cannot meet the 2 s collect-mode bound.
   - Item 8 and HOST-227 fix these sizes: HOST-226 runs `f(5000)`, HOST-227 uses `steps_per_entry` 100,000, the memory test runs a 5,000-call recursion, and each loop may reach 10,000 iterations. The same item bounds each test at 1.5 CPU s by default and 2 s with `collect-every-safe-point`.
   - `AGENTS.md` line 436 says: "In that mode every instruction is a safe point that collects, so a loop costs about a hundred times what it costs in the default mode".
   - Earlier tests scale the count per mode: `async_functions.rs:894` uses 1,000, or 100 in collect mode. `budgets.rs:372` and `generators.rs:369` do the same.
   - A `Terminated(StepBudget)` at 100,000 steps means 100,000 collections of the whole heap. A 5,000-call recursion is about 50,000. Neither fits in 2 s.
   - Settle it: give each test a count constant per mode, as `RESUMED_LOOP` does. Make HOST-227's text name no fixed 100,000, or scale the step limit. Frame depth 8 needs only `f(50)` to show the replacement.

3. `story:tail-calls-replace-the-frame` — Acceptance, collect-mode commands — note. They differ from the gate's.
   - The story writes "the same with `--features collect-every-safe-point`".
   - `taskfiles/collect-mode.yml` runs that mode with `--config .cargo/collect-profile.toml --cargo-profile collect` (opt-level 1). The story's form builds at opt-level 0, which is slower and a different binary from the gate's.
   - No `SLOT_TIMEOUT` is named for these 13-module runs, so the default 10-minute pool limit applies.
   - Settle it: use the gate's flags and name `SLOT_TIMEOUT=30m`, or give `slot task test-collect`.

4. `story:tail-calls-replace-the-frame` — Acceptance, Change items 1 and 5 — note. The design text has no check.
   - The `engine.md` paragraph "Tail calls." and the `host-interface.md` sentence are deliverables. The close story cites the paragraph as its source for the omissions. Nothing in the acceptance shows them.
   - Before the work there is none: `grep -c 'Tail calls' docs/design/engine.md` should show the heading absent today. Add a check that the heading appears once between "Depth bounds" and "Suspended frames".

5. `story:tail-calls-replace-the-frame` — Context, last paragraph, against Change item 3 — note. The two texts disagree on `a?.()`.
   - Context says "An optional call `a?.()` is in tail position if 15.10.2 lists it". Item 3 has `TailExpr` expand `Expr::OptionalCall` unconditionally.
   - The text of 15.10.2 is not in the repository. The test `a_call_is_a_tail_call_only_where_the_draft_says` and the "unmarked" table therefore rest on the implementor reading the pinned draft.
   - Settle it: put the position table, with `a?.()` and `a?.b()` decided, into the paragraph of item 1. Make the compile test's table that list.

6. `story:tail-calls-replace-the-frame` — Change item 8, `frames_that_must_not_be_replaced_keep_their_frame` — note. The generator case is not observable as written.
   - It reads: "a call in a ... generator is not replaced: the recursion past `frame_depth 8` throws".
   - A generator call that returns another call does not recurse through the generator's frame. `next` is a builtin callee and is never replaced anyway. The recursion test cannot tell a replaced generator frame from a kept one.
   - Settle it: observe `GeneratorDone`. After `return h()` in a generator, `it.next()` answers `done: true` and a second `next` does not throw "already running".

7. `story:tail-calls-replace-the-frame` — Context, "`compile_function`, `function.rs` line 50" — note. The line is wrong.
   - `crates/compiler/src/function.rs:50` is a doc comment. `compile_function` starts at line 82, and `compile_script_body` at 64.
   - Every other line number I checked is right: `dispatch.rs` 1775, `budget.rs` 56, `mod.rs` 224 and 230, `bytecode.rs` 532, 1126 and 1190, `disasm.rs` 476, `expression.rs` 678–702, and `statement.rs` 471, 543 and 402.

8. `story:slice-17-conformance-close` — Change, "`close-into-17.tsv`", against `docs/plan/slice-17/lists.sh` — note. The file names disagree.
   - `lists.sh` reads `incoming.tsv`. Its header says a close that moves cases in "writes the file" under that name. The close story writes `docs/plan/slice-17/close-into-17.tsv`, and its acceptance (4) reads that name.
   - Acceptance (5) runs `lists.sh` before the close, so it passes. After a close that brings cases in, `lists.sh` over the later run would print `missing` for them.
   - Settle it: one file name, in `lists.sh` or in the story.

9. `set` — Story size — note. Story 1 has a clean cut that the decomposer says does not exist.
   - Story 1 says the mark and the replacement "cannot be shown apart".
   - They can. Story A would hold the `Tail*` instructions, `tail.rs` in the compiler, the compile test and the goldens, with the interpreter arms equal to `Call*`. Story B would hold `interp/tail.rs`, `replace_frame`, HOST-226 to HOST-228 and the 34 runs.
   - Both would have to be built in order, so the cut gains no parallel work. I do not call it blocking.

Checked and right:
- Counts: 35 cases and 35 runs (31 `onlyStrict`, 4 `noStrict`), 34 failing, all with `frame_depth exceeded`. The 18 and 16 split and every per-directory count add up. The guard list has 3,864 cases, `guard.sh` is byte-identical, the part has 3,899 cases and 7,079 runs (8.3 % of 85,556), and `lists.sh` prints `slice 35 lists 35 incoming 0`.
- The 18 `path` lines of the close match 35 cases in total (6+2+1+2+1+1+2+1+2+1+4+2+1+1+3+3+1+1) and no other file of the suite. A section overlap with `[[Call]]` and Proxy is allowed by `sections.rs`. Acceptance (c) gives 34 over the part, and the `finally` block of `tco-catch-finally` is compiled after `PopControl`.

Open questions:
- Q1 A, Q2 A (decision 3 already counts one step per call into an ECMAScript function), Q3 A, Q4 A, Q5 A, Q6 A, Q7 A.

Out of my lane: the shared files in story 1 (`dispatch.rs`, `lib.rs`, `engine.md`, the requirement numbers) are for the parallel-safety critic. A mark with no replacement changes no outcome, which is a design question for the design critic.


## The design critic

needs-revision

**Findings**

1. `tail-calls-replace-the-frame` — Change item 8, Acceptance, Writes — blocking. Existing swell tests recurse in strict code through `return f(...)` and expect a `RangeError`. Class bodies are always strict, so under this story those recursions become tail calls and stop raising it. The story names none of these tests, and its Writes list has none of the files.
   - Evidence, `crates/swell/tests/classes.rs:584`: `class A { m(n) { return this.m(n + 1); } static s(n) { return A.s(n + 1); } ... }`. The test is `a_method_recursion_stops_at_frame_depth`. It asserts `range(function () { new A().m(0); })` and `range(function () { A.s(0); })`, in both modes.
   - Evidence, `crates/swell/tests/private_methods.rs:577` (`a_private_method_recursion_stops_at_frame_depth`): `#m(n) { return this.#m(n + 1); }` and `static #s(n) { return A.#s(n + 1); }`, asserting `RangeError`.
   - Evidence, `crates/swell/tests/class_fields.rs:530` (`new_in_an_initializer_stops_at_frame_depth`): `class S { static a = (function g() { return g(); })(); }`, asserting `RangeError`. The function sits in class code, so it is strict.
   - Each recursion now ends in the step budget or runs on, not in `RangeError`. The `classes.rs` doc comment says a missed depth check there "ran into the 60 s bound before".
   - Only `classes::` is in the story's acceptance regex (`crates/swell/tests/classes.rs`), and that test goes red with no unit step to fix it. `private_methods::` and `class_fields::` are not in the regex, so they would only fail at the join gate.
   - Settle by doing four things.
     - Name these three tests as changed.
     - Say how they change: make the recursion non-tail (`return 1 + this.m(n + 1)`) so each still tests `frame_depth`.
     - Add `crates/swell/tests/classes.rs`, `private_methods.rs` and `class_fields.rs` to Writes, and `private_methods::` and `class_fields::` to the acceptance regex.
     - Tell the unit to run every module whose file sets `frame_depth`. `grep -rl frame_depth crates/swell/tests` lists about 30 files, and I did not check them all. Strict-class recursion is the shape to grep for.

2. `tail-calls-replace-the-frame` — Change item 3, the try-block counter — note. `tco-catch` (return in the catch block of a `try`/`catch` without `finally`) needs the counter to lower before the catch body is compiled.
   - In `statement.rs`, the catch handler region ends at `block_end` (about lines 1090 to 1110, `Task::Handler{kind: Catch, end: block_end}`).
   - The counter's lowering task must sit at that same point. Add this to the compile test table: a call in the `try` block is not marked, and a call in the `catch` block of a `try`/`catch` without `finally` is marked. The cases in Context already include the second.

3. `tail-calls-replace-the-frame` — Q7 and item 7 — note. The memory behaviour has a test (`a_tail_recursion_holds_one_frame_of_memory`) and a paragraph, but no HOST requirement. HOST-171 (`heap_bytes()` at most `memory_bytes`) already covers the refusal. A fourth requirement is optional and not blocking.

4. `set` — note. Story 2 declares `depends_on` story 1. Story 1 is one vertical story and its mark/replace cut is argued in Context; I see no clean seam to split it.

**Checked and right**
- Edges walked: 4 inside the set, 2 to other epics (slice 16 and slice 18). No cycle. The one acceptance read across stories (story 2 reads story 1's case list) has its `depends_on` edge.
- `lists.sh` prints `slice 35 lists 35 incoming 0`. The suite has 35 files with `tail-call-optimization`. The `frame_depth exceeded` message matches 34 runs, all of them `tco` cases, and no other case. The suite's `tcoHelper.js` sets `$MAX_ITERATIONS` to 100,000. The runner's steps are 2^30 and memory is 512 MiB, so a tail recursion fits in both.

**Q3, frames never replaced.**
- The 35 cases pass with the default. I read the three `try` cases. `tco-catch` returns in a catch block with no `finally`. `tco-finally` and `tco-catch-finally` return in the `finally` block. There, `try_statement` pushes `PopControl(Some(key))` before the finally body (`statement.rs:1183`), so no `Control::Finally` is open and the call is marked.
- No case has a `for-of`, a generator, a `new` call or a spread argument.
- The four `tco-non-eval-*` cases are sloppy scripts calling a strict function. That function's `eval(n - 1)` has a non-`%eval%` callee, which the story makes a tail call.

**Q6, calls through builtins left ordinary.**
- Only `built-ins/Proxy/revocable/tco-fn-realm.js` calls a non-ECMAScript callee. A revoked Proxy takes the ordinary path, so the `TypeError` is raised in the running frame's realm, as on the base where the case passes.
- No other case goes through `call`, `apply`, `Reflect.apply` or a bound function.

**Q4, charge and credit order (A fits).**
- `engine.md` lines 1011 to 1012 say a frame's charge is in one place at a time and is credited where it leaves.
- `make_frame` charges and `pop_frame` credits, and a refusal leaves the caller's frame on the stack for `drop_frames` to credit. So `heap_bytes()` never passes `memory_bytes` (HOST-171).
- Option B would credit the caller before the callee's charge could be refused, and would lose the caller's frame on that error.

**Answers to the open questions**
- Q1: A.
- Q2: A.
- Q3: A, and keep the spread call replaced (not B). No case needs it.
- Q4: A.
- Q5: A.
- Q6: A.
- Q7: A. Optionally add a fourth requirement for the memory behaviour.


## The parallel critic

needs-revision

1. `story:tail-calls-replace-the-frame`, Change item 3 (last sentence), blocking. The `using` blocker is a duty on a story that does not exist yet.
   - The text reads "slice 15's compile of `using` raises the same blocker around the block; no `using` exists on the base".
   - Nothing carries that duty to slice 15. There is no edge and no mention in `waves-section.md`, and the slice 15 stories are not drafted (no `plan/slice-15` diff against `ce8b09cb`).
   - If slice 15 lands first, its disposal code may not be a `Control::Finally`. Story 1's rule reads only `Control::Finally` and the counter. A `return f()` in a block with `using` would then replace the frame before disposal runs, and no test262 case in slice 17 shows it.
   - Evidence: `git diff --name-only ce8b09cb HEAD` of `swell-plan-slice-15` lists nothing.
   - What settles it: either an edge between slice 15's `using` story and this one that records `crates/compiler/src/lib.rs` and `statement.rs` as the reason, or a sentence the coordinator copies into the slice 15 brief, plus a line in `waves-section.md`. Alternatively story 1 exposes one named method (`Compiler::tail_blocked()`) that slice 15 must call, so the rule lives in `tail.rs`.

2. `story:tail-calls-replace-the-frame`, Writes line and Change item 5 versus the Acceptance, note. The story says `crates/swell/tests/main.rs` is "generated and not in scope".
   - The acceptance needs `sh taskfiles/test-main.sh check` to exit 0 and `tail_calls::` to count 5 tests. Both need the `mod tail_calls;` line committed.
   - `AGENTS.md` line 666 says the unit "runs the generator and commits `tests/main.rs` with it". Slice 16 repeats the same wording.
   - What settles it: list `crates/swell/tests/main.rs` in Writes as "one line, by `test-main.sh write`".

3. `story:tail-calls-replace-the-frame`, Change item 7, note. The numbers HOST-226 to HOST-228 appear in the test names `host_226_...` and in `requirements.txt`. The story says "the coordinator renumbers on the join if two slices took the same".
   - A renumber means renaming test functions and lines in three files, which is not mechanical.
   - Slice 16 takes no new number (it moves HOST-89, 131, 87, 130, 134). Slices 13, 14, 15, 18 and 19 are not drafted, so a clash cannot be shown today.
   - What settles it: the coordinator reserves 226 to 228 for slice 17 in the other briefs, or the test names drop the number.

4. `story:tail-calls-replace-the-frame`, Change item 8 and item 5, note. The goldens of other slices can go stale without a textual conflict.
   - A new `crates/compiler/tests/sources/*.disasm` from another story that has a `return g(...)` in strict code or in a class method keeps `Call` and `Return`. After the join it no longer matches (`disassembly_matches_for_each_source`, `compile.rs:181`). Class code is strict, so slices 15 and 18 can hit this.
   - Story 1 says only "the `.disasm` files of other sources that a mark changes, each regenerated".
   - What settles it: one sentence that the coordinator regenerates the goldens of `crates/compiler/tests/sources` on the join (the `.disasm` of every wave story), because that conflict is semantic and not textual.

5. `story:tail-calls-replace-the-frame`, Change item 3, note. The `Compiler` struct fields (`lib.rs:790`) have no insertion point named: "gets the state the rule reads".
   - A field added anywhere in the middle of a struct that slice 15 or 18 also extends makes a hunk collision. Item 5 names the `Task` variants "after `Task::Strict`" but not the fields. `function.rs` is "only if the entry flag is set there", and slice 18 (Annex B hoisting) is likely to write the same function.
   - What settles it: name the field's place (for example, after `chains`) and the place of the `Task` pair; say which function of `function.rs` is touched.

Insertion points and merge (the question the coordinator put):

| File | Likely shared with | Hunk | Mechanical |
|---|---|---|---|
| `crates/compiler/src/bytecode.rs` | 15 (`using` instructions) | 4 variants after `CallEvalSpread` (line 532); arms in the two `target()` lists (lines 1126, 1190) | Yes, if the others append elsewhere. Both sides inserting after line 532, or at the end of the `target()` match (`UninitializeEnv`, `JumpIfNotUndefined`), would give an adjacent conflict that keeps both sides. |
| `crates/compiler/src/disasm.rs` | 15 | arm after `I::CallEval` | Yes |
| `crates/compiler/src/statement.rs` | 15 (`using`, `for`), 18 (labelled and `if` function declarations) | `Stmt::Return`, `Stmt::Try`, `Stmt::ForIn` arms | Mostly. The `Return` arm and the `Try` arm are the semantic risk (finding 1). |
| `crates/compiler/src/lib.rs` | 15, 18 | struct fields, `Task` variants and `run` arms, `mod tail;` | Not stated (finding 5) |
| `crates/compiler/src/expression.rs` | 18 (`a?.()`, Annex B) | `Expr::Call` arm (678 to 702), `TaggedTemplate` | Yes |
| `crates/swell/src/interp/dispatch.rs` | 15 (disposal arms) | four arms beside `Call` (575) and `CallSpread` (529) | Yes |
| `crates/swell/src/interp/mod.rs`, `spread.rs` | 15 | `mod tail;` between `super_ref` and `template`; `replace_frame` after `push_frame` (224); one visibility change | Yes |
| `docs/design/engine.md` | 16 (Collector, about 2245), 15 | section 3, lines 924 to 953, one bullet sentence | Yes, a distant hunk |
| `docs/design/host-interface.md` | 16 (sections 11 and 18) | one sentence after the limits table (line 187) | Yes |
| `conformance/host/requirements.txt` | slices that add numbers | three lines appended after HOST-225 | Conflict at the end of the file, resolved by keeping both. The numbers are the risk (finding 3). |
| `crates/swell/tests/main.rs` | all | one `mod` line, between lines 252 and 254 | Yes, regenerated |

Each story's own new files (`tail.rs` in both crates, `tests/tail_calls.rs`) are not shared.

6. `story:slice-17-conformance-close`, note. It writes `sections.txt` after line 92, section 12, `expected.txt`, `expected.digest` and `moves.tsv` together with the closes of slices 13 to 16, 18 and 19. The body says "the coordinator orders the closes by edges", so the collision is named and I count it as handled.
   - The close has no edge to those closes. Until they exist the plan reads as parallel.
   - The `[[Call]]` section line `test262-section sec-ecmascript-function-objects-call-thisargument-argumentslist incomplete 92 86 1` (`expected.txt:284`) changes too, because `call/tco-` cases (6 in `test/language/expressions/call/`) are its cases. The close lists "the lines of the directories that gain a passing case" and not this section line.
   - Settle by listing the section line in the Change.

Reader and producer: I traced 4 acceptance reads of the close to story 1 (its case list, its requirements lines, its "As delivered" text, its engine.md paragraph) and all 4 are covered by the one `depends_on` edge. Story 1 reads no state from the close.

Surfaces: story 1 has 13 cited and 5 inferred (the new files), none unplaced. The close has 6 cited, 2 inferred (new `.tsv` files), none unplaced.

Checked and right:
- The line numbers and symbols of the insertion points (`CallEvalSpread`:532, `target()` lists at 1126 and 1190, `dispatch.rs` 529/530/575/576, `push_frame`:224, `Task::Strict`, `Control::Finally`).
- The 35-line and 3,864-line lists (`wc -l`), the generated `main.rs` ordering `tagged_templates` < `tail_calls` < `template_literals`, and every module in the acceptance filter existing as a file.
- The `sections.txt` shape: an overlapping `path` prefix is allowed (the Annex B section already overlaps).
- The `omit` and `35 35 2` equation.

Out of my lane: whether 15.10.2 is read right (design), the acceptance numbers `38722/34` (acceptance critic).

Open questions, view on parallel-safety only:
- Q1: A. The compiler marks the call, so `tail.rs` and the interpreter stay separate files with few shared hunks.
- Q3 and Q6: A. B would write builtins and Proxy, which slices 13 to 16 touch.
- Q7: A, with finding 3 settled before the join.
- Q2, Q4, Q5: no view.


## The read of the revision

Read by the coordinating session on 2026-11-29, on the revision of the plan branch. Verdict:
the two stories are taken as revised.

- The blocking findings are settled in the story text: the compile of `using` raises and
  lowers a named blocker of `tail.rs` and the join test is named for both orders of merge;
  the three tests of earlier slices that recurse in tail position in strict code keep
  their subject by a recursion outside tail position, with their files in the writes and
  their modules in the acceptance filter; the acceptance gives both outputs of the check
  (the part and the whole base file); every test with a loop or a recursion has a count
  constant per collection mode.
- Decided by the coordinating session: the seven questions of the decomposition on option
  A; no fourth host requirement for the memory behaviour; new requirement numbers from the
  range 226 to 229; no split of the first story; the guard of the story is its part run
  and the full run of the join guards the rest.
- Checked on the revision: `aep plan artifact validate` prints `valid`; `lists.sh` over
  the base run prints `slice 35 lists 35 incoming 0`; the acceptance of the first story
  names the collect mode as the gate runs it and the time of each pool job.
- The critics' place "after line 93" of `sections.txt` was off by one; the close anchors
  on the `omit` line of the `[[Call]]` section.
- Left for the join: the join test of `return f()` after `using` is written by whichever
  of the two stories is merged second.

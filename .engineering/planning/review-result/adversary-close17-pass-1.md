---
format: aep.planning-md/3
id: review-result:adversary-close17-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit close17: no defect of the engine or the runner; six wrong or loose sentences in the design text of the section, nine cases written; corrected'
relations:
- reviews: story:slice-17-conformance-close
revision: 1
---
Adversary pass 1 on the unit close17 of wave big-4, on impl/close17 at 5120c2f2 (before the correction 16ad5652), 2026-11-30.
The adversary's own report follows as it was given.

unit: close17 (slice-17 conformance close), commit `5120c2f2` on `impl/close17`, base `887c437a`, tree plus my uncommitted cases
verdict: CONFIRMED (6 findings: 2 warning, 4 note, all in `docs/design/engine.md`; no engine or runner defect found)
cases: executed 14→23 (filter `tail_calls`, default mode and `collect-every-safe-point`), red 0 (two cases of mine were red at first through my own typos)
origin: introduced 6 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory, `<scratch>/wave4/close17/adversary-1/` (logs, awk and sh scripts, a copy of `sections.txt` without one line, extracted lists)
needs-coordinator: no

**1. Diff stat (only a test file)**
```
 crates/swell/tests/tail_calls.rs | 434 +++++++++++++++++++++++++++++++++++++++
 1 file changed, 434 insertions(+)
```
I put a copy of `sections.txt` with one path line removed into the tree root for one pool job, then deleted it. `git status --short` shows only `tail_calls.rs`.

**2. Cases added** (`crates/swell/tests/tail_calls.rs`, all `adversary_*`)

Each case runs with `frame_depth` 8, so a recursion that ends normally past 8 frames is eliminated. The depth is 300, or 40 in collect mode. The draft is `.cache/ecma262/74c33d4…/ecma262.txt` lines 26787 to 27600.

- `adversary_every_statement_position_of_the_draft_is_eliminated`: 38 programs, all `Normal("0")`.
  - Forms covered: `return`, parenthesised, parenthesised comma, callee comma and assignment, `if`/`else` arms, `do`/`while`/`for(;;)`.
  - `for` heads covered: var, let and const.
  - `for-in` heads covered: var, let, const, lhs and member lhs.
  - Other statements covered: label, `switch` case and `default` in the three positions, block, `catch` (plain, pattern, no binding), `finally`, and the `finally` of `try-catch-finally`.
- `adversary_every_expression_position_of_the_draft_is_eliminated`: 23 programs, all `Normal("0")`.
  - Calls: `o.f()`, `o['f']()`, `f?.()`, `o?.f()`, `o?.['f']()`, `o?.p.f()`, `o.p?.f()`, `(o?.f)()`, `o?.f?.()`.
  - Spread: four spread forms.
  - Tagged templates: plain and member.
  - Operators: both `?:` arms, `&&`, `||` and `??` right operands, comma last, nested.
  - `new.target`.
- `adversary_every_function_kind_with_a_body_is_eliminated`: 17 programs, all `Normal("0")`.
  - Arrows: concise, block, concise chain, mutual.
  - Function kinds: function expression, object method, class instance, static and private methods.
  - Parameter shapes: default parameter closure, rest, destructured, `arguments`.
  - `super.m()` in a class and in an object literal, a closure over the caller's `let`, and a function called once with `new` that starts a plain recursion.
- `adversary_a_tail_call_in_a_function_the_host_calls_replaces_its_frame`: with `frame_depth` 2 and 3, a getter, setter, `toString`, `valueOf`, `Symbol.toPrimitive`, `map` and `sort` callbacks, `toJSON` and a Proxy `get` trap each tail-call. The values and the thrown `TypeError` are right.
- `adversary_what_the_draft_excludes_still_ends_in_frame_depth`: `for-of` (var and let), the `try` block with `catch`, the `try` block with `finally`, the `catch` block with `finally`, `return new f()`, `1 + f()` and `id(f())` all give `RangeError`.
- `adversary_the_builtin_callee_forms_are_not_eliminated_and_end_in_a_range_error`: `call`, `apply`, `Reflect.apply`, bound, Proxy with and without an `apply` trap, and indirect `eval` all give `RangeError`.
- `adversary_the_construct_omission_is_the_frame_not_the_code`, `frame_depth` 2:
  - `new C()` of a plain function, a base class, a derived class, and `Reflect.construct` all give `RangeError`.
  - The same function called without `new` is eliminated.
  - A plain recursion that a constructed frame starts is eliminated at `frame_depth` 3.
- `adversary_a_recursion_through_a_builtin_ends_in_the_smaller_limit`: `call`, bound, Proxy and `Reflect.apply` stop at about 40 with `reentry_depth` 40, and also at about 40 with `frame_depth` 40 (16 in collect mode).
- `adversary_a_hundred_thousand_calls_end_normally_under_budgets`: `return f()`, an arrow, `for-in` and `finally`, with 10,000 calls each and budgets of 100 M steps and 32 MiB. The name is stale. 100,000 per form took 9.3 s, over the 5 s case limit, so it was cut to 10,000.

First run of my cases alone (`SLOT_TIMEOUT=30m cargo nextest run -p swell --test main adversary_`): `9 tests run: 7 passed, 2 failed`. Both reds were my typos, fixed before any finding:
- `left: Normal("\"2,4|1,2,3|…\"")`, `right: Normal("2,4|1,2,3|…")`. I forgot the quotes of a string result.
- `["indirect eval: Normal(\"0\")"]`. My callee was `f` itself, not `eval`.

**3. Suite runs** (cargo nextest, `-p swell --test main`):
- Default mode, `tail_calls` filter: `Summary [5.057s] 23 tests run: 23 passed, 2393 skipped`, exit 0. My slowest case is 1.1 s.
- `--features collect-every-safe-point`, `tail_calls`: `Summary [7.660s] 23 tests run: 23 passed, 2365 skipped`, exit 0. Two of my cases take 2.16 s and 2.11 s, a little over my 2 s bound. Stride 8 over each table in that mode keeps them near it.
- The step ran 5 s and 7.7 s, inside 120 s; no case is over 5 s.
- Checks, each one pool job:
  - `test262-check`: exit 0, `test262: 22 slice lines equal the design`, `test262-errors 0`, digest equals.
  - `test262-moves-check`: exit 0, `2031 case(s) moved … slices 1 to 19: 44931 85794`.

**4. Findings** (tree `5120c2f2`; all introduced by the unit's commit)

F1. `docs/design/engine.md:5286`, warning. The text says "251 cases of slices delivered after 17 … (5 of slice 13, 31 of 16, 142 of 18 and 39 of 19, besides the 34 of slice 17)".
- Recount by awk: 5, 31, 34, 142 and 39 by slices 13, 16, 17, 18 and 19, total 251. The 34 are inside the 251, not "besides" them (5+31+142+39+34).
- Slices 13 and 16 are delivered before 17 (`order delivery …13,14,15,16,17,18,19`), so "delivered after 17" is wrong for 36 of them.
- The commit message repeats it ("251 cases of later slices").
- Reached by: anyone reading section 12.

F2. `docs/design/engine.md:5307`, `5317`, warning. The close says every omission is a form the draft allows as a tail call, and puts "a direct `eval` with `%eval%`" under `tail-call-through-builtin-callee`.
- The draft's `CallExpression` evaluation (ecma262.txt:18807) returns `PerformEval` before it computes `IsInTailPosition`. A direct eval is no tail call by the draft.
- The engine is right not to eliminate it; the omission text over-claims.
- `Function.prototype.call`, `apply` and `Reflect.apply` do call `PrepareForTailCall` in the draft (ecma262.txt:31769, 31793, 44702), so those are the real omissions.

F3. `docs/design/engine.md:5296`, note. The `recursion.js` sentence mixes two recursions.
- The file has `function eval() { eval(); }` followed by an empty `catch(e) { }`, and a second recursion `test → foopy → for (var i of f()) → test` (through a generator).
- The `catch` that calls `$262.gc()` belongs to the second one, which is also not a tail call.
- The conclusion (stays in slice 19, no line) holds. I checked the other 216 files of the 251 for `tcoHelper`, "tail call", large counts, "stack" and "depth"; the only hits were three unrelated words and `has-instance-jitted.js` (loop counts 10000, 20000), so nothing there comes in because of tail calls.

F4. `docs/design/engine.md:5325`, `5327`, note, two spec citations.
- "(15.10.1, steps 5 to 8)" for generator, async function and async generator. By sentence count of 15.10.1 these are steps 4 to 6 (step 7 is `AsyncConciseBody`, step 8 the result).
- "the body of a `for`-`of` (it has no rule)": the draft lists `for-of` heads among the productions that return `false`.

F5. `docs/design/engine.md:5307`, note, judgement. `tail-call-in-construct-frame` is real by the draft, but any recursion that reaches a construct frame goes through a `new`, which is never a tail call.
- A cycle through a constructed frame therefore grows by one extra frame per cycle and ends in `frame_depth` either way.
- My case with `frame_depth` 2 shows the one-frame cost.
- The omission only costs one frame per `new`; it never turns an eliminated unbounded recursion into an overflowing one.
- The omission is the frame, not the code kind. The compiler marks every non-derived constructor body `tail_allowed` (`crates/compiler/src/function.rs:116`). The interpreter refuses the replacement when `top_frame().constructed != None` (`interp/tail.rs`). A derived constructor is compiled as a `Call`.
- Plain function, base class, derived class and `Reflect.construct` all show it. A plain function called once with `new` that starts a plain recursion is eliminated after the first call.

F6. `docs/design/engine.md:5320`, note. "bounded by `reentry_depth`" holds only when `reentry_depth` is the smaller limit.
- `call`, bound, Proxy and `Reflect.apply` all stop at about 40 whichever of `reentry_depth` 40 or `frame_depth` 40 is the smaller (depths 10 to 44 asserted).
- The sentence before it says "`frame_depth` or `reentry_depth`", which is right.

**5. Attacked and not broken**
- Item 1 forms: every form that item 1 lists, except the host function, as a draft tail position passes (the draft lines are the ones read above). Every excluded position gives `RangeError`. Draft yes and engine eliminated for every line above. The `for-in` heads (var, let, const, lhs, member) are tail positions in the draft and eliminated. No form is a draft tail call that the engine fails to eliminate and no `omit` line names. No `omit` line names a form the engine eliminates.
- Not tested: a host function as callee, because the test helper has no recursive host function.
- Getter and setter bodies cannot build a recursion without a non-tail hop; I checked them at `frame_depth` 2 instead.
- Paths: the 18 prefixes match 6, 2, 1, 2, 1, 1, 2, 1, 2, 1, 4, 2, 1, 1, 3, 3, 1 and 1 files, sum 35 (script `paths.sh`). They equal the 35 slice-17 cases, with no case matched outside the slice and none of the slice unmatched. `grep -rl tail-call-optimization`, `tcoHelper` and `tco*` over the pinned checkout find no other case; the 8 `optional-chaining/early-errors-tail-position-*` cases are syntax tests, not tail-call tests; `test/harness/tcoHelper.js` is in slice 1.
- Sections: `sections.rs` tallies each section on its own (`count`, `starts_with`), so `call/tco-` counts in both sections. `92 92 1` and `35 35 2` are what `expected.txt` prints (lines 284 and 285).
- Section 12 numbers: all hold except the 251 split in F1. Counts confirmed: 34 of 35 failed at the start, all with `threw RangeError: frame_depth exceeded`, and the 35th (`Proxy/revocable/tco-fn-realm`, strict) passed. 0 of 74,176 start-passed runs fail now or on the base (85,556 keys in each file). No `frame_depth` message at the start outside slice 17, none on the base. 31 strict and 4 non-strict runs. `tcoHelper.js` included by 34. `test/harness/tcoHelper.js` is the only other user. The `$262.gc` runner member arrives in `0809754e`, which is not an ancestor of the start commit.
- Nothing comes in: in the 251, `replace-math.js` (Budget `Terminated(MemoryBudget)`) and `regress-591450.js` (`parse: Terminated(EngineFault)`) are the only runs with a budget or termination message at the start. Neither is recursive: a string `replace` and a destructuring-parameter parse. No case in the other 217 (by slice) fails at the start on a depth, stack or budget message.
- Checks: the story's checks (1) to (7) on the unit's run lines, and the two extra greps, all pass as quoted. A removed path line (`tco-fn-realm`) makes `test262-check` fail on the digest (exit 201). A planted failed slice-17 run turns check (1) into 1. A slice-17 case moved to slice 18 with no `moves.tsv` line turns check (2) into exit 1, naming the case. A slice-18 case in `close-into-17.tsv` fails check (4) and prints the case. Check (3) correctly stays 0 for a case that failed at the start. Check (1) prints 0 on an empty file, and `lists.sh` refuses an empty file.
- A failed run of slice 17 inside `expected.txt` is not caught by `test262-check` (digest only); only the slow lane compares it.
- Words: the paragraph names no person, host or session, only commits, stories and the date. The text and "As delivered" agree otherwise.
- Not attacked: the base's full `runs.tsv` generation, `host-requirements-check`, `website` and docs-site lanes, a full test262 run, a later pin of test262 (a `for-in/tco-` directory would escape the `for/tco-` prefix, which is a note, not a finding).

**6. Paths written outside the worktree**
`<scratch>/wave4/close17/adversary-1/` and its `plant/` directory: `paths.sh`, `plant.sh`, `numbers.awk`, `comein.awk`, `adversary_tests.rs` (the source I appended), `check.log`, `moves.log`, `plant1.log`, `run1.log` to `run5.log`, `the251.tsv`, `cases17.txt`, `others217.txt`, `prefixes.txt`, `allfiles.txt`, `matched.txt`, `tcousers.txt`. The `test262-check` job with the planted `sections.txt` reported "3 back" on sync; I did not inspect what came back, and `git status` shows only my test file.

```findings
- file: docs/design/engine.md
  line: 5286
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The 251 cases are called slices delivered after 17 and split "besides the 34 of slice 17", but slices 13 and 16 are delivered before 17 and the 34 are inside the 251 (5+31+142+39+34).'
- file: docs/design/engine.md
  line: 5317
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'The omission names the direct eval with %eval% as a form the draft allows as a tail call, but the draft evaluates a direct eval through PerformEval before IsInTailPosition, so it is no tail call.'
- file: docs/design/engine.md
  line: 5296
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The recursion.js sentence joins the function-eval recursion with the catch block that calls $262.gc, which belongs to the second, generator-based recursion of the file.'
- file: docs/design/engine.md
  line: 5325
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'Two spec citations are off: for-of has a rule that returns false (not "no rule"), and the generator and async exclusions are steps 4 to 7 of 15.10.1, not "steps 5 to 8".'
- file: docs/design/engine.md
  line: 5307
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'tail-call-in-construct-frame holds by the draft but costs one frame per new; a recursion through a constructed frame always contains a non-tail new, so the omission cannot make an otherwise eliminated recursion overflow.'
- file: docs/design/engine.md
  line: 5320
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'The sentence "bounded by reentry_depth" holds only when reentry_depth is the smaller limit; with frame_depth smaller the recursion through call, bound, Proxy and Reflect.apply ends in frame_depth.'
```

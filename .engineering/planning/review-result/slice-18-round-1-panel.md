---
format: aep.planning-md/3
id: review-result:slice-18-round-1-panel
kind: review-result
status: active
title: 'Slice 18, round 1: the four plan critics and the read of the revision'
relations:
- reviews: story:annexb-date-methods
- reviews: story:annexb-eval-code-hoisting
- reviews: story:annexb-for-in-initializer-and-call-targets
- reviews: story:annexb-function-caller
- reviews: story:annexb-function-code-hoisting
- reviews: story:annexb-global-code-hoisting
- reviews: story:annexb-html-dda
- reviews: story:annexb-html-like-comments
- reviews: story:annexb-if-and-labelled-functions
- reviews: story:annexb-object-proto-and-accessors
- reviews: story:annexb-regexp-compile
- reviews: story:annexb-string-and-escape-functions
- reviews: story:slice-18-conformance-close
revision: 1
---
## What was read

The draft stories of slice 18 (annex-b) on the plan branch, read once by the four plan
critics on 2026-11-29; the decomposer revised on their findings (head `84abb0f7` of the
plan branch) and the coordinating session read the revision.

## The scope critic

needs-revision

Findings:

1. blocking, `story:slice-18-conformance-close` (Context, Change `moves.tsv` bullet, Acceptance (5)), `docs/plan/slice-18/close-later.tsv`, `lists.sh` header, report "Handed on", `waves-section.md`: the one case `test/annexB/built-ins/TypedArrayConstructors/from/iterator-method-emulates-undefined.js` is moved from slice 18 to slice 13, and the gate refuses that move.
   - Evidence: `docs/design/engine.md:4925` reads `order delivery 1,2,3,6,5,7,10,4,9,8,11,12,13,14,15,16,17,18,19,20,21`, so slice 13 is delivered before 18. `taskfiles/test262.yml:272-276` makes `test262-moves-check` fail when "<to> is not delivered after <from>", and the check at line 459 is `at[to] <= at[from]`. A `moves.tsv` line `… 18 13 part …` therefore fails, and the close's Acceptance (5) requires that check to exit 0.
   - The case needs `Float64Array` (base run: "testTypedArray.js: threw ReferenceError: Float64Array is not defined") and `$262.IsHTMLDDA`. Both exist once slice 13 and `annexb-html-dda` are merged, so the case passes in slice 18. Slice 13's plan does not name it (`grep emulates-undefined` in `swell-plan-slice-13` finds only slice 6 and slice 10 files).
   - What would settle it: no `moves.tsv` line. The case stays in slice 18 and the close's count `<c>` is 1,138 with that case passing. The close depends on slice 13's close, and its acceptance checks this case passes in both modes after slice 13 is on the branch. `close-later.tsv` stays as a list (the partition still holds) but its meaning is "checked by the close", not "moves". The wording in the report, `waves-section.md` and `lists.sh` ("handed to slice 13") is corrected.

2. note, `annexb-function-caller` (decision 4), epic "features … `caller`": default A builds what the epic promises. It does not build a real `caller`, and no 18 case asks for one.
   - The 23 cases of the feature are exactly the story list. I ran `assert.throws` over them and none contains it, and none asserts a value. `10.6-13-a-2/-3` take the "fake it" branch only for `undefined`; `null` would call `null(true)` and fail, so `undefined` is forced.
   - The 53 sibling cases of `15.3.5.4_2-*gs` (noStrict, `assert.throws`) pass because the value is falsy: they use `gNonStrict.caller || gNonStrict.caller.throwTypeError`, which throws on `undefined`. The other two, `-96gs` and `-97gs`, also pass. All 76 are in `guard-functions.cases.txt` (`grep -c "Function/15.3.5.4_2"` prints 76 = 53 + 23, and 21 of the 23 are the story's own).
   - Gap shown by a later slice. 13 slice-19 cases fail at base with "'caller', 'callee' and 'arguments' may not be accessed" and need a real caller or `null`, so A leaves them failing with a different message. They are `staging/sm/extensions/{censor-strict-caller,function-caller-skips-eval-frames,function-properties,arguments-property-access-in-function}`, `Function/function-caller-restrictions`, and `regress/{577648-1,577648-2,584355,586482-1..5}`; `function-properties` and `censor-strict-caller` assert `null`. `staging/sm/async-functions/inner-caller.js` passes at base and still passes only because its `assert.sameValue(inner, null)` fails inside an unawaited async function.
   - What would settle it: the slice 19 plan treats those 13 as needing a real `caller`, and the close's section 12 paragraph names them beside "a real `caller` is not built". No case of slice 18 or of an earlier slice shows the gap.

3. note, `annexb-if-and-labelled-functions` (decision 2): default A builds what the epic promises, since nothing in 18 or earlier needs the label node.
   - Dropping the node also gives the right B.3.2.4 behaviour for `{ function f(){} l: function f(){} }`, which `staging/sm/lexical-environment/block-scoped-functions-deprecated-redecl.js` uses.
   - The gap is `L: L: function f(){}` and `L: { L: function f(){} }`: ContainsDuplicateLabels no longer sees them. Today they are a SyntaxError only through the refusal. No test262 case has a duplicate label before a function (grep over `language` and `annexB` finds only `annexB/language/statements/labeled/function-declaration.js`, which uses two different labels).
   - What would settle it: the story's second test adds `L: L: function f(){}`, expected `SyntaxError`, with the check done inside `parser/statement.rs`. Otherwise the gap goes in the design paragraph as the story says.

4. note, `annexb-if-and-labelled-functions` guard list: `guard-statements.cases.txt` holds the labelled-function negatives of `for-in`, `if` and `labeled`, but not 11 that the same `labelled` change can break, passing at base in both modes: `do-while/labelled-fn-stmt`, `for/labelled-fn-stmt-{const,expr,let,var}`, `for-of/labelled-fn-stmt-{const,let,lhs,var}`, `while/labelled-fn-stmt` and `with/labelled-fn-stmt` (all under `test/language/statements/`).
   - Evidence: `grep -lx` of each path over `guard-*.txt story-*.txt` prints nothing for them, and the base run shows 02 or 06 `Passed`.
   - What would settle it: add the 11 paths to the guard list.

5. note, `annexb-function-caller` guard: `test/built-ins/Object/internals/DefineOwnProperty/consistent-value-function-caller.js` (slice 9, passes at base, reads `caller` of a non-strict function) is on no list. I read it and it should still pass with a constant `undefined`. Add it to `guard-functions.cases.txt`.

6. note, `annexb-regexp-compile`: the throws of `compile` steps 3 and 4 ([[Realm]], [[LegacyFeaturesEnabled]]) are tested by two cases with feature `legacy-regexp`, `compile/this-cross-realm-instance.js` and `this-subclass-instance.js`.
   - These are excluded (`features.txt:162`) and on no list. The story's two own tests cover only the charge, so those throws are tested nowhere.
   - What would settle it: a third test in `regexp_objects.rs` for the subclass and cross-realm throws, or a sentence that they are untested.

7. note, `lists.sh` header against the close: the header names `incoming.tsv` for cases that come in, and the close writes `close-into-18.tsv`. The close runs `lists.sh` on the base run, so nothing breaks today. Use one name.

8. note, epic "Open" item 2 (why 1,155 and not 1,138): no story or the close says where the 17 cases went. The report only states the measured count. The close's Context should name the source, or the epic's counts are corrected with a line saying so.

Point 3 of your list: no story builds the `legacy-regexp` statics. The 24 `annexB/built-ins/RegExp/legacy-accessors/` files and the 2 `compile` cases carry `legacy-regexp` and are excluded. `grep legacy-regexp` over every story list finds none, and `legacy-accessors` appears in neither the base run nor `scan.tsv`. The regexp, close and scope text all keep the statics out.

Checked and right:
- `sh docs/plan/slice-18/lists.sh <base runs>` prints `slice 1138 lists 1138 incoming 0` and exits 0, and the lists sum to 1,137 + 1.
- The B and F numbers of all 12 acceptances match my awk count over the base run (caller 0/23, comments 2/14, date 0/24, eval 82/386, fncode 34/125, global 30/123, htmldda 10/24, iffn 0/1, proto 3/73, regexp 0/24, string 0/140, targets 11/8). B sums to 172, as `expected.txt` states.
- Features: `__proto__` 18, `__getter__` 27, `__setter__` 27, `caller` 23, all slice 18 and on lists. The four class-element cases moved by the slice 8 close are in `story-proto`. `IsHTMLDDA`: 34 on the story list, 1 TypedArray, 7 in slice 19.

Out of my lane, not in the verdict:
- Decision 1 default A: three parallel stories each see the others' call sites on their own base, so none removes `Parser::refuse`. The join leaves dead code under `-D warnings`. The parallel-safety critic should say who removes it.
- The 7 slice-19 `IsHTMLDDA` cases should depend on `annexb-html-dda`.

Open questions, one line each:
- Decision 1: A, with the join (the close) named as the owner of the removal if no story saw the last call site.
- Decision 2: A, with the duplicate-label test of finding 3.
- Decision 3: A.
- Decision 4: A (forced by `10.6-13-a-2/-3`), with finding 2's slice 19 note.


## The acceptance critic

needs-revision

1. **All 12 case-bearing stories — blocking.** The acceptance line `passed N bound N B x F y R 0` cannot be what `check.sh` prints. The story-only numbers are right, but `check.sh` counts P and B over every case the after-run holds. The after-run is the whole part: story list plus guard list (`docs/plan/slice-18/check.sh`, `END` block, `for (k in an)`).
   - Evidence: I built an after-run that is the base filtered to story list plus guard-statements, with every run set to `Passed`, in `wave4/plan-18/crit-after.tsv`. I ran `sh docs/plan/slice-18/check.sh docs/plan/slice-18/story-targets.cases.txt .out/test262-base/runs.tsv <that file>`. It printed `passed 1806 bound 1806 B 1798 F 8 R 0`, exit 0. The story says `passed 19 bound 19 B 11 F 8 R 0` (`annexb-for-in-initializer-and-call-targets.md:94`).
   - Per story, the story-only B+F equals the list size: 11+8, 0+23, 34+125, 82+386, 10+24, 0+24, 0+1, 2+14, 30+123, 0+140, 3+73, 0+24. Only the guard cases are added.
   - The part-wide lines `check.sh` would print are below. Their B is the guard size plus the story's B, because every guard case passes on the base.

     | story | line | line in story |
     |---|---|---|
     | targets | 1806 / B 1798 / F 8 | `md:94` |
     | caller | 893 / B 870 / F 23 | `md:56` |
     | fncode | 1946 / B 1821 / F 125 | `md:82` |
     | eval | 2255 / B 1869 / F 386 | `md:67` |
     | htmldda | 1821 / B 1797 / F 24 | `md:74` |
     | date | 2680 / B 2656 / F 24 | `md:52` |
     | iffn | 1788 / B 1787 / F 1 | `md:89` |
     | comments | 1803 / B 1789 / F 14 | `md:80` |
     | global | 1940 / B 1817 / F 123 | `md:57` |
     | string | 2796 / B 2656 / F 140 | `md:60` |
     | proto | 2732 / B 2659 / F 73 | `md:60` |
     | regexp | 2680 / B 2656 / F 24 | `md:59` |

     In the first six rows P and the bound are the same number, so the "passed N bound N" columns read alike.
   - What would settle it: either (a) change `check.sh` so P and B count only cases of the list (`if (k in want)` in the `END` loop). Then the stated lines hold and `regressed` still prints for any guard case. Or (b) rewrite the 12 lines to the part-wide values above. (a) keeps the acceptances readable. This is the "bound a build node cannot show" failure of wave-big-2.

2. **Decision 1, the three refusal stories (`annexb-html-like-comments`, `annexb-for-in-initializer-and-call-targets`, `annexb-if-and-labelled-functions`) — blocking.** No unit can check an acceptance of the form "the story that removes the last call site also removes the machinery". The rule sits in each story's "The refusal this story removes" section, not in its acceptance. Each unit builds on `ce8b09cb`, where the four sites exist (`lexer.rs:324`, `statement.rs:211/217/913`). So each unit sees three other sites and none removes the machinery. That is correct for each unit and wrong for the join.
   - The join fails in two ways. First, `Parser::refuse`, `refuse_at` and `Lexer::refused` are dead, and `-D warnings` fails. Second, `crates/syntax/tests/sources/refused/` is empty, so `refused_sources_name_their_slice` fails on the empty directory (`comments md:67`).
   - Worse, the rule says each story "moves to a construct that is still refused" the tests that pinned its construct. In parallel each unit picks a construct another unit removes.
   - Concrete cases: `interrupt.rs:253` `REFUSED = "if (a) function f() {}"` and `dynamic_function.rs` 821 and 1248 are moved by the if-clause story (`iffn md:63`). `eval.rs:463` (`<!-- x`) is moved by the comments story. The targets story may pick any of them.
   - `interrupt.rs` is not in the list of four tests the last story rewrites (`iffn md:73`), so its fate is unspecified when no refused construct is left.
   - No acceptance carries a transition for the machinery. The three acceptance sentences say nothing about `refuse`.
   - What would settle it, in order of cost:
     - (i) Name the last story with edges: `iffn` depends on `comments` and `targets` (`fncode` already depends on the latter two). The earlier two move their tests to the if-clause construct, so `interrupt.rs` and `dynamic_function.rs` stay valid until `iffn`. `iffn`'s acceptance gains a command: `git grep -n -E 'fn (refuse|refuse_at|refused)\b' crates/syntax/src` prints only `SyntaxError::refused` (plus `hold`), and `ls crates/syntax/tests/sources/refused` fails. Add `interrupt.rs` to the tests `iffn` rewrites.
     - (ii) Option B with an existing precedent: `hold` (`parser/mod.rs:553`) is kept as `#[expect(dead_code, reason = ...)]`. That fails as an unfulfilled expectation while a call site exists, so it does not remove the race.
     - (iii) Give the removal to the order 4 close. This fails: the directory is already empty at the join, before the close.
   - I recommend (i), which is Decision 1 option A with the last story named. The order 1 stories are already serialised on paths.

3. **`annexb-eval-code-hoisting` — blocking.** The acceptance does not state the split or a time.
   - Acceptance text (`md:67`): "the job names its time (`--timeout 30m`) ... a part over the 10 minute limit is split by directory ... each half checked with `check.sh` on its own list, which the unit produces ... with `grep`".
   - First, the limit is muddled. A job that names `--timeout 30m` is not bound by 10 minutes, so "over the 10 minute limit" never triggers. The split matters only above 30 minutes. The text should say which.
   - Second, the halves have no stated lines. Both halves are uncommitted lists (the unit may not edit `docs/plan/slice-18/`), so nothing can be checked. The run counts, from my awk over the base: direct has 308 cases and 309 runs (B 55, F 253); indirect has 160 cases and 160 runs (B 27, F 133). With the guard of 1787 in each half, `check.sh` as written prints `passed 2095 bound 2095 B 1842 F 253` and `passed 1947 bound 1947 B 1814 F 133`. With the check.sh change of finding 1 it prints 308 / B 55 / F 253 and 160 / B 27 / F 133.
   - The 1787 guard cases dominate each part and are paid twice if the split carries the guard on both halves. Put the guard on one half only, or split the guard too.
   - The base run has 469 runs for the 468 cases and no timing on file, so "may exceed ten minutes" has no measurement behind it. The story should say the unit times the part once and names the number.
   - What would settle it: the committed lists `story-eval-direct.cases.txt` and `story-eval-indirect.cases.txt` (160 lines) written by the coordinator, the acceptance naming both lines, and one rule: one job with `--timeout 30m`, or the two halves.

4. **`slice-18-conformance-close`, `md:79` — note.** The acceptance leaves `<c>` and `<r>` as "the exact numbers the run measures". On the base, `<c>` is 1,137 (1,138 minus the TypedArray case). `<r>` is 1,457 (1,459 minus its 2 runs, `grep -c` prints 2) before any case comes in. State them, and add the `close-into-18.tsv` rule for any increment.
   - Check (1) says "966 or more (the failing runs of the slice)". 966 is failing cases. Failing runs are 1,263 (`awk '$2=="18" && $5!="Passed"' | wc -l`). The inequality is true, but the label is wrong.
   - The five numbered checks are five statements in one acceptance. That is tolerable for a close.

5. **Stories whose acceptance joins independent outcomes — note.** `targets` joins call target, for-in initializer and the cases. `fncode` joins "a block may declare a function twice" and "strict code is unchanged". Each is covered by its case list, so they are not blocking.

Checked and right: the 12 story-only B/F splits against `runs.tsv` and the lists, and every case of a list is present in the base run. `lists.sh` prints `slice 1138 lists 1138 incoming 0`, and the story sum is 1,137 plus the 1 in `close-later.tsv`. No story list overlaps its guard list, and all guard cases pass on the base.

Decomposer's open questions:
- Decision 1: A, with the last story named by edges (`iffn` last) and the machinery check made a command in its acceptance.
- Decision 2: A (`parser/statement.rs` only), as a design call outside my lane.
- Decision 3: A, outside my lane.
- Decision 4: A, outside my lane.
- Out of my lane: `aep plan artifact waves` serialises order 1 on shared paths. For `fncode`, `global` and `eval`, the shared `block_functions.rs` is the parallel-safety critic's.


## The design critic

needs-revision

1. blocking — `story:annexb-function-code-hoisting` (Change, `frame.rs` bullet) plus `story:annexb-global-code-hoisting` and `story:annexb-eval-code-hoisting`. The one call both order-3 stories need is specified in a way that cannot be built.
   - The story puts `Frame::enable_annex_b(&mut self, index) -> Result<..>` on `Frame`, which "charges the growth". `Frame` has no accounting. The charge is `Agent::charge_bytes` (`crates/swell/src/object/mod.rs:621`). The credit happens in `pop_frame` through `frame.charged` (`crates/swell/src/interp/mod.rs`, `pop_frame`).
   - Both order-3 stories call `frame.enable_annex_b(i)` on "the frame `run_frame` made … passed as the other helpers get it". No helper gets a frame: `global_declaration_instantiation(&mut self, compiled, script, realm)` at `script.rs:787` and `eval_declaration_instantiation(&mut self, compiled, script, envs)` at `dynamic_code.rs:738`.
   - The global story's Writes allows "a signature of `frame.rs` only if the frame has to be reachable". The function story says the order-3 stories touch nothing in `frame.rs`. The eval story says `frame.rs` has no hunk.
   - Two implementors can each add their own accessor to `frame.rs` or `interp/mod.rs`, and the files collide.
   - Settle it: the function story defines `Agent::enable_annex_b(&mut self, index: usize) -> Completion<()>` (charge, `top_frame()`, grow `charged`). It is the only entry the two later stories call. Delete the `frame.rs` clause from the global Writes. The unit test in `frame.rs` makes an agent.

2. blocking — `story:annexb-eval-code-hoisting`, Tests (line 49). The test `a_block_function_in_eval_code_does_not_hoist_over_a_caller_let_with_or_parameter_binding` says a parameter `f` gives "no var, no throw, the block binding works". That contradicts the spec and 8 of the story's own 468 cases.
   - B.3.2.3 walks from the eval's lexical environment up to, but not including, the variable environment. A parameter of a simple-parameter function lives in that variable environment, so the copy overwrites it.
   - `test/annexB/language/eval-code/direct/func-block-decl-eval-func-no-skip-param.js` and its 7 siblings assert `init === 123` and `typeof after === 'function'`. The base run fails this one: `runs.tsv` line 453, "Expected SameValue(«"number"», «"function"»)".
   - An implementor who writes the stated test fails 8 acceptance cases, and one who passes the cases fails the test.
   - Settle it: the test names a parameter of a function whose parameters have an initializer (a separate parameter record, which is walked, so `bindingExists` is true). A second line asserts that a simple parameter is overwritten.

3. note — `story:annexb-if-and-labelled-functions`, decision 2 A. The known gap is wider than stated, but dropping the node is compatible with how labels are resolved.
   - Compatible:
     - `compiler/statement.rs:223` builds label sets only from `Stmt::Labelled` nodes. A `break` or `continue` cannot target a label whose item is a function declaration.
     - `block_functions` (`compiler/statement.rs:646`) and the resolver scans look for a direct `FunctionDeclaration`, which the drop gives them.
     - No code iterates `ast.stmts` (grep finds only `get` and `push`). The orphaned `Labelled { body: StmtId(u32::MAX) }` node is never reached.
     - No test262 case is lost: `language/statements/labeled/` has none with a function and a repeated label.
   - What the drop loses, from `early.rs:1594-1621` (`Walker::label`):
     - a duplicate label against any enclosing label of the same name, for example `L: { L: function f(){} }`, not only `L: L: function f(){}`;
     - the `yield` label check in generator bodies and the `await` label check in async bodies.
   - Settle it: widen the known-gap sentence to these three checks.
   - Option B has no collision cost, because `annexb-function-code-hoisting` already `depends_on` this story. B touches four or five look-through sites, and a miss at one is silent. I would keep A and name the gap exactly.

4. note — `story:annexb-function-code-hoisting`, "scope.rs or early.rs (the unit chooses)". The choice is not free.
   - `scope.rs` has no lexical frames. `walk_step` (`scope.rs:389`) is a flat explicit-stack walk, and `grep -n frame scope.rs` finds nothing.
   - `early.rs` has the frames, but `check(&Ast, …) -> Vec<SyntaxError>` (`early.rs:327`) cannot write `Scope`. `scope::analyse(&mut ast, …)` builds `Scope` afterwards (`lib.rs:298` and `lib.rs:640`).
   - The early.rs choice therefore needs a new output of `check` and hunks at those two `lib.rs` sites. `crates/syntax/src/lib.rs` is not in the Writes.
   - Settle it: choose `early.rs` and add `crates/syntax/src/lib.rs` to the Writes.
   - Cost of a different choice by two units: none. One unit builds the analysis, and the order-3 stories read only `Code::annex_b`.

5. note — `story:annexb-function-code-hoisting`, front matter line 11. The `depends_on` edge to `story:annexb-for-in-initializer-and-call-targets` has no reason in the body. The hunks are at different places:
   - `bytecode.rs`: after `ThrowSyntaxError` for for-in, after `ImportCall` for the function story.
   - `statement.rs`: the `Stmt::ForIn` arms from line 402 against the arm at line 275.
   - This is the shared-file trade-off, not a chain. Either write the shared-file reason in the body, or drop the edge so order 2 waits only on `if-and-labelled-functions`.

6. note — `story:annexb-global-code-hoisting` and `story:annexb-eval-code-hoisting` against each other and `annexb-function-code-hoisting`. All three write `crates/swell/tests/block_functions.rs`, in three places.
   - All three rewrite the same header (lines 9-12).
   - All three rewrite the same doc comment (lines 76-82), and they split one test function. The function story takes the function-body entries of `a_block_function_is_not_visible_after_the_block`. The global story takes the script and `switch` entries of the same `for` array and `both(...)` calls.
   - Global and eval both insert their new tests "after `a_non_strict_block_function…`" when the other is not merged.
   - Settle it: the function story rewrites the header and doc comment once, in text that covers all three. Global and eval touch only entries. Each later story appends its new tests after the last test of the file. The later merge keeps both sides.
   - Engine files do not collide. Global writes `script.rs`. Eval writes `dynamic_code.rs` plus at most `env/mod.rs`, `env/declarative.rs` and `interp/lexical.rs`.

7. note — `story:annexb-html-dda`, Writes. The Writes list is incomplete in files other units can write, and the join will break on new call sites.
   - `create_host_function` changes its signature. Its callers are `builtins/array/search.rs:822,825,971`, `builtins/array/mod.rs:704,797,800,803`, `builtins/function.rs:611` and `ops/operators.rs:234`. Only `operators.rs` is listed.
   - The new field on `HostObject` needs its literals updated: `realm/mod.rs:353`, `object/keyed_entries.rs:1048`, `object/promise.rs:126`, `script.rs:109` (the global story also writes `script.rs`), `host/mod.rs:305`, `host_object.rs:253`.
   - There are 59 `HostObjectSpec {` literals across 10 files.
   - Slices 13, 14 and 16 also write `crates/test262/src/host.rs`.
   - Settle it: keep `create_host_function` unchanged and add a second constructor, or set the flag after creation. List the literal files in the Writes. Say that the join adds `is_html_dda: false` to literals the other slices add.

Checked and right:
- The 12 case-bearing stories form no cycle.
- Edges are `if-labelled → function → {global, eval} → close`, and the close depends on all 12 case-bearing stories.
- `aep plan artifact validate` prints `valid`.
- No acceptance of one order-1 story reads state another order-1 story produces. A grep of the fncode, global and eval lists for features of the other stories found none.
- The cited insertion points hold: `ImportCall` is the last variant of `Instruction`, the `statement.rs:275` arm, and the line numbers in `type_of` (172), `to_boolean` (157) and `is_loosely_equal` (165).

Point 1, as you asked it:
- The three choices left to the unit have no cost across units in this slice.
  - The candidate analysis is built by one unit and read through `Scope::annex_b` and `Code::annex_b`.
  - The catch-record flag is only in the eval unit.
  - The dropped label node is local to the parser story.
- The real seam risks are findings 1 and 6.

Point 2:
- `HostObject` is not callable. `Overrides` has no [[Call]], and `KindTag::Host` objects have no `has_call`. Option B would need a new call kind in the host interface.
- A host function is `ObjectKind::BuiltinFunction` with `Behaviour::Host { data: Option<HostObject> }`. `create_host_function` already wraps its data in a `HostObject { brand: Brand(0), … }`. A flag on `HostObject` therefore covers the host function and the host object.
- `scoped_brand` (`host/mod.rs:361`) answers only for `ObjectKind::Host`, so the brand API is unchanged for such a function.
- `is_html_dda(object)` must read two places: `ObjectKind::Host(h)` and `Behaviour::Host { data: Some(h) }`. The story names one helper and not the two reads.
- Where the flag is read:
  - `type_of`: `operators.rs:172`, in the `Value::Object` arm, before `has_call`.
  - ToBoolean: `conversion.rs:157`, arm at 163.
  - `==`: `testing.rs:165`, a new arm before the `(Undefined|Null, Undefined|Null)` arm.
- The interpreter reaches these through `typeof_global` (`dispatch.rs:886`), `typeof_value` (`dispatch.rs:1112`), `typeof_name` (`dispatch.rs:1443`), `not` (`dispatch.rs:1151`), `jump_if` (`dispatch.rs:1219`) and `loose_equality` (`dispatch.rs:1203`). No hunk is needed there.
- Other `to_boolean` callers inherit the flag. Those are `Boolean(x)` (`boolean.rs:110`), the proxy traps (`proxy.rs`), `array_patterns.rs:82` and `iteration.rs:177`. That is what the spec asks for.

Open questions:
- Decision 1: A.
- Decision 2: A, with the gap sentence widened as in finding 3.
- Decision 3: A. B contradicts the design as built, since `Overrides` has no [[Call]] and a host object is not callable.
- Decision 4: no view from my lane.

Out of my lane:
- Parallel-safety owns findings 1, 6 and 7 as collisions.
- Acceptance owns the `a_host_function_with_the_slot_is_collected_and_charged_like_one_without` charge equation. The flag record sits inline in `Behaviour::Host`, so the extra charge is probably 0.


## The parallel critic

needs-revision

1. `annexb-html-like-comments`, `annexb-for-in-initializer-and-call-targets`, `annexb-if-and-labelled-functions` (decision 1, hidden order) — **blocking**.
   - Place: the section "The refusal this story removes, and what is left when the last one goes", the same text in all three stories.
   - Evidence, each helper has one call site:
     - `grep -n "refuse\|refused(" crates/syntax/src/lexer.rs crates/syntax/src/parser/*.rs` shows `Lexer::refused` called only at `lexer.rs:324`, `Parser::refuse_at` only at `parser/statement.rs:913`, and `Parser::refuse` only at `statement.rs:211` and `:217`.
   - Machinery:
     - Every implementor builds from `ce8b09cb` and sees four call sites, so none of them is "last".
     - After its own removal its own helper is dead and `-D warnings` fails (`Lexer::refused` for html, `refuse_at` for for-in, `refuse` for iffn).
     - The rule "remove the machinery only if you remove the last call site" therefore tells all three to leave dead code.
   - Pinning tests:
     - They use different constructs: `run.rs:612-632` with `fixtures/refused/harness/refused.js` (`<!--`), `eval.rs:463` (`<!--`), `interrupt.rs:251-283` `REFUSED` (an if-clause function), `dynamic_function.rs:821` and `:1248` (an if-clause function).
     - The rule is "move to a construct that is still refused". In each tree, the constructs still refused are exactly the ones the other two stories remove at the same time.
     - At the join, `refused/` is empty, so `refused_sources_name_their_slice` (`sources.rs:215`) and the test at `:734` fail on an empty directory.
     - The moved tests in `run.rs`, `eval.rs`, `interrupt.rs` and `dynamic_function.rs` name constructs that no longer refuse.
     - `SyntaxError::refused` (`error.rs:97`) is left with `hold` as its only caller, and `hold` carries `#[expect(dead_code)]` (`parser/mod.rs:558`).
   - Acceptance cannot catch it: no story's commands run `-p swell-test262`, so the `run.rs` tests are red unseen. `annexb-html-like-comments` writes `run.rs` and its fixtures.
   - What would settle it, two remedies, no choice:
     - (a) Edges that make one of the three last. For example `annexb-if-and-labelled-functions` `depends_on` the other two. `annexb-function-code-hoisting` already depends on iffn and for-in, so it gets no later. The last story then owns every test rewrite and the removal of `refuse` and `SyntaxError::refused`, and the story text says each earlier story removes its own now-dead helper.
     - (b) Take the test rewrites and the machinery out of the three into one step that depends on all three (a small story, or the close), and the three only delete their construct and fixture. Add `-p swell-test262` to the commands of whichever story owns `run.rs`.

2. `annexb-for-in-initializer-and-call-targets` — note.
   - Place: Change and Writes.
   - `ForInTarget::VarInit` needs hunks the story does not list. `crates/compiler/src/resolve.rs:1585-1591` is an exhaustive match on `ForInTarget` that must walk the initializer and `occur(Site::ForInVar)`, and `for_in_identifier` at `:1389` must count the new variant. The story says "none in scope analysis" and has no `resolve.rs` in its scope or writes.
   - `resolve.rs` is also written by `annexb-function-code-hoisting` (ordered after this story), slice 15 (`using-declarations-*`) and slice 19. The hunks are in different regions.
   - Settle: add `resolve.rs` to the writes with the anchor (the `Stmt::ForIn` arm and `for_in_identifier`).
   - "In `crates/swell/tests/` one test" names no file. The one generated `main.rs` line implies a new file, and the acceptance filter `lexical_declarations::` would not run it. Name the file.

3. `annexb-global-code-hoisting` with `annexb-eval-code-hoisting` — note. Both are order 3 and are meant to be built at once.
   - Both rewrite the same lines of `crates/swell/tests/block_functions.rs`: the header (lines 10 and 80-86), the doc comment, and the tests added after `a_non_strict_block_function_is_assigned_to_the_var_when_its_declaration_is_evaluated`.
   - Eval says "after global's tests, or if not merged after that test". That is the same anchor, and neither says which one rewrites the header or wins.
   - `aep plan artifact waves` already separates them (eval wave 15, global wave 16) on `block_functions.rs` and `lexical_declarations.rs`.
   - Settle: say the later merge takes both header sentences and both test blocks, or add an edge.

4. `annexb-for-in-initializer-and-call-targets` and `annexb-function-code-hoisting`, shared `bytecode.rs` — note.
   - Neither names the third place: the exhaustive instruction-kind match with `=> None` arms (`bytecode.rs:1135` holds `ThrowSyntaxError(_)`, `:1172` holds `ImportCall`). Slices 15 and 17 name it, with hunks at 1126 and 1139.
   - `Code`'s new field has its place "the unit chooses", against ruling 6.
   - Settle: name "after `ThrowSyntaxError(_)` in that match" and "with `ImportCall`", and give the `Code` field a place.
   - The anchors themselves are distinct and an edge `function-code` → `for-in` exists, so `bytecode.rs`, `disasm.rs`, `dispatch.rs` and compiler `statement.rs` merge cleanly.

5. `annexb-html-dda` — note.
   - Undeclared writes. `create_host_function` gains a parameter (`builtin_function.rs:570`). Eight other files call it and are not in the writes:
     - `array/iteration.rs:694`, `array/search.rs`, `array/mutation.rs`, `array/mod.rs`
     - `ops/objects.rs`, `builtins/function.rs:611`, `ops/operators.rs:234`
   - 59 `HostObjectSpec {` literals in 31 files each get a field (`HostObjectSpec` has no `Default`). The scope lists `host_objects.rs` only.
   - Slice 16 (`heap/arena.rs`) and slice 19 (`tests/budgets.rs`) write files that hold literals. Any other unit's new literal or call fails to compile at the join.
   - `crates/test262/src/host.rs`: html-dda inserts "after `evalScript`" and into the members list. Slice 16 `weak-ref-and-kept-objects` adds `gc` "beside `createRealm` and `evalScript`". Slice 14 (`atomics-wait-notify-and-wait-async`) also writes the file.
   - Settle: keep the signature and add a sibling constructor or set the flag after creation; list the 31 files; name the member-list anchor for the join.

6. Slice 15 against the refusal machinery (decision 1) — note.
   - `using-declarations-run` and `await-using-declarations-run` edit `HOLDS` and `hold` (`parser/mod.rs:555-565`, including `#[expect(dead_code)]`) beside `refuse` and `refuse_at` (`:537-553`), which slice 18 deletes.
   - If slice 15 drops `hold` as the last entry, `SyntaxError::refused` loses its last caller.
   - Settle: the story that removes `refuse` says whether `refused` becomes `pub` and who reconciles with `hold`.

7. `annexb-function-code-hoisting`, neighbours slices 19 and 15 — note.
   - Slice 19 `function-declaration-named-like-a-destructured-parameter` fixes `function_body` (`resolve.rs:2494`), the function this story adds the var declaration to, for parameters that are patterns. That story excludes "Annex B (slice 18)". This story does not mention it.
   - Slice 15 adds `DeclKind::Using` and `AwaitUsing` arms in `scope.rs` and `early.rs`. The `annex_b` conflict test lists "`let`, `const`, class". A `using` binding must conflict too.
   - Settle: one sentence in each, naming which merge reconciles.

8. Slice 17: no collision found.
   - Its unit's changes in `<trees>/swell-impl-tailcalls` sit at `bytecode.rs` 533, 1139, 1205 and `statement.rs` 474, 1102-1179. Slice 18's anchors are `bytecode.rs` 646, 995, 1135, 1172 and `statement.rs` 275, 402-1030.
   - A call as an assignment target is not a `return` of a call.
   - The goldens it changed (`class-private-*.disasm`) are disjoint from the four `block-function-*.disasm` goldens this plan regenerates.

9. Order 1 shared files, mostly clean — note.
   - `realm_places.txt` gets 16-18 lines from string, 2 from date, 1 from regexp and 6 from object-proto. Each story inserts lines where the walk puts them, and a rerun of `task realm-places-expected` resolves a conflict.
   - Neither `crates/swell/tests/builtins_symbol_values.rs` nor the stories pin a sizes line: it prints "places of the realm: N, in n parts: …" and only holds `MOST_PARTS = 8`. So there is nothing to collide on there.
   - `annexb-object-proto-and-accessors` may move the accessor helper out of `builtins/regexp/mod.rs:140`. `annexb-regexp-compile` edits that file (lines 67, 155, 492-505) and does not mention it. The hunks are apart; say so.

10. `aep plan artifact waves` against the text — note.
    - The text's order-to-wave mapping holds, and every dependency is respected: for-in is in wave 1, iffn in 3, function-code in 12, eval in 15, global in 16, the close in 17. All 12 case-bearing stories are before the close.
    - Order 1 is not "at once": it spans waves 1 to 4 (date, for-in, html-dda / caller, html-comments, object-proto / iffn, regexp / string). Reasons: `realm_places.txt` for the four builtin stories, `sources.rs`, `parser/mod.rs` and `error.rs` for the three refusal stories.
    - Order 3 splits into two waves.
    - The wave numbers also interleave with unrelated stories, so only the relative order inside the slice means anything.
    - Scope lists are narrower than the writes (finding 2, finding 5). `annexb-function-caller` lists `bytecode.rs` as inferred although it is conditional.
    - The 12 case lists partition the 1,138 cases: `lists.sh` prints `slice 1138 lists 1138 incoming 0`, and the 12 lists sum to 1,137 plus the one in `close-later.tsv`. No case is lost and no list reads another story's construct (grep for `<!--`, `IsHTMLDDA` and a for-in initializer over all lists: 0).
    - Cross-slice: the TypedArray case in `close-later.tsv` needs `$262.IsHTMLDDA` (this slice) and typed arrays (slice 13). Slice 13's drafts do not mention it, and no edge can order the two closes. Note only.

Checked and found right: the edges between order 2, order 3 and the close (3 readers of the function-code candidate list and `AnnexBStore`, all with `depends_on`; the close depends on all 12). Disjoint hunks of `parser/statement.rs` (for-in 880-930, iffn 205-220 and 360+). No slice 13, 14, 16 or 17 builtin collides with slice 18's `string/mod.rs`, `global.rs`, `date.rs` or `object/mod.rs` hunks. No `unsafe`, no Python, each story adds a few tests. Placement: 13 stories placed, none unplaceable; the ones I traced were cited in the bodies, and the wave tool marks 8 of them inferred.

Open questions:
- Decision 1: neither A nor B as written. Take A with an explicit edge so one story is last (finding 1), which is also the only way "the last call site" is knowable.
- Decision 2: A. B puts three more files (`scope.rs`, `resolve.rs`, compiler `block_functions`) into the overlap with `annexb-function-code-hoisting`.
- Decision 3: A, without changing the `create_host_function` signature (finding 5).
- Decision 4: A. It adds no write outside `ecmascript_function.rs`.

Scratch (my own, outside the repository): `<scratch>/wave4/plan-18/waves.txt` (full `waves` output), `p18.tsv`.


## The read of the revision

Read by the coordinating session on 2026-11-29, on the revision of the plan branch. Verdict:
the thirteen stories are taken as revised. The eight stories of order 1 start at once; the
story of the if clause and the labelled functions follows the two it depends on; the three
hoisting stories follow it, the function code first; the close is last.

- The blocking findings are settled in the story text. The script `check.sh` counts
  `passed`, `bound` and `B` over the cases of the list only and still prints `regressed`
  for a guard case, so the twelve acceptance lines can be printed. The story of the
  function code defines `Agent::enable_annex_b`, the one entry the stories of the global
  and the eval code call, and rewrites the header of `block_functions.rs` once; the
  candidate analysis sits with the early errors. The story of the eval code tests the
  parameter as the cases assert it, commits its two lists (direct and indirect) and runs
  its part in one job or in the two halves. The story of the `for-in` initializer names
  the files of the scope analysis it changes. The removal of the refusals has an order:
  the story of the comments and the story of the `for-in` initializer each remove the
  helper their change leaves dead, and the story of the if clause, which depends on both,
  removes the last one with the directory of refused sources and the tests that pin a
  refusal. The one case that needs typed arrays and `[[IsHTMLDDA]]` stays in the slice
  with no line in `moves.tsv` (the moves check refuses a move to a slice delivered
  earlier); the close checks it and waits for the close of slice 13.
- Decided by the coordinating session: the four decisions of the decomposition on their
  first option. A label before a function declaration is dropped by the parser, with
  the check of a duplicate label done there; the checks of a `yield` label in a generator
  body and an `await` label in an async body are a known gap, filed as a backlog draft.
  `[[IsHTMLDDA]]` is a flag on the host object, set by a second constructor, with no
  change of the signature of `create_host_function`. `caller` of a non-strict function
  reads `undefined`: no case of the slice needs a real one, and 13 staging cases of slice
  19 do; they stay with slice 19.
- Checked on the revision: `aep plan artifact validate` prints `valid`; `lists.sh` over
  the base run and over the run after the close of slice 12 prints `slice 1138 lists
  1138 incoming 0`.
- Edges the coordinating session records on the wave branch with this commit: the close
  of the slice on the close of slice 13.
- For the join: `SyntaxError::refused` stays while the hold of slice 15 calls it; the
  flag of the host object is added to the literals other slices add; rulings on the
  shared lists and the generated fixtures as for every slice.

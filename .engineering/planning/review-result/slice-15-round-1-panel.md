---
format: aep.planning-md/3
id: review-result:slice-15-round-1-panel
kind: review-result
status: active
title: 'Slice 15, round 1: the four plan critics and the read of the revision'
relations:
- reviews: story:async-disposable-stack
- reviews: story:await-using-declarations-run
- reviews: story:disposable-stack
- reviews: story:iterator-concat-zip-chunks-and-windows
- reviews: story:iterator-constructor-helper-objects-and-from
- reviews: story:iterator-consumers
- reviews: story:iterator-lazy-helpers
- reviews: story:resources-symbols-suppressed-error-and-disposal-core
- reviews: story:slice-15-conformance-close
- reviews: story:using-declarations-run
- reviews: story:using-declarations-syntax-and-early-errors
revision: 1
---
## What was read

The draft stories of slice 15 (iterator-helpers-and-resources) on the plan branch, read once by the four plan
critics on 2026-11-29; the decomposer revised on their findings (head `36bcbfc3` of the
plan branch) and the coordinating session read the revision.

## The scope critic

approve

Findings, all notes. I found no blocking scope defect.

1. Story `resources-symbols-suppressed-error-and-disposal-core`, note. The Context's breakdown by directory is wrong, and it does not add up to the 43 cases it claims.
   - Quoted text: "`built-ins/SuppressedError` 20 (the constructor's own files 14, `prototype` 6), `AsyncIteratorPrototype/Symbol.asyncDispose` 9, `Iterator/prototype/Symbol.dispose` 6, `Symbol/dispose` 3 and `asyncDispose` 3". That sums to 20+9+6+3+3 = 41.
   - The list `story-resources-symbols-suppressed-error-and-disposal-core.cases.txt` has 22 `SuppressedError` cases: 16 own and 6 `prototype`. I ran `grep -c SuppressedError/prototype` and `grep SuppressedError/ | grep -vc prototype`, which gave 6 and 16.
   - 22+9+6+6 = 43 matches the list and the 41-failing figure, so only the prose is off: "20" should be 22 and "14" should be 16. The "41 failing" and "82 runs" figures are right.
   - Fix: change those two numbers in the Context.

2. Epic open item 1 (`.engineering/planning/epic/slice-15-iterator-helpers-and-resources.md`, "Open, to be settled by this epic's first story"), note. It asks which of the 39 features with no `swell-slices` line fall inside the slice. No story settles it.
   - `slice-15-conformance-close` only has its report list the features, and the report names this as the epic's open item. The case count comes from the run and every case is placed, so nothing is lost.
   - The epic says "first story" and the owner is the close, the last story. Fix: say so in the epic, or record that the close's report settles it.

3. Stories `iterator-consumers` and `iterator-concat-zip-chunks-and-windows`, note. Both cite HOST-280 ("held by `story:iterator-lazy-helpers`") and carry a test of its rule, but neither has a `depends_on` edge to `iterator-lazy-helpers`.
   - This is not a double claim: each says "No host requirement closed here", and the requirement is closed once, by `iterator-lazy-helpers`.
   - The three order-2 helper stories are independent builds, so the missing edge is correct.

4. Story `using-declarations-syntax-and-early-errors`, Acceptance (b) and (c), note. Both checks hold only while the hold exists, which is until the two run stories merge.
   - (b) expects "passed 0 refused 233" and (c) expects 0 `unexpected token` lines over the whole result file. They are per-story checks on that story's own base.
   - They are correct as written. The run stories' own checks supersede them: `grep -c '"using declaration"'` prints 0 and the awk over the hold text prints 0.

Answers to the three questions:

- **Partition:** every case is on exactly one list. `sh docs/plan/slice-15/lists.sh <base runs.tsv>` printed `gone 1 counted, 0 no longer counted` and `slice 1094 lists 1094 incoming 0`.
  - The ten lists have 40+43+61+195+224+204+93+104+55+74 = 1,093 lines, plus the 1 line of `gone.tsv`.
  - There are no duplicates (`sort | uniq -d` was empty), and `sort -u` gives 1,093.
  - Run sums are 80+86+117+390+448+408+186+208+105+140 = 2,168, plus 2 runs for `return-val.js` = 2,170. Both match ruling 8.
  - The passing cases on the base split as 61+2+4+5+4+3+7 = 86, plus `return-val.js` = 87, which equals the 87 in the line `test262-slice 15 1094 2170 0 0 1094 87 1007 0`.
  - `close-later.tsv` is empty, and there is no `incoming.tsv`.
  - Per-story case, run and failing-case counts in each body match my recount from `runs.tsv`. The one exception is the error in finding 1.
  - Both guards are clean. `guard-language` has 4,984 cases and `guard-builtins` has 503. None is in slice 15, none is on a story list, and none has a non-Passed run on the base.
- **The 122 held cases:** they are claimed again by the two run stories, once each, and they are not on the parser list.
  - `held.cases.txt` has 122 lines. `comm` shows 51 are on `using-declarations-run` and 71 on `await-using-declarations-run`, 0 on any other list, and 122 in total.
  - The run lists have 55 and 74 cases, so their other 4 and 3 are 7 passing lookahead cases. These match the 7 the parser story names.
  - The parser list has no held case and no overlap with the run lists. The parser story only checks that the held cases end in the hold's refusal text, not that they pass.
  - Runs match: 98 failing runs for `using-declarations-run` and 135 for `await-using-declarations-run` sum to 233, the parser story's "refused 233".
  - The parser part sizes add up: 61+55+74+4,984 = 5,174, and 5,052 = 4,984+61+7.
- **Epic exclusions:** nothing builds something the epic excludes.
  - `grep` for `join` in the eleven stories finds it only as "the join" (the coordinator's merge) and in the two out-of-scope sentences: close story lines 44 and 77, and "stays excluded" in the iterator-story out-of-scope sections.
  - `scan.tsv` has 0 cases under `Iterator/prototype/join`, so none of its cases is counted.
  - `Array.fromAsync` appears only as the existing `AsyncBuiltinSteps::FromAsync` anchor.
  - The core story's "no `WellKnownSymbol::Dispose`" decision stays inside the epic.
  - HOST numbers 280 to 283 are inside the range 280 to 309. HOST-280 is closed by `iterator-lazy-helpers` alone, 281 by `disposable-stack`, 282 by `async-disposable-stack`, 283 by `using-declarations-run`.

What I checked and found right: coverage in both directions against the epic's list of Outcome and `dir` and `feature` promises, the scan and list files, the base `runs.tsv` figures, and the counts and equations of the acceptances above. The 12 other promises I traced to a story are the epic's directory and feature lines and the budget charge.

Out of my lane:
- Whether the `statics.rs` seam holds `chunks` and `windows` (they are `%Iterator.prototype%` methods placed in the statics file) is for design.
- The shared realm and `builtin_function.rs` insertion anchors are for parallel-safety.

The decomposer's report lists no open question for scope. I have no view on the coordinator's items (epic counts, `slices-delivered.txt`, `status.json`, the slice 13 and 14 close edges).


## The acceptance critic

needs-revision

Findings are numbered; each is marked blocking or note. Everything was read from the committed files and the base run. I ran no build, test or pool job.

1. **blocking** — `slice-15-conformance-close`, Acceptance (6). The check cannot reach 0, so the close can never be shown done. The text is `grep -rn 'before slice 15\|, 15)' crates/syntax/src crates/compiler/src crates/swell/src | wc -l` prints `0`. On the base it already matches four lines of unrelated code:
   - `object/array.rs:905`: `set_length(&mut agent, array, 15)`
   - `ops/testing.rs:603`: `Some(false), 15);`
   - `object/invariants.rs:536`: `(I9, 15)`
   - `heap/map.rs:764`: `assert_eq!(map.len(), 15);`
   
   The stale comment `builtins/async_iteration.rs:28` ("is slice 15") is not matched at all. What settles it: grep the hold form `'", 15)'` plus `'before slice 15'`. On the base `grep -rn '", 15)\|slice 15' ...` finds only that comment line. Name the comment's removal in the close, or drop the file from the claim.

2. **blocking** — `using-declarations-syntax-and-early-errors`, Acceptance, test262 parts (a) to (c). On the question you asked: they cannot tell the built parser from the refusal.
   - I simulated the part (5,174 cases) over the base run. (a) prints `passed 5052 bound 5052 B 5052 F 0 R 0` and exits 0 before any work. This matches the story's own numbers, but it passes on the base, so it only guards regressions.
   - A parser with no early errors would pass (a), (b) and (c). It would accept every `using` declaration, call `hold` at the end, and so refuse all 61 negative cases with the hold text. A negative case only needs a `SyntaxError`, and the hold text is one.
   - (b) and (c) tell valid sources from refused ones: 233 runs end in "unexpected token" on the base, and 233 runs must end in the hold after the story. They cannot see an early error that is missing or reported with the wrong message.
   - The cargo part does tell the two apart, for the classes it covers:
     - `message_kind_tells_refusals_from_early_errors` needs every `early-errors/` file to give a `Grammar` message, never a `Refusal`.
     - `held_sources_*` needs the exact hold message.
     - `valid/using-as-an-identifier.js` must parse.
   - That part has 9 early-error files for the 10 or more classes the Context lists. The wording "each 16 files higher in total" does not give the split, which is held +4, valid +3, early-errors +9.
   - The messages are already in the run file: a passing negative run carries its message in `$6`, for example `parse: SyntaxError: unexpected token ( (15:15)`. What settles it is a part (d) over the 61 list: `awk -F'\t' 'NR==FNR{w[$1]=1;next} ($3 in w) && $6 ~ /unexpected token|not supported before slice 15/' <61 list> .out/test262-result/runs.tsv` must print only the cases the report names as legitimate grammar errors. The base prints 117 lines. Add the per-directory counts of the new files (4, 3, 9) as well.

3. **note** — `slice-15-conformance-close`, Acceptance (3) and (8). `.out/test262-base/runs.tsv` is defined in Change as the join's run, made after the close of slice 12. (8) then says to run `lists.sh` over it "where the base run is that of the decomposition" and expect `1094`. That file is the join's run, not the decomposition's, so (8) would print 1093. The decomposition's run has no path an implementor can read.
   - Fix: give it its own path (for example `.out/test262-decomp/runs.tsv`), or drop that half of (8).
   - (3) says "the 87 cases of slice 15 that pass at the start". After the close of slice 12 it is 86, because `return-val.js` left the slice. I counted 1,093 cases, 2,168 runs and 2,003 failing runs in `runs-after-close.tsv`.

4. **note** — `iterator-constructor-helper-objects-and-from` and 9 other stories (lazy helpers, consumers, concat/zip, both stacks, core, both run stories, the parser story). Several nextest filters name modules that do not exist in `crates/swell/tests/`: `stack::`, `host_surface::`, `builtins_error::`, `iterator::` and `array_from_async::` (the file is `builtins_array_from_async.rs`). The command still exits 0 on the terms that do match, so those guards never run. What settles it: name existing modules (`eval_stack::`, `builtins_error_is_error::`, `builtins_iterators::`, `builtins_array_from_async::`), or drop the terms.

5. **note** — `disposable-stack` and `async-disposable-stack`, Acceptance. `grep -c '^global\.DisposableStack' realm_places.txt` "prints the number ... the report names". A number the unit sets itself can only be voted on. The existing format (`global.Set`, `global.Set.prototype.add`) lists one function object once. By the spec, `@@dispose` is the same function as `dispose`. So the count is 7 for each stack: the constructor, `adopt`, `defer`, `dispose` (or `disposeAsync`), `move`, `use`, and the `disposed` getter. State 7, or say why not.

6. **note** — `using-declarations-run` and `await-using-declarations-run`, Acceptance. The check `grep -c '"using declaration"' crates/syntax/src/parser/mod.rs` prints `0` reads one file.
   - The parser story's Change does not say where the `hold` call sits. It is probably `parser/statement.rs`, which neither run story lists in its writes.
   - A call left behind in that file would not show in the grep. The test262 check would still catch it.
   - Widen the grep to `grep -rc 'using declaration' crates/syntax/src`.
   - The `await using` story deletes the last caller of `hold`, which has `#[expect(dead_code)]` on the base. The story says "removes both when it was the last entry", but `HOLDS` is read by the held-sources test. State the end state, which clippy checks.

7. **note** — `set`. The "over the decomposition's own base run it prints N lines `failing`" figures can only be checked on that base, which the units do not have. The figures are right, and the units' own checks are the "after" lines. Say that the figures are for the coordinator.

**Checked and right:**
- I recounted every `check.sh` line over the base run restricted to each part: all ten stories reproduce their stated numbers (passed, bound, B, F, R, failing lines, "Iterator/SuppressedError/DisposableStack is not defined" counts).
- Run counts of the lists sum to 2,168 and the case counts to 1,093.
- `lists.sh` prints `1094 / 1094` over the base run and `1093 / 1093` after the close.
- Both guards hold 503 and 4,984 cases, with none missing, none failing at base, none in slice 15 and no duplicates.
- Held cases are 122 (233 runs); the 7 passing lookahead cases are as named; 5052, 5039 and 5058 add up.
- The four `realm_places` greps (5, 5, 7 and the 5 for concat) match the file's format.
- The `HOST-280` to `HOST-283` numbers and the `HOST-28[0-3]` grep (which does not match `HOST-28`) are right.

**Out of my lane (not in the verdict):**
- Seven builtin stories each regenerate `realm_places.txt` and the `builtins_symbol_values.rs` part sizes at once. That belongs to the parallel-safety critic.

**Decomposer's open questions:** the report lists none.


## The design critic

needs-revision

1. blocking — story:resources-symbols-suppressed-error-and-disposal-core (also story:disposable-stack, story:async-disposable-stack) — Three stories each need a native closure and none names the mechanism.
   - Where the closure is needed: the core's sync-to-async wrapper in `get_dispose_method` (`.engineering/planning/story/resources-symbols-suppressed-error-and-disposal-core.md:64`), `adopt` in the sync stack, and `adopt` in the async stack.
   - Why it is not free: the resource's `method` is `Option<Value>`, so each closure must be a function object. A closure needs a new `Slots` variant (`crates/swell/src/object/builtin_function.rs:262-300`, "Matched without a wildcard") and a `BuiltinId` to run it.
   - What that touches: besides `builtin_function.rs` (`trace` at 313 and `bytes` at 335), every exhaustive `Slots` match needs an arm. `grep -rn "Slots::AsyncFromSync" crates/swell/src` finds them in `object/async_builtin.rs:348`, `module/dynamic.rs:834`, `module/async_eval.rs:276` and `interp/async_function.rs:248`.
   - What the stories say: `grep -c Slots` prints 0 in all three, and none of those files is in their writes. Three implementors would each add a variant to one enum and edit four unlisted files.
   - Settles it: the core defines `DisposableResource.method` as an enum (`Function(Value)`, `Adopt { callback, argument }`, `SyncToAsync(Value)`) that its own call function handles. No `Slots` variant is then needed, and the stack stories call that one function.

2. blocking — story:await-using-declarations-run — Change says `Await(s)` "never throws into the handlers"; that is wrong.
   - The engine says otherwise: `interp/async_function.rs:125-126` reads "a throw of PromiseResolve leaves it to the handlers", and a getter on `constructor` of a returned thenable is enough to trigger it.
   - The existing precedent handles it: `for_await` in `crates/compiler/src/statement.rs` (about lines 1056-1067) puts a `HandlerKind::Finally` on the one `Await` of `AsyncIteratorClose` ("The `await` of the result of `return`") with `items + 2`.
   - Without such a handler, a throw at the `Await` leaves the scope with the disposal half done and the rest of the resources never disposed.
   - Settles it: add that handler over `Await(s)` in the `DisposeAsyncNext` loop, routing a throw to `DisposeAsyncResume` as a rejection. Name `for_await` as the model.

3. blocking — story:using-declarations-run — The sites that must handle `Entry::Resources`, and the statement-level count, are incomplete.
   - The story names two matches (`name_reference` and the trace). The exhaustive matches that name `Entry::Iterator(_)` are `interp/frame.rs:76`, `interp/mod.rs:346` (`truncate_stack`) and `interp/dispatch.rs:55` (`held_bytes`). The last two have `_ =>` arms, so they compile and silently do not credit the entry's bytes.
   - A `{ using x = ... }` inside a loop then leaks its charge until the frame ends.
   - The compiler side is also missing: `for_await` does `Task::ItemsUp` and `items + 1` for its entry (`statement.rs:975`, `:1010`). The story never says the Resources entry counts as a statement-level item.
   - Without it, `YieldReturn(items)` (`interp/generator.rs:151-170`) drops the entry at a `yield` inside an expression, and `gen.return()` skips the disposal.
   - Settles it: name `truncate_stack` and `held_bytes` with the byte credit for the box and list, and say `ItemsUp`/`ItemsDown` bracket the scope. Add a loop-of-scopes memory case to the three tests.

4. blocking — story:iterator-concat-zip-chunks-and-windows — Its list holds a case that passes only after story:iterator-lazy-helpers.
   - `test/built-ins/Iterator/concat/result-is-iterator-helper.js:14` calls `[].values().map(v => v)`.
   - The case is on this story's list (`docs/plan/slice-15/story-iterator-concat-zip-chunks-and-windows.cases.txt:23`), and no edge runs to the lazy story. The `passed 707` acceptance cannot be met when this story is built alone.
   - Settles it: move the case to `docs/plan/slice-15/close-later.tsv` and have the close check it, which also changes the story's sums to 203 and 706. Or add `depends_on` the lazy story and accept the chain.

5. blocking — story:disposable-stack and story:async-disposable-stack — Ten cases need both stacks and each acceptance requires them to pass.
   - In the sync list, five `prototype/*/this-does-not-have-internal-disposablestate-throws.js` cases construct an `AsyncDisposableStack`. The `use` case is typical: it holds `new AsyncDisposableStack(function() {})`.
   - In the async list, four `…asyncdisposablestate-throws.js` cases and `disposeAsync/this-does-not-have-internal-asyncdisposablestate-rejects.js` construct a `new DisposableStack()`.
   - The two stories are in the same order with no edge, so neither can reach `passed 596` or `passed 607` alone. Their acceptance totals are 503+93 and 503+104; I did not re-derive them, only the 93 and 104.
   - Settles it: move the ten to `close-later.tsv` (each story then loses five or four cases) and have the close check them.

6. note — story:iterator-constructor-helper-objects-and-from — The seam names are incomplete, so the order-2 stories cannot build before it lands. This answers point 1.
   - Findings 1 to 5 are not seam problems. Once story 1 has merged, the three helper stories are file-disjoint: `lazy.rs`, `consumers.rs`, `statics.rs` plus a test file each. The generated files (`realm_places.txt`, part sizes, `main.rs`) are regenerated after the merge. They can be built at once.
   - Story 1 does not name `run_lazy_builtin` or `run_statics_builtin`. It lists only `step`, `close` and `trace` for lazy, and "the three functions" for statics, although its dispatch arms must call something.
   - It gives no signature for `step`/`close`/`trace`, and no constructor of the helper object (`Agent::create_iterator_helper` or similar).
   - It does not say where the state lives while the helper is `Executing`. A callback can re-enter `next`, so the state is either taken out of the heap object or borrowed, and in either case the trace must still reach it.
   - The only collect test (`a_helper_keeps_its_iterators_across_collect`) covers the suspended case, not an in-callback collection, which `collect-every-safe-point` would hit.
   - Visibility to add: `pub(crate) mod helper;` (named by `ObjectKind::IteratorHelper` in `object/mod.rs`); `LazyBuiltin`, `LazyState`, `StaticsState` and `HelperKind` stay `pub(crate)`; `mod lazy;`, `mod consumers;`, `mod statics;` may stay private.
   - Settles it: add the signatures and the rooting rule to story 1's Change, with a test that calls `collect()` from inside a `map` callback.

7. note — story:iterator-constructor-helper-objects-and-from, story:resources-symbols-suppressed-error-and-disposal-core — They share `create_iterator_prototypes` as well as `iterator/mod.rs`.
   - Story 1 rewrites the function body into a table walk, and the core adds one `define` in it.
   - This is declared as "keep both" and is a trade-off, not a defect: either an edge from the core to story 1, or the core defines `[@@dispose]` in a new file that story 1's walk picks up. Keeping the declaration is acceptable.

8. note — story:disposable-stack, story:async-disposable-stack — The two stories still collide at the part-e dispatch line in `builtin_function.rs`.
   - Both edit `crates/swell/src/object/builtin_function.rs:883`, `BuiltinId::DynamicImport(_) | BuiltinId::BigInt(_) => Self::run_builtin_part_e`. One adds after `BigInt`, the other after `DynamicImport`.
   - Story:disposable-stack calls these "different places of each list"; for this line they are the same line.
   - Both also rely on story 1's entries being last in `realm/intrinsics.rs`, yet neither has an edge to story 1.
   - Settles it: say the line is shared, keep both, and add the edge (or "build after story 1").

9. note — story:disposable-stack, story:async-disposable-stack — The shared methods are written twice.
   - The constructor, `move`, `disposed`, `use`, `defer` and `adopt` are written in two modules.
   - Point 2 answer: the core does give each of the four consumers one function. The stacks and `using` call `add_disposable_resource` and `dispose_resources_sync`; `disposeAsync` and `await using` both drive `dispose_async_begin`, `dispose_async_next` and `dispose_async_resume`. No two stories write the same core function, and the duplicated stack methods are the only repeated surface.
   - Settles it: one shared helper per method in `ops/disposal.rs`, keyed on `DisposableStack.asynchronous`.

10. note — story:iterator-constructor-helper-objects-and-from (and the lazy, consumers and stack stories) — The termination rule is cited to requirements that do not hold it.
    - It cites "HOST-74 to HOST-76", which are module-evaluation requirements (`docs/design/host-interface.md:1144-1148`).
    - "the design's H-helper", "H-stack" and "H-using" appear in no file under `docs/` or the epic.
    - The rule they mean is `docs/design/engine.md:723`, "A termination closes nothing", with `:809`, item 4.
    - Settles it: replace the citations.

11. note — story:using-declarations-run — The test count contradicts the join rule.
    - Change says `a_return_of_a_call_in_a_block_with_using_is_not_a_tail_call` is "written by whichever of the two stories merges second", yet it counts that test in "3 tests" and in `3 tests under using_declarations::`.
    - The test passes with or without tail code, so the story can always write it. Settles it: always write it in this story and say so, or give the acceptance a count of 2 or 3.

Point 3 answer: the suspension of `await using` at scope exit fits the engine as built. The async-function `Await` suspends the frame with its operand stack (`interp/async_function.rs:128-192`; the async-generator branch at :131). `for_await` already uses the same three-instruction `Close`, `Await`, `Closed` shape with a handler. The `Control::Finally` machinery is reusable. The blocking items are 2 and 3, not the idea.

Checked and found right: the sums 40+43+61+195+224+204+93+104+55+74 = 1093, 4984+61+7 = 5052, 4984+55 = 5039, 4984+74 = 5058, and 5174 = 61+55+74+4984; the line counts of the lists (503, 4984, 122); the HOST-280 to 283 numbers against ruling 1; the `Slots` and `BuiltinId` anchors; the box size of `AsyncBuiltinSteps` (async_builtin.rs:393-398, a fixed 112 bytes) stays when `DisposeAsync` is boxed.
Walked 10 `depends_on` edges, all inside the set, no cycle. Traced 8 acceptance reads to producers; the two cross-story reads are findings 4 and 5, unrecorded. Did not run `validate`, `graph` or `waves`.
Could not establish: whether the `ObjectKind` and `KindTag` matches outside `object/mod.rs` have wildcards (the scope critic's lane); whether `check.sh` prints the quoted lines; the `tail.rs` function name (slice 17 is not on this branch).

Decomposer's open questions: none addressed to my role.

```findings
- file: .engineering/planning/story/resources-symbols-suppressed-error-and-disposal-core.md
  line: 64
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the three closures (sync-to-async wrapper, sync adopt, async adopt) each need a new Slots variant and four unlisted matches, and no story says so; DisposableResource.method should be an enum the core calls"
- file: .engineering/planning/story/await-using-declarations-run.md
  line: 35
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the body says Await never throws into the handlers, but interp/async_function.rs:125-126 says a throw of PromiseResolve leaves it to the handlers; for_await in statement.rs puts a Finally handler on that Await and this loop needs the same"
- file: .engineering/planning/story/using-declarations-run.md
  line: 35
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "Entry::Resources sites are incomplete: truncate_stack (interp/mod.rs:346) and held_bytes (dispatch.rs:55) credit bytes with wildcard arms, and the scope is not counted as a statement-level item (ItemsUp), so YieldReturn drops it"
- file: .engineering/planning/story/iterator-concat-zip-chunks-and-windows.md
  line: 60
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "its list holds built-ins/Iterator/concat/result-is-iterator-helper.js, which calls [].values().map and passes only after story:iterator-lazy-helpers, with no edge; move it to close-later or add the edge"
- file: .engineering/planning/story/disposable-stack.md
  line: 60
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "five this-does-not-have-internal-disposablestate cases need AsyncDisposableStack and five of the async list need DisposableStack; the two stories have no edge so neither acceptance can pass alone; move the ten to close-later"
- file: .engineering/planning/story/iterator-constructor-helper-objects-and-from.md
  line: 48
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the seam does not name run_lazy_builtin, run_statics_builtin, the helper constructor, the step/close/trace signatures, module visibility, or where the state is rooted while a helper is Executing"
- file: .engineering/planning/story/async-disposable-stack.md
  line: 45
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the part-e dispatch line builtin_function.rs:883 is edited by both stack stories at the same line, which the body calls different places, and neither has an edge to story 1 whose entries it assumes last"
- file: .engineering/planning/story/iterator-constructor-helper-objects-and-from.md
  line: 60
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the termination rule is cited as HOST-74 to HOST-76 (module requirements) and the design's H-helper, which exist nowhere; engine.md:723 and :809 hold the rule"
- file: .engineering/planning/story/using-declarations-run.md
  line: 40
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the tail-call test is written by whichever story merges second yet counted in the 3 tests of this acceptance"
```


## The parallel critic

needs-revision

Findings (read-only; I ran only `aep plan artifact waves` and the counting script `lists.sh`, which prints `slice 1094 lists 1094 incoming 0`).

1. **blocking** — `iterator-constructor-helper-objects-and-from`, Change bullet 3 (line 48); and `iterator-lazy-helpers` line 35, `iterator-concat-zip-chunks-and-windows` line 36. The seam does not define what the three order-2 stories need, so they must edit `iterator/mod.rs` and `helper.rs`.
   - Only `run_consumer_builtin` is named. Lazy's `run_lazy_builtin` and statics' `run_statics_builtin` appear only in the later stories. The seam gives lazy and statics `step`, `close` and `trace`, but no run function.
   - The `run_iterator_builtin` arm for an empty enum is written `match id {}`. The first non-empty variant forces a new call in `mod.rs`.
   - No signature is given (this, args, new_target, `Completion<Value>`), and no function that makes an `IteratorHelper` object from a `HelperKind`.
   - The three stories say they write none of `mod.rs`, `helper.rs`, `object/mod.rs`. Their "report the smallest change" clause then becomes three edits to one arm list.
   - Settle it: the seam story defines `run_lazy_builtin`, `run_consumer_builtin` and `run_statics_builtin` as real functions that the arms call. It also defines one `Agent::make_iterator_helper(kind)` in `helper.rs`, each with its signature.

2. **blocking** — `iterator-constructor-helper-objects-and-from` and `resources-symbols-suppressed-error-and-disposal-core`, Writes lines. Both add an `ObjectKind` variant (`IteratorHelper`, `DisposableStack`). Neither names `crates/swell/src/object/array.rs`, which has an exhaustive match (cited).
   - `holds_indices_in_its_list` (lines 127-160) has no `_` arm. Both order-1 stories must add to its last line, `| ObjectKind::WeakCollection(_) => true,`, which is the same line.
   - Slice 16's two stories and slice 13's `ArrayBuffer` edit that line too. Slice 16's `weak-ref` unit already has `M object/array.rs`.
   - Settle it: both stories list `object/array.rs` with an insertion point. For example, the later order adds after the earlier story's line, or each adds its own arm at a different named place.

3. **blocking** — `resources-symbols-suppressed-error-and-disposal-core`, Change bullet 4. It gives `BuiltinId::SuppressedErrorConstructor` its own arm in part d. The `run_builtin` comment limits a part to nine groups (builtin_function.rs lines 831-837).
   - Part d holds exactly nine groups on the base (cited from `run_builtin`).
   - Slice 16's running unit adds `WeakRef(_)` to part d (diff of `swell-impl-weakref`), so it holds ten. Core's arm makes eleven.
   - The core's acceptance runs `test-stack-profiles`, which is the check the limit protects. No slice-15 story counts the parts.
   - The gate has no group-count check. `a-check-counts-the-groups-of-each-part-of-run-builtin` is a backlog draft.
   - Part e is named flat by `disposable-stack` and `async-disposable-stack` (4 groups). With slice 13's three, slice 14's `SharedArrayBuffer` and slice 16's `FinalizationRegistry` it passes nine. Slice 14's story says "count, add part f when full"; slice 15 says nothing. Two units adding part f would collide.
   - Settle it: core joins the arm of `AggregateErrorConstructor` as one or-pattern arm (one group), or goes to the part with the fewest groups. The stack stories say "count on your base; add part f if all hold nine, and say so".

4. **note** — `disposable-stack` and `async-disposable-stack`, Change bullet 2. They say their hunks "differ". The dispatch line in `run_builtin` is one line, `BuiltinId::DynamicImport(_) | BuiltinId::BigInt(_) => Self::run_builtin_part_e,`. One story edits it "after `DynamicImport`", the other "after `BigInt`". That is a certain textual conflict. The other order-2 pair edits at separate places: variants, fault lists after `WeakSet` against after `BigInt`, and the arms in `run_builtin_part_e` are one line apart. Both stories already say "keep both". Say that this line is the same line.

5. **note** — `iterator-constructor-helper-objects-and-from` and `resources-symbols-suppressed-error-and-disposal-core` (order 1) in `iterator/mod.rs`. Both place their variants and arms "after `StringIteratorNext`", the same anchor at two sites. The stories call this "adjacent but not the same", and they do name the keep-both resolution. Also `builtins_iterator_consumers`, `_lazy`, `_statics` land contiguously in the alphabetical `main.rs`. The task regenerates it, so this is only a warning.

6. **note** — cross-slice anchors. No slice-15 story names slices 13, 14 or 16 (cited, their stories):
   - after `BigInt` in enum, dispatch, fault lists and intrinsics: slice 15 `iterator-constructor…` and `disposable-stack`, slice 13 `array-buffer`, slice 14 `shared-array-buffer` (it also says "after line 102" in `global_object.rs`), slice 16 `finalization-registry`.
   - "after the last variant" of `ObjectKind` and `KindTag`: `iterator-constructor…`, slice 13 `array-buffer`.
   - `async-disposable-stack`: "directly after `WeakSet`" in seven lists. Slice 16's `weak-ref` unit (running) holds exactly that anchor and puts `WeakRef` there.
   - Settle it: each story names the anchor as "after the last entry of the group on its base" and says that on a clash both are kept. The coordinator's join unit lists these sites.

7. **note** — `disposable-stack`, Change bullet 2. It anchors "after the last entry (the entries of `iterator-constructor…` are last when this story starts)". Its only `depends_on` is the core, so nothing orders it after the first story. `aep plan artifact waves` reports the collision with the first story on `intrinsics.rs` and `global_object.rs`. Add the edge or anchor on `BigInt`.

8. **note** — `using-declarations-run`, Change bullet 2, `resolve.rs`. It changes `function_body`. Slice 19's `function-declaration-named-like-a-destructured-parameter` fixes `function_body` (line 2494). Neither names the other. Slice 19's `a-script-of-millions…` also writes `resolve.rs` and `syntax/src/ast.rs`, which the parser story edits in `DeclKind` after `Const`. Each side names the other function and one anchor.

9. **note** — tail rule, `using-declarations-run` and `await-using-declarations-run`. Slice 17's unit has `tail.rs` with `Compiler::tail_blocker_raise`, `tail_blocker_lower` and `Task::TailBlocker(bool)` (cited, `swell-impl-tailcalls`). The slice-15 stories say "the unit finds the name"; name them. The using lowering is a `Control::Finally` entry, so `is_tail_return` is already false there. Golden sources `using-block.js` and `using-for-of.js` must hold no `return f()`, or the golden depends on merge order. `mod using;` goes after the last `mod` line in the story; the list is alphabetical. Slice 17's `mod tail;` is not adjacent.

10. **note** — waves (point 3). `aep plan artifact waves` covers the whole store (54 waves, 18,757 collision lines) and does not match the text:
    - Orders 1 and 2 are split: `iterator-constructor` is wave 3, parser 7, core 8; lazy, consumers and concat 4; `async-disposable-stack` 10; `disposable-stack` 11; `using-declarations-run` 15; `await-using-declarations-run` 16; close 54. The text says the six stories of order 2 are built together; the tool puts the two stack stories in different waves because of their shared files.
    - Shared files and `depends_on` order each story correctly: lazy, consumers and concat share a wave, the stack stories come after the core, and `await-using-declarations-run` comes after `using-declarations-run`.
    - Nothing in it counts slices 13, 14 and 16.

Checked and right:
- Every `depends_on` edge is in place for the readers I traced: seam to three helper stories, core to stacks and runs, parser and core to `using-declarations-run`, `using-declarations-run` to `await-using-declarations-run`, ten stories plus slice-12 close to the close. The slice 13 and 14 close edges are the coordinator's.
- Surfaces: 11 stories placed, 0 unplaced (cited in bodies; new files marked inferred). The three seam files are written by one story each.
- Slice-17 compiler hunks (`TailCall` after `CallEvalSpread`, `Return`/`try_statement`, `Task` before `Handler`) are far from the slice-15 hunks after `AsyncIteratorClosed`, `Entry::Iterator` and the end of `Task`.

Open questions: the report lists none. No view on the epic's open item about features.


## The read of the revision

Read by the coordinating session on 2026-11-29, on the revision of the plan branch. Verdict:
the eleven stories are taken as revised. The three stories of order 1 start at once; the six
of order 2 start when the story each depends on is on the wave branch; the story of `await
using` follows the story of `using`; the close is last.

- The blocking findings are settled in the story text. The first story of the `Iterator`
  helpers defines the seam with signatures (the three `run_*_builtin` functions,
  `Agent::make_iterator_helper(kind)`, `step`, `close` and `trace` with their visibility
  and the rooting rule), so a helper story of order 2 writes its own file only. The core
  of the disposal defines the enum `ResourceMethod` and `Agent::call_resource_method`
  with no new variant of the slots; the two stack stories and the story of `using` call
  it, and one helper per stack method lives in `ops/disposal.rs`. The story of `await
  using` puts a handler over the `Await` of the disposal, as `for await` does, and a test
  holds the throw there. The story of `using` names every site that handles the entry of
  the resources, the bytes it credits, and the statement-level bracket. The 11 cases that
  need the methods of two stories are on no story list: `close-later.tsv` holds them and
  the close checks them. `SuppressedError`'s constructor joins the arm of
  `AggregateError`'s in `run_builtin`. The close's sixth check is a `grep` that can print
  0, and the story of the syntax reads the message field of its 61 negative cases, so a
  parser without the early errors fails it.
- Decided by the decomposition and read here: the hold of `using` and `await using` is
  added by the story of the syntax and removed by the two run stories; after both the
  parser's list of holds is empty as on the base.
- Checked on the revision: `aep plan artifact validate` prints `valid`; `lists.sh` prints
  `slice 1094 lists 1094 incoming 0` over the base run and `slice 1093 lists 1093
  incoming 0` over the run after the close of slice 12 (1,082 cases on the ten story
  lists, 11 joint cases, 1 case the close of slice 12 took).
- Edges the coordinating session records on the wave branch: none now. The close of the
  slice gets its edges to the closes of slices 13 and 14 when their plans are on the
  branch (the closes write the same files).
- For the join: ruling 11 on the shared lists of the library, the generated fixtures are
  regenerated at each merge, the groups of each part of `run_builtin` are counted again;
  the tail-call blocker of slice 17 and the scopes of `using` get one test on the join
  when both are on the branch; the story of the parameters of slice 19 did not edit
  `resolve.rs`, so the hunk of the story of `using` there meets no other.

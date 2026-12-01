# The wave plan

Accepted stories are implemented in waves. A wave is the stories that
`aep plan artifact waves --kind story --status active` puts at one depth of the `depends_on`
edges, with no two of them on one file. Each wave has a record beside this file
(`wave-<n>.md`): what landed, what went wrong, the gate's lines, where each finding went.

## How a wave runs

1. The wave branch `wave/<n>-<name>` is cut from `main`. Each story gets a managed worktree
   and a branch `impl/<story>` from the same commit, and a brief file that starts from
   `unit-invariants.md`.
2. One implementor per story, on Opus, the failing test first. It leaves its changes in its
   worktree and reports in the six-line form.
3. The coordinator runs each unit's own gate again in the unit's tree, reads the diff against
   the story, commits on the unit's branch and merges it into the wave branch. A finding the
   unit introduced goes back to the unit (resumed with its context); a pre-existing one becomes
   a draft in the store.
4. On the wave branch, after the last unit: the coordinator writes what is its own (the root
   `Taskfile.yml` entries, `Cargo.lock`, the gate's numbers in `AGENTS.md` and `README.md`),
   runs `slot task check` once, and writes the wave record.
5. The wave branch is merged into `main`, the stories get their evidence and move to
   `implemented`, and the session that decides for the operator gets a status.

## The plan on 2026-11-21

`epic:foundation`, seven stories, accepted after two rounds of the plan critics
(`review-result:foundation-*-round-1`, `-round-2`).

| wave | stories |
|---|---|
| 1 | `workspace-and-gate`, `test262-fetch`, `unicode-data-pin`, `spec-gate`, `host-requirements-gate` |
| 2 | `test262-counting-runner` |
| 3 | `test262-expected-and-sections` |

`host-requirements-gate` starts once `docs/design/host-interface.md` and the markers that name
its requirements are on the wave branch; the other four of wave 1 do not wait for it.

After wave 3 the gate prints the design's counts against a runner that passes nothing:
`test262 total 53801 8982 7 44812 0 44812 0` (measured by the decomposition with `awk` on the
pinned checkout; the runner has to print the same).


All three waves are delivered ([wave 1](wave-1.md), [wave 2](wave-2.md), [wave 3](wave-3.md)); wave 2 also took
`host-requirements-pending`, added on 2026-11-21.

## Slice 1, accepted on 2026-11-21

`epic:slice-01-harness`, ten stories, accepted after two rounds of the plan critics
(`review-result:slice-01-*-round-1`, `-round-2`; eleven findings, all fixed). Slice 1 is done
when its 31 test262 cases (62 runs) pass and no host requirement is pending for slice 1 (68
today).

| wave | stories | closes |
|---|---|---|
| 1 | `num-and-unicode-early-parts` | the early parts of `swell-num` and `swell-unicode` |
| 2 | `syntax-es5-and-strict`, `heap-values-and-host-surface` | the ES5 grammar with strict mode; 17 requirements |
| 3 | `bytecode-compiler`, `object-model-and-realms` | 10 requirements (`HOST-161` added in wave 3) |
| 4 | `interpreter-and-script-entry-points`, `harness-builtins` | 28 requirements; a script runs |
| 5 | `host-interface-hardening`, `test262-run-path` (planned in wave 6, moved here) | 15 requirements (`HOST-160` added in wave 2); none pending for slice 1; the 31 cases pass |
| 6 | `ess-conformance-target`, and the change of `spec/` it asked for | 14 of the model's 58 scenarios pass on the engine (planned: 13 of 61) |

The first wave of slice 1 runs beside wave 3 of the foundation: the two stories write
different files. `Cargo.lock` in a wave of several units: each unit regenerates it in its own
tree, and the coordinator regenerates it on the wave branch after the merges.

Delivered: [wave 1](slice-01-wave-1.md), [wave 2](slice-01-wave-2.md), [wave 3](slice-01-wave-3.md), [wave 4](slice-01-wave-4.md), [wave 5](slice-01-wave-5.md), [wave 6](slice-01-wave-6.md). Slice 1 is
delivered: 70 of 164 host requirements have a test, none is pending for slice 1, the gate
counts 3,969 test262 cases as passed, the 31 of slice 1 among them, and 14 of the model's 58
scenarios pass on the engine.

What works after which wave: after wave 4 the engine evaluates a script through
`evaluate_script` under step and memory budgets; after wave 5 `slot task check` prints the 31
cases of slice 1 as passed; after wave 6 it runs the model's scenarios against the engine.
The other slice epics are drafts and are decomposed when their turn comes.

## Slice 2, `language-core`

`epic:slice-02-language-core`: the rest of the ES5-level language (`eval`, `with`, `arguments`,
labels, automatic semicolon insertion) and the global `Function`. Decomposed on 2026-11-21
into six stories (accepted, `active`), read by the four plan critics in two rounds (`review-result:slice-02-*`: 13
findings, all applied). Measured on `main` before the slice
(`test262-slice 02 5245 9173 0 0 5245 2125 3120 0`): 2,125 of its 5,245 cases pass. The first
cause of the 3,120 failing cases, by a throwaway copy of the runner that prints one line per
run: automatic semicolon insertion 411, `\u` escapes 352, `eval` 305, `Number` 201, `let` and
`const` 295, `Boolean` 164, `arguments` 128, `with` 115, labels 86, and smaller groups. About
1,000 cases need syntax or builtins of a later slice and move by rule lines in wave 4; about
4,270 stay. The slice is done when every run of what stays passes.

| wave | stories | closes |
|---|---|---|
| 1 | `test262-run-causes`, `syntax-language-core`, `number-boolean-and-global-functions-early` | one line per run with its cause, and `$262.evalScript`; the grammar of slice 2 (semicolon insertion, labels, `??`, `?.`, logical assignment, plain methods and shorthand properties); `Number`, `Boolean`, `isNaN`, `isFinite` |
| 2 | `with-arguments-and-dynamic-names` | `with` and the `arguments` object; names looked up at run time where the design says |
| 3 | `eval-and-function-constructor` | `eval` and `Function` through one entry, the two hooks, the count of refusals; 10 requirements |
| 4 | `slice-02-conformance-close` | the cases that need a later slice move, each with its evidence in a list the gate checks; every run of the slice passes |

**Delivered**, 2026-11-21: [wave 1](slice-02-wave-1.md), [wave 2](slice-02-wave-2.md),
[wave 3](slice-02-wave-3.md), [wave 4](slice-02-wave-4.md), and between waves 2 and 3
[the run loop's frame](slice-02-run-loop-frame.md). All 4,259 cases of slice 2 pass in all 7,543
runs; 1,008 cases moved to the slices they need, each with evidence the gate checks; 80 of
164 host requirements have a test and none is pending for slices 1 and 2; the gate counts
7,742 cases as passed, and 46,493 of the 85,556 runs meet a refusal.

`Array.prototype.toString` was decided at the boundary of wave 3 by the deciding session:
slice 2 took it early and complete (11 cases failed on it, one of them of slice 2).

In wave 1 the three stories share no file but `conformance/test262/expected.txt`, which the
coordinator regenerates on the wave branch after the merges. The design changes the stories
wait for are in the design since wave 6 of slice 1 (`20c1f35`): the parts taken before their
slice, `Function` in slice 2, name resolution under `with` and direct `eval`, the omission
rule, `HOST-162` to `HOST-164`.

## Slice 3, `builtins-core`

`epic:slice-03-builtins-core`: `Object`, `Function`, `Array`, `String`, `Error`, `JSON`,
`globalThis` and the URI functions, and the object model of decision 4 (an index map above a
small size, dense elements of arrays). Decomposed on 2026-11-21 into thirteen stories
(accepted, `active`), read by the four plan critics in two rounds
(`review-result:slice-03-*`: 21 findings in round 1, 3 in round 2, all applied). Measured on
`main` after slice 2 (`test262-slice 03 7635 15074 0 0 7635 2762 4873 0`): 2,762 of its 7,635
cases pass. The 4,873 failing cases are on lists the stories read, under
[`slice-03/`](slice-03/): 4,050 on the ten lists of the builtin stories
(`story-<key>.cases.txt`), 203 that need the builtin of two stories (`cross-story.tsv`), 620
that are estimated to need a later slice (`move-estimate.tsv`).

| wave | stories | closes |
|---|---|---|
| 1 | `builtin-group-modules`, `property-index-and-dense-elements` | one file per group of builtins, and the operations two stories of wave 2 need, each with its tests; the object model, so that a lookup's time does not grow with the object |
| 2 | `object-integrity-and-prototype-methods`, `object-enumeration-and-copy-methods`, `function-apply-and-source-text`, `global-this-uri-functions-and-is-error`, `json-parse-and-raw-json`, `array-iteration-methods`, `array-search-and-copy-methods`, `array-mutation-and-sort-methods`, `string-access-and-search-methods`, `string-transform-and-compare-methods` | the builtins, ten units side by side, each writing its group file and its tests |
| 3 | `slice-03-conformance-close` | the cases that need a later slice move with their evidence; four requirement lines and four `omit` lines; every run of the slice passes |

**Delivered**, 2026-11-22: [wave 1](slice-03-wave-1.md), [wave 2](slice-03-wave-2.md),
[wave 3](slice-03-wave-3.md), and beside them the units on the gate and the documentation
site with the three gate runs of the branch ([the gate and the site](slice-03-gate-and-site.md)).
7,010 of the slice's 7,011 cases pass; row 3 of the table was the plan, and the design,
section 12, states the one case that does not pass and why the slice is delivered with it.

`aep plan artifact waves` prints four waves for this set: it puts the two stories of wave 1
one after the other because both record `crates/swell/src/object/mod.rs`. They run side by
side by decision: each story names its lines of that file. The ten stories of wave 2 share
mark lines in four files (`ops/objects.rs`, `ops/testing.rs`, `object/mod.rs`,
`builtins/string/mod.rs`); each story says which, and the recorded scope leaves them out.

Before wave 1, `story:gate-test-steps-within-budget`: the gate's test steps took 284 s on
`29f674c` (`test` 84 s, `test-collect` 110 s, `test262` 90 s) against a budget of 120 s set on
2026-11-21. A unit of slice 3 runs the tests of the code it touched and not the gate.

The design changes wave 2 waits for are in the design (`8d5828d`): a String method that needs
the tables of slice 5 refuses a code unit outside ASCII with a counted refusal (`HOST-165`),
and a function's source text lives as long as the function and is charged to the memory
budget.

Decided by the deciding session on 2026-11-21: the seven directories of builtins that need
iterators or the normalization tables (`Array/from`, `Object/fromEntries`, `Object/groupBy`,
`Array/prototype/keys`, `values`, `entries`, `String/prototype/normalize`; 79 cases) move
whole to slices 6 and 5 at the close, the 9 included that pass today on the `TypeError` of the
missing method. Each of the 9 has its own line of evidence that says it passed at the move,
`expected.txt` keeps them as passing, and `test262-moves-check` is not loosened for it.

## The order after slice 3

The consumer of swell is the browser surf. A rule of the organization of 2026-11-21 ("Goal
first") orders the waves by the consumer's first gap. surf's first use of a script engine,
named by the deciding session: the testharness.js tests of its HTML parser (101 files of
web-platform-tests at the commit surf pins; none runs today).

Measured on 2026-11-21 with the parser of `main` (`6a43e18`): `resources/testharness.js`,
`resources/testharnessreport.js`, `html/syntax/parsing/html5lib_url.html` and the three
scripts it loads. Each script was parsed, the first refused construct rewritten into text
slice 2 accepts, and parsed again until it was accepted, so every refused construct is
counted and not only the first.

| slice | refused constructs | what |
|---|---|---|
| 6 | 191 | `const` 75, arrow functions 41, `let` 23, template literals 22, `for`-`of` 12, default parameters 9, destructuring 6, rest parameters 2, spread 1 |
| 5 | 12 | regular expression literals (parsed; evaluating one is refused) |
| 10 | 3 | one async function and two `await`, all in `testharness.js` |
| 7, 8, 11 to 19 | 0 | |

`testharnessreport.js` and two of the three loaded scripts are accepted as they are. Builtins
the scripts name that swell lacks after slice 3, by a count of identifiers (an estimate:
references, not calls): `Promise` 13 (slice 10), `Math` and `Date` 8 (slice 4), `Map` and
`Set` 4 (slice 9), `RegExp` 2 (slice 5); no `Symbol`, typed array, `WeakMap`, `Proxy` or
`Reflect`.

The order that follows: **6, 5, 7, 10, 4, 9**, then the design's order for the rest. Slice 7
has no use of its own in these scripts and comes before 10 because async functions need its
suspended frames (the design, section 12). The design's slice table and its counts do not
change; only the order of delivery does, and it is decided again at each boundary.

How surf takes swell, as the deciding session said on 2026-11-22: as a git dependency on a
release tag (surf's `epic:scripts-in-a-page`, a draft there). Seven requirements surf needs
from the host interface come as a list when that epic is accepted; until then nothing of the
host interface is ordered by surf.

Not measured: the inline and linked scripts of the 101 test files themselves (the listing of
the repository at that commit was cut off at 61,341 entries), and which paths of the harness
run. Objects of the DOM and of the host are surf's side.

## Slice 6, `bindings-and-iteration`

**Delivered on 2026-11-23.** In the second batch ([the record](second-batch.md), 2026-11-22):
template literals, `let` and `const`, arrow functions, default and rest parameters and object
destructuring, the first five of its stories, with the stories on resource accounting and on
the host interface that the first consumer asked for; 1,364 of the slice's 4,436 cases passed
then (`test262-slice 06 4436 8413 0 0 4436 1364 3072 0`, release `0.4.0`). In wave 2
([the record](slice-06-wave-2.md), 2026-11-22 and 23): `Symbol`, computed names and object
spread, the iterator protocol, block function declarations, `for`-`of`, `Array.from`, array
destructuring and spread, tagged templates, and the close. Every case the slice counts
passes in every run (`test262-slice 06 3898 7351 0 0 3898 3898 0 0`). The close moved 143
cases to later slices with evidence, and it added the order of delivery to the block of the
design (`story:a-case-counts-in-the-slice-delivered-last`): a case is counted in the slice
delivered last among the slices it needs, so 402 cases that need slice 4 or 5 beside a part
of slice 6 are counted there.

**The order after slice 6**: 5, 7, 10, 4, 9, unchanged. Measured on 2026-11-22 by the
acceptance of `story:array-destructuring-and-spread`: the consumer's two scripts parse with
no refusal of slice 6; the regular expression literals of slice 5 (12) and one `async`
function with two `await` of slice 10 remain.

`epic:slice-06-bindings-and-iteration`, next after slice 3 by the order above. Decomposed on
2026-11-22 into fifteen stories in two parts (accepted, `active`), each part read once by the
four plan critics (`review-result:slice-06-*`: 15 findings on the first five stories, 13 on
the other ten, all applied; a story without a blocker finding is accepted after one
revision). Measured on `main` (`6a43e18`): 4,204 cases and 7,952 runs, 94 cases pass. The
lists the stories read are under [`slice-06/`](slice-06/); about 657 cases need a later
slice and move at the close (`move-estimate.tsv`).

| order | stories | starts after | lifts of the consumer's 191 constructs |
|---|---|---|---|
| 1 | `let-const-and-block-scopes`, `template-literals` (side by side, seven shared files) | `function-apply-and-source-text` of slice 3, which writes the same parser and compiler files | `const` 75, `let` 23; template literals 22 |
| 2 | `arrow-functions` | 1 | arrow functions 41 |
| 3 | `default-and-rest-parameters` | 2 | default parameters 9, rest 2 |
| 4 | `object-destructuring` | 3 | 3 of the 6 patterns |
| 5 | `computed-names-and-object-spread` | 4 | none |
| 6 | `block-function-declarations`, `symbol-constructor-and-well-known-symbols` | 5; the Symbol story also after slice 3's close | none |
| 7 | `iterator-protocol-and-array-string-iterators` | the Symbol story | none |
| 8 | `for-of-statement`, `symbol-values-in-core-builtins` | 7 and `block-function-declarations` | `for`-`of` 10 of 12 |
| 9 | `array-destructuring-and-spread`, `array-from-and-object-from-entries` | 8 | the last 2 `for`-`of` heads, array patterns 3, spread 1: both scripts parse with no refusal of slice 6 |
| 10 | `tagged-templates` | 9 | none |
| 11 | `slice-06-conformance-close` | 10 and slice 3's close | none |

The chain is long because the stories write the same files of the parser and the compiler;
each edge says which. The design text they build on is in decisions 3 and 4 (`0458ebd`,
`aec8a36`).

## Slice 5, `regexp`

`epic:slice-05-regexp`, next after slice 6 by the order above. Decomposed on 2026-11-23 into
fifteen stories (accepted, `active`), read by the four plan critics in two parts
(`review-result:slice-05-*`: 9 findings on the first six stories, none a blocker; 16 on the
other nine, 6 of them blockers, all applied, and the six stories with a blocker read a second
time). Measured on release `0.5.0`: 2,724 cases and 5,441 runs, 52 cases pass
(`test262-slice 05 2724 5441 0 0 2724 52 2672 0`). The lists the stories read are under
[`slice-05/`](slice-05/): the scan of the failing cases by what they need, the case list of
eleven stories, the table of the consumer's twelve regular expressions, and the two lists of
the close. The design text they build on is in decisions 2, 5, 7 and 8 and in section 12
(`eacc828` and its second part): how `swell-regexp` charges its work, one step of the matcher,
where a RegExp object keeps its program, a literal compiled at each evaluation, no recursion
in the pattern parser and compiler, the counted refusals of `RegExp` (`HOST-191`), the order
`localeCompare` gives outside ASCII, and a case that comes into a slice delivered before the
slice of its directory.

| order | stories | what it brings | lifts of the consumer's 12 regular expressions |
|---|---|---|---|
| 1 | `regexp-crate-and-pattern-parser`, `string-replace-replace-all-and-split`, `unicode-gen-table-list-and-source-digests` | the crate `swell-regexp` with the pattern parser; `replace`, `replaceAll` and `split` for a String pattern; the generator's table list | none; the 8 `split` calls with a String |
| 2 | `regexp-compiler-and-backtracking-matcher`, `regexp-literal-early-errors`, `case-mapping-tables-and-string-case-methods` | the matcher under budgets; a literal checked at parse time (`HOST-142`); the case methods outside ASCII | all 12 pass the early errors |
| 3 | `regexp-objects-exec-and-literals`, `normalization-tables-normalize-and-locale-compare` | `RegExp`, `exec`, `test`, the literal evaluated (`HOST-143`, `HOST-191`); `normalize` and `localeCompare` | all 12 evaluate; the `test` call and both `new RegExp` calls answer |
| 4 | `regexp-symbol-methods-and-string-match-search`, `regexp-property-escapes-and-property-tables` | `Symbol.match`, `replace`, `search`, `split` and the String methods with a RegExp; `\p{...}` | the other 11 calls: the harness's regular expressions all run |
| 5 | `identifiers-and-group-names-outside-ascii`, `regexp-match-all-and-escape` | `ID_Start` and `ID_Continue` in identifiers and group names; `matchAll`, `RegExp.escape` | none |
| 6 | `regexp-case-insensitive-matching-and-modifiers` | the flag `i` and modifiers | none |
| 7 | `regexp-v-flag-class-sets-and-properties-of-strings` | the flag `v` | none |
| 8 | `slice-05-conformance-close` | 18 cases moved to later slices, 18 Annex B grammar cases taken into slice 5 | none |

Ahead of them, by the organization's rule that a test step over its budget is fixed before the
next feature: `story:gate-test-steps-cost-half` (the gate's test steps cost about 300 CPU
seconds and passed their 120 s of wall time in one of five runs on 2026-11-23).

**Delivered so far.** [Wave 1](slice-05-wave-1.md), 2026-11-23, release `0.6.0`: the orders 1
to 3 of the table, `story:gate-test-steps-cost-half` (about 270 CPU seconds; the 150 of its
goal are not met, and the floor is stated in the story), and two stories the plan did not
have, `story:matcher-work-bounded-by-its-steps` and
`story:pattern-parser-work-linear-in-its-pattern`: 1,327 of the 2,724 cases of the slice pass
(`test262-slice 05 2724 5441 0 0 2724 1327 1397 0`). [Wave 2](slice-05-wave-2.md), release
`0.7.0`: `regexp-symbol-methods-and-string-match-search` of order 4, with which all twelve
regular expressions of the consumer answer and 1,667 cases pass. [Wave 3](slice-05-wave-3.md),
release `0.8.0`: `regexp-match-all-and-escape`, `regexp-property-escapes-and-property-tables`,
`regexp-case-insensitive-matching-and-modifiers` and
`identifiers-and-group-names-outside-ascii`, with which 2,523 cases pass
(`test262-slice 05 2724 5441 0 0 2724 2523 201 0`). After it, on the branch of the first wave
of slice 10, 2026-11-24: `regexp-v-flag-class-sets-and-properties-of-strings`, with which
2,706 cases pass, and `slice-05-conformance-close`: 18 cases move to slices 4, 8 and 9 (14, 2
and 2) and 18 cases of the pattern grammar of Annex B.1.2 come in from slice 18. Slice 5 is
delivered: `test262-slice 05 2724 5441 0 0 2724 2724 0 0`.

## Slice 7, `generators`

`epic:slice-07-generators`, next after slice 5 by the order above, and planned while the last
stories of slice 5 were built: slice 10 holds the consumer's next gap (one `async` function
with two `await`) and builds on the suspended frame of this slice's second story. Decomposed
on 2026-11-23 into six stories, read by the four plan critics in two rounds
(`review-result:slice-07-round-1-*`: 15 findings with 2 blockers on a first draft of one story,
which was then cut in two; `review-result:slice-07-round-2-*`: 17 findings with 3 blockers on
the six stories, 16 applied) and by two of them a third time for the three stories that had a
blocker (`review-result:slice-07-round-3-*`: 2 findings, both applied). Measured on the code of
release `0.7.0` with `matchAll`: 1,491 cases and 2,841 runs, 6 cases pass
(`test262-slice 07 1491 2841 0 0 1491 6 1485 0`). The lists the stories read are under
[`slice-07/`](slice-07/): the scan of the 1,485 failing cases by what they need, the case list
of five stories and the two lists of the close. The design text they build on is the group of
paragraphs "Suspended frames" in decision 3 with the matching sentences of decision 4
(`eb1164e`): what of a frame moves, who holds and traces it, its charge and its credit,
`frame_depth`, steps and terminations across entries, the result of a frame and re-entry.

| order | stories | what it brings | cases of its list |
|---|---|---|---|
| 1 | `generator-syntax-and-early-errors` | `function*` and `yield` parse with their early errors; a script with a generator and no early error still ends on the counted refusal of slice 7 | 114 |
| 2 | `generator-functions-and-suspended-frames` | generators run: the frame moves, boxed, into the generator object and back; `next`, `return`, `throw`; `HOST-73` | 978 |
| 3 | `generator-function-constructor`, `yield-star-delegation` | `GeneratorFunction` from source text through the host's hook; `yield*` in the loop of the delegating frame | 21 and 49 |
| 4 | `generator-methods-in-object-literals` | generator methods of object literals and their early errors | 281 |
| 5 | `slice-07-conformance-close` | 40 cases that need `class` or `super` moved to slice 8; the 2 cases that need both `yield*` and methods; passing cases of later slices taken in by rule lines | 42 |

A decomposition of slice 10 can start when order 2 is merged. The close runs after
`slice-05-conformance-close`: both write section 12 of the design, `moves.tsv`,
`later-parts.tsv` and `expected.txt`.

**Delivered so far.** The orders 1 to 3, built on the wave branch of slice 5 ([its wave 3](slice-05-wave-3.md), release `0.8.0`): generator
syntax, generators on suspended frames, `%GeneratorFunction%` and `yield*`; 1,168 of the
1,491 cases pass (`test262-slice 07 1491 2841 0 0 1491 1168 323 0`). One case of the list of
order 1, `expressions/object/prop-def-invalid-star-prefix.js`, ends on the refusal of a
generator method and went to the list of order 4 (281 cases). After it, on the branch of the
first wave of slice 10, 2026-11-24: order 4, `generator-methods-in-object-literals`, with which
1,451 cases pass, and `slice-07-conformance-close`: the 40 cases that need `class` (36) or
`super` (4) move to slice 8, and 21 cases come in, 2 from slice 18 and 19 from slice 19. The
close was made on a base that holds code of slice 10, so a case of a later slice comes in only
when every failed run of it at the start of the slice ends on a part of slice 7, no `feature`
or `flag` line names a later slice for it and it uses no part of a later slice; 661 other cases
that pass now stay in their slice. Slice 7 is delivered:
`test262-slice 07 1472 2801 0 0 1472 1472 0 0`.

## Slice 10, `promises-and-async`

`epic:slice-10-promises-and-async`, next after slice 7 by the order above, and planned on
the day generators ran: the suspended frame it builds on is the second story of slice 7, and
the first consumer's next gap is here, one `async` function with two `await` on promises
of the host (`fetch_json` of its test harness), in an embedder that drains the queue
after each script. Decomposed on 2026-11-23 into seventeen stories. The four of the first
wave were read by the four plan critics (`review-result:slice-10-round-1-*`: 13 findings,
none a blocker, all applied) and are accepted; the other thirteen were read in two sets
(`review-result:slice-10-later-{a,b}-*`: 69 findings, one blocker) and revised on the design
text of `3648bf6`, read again (`review-result:slice-10-later-r2-*`: three warnings, applied) and accepted. Measured on the last full run before
generators ran: 3,879 cases and 7,499 runs, 13 cases pass (`test262-slice 10 3879 7499 0 0
3879 13 3866 0`); 2,748 of its cases carry the flag `async`, and none of those passes before
the runner drains the queue. The lists the stories read are under [`slice-10/`](slice-10/):
the scans of the failing cases by what they need, a case list per story, two guard lists of
passing cases, the lists of the close, and two scripts for a unit (`part.sh` copies a story's
cases into a part of the checkout for a run of the runner, `check.sh` checks the run's lines
against the base). The design text they build on is in decisions 3, 4 and 9 and in the host
interface (`1479d2f`, `90ccbf5`): the checkpoint as one outermost entry under one step budget,
what is charged for a queued job, the realm of a host microtask, the activation of an `async`
function as the holder of its suspended frame, `await` through the host's job-callback hooks,
terminations, and nine requirements (`HOST-192` to `HOST-200`), four of them asked for by the
first embedder: what `last_entry_steps()` reads after a checkpoint, where the interrupt ends
one, what stays queued, and a call that empties the queue. The later waves build on `3648bf6`:
async generators on suspended frames, a built-in async function, the Async-from-Sync Iterator,
the kind `ErrorKind::AggregateError` and the thirteenth well-known symbol, with eight more
requirements (`HOST-201` to `HOST-208`), each moved by one story.

| order | stories | what it brings |
|---|---|---|
| 1 | `job-queue-and-microtask-checkpoint`, `async-function-syntax-and-early-errors` | the queue, the checkpoint and its bound, host microtasks, the runner's handling of `async` cases; `async` and `await` parsed with their early errors, the refusal held behind them |
| 2 | `promise-constructor-then-and-jobs` | `Promise`, its resolving functions, `then`, `catch`, the reaction jobs |
| 3 | `async-functions-and-await` | `async` functions run on a suspended frame; with it the consumer's function runs to its end |
| 4 | `promise-rejection-tracker-and-promise-reads`, `async-methods-in-object-literals`, `async-function-constructor`, `for-await-and-async-from-sync-iterator`, `async-generator-syntax-and-early-errors` | the rejection tracker and the reads of a promise; async methods (needs the generator methods of slice 7); the `AsyncFunction` constructor (needs the `GeneratorFunction` constructor); `for await`; async generator syntax |
| 5 | `promise-statics-finally-and-aggregate-error`, `ess-target-checkpoint-and-promise-hooks` | the statics and `finally` (after the tracker: `HOST-201` reads `promise_state`); the executable specification's target for the checkpoint |
| 6 | `async-generators-and-their-request-queue` | async generators (needs `yield*` of slice 7 and the statics) |
| 7 | `yield-star-in-async-generators`, `async-generator-methods-in-object-literals`, `async-generator-function-constructor`, `array-from-async` | `yield*` in an async generator; its methods and constructor; `Array.fromAsync` |
| 8 | `slice-10-conformance-close` | 141 cases moved to later slices, 21 taken in; after `slice-07-conformance-close` |

**Delivered.** On the branch of the first wave of slice 10, by 2026-11-24: the orders 1 to 4 (the last of order 4 was `for await` with the Async-from-Sync Iterator), and order 5, the statics of `Promise` with `finally` and `AggregateError` and the target of the executable specification (18 of the model's 60 scenarios pass on the engine, 14 of 58 before); and of order 6 async generators with their request queue, the constructor of async generator functions, async generator methods of object literals, `yield*` in async generators and `Array.fromAsync`; and the close, with 141 cases that need a later slice moved to slices 8, 9, 12 and 13 with evidence and 21 cases taken in from slices 18 and 19. Slice 10 is delivered: all 3,759 cases pass in all 7,258 runs (`test262-slice 10 3759 7258 0 0 3759 3759 0 0`). The record of the wave is [slice-10-wave-1.md](slice-10-wave-1.md), and release `0.9.0` holds it.

## Slice 4, `numbers-and-dates`

`epic:slice-04-numbers-and-dates`, accepted on 2026-11-24 in seventeen stories after three
readings by the plan critics (`review-result:slice-04-round-3-*`). The case list and the guard
list of each story are in `docs/plan/slice-04/`. The order follows the stories' edges; stories
of one order can be built at the same time, and each names the hunks of the files it shares.

| order | stories | what it brings |
|---|---|---|
| 1 | `math-constants-and-exact-functions`, `date-object-clock-and-time-value`, `swell-num-calendar-and-local-time`, `number-format`, `swell-num-math-double-double` | the constants and exact functions of `Math`; `Date` with the host's clock and the time value (with the first, the browser's seven `Math` calls and two `Date.now()` reads); calendar and local time in `swell-num`; `toFixed`, `toExponential`, `toPrecision`, `toLocaleString`; double-double arithmetic with `hypot` |
| 2 | `date-object-constructor-now-utc-and-getters`, `swell-num-date-text`, `math-sum-precise`, `number-functions`, `swell-num-math-exp-and-log`, `swell-num-math-trigonometry` | the `Date` constructor, `Date.UTC` and the getters; date text in `swell-num`; `Math.sumPrecise`; `parseInt`, `parseFloat` and the predicates of `Number`; the exponential, logarithm and trigonometric functions in `swell-num` |
| 3 | `date-setters`, `math-functions` | the 14 setters of `Date`; the 22 functions of `Math` |
| 4 | `date-text-formats`, `exponentiation-operator`, `math-random` | the text methods of `Date` and `Date.parse`; `**` and `**=`; `Math.random` |
| 5 | `slice-04-conformance-close` | the close of the slice |

On the wave's branch before the first story: 261 of the 1,612 cases pass
(`test262-slice 04 1612 3184 0 0 1612 261 1351 0`), and 14 host requirements are pending for
the slice.

## What later slices take over

Findings of delivered waves that belong to a slice not yet decomposed. The decomposition of
that slice reads its entries first.

- Slice 2: measure how many cases per slice include `propertyHelper.js`, and send the counts
  with a recommendation to the session that decides for the operator.
- Slice 4: `MakeDay` in `crates/num/src/date.rs` answers NaN for a balanced year above 2^53 in
  magnitude without deciding whether a Number falls on the day
  ([slice 1, wave 1](slice-01-wave-1.md)).
- Slice 5: the text of UTS #51 for 17.0 was not read, and the generated tables need the notice
  the Unicode licence asks for.
- The gate, any wave: a planted-defect script under `tests/gate/` for `unicode-tables-check`;
  a check of the ECMA-262 pin; the sort order of `conformance/host/requirements.txt`; planted
  scripts for `not a checkout` and `not a slice number`.
- The next change to `spec/`: the seed of the scenarios. The pinned secret scanner with its
  default rules reports the present value of `hash_key` (the bytes 0 to 15, in base64) and
  not a seed of 16 zero bytes, probed by the session that decides for the operator on
  2026-11-21; the gates run the scanner with their own configuration, so a staged file and a
  bot commit are the test. If it holds, change the seed in all scenario files in one wave
  and tell that session, which then removes the ten exceptions.
- The next change to `spec/`: where `spec/domains/host.yaml` (the notes at `ParseScript` and
  `EvaluateScript`) and `docs/design/host-interface-model.md` call the refused synthesis of
  `parsed` (`ESS-SYNTH-003`, `ESS-SYNTH-004`) "an ESS limit", write "a defect of ESS, issue 801
  of beyond10x/ess": ruled a defect and filed by the session that decides for the operator on
  2026-11-21 (an owner-link guard beside an owner-existence guard is not witnessed). Check
  that `host-requirements-check` still accepts the marker text. When ESS fixes it, the
  synthesized scenarios return and the authored ones that replace them are reviewed.
  `ESS-COMMAND-004` (a command reads one related row) is a documented limit and stays.
- Done in wave 6 of slice 1: the two markers that named `HOST-71` name `HOST-157`, and the
  marker table of `docs/design/host-interface-model.md` is regenerated.
- Slices 2, 9 and 11: a requirement for a stale or foreign handle returned by the host at the
  return sites of that slice (`host_get_code_for_eval`; an override's result;
  `host_get_import_meta_properties`; the other hooks whose answer holds a handle). The rule is
  decision 6 of `docs/design/host-interface.md`; `HOST-160` holds it for slice 1 only.
- Each slice: the slice number in a refusal message of `swell-syntax` is the reading of the unit
  that wrote it ([slice 1, wave 2](slice-01-wave-2.md)); check it against the design when the
  slice is decomposed.
- The gate, any wave: `host-requirements-check` builds every test of the workspace before the
  `build` step, and each older planted script of the task builds the list again.
- Slice 3: `Error.isError` (not written with the Error constructors of slice 1, wave 3).
- Slice 3: a way for a host function to create a realm. The runner's `$262.createRealm` makes
  its realms before the case runs and runs the case again when they do not suffice
  (`crates/test262/src/host.rs`, [slice 1, wave 5](slice-01-wave-5.md)); the cross-realm cases
  of the builtins start in slice 3. A design change before the code.
- Slice 2, at its decomposition: the 23 `propertyhelper-*` cases of `test/harness` move from
  slice 3 to slice 2 with the global `Function` (`AGENTS.md`, "How the work is run").
- Slice 4: the operator `**` (the parser refuses it today; it needs the deterministic `pow`).
- The next change of the host interface design: the data of a host function can be written
  (`new_host_function`) and not read back. `Cx::host_data` reads host objects only, and
  `HOST-108` covers only those. The runner found it ([slice 2, wave 1](slice-02-wave-1.md)):
  with the realm index as the data of `$262.evalScript`, every run ended in
  `Terminated(EngineFault)`; it compares the callee with roots it keeps instead. Decide
  whether a host function reads its data (and through which method) or the parameter goes.
- The slice that completes `JSON`: the stack one re-entry takes
  is now mostly outside the run loop ([the run loop's frame](slice-02-run-loop-frame.md)):
  of 11,100 bytes on the worst path, `json_serialize_property` is 2,080, `json_stringify`
  1,632, `json_property_list` 1,584, `call_function` 1,344 and `builtin_call` 720. A unit
  that adds to a builtin on a re-entry path has 1,560 bytes per re-entry before a stack test
  fails; it then measures again and the constant follows, or the frame is taken apart.
- The next change of `taskfiles/test262.yml`: a variable that is both exported and passed on
  the command line keeps the exported value in a task's `env:` and the command line's in
  its templates (go-task 3.54.0, [slice 2, wave 4](slice-02-wave-4.md)). The task `test262`
  reads its paths through `env:`; `test262-moves-check` reads them as template values.
- The index map of the design ("Objects": an ordered list with an index map above a small
  size) is not built: a property is found by a scan of the list, and so is a binding that a
  non-strict direct `eval` added to a record ([slice 2, wave 3](slice-02-wave-3.md)); the
  comparisons of neither scan are charged as steps. The slice that builds the map (slice 3 at
  the latest) covers both, or charges the scan.
- The slice that brings the first allocation-heavy cases (slice 3 at the latest): a run that
  fills its memory budget with `a.push({})` takes 0.5 s for 1 MiB, 1.2 s for 2 MiB and 4.1 s
  for 4 MiB in a debug build, and did not finish 64 MiB in about nine minutes
  ([slice 1, wave 6](slice-01-wave-6.md)). Measure where the time goes (when a collection
  starts, how an array grows) before the builtins of slice 3 depend on it.
- Slice 5: say in the design whether a regular expression pattern is parsed inside the
  parser's recursion (its levels then add to the script's for the stack bound) or after it.
- The gate, any wave: about 15 planted scripts end a failure message with a path under `.out/`,
  which the log of a run on the forge does not show; the self-test prints the last 20 lines of
  the script's own log only.
- A later slice, decided at its decomposition: `import()` and JSON modules in the command-line
  host (`story:cli-module-loader` runs a module file and its static imports). Today the
  shell's load hook keeps every dynamic request and never finishes it: an `import()` without
  an attribute, from a module, a script, eval code or a promise job, leaves its promise
  pending, and the run ends with the status of the rest of the program. An `import()` with an
  attribute the shell does not list (it lists none) rejects with a `TypeError` before the
  hook. A static import with an attribute is refused by the engine before the hook with the
  `SyntaxError` "an import attribute of the module request is not supported", and the run
  exits 1. Answering a dynamic request needs the loader to resolve against a script's file or
  the realm, and JSON modules need the shell to list `type`.

## After slice 4: bigger waves

The operator, 2026-11-26, about 05:18 CET: "now, move in way bigger /aep:wave and deliver PRs
with more stories + gap-closures at once". From here a wave is one branch and one pull request
that carries every story that can be built on it, in the order of the stories' edges, and not
one depth of the edges per branch.

| wave | stories | what it closes |
|---|---|---|
| [big-1](wave-big-1.md) | `math-random`, `slice-04-conformance-close`, `core-builds-without-std` (steps 3 and 4), `releases-ship-static-binaries`, the store's close | the 79 cases of slice 4 that do not pass and its 6 pending host requirements; the engine core without `std`; static Linux and Windows binaries |
| big-2 | every story of slice 9, `collections-proxy-reflect`, and of slice 8, `classes`, once the plan critics approve them | 1,518 cases of slice 9 and 9,297 cases of slice 8 that do not pass (`conformance/test262/expected.txt` on `main` at `b11998b5`) |
| [big-3](wave-big-3.md) | every story of slice 11, `modules`, and of slice 12, `bigint` | 1,258 cases of slice 11 and 342 cases of slice 12 that do not pass (the full run on `f962c324`) |

Slice 9 is next in the order of delivery ("The order after slice 3"); slice 8 follows in the
design's order and holds the most cases that do not pass. Both are decomposed while big-1 is
built. A story of big-2 starts as soon as its critics approve it (the organization's rule
"Goal first").

## Slice 9, `collections-proxy-reflect`

`epic:slice-09-collections-proxy-reflect`, decomposed on 2026-11-26 into ten stories (two rounds of the four plan critics, `review-result:slice-09-round-1-*` and `slice-09-round-2-*`, and the coordinator's reading of the second revision, `review-result:slice-09-revision-2-coordinator-read`; scope and parallel safety approved in round 2, and the nine findings of design and acceptance are answered in that revision). The case list and the guard list of each story are in `docs/plan/slice-09/`; `sh docs/plan/slice-09/lists.sh <runs>` proves that the lists partition the slice (`slice 1785 lists 1787 incoming 2` over the full run on the code of wave big-1 before the close of slice 4; the 2 incoming cases are the ones that close moves from slice 4 to slice 9). The order follows the stories' edges; stories of one order can be built at the same time, and each names, per shared file, the existing entry it inserts after, different from the other's. `weak-map-and-weak-set` depends on both stories of order 2 (it appends after the entries of each); `reflect-namespace` makes the collector's list of kind sites a slice, so no later story changes its length. `aep plan artifact waves` puts stories that declare the same file in different waves and so derives nine waves for these ten; the orders below are those of the edges. All ten belong to wave big-2.

| order | stories | what it brings |
|---|---|---|
| 1 | `keyed-entry-table`, `reflect-namespace` | the ordered table of entries of `Map` and `Set` (SameValueZero keys, String keys atomized, cursors moved by compaction and `clear`); `Reflect` and its 13 functions (213 failing cases, and 267 passing ones that test for real once `Reflect.construct` exists) |
| 2 | `map-and-set`, `proxy-objects-and-access-traps` | `Map`, `Set`, their iterators and species, HOST-25 and HOST-214 (376 cases); the Proxy object, `Proxy.revocable`, a Proxy arm in every internal method, the traps `get`, `set`, `has`, `deleteProperty`, `apply` and `construct`, the walks of the prototype chain, IsArray and GetFunctionRealm, every Proxy method a re-entry (246 cases) |
| 3 | `weak-map-and-weak-set`, `set-methods`, `proxy-descriptor-prototype-and-extensibility-traps` | `WeakMap` and `WeakSet` with symbol keys and `getOrInsert*`, and ephemeron clearing in the collector (247 cases); the seven set methods (129 cases); the seven remaining Proxy traps and their invariants (204 cases) |
| 4 | `map-upsert-and-group-by`, `host-object-overrides` | `Map.prototype.getOrInsert*` and `Map.groupBy` (46 cases); host objects with an override table, checked with the Proxy invariants, a broken one faulting the agent: HOST-41, HOST-112, HOST-113, HOST-114 and HOST-222 (no case) |
| 5 | `slice-09-conformance-close` | the close of the slice: the cases that need slice 8 (37) or slice 12 (22) move by rule lines, the incoming cases and every line of `close-later.tsv` are checked |

On `main` at `62c7cf59`: 267 of the 1,785 cases pass (`test262-slice 09 1785 3541 0 0 1785 267 1518 0`), and 6 host requirements are pending for the slice (HOST-25, HOST-41, HOST-112, HOST-113, HOST-114, HOST-214); `story:host-object-overrides` adds HOST-222 by a design change before it starts. Two orders of slice 8 depend on this slice: its story of private names (HOST-119 reads whether a host object has an override table) on `story:host-object-overrides`, and `slice-08-conformance-close` on `slice-09-conformance-close` (both write section 12 and the files of the gate line, and slice 9 is delivered first).

Delivered on 2026-11-27 in wave big-2 (`docs/plan/wave-big-2.md`, "The close of slice 9"): all 1,858 cases of the slice pass in all 3,678 runs (`test262-slice 09 1858 3678 0 0 1858 1858 0 0`); 37 cases moved to slice 8 and 22 to slice 12, 130 came in from slice 19, and no host requirement is pending for slice 9.

## Slice 8, `classes`

`epic:slice-08-classes`, in fourteen stories after revision 3 (the fifteenth, `instance-elements-initialization-order`, is folded into `private-fields-and-private-in` and, since revision 3, its cases without a private field into `class-static-blocks`; the coordinator archives it). The case list of each story, the four close lists (`close-later.tsv`, `close-slice-9.cases.txt`, `close-pass.cases.txt`, and `incoming.tsv`, the 37 cases slice 9's close moves in) and the three guard lists are in `docs/plan/slice-08/`; `sh docs/plan/slice-08/lists.sh <runs.tsv>` proves that the lists partition the slice and prints `slice 9302 lists 9339 incoming 37` over the plan's run (exit 0). The order follows the stories' edges; stories of one order can be built at the same time, and each names its site in every file it shares with another story of its order. `aep plan artifact waves --kind story --status draft` puts every story in a wave of its own, since stories of one order share files (at the least the generated `crates/swell/tests/main.rs`); the named sites are the reason the orders put them side by side.

A source that holds a construct (`Parser::hold`) has one form from order 1 to the close: it lives in `crates/syntax/tests/sources/held/` with the header `held "<construct>", ...`, and the test `sources::held_sources_answer_their_first_construct_still_held` answers it from the parser's list `HOLDS` (`pub const HOLDS: &[(&str, u32)]` in `parser/mod.rs`, re-exported by `lib.rs`), one line per hold. One rule places every case (`docs/plan/slice-08/scan.awk`): the first story, in the order of the edges, whose closure holds every part the case needs. A story that lifts a hold deletes its `hold` call and its line of `HOLDS` and moves no fixture; the last, `private-fields-and-private-in`, leaves `HOLDS` empty and deletes `hold`.

| order | stories | what it brings |
|---|---|---|
| 1 | `new-target-meta-property`, `super-property-and-super-syntax`, `class-syntax-and-early-errors` | `new.target` outside classes, `ArrowContext`, the eval frame's function and PerformEval's four flags (36 cases); `super` outside classes, `super.x` in every MethodDefinition, its early errors (66); the grammar and early errors of a class, held by `Parser::hold` (467) |
| 2 | `class-definition-evaluation`, `class-element-syntax-and-early-errors` | base classes run: `ClassConstructor` with both slots, the class scope, methods and accessors, `InitInstance`, `toString` (3,297); the grammar and early errors of fields, private names, static blocks, `.#x` and `#x in`, held (886) |
| 3 | `derived-classes-and-super-call`, `public-class-fields`, `private-names-and-private-methods` | heritage, `super()` as four instructions, the hidden `this` binding, `KeepThis` and the `constructed` enum (331); public fields in the one instance initializer and the static runs (515); Private Names, `Target::Private` (every assignment form of a private reference), their arena, `[[PrivateElements]]` (object record 200 to 208 bytes), private methods and accessors (1,977) |
| 4 | `class-static-blocks`, `eval-in-class-field-initializers` | static blocks, the other arm of the step-4 sequence beside public fields, and the 449 cases where the derived, field and private-method parts meet without a private field, with their 8 tests (484 = 35 + 449; after `public-class-fields`, and after `derived-classes-and-super-call` and `private-names-and-private-methods` for the files it shares with them); eval in field initializers: the read of `inClassFieldInitializer` from the template kind in `dynamic_code.rs` and the ContainsArguments rule (84) |
| 5 | `private-fields-and-private-in` | private fields, `#x in`, and the cases where a private field meets the other parts (984) |
| 6 | `private-names-in-eval-code`, `host-ensure-can-add-private-element` | private names in direct eval code through PerformEval's walk of the chain (107); HOST-119 and the new HOST-223 (no case; after slice 9's `host-object-overrides`) |
| 7 | `slice-08-conformance-close` | the close: 9 cases (18 runs) moved, 5 to slice 13 and 4 to slice 18; the 91 cases of slice 9's parts (54 of slice 8, 37 incoming) and the 5 passing cases checked; passing cases of later slices come in (148 cases, 292 runs, of `test/staging/sm/` from slice 19; 9,478 cases and 18,803 runs, every run passed); after `slice-09-conformance-close` |

Edges to slice 9: `private-names-and-private-methods` after `weak-map-and-weak-set` (the object record's last change of slice 9 and the `KIND_SITES` entries it appends after); `host-ensure-can-add-private-element` after `host-object-overrides`; `slice-08-conformance-close` after `slice-09-conformance-close` and `slice-04-conformance-close`.

On the plan's base (`62c7cf59`, the full run of 2026-11-26 on `149e12f1`): 5 of the 9,302 cases pass (`test262-slice 08 9302 18455 0 0 9302 5 9297 0`), and 1 host requirement is pending for the slice (HOST-119; `grep -c 'pending slice 8$' conformance/host/requirements.txt` prints `1`, `2` after the first commit of `host-ensure-can-add-private-element`, `0` after it). After the close, on the plan's numbers: 9,330 cases and 18,511 runs in slice 8, every run passed.

Delivered on 2026-11-27 in wave big-2 (`docs/plan/wave-big-2.md`, "The close of slice 8"): all 9,478 cases of the slice pass in all 18,803 runs (`test262-slice 08 9478 18803 0 0 9478 9478 0 0`); 5 cases moved to slice 13 and 4 to slice 18, 148 cases (292 runs) of `test/staging/sm/` came in from slice 19, and no host requirement is pending for slice 8.

## Slice 11, `modules`

`epic:slice-11-modules`, decomposed on 2026-11-28 into fifteen draft stories (thirteen, and after the first review of the drafts the design text and the command-line host's loader). The case list of each story, the list of the close (`close-later.tsv`, empty) and four guard lists (`guard-syntax`, `guard-async`, `guard-internals`, `guard-json`) are in `docs/plan/slice-11/`; `sh docs/plan/slice-11/lists.sh <runs>` proves that the lists partition the slice and prints `slice 1281 lists 1281 incoming 0` over the full run on `f962c324` (exit 0). One rule places every case (`docs/plan/slice-11/scan.awk`): the first story, in the order of the edges, whose closure holds every part the case needs; a case that needs no part goes to the story of order 1. A unit runs the runner on a part of the checkout in one pool job (`slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-11/run-part.sh <list> <guard>`) and checks it on the workstation with `docs/plan/slice-11/check.sh`, whose `B` counts every case of the part that passes on the base run it reads, a case pulled in by `./` once its owner has landed. The order follows the stories' edges; stories of one order can be built at the same time, and each names its hunk in every file it shares with another story of its order. `aep plan artifact waves --kind story --status draft` compares paths, not hunks, and puts the stories of orders 5 and 6 in waves of their own where they share a file (`crates/syntax/src/parser/mod.rs`, `conformance/host/requirements.txt`, the compiler's `expression.rs`): `import-meta`, then `json-modules` with `module-namespace-objects`, then `top-level-await`; then `dynamic-import` with `ess-target-module-commands`, then `cli-module-loader` with `module-determinism-and-emulated-loading`.

A construct the parser parses before the story that runs it is held, as in slice 8 (`Parser::hold`, the list `HOLDS` of `crates/syntax/src/parser/mod.rs`): order 1 holds `namespace import` and `top-level await`, order 2 `dynamic import` and `import.meta`, each with a held source (the test of held sources reads a source whose name starts with `module-` in the Module goal from order 1 on); each story that lifts one deletes its `hold` call and its line, and `story:dynamic-import` leaves `HOLDS` empty.

The design text is a story of its own, written by the design author in order 1 (`story:modules-design-text`): the paragraphs `**Modules.**` and `**Module records.**` of `docs/design/engine.md` and HOST-224 (a stale or foreign handle in the answer of `host_get_import_meta_properties` faults the agent) in `docs/design/host-interface.md` section 9. Decided there: an arena `modules` beside `scripts`; the import slots of a module environment a slot kind of their own that every read goes through, by slot and by name (direct `eval` looks a name up at run time); the walks on explicit work stacks charged to the memory budget; one step per module visited and per request or name read; the module body a frame of its own, the ScriptOrModule component a handle of two kinds; the runner's loader resolving against the referring file's directory, one module per path, every load finished inside the hook. The records story makes `crates/swell/src/module/` with an empty state type in a file of its own for each later part, so that each story of order 5 writes its own file.

| order | stories | what it brings |
|---|---|---|
| 1 | `modules-design-text`, `module-syntax-and-early-errors` | the design text and HOST-224 (no case); the parser's Module goal: every import and export form, attributes, string export names, the lists of entries, module early errors; `import` and `export` in a Script become `SyntaxError`s (3 cases); holds namespace imports and top-level `await` |
| 2 | `import-call-and-import-meta-syntax`, `module-code-compiles` | `import()` and `import.meta` parsed whole with their early errors, then held (152 cases, 130 failing on the base); `compile_module` and the module environment's layout (no case) |
| 3 | `module-records-loading-and-module-runs` | the module record and its arena, the ScriptOrModule component of two kinds, the `LoadRequest` payload as a sum, `parse_module`, `load_requested_modules`, `finish_loading_imported_module`, `module_status`; the runner's module run and loader; HOST-39, 56 to 63, 67, 76, 138, 153 (193 cases, every one a parse negative of a module) |
| 4 | `module-linking-and-evaluation` | `link`, ResolveExport, GetExportedNames, InitializeEnvironment, the import slot kind and synchronous `evaluate_module`; the runner judges `resolution` and `runtime`; HOST-38, 40, 42 to 44, 74, 75, 97, 98, 150, 157 (122 cases) |
| 5 | `module-namespace-objects`, `top-level-await`, `import-meta`, `json-modules` | namespace objects and `export * as` (70 cases); the asynchronous evaluation of a graph, HOST-99 (240); `import.meta` and its hooks, HOST-68, 158 and 224 (6); `parse_json_module`, the synthetic record, the runner's `type: "json"`, HOST-64 (10) |
| 6 | `dynamic-import`, `ess-target-module-commands`, `module-determinism-and-emulated-loading` | `import()` from a script, a module or a realm, HOST-55, 65, 66 (485 cases, `json-via-namespace.js` among them); the ESS target runs the seven module commands and four events of the model (no case); determinism over a corpus of modules, HOST-159, and the emulated host's loading from memory (no case) |
| 7 | `cli-module-loader` | `swell --module <file>` with its static imports from disk; an `import()` without an attribute stays pending in the shell, and an import with an attribute is refused, since the shell lists no supported attribute (no case) |
| 8 | `slice-11-conformance-close` | the close: cases that need a later slice moved (none found by the scan), passing cases of later slices come in; section 12, `expected.txt`; the two module comments of `Map` and `Set` that name slice 11 (13 cases, 13 runs, of `test/staging/` from slice 19; 1,294 cases and 1,846 runs, every run passed) |

Delivered on 2026-11-29 in wave big-3 (`docs/plan/wave-big-3.md`, "The close of slice 11"): all 1,294 cases of the slice pass in all 1,846 runs (`test262-slice 11 1294 1846 0 0 1294 1294 0 0`); no case moved to a later slice, 13 cases (13 runs) of `test/staging/` came in from slice 19, and no host requirement is pending for slice 11.

On `main` at `f962c324`: 23 of the 1,281 cases pass (`test262-slice 11 1281 1833 0 0 1281 23 1258 0`; the design table's row 11 states 1,281 cases and 1,833 runs, the epic still 1,277 and 1,825), and 32 host requirements are pending for the slice (`grep -c 'pending slice 11$' conformance/host/requirements.txt`); the design text adds HOST-224 and the stories move all 33. The ESS gate reads `60 scenarios: 18 passed, 0 failed, 0 error, 42 unsupported`, 34 of the scenarios using a module command. Slice 12 depends on this slice: 4 of its cases call `import()` with an options argument (`expressions/dynamic-import/import-attributes/2nd-param-*`). Of this slice's stories, `ess-target-module-commands` and `cli-module-loader` share no file with a story of slice 12; `module-determinism-and-emulated-loading` shares only `conformance/host/requirements.txt`; the others share the parser (`lexer.rs`, `ast.rs`, `parser/mod.rs`), the compiler (`bytecode.rs`, `disasm.rs`, `expression.rs`, `resolve.rs`, `lib.rs`), the interpreter's `dispatch.rs`, `object/builtin_function.rs` (`top-level-await`, `dynamic-import`), `object/ordinary.rs` (`module-namespace-objects`), `builtins/json/parse.rs` (`json-modules`), the heap (`heap/mod.rs`, `heap/collect.rs`), `value.rs`, `host/mod.rs`, `docs/design/engine.md` or the requirements list.

What later slices take over: the entry on `import()` and JSON modules in the command-line host stands in "What later slices take over" above, as the shell delivers it (`story:cli-module-loader`, "As delivered"). With it, the bullet of the epic's "Out of scope" on a real module resolver is rewritten (`story:slice-11-conformance-close`, "For the coordinator").

## Slice 12, `bigint`

`epic:slice-12-bigint`, decomposed on 2026-11-28 into eight stories (two rounds of the four plan critics, then the reading of revision 2 by the coordinator, `review-result:slice-12-revision-2-coordinator-read`; the five questions of the decomposition are decided on option A). The case list and the guard list of each story are in `docs/plan/slice-12/`; `sh docs/plan/slice-12/lists.sh <runs>` proves that the lists partition the slice (`slice 381 lists 381 incoming 0` over the full run of `f962c324`; the 4 cases of `close-slice-11.cases.txt` give `import()` a BigInt and are the close's to check once slice 11 is in). The order follows the stories' edges; stories of one order can be built at the same time, and each names, per shared file, the existing entry it inserts after. The generated `crates/swell/tests/main.rs` and `crates/num/tests/main.rs` are in no story's scope (a unit that meets a conflict there takes either side and writes the file again; the coordinator writes it again on the join), so `aep plan artifact waves` derives five waves for these eight, one per order, with the three stories of order 3 in one wave.

| order | stories | what it brings |
|---|---|---|
| 1 | `swell-num-bigint-core` | the signed big integer of `swell-num` on the 64-bit `Nat` of slice 4: add, sub, Karatsuba multiplication with its threshold derived from its counted limb operations, Knuth's division, text in both directions by divide and conquer, the Numbers, a cost and a bit bound per operation, every reservation through one fallible function; decision 6 settled (no case) |
| 2 | `bigint-values-and-literals`, `swell-num-bigint-powers-shifts-and-bits` | BigInt literals made at compile time, the heap record and its arena, the charges and the `bigint_bits` limit, ToBoolean, ToString, strict equality, SameValue, unary `-`, BigInt keys of `Map` and `Set`, HOST-219 (146 cases, 39 of them passing on the refusal today); exponentiation, shifts, two's complement bitwise operations, `asIntN` and `asUintN` in `swell-num` (no case) |
| 3 | `bigint-comparison-and-loose-equality`, `bigint-arithmetic-and-bitwise-operators`, `bigint-constructor-and-prototype` | `<`, `>`, `<=`, `>=`, `==` and `!=` with BigInts (42 cases); the twelve binary operators, `~`, `++` and `--`, refused by size, then charged steps and memory, before computing, HOST-23 and HOST-24 and the epic's acceptance 5 and 6 (46 cases); `BigInt`, `asIntN`, `asUintN`, `BigInt.prototype`, the BigInt object and ToObject (100 cases) |
| 4 | `bigint-json-number-and-joined-cases` | `JSON.stringify` and `Number` of a BigInt, and the operator cases that need a wrapper object and an operator together (43 cases) |
| 5 | `slice-12-conformance-close` | the close of the slice: the omission lines of the BigInt limit in `sections.txt`, the 4 cases that need slice 11 checked, every line of `close-later.tsv` settled, the passing cases of later slices taken in |

Delivered on 2026-11-29 in wave big-3 (`docs/plan/wave-big-3.md`, the row of the unit `close12`): all 391 cases of the slice pass in all 779 runs (`test262-slice 12 391 779 0 0 391 391 0 0`); no case moved to a later slice, 10 cases (19 runs) came in, 1 from slice 15 and 9 of `test/staging/` from slice 19, and no host requirement is pending for slice 12.

On `main` at `f962c324`: 39 of the 381 cases pass (`test262-slice 12 381 760 0 0 381 39 342 0`), and 3 host requirements are pending for the slice (HOST-23, HOST-24, HOST-219). The close is delivered after `slice-11-conformance-close` (both write section 12 and the files of the gate line, and slice 11 is delivered first); the coordinator adds that edge, and the others between the two slices, when the two plan branches meet.

## The join of slices 11 and 12

The two plan branches meet on the integration branch, and three edges between the slices are
set there (`aep plan artifact validate`: `valid`):

- `swell-num-bigint-core` after `modules-design-text`: both write `docs/design/engine.md`.
- `bigint-values-and-literals` after `dynamic-import`: the last story of slice 11 that writes
  the parser, the compiler, the interpreter's `dispatch.rs`, the heap and `value.rs`, which
  the values story writes too. Through it `bigint-arithmetic-and-bitwise-operators`
  (`dispatch.rs`, the requirements list) and `bigint-constructor-and-prototype`
  (`object/builtin_function.rs` with `top-level-await` and `dynamic-import`,
  `object/ordinary.rs` with `module-namespace-objects`) follow the stories of slice 11 they
  share a file with.
- `slice-12-conformance-close` after `slice-11-conformance-close`: both write section 12
  and the files of the gate line.

`swell-num-bigint-powers-shifts-and-bits`, `bigint-comparison-and-loose-equality` and
`bigint-json-number-and-joined-cases` share no file with a story of slice 11
(`aep plan artifact waves --kind story --status draft` prints no collision for them). The
two stories of `swell-num` are built beside the first orders of slice 11; the engine stories
of slice 12 start when `dynamic-import` has landed. The joined order is the table of
[wave big-3](wave-big-3.md).

## Slice 17, `tail-calls`

`epic:slice-17-tail-calls`, decomposed into two stories (two reads by the plan critics; the seven questions of the decomposition are decided on option A). The case list and the guard list are in `docs/plan/slice-17/`; `sh docs/plan/slice-17/lists.sh <runs>` proves that the list partitions the slice (`slice 35 lists 35 incoming 0` over the full run of `ce8b09cb`), and `sh docs/plan/slice-17/guard.sh <runs>` writes the guard list of the 3,924 cases outside the slice, under 35 directories (calls, tagged templates, `return`, `try`, the loops, generators and async functions, `super` and `new`, direct eval, arrow functions, `Function.prototype.call` and `apply`, `Reflect.apply`, Proxy `apply`, `using` and `await using`), that pass today and that a frame replacement can break. The part run of the story is the 3,959 cases of both lists (7,195 runs, 8.4 % of the 85,556 of the base run); runs outside it are guarded by the full run of the join.

| order | stories | what it brings |
|---|---|---|
| 1 | `tail-calls-replace-the-frame` | the four `Tail*` instructions; the compiler's tail position from the syntax (`tail.rs`, with the named functions the compile of `using` calls); `replace_frame` in the interpreter (`interp/tail.rs`), with steps, `frame_depth`, `memory_bytes` and the interrupt honoured; HOST-226 to HOST-228; three tests of earlier slices kept to their subject; the 35 cases (34 failing today) and the guard list |
| 2 | `slice-17-conformance-close` | the close of the slice: the section `sec-tail-position-calls` and its omission lines in `sections.txt`, section 12, `expected.txt` and `expected.digest`, the passing cases of later slices taken in |

Delivered on 2026-11-30 in wave big-4 (`docs/plan/wave-big-4.md`, the row of the unit `close17`): all 35 cases of the slice pass in all 35 runs (`test262-slice 17 35 35 0 0 35 35 0 0`); no case moved to a later slice and none came in; the section `sec-tail-position-calls` has two omission lines (a builtin as the callee of a tail call, a tail call in a frame made by `new`); no host requirement is pending for slice 17.

On `main` at `ce8b09cb`: 1 of the 35 cases passes (`test262-slice 17 35 35 0 0 35 1 34 0`), and no host requirement is pending for the slice (`grep -c 'pending slice 17$' conformance/host/requirements.txt` prints `0`); no refusal in `crates/syntax/src` or `crates/compiler/src` names slice 17, and no entry of "What later slices take over" names it.

For the coordinator, at the join:
- The close is delivered after the closes of the slices delivered before 17 (all write section 12 and the files of the gate line); the coordinator adds those edges when the plan branches meet.
- `tail-calls-replace-the-frame` shares `bytecode.rs`, `disasm.rs`, `expression.rs`, `statement.rs`, `lib.rs`, `function.rs`, the interpreter's `dispatch.rs`, `mod.rs` and `spread.rs`, the requirements list and `crates/swell/tests/main.rs` with stories of other slices; each hunk has its place named in the story (after `CallEvalSpread`, after `I::CallEval`, after `chains`, after `Task::Strict`, after `push_frame`, after HOST-225), and the unit's text for `docs/design/` is in its `for-coordinator.md`.
- Slice 15's story that compiles `using` calls `Compiler::tail_blocker_raise` and `Compiler::tail_blocker_lower` of `tail.rs` around the block; whichever of the two stories merges second writes the test `a_return_of_a_call_after_using_disposes_first` (`crates/swell/tests/tail_calls.rs`). If slice 15 is merged first the tail-call unit adds the two calls itself; if not, the coordinator adds the edge from slice 15's story to this one.
- The goldens of `crates/compiler/tests/sources` that another unit adds are regenerated on the join by the rule "a `return` of a call in strict code is a `Tail*` instruction".
- Three tests of earlier slices change (`classes::a_method_recursion_stops_at_frame_depth`, `private_methods::a_private_method_recursion_stops_at_frame_depth`, `class_fields::new_in_an_initializer_stops_at_frame_depth`): their recursion is made non-tail, so a story of another slice that edits the same three tests meets a textual conflict there.
- A run outside the part that passed before and fails on the join goes back to `tail-calls-replace-the-frame`.

## Slice 16, `weak-references`

`epic:slice-16-weak-references`, decomposed into three stories. The case list and the guard list of each story are in `docs/plan/slice-16/`; `sh docs/plan/slice-16/lists.sh <runs>` proves that the lists partition the slice (`slice 82 lists 82 incoming 0` over the full run of `ce8b09cb`; the 2 cases of `close-slice-13.cases.txt` build typed arrays: the close names slice 13 as a precondition and the coordinator starts it only then). The order follows the stories' edges; the two stories of order 1 can be built at the same time, and each names, per shared file, the insertion point it uses. The generated `crates/swell/tests/main.rs` is in no story's scope (one `mod` line in the writes of each order-1 story; a unit that meets a conflict there takes either side and writes the file again). `crates/swell/tests/fixtures/realm_places.txt` has 355 lines on the base and 360 on the join of the two order-1 stories (+2 and +3); the close or the coordinator checks the joined count, and slices 13 to 15 and 18 add more from the same 355. `conformance/host/surface.txt` is written at a release only: each unit writes the names (`Cx::request_collection`, `Agent::run_job`, the `Job` items), the text for `docs/design/` and the `CHANGELOG.md` entry into its `for-coordinator.md`.

| order | stories | what it brings |
|---|---|---|
| 1 | `weak-ref-and-kept-objects`, `finalization-registry-and-cleanup-jobs` | `WeakRef`, its `[[KeptAlive]]` list as a seventh root site, ClearKeptObjects at the end of the outermost microtask checkpoint, the collector clearing dead targets, `Cx::request_collection` and `$262.gc` in the runner, HOST-89 and HOST-131 (31 cases); `FinalizationRegistry`, its cells in registration order, the clearing arm, the cleanup hook called after the sweep, `Job` with a root and `Agent::run_job`, HOST-87, HOST-130 and HOST-134 (45 cases) |
| 2 | `slice-16-conformance-close` | the close of the slice: the 4 cases that name both globals checked, the 2 cases that need typed arrays settled, the two weak-reference scripts of the determinism corpus (epic acceptance 5), section 12 of the design, the passing cases of later slices taken in |

Delivered on 2026-12-01 in wave big-4 (`docs/plan/wave-big-4.md`, the row of the unit `close16`): all 97 cases of the slice pass in all 192 runs (`test262-slice 16 97 192 0 0 97 97 0 0`); the 82 cases of the stories pass in their 164 runs, and 15 cases (28 runs) of `test/staging/sm/` came in from slice 19, the cases that call `$262.gc` (`host-gc-required`), listed in `docs/plan/slice-16/close-into-16.tsv`; no case moved to a later slice; the conformance statement gains no omission line for the slice (`sec-weak-ref-objects` reads `complete 29 29 0`, `sec-finalization-registry-objects` `complete 47 47 0`); no host requirement is pending for slice 16; the determinism corpus holds two entries about `WeakRef` and `FinalizationRegistry` and runs the cleanup jobs they make. With the closes of slices 15 and 18 on the same branch, slice 19 counts 634 cases and 1,143 runs.

On `main` at `ce8b09cb`: none of the 82 cases pass (`test262-slice 16 82 164 0 0 82 0 82 0`), and 5 host requirements are pending for the slice (HOST-87, HOST-89, HOST-130, HOST-131, HOST-134). Slice 16 needs slice 13 for 2 cases (`Int32Array`, `Uint32Array`, `BigInt64Array`, `BigUint64Array`). The registry story shares `Job` and `Agent::run_job` with slice 14, and `crates/test262/src/host.rs` with it; the coordinator orders them when the plan branches meet. The close is delivered after the closes of the earlier slices of its wave (all write section 12 and the files of the gate line).

## Slice 14, `shared-memory`

`epic:slice-14-shared-memory`, decomposed into seven stories. The case list and the guard list of each story are in `docs/plan/slice-14/`; `sh docs/plan/slice-14/lists.sh <runs>` proves that the lists partition the slice (`slice 479 lists 479 incoming 0` over the full run of `ce8b09cb`), and `sh docs/plan/slice-14/not-run.sh <checkout>` holds the 112 excluded cases (they include `atomicsHelper.js`, which starts agents with `$262.agent`) and the 7 not applicable ones (the flag `CanBlockIsTrue` while [[CanBlock]] is false) against the pinned checkout: 479 + 112 + 7 = 598; the 479 run cases make 954 runs. The order follows the stories' edges; stories of one order can be built at the same time, and each names, per shared file, the existing entry it inserts after. `Atomics` is one group of `BuiltinId` laid by the story of order 2 with an empty file for each of the two later parts, so the two stories of order 3 write files of their own and share only the generated fixtures (`realm_places.txt`, the part sizes of `builtins_symbol_values.rs`, regenerated by whoever merges second and on the join) and `crates/swell/tests/main.rs`.

Edges outside the slice, recorded by the coordinator:
- `host-job-tokens-and-run-job` waits for slice 16's `finalization-registry-and-cleanup-jobs`, which builds `Job { agent, realm, work }` and `Agent::run_job`; slice 14 adds the `Generic` and `Timeout` variants of `work` and their arms and adds no field.
- `shared-array-buffer`, `atomics-object-and-element-access`, `atomics-read-modify-write` and `atomics-wait-notify-and-wait-async` wait for slice 13's close (`slice-13-conformance-close`): each needs its buffer and typed-array records on its base, and each opens its test262 acceptance with the condition that every case of slice 13 passes in the base run.

| order | stories | what it brings |
|---|---|---|
| 1 | `host-job-tokens-and-run-job`, `shared-array-buffer` | the `Generic` and `Timeout` work of a `Job`, the crate-private enqueue of a generic or a timeout job, the two arms of `Agent::run_job`, HOST-88, HOST-151 and HOST-154 through slice 16's test (no case; the jobs guard of 2,097 cases); `SharedArrayBuffer` with its growth through `host_grow_shared_array_buffer`, the shared flag of the buffer record and the block made by slice 13's function (HOST-11), HOST-123 (218 cases) |
| 2 | `atomics-object-and-element-access` | the `Atomics` object, `load`, `store`, `isLockFree` and `pause`, the validation the other functions share, the seam files `rmw.rs` and `wait.rs` declared `pub(crate)` with the `trace_roots` stub (45 cases) |
| 3 | `atomics-read-modify-write`, `atomics-wait-notify-and-wait-async` | `add`, `and`, `compareExchange`, `exchange`, `or`, `sub` and `xor`, the old value made before the write, one memory-budget test (106 cases); `wait`, `waitAsync` and `notify` with the waiter list, its generic and timeout jobs, `Agent::time_out_waiter` and the runner's loop over the jobs it receives, HOST-85 and HOST-86 (109 cases) |
| 4 | `ess-target-job-commands` | the ESS target answers `HostEnqueueGenericJob` and `HostEnqueueTimeoutJob`, and the floors of `task conform-engine` are set to the measured counts (no case) |
| 5 | `slice-14-conformance-close` | the close of the slice: the one case that reads `waitAsync` and a read-modify-write function checked, every line of `close-later.tsv` settled, the passing cases of later slices taken in (`close-into-14.tsv`), section 12, `expected.txt` with `112 7` in the slice line, and the realm fixtures regenerated on the join |

On `main` at `ce8b09cb`: none of the 479 cases passes (`test262-slice 14 598 1192 112 7 479 0 479 0`), and 6 host requirements are pending for the slice (HOST-85, HOST-86, HOST-88, HOST-123, HOST-151, HOST-154). Where several stories of the wave add a group to the same part of `run_builtin`, the join counts the groups of that part and a join unit adds a part when one passes nine. No entry of "What later slices take over" names slice 14.

## Slice 19, `staging`

`epic:slice-19-staging`, decomposed into eleven draft stories. The case lists and the guard lists of each story are in `docs/plan/slice-19/`; `sh docs/plan/slice-19/lists.sh <runs>` proves that the lists partition the slice (`slice 1072 lists 1063 taken 9 left 0` over the full run of `ce8b09cb`; `slice 1063 lists 1063 taken 0 left 0` over a run made after the close of slice 12, which took the 9 passing cases of `taken.tsv` out of the slice). The 455 cases that do not pass on `ce8b09cb` are sorted by cause: 448 fail only for a feature of slices 13 to 18 (five lists, one re-read story each, run after the closes of the slices the list reads), 2 for a defect of a delivered slice (one story each), 3 contradict a decision of the design or the pinned draft (excluded by name with a new rule line, which the close writes), and 2 end by a budget (the memory budget, 512 MiB: the order of `string_length` against it for one, the footprint of 4.2 million statements for the other). The order follows the stories' edges; stories of one order can be built at the same time.

| order | stories | what it brings |
|---|---|---|
| 1 | `optional-chain-evaluation-defect`, `function-declaration-named-like-a-destructured-parameter`, `string-length-limit-before-the-memory-budget`, `a-script-of-millions-of-statements-fits-the-memory-budget`, `exclude-case-rule-line` | a `?.` chain that throws "not a function" (1 case, `compiler/expression.rs`); `parse_script` ending in `EngineFault` for a function with pattern parameters and a declaration named like a parameter (1 case, `compiler/resolve.rs` and `function.rs`); the runner's `string_length` 2^26 so that HOST-20's premise holds (1 case, `test262/run.rs`); a smaller statement node and a resolver walk that does not hold a flat list of 4.2 million statements at once (1 case, `syntax/ast.rs` and `compiler/resolve.rs`); the line `exclude-case <path> <reason>` of the `swell-slices` block (builds for 3 cases, `test262/slices.rs` and `count.rs`); no file shared but `resolve.rs`, at different functions |
| 2 | `staging-reread-binary-data` (140 cases), `staging-reread-shared-memory` (5), `staging-reread-iterator-helpers-and-resource-management` (211), `staging-reread-weak-references` (15), `staging-reread-annex-b` (77) | each reads its list on the join once the closes it waits for are merged (13; 13 and 14; 15; 13, 14 and 16; 13, 15 and 18); what still fails is fixed (one place) or handed back as a row of `reread-<n>.tsv`; each is built on its own, each writes the directories of its own feature |
| 3 | `slice-19-conformance-close` | the close of the slice: the 608 passing cases checked, the 3 decided cases and the rows handed back excluded by `exclude-case` lines, `left.tsv`, section 12, `expected.txt` and its digest (`test262-slice 19 <c> <r> <e> 0 <c - e> <c - e> 0 0`); after every other story of the slice and the closes of slices 12 to 18 |

On `ce8b09cb`: 617 of the 1,072 cases pass (`test262-slice 19 1072 1994 0 0 1072 617 453 2`); after the close of slice 12 the slice counts 1,063 cases, 1,977 runs and 608 passing. No host requirement is pending for the slice and none of the stories closes one; the numbers 340 to 349 stay free. No entry of "What later slices take over" names slice 19, and no refusal message of `swell-syntax` names it. The coordinator adds the edges from the re-read stories and from `slice-19-conformance-close` to the closes of slices 12 to 18 when the plan branches meet.

## Slice 15, `iterator-helpers-and-resources`

`epic:slice-15-iterator-helpers-and-resources`, decomposed on 2026-11-29 into eleven draft stories and revised once after the plan critics. The case list of each story, the list of the close (`close-later.tsv`, 11 joint cases), the two guard lists (`guard-builtins.cases.txt`, 503 cases; `guard-language.cases.txt`, 4,984) and the 122 held cases (`held.cases.txt`) are in `docs/plan/slice-15/`. `sh docs/plan/slice-15/lists.sh <runs>` proves that the lists partition the slice and prints `slice 1094 lists 1094 incoming 0` over the full run on `ce8b09cb` (exit 0); the 1,094 cases are 1,082 on the ten story lists, 11 joint cases and 1 gone case. The close of slice 12 took `built-ins/Iterator/prototype/Symbol.iterator/return-val.js` out of slice 15 after the plans were cut (`gone.tsv`): over a run made after that close the slice counts 1,093 cases and 2,168 runs and the script prints `slice 1093 lists 1093 incoming 0`; the base counts are 1,094 cases and 2,170 runs. One rule places every case (`docs/plan/slice-15/scan.awk`), by the key of the part it needs. Eleven cases need the methods of two stories (`Iterator.concat` with `map`; ten stack cases that construct the other stack): they are on no story list, so no acceptance needs a method of a later story, and the close checks them once every story has landed.

The `Iterator` helpers are native state machines in the boxed `ObjectKind::IteratorHelper`; the generic `next` and `return` live in `helper.rs` over a per-kind `step`, `close` and `trace`. The first story lays the shared ground and defines the seam with signatures: `run_lazy_builtin`, `run_consumer_builtin` and `run_statics_builtin` as real functions that the dispatch arms call, one constructor of the helper object, the signatures of `step`, `close` and `trace`, the visibility, and the rooting rule for the state while a helper runs. After that, each helper story of order 2 writes its own file and its test file and meets no other story in a source file. The disposal core is `ops/disposal.rs` (synchronous `DisposeResources`, a resumable asynchronous form, SuppressedError creation, and one helper per stack method keyed on the stack being asynchronous); a disposable resource's method is an enum the core's own call function handles (no `Slots` variant); one object kind, `ObjectKind::DisposableStack`, serves both stacks, and the two stack stories call the core's helpers. `using` and `await using` are held by the parser from order 1 (`Parser::hold`, `HOLDS`) and lifted by the two run stories, each with a held source moved to `valid/`; they compile as a scope with a `finally`, a resource list kept as an operand-stack entry that the byte credit of `truncate_stack` and `held_bytes` covers, and instructions modelled on `IteratorClose`, with the asynchronous closing a loop over `Await` under a `HandlerKind::Finally` handler. No design-text story: each story carries its decision in its own Change and writes the text for the coordinator into `for-coordinator.md`.

Shared lists: `BuiltinId`, the `run_builtin` dispatch line and its fault lists, `realm/intrinsics.rs`, `realm/global_object.rs`, `ObjectKind` and `KindTag`, and `holds_indices_in_its_list` in `object/array.rs` take an addition from several stories. Each addition goes after the last entry of its group on the base, each file is in the writes of the story that touches it, and a conflict keeps both sides. The two stack stories edit one dispatch line of the last part of `run_builtin` (the same line); `SuppressedErrorConstructor` joins the arm of `AggregateErrorConstructor` as one or-pattern, so no part of `run_builtin` passes nine groups. `crates/swell/tests/main.rs`, the sizes line of `builtins_symbol_values.rs` and `realm_places.txt` are generated: they are written again at a merge and never chosen by text. `conformance/host/requirements.txt` takes one appended line each, HOST-280 to HOST-283. The two run stories share `bytecode.rs`, `statement.rs`, `resolve.rs`, `dispatch.rs`, `frame.rs` and `parser/statement.rs` with each other and with the parser story, each with hunks after `AsyncIteratorClosed`, `Entry::Iterator` and `DisposeResources`, not at the end.

| order | stories | what it brings |
|---|---|---|
| 1 | `iterator-constructor-helper-objects-and-from`, `resources-symbols-suppressed-error-and-disposal-core`, `using-declarations-syntax-and-early-errors` | the `Iterator` constructor, the accessors, the generic helper object, `Iterator.from` and its wrapper, the seam of the three method files (40 cases); `Symbol.dispose` and `Symbol.asyncDispose`, `SuppressedError`, `ops/disposal.rs` with the stack-method helpers, the stack object kind, the `@@dispose` and `@@asyncDispose` methods of the iterator prototypes (43 cases); the grammar and every early error of `using` and `await using`, held (61 cases, which pass today for the wrong reason, with the 122 held cases and the message check as the proof) |
| 2 | `iterator-lazy-helpers`, `iterator-consumers`, `iterator-concat-zip-chunks-and-windows`, `disposable-stack`, `async-disposable-stack`, `using-declarations-run` | `map`, `filter`, `take`, `drop`, `flatMap`, HOST-280 (195 cases); `reduce`, `toArray`, `forEach`, `some`, `every`, `find`, `includes` (224); `Iterator.concat`, `zip`, `zipKeyed`, `chunks`, `windows` (203); `DisposableStack`, HOST-281 (88); `AsyncDisposableStack` and `disposeAsync` as a built-in async function, HOST-282 (99); `using` compiled and run, the hold lifted, HOST-283 (55 cases, 51 failing) |
| 3 | `await-using-declarations-run` | `await using` compiled and run with the awaited disposal loop, the module case, the hold lifted (74 cases, 71 failing) |
| 4 | `slice-15-conformance-close` | the close: the 11 joint cases and every line of `close-later.tsv` settled, the cases that need a later slice moved (none found by the scan), the passing cases of later slices taken in; section 12, `expected.txt` |

Delivered on 2026-11-30 in wave big-4 (`docs/plan/wave-big-4.md`, the row of the unit `close15`): all 1,304 cases of the slice pass in all 2,589 runs (`test262-slice 15 1304 2589 0 0 1304 1304 0 0`); the 1,093 cases of the ten stories and of `close-later.tsv` pass in their 2,168 runs, and 211 cases (421 runs) of `test/staging/` came in from slice 19, the cases of `docs/plan/slice-19/later-15.cases.txt`, listed in `docs/plan/slice-15/close-into-15.tsv`; no case moved to a later slice; the 11 joint cases pass in all 22 runs and the 122 held cases in all 233; the conformance statement gains no omission line for the slice; no host requirement is pending for slice 15 (HOST-280 to HOST-283 are `test` lines). With the close of slice 18 on the same branch, slice 19 counts 649 cases and 1,171 runs.

On `main` at `ce8b09cb`: 87 of the 1,094 cases pass (`test262-slice 15 1094 2170 0 0 1094 87 1007 0`; the design table's row 15 states 1,094 cases and 2,170 runs, the epic the same; these are the figures of the base run and the coordinator's), and no host requirement is pending for the slice (the four lines HOST-280 to HOST-283 are new, one per story named above, numbered from 280). The stories of order 2 can be built at the same time; the two stack stories share the most files with each other. Every acceptance line `passed N bound N B x F y R 0` states what `check.sh` prints over the whole part run, the story's list and the guard's together. The close is delivered after `slice-12-conformance-close` and, when the branches meet, after the closes of slices 13 and 14 (all write section 12 and the files of the gate line); the coordinator adds those edges. Slice 17 (`tail-calls`) puts the rule "no call in tail position while a disposal is pending" behind `Compiler::tail_blocker_raise` and `Compiler::tail_blocker_lower` of `crates/compiler/src/tail.rs` (run through `Task::TailBlocker`); the two run stories push that task around a scope when the file exists on their base, and each carries a test that a `return f()` in a scope with a declaration is not a tail call. Slice 19's story `function-declaration-named-like-a-destructured-parameter` edits `function_body` in `resolve.rs`, where the story `using-declarations-run` has a hunk; the later merge keeps both.

## Slice 13, `binary-data`

`epic:slice-13-binary-data`, decomposed on 2026-11-29 into seventeen stories and revised once after the plan review. The case list and the guard lists of each story are in `docs/plan/slice-13/`; `sh docs/plan/slice-13/lists.sh <runs>` proves that the lists partition the slice (`slice 3066 lists 3066 incoming 0` over the full run of `ce8b09cb`; the 14 cases of `close-joint.cases.txt` call the methods of two stories and are the close's to check once every story is in). Each story states its acceptance over the whole part run (its list and its guard list), with the command that makes the run lines and the count it must print. The order follows the stories' edges; stories of one order can be built at the same time. Order 3 holds twelve stories: the ten method stories (each depends on `typed-array-ground` and on `data-view-ground`) and `data-view-get-and-set` each write one file of their own, and `typed-arrays-in-other-builtins` fixes single functions of the generic code. `typed-array-ground` adds the ten stub files of `builtins/typed_array/` and their `mod` lines, `data-view-ground` the stub of `get_set.rs`, and `array-buffer` the `BuiltinId` groups, once, so that no story of order 3 edits a shared engine list. The shared lists (`BuiltinId`, the parts of `run_builtin`, `ObjectKind`, the intrinsics and globals tables, `holds_indices_in_its_list`) take each entry after the last one on the story's base, and the coordinator keeps both sides at a merge clash. The generated `crates/swell/tests/main.rs`, `crates/swell/tests/fixtures/realm_places.txt` and the sizes of `crates/swell/tests/builtins_symbol_values.rs` are in no story's scope and are regenerated at each merge. `aep plan artifact waves` puts the ten method stories and `data-view-get-and-set` in one wave; `typed-arrays-in-other-builtins` has an inferred scope in the engine files of other builtins and is placed after them by the tool.

| order | stories | what it brings |
|---|---|---|
| 1 | `array-buffer`, `float16-and-element-codecs` | the `ArrayBuffer` record and `%ArrayBuffer%` in full, resize through `HostResizeArrayBuffer`, transfer, detach (`Cx::detach_array_buffer`, `$262.detachArrayBuffer`), `ToIndex`, the fallible charged allocation, `copy_data_block_bytes`, the `BuiltinId` groups and their stubs, the `RangeError` of an over-budget resize and transfer, HOST-11 and HOST-122 delivered, HOST-230 and HOST-231 (147 cases); `Float16` and the encode and decode of the twelve element types in `swell-num`, `Math.f16round` (5 cases) |
| 2 | `typed-array-ground`, `data-view-ground` | `%TypedArray%`, the twelve constructors in every form, the integer-indexed exotic object with its seven internal methods, the View Record with out-of-bounds and length tracking, the accessors, `values`, `keys`, `entries` and `@@iterator`, the byte pair `get_value_from_buffer` and `set_value_in_buffer`, the stub files of the ten method stories, HOST-232 (725 cases); `DataView`, its constructor and its three accessors, the stub of the get and set methods (71 cases) |
| 3 | `data-view-get-and-set`, `typed-array-from-and-of`, `typed-array-search-and-join`, `typed-array-callback-methods`, `typed-array-find-methods`, `typed-array-map-and-filter`, `typed-array-slice-and-subarray`, `typed-array-set`, `typed-array-fill-copywithin-reverse`, `typed-array-sort-and-copies`, `uint8-array-base64-and-hex`, `typed-arrays-in-other-builtins` | the 22 `DataView` get and set methods (458 cases); `from` and `of` (111); `at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString`, `toString` (231); `every`, `some`, `forEach`, `reduce`, `reduceRight` (240); `find`, `findIndex`, `findLast`, `findLastIndex` (156); `map` and `filter` with species creation (174); `slice` and `subarray` (167); `set` (102); `copyWithin`, `fill`, `reverse` (143); `sort`, `toSorted`, `toReversed`, `with`, stable (81); base64 and hex of `Uint8Array` (65); the defects that typed arrays show in `Array.prototype`, `Object.*`, `for-of`, the class paths and the Array Iterator (176) |
| 4 | `slice-13-conformance-close` | the close of the slice: the 14 joint cases checked, the realm walk re-measured at its three cells, every line of `close-later.tsv` settled (none by the scan), the passing cases of later slices taken in (the staging cases of slice 19 that read slice 13 only among them), section 12 and the files of the gate line |

Delivered on 2026-11-30 in wave big-4 (`docs/plan/wave-big-4.md`, the row of the unit `close13`): all 3,206 cases of the slice pass in all 6,361 runs (`test262-slice 13 3206 6361 0 0 3206 3206 0 0`); the 3,066 cases of the seventeen stories pass in their 6,088 runs, and 140 cases (273 runs) of `test/staging/` came in from slice 19, the cases of `docs/plan/slice-19/later-13.cases.txt`, listed in `docs/plan/slice-13/close-into-13.tsv`; no case moved to a later slice; the conformance statement gains no omission line for the slice; the walk of the realm stays at two parts (519 places, 267 and 252); no host requirement is pending for slice 13. Slice 19 counts 923 cases and 1,704 runs after it.

On `main` at `ce8b09cb`: none of the 3,066 cases passes (`test262-slice 13 3066 6088 0 0 3066 0 3066 0`), and 2 host requirements are pending for the slice (HOST-11, HOST-122). The close is delivered after `slice-12-conformance-close` (both write section 12 and the files of the gate line). Slice 14 (shared memory and `Atomics`) builds on `array-buffer` (the record, the data block, the fallible allocation, `is_shared_array_buffer`) and `typed-array-ground` (the typed array record, the element codecs, the byte pair, the integer-indexed methods); the close is not a prerequisite of it.

## Slice 18, `annex-b`

`epic:slice-18-annex-b`, decomposed on 2026-11-29 into thirteen draft stories. The case list of each story, the list of the close (`close-later.tsv`, one case that the close checks and no story builds) and three guard lists (`guard-statements` 1,798 cases, `guard-builtins` 2,656, `guard-functions` 871) are in `docs/plan/slice-18/`; `sh docs/plan/slice-18/lists.sh <runs>` proves that the lists partition the slice and prints `slice 1138 lists 1138 incoming 0` over the full run on `ce8b09cb` (exit 0). One rule places every case (`docs/plan/slice-18/scan.awk`): the first of its rules that matches, by the text of the case (`IsHTMLDDA`) or by its directory; a case that needs binary data goes to the close. A unit runs the runner on a part of the checkout in one pool job (`slot --timeout 30m --fetch .out/test262-result sh docs/plan/slice-18/run-part.sh <list> <guard>`) and checks its list on the workstation with `docs/plan/slice-18/check.sh`, which counts the cases of that list only. The eval story has two lists, direct (308 cases) and indirect (160), and two jobs if one does not end in time. The order follows the stories' edges. Stories of one order are not all in one wave: `aep plan artifact waves --kind story --status draft` compares paths, not hunks, and splits order 1 into several waves where stories share `crates/swell/tests/fixtures/realm_places.txt` (`annexb-string-and-escape-functions`, `annexb-date-methods`, `annexb-regexp-compile`, `annexb-object-proto-and-accessors`: regenerated by a task, a conflict is solved by running it again), `crates/syntax/src/parser/statement.rs`, `crates/syntax/tests/sources.rs` and the other test files that the stories removing a refusal share. Each story names its hunk in every file it shares with another.

Three constructs of Annex B's syntax are refused today with "... is not supported before slice 18" (the HTML-like comment, the for-in initializer, the function declaration as an if clause or a labelled function). The three stories that remove them are ordered by edges: `annexb-if-and-labelled-functions` (order 2) depends on `annexb-html-like-comments` and `annexb-for-in-initializer-and-call-targets` (order 1). Each earlier story removes the helper its own change leaves dead (`Lexer::refused`, `Parser::refuse_at`); the if-clause story removes `Parser::refuse`, the `refused/` fixture directories and the tests that pin a refusal. `SyntaxError::refused` stays, for the holds of later slices.

B.3.2 is three stories after one that builds what they share: `annexb-function-code-hoisting` makes the static candidate list (`Scope::annex_b`, from `early.rs`), the duplicate declarations of B.3.2.4, the function-code case, `Code::annex_b`, the instruction `AnnexBStore`, the frame's bits and `Agent::enable_annex_b`; `annexb-global-code-hoisting` and `annexb-eval-code-hoisting` only create the `var` bindings and call `enable_annex_b`, in `script.rs` and `dynamic_code.rs`, which no other story of the slice writes.

| order | stories | what it brings |
|---|---|---|
| 1 | `annexb-html-like-comments`, `annexb-for-in-initializer-and-call-targets`, `annexb-string-and-escape-functions`, `annexb-date-methods`, `annexb-regexp-compile`, `annexb-object-proto-and-accessors`, `annexb-function-caller`, `annexb-html-dda` | `<!--` and `-->` comments (16 cases); `for (var a = 0 in x)` and a call as an assignment target (19); the String HTML methods, `substr`, `trimLeft`, `trimRight`, `escape`, `unescape` (140); `getYear`, `setYear`, `toGMTString` (24); `RegExp.prototype.compile` with [[Realm]] and [[LegacyFeaturesEnabled]] (24); `__proto__`, `__defineGetter__`, `__defineSetter__`, `__lookupGetter__`, `__lookupSetter__` (76); an own `caller` of non-strict functions (23); the [[IsHTMLDDA]] slot, HOST-115 and HOST-320 (34) |
| 2 | `annexb-if-and-labelled-functions` | `if (x) function f() {}` and `L: function f() {}`, the duplicate-label check, the end of the refusal helpers (1 case) |
| 3 | `annexb-function-code-hoisting` | B.3.2 and B.3.2.4 in function code, with the shared analysis, instruction and `Agent::enable_annex_b` (159 cases) |
| 4 | `annexb-global-code-hoisting`, `annexb-eval-code-hoisting` | B.3.2.2 in script code (153); B.3.2.3 in direct and indirect eval code, B.3.4 (468: 308 direct, 160 indirect) |
| 5 | `slice-18-conformance-close` | the close: checks every run of slice 18; the TypedArray case stays in slice 18 and is checked after slice 13 (waits for `story:slice-13-conformance-close`); passing cases of later slices come in (`close-into-18.tsv`); section 12, `expected.txt`; the `omit` line of `sections.txt` removed |

The 1,137 cases of the lists and the one of `close-later.tsv` are the 1,138 of the slice (16 + 19 + 1 + 140 + 24 + 24 + 76 + 23 + 34 + 159 + 153 + 468 = 1,137).

Delivered on 2026-11-30 in wave big-4 (`docs/plan/wave-big-4.md`, the row of the unit `close18`): all 1,201 cases of the slice pass in all 1,571 runs (`test262-slice 18 1201 1571 0 0 1201 1201 0 0`); the 1,138 cases of the stories and of `close-later.tsv` pass in their 1,459 runs (966 failed at the start), and 63 cases (112 runs) of `test/staging/sm/` came in from slice 19, listed in `docs/plan/slice-18/close-into-18.tsv`; no case moved to a later slice; the conformance statement loses the omission `var-binding-of-block-functions` and gains `arguments-named-block-function-in-arrow-function`; a real `caller` is not built, and the 12 cases that need one stay in slice 19; no host requirement is pending for slice 18. Slice 19 counts 860 cases and 1,592 runs after it.

On `main` at `ce8b09cb`: 172 of the 1,138 cases pass (`test262-slice 18 1138 1459 0 0 1138 172 966 0`: 966 failing cases, 1,263 failing runs of 1,459; the epic states 1,155 cases and 1,492 runs, and the 17 cases between them are named in `for-coordinator.md`), and one host requirement is pending for the slice (HOST-115, which `annexb-html-dda` closes; it takes HOST-320, the first number of the range 320 to 339 given to this slice). The design text is the coordinator's, from `for-coordinator.md`; no story waits for it.

What later slices take over: no entry of "What later slices take over" names slice 18. The findings of delivered waves that name it: the two `caller` cases of slice 2's wave 2 (`annexb-function-caller`), `trimLeft/reference-trimStart.js` and `trimRight/reference-trimEnd.js` of slice 3's wave 2 (`annexb-string-and-escape-functions`), `Array/from/iterator-method-emulates-undefined.js` of slice 6's wave 2 (`annexb-html-dda`), the refusal of the HTML-like comment of slice 1's wave 2 (`annexb-html-like-comments`), and the four class-element cases that call `__lookupGetter__` or `__lookupSetter__`, moved here by the close of slice 8 (`annexb-object-proto-and-accessors`). The case `test/annexB/built-ins/TypedArrayConstructors/from/iterator-method-emulates-undefined.js` stays in slice 18 (no line of `moves.tsv`): the close checks it once slice 13 is on the branch. This slice leaves to others: the statics of `legacy-regexp` (`RegExp.$1` and the rest, excluded by `conformance/test262/features.txt`), a real `caller` (the own property answers `undefined`; 13 cases of slice 19 need one and stay slice 19's), and the `yield` and `await` label checks before a function declaration (a backlog draft in `for-coordinator.md`). Seven cases of slice 19 name `IsHTMLDDA` and need `annexb-html-dda`.

## After slice 19

The operator's typed word of 2026-11-30, 00:31 CET, on the three groups of cases the
runner excludes ("Temporal 4,617 cases, ECMA-402 1,662, stage 3 2,591"): "for now ... we
will do that too later". So the three are excluded for now and are built after wave
big-4, each with a design of its own before its epic is drafted:

- `Temporal` (slice 20, `exclude-slice 20 temporal`): 4,617 cases, 9,234 runs.
- ECMA-402, `Intl` (slice 21, `exclude-slice 21 intl402`): 1,662 cases, 3,324 runs. This
  answers the "when" of open item A of the design: after slice 19.
- The stage 3 features (`x-stage3`): 2,591 cases, 5,008 runs.

The counts are the lines `test262-slice 20`, `21` and `x-stage3` of
`conformance/test262/expected.txt`. No epic of these three exists yet, and no story of
wave big-4 builds any part of them. The 112 cases of concurrent agents (`$262.agent`,
open item B) are not part of this word.

## Release `0.13.0` inside wave big-4

The operator's typed word of 2026-11-30, 11:12 CET, to the question whether the next release
is cut at the next join of wave big-4 or only when slices 13 to 19 are all closed: "A". A
was: release `0.13.0` at the join that holds slices 13, 15, 16 and 18; slices 14 and 19
follow in `0.14.0`.

- The join of the release holds: every unit of slice 13 corrected and merged; the unit of
  `story:the-tests-that-read-the-realms-room-hold-at-every-size-of-the-realm` and the unit
  of `story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm`
  (without them the lane `slow` is red); `story:await-using-declarations-run`; the closes
  of slices 13, 15, 16 and 18.
- The release is cut as `docs/releasing.md` says: from `main`, after the pull request of
  the wave branch at that join is merged, with a green `check` run and a green lane `slow`
  on its commit. The tag is made on the operator's order by the session that decides for
  the operator.
- Not in `0.13.0`: slice 14 (`SharedArrayBuffer`, `Atomics`, the job commands of the ESS
  target) and slice 19 (the five `staging-reread-*` stories). The unit of
  `story:shared-array-buffer`, built ahead on slice 13's ground, is merged after the
  release's join; `HOST-123` stays `pending slice 14` in `0.13.0`.
- The wave branch goes on after the release with slices 14 and 19.

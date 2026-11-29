---
format: aep.planning-md/3
id: story:staging-reread-after-slices-13-to-18
kind: story
status: archived
title: Re-read the 448 staging cases that wait for a feature of slices 13 to 18 and settle what still fails
summary: 'Five lists (13: 135, 14: 10, 15: 211, 16: 15, 18: 77) run after the closes of slices 13 to 18; reread.tsv groups a, b, c; order 2; 448 cases.'
relations:
- decomposes: epic:slice-19-staging
scope:
- confidence: cited
  path: docs/plan/slice-19/later-13.cases.txt
- confidence: cited
  path: docs/plan/slice-19/later-14.cases.txt
- confidence: cited
  path: docs/plan/slice-19/later-15.cases.txt
- confidence: cited
  path: docs/plan/slice-19/later-16.cases.txt
- confidence: cited
  path: docs/plan/slice-19/later-18.cases.txt
- confidence: inferred
  path: docs/plan/slice-19/reread.tsv
revision: 8
transitions:
- {from: "draft", to: "archived", at: "2026-11-29T22:12:13Z", actor: "agent:decomposer", revision: 8}
---
## Context

The epic asks every run of slice 19 to pass. Of the 455 cases of the slice that do not pass on `ce8b09cb`, 448 fail only because a feature of a slice delivered after 12 is missing: a case that names `ArrayBuffer`, a typed array, `Iterator`, `DisposableStack` or a `using` declaration, `WeakRef`, `$262.gc`, `Atomics`, or an Annex B name (`__proto__` accessor, `__defineGetter__`, `escape`, `substr`, a function's `caller`, a function declaration as an `if` clause, `<!--` comments, `RegExp.prototype.compile` and the others the scan lists) throws on the missing global or is refused by the parser "before slice 18". Those cases are given to this one story: it reads them after slices 13 to 18 are merged and settles what still fails.

Measured by the decomposition on `ce8b09cb` with the full run of that commit (`test262-slice 19 1072 1994 0 0 1072 617 453 2`; after the close of slice 12 took 9 passing cases out of the slice, 1,063 cases and 1,977 runs, 608 passing; the 448 below are unchanged by that): the scan `docs/plan/slice-19/scan.awk` (its head gives the commands; its assignment is `docs/plan/slice-19/scan.tsv`) reads the text of each failing case with comments taken out, its `features` and the harness files it includes, finds the tokens of each later slice (`parts`), and puts the case on the list of the last of its parts in the order of delivery. Five lists, one file each under `docs/plan/slice-19/`:

| list | cases | what the cases read |
|---|---|---|
| `later-13.cases.txt` | 135 | binary data: `sm/TypedArray` 91, `sm/Math` 17 (`Math.f16round` and the typed-array shell), `sm/extensions` 8, `sm/ArrayBuffer` 5, `sm/Reflect` 3, `sm/DataView` 3, `sm/Array` 3, `sm/Symbol` 2, `Uint8Array` base64 1, `sm/object` 1, `sm/generators` 1 (every one reads slice 13 and no later slice) |
| `later-14.cases.txt` | 10 | shared memory: `Atomics` and `SharedArrayBuffer` (`built-ins` 3, `sm/TypedArray` 2, `sm/Atomics` 2, `sm/Reflect`, `sm/Proxy`, `sm/class` 1 each) |
| `later-15.cases.txt` | 211 | `sm/Iterator` 164 (iterator helpers) and `explicit-resource-management` 47 |
| `later-16.cases.txt` | 15 | weak references: the 15 with the feature `host-gc-required`; 10 fail first on `$262.gc` (slice 16 adds it to the runner), 5 first on `ArrayBuffer` or `Uint8Array` (slice 13) |
| `later-18.cases.txt` | 77 | Annex B: `sm/regress` 16, `sm/extensions` 11, `sm/lexical-environment` 10, `sm/RegExp` 8, `sm/Function` 6, `sm/Iterator` 4, and others; 66 read slice 18 only, 7 read 13 and 18, 4 read 15 and 18 |

A case that reads several parts is on the list of the last, so it can first pass only when every slice it reads is in. No case of slice 19 reads a tail call (`tcoHelper.js` or the feature), so slice 17 has no list. The lists are disjoint from the lists of the other stories and of the close (`docs/plan/slice-19/lists.sh`).

The scan is a reading of tokens, not a proof that the case passes once the slice is in. Some cases will fail on something else once the first failure (the missing feature) is gone; that is what this story finds.

## Domain relations

- None new.

## Change

This story starts when the stories of slices 13, 14, 15, 16 and 18 that the lists name are merged: the coordinator adds the `depends_on` edges to the closes of those slices when the branches meet (their ids are in the plans of those slices, not on this branch), and to nothing of slice 17. A test written first makes no sense here: the failing state is the five lists on the join.

- Measure: the coordinator makes the full run of the join in parts and copies its run lines to `.out/test262-base/runs.tsv`; the unit makes five part runs, one per list (`sh docs/plan/slice-19/part.sh "$CHECKOUT" .out/test262-part-<n> docs/plan/slice-19/later-<n>.cases.txt`, then `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part-<n> --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part-<n>/runs.tsv > .out/test262-part-<n>/lines.txt`, each one pool job and each started once, in the background) and reads `sh docs/plan/slice-19/check.sh docs/plan/slice-19/later-<n>.cases.txt .out/test262-base/runs.tsv .out/test262-part-<n>/runs.tsv` for each (it prints each run that still fails with its first failure).
- For each case that still fails, the unit reads its first failure and its text and puts it in one of three groups in `docs/plan/slice-19/reread.tsv` (new; five tab-separated fields: path, group `a`, `b` or `c`, the first failure, the file or function the fix is in, and for group `c` the id of the story the coordinator drafted, else empty): (a) one defect in one place (one builtin, one parser rule, one compiler arm): the unit fixes it in this story, the failing case being the test, with a language script under `crates/swell/tests/language/` only where test262 does not hold the behaviour; (b) a defect of the feature of a slice 13 to 18 that its own cases do not reach: the unit fixes it too if it is one place, and names it in the report with the slice; (c) a failure that needs a design decision or more than one place: the unit stops on it and reports it with its first failure; the coordinator drafts a story for each kind (a new story is a draft of the plan, not the unit's) and the close waits for them.
- A fix goes where the failing code is, in a file the unit names; the files the other stories of slices 13 to 18 write are the join's, so the unit reads them as they are on its base. The unit does not move a case by a rule line and does not edit `docs/design/` (a text it needs goes into `for-coordinator.md` in its scratch directory).
- A case that now passes needs nothing from this story. A case of the five lists that a later slice's close takes into its own slice by a rule line `dir <file> <slice>` (the passing cases of slice 19 come in to the slices delivered before 19 by section 12, "A case that comes into a slice from one delivered later") leaves slice 19: the close of that slice puts the case on `docs/plan/slice-19/left.tsv`, and `lists.sh` accepts it there.

Rules this story carries: no `unsafe`, no third-party crate and no panic (no `unwrap`, `expect` or unchecked indexing); a test runs at most 60 s and the gate's test steps at most 120 s; a pool job ends after 10 minutes unless it names its time with `slot --timeout` (at most 30 minutes; a part run of one list is one job, a list that does not end in the job is split by halves of its list); a script that only measures or waits runs without the `slot` prefix; one integration-test binary per crate; an expensive product is made once, never per test; no Python in anything committed. New tests: as few as the fixes need, only for what test262 does not hold, each under 1.5 CPU seconds alone, the count stated in the report (0 if every case passes by the slices alone).

## Requirements

No host requirement is pending for slice 19. If a fix needs a new requirement the unit takes the next free number from 340 to 349 and names it.

Writes: `docs/plan/slice-19/reread.tsv` (new), and the engine files the fixes of group (a) and (b) need, each named in the report (the insertion point in each shared file: after the last variant, arm or function of the same kind, as the other units of the wave add). Order 2, after every other story of slice 19 that the coordinator has merged and after the closes of slices 13, 14, 15, 16 and 18; it cannot start before the closes of those five slices are merged. Not written: `conformance/test262/`, `docs/`, `crates/test262`, the lists of `docs/plan/slice-19/` and its scripts.

Needs of other slices (also in the report): slice 13, the typed arrays, `ArrayBuffer`, `DataView`, `Math.f16round`, base64 and hex of `Uint8Array`, `detachArrayBuffer`, and the harness files `sm/non262-TypedArray-shell.js`, `sm/non262-Math-shell.js`, `testTypedArray.js`, `resizableArrayBufferUtils.js`, `detachArrayBuffer.js` working in the runner; slice 14, `Atomics` and `SharedArrayBuffer`; slice 15, the iterator helpers and `explicit-resource-management` (`DisposableStack`, `AsyncDisposableStack`, `SuppressedError`, `using`, `await using`); slice 16, `WeakRef`, `FinalizationRegistry` and `$262.gc` in the runner; slice 18, Annex B (the accessor `__proto__`, `__defineGetter__` and the others, `caller` and `arguments` of functions, `escape`/`unescape`, `substr`, the HTML methods of `String.prototype`, `trimLeft`/`trimRight`, `getYear`/`setYear`/`toGMTString`, `RegExp.prototype.compile`, `$262.IsHTMLDDA`, HTML-like comments, a function declaration as an `if` clause, a labelled function declaration, an initializer in a `for-in` head, the function-in-block rules of B.3.3).

## Acceptance

With the full run of the join (the coordinator's) at `.out/test262-base/runs.tsv` and the five part runs of the unit after its fixes: for each `<n>` in `13 14 15 16 18`, `sh docs/plan/slice-19/check.sh docs/plan/slice-19/later-<n>.cases.txt .out/test262-base/runs.tsv .out/test262-part-<n>/runs.tsv` exits 0 (over the base run of the decomposition, restricted to each list, it exits 1 and prints one `failing` line for each run: 135, 10, 211, 15 and 77 cases); or every case that still fails is on a line of `docs/plan/slice-19/reread.tsv` in group (c) with a story id of the coordinator's in its last field, and `awk -F'\t' '$2 == "c" && $5 == ""' docs/plan/slice-19/reread.tsv | wc -l` prints `0`. `sh docs/plan/slice-19/lists.sh .out/test262-base/runs.tsv` exits 0 on the join (no case left the lists). `awk -F'\t' '$5 == "Budget"' .out/test262-part-<n>/runs.tsv | wc -l` prints `0` for each list. The report gives the three group counts and, for group (c), each first failure; and the wall seconds of each part run.

## Out of scope

The features themselves (slices 13 to 18); the four defects and budgets of `story:optional-chain-evaluation-defect`, `story:function-declaration-named-like-a-destructured-parameter`, `story:string-length-limit-before-the-memory-budget` and `story:a-script-of-millions-of-statements-fits-the-memory-budget`; the three cases of `docs/plan/slice-19/close-decided.cases.txt`; moving a case by a rule line; the 608 passing cases (the close's).

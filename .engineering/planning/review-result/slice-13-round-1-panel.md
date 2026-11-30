---
format: aep.planning-md/3
id: review-result:slice-13-round-1-panel
kind: review-result
status: active
title: 'Slice 13, round 1: the four plan critics and the read of the revision'
relations:
- reviews: story:array-buffer
- reviews: story:data-view-get-and-set
- reviews: story:data-view-ground
- reviews: story:float16-and-element-codecs
- reviews: story:slice-13-conformance-close
- reviews: story:typed-array-callback-methods
- reviews: story:typed-array-fill-copywithin-reverse
- reviews: story:typed-array-find-methods
- reviews: story:typed-array-from-and-of
- reviews: story:typed-array-ground
- reviews: story:typed-array-map-and-filter
- reviews: story:typed-array-search-and-join
- reviews: story:typed-array-set
- reviews: story:typed-arrays-in-other-builtins
- reviews: story:typed-array-slice-and-subarray
- reviews: story:typed-array-sort-and-copies
- reviews: story:uint8-array-base64-and-hex
revision: 1
---
## What was read

The draft stories of slice 13 (binary-data) on the plan branch, read once by the four plan
critics on 2026-11-29; the decomposer revised on their findings (head `d232ac94` of the
plan branch) and the coordinating session read the revision.

## The scope critic

approve

No finding is blocking. All 3,066 cases are on exactly one list, and everything slices 14, 16 and 19 need from this slice has an order 1 or 2 story, except two items in finding 5.

Findings

1. note, `set`, Q1. `typed-array-ground` (705 cases) is not too large for one implementor.
   - Precedent: `story:module-syntax-and-early-errors` ran 988 cases in one story (`docs/plan/wave-big-3.md` line 42).
   - Cut by directory, from the ground list: `TypedArrayConstructors/internals` 212, `ctors` 88, `ctors-bigint` 85, per-type directories about 105, `prototype/` 18, accessors 59 (`length` 17, `byteLength` 17, `byteOffset` 15, `buffer` 11), `Symbol.toStringTag` 16, iteration 58 (`values` 20, `keys` 18, `entries` 18, `Symbol.iterator` 2), `ArrayBuffer` 28, a few top-level files.
   - A split into constructors and internals, then accessors and iteration gains nothing. The accessors are read by every `testTypedArray.js` case (`.length`, `.buffer`), so the second story would still block order 3.
   - The one clean cut that gains parallel time is the iteration group. Move `values`, `keys`, `entries`, `@@iterator` (58 cases) and the `next` arm in `crates/swell/src/builtins/iterator.rs` into an order-3 story. No order-3 case needs them.
   - Keep option A unless the coordinator wants that cut.

2. note, `float16-and-element-codecs` and `typed-array-callback-methods`. `test/built-ins/Math/f16round/value-conversion.js` is on the wrong list.
   - Evidence: `grep f16round/value-conversion docs/plan/slice-13/scan.tsv` gives key `typed-array-callback-methods`, parts `callbacks,f16`, evidence `callbacks call .forEach(`.
   - The case calls `values.forEach(...)` on a plain array from `byteConversionValues.values`, and uses no typed array.
   - Effect: the only case that checks `Math.f16round` values is not in the f16 story's part run (4 cases, all property checks). A codec defect would show up only after order 3.
   - Settle by moving the case to the f16 list (4 becomes 5, callbacks 255 becomes 254; the sum stays 3,066), and adjust the counts in both stories, the close's sum and the scan rule.
   - Cause: `scan.awk` only discounts receivers `Array.`, `Reflect.`, and so on, and `]`. A variable receiver counts as a typed array. 75 cases have `call .x(` as their evidence, 45 of them in the joint list.
   - No case is lost, because the close checks the 68 joint cases. The joint list is larger than needed.

3. note, `slice-13-conformance-close`, joint list, case `test/language/statements/class/subclass/builtin-objects/ArrayBuffer/regular-subclassing.js`. It is routed to joint (`ab,other,slicesub`) because `ab.slice(0, 1)` at line 23 is read as a typed array `slice`.
   - The call is ArrayBuffer's own `slice`, which `array-buffer` builds. The scan exempts `.slice(` only inside `built-ins/ArrayBuffer/`.
   - Effect: it waits for the close instead of `typed-arrays-in-other-builtins`. Settle by moving it to that list, or by naming it in the close as an ArrayBuffer `slice` case.

4. note, `slice-13-conformance-close`, "Writes" against "Out of scope". Writes allows a fix only in `typed_array/*.rs`, `data_view/*.rs` and `array_buffer/*.rs`. Out of scope allows "a file of a story of this slice".
   - Four joint cases carry the part `other`: `Array/prototype/concat/Array.prototype.concat_small-typed-array.js`, `Array/prototype/reduceRight/resizable-buffer.js`, `Array/prototype/toLocaleString/resizable-buffer.js`, and the class `regular-subclassing.js` of finding 3. A defect in them can be in `builtins/array`, `object/ordinary.rs` or `ops`.
   - Settle by adding "the files of `story:typed-arrays-in-other-builtins`" to the close's Writes.

5. note, `array-buffer` and `typed-array-ground`, needs of slice 14 (`shared-array-buffer.md` lines 39-44, `atomics-object-and-element-access.md` lines 34-40).
   - Built by order 1 or 2: the buffer record and byte length (`array-buffer`); `ToIndex` and the species path (`array-buffer`); the typed array record, `validate_typed_array`, out-of-bounds and length (`typed-array-ground`); raw `read_bytes` and `write_bytes` plus the codecs.
   - Not built by any story: the predicate IsSharedArrayBuffer. `grep -n 'IsSharedArrayBuffer\|is_shared' story/array-buffer.md story/typed-array*.md story/data-view*.md` prints nothing.
     - Slice 14's story says it will add the predicate and edit every site in the stories of slice 13. A one-line `Agent::is_shared_array_buffer(ObjectRef) -> bool` returning false, owned by `array-buffer` (order 1) and called at the clause sites, would shrink that edit. Slice 14 does not require it.
   - Not built under one name: GetValueFromBuffer and SetValueInBuffer as `(buffer, byte_index, ElementType, little_endian)`. Slice 14 asks for that form.
     - `typed-array-ground` has `typed_array_element_get` and `typed_array_element_set` taking `(ta, index)`. `data-view-get-and-set` writes its own `get_view_value`.
     - Naming one pair in `typed-array-ground` (or `array-buffer`), called by the typed array, DataView and later Atomics, removes the Q4 duplicate for the commonest helper.
   - Neither is blocking, because slice 14 states how it copes.

6. note, `typed-array-ground`, `typed-arrays-in-other-builtins`. The 10 cases of `built-ins/ArrayIteratorPrototype/next` (parts `other,ta`, or `other,ab,ta` for `detach-typedarray-in-progress.js`) are on the other-builtins list. They are the direct check of ground's `iterator.rs` change. Ground's own `values`, `keys` and `entries` cases exercise the same `next`, so ground can check it. Moving the 10 cases to ground's list is optional; the scan assigns by directory (`other dir`).

7. note, `float16-and-element-codecs`, wording. The story says `encode_bigint` uses `BigInt::as_int_n` and `as_uint_n`. On the base they are free functions, `as_uint_n(bits, &BigInt, &mut Counter) -> Result<BigInt, Alloc>` in `crates/num/src/bigint/bitwise.rs`, and need a `Counter`. The codec signature has no counter. This is the design critic's lane. I name it so the implementor reads the signature first.

Checked and right
- Counting (point 1):
  - `sh docs/plan/slice-13/lists.sh .out/test262-base/runs.tsv` prints `slice 3066 lists 3066 incoming 0`.
  - The list files sum to 3,066 (705+448+255+224+173+172+165+152+147+139+111+101+78+71+68+53+4). No case is on two lists. Each story's summary matches its list's line count.
  - The 136 runs of the 68 joint cases and the 6,088 runs of the slice are as the close states.
  - `close-later.tsv` is empty. A `grep` of the ground, `array-buffer`, `data-view-ground` and f16 lists shows no method of another story called on a typed array. Harness files `testTypedArray.js` and `resizableArrayBufferUtils.js` call only plain-array methods.
- Joint cases and needs of later slices:
  - The 68 joint cases are typed-array methods called with a DataView or ArrayBuffer (22 `this-is-not-typedarray-instance`), two methods in one case, and base64 with a callback method. Each needs only code that some story builds.
  - The epic's open question about the 39 features is answered in the close's Context.
  - Slice 16's 2 cases (`Map/valid-keys.js`, `Set/valid-values.js`) need only `new Int32Array([..])`, `new Uint32Array([..])`, `new BigInt64Array([..])` and `new BigUint64Array([..])` from the ground. Slice 19's sm shell needs `Float16Array`, the `%TypedArray%` prototype chain and `BYTES_PER_ELEMENT`, all in `typed-array-ground`.
  - Host numbers 230 to 232 are inside the range. HOST-11 and HOST-122 keep their numbers.

Open questions
- Q1: A, one story. If cut, move iteration, not accessors (finding 1).
- Q2: A. `RangeError` with the agent `Alive` matches the epic's acceptance 5 and the clause. Slice 14's story defaults to following what slice 13 does.
- Q3: A. The runner is a separate crate and needs a public detach.
- Q4: A for the byte copy and the merge sort. Name `get_value_from_buffer` and `set_value_in_buffer` once in `typed-array-ground` (finding 5).
- Q5: A, with the cost of the walk's parts measured at the close. The gate's test steps are at budget, so the close reports the total as well as the longest part.

Out of my lane: the parallel safety of the adjacent `ObjectKind` arms (`data-view-ground` before `ArrayBuffer`, `typed-array-ground` after it), and whether the `typed-arrays-in-other-builtins` Change ("each case that still fails…", scope inferred) is checkable.


## The acceptance critic

needs-revision

**Findings**

1. `typed-array-from-and-of`, `-search-and-join`, `-callback-methods`, `-find-methods`, `-map-and-filter`, `-slice-and-subarray`, `-set`, `-fill-copywithin-reverse`, `-sort-and-copies`, `uint8-array-base64-and-hex`, the Acceptance sections. Blocking. No story names the command that makes `<runs after>`.
   - Evidence: `grep -c swell-test262` and `grep -c -- --runs` give 0 for all 17 stories. The Acceptance only says "part.sh ..., then check.sh ... <runs after>".
   - Slice 12 names it: `bigint-constructor-and-prototype.md:76` gives `cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design ... --features ... --runs .out/test262-part/runs.tsv`.
   - `task test262` on a part would fail on the design comparison.
   - No acceptance states the state before the work. Over the base restricted to a list, every case fails (my recount: 3,066 of 3,066, 2,995 first-failing on "is not defined"), but only Context says so.
   - To settle: one sentence in each story with the runner command and a `--runs` path, plus "over the base run restricted to the list `check.sh` prints N `failing` lines and exits 1".

2. `uint8-array-base64-and-hex`, Change "Tests" (line 38). Blocking. The test passes when `fromBase64` charges nothing.
   - The test is `Uint8Array.fromBase64("A".repeat(2 ** 22))` under a step budget of 2^20.
   - `transform.rs:289-291` says `append_again` charges "a step per code unit". So `"A".repeat(2**22)` spends 2^22 steps and ends in `Terminated(StepBudget)` before `fromBase64` runs.
   - To settle: pass the string in as a host global (as HOST-181/182 do), or build it in a first entry under a larger budget, then call under 2^20.

3. The step-budget tests of the other order-3 stories and of `typed-array-ground`. Note. The same flaw is possible.
   - Each builds the array in the same entry and budget as the call, for example `new Uint8Array(2 ** 24).slice()` under 2^16 and `new Uint8Array(2 ** 22).sort()` under 2^20.
   - No story fixes the step charge of the allocation or zero-fill of `new TA(n)`. `array-buffer` charges per 64 bytes for slice/transfer/resize only. At 2^24 bytes that is 2^18 steps, over the slice test's 2^16.
   - Settle: build in a first entry, assert `Normal`, then call. Or state that construction charges at most N steps.

4. `scan.awk` (rule "a call .name( of the text"), `scan.tsv`. Blocking. A call on a plain identifier counts as a call on a typed array. This puts cases on stories whose unit cannot fix them, and pushes cases to `joint`.
   - `scan.tsv:2649` puts `TypedArrayConstructors/internals/DefineOwnProperty/key-is-not-canonical-index.js` on `typed-array-callback-methods`. Its `keys.forEach` is on a plain array. 21 callbacks-list cases have no `dir` evidence, and 20 of them are ground-only (Delete, Get, Set, HasProperty, ctors).
   - `Math/f16round/value-conversion.js` (`values.forEach`, plain array) is on callbacks, not `float16-and-element-codecs`. A defect in `f16round` or the codecs fails a unit that writes only `callbacks.rs` and the test file.
   - Joint false positives, from my grep of the receivers of the 68 joint cases: 10 `DataView/.../set*/set-values-return-undefined.js` (`values.forEach`) belong to `data-view-get-and-set`. About 10 `Uint8Array/fromBase64|fromHex|setFromBase64|setFromHex` cases (`illegal.forEach`, `cases.forEach`) belong to `uint8-array-base64-and-hex`. `sort/comparefn-calls` (2), `copyWithin/bit-precision` and the `this-value-invalid` cases are the same.
   - These cases are not lost, but no story gates them. The close finds the defects late.
   - Settle: re-scan with a receiver rule (identifier bound to an array or literal names no part), regenerate lists and counts, and move `Math/f16round/value-conversion.js` to the float16 story (4 becomes 5, callbacks 255 becomes 254).

5. The 11 order-3 stories and `typed-arrays-in-other-builtins`, Change "Shared files". Blocking. There is no way for a unit to fix a ground defect.
   - Ten stories read the contract in `builtins/typed_array/create.rs` and `object/typed_array.rs`. All are "read and not changed". `typed-arrays-in-other-builtins` says only "goes back to the ground story that wrote the function".
   - A defect in `typed_array_species_create`, `validate_typed_array` or an internal method shows up in 5 or more units at once. Each unit's acceptance cannot be met inside its writes. Units that patch it themselves would collide without warning.
   - Settle: one rule in the stories. Either a ground defect is reported to the coordinator and fixed once on the wave branch before the others rebase, or one named unit may edit `create.rs`/`typed_array.rs` for it.

6. `slice-13-conformance-close`, "The realm walk" and Acceptance. Blocking. The CPU bound is stated one way and the file states it another way.
   - The close says "at most 1.5" for the longest test of `builtins_symbol_values`, in "CPU seconds alone", with no mode.
   - `builtins_symbol_values.rs` (`WALK_PARTS` comment) states 1.2 default, 1.6 collect at the gate count and 2.0 at the full count, and says `the_realm_places_file_equals_the_walk` over 1.2 is a defect. `MOST_PARTS` is 8, and past 8 "the walk is a defect that gets a story".
   - The close's escape is "raise `WALK_PARTS`", with no outcome past 8.
   - `docs/plan/wave-big-2.md:601-606`: two gates of one base read 294.0 and 476.5 CPU seconds on the build node, so a CPU cut could not be shown. A "before slice 13" reading needs a base build and the same load.
   - The ground story's Change asks for each part at each number from 2 to 8 in three cells, which is 21 readings per part.
   - Settle: state the three cells as the file does. Make the CPU readings reported figures and the acceptance "the gate's tests pass at the committed `WALK_PARTS`". Name what the close does when 8 parts are not enough (report and file the story, Q5 option B).

7. `float16-and-element-codecs`, Change (`encode_bigint`). Note, out of my lane. It names `BigInt::as_int_n` and `as_uint_n`. The tree has `swell_num::bigint::bitwise::as_int_n(bits, &BigInt, &mut Counter) -> Result<BigInt, Alloc>` (`bitwise.rs:275`). That needs a `Counter` and is fallible, which the stated `Option<()>` signature does not carry. `pub mod float16` after `fmath` is also not alphabetical.

8. `data-view-get-and-set` and the method stories. Note. Of 68 joint cases, 23 are `*/this-is-not-typedarray-instance.js` (method plus DataView). The method stories depend on `typed-array-ground` only, but their base after order 2 holds `data-view-ground`. Adding `depends_on: story:data-view-ground` to the method stories lets them gate those 23 cases. Without it the cases stay on the close.

**Checked and found right**
- Recounts: all 17 case counts against the lists, 3,066 and 6,088 runs in the base run, the 3,066 sum, `lists.sh` printing `slice 3066 lists 3066 incoming 0` with exit 0, and `expected.txt:235` and `engine.md:3905`.
- Guard lists: 8,268 cases (3,012 + 739 + 3,781 + 736), all passing on the base, none in slice 13, none on two lists. The close's 136 joint runs, and the 0 and 2 `git grep` lines.
- I read the Acceptance of all 16 stories and the close in full, and the Change of `array-buffer`, `float16-and-element-codecs`, `typed-array-ground`, `data-view-ground`, `typed-array-set`, `typed-arrays-in-other-builtins` and the close. For `data-view-get-and-set` I read the Acceptance and the Change tail; I did not read the Change of the other order-3 stories in full.
- Not recounted: the cases of the harness includes beyond the grep of `testTypedArray.js`, `resizableArrayBufferUtils.js`, `byteConversionValues.js`, `nans.js` and `detachArrayBuffer.js` for method names (none found). Also not scanned: a method reached by `getOwnPropertyDescriptor(TA.prototype, "fill")` outside brackets. A grep for `.name` without a call or `["name"]` outside each story's own methods found only 4 hits, none a real need.
- Point 2: a unit whose base lacks the ground cannot meet its acceptance. Every list case fails on the base and the harness builds typed arrays. Cases that read another order-3 method have an owner (`close-joint`, 68), but see 4 and 8 for the misassigned ones.
- Point 3: the per-test 1.5 CPU second bound is `AGENTS.md`'s own rule (default mode 1.5, collect 2, full count 2.5) and a unit can measure it. The stories state 1.5 in both modes. The finding on CPU time is 6.

**Open questions**
- Q1: A. One story is checkable, since it is one list, one part run and 1,392 runs.
- Q2: A. `host-interface.md:180` already lists `RangeError` from the buffer and typed array constructors.
- Q3: A. The runner crate can reach detach only through the public API.
- Q4: A, with finding 5 settling the rule for `create.rs`.
- Q5: B if 8 parts are not enough. A is only what the unit can do up to `MOST_PARTS` (see 6).

Not run: build, test and pool jobs. Scratch files are under `<scratch>/wave4/plan-13/crit-acc-*.out`.


## The design critic

needs-revision

Findings (S = story under `.engineering/planning/story/`):

1. blocking. S/array-buffer.md:61 and :73 (also S/typed-array-ground.md:60, HOST-232). An allocator refusal cannot become a `RangeError` with the helpers the story names.
   - Evidence: `Agent::new_charged_vec` and `reserve_vec` call `self.terminate(Termination::MemoryBudget)` when `try_reserve_exact` fails (`crates/swell/src/heap/accounting.rs:410-446` and `:479-498`).
   - The story says "a refusal by `Vec::try_reserve` is the same `RangeError`" and tests it in `an_allocator_refusal_is_a_range_error_not_an_abort`. With those helpers that test sees `Terminated(MemoryBudget)`.
   - A `try_reserve` call outside `ChargedVec` is the call the clippy `disallowed_methods` list rejects (the `expect` sits in accounting.rs).
   - `heap/accounting.rs` is in the scope of neither array-buffer nor typed-array-ground.
   - `ChargedVec<u8>` has no `resize` or zero-fill. Only `extend_from_slice` and `extend_counted` exist. The story says nothing on how `new ArrayBuffer(n)`, `resize` growth or `new TA(n)` zero-fill. It also lists no step charge for the constructor's fill, only for `slice`, `transfer` and `resize`.
   - Settle it: array-buffer adds `heap/accounting.rs` to its scope and writes one fallible variant (`try_new_charged_vec` and a zero-fill, answering `Result<_, OverBudget>`). Ground calls that variant. Name the variant, the zero-fill and the step unit for the constructor's fill.

2. blocking. S/typed-array-ground.md:60 (the `create.rs` contract) and the "Shared files" bullet of each order-3 story (e.g. S/typed-array-set.md:37).
   - `create.rs` is the one surface that ten parallel stories read. It is written once, untested, and the stories forbid editing it.
   - No case of the ground list and none of its 2 tests exercises `typed_array_species_create`, `typed_array_create_from_constructor` or `typed_array_create_same_type`. `new TA(typedArray)` no longer reads species, and `Symbol.species` is only the getter. Only `map`, `filter`, `slice`, `subarray`, `from`, `of` and `toSorted` reach them.
   - The stories say a defect "goes back to the ground story". That story is merged before order 3 starts, so the rule cannot be followed. Two order-3 stories that each find a defect will both edit `create.rs` with no warning.
   - Settle it: either ground gets one test per contract function (a script calling each with a species constructor that returns a short array, a wrong type and the same object), or every order-3 story gets this rule: "a defect in `create.rs` is fixed by the story that finds it, by the smallest change, named in the commit, and the later-merged story rebases".

3. note. S/array-buffer.md:62 and S/typed-array-ground.md:58 (the byte copy). Q4: one helper is cheaper than four copies.
   - `slice_subarray.rs`, `set.rs` and `fill_copy_reverse.rs` each write a chunked 64-byte copy. array-buffer already writes "the byte copy of `slice`" for `slice` and `transfer`.
   - `read_bytes -> Option<&[u8]>` borrows the agent while `write_bytes` needs `&mut`, so each copy must go through a 64-byte stack chunk. `set` (same buffer), `copyWithin` and `slice` (a species result that is the same buffer) overlap, so each must pick the memmove direction. That is a subtle thing to write three times.
   - Fix: array-buffer's `object/array_buffer.rs` adds `Agent::copy_data_block_bytes(src, src_at, dst, dst_at, count)` (CopyDataBlockBytes, memmove semantics, one step per 64 bytes, no `unsafe`). The three stories call it.

4. note. S/typed-array-ground.md:60. The story states no cost for `typed_array_element_get` and `typed_array_element_set`.
   - One element access is: 1 step per internal method (line 58, decision 3), 1 step per element in each method loop (every order-3 story), and nothing said for the helpers.
   - Fix: state "the helpers charge no step; the caller's loop and the internal methods charge one". This prevents zero or double charging.

5. note. S/float16-and-element-codecs.md (Change, `element.rs` bullet).
   - `BigInt::as_int_n` does not exist. `as_uint_n` and `as_int_n` are free functions taking `&mut Counter` and returning `Result<BigInt, Alloc>` (`crates/num/src/bigint/bitwise.rs:247` and `:275`).
   - `ElementNumber` is never defined.
   - `core` on `x86_64-unknown-none` has no `round`. `fmath.rs` has no ties-to-even, so `Uint8Clamped` must be integer arithmetic on the bits.
   - Fix: `encode_bigint` takes the low 64 bits from `limbs()` and `is_negative()` with no allocation, and `decode_*` answer `u64` or `i64`. Swell makes the BigInt with `Agent::new_bigint`, which is charged. Define `ElementNumber`.

6. note. S/typed-array-ground.md:58 and S/array-buffer.md:62. Both write `mod typed_array;` and `mod array_buffer;` private.
   - `object/mod.rs:39-61` declares every sibling `pub(crate) mod`.
   - Builtin code cannot name `TypedArrayWitness` or `ArrayBuffer` through a private module.
   - `typed-arrays-in-other-builtins` would have to edit `object/mod.rs`, which no story of the slice may write.
   - Fix: say `pub(crate) mod`, `pub(crate)` fields on the records and witness, and `pub(crate)` on the `create.rs` functions and stubs. `data_view/get_set.rs` and the other-builtins story reach `read_bytes` and `write_bytes` from outside `builtins/typed_array`, so `pub(super)` is not enough.

7. note. S/array-buffer.md:69. `Cx::detach_array_buffer(..) -> Completion<()>` breaks the convention.
   - Every `Cx` method that takes a handle returns `Result<Completion<_>, HostError>` (`get_property`, `delete_property_or_throw`, `conformance/host/surface.txt:473`).
   - Use `Result<Completion<()>, HostError>` in the code, the surface line and HOST-230.

8. note. S/array-buffer.md:61, :73 (Q2). The record is written as unboxed (`Option<ChargedVec<u8>>`, `Option<usize>`, `Value`).
   - Other large kinds are boxed (`Collection`, `WeakCollection`). An unboxed record may widen every object slot in the arena. That moves `heap_bytes()` readings and `BINDINGS_REALM_HEAP_BYTES` (`host/limits.rs`, not in scope).
   - I could not measure this without a build.
   - Fix: say `Box<ArrayBuffer>`, or require the implementor to report `size_of::<ObjectKind>()` before and after.

9. note. S/array-buffer.md:71 and slice 14 (`swell-plan-slice-14`, `story:shared-array-buffer`).
   - "Decision 3's unit for a bulk copy" is not in `engine.md`. Decision 3 (lines 836-846) gives per-code-unit units only. Name it as this story's unit.
   - slice 14 charges SAB `slice` per 4,096 bytes. Slice 13 charges `ArrayBuffer.slice` per 64.
   - slice 14 makes a refused `grow` charge `Terminated(MemoryBudget)`. Slice 13 makes a refused `resize` a `RangeError`.
   - slice 14 needs one crate-private `is_shared_array_buffer(obj) -> bool` that answers false here. Without it, slice 14 edits each site inline.
   - The shared flag as a `shared: bool` on the record is cheap only if `AllocateArrayBuffer` is the sole constructor of the record. Say so.
   - Coordinator: give both slices one unit and one rule for the over-budget path.

10. note. S/typed-array-ground.md:61 and :65 ("no two stories add at one line of `realm_places.txt`"). This is false for git.
   - All ten stubs are empty on each story's base, so all ten insert at the same anchor. The same holds for the sizes line of `builtins_symbol_values.rs`.
   - It stays harmless because both files are generated and the join regenerates them. Reword it so no implementor spends time on the conflict.

11. note. S/array-buffer.md:64 and S/typed-array-ground.md:61. The `#[expect(dead_code)]` on the empty enums may not fire. The variants `BuiltinId::TypedArray`, `BuiltinId::DataView` and `TypedArrayBuiltin::From` and the like may be what rustc flags. An unfulfilled `expect` is a warning, so clippy would fail. I could not check this without a build. Tell the implementor to place each `expect` where `slot task clippy` reports it.

What I checked and found right:
- Counts: the 3,066 sum, the 17 list line counts and `lists.sh` (`slice 3066 lists 3066 incoming 0`).
- Each order-3 story owns exactly one source file plus one test module.
- The insertion points of data-view-ground and typed-array-ground sit on opposite sides of `ArrayBuffer`.
- The graph has no cycle and is not a chain.
- Element codecs and byte copies fit `forbid(unsafe_code)` with `get`, `get_mut`, `copy_from_slice` and a 64-byte stack chunk; no outside crate is needed.
- The harness files read no typed-array method beyond the ground.

Open questions:
- Q1: A, one story. Every order-3 case reads the constructors, `length` and the harness. Only the iteration functions are separable, and `from` and `for-of` need them. B gains no parallel work.
- Q2: A. `engine.md:2290` already lets `new ArrayBuffer` and the typed array constructors answer `RangeError`, and `resize` takes the same script-sized argument. This holds only if finding 1 is fixed.
- Q3: A. B is impossible: the runner is the separate crate `swell-test262` and `ObjectKind` is crate-private. Use the signature of finding 7.
- Q4: B for the byte copy (finding 3). A for the merge sort: only `sort_copies.rs` writes it, and it duplicates nothing inside slice 13.
- Q5: A. The close already measures it, and `WALK_PARTS` is a constant plus a regenerated file.

Out of my lane:
- The acceptance of S/typed-array-slice-and-subarray.md may pass for the wrong reason. If `new Uint8Array(2 ** 24)` charges its zero-fill, the budget of 2^16 ends the run before `slice` is called.
- `lists.sh` ran, writing nothing. `validate` prints `valid`.

```findings
- {file: ".engineering/planning/story/array-buffer.md", line: 61, category: design, severity: blocker, verdict: needs-revision, origin: introduced, message: "an allocator refusal cannot be a RangeError through new_charged_vec and reserve_vec (they terminate), heap/accounting.rs is in no story's scope, and ChargedVec has no zero-fill; the story names no fallible variant, zero-fill or step charge for the constructor"}
- {file: ".engineering/planning/story/typed-array-ground.md", line: 60, category: design, severity: blocker, verdict: needs-revision, origin: introduced, message: "create.rs is the one shared surface of ten parallel stories, three of its six functions have no case or test in ground, and the stories forbid editing it while sending defects back to a merged story; add a test per function or a rule that the finding story fixes it"}
- {file: ".engineering/planning/story/typed-array-slice-and-subarray.md", line: 34, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "the chunked byte copy with memmove direction is written in slice_subarray, set and fill_copy_reverse and beside array-buffer's own copy; one copy_data_block_bytes in array-buffer would serve all"}
- {file: ".engineering/planning/story/typed-array-ground.md", line: 60, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "the step cost of typed_array_element_get and typed_array_element_set is not stated, so a loop may charge zero or two steps per element"}
- {file: ".engineering/planning/story/float16-and-element-codecs.md", line: 38, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "BigInt::as_int_n does not exist (free functions with a Counter that allocate), ElementNumber is undefined, and Uint8Clamped has no core rounding; read the low 64 bits from limbs() and round on bits"}
- {file: ".engineering/planning/story/typed-array-ground.md", line: 58, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "mod typed_array; and mod array_buffer; are private while object/mod.rs declares every sibling pub(crate) mod; state pub(crate) mod, pub(crate) fields and pub(crate) create.rs functions"}
- {file: ".engineering/planning/story/array-buffer.md", line: 69, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "Cx::detach_array_buffer returns Completion<()> where every Cx method that takes a handle returns Result<Completion<_>, HostError>; fix the signature in code, surface.txt and HOST-230"}
- {file: ".engineering/planning/story/array-buffer.md", line: 62, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "the ArrayBuffer record is unboxed in ObjectKind where other large kinds are boxed, so it may widen every object slot and move BINDINGS_REALM_HEAP_BYTES (not in scope); box it or report the size"}
- {file: ".engineering/planning/story/array-buffer.md", line: 71, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "the 64-byte unit is cited to decision 3, which has none; slice 14 uses 4096 for SAB slice and a Terminated grow where this slice throws RangeError; add a crate-private is_shared_array_buffer returning false and one unit and rule for both slices"}
- {file: ".engineering/planning/story/typed-array-ground.md", line: 61, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "the claim that no two stories add at one line of realm_places.txt is false for git (ten stubs, one anchor); reword to say the generated files are regenerated on the join"}
- {file: ".engineering/planning/story/array-buffer.md", line: 64, category: design, severity: warning, verdict: needs-revision, origin: introduced, message: "expect(dead_code) on the empty stub enums may be unfulfilled or sit on the wrong item; tell the implementor to place each expect where clippy reports it"}
```


## The parallel critic

needs-revision

1. **blocking** — `typed-array-set`, `typed-array-slice-and-subarray`, `typed-array-fill-copywithin-reverse`, `typed-array-sort-and-copies`, `typed-array-from-and-of` (Change, "Shared files" bullet of each; close Change bullet 1; report Q4). Cited.
   - Each story says "A function two stories need is not shared: each writes its own copy in its own file." The close says the copy "stands as each story wrote it".
   - Stories declare private helpers as methods of `Agent`: `typed-array-set` has "`Agent::set_typed_array_from_array_like` ... (private to the file)", and `typed-array-find-methods` has `Agent::find_via_predicate`.
   - Two `impl Agent` blocks in two files that both define `fn <same name>` do not compile, whatever the visibility (E0592, duplicate definitions). Each implementor builds alone and sees green. The error appears only on the join.
   - The byte-chunk copy (`set`, `slice`, `copyWithin`), the relative-index clamp (`slice`, `subarray`, `fill`, `copyWithin`) and the merge sort will be written in several files under the same obvious names. `create.rs` of the ground offers none of them.
   - Settle it either way. (a) Every order-3 story, or the ground's `create.rs` module comment, says a helper outside the contract is a free `fn` in the story's own file, or an `Agent` method prefixed with the file's name. (b) The ground lays the relative-index clamp and the 64-byte chunk copy in `create.rs` (Q4 B).

2. **note** — order-3 set, collisions that remain:
   - `crates/swell/tests/fixtures/realm_places.txt` and the `sizes` line plus its comment number in `builtins_symbol_values.rs`: 11 stories write both (the 10 method stories and `data-view-get-and-set`; `typed-arrays-in-other-builtins` only if a fix adds a function).
     - The `install` stubs add no place line, so neighbouring stories insert adjacent line blocks with no unchanged line between. Git conflicts for certain.
     - Every story says "a conflict in them takes either side" and the coordinator regenerates, so it is named.
     - Regeneration is needed at each merge, not once at the end. The `sizes` assert fails on every intermediate merge until then.
   - `crates/swell/tests/main.rs`: 10 stories add two lines each (`#[cfg(...)]` plus `mod`) in the same sorted gap, between `strings...` and `typed_array_limits`. The stories say "generated, one line" but not that a conflict is settled by `sh taskfiles/test-main.sh write`, as they say for the other two generated files. Add that sentence.
   - `data-view-get-and-set` is the only one of the 12 that writes no `main.rs` line.

3. **note** — `typed-array-ground`, stub enums and `dead_code` (Change, "The ten stub files"). Inferred from rustc behaviour.
   - Each stub enum is empty and carries `#[expect(dead_code)]`, which its story removes. The variants `From(...)`, `Search(...)` and the others in `typed_array/mod.rs` are not constructed until their story fills the stub.
   - The stories say `mod.rs` is not edited by order 3. If the ground puts an `expect` on those variants, or on the enum as a whole, an order-3 story or the last one to land must edit `mod.rs`. If the `expect` goes unfulfilled, `-D warnings` fails on the join.
   - Settle it: the ground states where the dead-code allowance sits so that no order-3 story needs a `mod.rs` edit, and shows it builds warning-free.

4. **note** — `typed-array-ground` Change: the `mod from_of; mod search; ...` lines of `typed_array/mod.rs` are implied, never listed. The scope also lists `conformance/host/surface.txt`, though the story says "No public name of the host interface changes". Either list the ten `mod` lines or drop the scope entry.

5. **note** — `array-buffer`, shared anchors with other slices (ruling 6). Cited from the other plans and the running unit `swell-impl-weakref`.
   - `ObjectKind`, `KindTag` and `trace` "after the last variant" is `ModuleNamespace`. Slice 15's `iterator-constructor-helper-objects-and-from` says the same ("after the last variant of the enum"). Slice 16 puts `WeakRef` just before `ModuleNamespace`.
   - `BuiltinId`, `intrinsics.rs` and `global_object.rs` "after BigInt" is also where slice 14's `shared-array-buffer`, slice 16's `finalization-registry-and-cleanup-jobs` and slice 15's iterator ground add. Slices 14 and 16 name slice 13; this story names none of them.
   - Part e holds 2 groups on the base and this story makes 5. With the same four slices on one join it passes the nine-group limit. Say the join recounts and adds a part.
   - `crates/test262/src/host.rs` ("`$262.detachArrayBuffer` calling it") names no insertion point. The running `swell-impl-weakref` edits the file's head comment (the line `detachArrayBuffer (13), gc (16), IsHTMLDDA (18)`) and the `$262` member list of `install`, and slice 18 `annexb-html-dda` writes the file too. Name the member it follows and the comment line.
   - `HOST-122` is adjacent to slice 14's `HOST-123` in `requirements.txt`. `HOST-230` to `HOST-232` append at the end of the file, as slice 14's will.
   - `detach_array_buffer` is given as `-> Completion<()>`. The lines of `conformance/host/surface.txt` write `Result<Completion<()>, HostError>`. Match the file's form.

6. **note** — `typed-arrays-in-other-builtins` (question 2). The surface is inferred. The base runs cannot show it, because every case fails on "no ArrayBuffer".
   - The Change text "no story of slice 13 writes `ops/`" is false: `array-buffer` writes `ops/conversion.rs` (`to_index`) and the ground removes the `expect` there. Both come before it by `depends_on`, so only the sentence is wrong.
   - Neighbours in the same directories:
     - `object/ordinary.rs`, `ops/iteration.rs`, `ops/mod.rs`: slice 15 `iterator-constructor-helper-objects-and-from` (ordinary.rs, iteration.rs) and `resources-symbols-suppressed-error-and-disposal-core` (ops/disposal.rs, ops/mod.rs).
     - `interp/dispatch.rs`, `frame.rs`, `mod.rs`: slice 15 `using-declarations-run`, slice 17 `tail-calls-replace-the-frame` (running as `swell-impl-tailcalls`: dispatch, mod, spread, tail), slice 18 `annexb-function-code-hoisting` and `annexb-for-in-initializer-and-call-targets`, and slice 19 `optional-chain-evaluation-defect`.
     - `ops/conversion.rs`, `operators.rs`, `testing.rs`: slice 18 `annexb-html-dda`.
     - `builtins/object/mod.rs`: slice 18 `annexb-object-proto-and-accessors`.
   - Slice 16 writes none of these, only `object/array.rs`, which is not `builtins/array/`.
   - The story names no neighbour. It should say a fix is a single-function change, the file is named in the commit message, and a hunk in a hot file (`dispatch.rs`) goes back to the coordinator.
   - Slice 15's `git mv builtins/iterator.rs builtins/iterator/mod.rs` meets the ground's edit of the Array Iterator `next` in `builtins/iterator.rs` (line 246, listed in scope). Git follows the rename. Note that the path in scope goes stale.

7. **note** — waves. `aep plan artifact waves` (saved at `wave4/plan-13/ps-waves.txt`). Waves are store-wide, so the numbers differ from the text.

   | Story | Wave |
   |---|---|
   | `array-buffer`, `float16-and-element-codecs` | 1 |
   | `data-view-ground` | 6 |
   | `typed-array-ground` | 17 |
   | `data-view-get-and-set` and the ten method stories | 18 |
   | `typed-arrays-in-other-builtins` | 21 (inferred scope) |
   | `slice-13-conformance-close` | 55 |

   - Orders 1, 3 and 4 match the text. The two order-2 stories are not in one wave, though the text says "built at the same time". The tool sees shared files in their scope and the ground's other collisions. The text names those hunks, so only the waves are wrong.
   - `typed-arrays-in-other-builtins` is in a later wave than the other order-3 stories, though the text says "the eleven other stories of order 3". It is a different lane in practice (it needs the ground's part run first).
   - The 16 other stories decompose the epic. Their scopes leave out `realm_places.txt`, `builtins_symbol_values.rs` and `tests/main.rs`, as the report says. With them the tool puts every story in its own wave.

8. **note** — edges the close needs.
   - Present: the 16 other stories and `slice-12-conformance-close`.
   - Missing in slice 13's own store: slice 15's close lists only `slice-12-conformance-close`. Closes 14 to 19 write the same `expected.txt`, `expected.digest` and section 12 as this close. The coordinator should add `slice-13-conformance-close` before them.
   - Slice 19's `staging-reread-after-slices-13-to-18` holds `later-13.cases.txt` (140 lines; its table says 135). They are staging cases that read slice 13 only. Section 12's rule ("A case that comes into a slice from one delivered later") has this close take them into slice 13 through `close-into-13.tsv`, so slice 19 would lose them.
   - The close does not name them or give a count. The slice 19 reread must depend on this close and drop the cases it moved. Slice 13's close acceptance (4) holds only for cases that pass.

**Checked and right:**
- `sh docs/plan/slice-13/lists.sh .out/test262-base/runs.tsv` prints `slice 3066 lists 3066 incoming 0`, exit 0. The list lengths (`wc -l`) add up to 3,066 = 2,998 + 68.
- The 36 reads of an acceptance from a producer in the set (order 3 on the ground, the ground on `array-buffer` and codecs, the close on all) each have a `depends_on` edge.
- Surfaces: 15 stories cited, 2 mixed or inferred (`typed-arrays-in-other-builtins`, the close's engine dirs), 0 unplaced.
- The `ObjectKind`, `Intrinsic` and `is_view` hunks of the two order-2 stories sit at different places, separated by an unchanged line.
- The ground lays every line an order-3 story could write: the three `BuiltinId` variants, the forwarding arms, the intrinsics, the globals, the `install` calls and the `create.rs` contract. Each order-3 story writes only its stub file, its test file and the generated lines.

**Q1:** A. Splitting the ground adds a second story on the same files, and no order-3 acceptance can pass without the accessors and iteration.
**Q2:** no view.
**Q3:** A. It is one sorted line of `surface.txt`; slices 15 and 18 add lines elsewhere in the file.
**Q4:** A only with the free-function rule of finding 1. Without that rule, B for the index clamp and the 64-byte copy.
**Q5:** A. B adds a story on the same generated files.

Out of my lane, not in the verdict: the 140 versus 135 line count of slice 19's `later-13.cases.txt` against its own table.


## The read of the revision

Read by the coordinating session on 2026-11-29, on the revision of the plan branch. Verdict:
the seventeen stories are taken as revised. The two stories of order 1 start at once; the
two grounds of order 2 start when both are on the wave branch; the twelve stories of order
3 start when both grounds are; the close is last. Four other slices wait for this one.

- The blocking findings are settled in the story text. Every story with a list names the
  command that makes the run lines of its part and its state on the base, and states the
  line `check.sh` prints over the whole part. The scan no longer takes a call on a plain
  array or a harness list for a method of a typed array: the joint list falls from 68
  cases to 14 and every list, count and sum is regenerated. The 23 cases that need a
  `DataView` as a wrong receiver sit on their method's list, and the ten method stories
  depend on the ground of `DataView`. The ground of the typed arrays holds tests for
  each function of its contract that no ground case reaches, and every story of order 3
  carries the rule that a defect in a ground file is reported with a failing script and
  fixed once on the wave branch by a unit of its own. One pair of functions reads and
  writes the bytes of a buffer for typed arrays, `DataView` and later `Atomics`. Each
  step-budget test builds its input in a first entry that ends normally and runs the
  call under the small budget.
- Decided by the coordinating session: one ground story for the typed arrays; a
  fallible charged allocation (`try_new_charged_vec`) built by the story of the buffer,
  with the file of the accounting in its writes; `Cx::detach_array_buffer` answers
  `Result<Completion<()>, HostError>`, and no story writes the file of the public
  surface, which is written at a release; the bulk byte copy is one function of the
  buffer's story, one step per 64 bytes, and a helper of a method story is a free
  function of its own file; the walk of the realm's sizes takes up to eight parts and
  the close reports past that. A growth the memory budget refuses is a `RangeError` with
  the agent alive; slice 14's `grow` follows the same rule.
- Not taken, as the revision says: the step test of the base64 story runs `toBase64` on
  a long typed array, because what `repeat` charges for a long String is not known to
  the plan. The unit states the charge it measured.
- Checked on the revision: `aep plan artifact validate` prints `valid`; `lists.sh` over
  the base run and over the run after the close of slice 12 prints `slice 3066 lists
  3066 incoming 0` (3,052 cases on the sixteen story lists and 14 joint cases).
- The two grounds of order 2 list three files in common (`object/mod.rs`, the intrinsics,
  `object/array.rs`); they add at different places and run beside each other, and the
  coordinating session keeps both sides at the merge (the rule on shared lists).
- Edges the coordinating session records on the wave branch with this commit: the four
  stories of slice 14 with cases, and the close of slice 16, on the close of this slice;
  the re-read stories of slice 19 on the closes they name as those plans arrive.
- For the join: the generated fixtures are regenerated at each merge; the groups of each
  part of `run_builtin` are counted again; the public surface check reads the changelog
  entry the coordinating session writes when the slice merges.

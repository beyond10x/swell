---
format: aep.planning-md/3
id: review-result:adversary-tabase64-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit tabase64: toBase64 and toHex ignored the limit of a String''s length; the decoders equal a model of the clause on 3,600 random cases; corrected'
relations:
- reviews: story:uint8-array-base64-and-hex
revision: 1
---
Adversary pass 1 on the unit tabase64 of wave big-4, on impl/tabase64 at ab4e98ca (before the correction 8b90a6bd), 2026-11-30.
The adversary's own report follows as it was given.

unit: tabase64
verdict: red
cases: executed 3→14, red 1
origin: introduced 1, pre-existing 0, undecided 0
wrote-outside-worktree: none
needs-coordinator: yes

Both baseline runs have one red case: `adversary_string_length_limit_of_the_encoders`. Every other case passes in the default and the collect-every-safe-point modes.

## Finding

1. **The encoders ignore `Limits.string_length`.** `toBase64` and `toHex` (`crates/swell/src/builtins/typed_array/base64.rs`, lines 328 and 361, via `new_ascii_string` at line 366) charge the text to the memory budget but never check the limit.
   - With `string_length = 1024`, `'x'.repeat(1025)` throws RangeError.
   - `new Uint8Array(1024).toHex()` (2048 units) and `new Uint8Array(1024).toBase64()` (1368 units) return a string.
   - The host-interface design makes the limit a RangeError at string creation, so this is a contract drift.
   - The spec has no such limit, so the other string builtins (concatenation, `repeat`, BigInt `toString`) are the reference.
   - Origin: introduced.
   - The coordinator has to decide the fix: a check before the text is charged, in both encoders.

## Attacks that found nothing

- **Item 1, decoders against a model.**
  - The model is transcribed from the pinned draft text.
  - It ran 2,100 random base64 cases, 1,500 hex cases and a sweep of lengths up to 512.
  - It ran a sweep over every final sextet in strict, loose and stop-before-partial.
  - It checked round trips of `toBase64` (both alphabets, with and without `omitPadding`) and `toHex`.
  - There was no difference.
- **Item 2, clause order through logging getters.** It matches the spec, including detaching getters and a resize in a getter.
- **Item 3, faults a script can reach.** No EngineFault was reachable. A mis-sized list does fault (mutants m16 and m18), but both sizes are computed so the list always fits.
- **Item 4, memory.**
  - The bands test uses a ballast `ArrayBuffer` that leaves exactly 16 KiB of room.
  - It covers the list size, the encoder text size, and the refusal by path.
  - Decoder and encoder lists are sized to the cap.
  - An error path hands the charge back to the budget.
- **Item 5, handles under a collection.** Getters that churn the heap pass at every safe point.
- **Item 6, steps.**
  - One step per unit read is charged even when the step budget ends the decode in the middle.
  - Whitespace-only strings end in the step budget.
  - Passes 2 and 3 of the mid-decode budget test show equal `heap_bytes`. The first pass grows by about 12.5 KB, which is warm-up.
- **Item 8, shape.** Name, length, descriptors, non-constructor, subclass, `this` bound, Reflect.apply, and no leaks to other typed arrays all hold.
- **Item 7, mutants.** I planted 20 mutants of my own in `base64.rs` and restored it after each (byte-equal to the original at the end). All 20 are caught.
  - Initial survivors: m03 (strict accepts extra bits) and m14, m15 (list without `min`).
  - I fixed the coverage of those three with an extra-bits sweep and a 16 KiB room, and all three are now caught.
  - The other 17 were caught on the first run.
  - m12 and m13 (a decoder unit or an encoder byte without a step) are caught by the unit's own step tests as well as mine.

## Cases added (untracked, left in the tree)

All names are in `crates/swell/tests/adversary_base64.rs` or `crates/swell/tests/adversary_base64_more.rs`. I also added two `mod` lines to `crates/swell/tests/main.rs` (modified, uncommitted).

- `adversary_base64.rs`:
  - `adversary_base64_decoders_match_the_model`
  - `adversary_hex_decoders_and_round_trips_match_the_model`
- `adversary_base64_more.rs`:
  - `adversary_clause_order_through_getters`
  - `adversary_resize_offset_and_empty_targets`
  - `adversary_subclass_this_bound_and_shape`
  - `adversary_memory_bands_of_the_decoders`
  - `adversary_error_paths_give_the_charge_back`
  - `adversary_step_budget_in_the_middle_of_a_decode_gives_the_charge_back`
  - `adversary_whitespace_only_strings_end_in_the_step_budget`
  - `adversary_string_length_limit_of_the_encoders` (red, the finding)
  - `adversary_handles_across_getters_that_churn`

Timings in each run were under 5 s except two.
- Default mode: the base64 model test takes 4.4 s, and the memory bands test takes 4.1 s.
- Collect mode: the base64 model test takes 14.9 s. That is over 5 s but within the 60 s bound.
- Collect mode runs with reduced counts.

## Commands and results

- Default mode: `cargo nextest run --locked -p swell -E 'test(adversary_) | test(uint8_array_base64)'`
  - Result after `cargo fmt`: `Summary [8.006s] 14 tests run: 13 passed, 1 failed, 3186 skipped`. The one failure is the finding above.
  - The run before `cargo fmt`: `Summary [7.006s] 14 tests run: 13 passed, 1 failed, 2755 skipped`, the same failure.
- Collect mode: `cargo nextest run --locked -p swell --features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default -E 'test(adversary_) | test(uint8_array_base64)'`
  - `Summary [14.877s] 14 tests run: 13 passed, 1 failed, 3131 skipped`, the same single failure.
  - The collect run is from before `cargo fmt`; I did not re-run it afterwards.
- The unit's three tests in `crates/swell/tests/uint8_array_base64.rs` pass in both modes.
- Part run on the head, with the story list plus the guard arrays and the three extra files, 3,080 files: `test262 built-ins/Uint8Array 68 1 0 67 65 2 0`, `test262 total 3080 1 0 3079 3077 2 0`, `test262-errors 0`.
- `check.sh` over the story list: `passed 3077 bound 3077 B 3012 F 65 R 0`, exit 0.
- The three extra files:
  - `setFromBase64/subarray.js` fails in both modes with `TypeError: the value is not a function`. The file calls `Uint8Array.prototype.subarray`, which this base lacks. It is not the unit's code.
  - `setFromBase64/trailing-garbage.js` fails in both modes with the same TypeError. It calls `u8.fill(0)`, and `fill` is also absent in this base. It is not the unit's code.
  - `setFromBase64/throws-when-target-is-backed-by-immutable-arraybuffer.js` is missing from the run. `features.txt` line 147 excludes `immutable-arraybuffer`.
  - Neither failing file is in the brief's story list, and neither counts against the unit.
- `cargo fmt --all -- --check`
  - It first failed, only in my two test files.
  - I ran `cargo fmt --all`, which touched nothing else, and the check now exits 0.
- Mutant runs: `mutants.sh` (20 mutants) and `mutants2.sh` (re-runs of m03, m14 and m15, then the baselines).

## Not attacked

- Real parallel mutation of a target. There is no SharedArrayBuffer in this tree.
- An invalid string larger than the memory budget. The decoders charge the list from `length` before decoding, so such a string ends in `Terminated(MemoryBudget)` where the spec ends in a SyntaxError. This is a reading of the code only, with no test. It is by design, and a note at most.
- The two test262 extra files above, beyond what their failure reasons show.
- Anything outside the six functions.

## Tree state

`base64.rs` is byte-equal to the original. The temporary case list and `.out/adv-part` are removed or ignored. `git status --short` shows what is left:

```
 M crates/swell/tests/main.rs
?? crates/swell/tests/adversary_base64.rs
?? crates/swell/tests/adversary_base64_more.rs
```

No pool job of mine runs.

```findings
- file: crates/swell/src/builtins/typed_array/base64.rs
  line: 328
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: 'toBase64 and toHex build their text without checking Limits.string_length: with string_length 1024, new Uint8Array(1024).toHex() and .toBase64() return a string where repeat and concatenation throw RangeError (case adversary_string_length_limit_of_the_encoders, also line 361 for toHex)'
- file: crates/swell/src/builtins/typed_array/base64.rs
  line: 559
  category: boundary
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the decoders charge the output list from the input length before reading, so an invalid string larger than the memory budget ends in Terminated(MemoryBudget) rather than SyntaxError; by design, not exercised by a test'
```

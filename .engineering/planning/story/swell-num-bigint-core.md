---
format: aep.planning-md/3
id: story:swell-num-bigint-core
kind: story
status: implemented
title: 'swell-num BigInt: the signed type, Karatsuba, Knuth division, text, Numbers and costs'
summary: crates/num/src/bigint.rs on Nat with fallible reservations, cost and bit bounds per operation, limb-op counter; decision 6 settled; order 1; no case.
relations:
- decomposes: epic:slice-12-bigint
- depends_on: story:modules-design-text
scope:
- confidence: inferred
  path: crates/num/src/bigint.rs
- confidence: inferred
  path: crates/num/src/bigint/div.rs
- confidence: inferred
  path: crates/num/src/bigint/radix.rs
- confidence: cited
  path: crates/num/src/lib.rs
- confidence: cited
  path: crates/num/src/literal.rs
- confidence: cited
  path: crates/num/src/nat.rs
- confidence: inferred
  path: crates/num/tests/bigint.rs
- confidence: inferred
  path: crates/num/tests/support/pairs.rs
- confidence: cited
  path: docs/design/engine.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:11Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:12Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-28T13:23:46Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":1,"review_outcome":3,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 12 brings `BigInt` (`epic:slice-12-bigint`; `docs/design/engine.md`, section 12, item 12, and decision 6, "`BigInt`" and "Big integers in slice 4"). This story is the first of the slice and has no case of test262: it writes the signed big integer of `swell-num` on which every other story of the slice computes, and it settles the three questions the epic leaves "to be settled by this epic's first story". It is in order 1, the only story of its order; `story:swell-num-bigint-powers-shifts-and-bits` and `story:bigint-values-and-literals` depend on it.

Line numbers in this body are those of `f962c324`; every anchor is found by its name (a function, a type, a quoted sentence), since the stories of slice 11 land in the base first and move lines.

What exists on `f962c324`: `crates/num/src/nat.rs` (`Nat`, 64-bit limbs least significant first, `u128` intermediates, no zero limb at the top; `pub(crate)`; written for slice 4, whose operands are at most 2,048 bits, so it allocates with `vec!` and `Vec::push` and takes no budget). The engine has no BigInt value: the module comment of `crates/num/src/lib.rs` (line 27) says "slice 12 adds `bigint.rs`".

The epic's three open questions, answered here (the design is the source, and its text changes in this story), and the threshold decision 6 leaves open:

1. The size of a limb: the epic's Outcome says 32-bit limbs with 64-bit intermediates; the design corrected that on 2026-11-24 to 64-bit limbs with `u128` intermediates (decision 6, "`BigInt`": "one type serves slices 4 and 12"). This story follows the design; the epic's sentence is stale (reported, not edited; the close lists it for the coordinator).
2. Whether the `BigInt` part of `swell-num` is written in slice 4 or here: the design answers it ("Big integers in slice 4"): slice 4 wrote the magnitude `Nat`; slice 12 "puts a sign and the rest on top of the same magnitude (`bigint.rs`), and decides how a heap `BigInt` holds its limbs" (the heap record is `story:bigint-values-and-literals`'s).
3. Whether ECMA-262 words an allowance for a `RangeError` when a BigInt result is too large (design, "Not checked"): the unit reads the pinned draft (`.cache/ecma262/<commit>/ecma262.txt` of the primary checkout's `.cache`, copied into the worktree as `AGENTS.md`, "Worktrees", says; the commit is `74c33d40...` on `f962c324`) for "implementation limit", "implementation-defined" and "RangeError" in the clauses of 6.1.6.2 (`#sec-ecmascript-language-types-bigint-type`) and of `BigInt` (21.2), and writes what it found into decision 6. `docs/design/host-interface.md` already found none ("The draft words no allowance for these outcomes ... The depth, string and BigInt `RangeError`s ... are deviations of swell's own, to be listed as omissions of the sections they touch"), so the expected finding is that none does: the limit is then a deviation of swell's own, and `story:slice-12-conformance-close` writes its two omission lines in `conformance/test262/sections.txt` (`omit sec-bigint-objects bigint-bits-limit decision-3` and `omit sec-applystringornumericbinaryoperator bigint-bits-limit decision-3`, in the form of the `string-length-limit` lines; the token `decision-3` is decision 3 of `docs/design/host-interface.md`, section 2, "Creating an agent, and its limits", whose table of limits holds `bigint_bits` at line 181, the decision the `string-length-limit` and `parser-nesting-limit` lines already name). If the unit finds an allowance, it quotes the clause and sentence in its report, and the omission lines are not needed: the coordinator takes them out of the close before it starts. The design's line under "Not checked" on the allowance is deleted; the finding stands in decision 6 only.
4. The size above which Karatsuba is used (decision 6 gives none): decided by the decomposition: the smallest operand length, in limbs, at which the limb operations Karatsuba counts are fewer than schoolbook's for two operands of that length; the same count is what the engine charges as steps (decision 3), so the threshold makes the charge smallest. The value is the constant `KARATSUBA_THRESHOLD` of `bigint.rs`, written into decision 6 with the test that derives it.

## Domain relations

- A `BigInt` (swell-num) → its magnitude `Nat`: one to one, owned, made and dropped with it — inferable (inferred from `docs/design/engine.md` decision 6, "Big integers in slice 4", "slice 12 puts a sign and the rest on top of the same magnitude"; no ess/1 document declares it: `spec/domains/host.yaml` holds no engine value, and ESS does not restate ECMA-262, `AGENTS.md`, "Rules").

## Change

Failing tests first: the tests below are written before the code and fail to compile on the base (`swell_num::bigint` does not exist).

- `crates/num/src/bigint.rs` (new) and its parts under `crates/num/src/bigint/` (new; the unit names the files, at least `div.rs` and `radix.rs`), `pub mod bigint;` in `crates/num/src/lib.rs` as the first line of its list of modules, before `pub mod date;` (the list is in alphabetical order), and the sentence "slice 12 adds `bigint.rs`" of the module comment written as what the module holds; in `crates/num/src/literal.rs`, the doc comment of `numeric_literal` (line 66, "A literal with the `BigIntLiteralSuffix` `n` is `None`: `BigInt` is slice 12's.") written to say that such a literal is read by `bigint::literal_value`, with no change to `numeric_literal` (it still answers `None` for it; the lexer and the compiler call `literal_value` for a literal with `bigint` set, `story:bigint-values-and-literals`). The type `BigInt { negative: bool, magnitude: Nat }`, zero never negative, with:
  - construction and reading: from `u64` and `i64`, from limbs (`&[u64]`, least significant first, and a sign; trimmed), `limbs()`, `is_negative()`, `is_zero()`, `bit_len()` (the bit length of the magnitude, as `u64`), equality and `cmp`;
  - `neg`, `add`, `sub` (6.1.6.2.7 and .8), `mul` (6.1.6.2.4): schoolbook below `KARATSUBA_THRESHOLD` and Karatsuba at or above it, both sides split at half of the longer operand, an unbalanced pair handled by slices of the longer one; `div` and `rem` (6.1.6.2.5 and .6: the quotient truncated toward zero, the remainder with the sign of the dividend; a zero divisor is `Err(Division::ByZero)`, the `RangeError` being the engine's), by Knuth's algorithm D (TAOCP vol. 2, 4.3.1) with the normalizing shift, the estimate from the top two limbs, its correction by the third, and the add-back step, and division by one limb on its own path;
  - text: `to_radix(radix: u32) -> Result<Vec<u8>, Alloc>` of ASCII digits and a leading `-` for radix 2 to 36 (`BigInt::toString`, 6.1.6.2.23), by divide and conquer above the threshold (the magnitude divided by the radix's power of about half its length, recursively, the low halves padded with zeros), by repeated division by the largest power of the radix in a limb below it; and the reverse, `from_radix_digits(radix, digits: &[u8]) -> Result<BigInt, Alloc>` (digits as values 0 to 35, no sign, no separator, no prefix), by divide and conquer above the threshold, used by literals and by StringToBigInt;
  - `string_to_bigint(units: &[u16]) -> Option<BigInt>` (`#sec-stringtobigint`): `StringIntegerLiteral` after the `StrWhiteSpace` at either end is trimmed: empty is `0n`; a decimal integer with an optional sign; `0x`, `0o`, `0b` (either case) with no sign; no separator, no exponent, no fraction, no `n`, no `Infinity`; `None` for anything else (the engine's `SyntaxError`). The engine's callers read a String's units and call it themselves (`story:bigint-comparison-and-loose-equality`, `story:bigint-constructor-and-prototype`);
  - `literal_value(text: &[u8]) -> Option<BigInt>` (`#sec-numericvalue`, the BigInt rows: `DecimalBigIntegerLiteral`, `NonDecimalIntegerLiteral` with `BigIntLiteralSuffix`): the text the lexer keeps, with separators and without the `n`;
  - Numbers: `to_f64` (6.1.6.2.22's 𝔽(ℝ(x)): rounded to nearest, ties to even, from the top 54 bits and a sticky bit; ±∞ from 2^1024 − 2^970 up), `from_f64(f64) -> Option<BigInt>` (NumberToBigInt, `#sec-numbertobigint`: `None` for NaN, ±∞ and a non-integral Number; `-0` is `0n`; exact for every integral Number), and `cmp_f64(&self, f64) -> Option<Ordering>` (the comparison of 7.2.13 IsLessThan step 4 and of IsLooselyEqual step 12: `None` for NaN; exact against every Number, ±∞ included, with no rounding of the BigInt);
  - costs and sizes, each a function of operand lengths alone, `pub`, so that the engine charges before it computes (decision 3: a step per limb operation; decision 4: limbs charged to the memory budget; decided by the decomposition: steps and memory are precharged from these upper bounds): for each operation above, `<op>_cost(...) -> Cost { limb_ops: u64, scratch_limbs: u64, result_limbs: u64 }` (an upper bound of the limb operations the code performs, of the limbs of its temporaries alive at once, and of the result's limbs; saturating), and `<op>_bits(...) -> (u64, u64)` (a lower and an upper bound of the result's bit length; for `add` of `a` and `b` bits, `(0, max(a, b) + 1)` for opposite signs and `(max(a, b), max(a, b) + 1)` for like signs; for `mul` `(a + b − 1, a + b)` when neither is zero; for `div` `(a − b, a − b + 1)` and 0 when `a < b`); `to_radix_cost` and `from_radix_digits_cost` the same for text. The lower bound is what the engine compares with `bigint_bits` before it computes; the exact length after;
  - one method at any length: `#[doc(hidden)] pub fn mul_with(method: Method, a: &BigInt, b: &BigInt, counter: &mut Counter) -> Result<BigInt, Alloc>`, with `#[doc(hidden)] pub enum Method { Schoolbook, Karatsuba }`, runs the named method at the top level whatever the lengths (Karatsuba's own recursive products take the method by length, as `mul` does, and a length of 1 is the schoolbook base case); `mul` is `mul_with` of the method its lengths select, so the two share every line of the methods;
  - the two count functions of multiplication, `#[doc(hidden)] pub`: `schoolbook_mul_count(a: u64, b: u64) -> u64` and `karatsuba_mul_count(a: u64, b: u64) -> u64`, the limb operations `mul_with` of that method performs for operands of `a` and `b` limbs, at any length, by the recursion the code follows; each equals the counter (below) for every `mul_with` of that method and those lengths, so `mul_cost(a, b).limb_ops` is the count of the method `mul` takes for those lengths, exactly. Both stay at most `2·a·b + 64` (the bound `story:bigint-arithmetic-and-bitwise-operators` uses for its budgets);
  - allocation: every buffer whose length an operand sets, of limbs or of bytes, is made by one generic function, `#[doc(hidden)] pub fn zeroed<T: Copy + Default>(n: u64) -> Result<Vec<T>, Alloc>`: `n` elements of `T::default()`, made by `try_reserve_exact(n)` and then one `resize` to `n`, which stays inside the capacity just reserved and so never allocates; it is the one call of `try_reserve_exact` and the one `resize` in `bigint.rs` and `bigint/`. `#[doc(hidden)] pub fn limbs_with_capacity(n: u64) -> Result<Vec<u64>, Alloc>` is `zeroed::<u64>(n)`, the name the other stories use; the digits of `to_radix` are `zeroed::<u8>(len)` with `len` the upper bound of `to_radix_cost`, written by position (`get_mut`, or `iter_mut` over the buffer) and shortened with `truncate`. Every function above whose result or temporary has a length an operand sets answers `Result<_, Alloc>` (`string_to_bigint` and `literal_value` answer `Result<Option<BigInt>, Alloc>`; where a caller's body says "none" it means `Ok(None)`), and `Err(Alloc)` when the reservation is refused; no `vec!`, no `Vec::with_capacity`, no `push`, no `extend`; no `unwrap`, `expect`, unchecked indexing or arithmetic that can overflow (overflow checks are on in the test profile);
  - a counter of limb operations, so that a test reads what an operation performed: a value the caller passes in, on the model of `Longest` in `nat.rs` (lines 18 to 45), with one difference: the integration tests of `crates/num/tests/` are another crate and do not see `cfg(test)` of the library, so the counter counts in every build and is `#[doc(hidden)] pub`; the engine passes one and ignores it. Each limb loop adds its number of limb operations once, at its end, not once per limb;
  - `nat.rs`: what `bigint.rs` needs opened is opened `pub(crate)` (the limbs vector is already `pub(crate)`, line 50); no behaviour of a slice-4 method changes (the tests of `to_string`, `format` and `nat` pass as they are). New fallible operations on magnitudes live in `bigint/`, not in `nat.rs`.
- `crates/num/tests/support/pairs.rs` (new): the deterministic generator of operands (a 64-bit linear congruential generator with a fixed seed, in the form of the one `crates/num/tests/parse.rs` inlines): pairs of `BigInt` of given limb lengths, both signs and zero, and their `i128` values where they fit. A test file loads it as `crates/num/tests/fmath.rs` loads `support/exact.rs`: `#[path = "support/pairs.rs"] mod pairs;`. `story:swell-num-bigint-powers-shifts-and-bits` reads it and does not change it.
- `docs/design/engine.md`, decision 6, the paragraph "**`BigInt`** is written here": the line naming `KARATSUBA_THRESHOLD` with its value and its derivation (the test below), the precharge of steps and memory from `<op>_cost`, and the finding of question 3 of Context in place of the words "(whether ECMA-262 words this allowance is not checked)" (line 2561); in "Not checked", the words on the BigInt allowance deleted from the item of lines 7263 and 7264 ("- Whether ECMA-262 words an allowance for a `RangeError` when a `BigInt` result is too large, or / for an implementation limit on pattern nesting."), which keeps its other half only ("- Whether ECMA-262 words an allowance for an implementation limit on pattern nesting."), with no BigInt word put in their place: the finding stands in decision 6 only. `docs/design/host-interface.md` is not changed.
- Tests, in `crates/num/tests/bigint.rs` (new; a module of the crate's one test binary), 16 tests, none on the base: `add_sub_mul_div_agree_with_i128_for_2000_pairs` (pairs from `support/pairs.rs`, both signs and zero, every result compared with `i128` where it fits); `division_satisfies_q_times_d_plus_r_for_long_operands` (200 pairs of 1 to 300 limbs: q·d + r = n, |r| < |d|, the signs of 6.1.6.2.5 and .6); `knuth_d_reaches_its_add_back_step` (a pair of operands chosen so that the estimated quotient digit is one too large after the correction by the third limb; the counter of the add-back step reads at least 1, and the quotient is right); `karatsuba_agrees_with_schoolbook_around_the_threshold` (lengths from the threshold − 1 to 4 × the threshold, balanced and unbalanced); `the_count_functions_equal_the_counter` (for each method, through `mul_with(Method::Schoolbook, …)` and `mul_with(Method::Karatsuba, …)`, lengths 1 to 4 × the threshold balanced and 20 unbalanced pairs, Karatsuba below the threshold included: the counter after one `mul_with` equals `schoolbook_mul_count` or `karatsuba_mul_count` of those lengths, each product equals the other method's, and `mul_cost(a, b).limb_ops` equals the counter of `mul`); `the_karatsuba_threshold_is_where_its_count_falls_below_schoolbook` (the smallest `n` with `karatsuba_mul_count(n, n) < schoolbook_mul_count(n, n)` equals `KARATSUBA_THRESHOLD`, searched from `n` = 1, the counts tied to the counter by the test before at every `n` up to 4 × the threshold; and both counts stay at most `2·a·b + 64` for `a`, `b` from 1 to 4,096 in steps the test names); `radix_round_trips_in_every_radix_from_2_to_36` (lengths 1 to 200 limbs); `decimal_text_of_powers_of_ten_and_limb_edges` (10^k and 10^k − 1 for k to 400, ±2^64, ±(2^64 − 1), −2^63); `string_to_bigint_follows_string_integer_literal` (the forms of the grammar, each refusal named: `"1n"`, `"1e3"`, `"1.0"`, `"-0x1"`, `"0x"`, `"1_0"`, `"Infinity"`, whitespace and line terminators at either end, the empty String); `literal_value_of_every_form` (decimal, `0x`, `0o`, `0b`, with separators); `to_f64_rounds_to_nearest_ties_to_even` (2^53 + 1 → 2^53, 2^53 + 3 → 2^53 + 4, the boundary to +∞, negatives); `from_f64_is_exact_for_integral_numbers_and_refuses_the_rest` (±2^1023 × (2 − 2^-52), −0, 0.5, NaN, ±∞); `cmp_f64_is_exact` (2^53 + 1 against the Number 2^53, against ±∞, NaN, −0, 2^1024 against `f64::MAX`); `costs_bound_the_counted_limb_operations` (for every operation and lengths 1 to 64 limbs and 4 lengths up to 2,000 limbs: counted ≤ `limb_ops` ≤ 2 × counted + 64, and the result's limbs ≤ `result_limbs`); `bit_bounds_enclose_the_result` (lower ≤ `bit_len()` ≤ upper for every pair of the first test and of the second); `a_reservation_that_cannot_be_met_is_err_alloc` (`limbs_with_capacity(1 << 61)` answers `Err(Alloc)`: 2^61 limbs are 2^64 bytes, more than `isize::MAX`, so `try_reserve_exact` refuses with a capacity overflow before it asks the allocator; `zeroed::<u8>(1 << 63)` answers `Err(Alloc)` for the same reason, 2^63 bytes being more than `isize::MAX`; `zeroed::<u8>(3)` is three zero bytes of capacity 3; nothing large is allocated, and the answer is the same on every run).
- `crates/num/tests/main.rs` is generated and not in this story's scope: a unit that meets a conflict in it takes either side and runs `sh taskfiles/test-main.sh write`; the coordinator generates it again on the join.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. Each test of this story stays under 1.5 CPU seconds alone, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); a test whose count makes it heavier gets a gate count and its full count under `SWELL_FULL_COUNTS=1`. A product several tests share is made once inside one test or is a committed file, never in a `static`; no test makes a network request or a model call. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate (`tests/main.rs`, generated). No `unsafe` (the crate forbids it), no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; no Python in any tool, test or command; intermediate files in the scratch directory; `swell-num` stays `#![no_std]` with `alloc` and calls no `f64` method `task libm-check` refuses.
- Size: about 1,600 lines (the type, add and sub 200, multiplication and its counts 300, division 250, text both ways 300, Numbers 150, costs and sizes 150, the generator 50, tests 400): one unit. Not cut further: the text needs division and multiplication, and every later story needs the text.

## Requirements

No host requirement (the three of slice 12 are closed by `story:bigint-values-and-literals` and `story:bigint-arithmetic-and-bitwise-operators`).

Writes: `crates/num/src/bigint.rs` (new), `crates/num/src/bigint/` (new files), `crates/num/src/lib.rs` (the `mod` line, and the sentence of the module comment), `crates/num/src/nat.rs` (visibility only, if needed), `crates/num/tests/bigint.rs` (new), `crates/num/tests/support/pairs.rs` (new), `docs/design/engine.md` (decision 6, "`BigInt`", and the BigInt words of the item of "Not checked"), `crates/num/src/literal.rs` (the comment of line 66, "A literal with the `BigIntLiteralSuffix` `n` is `None`: `BigInt` is slice 12's.", written to name `bigint::literal_value` as the function that reads such a literal; `numeric_literal` itself is not changed and still answers `None` for it). Order 1, the only story of its order; no other story of the slice writes a file of `crates/num/` but `story:swell-num-bigint-powers-shifts-and-bits` (files of its own under `crates/num/src/bigint/`, one `mod` line in `bigint.rs` each, appended after this story's). `docs/design/engine.md` is written later by `story:slice-12-conformance-close`, in section 12 only. Not written: every file of `crates/swell`, `crates/syntax`, `crates/compiler`, `crates/test262`, `conformance/`, `docs/plan/`, `CHANGELOG.md`, `Cargo.lock` (no dependency is added).

## Acceptance

The 16 tests named in Change pass, run by the binaries of this change and not as a whole step, and the first command counts 16 tests under `bigint::` (none on the base: the module is new): `cargo nextest run --locked -p swell-num --test main -E 'test(/^bigint::/) | test(/^to_string::/) | test(/^format::/) | test(/^literal::/) | test(/^parse::/)'` and `cargo nextest run --locked -p swell-num --lib`, each exits 0; `SWELL_FULL_COUNTS=1` with the same filter exits 0. `slot task clippy`, `slot task forbid-unsafe-check`, `slot task libm-check` and `slot task nostd-build` exit 0; `sh taskfiles/test-main.sh check` exits 0; `test -n "$BASE" && git rev-parse --verify -q "$BASE^{commit}" >/dev/null && test -z "$(git log --no-merges --first-parent --format= --name-only "$BASE"..HEAD -- Cargo.lock '*/Cargo.toml')"` exits 0 (`BASE` is set to the commit the unit's branch was cut at; the command exits 1 when `BASE` is empty or names no commit, so an unset `BASE` cannot pass with nothing read; the unit's own commits only, so a merge of the wave branch does not change the reading); `git grep -nE 'vec!|Vec::with_capacity|\.push\(|\.extend' -- crates/num/src/bigint.rs crates/num/src/bigint/` prints nothing (on `f962c324` it prints nothing and exits 1, since neither path exists; the same pattern over `crates/num/src/nat.rs` of `f962c324` counts 19 lines, so it finds such code where there is some); `git grep -c 'try_reserve_exact' -- crates/num/src/bigint.rs crates/num/src/bigint/` and `git grep -cF '.resize(' -- crates/num/src/bigint.rs crates/num/src/bigint/` each print one line, of the file that holds `zeroed`, with the count 1. `crates/num/src/literal.rs`: `git grep -c 'slice 12' -- crates/num/src/literal.rs` prints nothing (`crates/num/src/literal.rs:1` on `f962c324`), and the `numeric_literal` tests of `literal::` pass unchanged. The design: `awk '/^- \*\*`BigInt`\*\* is written here/,/^- \*\*`Math`\.\*\*/' docs/design/engine.md | grep -c 'KARATSUBA_THRESHOLD'` prints at least `1` (`0` on `f962c324`); `grep -c 'ECMA-262 words this allowance is not checked' docs/design/engine.md` prints `0` (`1` on `f962c324`, line 2561, the second line of the sentence that starts on line 2560); `awk '/^## Not checked/,/^## How the counts/' docs/design/engine.md | grep -c 'BigInt'` prints `0` (`1` on `f962c324`, line 7263) and the same with `grep -c 'pattern nesting'` prints `1` (`1` on `f962c324`). The report quotes the threshold the test derived, the clause and sentence of the finding of question 3 (or the searches that found none), each test's measured CPU seconds and the sum of the CPU seconds of the 16 new tests; a test over its bound fails this acceptance.

## Out of scope

Powers, shifts, the bitwise operations, `asIntN` and `asUintN` (`story:swell-num-bigint-powers-shifts-and-bits`); the heap record, charges and the limit check in the engine (`story:bigint-values-and-literals`); the omission lines of `conformance/test262/sections.txt` (`story:slice-12-conformance-close`); every engine and frontend file.

## As delivered

Delivered on `impl/bigcore` at `c4561caf` (base `191775ed`; `c535fa46` the work, `88a48da6`
and `bf90e790` two corrections, `5eef3603`, `0c65441a`, `e06733e3` and `c4561caf` the
design's paragraph of decision 6), after two adversary passes
(`review-result:adversary-bigcore-pass-1`, `review-result:adversary-bigcore-pass-2`) and
the coordinator's read (`review-result:bigcore-coordinator-read`). Where the code differs
from the text above, the code holds, and the stories that build on it read this list:

- Files: `crates/num/src/bigint.rs` and `bigint/{div,mul,number,radix,text}.rs`;
  `crates/num/tests/bigint.rs`, `crates/num/tests/support/{pairs,oracle}.rs`.
- Every computing operation takes `counter: &mut Counter` as its last argument: `neg`,
  `add`, `sub`, `mul`, `div`, `rem`, `div_rem`, `to_radix`, `from_radix_digits`, and the
  conversions `to_f64(&self, counter)`, `from_f64(value, counter)` and `cmp_f64(&self,
  value, counter)`. `Counter::new()`, `limb_ops()`, `add_backs()`, `peak_limbs()`.
- The counter follows the limbs held at once: every buffer is told to it when made and
  when dropped or handed over as the result. After an operation answered `Alloc` the limbs
  it had told stay counted; the peak of one operation is read from a new counter.
- Construction is fallible: `from_u64`, `from_i64`, `from_limbs(&[u64], negative)` and
  `try_clone()` answer `Result<BigInt, Alloc>`; `BigInt::zero()` cannot fail. `div`, `rem`
  and `div_rem` answer `Result<_, Division>` with `Division::{ByZero, Alloc}`.
- `BigInt::room()` is the capacity of the limbs; the room of every result is at most
  `result_limbs` of its cost, and `try_clone()` gives a copy whose room is its limbs.
- The cost form: `<op>_cost(...) -> Cost { limb_ops, scratch_limbs, result_limbs }`, upper
  bounds that saturate at `u64::MAX` and never answer a finite value below the real one,
  and `<op>_bits(...) -> (u64, u64)`. The names: `neg_cost`, `add_cost`, `sub_cost`,
  `mul_cost`, `div_cost`, `rem_cost`, `to_radix_cost`, `from_radix_digits_cost`,
  `to_f64_cost`, `cmp_f64_cost`, `from_f64_cost`; `add_bits`, `sub_bits`, `mul_bits`,
  `div_bits`, `rem_bits`, `from_radix_digits_bits`; `to_radix_len`. Each ends within a
  number of steps polylogarithmic in its arguments.
- `add_bits(a, b, same_sign)` and `sub_bits`: the upper bound for operands of opposite
  signs (for `sub`: of like signs) is `max(a, b)` (the text above: `max(a, b) + 1`).
- `mul_cost(a, b).limb_ops` equals the counter of `mul`; both count functions
  (`schoolbook_mul_count`, `karatsuba_mul_count`) stay at most 2·a·b + 64.
  `KARATSUBA_THRESHOLD` is 24 (`u64`), the first length at which Karatsuba counts fewer
  limb operations; at 25 it counts more than schoolbook and `mul` takes Karatsuba there.
- A text is read in two calls (the text above: one call and a cost by the text's length):
  `scan_string(units)` or `scan_literal(text)` gives a `Scanned { radix, negative, digits,
  start, end }` with no allocation and no limb operation, and `scanned_value(scanned, text,
  counter)` gives the value at the cost `from_radix_digits_cost(scanned.digits,
  scanned.radix)`. The engine charges the scan a step per unit of the text.
  `string_to_bigint` and `literal_value` are the one-call forms. `string_to_bigint_cost`
  and `literal_value_cost` do not exist.
- A `Scanned` that does not fit its text answers without a panic and within that cost; one
  with a radix outside 2 to 36 gives 0n. The other functions of the text take a radix
  below 2 as 2 and one above 36 as 36.
- `cmp_f64_cost(limbs)` counts `min(limbs, 16)` limb operations.
- The clause numbers of the text above differ from the pinned draft `74c33d40`:
  `BigInt::toString` is 6.1.6.2.18, IsLessThan 7.2.12 and IsLooselyEqual 7.2.13. The code
  cites the anchors (`#sec-numeric-types-bigint-tostring`, `#sec-islessthan`,
  `#sec-islooselyequal`).
- The test `every_cost_function_is_held_by_the_cost_test` reads the source files, asserts
  that `bigint/` holds the files it lists, and fails for a public `*_cost` function that
  the cost test's list `HELD_COSTS` does not name: a story that adds a file or a cost
  function to `bigint/` adds it to both lists.
- Each test stays under 1.5 CPU seconds alone in the default mode and under 2.5 at its
  full count (`SWELL_FULL_COUNTS=1`): the 60 tests of `bigint::` sum to 8.944 s and 21.710
  s. The story's filter of `swell-num --test main` runs 121 tests, `--lib` 8.

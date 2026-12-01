---
format: aep.planning-md/3
id: story:bigint-values-and-literals
kind: story
status: implemented
title: 'BigInt values: literals, the heap record, charges and limit, conversions, equality and keys'
summary: Lexer and compiler constants, BigIntRecord arena and collector, ops/bigint.rs, ToBoolean, ToString, SameValue, negate, Map and Set keys; HOST-219; order 2; 146 cases (107 failing, 39 passing).
relations:
- decomposes: epic:slice-12-bigint
- depends_on: story:swell-num-bigint-core
- depends_on: story:dynamic-import
scope:
- confidence: cited
  path: conformance/host/requirements.txt
- confidence: cited
  path: crates/compiler/src/bytecode.rs
- confidence: cited
  path: crates/compiler/src/disasm.rs
- confidence: cited
  path: crates/compiler/src/expression.rs
- confidence: cited
  path: crates/compiler/src/lib.rs
- confidence: cited
  path: crates/compiler/src/resolve.rs
- confidence: inferred
  path: crates/swell/src/heap/bigint.rs
- confidence: cited
  path: crates/swell/src/heap/collect.rs
- confidence: cited
  path: crates/swell/src/heap/mod.rs
- confidence: cited
  path: crates/swell/src/host/mod.rs
- confidence: cited
  path: crates/swell/src/interp/dispatch.rs
- confidence: cited
  path: crates/swell/src/object/keyed_entries.rs
- confidence: inferred
  path: crates/swell/src/ops/bigint.rs
- confidence: cited
  path: crates/swell/src/ops/conversion.rs
- confidence: cited
  path: crates/swell/src/ops/mod.rs
- confidence: cited
  path: crates/swell/src/ops/testing.rs
- confidence: cited
  path: crates/swell/src/value.rs
- confidence: inferred
  path: crates/swell/tests/bigint_values.rs
- confidence: cited
  path: crates/swell/tests/dynamic_function.rs
- confidence: cited
  path: crates/swell/tests/host_objects.rs
- confidence: cited
  path: crates/swell/tests/interrupt.rs
- confidence: cited
  path: crates/syntax/src/ast.rs
- confidence: cited
  path: crates/syntax/src/lexer.rs
- confidence: cited
  path: crates/syntax/src/parser/mod.rs
- confidence: inferred
  path: crates/syntax/tests/sources/early-errors
- confidence: cited
  path: crates/syntax/tests/sources/refused/bigint-literal.js
- confidence: inferred
  path: crates/syntax/tests/sources/valid/bigint-literals.js
- confidence: cited
  path: website/data/status.json
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T03:55:02Z", actor: "human:operator", revision: 11, executor: "agent:coordinator"}
- {from: "proposed", to: "active", at: "2026-11-28T03:55:02Z", actor: "human:operator", revision: 12, executor: "agent:coordinator"}
- {from: "active", to: "implemented", at: "2026-11-29T21:38:02Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":1,"review_outcome":3,"verification":1}}, executor: "agent:coordinator"}
---
## Context

Slice 12 brings `BigInt` (`epic:slice-12-bigint`; `docs/design/engine.md`, section 12, item 12, decisions 3, 4 and 6). This story makes the BigInt a value of the engine: its heap record and arena, its charges and the `bigint_bits` limit, the literals, `typeof`, ToBoolean, ToString and ToPropertyKey, unary `-` and `!`, strict equality, SameValue and SameValueZero (with BigInt keys of `Map` and `Set`), and HOST-219. It is in order 2: it depends on `story:swell-num-bigint-core` (the type, the text both ways, `literal_value`, the cost and size functions) and is built at the same time as `story:swell-num-bigint-powers-shifts-and-bits`, with which it shares no file. The three stories of order 3 depend on it.

Measured by the decomposition on `f962c324` with the full run of that commit (`test262-slice 12 381 760 0 0 381 39 342 0`, equal to `conformance/test262/expected.txt` there): the lexer refuses every BigInt literal (`crates/syntax/src/lexer.rs` line 570, "BigInt literal is not supported before slice 12"), so no BigInt value can be made, and the engine answers `Terminated(EngineFault)` wherever one would arrive (the arms that say "No BigInt exists before slice 12"). The list of this story, `docs/plan/slice-12/story-values.cases.txt`, holds the 146 cases of the key `values` of `docs/plan/slice-12/scan.tsv` (the command is in the head of `docs/plan/slice-12/scan.awk`), 291 runs: 107 cases fail, every one of their 213 failing runs on "BigInt literal is not supported before slice 12" (18 of them inside `temporalHelpers.js`, which 9 cases of `built-ins/Array/fromAsync` include and whose BigInt functions they do not call); 39 cases pass already, the negative cases of `language/literals/bigint` (an exponent, a fraction, a legacy octal-like or non-octal prefix, a misplaced separator), whose expected `SyntaxError` the refusal gives today and the lexer's own errors must give after this story. By directory: `language/literals/bigint` 59, `built-ins/Set/prototype` 21 (the set methods given a BigInt where a set-like object or a size is read), `built-ins/Array/fromAsync` 14, `built-ins/RegExp/prototype` 10 (`this-val-non-obj`), `language/expressions/strict-equals` 7 and `strict-does-not-equals` 7, `built-ins/Promise` 4, `built-ins/Object` 3 (`setPrototypeOf`, `defineProperty`, `defineProperties`), `language/expressions/logical-assignment` 3, `language/statements/class/elements` 2 (a private field read and written on a BigInt receiver), `language/expressions/assignment/destructuring` 2, `built-ins/Map` 2 and `built-ins/Set/bigint-number-same-value` 1 (BigInt keys), and one each of `Math/sumPrecise`, `Number/prototype/toFixed`, `String/fromCharCode`, `Array/prototype/toSorted`, `AsyncIteratorPrototype`, `harness/compare-array-message`, `harness/testIntl-getLocaleBaseName`, `language/expressions/object/literal-property-name-bigint`, `unary-minus`, `unary-plus` and `logical-not`. A case of the list that ends on a part outside this story is reported with that part, and the coordinator takes it off the list by a commit on the wave branch whose body names that part and adds it, in the same commit, to `docs/plan/slice-12/close-later.tsv` (path, the story that takes it, one reason), which `sh docs/plan/slice-12/lists.sh` counts as a list; the acceptance reads the list as committed there when the wave closes.

The 3 cases of `strict-equals`, `strict-does-not-equals` and `unary-minus` that make a wrapper object (`Object(2n)`) are not on this list: ToObject of a BigInt is `story:bigint-constructor-and-prototype`'s, and the scan gives them to that story.

Line numbers in this body are those of `f962c324`; every anchor is found by its name (a function, a variant, a test, a quoted comment). Slice 11 is delivered first, and its stories write many of the frontend, heap and dispatch files this story writes, so the lines will have moved when the unit starts; the coordinator sets the edges between the two slices on the join.

HOST-219 (`docs/design/host-interface.md` line 1916, `[slice 12]`) is this story's: a BigInt kept only in a host object's data and listed by its `trace` survives `collect`.

## Domain relations

- A heap BigInt record → its limbs: one to one, owned, charged with the record and credited at its sweep; the record is immutable after it is made — inferable (inferred from `docs/design/engine.md` decision 4, "Heap": "arenas, one per kind of thing (objects, strings, `BigInt` digits, ...)", and "Memory budget": "`BigInt` limbs" charged; ECMA-262 6.1.6.2 makes a BigInt a primitive, so nothing changes it; no ess/1 document declares it: `spec/domains/host.yaml` holds no engine value).
- A host object's data → a BigInt it keeps: many to one, not owned, kept alive while the host's `trace` lists it — inferable (inferred from `docs/design/host-interface.md`, HOST-109, HOST-218 and HOST-219, decision 15; no ess/1 document declares it).
- A Map or Set table → a BigInt key: many to one, not owned; two BigInts of one value are one key — inferable (inferred from ECMA-262 SameValueZero, `#sec-samevaluezero`, and `crates/swell/src/object/keyed_entries.rs` lines 128 to 162, `EntryKey`; no ess/1 document declares it).

## Change

Failing tests first: the tests below are written before the code and fail on the base (a BigInt literal is refused, so every script of them ends in a `SyntaxError`, and the new test files do not exist).

- The frontend. `crates/syntax/src/lexer.rs`: the refusal of line 570 becomes the token: the literal's text without its `n` and a flag, in the same `TokenKind::Number(NumberLiteral { .. })`; the module comment's line 20 no longer names BigInt literals among the refusals. `crates/syntax/src/ast.rs`: `NumberLiteral` (line 54) gets `pub bigint: bool`; `crates/syntax/src/parser/mod.rs` `copy_number` (line 368) copies it. The cases where the lexer's own error must now give the `SyntaxError` the refusal gave (the 39 passing cases) need no new code: a fraction, an exponent and a legacy octal-like or non-octal decimal prefix before `n` already fail as "identifier start immediately after a numeric literal" (line 572), and separators are checked before (`digits`). `crates/syntax/tests/sources/refused/bigint-literal.js` is deleted; `crates/syntax/tests/sources/valid/bigint-literals.js` (new) holds every form (`0n`, `1_000n`, `0x1Fn`, `0o17n`, `0b101n`, a literal of 40 digits) and its header in the form of its directory's other files; and five sources under `crates/syntax/tests/sources/early-errors/` (new), each in the form of that directory, for `08n`, `07n`, `1.5n`, `1e3n` and `1_n`.
- The compiler. `crates/compiler/src/bytecode.rs`: `Code::bigints: Vec<Vec<u64>>` beside `numbers` (line 1442; the limbs of each literal's value, least significant first, each value once), charged as `numbers` is (the buffer list at line 1529); `Instruction::BigInt(u32)` ("`[] -> [n]`: the BigInt constant `bigints[k]`") inserted after `Number(u32)` (line 72) and in the list of line 1002 beside `Instruction::Number(_)`; the instruction stays 12 bytes (`class.rs` line 725 holds it). `crates/compiler/src/lib.rs`, the constant pool, on the model of the Numbers': `struct Constants` (lines 326 to 332) gets `bigints` beside `numbers` and `bigint_index` beside `number_index` (keyed by sign and limbs, so each value is stored once), charged through the `Meter` as `numbers` is; `Constants::bigint(&mut self, value, m: &Meter<'_>)` beside `Constants::number` (line 361); the emitter's `bigint(&mut self, value)` beside its `number` (line 753), which the `Expr::Number` arm calls; the `Code { .. }` literal (line 305) takes `bigints: constants.bigints` beside `numbers: constants.numbers` (line 313); and `code_walk` (line 1457, in `mod tests`, read at line 1515) adds the bytes of `code.bigints` (its capacity and each value's limbs) as it adds `bytes::<f64>(code.numbers.capacity())`, so its test still equals the charge. `crates/compiler/src/expression.rs` (`Expr::Number`, line 356): a literal with `bigint` set is converted with `swell_num::bigint::literal_value`, its result's limbs and the conversion's scratch charged through the compile step's `Meter` before it converts (`from_radix_digits_cost`), and emitted as `Instruction::BigInt` (decided by the decomposition: the value is made at compile time, once per compilation, not once per execution). `crates/compiler/src/resolve.rs` (`PropertyKey::Number`, line 2742): the property name of a BigInt literal is the decimal text of its value (`#sec-static-semantics-propname`: "the result of ToString of NumericValue"; `{ 0x10n: 1 }` names `"16"`). `crates/compiler/src/disasm.rs` prints the new instruction (beside the `number` helper, line 246, and its use at line 273). The interpreter reads the pool beside `number_constant` (`crates/swell/src/interp/dispatch.rs` line 660). Matches over `Instruction` that list no `Number` arm (`crates/compiler/tests/compile.rs` line 216, `interp/class.rs`) have a catch-all arm and need nothing.
- The heap. `crates/swell/src/heap/bigint.rs` (new; its `mod` line in `heap/mod.rs`): `BigIntRecord { negative: bool, limbs: Box<[u64]> }`, what it owns (`8 × limbs` bytes) and its kind site for the counting build; `Heap::bigints: Arena<BigIntRecord>` after `scripts` (`heap/mod.rs`, the field at line 313), made in `Heap::new` (line 353) and added to every sum and walk over the arenas that lists `scripts` (lines 372 to 466: `ledger_floor`, `capacity_charge`, `slot_total`, `free_list_growths`, `live_bytes`, `clear_marks`); `Heap::check_value` (lines 622 to 631) answers from the arena (`no_arena` goes when nothing calls it). `crates/swell/src/host/mod.rs`, `scoped_get` (line 217): `Value::BigInt(_)` joins `Value::String(_) | Value::Symbol(_) | Value::Object(_)`, the values that name a record and are handed out to the running scope (HOST-170), since a BigInt now names one. `crates/swell/src/heap/collect.rs`: `Item::BigInt(Handle)` replaces `Item::NoArena` (line 66), `Mark::value` pushes it (line 186), the workspace of the arena beside `scripts` (lines 82, 111, 132, 145, 174, 218, 299), the leaf mark (a BigInt holds no handle) and the sweep after `heap.scripts.sweep()` (line 414) whose credit is added as the others are; the layout test of the collector gets a BigInt record. `crates/swell/src/value.rs`: the doc comment of `BigIntRef` (line 51) drops "No BigInt exists before slice 12". `crates/swell/src/ops/bigint.rs` (new; its `mod` line in `ops/mod.rs`): `Agent::new_bigint(value: swell_num::bigint::BigInt, limited: bool) -> Completion<BigIntRef>` (the record charged before it is made, `Terminated(MemoryBudget)` when the budget refuses; with `limited`, a magnitude longer than `bigint_bits` throws a `RangeError` before the record is made), `Agent::bigint_check_bits(lower: u64) -> Completion<()>` (the `RangeError` before computing when the lower bound of a result is above `bigint_bits`; the message names `bigint_bits`), `Agent::bigint_charge(cost: Cost) -> Completion<Held>` (in the order the engine charges a String it builds, `Agent::concatenate` in `crates/swell/src/ops/operators.rs`: the limit first, then `charge_steps` of the steps, then the reservation of the memory; here the steps of `limb_ops` charged before the work, decision 3, then `scratch_limbs` and `result_limbs` charged as one temporary before the work and credited when the operation returns, decision 4, as "Big integers in slice 4" charges the temporaries of a call; decided by the decomposition: steps and memory are precharged from the upper bounds of `swell_num`'s `<op>_cost`), and a reader of a record's sign and limbs that answers `Terminated(EngineFault)` for a stale handle. Every function this story adds has a caller in this story, so `slot task clippy` (`-D warnings`) finds no dead code: `new_bigint` is called by `Instruction::BigInt` (`limited` false) and by `negate` (`limited` true), `bigint_check_bits` by `negate` (the lower bound of `-x` is the bit length of `x`), `bigint_charge` by `negate` and ToString, the reader by ToString, `same_value_non_number` and the keys. StringToBigInt is not written here: its two first callers, `story:bigint-comparison-and-loose-equality` and `story:bigint-constructor-and-prototype`, are built at the same time, and each reads the String's units and calls `swell_num::bigint::string_to_bigint` itself, in a file it writes anyway. A literal's BigInt is not limited (a value from source text is bounded by the memory budget, as a String from source text is, `docs/design/host-interface.md` section 2 under the table of limits); every BigInt a later story computes is. `Instruction::BigInt` in `crates/swell/src/interp/dispatch.rs`, after the arm of `Instruction::Number`: a record made from the constant's limbs, a step per limb copied past the first.
- The value everywhere it arrives. `crates/swell/src/ops/conversion.rs`: ToBoolean (line 155: `0n` is false), ToString (line 299: the decimal text, `swell_num::bigint::to_radix(10)`, charged by `to_radix_cost` before the String is made, a step per code unit as `Number.prototype.toString` charges), ToPropertyKey (through ToString); the doc comment of ToNumeric (line 200) drops "No BigInt exists before slice 12". ToObject (line 334) is `story:bigint-constructor-and-prototype`'s and keeps its arm here. `crates/swell/src/ops/testing.rs`: `same_value_non_number` (line 103: equal sign and limbs, a step per limb compared past the first), so IsStrictlyEqual, SameValue and SameValueZero hold BigInts; the module comment (line 3) drops its sentence. `crates/swell/src/interp/dispatch.rs` `negate` (line 1086): ToNumeric, then a BigInt is negated (`BigInt::unaryMinus`, `-0n` is `0n`): `bigint_check_bits` of its bit length, `bigint_charge` of `neg_cost`, the record by `new_bigint(value, true)`; a Number as before. `crates/swell/src/object/keyed_entries.rs`: a BigInt key keyed by its value (`EntryKey::of_value` line 149 and `key_of_other` line 295): BigInt keys go through an interning of their own beside the atoms of Strings, or through a key that holds the handle of the first BigInt of that value the table met; the unit chooses and states which, both comparing sign and limbs and charging a step per limb compared; `-0` is no issue (a BigInt has one zero). `typeof` answers `"bigint"` already (`ops/operators.rs` line 161); `!` goes through ToBoolean.
- Tests that name the refusal. The BigInt literal stops being the engine's example of a refused source: `crates/swell/tests/interrupt.rs` `REFUSED` (line 252) and the two tests of `crates/swell/tests/dynamic_function.rs` that expect "BigInt literal is not supported before slice 12" (lines 808 and 1228) take a source refused for slice 18, the one of `crates/syntax/tests/sources/refused/function-declaration-in-if-clause.js` (`if (a) function f() {}`, "function declaration as an if clause is not supported before slice 18"), with the expected message changed with it; they keep their names and what they assert.
- Tests, each in both collection modes, in `crates/swell/tests/bigint_values.rs` (new): `literals_of_every_form_have_their_value` (`String(x)` of `0n`, `1_000n`, `0x1Fn`, `0o17n`, `0b101n` and of a literal of 40 digits); `typeof_and_to_boolean`; `strict_equality_same_value_and_same_value_zero_compare_values` (two literals of one value made apart are `===`, `Object.is`, `[1n].includes(1n)`, `1n !== 1`, `0n !== -0`); `map_and_set_key_bigints_by_value` (`new Map([[18446744073709551616n, 1]]).get(18446744073709551616n)` is 1, `1n` and `1` are two keys, a Set of the same value added twice has size 1); `to_string_and_property_keys` (`${1n}`, `({ 0x10n: 1 })["16"]`, `o[1n]`, a class method named `1n`); `unary_minus_of_a_bigint` (`-0n` is `0n`, `Object.is(-0n, 0n)`); `unary_plus_and_to_number_throw_a_type_error`; `a_literal_is_charged_to_the_memory_budget` (a script holding a literal of 100,000 hexadecimal digits: `heap_bytes()` after its run, with the value kept, exceeds the reading before by at least 50,000 bytes, its 6,250 limbs; with `memory_bytes` set below the reading needed the run ends in `Terminated(MemoryBudget)`; the readings printed); `bigints_made_in_a_loop_are_collected` (10,000 negations in the default mode and 200 with `collect-every-safe-point`: after the script and one `collect()`, `live_bytes()` is within the bytes of 10 records of the reading before; the readings printed); `negation_reaches_bigint_bits` (`bigint_bits` 0: `-1n` throws a `RangeError` whose message names `bigint_bits`, `-0n` answers `0n`); that is 10 tests in this file, none on the base; and in `crates/swell/tests/host_objects.rs`, after its last test (`the_iteration_intrinsics_are_the_originals`, line 1771), the test of the requirement, the text of HOST-219: `host_219_a_bigint_kept_in_host_data_survives_collect` (a host function stores its argument `123456789012345678901234567890n` in a host object's data, listed by its `trace` with `Tracer::value`; the script drops its own reference; `collect()`; a second host function returns it, and the script `get() === 123456789012345678901234567890n` answers `Normal(true)`; without the `trace` line the second call's value answers `Err(HostError::StaleHandle)` from `root`, as HOST-218 shows for a String; and, as HOST-170 for an object, a third host function reads the BigInt with `cx.get` from the only root that holds it, drops that root, calls through `cx.call` a script function whose allocation starts a collection, and returns the value, which the script reads as `=== 123456789012345678901234567890n`, the hand-out of `scoped_get`). The syntax tests: `sources::` runs the new valid and early-error sources and no longer the deleted refused one.
- `crates/swell/tests/main.rs` (and `crates/syntax/tests/main.rs` or `crates/compiler/tests/main.rs` where a module is added) is generated and not in this story's scope: a unit that meets a conflict in it takes either side and runs `sh taskfiles/test-main.sh write`; the coordinator generates it again on the join.
- Bounds. Steps: a step per limb for a copy, a comparison and a conversion, charged before it (`ops/bigint.rs`); a literal made in a loop spends its copy each time. Memory: every record by its limbs before it is made, the arena's slots by capacity as every arena; a temporary of a conversion credited when it returns. `bigint_bits`: every BigInt this story computes at run time (negation) is limited; literals are not. Depth: nothing here calls script but ToPrimitive in ToNumeric of `negate`, unchanged. Run loop: the arms of `Instruction::BigInt` and of `negate` do their work in functions of their own; nothing is added to the frame of `Agent::execute`; the stack tests pass on seven eighths of `min_stack_bytes()`. Termination: a step or memory refusal ends the run before the record is made.
- Time ("Tests stay fast", the `AGENTS.md` of the folder that holds the repository, and `AGENTS.md`, "Commands and the gate"): a test is terminated at 60 s and counts as failed, and the gate fails when the wall time of its test steps passes 120 s. A test stays under 1.5 CPU seconds alone in the default mode and under 2 with a collection at every safe point, measured as `AGENTS.md` says (the test binary run with `--exact <name> --test-threads 1` in a pool job, user plus system); the unit times each test before it adds it and names each one over 1 CPU second; no loop of a test runs more than 10,000 iterations. A product several tests share is built once inside one test function or is a committed file, never in a `static`; no network request or model call; the unit runs the test binaries of its own change, never the whole gate and never a whole-workspace test run. Builds and tests go through the pool: `cargo` is the shim of the pool, anything else that compiles or tests is prefixed `slot`; a pool job ends after 10 minutes unless it names its time (`slot --timeout 30m` or `SLOT_TIMEOUT=30m`, at most 30 minutes); a script that only measures, probes or waits runs without the prefix. One integration-test binary per crate. No `unsafe`, no third-party crate, no panic, `unwrap`, `expect` or unchecked indexing; a reservation in `crates/swell/src` outside `ChargedVec` carries its `#[expect(clippy::disallowed_methods, reason = "...")]` naming its charge; no Python in any tool, test or command; intermediate files in the scratch directory.
- A unit that changes `crates/syntax/src/` runs `SWELL_FULL_COUNTS=1 cargo nextest run --locked -p swell-syntax --profile default --test main` (`AGENTS.md`, "The lane `slow` runs here before a hand-over"); a unit that changes `crates/swell/src` merges the wave branch into its head and runs `slot --timeout 30m task test-stack-profiles` there before it reports (`AGENTS.md`, "A change under `crates/swell/src` runs the stack lane on its merged head"). This story adds no function to the realm, so `task realm-places-expected` does not change.
- Size: about 1,400 lines (frontend 120, compiler 150, heap and collector 250, `ops/bigint.rs` 200, the conversions, equality, negation and keys 250, tests 450): one unit. Not cut further: no part of it can be shown without a literal, and a literal cannot be shown without the record.

## Requirements

HOST-219 (`docs/design/host-interface.md` line 1916): line 219 of `conformance/host/requirements.txt` moves from `pending slice 12` to `HOST-219 test swell::host_objects::host_219_a_bigint_kept_in_host_data_survives_collect`. `website/data/status.json` is written again (`task site-data`, which compiles nothing and takes no slot). No public name of the host interface changes (`conformance/host/surface.txt` unchanged; decided by the decomposition: no reader of a BigInt's digits for the host in this slice).

Writes: `crates/syntax/src/lexer.rs` (the refusal of line 570 and the comment of line 20), `crates/syntax/src/ast.rs` (`NumberLiteral`), `crates/syntax/src/parser/mod.rs` (`copy_number`), `crates/syntax/tests/sources/refused/bigint-literal.js` (deleted), `crates/syntax/tests/sources/valid/bigint-literals.js` (new), five files under `crates/syntax/tests/sources/early-errors/` (new), `crates/compiler/src/bytecode.rs`, `crates/compiler/src/lib.rs` (`Constants`, its `bigint` method, the emitter's `bigint`, the `Code` literal, and `code_walk` in `mod tests`), `crates/compiler/src/expression.rs`, `crates/compiler/src/resolve.rs`, `crates/compiler/src/disasm.rs`, `crates/swell/src/heap/bigint.rs` (new), `crates/swell/src/heap/mod.rs` (the field, `Heap::new`, the sums and walks over the arenas, `check_value`), `crates/swell/src/heap/collect.rs`, `crates/swell/src/host/mod.rs` (`scoped_get`), `crates/swell/src/value.rs` (a doc comment), `crates/swell/src/ops/bigint.rs` (new), `crates/swell/src/ops/mod.rs` (a `mod` line), `crates/swell/src/ops/conversion.rs` (ToBoolean, ToString, the doc comment of ToNumeric; not ToObject and its doc comment), `crates/swell/src/ops/testing.rs` (`same_value_non_number` and the module comment; not IsLooselyEqual nor IsLessThan), `crates/swell/src/interp/dispatch.rs` (the arm of `Instruction::BigInt` and `negate`; not `bit_not`, `increment`, `numeric_number` or `binary`), `crates/swell/src/object/keyed_entries.rs`, `crates/swell/tests/bigint_values.rs` (new), `crates/swell/tests/host_objects.rs` (one test after the last), `crates/swell/tests/interrupt.rs` (`REFUSED`), `crates/swell/tests/dynamic_function.rs` (the two expectations), `conformance/host/requirements.txt` (line 219), `website/data/status.json` (generated). Order 2, built at the same time as `story:swell-num-bigint-powers-shifts-and-bits`, which writes only files of `crates/num/`: no shared file. Ordered after this story by edges and writing files it writes, each in hunks of its own named in its body: `story:bigint-comparison-and-loose-equality` (`ops/testing.rs`: IsLooselyEqual and IsLessThan), `story:bigint-arithmetic-and-bitwise-operators` (`interp/dispatch.rs`: `bit_not`, `increment`, `numeric_number`; `ops/operators.rs`), `story:bigint-constructor-and-prototype` (`ops/conversion.rs`: ToObject). Not written: `crates/num/` (used as `story:swell-num-bigint-core` leaves it), `crates/swell/src/builtins/`, `crates/swell/src/realm/`, `crates/swell/src/object/builtin_function.rs`, `crates/swell/src/ops/operators.rs`, `crates/swell/src/host/` but `host/mod.rs` (the limit's field exists, `host/limits.rs` line 27), `crates/test262`, `docs/design/`, `conformance/test262/`, `conformance/host/surface.txt`, `CHANGELOG.md`. A unit that meets a file outside this line that its change cannot compile or pass without makes the smallest change there and reports it.

## Acceptance

The tests named in Change pass in both collection modes, run by the binaries of this change and not as a whole step, and the first command counts 10 tests under `bigint_values::` and the test `host_objects::host_219_a_bigint_kept_in_host_data_survives_collect`, the 11 named in Change (none on the base: the file and the test are new): `cargo nextest run --locked -p swell --test main -E 'test(/^bigint_values::/) | test(/^host_objects::/) | test(/^interrupt::/) | test(/^dynamic_function::/) | test(/^values::/) | test(/^conversion::/) | test(/^builtins_map_and_set::/) | test(/^builtins_weak_collections::/) | test(/^collect::/) | test(/^budgets::/) | test(/^limits_scripts::/) | test(/^termination::/) | test(/^fuzz::/) | test(/^language::/)'` and the same with `--features collect-every-safe-point`; `cargo nextest run --locked -p swell --lib` and the same with `--features collect-every-safe-point` (the layout test of the collector among them); `cargo nextest run --locked -p swell-syntax --test main` and `SWELL_FULL_COUNTS=1 cargo nextest run --locked -p swell-syntax --profile default --test main`; `cargo nextest run --locked -p swell-compiler`; `cargo nextest run --locked -p swell-test262`; each exits 0. `slot task clippy`, `slot task forbid-unsafe-check` and `slot task nostd-build` exit 0; `slot --timeout 30m task test-stack-profiles` exits 0 on the head merged with the wave branch; `sh taskfiles/test-main.sh check` exits 0; `test -n "$BASE" && git rev-parse --verify -q "$BASE^{commit}" >/dev/null && test -z "$(git log --no-merges --first-parent --format= --name-only "$BASE"..HEAD -- Cargo.lock '*/Cargo.toml' conformance/host/surface.txt crates/num)"` exits 0 (`BASE` is set to the commit the unit's branch was cut at, the join of the stories it depends on; the command exits 1 when `BASE` is empty or names no commit, so an unset `BASE` cannot pass with nothing read; the unit's own commits only, so a merge of the wave branch, which brings `crates/num` of `story:swell-num-bigint-powers-shifts-and-bits`, does not change the reading). `git grep -c 'refused("BigInt literal"' -- crates/syntax/src` prints nothing (1 file on its base); `grep -c '^HOST-219 pending slice 12$' conformance/host/requirements.txt` prints `0` (1 on its base); `grep -c 'pending slice 12$' conformance/host/requirements.txt` prints the count the unit reads on its base before its first change, less 1 (3 on `f962c324`); `slot task -d . -t taskfiles/host-requirements.yml host-requirements-check` exits 0; `task site-data-check` exits 0. The report gives the readings the memory tests print, each new test's CPU seconds in both modes and the sum of the CPU seconds of the 11 new tests in the default mode and in the collect mode; a test over its bound fails this acceptance.

test262. The full run is not the unit's: the unit runs the runner on a part of the checkout. With the list as committed on the wave branch when the wave closes, `git show "$WAVE:docs/plan/slice-12/story-values.cases.txt" > .out/story-values.cases.txt` (`WAVE` the wave branch the unit merges into), and the guard `docs/plan/slice-12/guard-literals.cases.txt` (the 246 cases outside slice 12 whose every run passes in the base run under `language/literals/numeric` and the expressions `typeof`, `logical-not`, `unary-minus`, `strict-equals` and `strict-does-not-equals`; its command is in the head of `docs/plan/slice-12/scan.awk`), `cat .out/story-values.cases.txt docs/plan/slice-12/guard-literals.cases.txt | LC_ALL=C sort -u > .out/part.cases.txt` and `sh docs/plan/slice-12/part.sh "$CHECKOUT" .out/test262-part .out/part.cases.txt` (`CHECKOUT` `.cache/test262/<commit of conformance/test262/PIN>`; 392 cases, 768 runs over the base run), then, in the background, `SLOT_TIMEOUT=30m cargo run --locked --release -q -p swell-test262 -- count --test262 .out/test262-part --design docs/design/engine.md --features conformance/test262/features.txt --runs .out/test262-part/runs.tsv > .out/test262-part/lines.txt` (one pool job: the part is 0.90 % of the 85,556 runs of the base run file, which makes every run of slices 1 to 19 but the 238 of slice 14's excluded and not-applicable cases that the design table's 85,794 counts; the decomposition timed no run, the unit names the part run's wall seconds in its report, and a part that does not end in the job is split by halves of its list), and the base run the coordinator made on the join the unit starts from copied to `.out/test262-base/runs.tsv`: (a) `sh docs/plan/slice-12/check.sh .out/story-values.cases.txt .out/test262-base/runs.tsv .out/test262-part/runs.tsv` exits 0 (over the decomposition's base run, restricted to the same cases, it exits 1, prints 213 lines `failing` and `passed 285 bound 285 B 285 F 107 R 107`); (b) `awk -F'\t' '$6 ~ /BigInt literal is not supported/' .out/test262-part/runs.tsv | wc -l` prints `0` (213 over the base run, restricted to the part). On the join, the coordinator's full run, made in parts, passes (a) over the whole run.

## Out of scope

Comparisons with `<`, `>`, `<=`, `>=`, `==` and `!=` (`story:bigint-comparison-and-loose-equality`); the binary operators, `~`, `++` and `--` (`story:bigint-arithmetic-and-bitwise-operators`); `%BigInt%`, `%BigInt.prototype%`, ToObject and the wrapper object (`story:bigint-constructor-and-prototype`); `JSON` and `Number` of a BigInt (`story:bigint-json-number-and-joined-cases`); the cases that need slice 11 (`docs/plan/slice-12/close-slice-11.cases.txt`, the close).

## As delivered

Delivered on `impl/bigvalues` at `74a3eab6` (base `5f09f906`; `65dd35e7` the work,
`489781ef` and `74a3eab6` two corrections, `5f09dd83` a merge of the wave branch), after
two adversary passes (`review-result:adversary-bigvalues-pass-1`,
`review-result:adversary-bigvalues-pass-2`) and the coordinator's read
(`review-result:bigvalues-coordinator-read`). Where the code differs from the text above,
the code holds:

- Size: 37 files against the wave branch, 2,802 lines added; `bigint_values.rs` holds 33
  tests (the text above counts 10), the compiler's `mod tests` 18.
- The record: `BigIntRecord` holds `value: swell_num::bigint::BigInt` (sign and limbs),
  not `limbs: Box<[u64]>`. `Heap::bigint(BigIntRef) -> Result<&BigInt, Access>` reads it
  without a copy.
- The functions of `crates/swell/src/ops/bigint.rs`: `new_bigint(value, limited)`,
  `bigint_check_bits(lower)`, `bigint_charge(Cost) -> Completion<Charge>` (the type is
  `Charge`, not `Held`), `bigint_shape(ref)` (sign, bit length, limbs),
  `bigint_constant(&[u64])`, `bigint_negate`, `bigint_to_string`, `bigint_equal`.
- The compiler: `Code::bigints: Vec<Vec<u64>>` is keyed by limbs only (a literal is never
  negative); `with_bigint_literal(text, m, f)` and `cost_bytes(Cost)` are `pub(crate)` in
  `crates/compiler/src/lib.rs`; `NumberLiteral::text` leaves off the `n`.
- The keys of `Map` and `Set`: an interning table of key BigInts beside the atom table
  (`BigIntKeys`, `crates/swell/src/heap/bigint.rs`), one key BigInt per value;
  `EntryKey::BigInt(BigIntRef)`, hash kind 7. An entry owns a copy of the limbs and holds
  the key's handle weakly; the keyed table's trace keeps the key alive; the sweep drops
  the entries whose BigInt died and credits the copies. Insert and lookup charge a step
  per limb before hashing.
- Steps of a literal's conversion, added by a ruling after pass 1: the frontend's ledger
  has a step channel (`Ledger::steps`, a provided method that charges nothing by default;
  `Stop::StepBudget`). The compiler charges the steps of `from_radix_digits_cost` before a
  literal's conversion and those of `to_radix_cost` before the decimal text of a BigInt
  property name, then the bytes. `Agent::entry_ledger` (`crates/swell/src/script.rs`)
  charges the running entry's budget and reads the interrupt first; `eval` and the
  `Function` constructors compile with it, and a refusal ends the run in
  `Terminated(StepBudget)`. This changed four files outside the line "Writes":
  `crates/syntax/src/ledger.rs`, `crates/syntax/src/regexp.rs` (one match arm),
  `crates/swell/src/script.rs` and `crates/swell/src/dynamic_code.rs`.
- Outside an entry (the host's `parse_script` and `parse_module`, and `Cx::parse_script`
  inside one) the conversion charges no step and reads no interrupt: the source's
  length, which the memory budget bounds, bounds it
  (`story:a-host-compile-of-a-long-bigint-literal-is-bounded-in-time`, a backlog draft).
- A literal is not limited by `bigint_bits`, also in `eval` code
  (`a_literal_in_eval_code_is_not_limited_by_bigint_bits`).
- A method named by a BigInt literal is converted twice, once for the function's name
  and once for the key, and charged for both
  (`a_method_named_by_a_bigint_literal_is_charged_its_steps_twice`).
- Six places end a script with a BigInt in `Terminated(EngineFault)` until their stories:
  `ops/operators.rs` (the binary operators), `numeric_number` and `increment` of
  `interp/dispatch.rs` (`story:bigint-arithmetic-and-bitwise-operators`); ToObject in
  `ops/conversion.rs` (`story:bigint-constructor-and-prototype`); `builtins/number.rs`
  and `builtins/json/mod.rs` (`story:bigint-json-number-and-joined-cases`). The test
  `no_script_with_a_bigint_reaches_an_engine_fault` holds 44 sources, each with its
  owner, and the list `PENDING` of those three stories: a story takes its name out of
  the list as its first step, and the close of the slice asserts the list is empty. A
  second table of that test holds five answers of today that
  `story:bigint-comparison-and-loose-equality` changes (`1n == 1`, `1n == '1'` and
  `1n == true` answer `false`; `1n < 2n` and `1n <= 2` throw a `TypeError`), and
  `sources_beside_the_table` asserts the fault for three sources that reach ToObject
  (`typeof 1n.x`, `delete 1n.x`, `1n.f?.()`).
- Two tests were cut for their CPU seconds with a collection at every safe point:
  `bigints_made_in_a_loop_are_collected` runs 40 negations there (the text above says
  200), and the literal forms and the temporary of a negation run fewer rounds.
- The test262 part run of the story's list on `65dd35e7`: 392 files passed, 107 of them
  anew.

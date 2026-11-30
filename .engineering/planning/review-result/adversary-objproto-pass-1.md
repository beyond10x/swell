---
format: aep.planning-md/3
id: review-result:adversary-objproto-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit objproto: one blocker (the lookup walk did not hold its level across a trap), seven mutants passed the tests; corrected'
relations:
- reviews: story:annexb-object-proto-and-accessors
revision: 1
---
Adversary pass 1 on the unit objproto of wave big-4, on impl/objproto at c97074c3 (before the correction 7d39d61c), 2026-11-30.
The adversary's own report follows as it was given.

unit: objproto (story annexb-object-proto-and-accessors), branch impl/objproto head c97074c3 plus my uncommitted cases; base c4a79e4a
verdict: NEEDS-CHANGE (one blocker: the lookup walk faults the engine under collection)
cases: executed 69→84 (default mode, unit filter; collect mode 68→83), red 3 in collect mode, 0 in default mode
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 14 paths, all in `<scratch>/wave4/objproto/adversary-1/` (part 6)
needs-coordinator: none

## 1. Diff stat

```
 crates/swell/tests/builtins_object.rs | 474 ++++++++++++++++++++++++++++++++++
 1 file changed, 474 insertions(+)
```
`git status --short` shows only that file. I planted mutants in `legacy.rs` three times and restored it each time from a saved copy. The file is byte-identical to HEAD now. The tree was mine alone and no other agent ran in it.

## 2. Cases added

All are in `crates/swell/tests/builtins_object.rs`, named `adversary_*`, 15 in total. Eleven run a script in both sloppy and strict mode against the clause and pass.
- `adversary_get_proto_against_its_clause`: this undefined or null, primitives, Proxy trap called once, null-prototype object.
- `adversary_set_proto_against_its_clause`: check order, no trap on a non-object value, cycle, non-extensible, Proxy returning false, immutable `Object.prototype`, `Reflect.set` receivers.
- `adversary_the_five_properties_have_the_attributes_of_their_clauses`: attributes, name, length, no `prototype`, `new` throws, own key list.
- `adversary_define_accessor_against_its_clause`: step order, defined descriptor, other half kept, Proxy trap descriptor, `length`, Symbol and index keys, primitive this.
- `adversary_lookup_accessor_against_its_clause`: walk stops at an own data property or own accessor, Proxy trap order, throwing traps, revoked Proxy.
- `adversary_literals_json_and_assign_with_the_accessor`: literals, JSON, `Object.assign`, spread, and a deleted or replaced `__proto__`.
- `adversary_the_getter_of_another_realm_uses_its_own_realm`.
- `adversary_an_endless_proxy_chain_ends_in_the_step_budget`: three shapes, all end in `Terminated(StepBudget)`.
- `adversary_an_endless_proxy_chain_that_grows_ends_in_the_memory_budget`: ends in `Terminated(MemoryBudget)`.
- `adversary_a_wrapper_survives_the_key_conversion_of_a_lookup` and `adversary_a_wrapper_survives_the_key_conversion_of_a_define`: green in both modes.
- `adversary_a_define_through_a_proxy_survives_collections`: green in both modes.

Three cases are red in collect mode. They are green in default mode, where no collection runs in these scripts.
- `adversary_a_fresh_proxy_level_survives_its_own_get_own_property_trap`: the trap of the first Proxy returns a new Proxy whose `getOwnPropertyDescriptor` trap makes garbage.
- `adversary_a_proxy_held_only_by_a_fresh_object_survives_its_trap`: the same, with a fresh ordinary object holding the Proxy.
- `adversary_a_lookup_through_fresh_proxies_survives_collections`: 50 fresh levels with garbage in each trap.

Red output of each, run alone first (`run3-collect.log` for the first two, `run2-collect.log` for the third):
```
panicked at crates/swell/tests/builtins_object.rs:994:5:
  left: Terminated(EngineFault)
 right: Normal("\"undefined\"")
```
The third one has the right side `Normal("\"function,undefined,undefined,function,true,undefined,function\"")`.

First run of the cases (`run1.log`): three were red because of my own wrong expected strings. I miscounted two lists and mistook a getter-only accessor for a setter. The found values equalled the clause's answer. I corrected the strings; they are not findings.

## 3. Suite runs, after the cases existed

```
cargo nextest run --locked -p swell --features collect-every-safe-point --config .cargo/collect-profile.toml --cargo-profile collect --profile default --test main -E 'test(/adversary_/)'
  -> 10 run, 9 passed, 1 failed (EngineFault); the 5 later minimal cases: 6 run, 3 passed, 3 failed
cargo nextest run --locked -p swell -E 'test(/^builtins_object::/) | test(/^builtins_symbol_values::/) | test(/^language::/) | test(/^builtins::object::/)'
  -> Summary [3.181s] 84 tests run: 84 passed, 2483 skipped
same filter, collect profile
  -> Summary [1.221s] 83 tests run: 80 passed, 3 failed (the three above), 2430 skipped
cargo nextest run --locked -p swell-test262
  -> Summary [1.193s] 87 tests run: 87 passed
```
Mutants, run as `test(/^builtins_object::/)` on the main binary:
- Group A, 10 red in all:
  - M1: callable check after ToPropertyKey, caught by `adversary_define_accessor_against_its_clause` only.
  - M4: walk stops at the first object. This is the only one the unit's own test (`a_lookup_of_a_long_prototype_chain_charges_a_step_per_hop`) also catches. Mine caught it too, in `adversary_lookup_accessor_against_its_clause`.
  - M6: setter checks proto type before the `this` check, caught by `adversary_set_proto_against_its_clause`.
  - M8: getter without ToObject, caught by `adversary_get_proto_against_its_clause`.
- Group B, 3 red:
  - M2: `enumerable` false in the define.
  - M5: walk not stopping at a data property.
  - M7: setter not throwing on false.
- Group C, 1 red:
  - M3: `Some(None)` in the getter's descriptor, erasing the setter.

Group A is attributed by which test failed, since the four mutants touch different functions. Groups B and C were checked the same way. Each mutant in B and C was caught only by the matching case of mine.

My slowest cases in collect mode: 0.33 s (memory budget) and 0.28 s (step budget). Every case is under 1.5 s in default mode and under 2 s in collect mode.

## 4. Findings

**F1. Blocker.** `crates/swell/src/builtins/object/legacy.rs:254` and `:267`, introduced.
- Measured: with a collection at every safe point, the walk ends in `Terminated(EngineFault)`. It reads the level's `[[GetOwnProperty]]` at :254, which runs a Proxy trap, then asks the same level for `[[GetPrototypeOf]]` at :267.
- Cause: `proxy_get_own_property_steps` (`object/proxy.rs:525`) keeps only target and handler, and releases them on return. A level returned fresh by an earlier `getPrototypeOf` trap is held by nothing, so it can be collected during the trap.
- The module doc ("each object … used only by the calls that read it, at once") is false for this loop, which uses each level twice.
- Reached by: any script that builds a Proxy chain with fresh levels and calls `__lookupGetter__` or `__lookupSetter__` once a collection runs. The shapes are `getPrototypeOf` returning `new Proxy(...)` and a trap that allocates. No host and no flag is needed.
- Default mode: the same scripts pass, because no collection ran.
- Fix, not applied: reserve one kept slot before the loop and overwrite it with `Value::Object(parent)` at each hop. `self.kept` then does not grow per hop, and `release(mark)` still frees it.
- Not shown (code reading only): chains of 100,000 ordinary objects. The loop makes no per-hop `keep`, and `in_proxy_method` releases at exit.

**F2. Warning.** `crates/swell/tests/builtins_object.rs:880`, introduced.
- Measured: the unit's tests catch only 1 of the 8 mutants, the step charge, so the other 7 passed its own suite. The missed ones are M1, M2, M3, M5, M6, M7 and M8. Every one is caught once my `adversary_*` cases are in.
- Reached by: nothing beyond the suite. Keep my cases; they name what was missing.

Other answers:
- Key order: no test262 case fixes the order of `Object.prototype`'s own keys. `getOwnPropertyNames-__proto__.js` in the staging `sm` tests only uses `indexOf`.
- Base versus head: I did not move the tree to the base, so these base answers come from reading its code.
  - Object literal `{__proto__: x}` and `JSON.parse('{"__proto__":1}')`: unchanged. The literal sets the prototype; JSON makes an own data property.
  - `Object.assign({}, JSON.parse('{"__proto__":{"x":1}}'))`: on the base it made an own data property `__proto__`. On the head it calls the setter, so `x` is 1 and no own key exists.
  - Spread: own data property on both.
  - Head result of `delete Object.prototype.__proto__` followed by a literal `{__proto__: p}`: still sets the prototype. `adversary_literals_json_and_assign_with_the_accessor` asserts this.

## 5. Attacked and not broken

- `get __proto__`: this undefined or null, every primitive, Proxy trap count, null-prototype object. All as the clause says.
- `set __proto__`: check order, immutable `Object.prototype` (`= {}` throws, `= null` is fine), `Reflect.set` receivers, Proxy returning false. All as the clause says.
- Names, lengths, attributes, no `prototype`, `new` throws, the five keys non-enumerable. All as the clause says.
- `__defineGetter__` and `__defineSetter__`: step order, other half kept, `{get, enumerable, configurable}` seen by the Proxy trap, `length` and index keys, String wrappers. All correct.
- Lookups: Proxy trap order, errors from traps, revoked Proxy, own data property or own accessor stops the walk.
- Endless chains end in `StepBudget` (self, fresh and trap-returns-itself) and `MemoryBudget`.
- Cross-realm getter wraps in its own realm's `Number.prototype`.
- A wrapper made by ToObject, and a Proxy receiver of the define, survive the key conversion in collect mode.

Not attacked: `task test-realm-sizes`, the whole workspace, `-p swell-test262` beyond its own tests, and the part-run lines (`.out/test262-part/runs.tsv`).

## 6. Paths written outside the worktree

All under `<scratch>/wave4/objproto/adversary-1/`:
- `append.rs`, `append2.rs`, `joined.rs`
- `legacy.rs.orig`
- `run1.log`, `run2-collect.log`, `run3-collect.log`
- `mutantA.log`, `mutantB.log`, `mutantC.log`
- `suite-default.log`, `suite-collect.log`, `t262pkg.log`
- `legacy.rs.orig` is the saved copy of `legacy.rs`, from which I restored it.

```findings
- file: crates/swell/src/builtins/object/legacy.rs
  line: 267
  category: concurrency
  severity: blocker
  verdict: CONFIRMED
  origin: introduced
  message: 'the lookup walk reads get_own_property (runs a Proxy trap, collection possible) and then get_prototype_of on the same unrooted level, so with a collection at every safe point a fresh Proxy chain ends in Terminated(EngineFault); keep the current object in a reserved kept slot replaced at each hop'
- file: crates/swell/tests/builtins_object.rs
  line: 880
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the unit tests catch only the step-charge mutant and 7 others pass them (callable check after ToPropertyKey, enumerable false, Some(None) set in the getter, walk not stopping at a data property, setter proto check before the this check, setter not throwing on false, GetProto without ToObject); the adversary_* cases catch all seven'
```

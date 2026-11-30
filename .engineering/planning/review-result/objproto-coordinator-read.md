---
format: aep.planning-md/3
id: review-result:objproto-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit objproto after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:annexb-object-proto-and-accessors
revision: 1
---
Coordinator's read of the unit `objproto` (`story:annexb-object-proto-and-accessors`,
wave big-4, slice 18) after one adversary pass and one correction, 2026-11-30. Verdict:
ready to merge into the wave branch.

What the unit is. The five properties Annex B adds to `%Object.prototype%`
(`#sec-object.prototype.__proto__` and the four legacy accessor methods): the accessor
`__proto__` (`get __proto__`, length 0; `set __proto__`, length 1) and the methods
`__defineGetter__`, `__defineSetter__`, `__lookupGetter__` and `__lookupSetter__`, as
the group `legacy` of `crates/swell/src/builtins/object/legacy.rs` (280 lines), the
fourth group of `builtins/object/`. The accessor is defined after the methods of the
base and before those of the groups. Two commits on the base `c4a79e4a`: `c97074c3` and
`7d39d61c` (the correction). 7 files; outside `legacy.rs` the source changes are the
group's lines in `builtins/object/mod.rs` and `set_kept` of
`builtins/array/iteration.rs` made `pub(crate)`.

Pass 1 (on `c97074c3`): one blocker and one warning.

- Blocker: the walk of `__lookupGetter__` and `__lookupSetter__` called
  [[GetOwnProperty]] on a level (a Proxy trap may run, and a collection with it) and
  then [[GetPrototypeOf]] on the same level, which nothing held when an earlier
  `getPrototypeOf` trap had answered a new object. With a collection at every safe
  point three cases of the pass ended in `Terminated(EngineFault)`.
- Seven of eight mutants passed the unit's tests: the callable check after
  ToPropertyKey, `enumerable` false, `Some(None)` set for the other half, the walk not
  stopping at a data property, the setter's check of the value before the check of
  `this`, the setter not throwing on false, the getter without ToObject.
- What held: 15 cases against the clauses in both modes of the language, the
  attributes, the other realm, an endless Proxy chain ending in the step budget or the
  memory budget.

Correction (`7d39d61c`): the walk holds its current level in one slot of the kept
stack, taken before the loop and overwritten at each hop (`set_kept`), so the stack
does not grow with the chain. A unit test of `builtins/object/mod.rs`
(`a_lookup_holds_its_level_in_one_kept_slot_whatever_the_chain`) walks 5,000 objects
and reads the capacity of the kept stack; with a push per hop planted it fails ("the
kept stack grew to 8192 slots for a chain of 5000"). The unit did not use a memory
budget for it, as the correction asked: a push onto the kept stack is not charged. The
pass's 15 cases are the unit's; each of the seven mutants fails a test, shown per
mutant. The step pins of two for-in tests of `proxy_shape_traps.rs` gain 5 each for the
five new keys. The filter of `swell`: 156 passed in the default mode, 152 with a
collection at every safe point; `swell-test262`: 87 passed.

Read by the coordinator on `7d39d61c`: `legacy.rs` (the module text and the walk), the
diff of `builtins/object/mod.rs`, the generated lines (`realm_places.txt` plus six
places, the sizes line), the reports. A change of behaviour to name in the changelog:
`Object.assign` and every other Set of the key `__proto__` on an ordinary object now
calls the setter; `JSON.parse`, the spread and a literal's computed key are unchanged.

From the unit's reading, not changed by it and not verified by the coordinator: the
ordinary walks of `object/ordinary.rs` (`has_property_walk`, `get_walk`, the set walk)
use one level for two calls with a safe point between them when the level is a host
object with an override table; the level is held by nothing between the calls when a
host override's [[GetPrototypeOf]] answered a new object. It goes to the backlog as a
finding older than this wave.

The part run of the story on `7d39d61c`: `test262-slice 18 76 152 0 0 76 76 0 0`,
`passed 76 bound 76 B 3 F 73 R 0`; the guard list `passed 2656 bound 2656 B 2656 F 0 R
0`. `task test-realm-sizes`: the unit's tests green at every size in both modes; one
older test red (`private_methods::a_direct_eval_finds_a_name_outside_ascii_and_through_escapes`,
size 128, default mode), not edited by the unit. Not run by the coordinator: the gate
and the full run.

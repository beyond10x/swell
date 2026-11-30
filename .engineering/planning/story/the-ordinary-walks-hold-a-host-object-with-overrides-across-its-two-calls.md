---
format: aep.planning-md/3
id: story:the-ordinary-walks-hold-a-host-object-with-overrides-across-its-two-calls
kind: story
status: draft
title: The ordinary walks hold a host object with overrides across its two calls
summary: has_property_walk, get_walk and the walk of [[Set]] make two calls on a host object with overrides with a safe point between them and keep the key and values, not the object. Found by reading; backlog, after the planned waves.
revision: 1
---
## Context

Found by reading, by the unit of `story:annexb-object-proto-and-accessors` (wave big-4) on
2026-11-30, while it corrected the same fault in its own walk. Not verified by a test: no
case shows it yet.

- The ordinary walks of `crates/swell/src/object/ordinary.rs` (`has_property_walk` near
  line 389, `get_walk` near line 426 and the walk of [[Set]] near line 487) make two calls
  on one level of the prototype chain when the level is a host object with a table of
  overrides: the call that asks the level for its own property, and the call that asks it
  for its prototype. A safe point lies between the two.
- `hold_for_walk` keeps the key and the values of the walk. It does not keep the level
  itself. A level that a host override's [[GetPrototypeOf]] answered as a new object is
  reachable from nothing between the two calls.
- With a collection at that safe point the level's record is freed and the second call
  reads a stale handle, which ends the run in `Terminated(EngineFault)`.
- The walk of `__lookupGetter__` and `__lookupSetter__` had the same fault across a Proxy
  trap; an adversary case showed it there and the unit fixed it with one kept slot per
  walk.
- Read at the same time and found in order: a Proxy parent is handed over without being
  asked for its own methods; `prototype_chain_holds` (`ops/objects.rs`) makes one call per
  level; the for-in `enumerate_chain` keeps each object from the first one whose methods
  may run code.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction: first a test with a host object
whose [[GetPrototypeOf]] override answers a new host object with overrides at every call,
run with a collection at every safe point, for each of the three walks; if it is red, the
walk keeps its current level in one kept slot for the time of the two calls, with the
room reserved before the walk, as the accessor walk does.

## Acceptance

To be written when the story is planned. At least: the three tests exist and pass in the
default mode and with a collection at every safe point; a mutant that drops the kept
slot fails each; the step counts of the walks over ordinary objects are unchanged.

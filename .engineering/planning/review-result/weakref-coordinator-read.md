---
format: aep.planning-md/3
id: review-result:weakref-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit weakref after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:weak-ref-and-kept-objects
revision: 1
---
Coordinator's read of the unit `weakref` (`story:weak-ref-and-kept-objects`, wave big-4,
slice 16) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. `WeakRef` with `deref()`, the agent's [[KeptAlive]] list and
`Cx::request_collection`. The constructor and every `deref()` that finds a target add the
target to the list (AddToKeptObjects), one step per call; the list is a set keyed by the
target, and its table is charged before it grows. The list is a root of the collector
(the seventh root site). After the mark phase and the ephemeron fixpoint the collector
makes the target of every marked WeakRef empty when the target is not marked; a WeakRef
traces nothing. `Cx::request_collection` sets a flag; the next safe point of the running
entry serves it, or the end of the outermost entry when no safe point came first; the
call itself never collects. The test262 host's `$262.gc()` calls it. HOST-89 and HOST-131
move from `pending slice 16` to a test each. Two commits on the base `88b4acdf`:
`0809754e` and `aff8d5b8` (the correction). 27 files, 1881 added lines, 11 removed.

Pass 1 (on `0809754e`): one defect, three mutants no test caught, one mutant the pass
could not test.

- Defect: a checkpoint that a host function makes inside a running script
  (`Cx::perform_microtask_checkpoint`) reached ClearKeptObjects, so
  `wr.deref(); t = undefined; checkpoint(); gc(); wr.deref()` answered `undefined` while
  the script that dereferenced still ran. `#sec-clear-kept-objects` asks that the list is
  emptied only when no synchronous execution is under way.
- Mutants that passed the unit's tests: the list cleared at the nested checkpoint that
  returns early inside a job; the prototype read before the check of the target; the
  refusal of a registered Symbol as a target removed.
- Not testable by the pass: the request flag left set after the safe point served it
  (a collection at every later safe point of the entry; no counter was exposed).
- What held: a target kept by the list survives every collection until the checkpoint
  returns; a target reachable only through an ephemeron value with an unmarked key is
  cleared; the bytes of the list are charged and given back; a collection with WeakRefs
  allocates nothing.

Correction (`aff8d5b8`): `run_microtasks` (`crates/swell/src/host/jobs.rs`) clears the
list only when no builtin activation is running and no proxy trap is on the stack, the
test `Agent::begin` uses for an outermost entry. A checkpoint from a host function inside
a running script, call or job runs its jobs and leaves the list. The pass's 15 cases are
the unit's (`crates/swell/tests/builtins_weak_ref_checkpoints.rs`, 16 tests with the one
the correction asked for: after the script ended and the host made its checkpoint, the
list is empty and the next collection clears the target). The runner gains the case
`a_collection_asked_for_inside_a_job_keeps_its_targets` with two fixtures. Five mutants
each fail a test: the correction taken out, the nested checkpoint clearing, the prototype
read first, the registered Symbol accepted, and the flag left set (a lib test counts the
collections of one request with the counting build's `Heap::collections`).

Results the unit reports on `aff8d5b8`: its filter 24 passed in the default mode and with
a collection at every safe point; the lib tests 49 passed; the guard tests 86 and 85;
`swell-test262` 90 passed; `cargo fmt` and clippy exit 0. The memory sweep of the pass
runs 0.114 s in the default mode and 1.916 s with a collection at every safe point.

Read by the coordinator on `aff8d5b8`: the diff of `host/jobs.rs`, `host/agent.rs`,
`host/mod.rs`, `heap/collect.rs`, `object/mod.rs`, `conformance/host/requirements.txt`
and `crates/test262/src/host.rs`, and the reports. One note for the merge order: the unit
of the gate's budget makes the pass after marking a list of kinds (`AfterMark`); the
WeakRef arm of this unit becomes a variant of that list when that unit merges the wave
branch.

The part run of the story on `aff8d5b8`: `passed 901 bound 901 B 870 F 31 R 0`; no case
ends in `WeakRef is not defined`. `task test-realm-sizes` exits 201 with five older tests
red at size 200, the same five before the correction, none of them the unit's and none
edited by it: `bigint_arithmetic::a_long_operation_ends_at_the_step_budget_before_it_computes`
and `bigint_arithmetic::a_long_result_over_the_limit_is_refused_before_any_charge` in the
default mode; `classes::a_class_made_in_a_loop_is_charged_and_freed`,
`proxy::memory_budget_in_a_trap_at_depth_leaves_no_count_and_no_bytes` and
`termination::an_agent_that_ended_in_memory_budget_runs_again_after_a_collection` with a
collection at every safe point. Not run by the coordinator: the gate and the full run.

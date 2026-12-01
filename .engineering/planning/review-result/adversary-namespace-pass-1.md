---
format: aep.planning-md/3
id: review-result:adversary-namespace-pass-1
kind: review-result
status: active
title: 'Adversary pass 1 on the unit namespace: green, 12 cases, none failing, 6 findings, 2 mutants the tests miss'
relations:
- reviews: story:module-namespace-objects
revision: 1
---
Adversary pass 1 on the unit namespace of wave big-3, on impl/namespace at 81bc18c7 (the unit's work), 2026-11-29.
The adversary's own report follows as it was given.

unit: namespace
verdict: green
cases: executed 507→519, red 0
origin: introduced 6, pre-existing 0, undecided 0
wrote-outside-worktree: <scratch>/wave3/namespace/adversary-1 (logs, mutant results, the scripts I ran)
needs-coordinator: yes

**No case of mine fails on `81bc18c7`.** The code meets the draft through every way a script can reach it that I tried. I found two gaps in the unit's tests, two arms that no test can tell apart from the ordinary method, one report figure that was measured another way than stated, and test rows that pin other holds' messages. I added 12 cases; two of them close the gaps. The coordinator should decide whether the unit takes them in, and pick up the merge note in finding 6.

**Findings**
1. **The trace of [[Module]] is not caught by the unit's tests.** I deleted `mark.push(Item::Module(self.0.module))` at `object/module_namespace.rs:72`; all unit tests stay green in both modes. `a_namespace_keeps_its_module_alive` keeps its module only through the resolution of its own `export let x`. My `adversary_a_namespace_of_re_exports_keeps_its_module_alive` (a module whose names all come from `export *`) fails under that change in both modes. Introduced.
2. **The trace of [[Namespace]] is not caught by the unit's tests.** I replaced `mark.object(namespace)` at `module/namespace.rs:33` with a no-op. No unit test fails. My `adversary_the_module_keeps_its_namespace` fails under it in both modes, and in collect mode `adversary_namespaces_in_a_cycle_…` fails too. Introduced.
3. **The [[Get]] arm (`object/mod.rs:564`) cannot be read by any test.** Without it, the ordinary [[Get]] calls the namespace's [[GetOwnProperty]] and gives the same values, errors and steps. The story says each arm is read by a test. The unit's report names only GetPrototypeOf and PreventExtensions as unreadable (both also survive their mutants, as it says). Introduced.
4. **The trace of each resolution's module (`object/module_namespace.rs:78`) changes nothing.** Those modules are also reached through [[Module]]'s loaded modules; the line is defensive. Introduced.
5. **"CPU seconds, each test alone" are wall times from one parallel run.** The unit's 16 times in `time-default.log` add up to exactly 0.269. Measured alone on the build node (user + system), the 16 take 0.227 s in default mode and 1.057 s in collect mode; the many-exports test 0.088 / 0.480. Within the bounds either way. Introduced.
6. **Test rows now pin other holds' messages.** `crates/syntax/tests/modules.rs:1208` now expects `top-level await`; `import_call.rs:491` and `:495` expect the `dynamic import` and `import.meta` messages. When those stories lift their holds they edit the same rows, so they will conflict at merge. The unit flagged the `modules.rs` row in `for-coordinator.md`. Introduced.

**Cases added** (uncommitted, in `<trees>/swell-impl-namespace/crates/swell/tests/module_namespaces.rs`, formatted with rustfmt; green in both modes, none over 0.5 s CPU):
- `adversary_every_door_of_the_internal_methods`: covers item 1, plus `class extends ns`, `new ns()`, `ns()`, `String(ns)` and the empty namespace under `Object.freeze`.
- `adversary_a_namespace_of_re_exports_keeps_its_module_alive` (catches finding 1).
- `adversary_uninitialized_bindings_through_every_door`: also through a prototype chain and a Proxy.
- `adversary_a_proxy_of_a_namespace_keeps_the_invariants`: a `get` trap answering 5 for an export returns 5, since writable is true.
- `adversary_export_names_sort_by_code_units_and_keep_their_keys`: `""`, `"00"`, `"4294967295"`, `__proto__`, a surrogate pair against U+E000; spread and `Object.assign` copy keys whose index form other objects order correctly.
- `adversary_star_exports_list_a_name_once_and_leave_out_the_ambiguous`: an unresolvable indirect export makes the link throw `SyntaxError`.
- `adversary_namespaces_in_a_cycle_read_before_and_after_their_bodies`: also `import x, * as ns`, and a namespace made at its first [[Get]].
- `adversary_a_namespace_held_only_weakly_goes_with_its_module`: WeakMap and WeakSet. The engine has no WeakRef.
- `adversary_the_module_keeps_its_namespace` (catches finding 2).
- `adversary_a_link_the_memory_budget_ends_leaves_every_module_unlinked`: every 16 bytes of room.
- `adversary_a_link_the_step_budget_ends_leaves_every_module_unlinked`.
- `adversary_the_syntax_around_namespaces_still_answers`.

**Answers to the brief's questions**
- **Index keys:** comparing an index key by its decimal digits is the code-unit order of its string, which is what the draft asks. `10` before `9` is code-unit order.
- **The failed run of the part:** it is `verify-dfs.js` ("counted refusal", `import()` is still held). It belongs to `story:dynamic-import` and is in the part only because a listed case names it by `./`. It is counted in neither B nor F, so it is outside the bound of 844.
- **A link the memory budget ends:** after a collection, each terminated attempt leaves one extra live-bytes step (+822 B, the namespace kept on its module) over the same sweep without namespaces. The draft allows this: a failed Link resets only [[Status]]. The graph without namespaces also grows by three bounded steps; that is older behaviour, not a leak per attempt.
- **Other `ObjectKind` / `KindTag` matches:**
  - is_array, has_call, has_construct, builtin_tag and the JSON matches answer correctly through their wildcard. `methods_may_run_code` false is right.
  - `get_prototype_of_is_exotic` answers false although the namespace's [[GetPrototypeOf]] is not the ordinary one. No script can see the difference, because its prototype is null.
- **Objects without a namespace in their chain:** they do nothing more than on the base (one more pattern in one match).
- **The hold:** every changed line of `crates/syntax` is listed in the diff I read. The three other holds still refuse with their own messages, and the early errors still answer. Three refusal rows were removed from `parser/module.rs`; those sources are parsed by other tests.
- **Library lines read:** about 560. No `unsafe`, `unwrap`, `expect`, panic or unchecked index; the only unchecked `+` (`middle + 1`) is bounded by `high`.

**Commands and results**

| Command | Result |
|---|---|
| `module_namespaces::` default / collect | 22 passed / 22 passed |
| acceptance filters + `--lib` + `module_namespaces::` default / collect | 519 passed / 496 passed |
| `swell-syntax --test main` | 132 passed |
| `slot --timeout 30m task clippy` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| `sh taskfiles/test-main.sh check` | 9 crates, as generated |
| `grep -c '"namespace import"' …/parser/mod.rs` | 0 |
| `git grep -n 'hold("namespace import"'` | nothing |
| `task test-stack-profiles` | release 7 passed, stack-debug 7 passed |
| `host-surface-check`, `host-requirements-check` | exit 0 |
| 32 mutants (`mutants.sh`, results in `mutants.results`) | 27 caught; 5 survived (GetPrototypeOf, PreventExtensions and [[Get]] arms, the two namespace traces). After my cases only the 4 that no test can tell apart survive. Each of the story's 10 tests fails under at least one mutant, but `a_namespace_keeps_its_module_alive` does not fail under the mutant of its own subject (finding 1). |
| Dropping the `KIND_SITES` line | caught by `collect::tests::mark_phase_calls_every_site_of_the_layout` |
| Making the array fast-path arm answer true | caught by `a_string_export_name_is_a_key_of_the_namespace` |
| Plants in my own fixture tree `.out/adv-part` (`instn-star-equality`, `own-property-keys-sort`, `has-property-str-found-uninit`) | all 3 Failed; the unplanted copies Passed |
| 10 test262 cases read | each runs its assertions |

**Not attacked**
- I did not measure the steps of `ns.x` for 1, 100 and 10,000 exports. By reading, a lookup is a binary search of ceil(log2(n+1)) probes (1, 7, 14). The unit's 300-export test and the lookup mutant hold that charge.
- `test-realm-sizes` (the unit adds nothing to the realm), the timing of the fuzz parts, and a part run of the whole list.
- I wrote no size test of my own; the unit's lib test asserts 8, 96 and 208 and passes.
- `git status --short` shows only `M crates/swell/tests/module_namespaces.rs`.

```findings
- file: crates/swell/src/object/module_namespace.rs
  line: 72
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Deleting the trace of [[Module]] keeps every unit test green in both modes because a_namespace_keeps_its_module_alive keeps its module through the resolution of its own export; adversary_a_namespace_of_re_exports_keeps_its_module_alive catches it.
- file: crates/swell/src/module/namespace.rs
  line: 33
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: Dropping the trace of NamespaceState is caught by no unit test; adversary_the_module_keeps_its_namespace catches it in both modes.
- file: crates/swell/src/object/mod.rs
  line: 564
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: The [[Get]] arm cannot be read by a test because the ordinary [[Get]] over the namespace's [[GetOwnProperty]] gives the same values, errors and steps, so the story's promise that each arm is read by a test cannot hold for it.
- file: crates/swell/src/object/module_namespace.rs
  line: 78
  category: mutant
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: The trace of each resolution's module changes nothing because those modules are reached through the loaded modules of [[Module]].
- file: .engineering/planning/story/module-namespace-objects.md
  line: 62
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: The reported CPU seconds of each new test alone are the wall times of one parallel nextest run (they sum to exactly 0.269); measured alone as user plus system they are 0.227 s default and 1.057 s collect, inside the bounds.
- file: crates/syntax/tests/modules.rs
  line: 1208
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: This row and import_call.rs rows 491 and 495 now expect the messages of the top-level await, dynamic import and import.meta holds, so the stories that lift those holds will conflict on the same rows at merge.
```

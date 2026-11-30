---
format: aep.planning-md/3
id: review-result:host187-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit host187 after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm
revision: 1
---
Coordinator's read of the unit `host187`
(`story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm`,
wave big-4) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. The fourth ceiling of decision 14 of the host interface bounded the rise
of `heap_bytes()` when a host builds a realm of 300 host functions and 40 host objects
with 600 definitions, and the free room of the arenas moved that rise with the size of the
realm (534,941 of 506,112 at a realm padded by 200 host functions). The unit replaces the
public constant `BINDINGS_REALM_HEAP_BYTES` (506,112) by `BINDINGS_REALM_LIVE_BYTES`
(330,240), a bound of the rise of `live_bytes()` between two readings that each follow two
collections. Commits on the wave branch at `54bb4890`: `0b8588db` (the unit), `9ff919fd`
(the wave branch at `097447dd` taken) and `9a400b80` (the correction).

Pass 1 (on `0b8588db`): 3 cases red in both modes, 8 probes; no leak.

- The rise of `live_bytes()` reads 287,232 at the realm `create_realm` makes and 293,504
  at every padding of it to 1,024 host functions. It is over the constant once the global
  has 499 to 512 own properties at the first reading (337,408): a property list and its
  index map double, and a list that passes 64, 128, 256 or 512 entries adds 6,272, 12,544,
  25,088 or 50,176 bytes. "At every size of the realm" did not hold.
- The 287 members defined on one prototype object raise it by 337,540 to 343,812: the
  constant is of one spread of the definitions.
- A sentence of the unit's texts sized a memory budget as `heap_bytes()` plus the free
  room plus the constant; a build under that budget ended in `Terminated(MemoryBudget)`
  at paddings of 383 to 512.
- The test stayed green without its two collections and with the roots of the host
  objects dropped: the words of HOST-187 on both were held by no assertion.
- The measured rises of `heap_bytes()` in the texts were compared with nothing.
- Entries of the unreleased changelog call the removed constant unchanged (the
  coordinator's).
- Older than the unit: a test of `generators.rs` compares `heap_bytes()` across an arena
  growth and is red at a padding of 64 in the default mode.

Correction (`9a400b80`), read in the diff of `host/limits.rs` and in the text of HOST-187.

- The constant stays 330,240. Its doc comment and HOST-187 name the spread (287 members
  over 13 prototype objects, at most 24 definitions on one; 273 properties over 27 other
  host objects; 14 definitions on the global) and the window (the global has fewer than
  499 own properties at the first reading), with the rule of the doubling.
- Three tests: the spread at the realm as it is; the window, where a build that passes
  64, 128 and 256 own properties on the global reads at most the constant (293,504,
  299,776, 312,320) and one that passes 512 reads over it and at most the constant plus
  50,176 (337,408); the spread, where 287 members on one prototype read 337,540, over the
  constant and at most the constant plus 25,088.
- A third reading after one more collection equals the second, and every binding is used
  through its root after the readings: the mutants "the two collections after the last
  definition removed" and "a host object's root dropped" fail named assertions.
- The sentence on sizing a memory budget is gone from the code, the design and the
  changelog text. The texts say that the rise of `heap_bytes()` has no constant, and the
  measured rises carry their date and the size of the realm (440 places).
- Six mutants each fail a named test, the constant at 293,503 and at 330,241 among them
  (the second through the test that compares the design's numbers with the engine's).

Results the unit reports on `9a400b80`: `task test-realm-sizes` reads
`realm-sizes: 0 run(s) red`; the module `host_objects` 33 passed in each mode;
`task host-requirements-check`, clippy and `cargo fmt` exit 0. CPU seconds of each of the
three tests alone: at most 0.085. `task host-surface-check` is red on the branch until the
changelog names the two constants and `HOST-187` under the host interface; the entry
follows the merge.

Open after the unit.

- The mutant "the two collections before the first reading removed" fails the window
  test only.
- The story's title says "at every size of the realm". Delivered is a ceiling of a named
  spread and a named window; the story's section on what was delivered says so.
- The story `host-functions-and-host-objects-are-charged-within-stated-ceilings` names
  the removed constant in its body; it is the record of an earlier delivery and stays.
- The test of `generators.rs` belongs to the second round of the tests that read the
  realm's room.

Read by the coordinator: the reports, the pass, the diff of `host/limits.rs`, the text
of HOST-187 and the changelog entry of the unit. Not run by the coordinator: the gate.

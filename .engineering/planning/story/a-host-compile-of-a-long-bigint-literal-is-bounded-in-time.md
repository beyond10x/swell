---
format: aep.planning-md/3
id: story:a-host-compile-of-a-long-bigint-literal-is-bounded-in-time
kind: story
status: draft
title: A host's compile of a long BigInt literal is bounded in time
summary: Outside an entry the conversion of a BigInt literal charges no step and reads no interrupt, and its time grows about with the power 1.55 of the digit count. Backlog, found by the adversary of the BigInt values unit of wave big-3.
revision: 1
---
## Context

Found by the adversary of `story:bigint-values-and-literals` (wave big-3, slice 12) on
2026-11-29, in its second pass, on the unit's branch at `5f09dd83`.

- The compiler converts the digits of a BigInt literal to limbs. Inside an entry (`eval`,
  the `Function` constructors) the unit charges the steps of that conversion before it is
  done (`Agent::entry_ledger`, `crates/swell/src/script.rs`), so the step budget bounds it.
- When the host compiles a script or a module outside an entry, `Agent::ledger` charges no
  step (`steps: None`, `crates/swell/src/script.rs`). The same holds for `Cx::parse_script`
  inside an entry, documented as "spends no step" (`crates/swell/src/host/mod.rs`), and for
  a source a module load hook hands over.
- The conversion reads no interrupt. Elsewhere in a parse the interrupt is read by
  `AgentLedger::poll` through the lexer every 4,096 code units and the walks every 4,096
  nodes.
- Measured by the adversary in one pool job, release profile, parse plus compile of one
  literal: 10,000 digits 0.292 ms, 100,000 digits 6.528 ms, 1,000,000 digits 230.6 ms. A
  Number literal of 1,000,000 digits took 9.147 ms and a String literal of that length
  5.431 ms. The BigInt conversion grows about with the power 1.55 of the digit count; the
  two others grow with the length.
- So the memory budget bounds the source and the scratch of a host's compile, and nothing
  but the source's length bounds its time. A host that hands the engine a source it did not
  write waits that time with its interrupt unread.

The story's decision stands and is not reopened by this draft: a literal is not limited by
`bigint_bits`; its source text bounds it.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. Two directions, to be chosen there with numbers:
the conversion reads the interrupt between chunks of digits, as the engine's other long
loops do, so a host can end a compile; or the conversion of a long literal is made in
time near the length of its digits (a divide-and-conquer conversion of `swell-num`), so
the compile's time follows the source's length as the rest of the frontend does. The
conversion of a BigInt to its decimal text has the same question and is read with it.

## Acceptance

To be written when the story is planned. At least: a test sets the interrupt during a
host's compile of a long BigInt literal and the compile ends as an interrupted parse does
elsewhere, or a measurement in the lane `slow` holds the ratio of the compile time of a
literal of 1,000,000 digits to one of 100,000 under a stated bound; no step count of a
script the gate's tests count changes; the sentence in the doc comment of `Agent::ledger`
that says what is so today changes with it.

---
format: aep.planning-md/3
id: story:the-emulated-host-check-follows-the-helpers-it-calls
kind: story
status: draft
title: The check of the emulated host follows the helpers it calls
summary: The check that the emulated host of the tests names no system API reads one file; a call of a test-crate helper that reads the file system passes it. Backlog, found by the adversary of the module determinism unit of wave big-3.
revision: 1
---
## Context

Found by the adversary of `story:module-determinism-and-emulated-loading` (wave big-3,
slice 11) on 2026-11-29, on the unit's branch cut from `wave/big-3` at `11b6b0bc`. The
finding is older than that story: the check was written with the emulated host.

- The emulated host of the tests (`crates/swell/tests/emulated_host.rs`) is a host that
  reaches nothing of the system. The test `the_module_names_no_system_api` holds that: it
  reads the source of that one file with the scanners of HOST-2
  (`crates/swell/tests/source_scan.rs`) and fails on a `std` path, a grouped or renamed
  import of `std`, and the macros of the `std` prelude that write to the standard streams.
- A call of a helper of the test crate that reads the file system names no `std` path in
  that file and passes: the adversary planted `crate::source_scan::scan::rust_files(...)`
  in the scanned text and the check stayed green. The helper's own file is not scanned.
- So the sentence "the module reaches nothing of the system" holds for what the file
  writes itself, not for what it calls in its crate.

This draft is filed in the backlog. No wave takes it before the planned waves are
delivered.

## Change

To be written when the story is planned. The direction, one of:

- the check refuses every path of the file that starts at `crate::` or `super::` and is
  not in a short list of modules the check also scans; or
- the emulated host moves into a module tree of its own, and the check scans every file
  of that tree and refuses a path that leaves it.

## Acceptance

To be written when the story is planned. At least: a call of a test-crate helper that
reads a file, planted in the emulated host's source, fails the check; the check still
passes on the delivered file; the test stays under its CPU bound.

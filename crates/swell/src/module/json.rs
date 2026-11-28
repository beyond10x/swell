//! The synthetic record of a JSON module (`#sec-synthetic-module-records`,
//! `#sec-parse-json-module`): its default export. A source text module has none
//! (`ModuleRecord::synthetic` is `None`). Created empty by
//! `story:module-records-loading-and-module-runs`; filled by `story:json-modules`.

use crate::heap::collect::Mark;

/// The synthetic state of a JSON module's record; empty until JSON modules are built.
#[derive(Default)]
pub(crate) struct SyntheticState;

impl SyntheticState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: nothing yet.
    pub(crate) fn trace(&self, _mark: &mut Mark) {}
}

//! The `import.meta` object of a module record (`#sec-meta-properties`, [[ImportMeta]] of
//! Table 46). Created empty by `story:module-records-loading-and-module-runs`; filled by
//! `story:import-meta`.

use crate::heap::collect::Mark;

/// The `import.meta` state of one module record; empty until `import.meta` is built.
#[derive(Default)]
pub(crate) struct ImportMetaState;

impl ImportMetaState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: nothing yet.
    pub(crate) fn trace(&self, _mark: &mut Mark) {}
}

//! The asynchronous evaluation state of a module record (`#sec-cyclic-module-records`,
//! Table 44: [[AsyncEvaluationOrder]], [[AsyncParentModules]], [[PendingAsyncDependencies]],
//! and [[HasTLA]], read from the code's `async_slot`; `docs/design/engine.md`, decision 3,
//! "Modules", item 4). Created empty by `story:module-records-loading-and-module-runs`; filled
//! by `story:top-level-await`.

use crate::heap::collect::Mark;

/// The asynchronous evaluation state of one module record; empty until top-level `await` is
/// built.
#[derive(Default)]
pub(crate) struct AsyncState;

impl AsyncState {
    /// Report what the state holds to the collector, from `ModuleRecord::trace`: nothing yet.
    pub(crate) fn trace(&self, _mark: &mut Mark) {}
}

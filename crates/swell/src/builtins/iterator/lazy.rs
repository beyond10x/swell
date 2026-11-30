//! The lazy methods of `%Iterator.prototype%` (ECMA-262 27.1.3.3): `map`, `filter`, `take`,
//! `drop` and `flatMap`, which make an Iterator Helper (`builtins/iterator/helper.rs`). The
//! file is the place of `story:iterator-lazy-helpers`; this story lays the seam it fills and
//! holds no method yet: [`LazyBuiltin`] and [`LazyState`] have no variant, and [`METHODS`] no
//! entry.
//!
//! The seam, which the generic `next` and `return` of the helper call by group:
//! [`run_lazy_builtin`] runs the steps of a method; [`step`] is one resumption of the closure
//! of a helper of this group, [`close`] the IteratorClose of its underlying iterators with a
//! normal completion in the order the clause of the method gives, and [`trace`] the handles
//! its state holds. A story that adds a method adds a variant, an entry of [`METHODS`] and an
//! arm of [`run_lazy_builtin`] here, and the arms of `step`, `close` and `trace` for its state.

use super::helper::StepOutcome;
use crate::builtins::Method;
use crate::heap::collect::Mark;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::value::{ObjectRef, Value};

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LazyBuiltin {}

/// The state of the closure of a helper made by a method of this group.
pub(crate) enum LazyState {}

/// The methods of `%Iterator.prototype%` that this group defines, in the order of the clauses.
pub(crate) const METHODS: &[Method<LazyBuiltin>] = &[];

/// The steps of the builtins of this group. No builtin exists yet, so no call reaches here.
pub(super) fn run_lazy_builtin<H: Host>(
    _agent: &mut Agent<H>,
    id: LazyBuiltin,
    _function: ObjectRef,
    _this: Value,
    _args: &[Value],
    _new_target: Option<ObjectRef>,
) -> Completion<Value> {
    match id {}
}

/// One resumption of the closure of `helper`, a helper of this group, up to its next `Yield` or
/// its end. No helper of this group exists yet, so none is stepped: an engine fault.
pub(super) fn step<H: Host>(agent: &mut Agent<H>, _helper: ObjectRef) -> Completion<StepOutcome> {
    Err(agent.fault())
}

/// IteratorClose of the underlying iterators of `helper` with a normal completion. No helper of
/// this group exists yet, so none is closed: an engine fault.
pub(super) fn close<H: Host>(agent: &mut Agent<H>, _helper: ObjectRef) -> Completion<()> {
    Err(agent.fault())
}

/// Every handle the state of a helper of this group holds.
pub(super) fn trace(state: &LazyState, _mark: &mut Mark) {
    match *state {}
}

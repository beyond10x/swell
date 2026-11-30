//! The methods that combine several iterators: `Iterator.concat`, `Iterator.zip` and
//! `Iterator.zipKeyed` on `%Iterator%` ([`STATICS`]), and `chunks` and `windows` on
//! `%Iterator.prototype%` ([`METHODS`]), with the helpers they make
//! (`builtins/iterator/helper.rs`). The file is the place of
//! `story:iterator-concat-zip-chunks-and-windows`; this story lays the seam it fills and holds
//! no method yet: [`StaticsBuiltin`] and [`StaticsState`] have no variant and the two tables no
//! entry. A story that adds a method adds a variant, an entry of a table and an arm of
//! [`run_statics_builtin`] here, and the arms of `step`, `close` and `trace` for its state.

use super::helper::StepOutcome;
use crate::builtins::Method;
use crate::heap::collect::Mark;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::value::{ObjectRef, Value};

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StaticsBuiltin {}

/// The state of the closure of a helper made by a method of this group.
pub(crate) enum StaticsState {}

/// The methods of `%Iterator%` that this group defines, in the order of the clauses.
pub(crate) const STATICS: &[Method<StaticsBuiltin>] = &[];

/// The methods of `%Iterator.prototype%` that this group defines, in the order of the clauses.
pub(crate) const METHODS: &[Method<StaticsBuiltin>] = &[];

/// The steps of the builtins of this group. No builtin exists yet, so no call reaches here.
pub(super) fn run_statics_builtin<H: Host>(
    _agent: &mut Agent<H>,
    id: StaticsBuiltin,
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
pub(super) fn trace(state: &StaticsState, _mark: &mut Mark) {
    match *state {}
}

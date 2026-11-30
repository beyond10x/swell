//! The consuming methods of `%Iterator.prototype%` (ECMA-262 27.1.3.3): `reduce`, `toArray`,
//! `forEach`, `some`, `every`, `find` and `includes`, which run the iterator to its end or to
//! an answer and make no helper. The file is the place of `story:iterator-consumers`; this
//! story lays the seam it fills and holds no method yet: [`ConsumerBuiltin`] has no variant and
//! [`METHODS`] no entry. A story that adds a method adds a variant, an entry of [`METHODS`] and
//! an arm of [`run_consumer_builtin`] here.

use crate::builtins::Method;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::value::{ObjectRef, Value};

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConsumerBuiltin {}

/// The methods of `%Iterator.prototype%` that this group defines, in the order of the clauses.
pub(crate) const METHODS: &[Method<ConsumerBuiltin>] = &[];

/// The steps of the builtins of this group. No builtin exists yet, so no call reaches here.
pub(super) fn run_consumer_builtin<H: Host>(
    _agent: &mut Agent<H>,
    id: ConsumerBuiltin,
    _function: ObjectRef,
    _this: Value,
    _args: &[Value],
    _new_target: Option<ObjectRef>,
) -> Completion<Value> {
    match id {}
}

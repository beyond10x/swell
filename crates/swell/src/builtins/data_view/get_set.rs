//! The `get` and `set` methods of `%DataView.prototype%` (`getInt8` to `setBigUint64`,
//! `#sec-properties-of-the-dataview-prototype-object`), the stub that `story:data-view-ground`
//! lays for `story:data-view-get-and-set`. That story edits this file only: it fills
//! [`GetSetBuiltin`], [`METHODS`] and [`Agent::run_get_set_builtin`]; [`install`] already
//! defines every entry of [`METHODS`] on the prototype, after the accessors and before
//! `@@toStringTag`.

use super::DataViewBuiltin;
use crate::builtins::Method;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::object::builtin_function::BuiltinId;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps: none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GetSetBuiltin {}

/// The methods of `%DataView.prototype%` between the accessors and `@@toStringTag`, in the order
/// of the clauses: none yet.
const METHODS: &[Method<GetSetBuiltin>] = &[];

/// Define [`METHODS`] on `prototype`, a method each ({ [[Writable]]: true, [[Enumerable]]:
/// false, [[Configurable]]: true }).
pub(super) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    prototype: ObjectRef,
) -> Completion<()> {
    agent.define_group_methods(making, prototype, METHODS, |id| {
        BuiltinId::DataView(DataViewBuiltin::GetSet(id))
    })
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file: no builtin has them yet.
    pub(super) fn run_get_set_builtin(
        &mut self,
        id: GetSetBuiltin,
        _this: Value,
        _args: &[Value],
    ) -> Completion<Value> {
        match id {}
    }
}

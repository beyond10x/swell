//! `%TypedArray%.from` and `%TypedArray%.of` (ECMA-262 23.2.2, `#sec-properties-of-the-%typedarray%-intrinsic-object`):
//! the stub of `story:typed-array-ground`, filled by `story:typed-array-from-and-of`. The
//! functions are installed on `%TypedArray%` by [`install`], after the constructors' statics.

use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps: none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FromOfBuiltin {}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file: no builtin has them yet.
    pub(crate) fn run_from_of_builtin(
        &mut self,
        id: FromOfBuiltin,
        _this: Value,
        _args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {}
    }
}

/// Define the functions of this file on `%TypedArray%` (`target`) of the realm being made.
pub(crate) fn install<H: Host>(
    _agent: &mut Agent<H>,
    _making: Making,
    _target: ObjectRef,
) -> Completion<()> {
    Ok(())
}

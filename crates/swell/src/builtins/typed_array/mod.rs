//! The typed array builtins (ECMA-262 23.2, `#sec-typedarray-objects`): the group of
//! `BuiltinId::TypedArray`, made here as a stub by `story:array-buffer` so that no later story
//! of the slice edits `builtin_function.rs` again. The stories of `%TypedArray%` and of the
//! concrete constructors fill [`TypedArrayBuiltin`] and [`Agent::run_typed_array_builtin`].

use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps: none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypedArrayBuiltin {}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this module: no builtin has them yet.
    pub(crate) fn run_typed_array_builtin(
        &mut self,
        id: TypedArrayBuiltin,
        _this: Value,
        _args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {}
    }
}

//! The DataView builtins (ECMA-262 25.3, `#sec-dataview-objects`): the group of
//! `BuiltinId::DataView`, made here as a stub by `story:array-buffer` so that no later story of
//! the slice edits `builtin_function.rs` again. `story:data-view-ground` fills
//! [`DataViewBuiltin`] and [`Agent::run_data_view_builtin`].

use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::value::{ObjectRef, Value};

/// The builtins of this module, by their steps: none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DataViewBuiltin {}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this module: no builtin has them yet.
    pub(crate) fn run_data_view_builtin(
        &mut self,
        id: DataViewBuiltin,
        _this: Value,
        _args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {}
    }
}

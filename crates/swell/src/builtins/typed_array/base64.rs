//! `Uint8Array.fromBase64`, `Uint8Array.fromHex`, `Uint8Array.prototype.setFromBase64`,
//! `setFromHex`, `toBase64` and `toHex`: the stub of `story:typed-array-ground`, filled by
//! `story:uint8-array-base64-and-hex`. The functions are installed on `Uint8Array` and on
//! `Uint8Array.prototype` by [`install`], last of everything a realm's typed arrays define.

use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::realm::intrinsics::Making;
use crate::value::{ObjectRef, Value};

/// The builtins of this file, by their steps: none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Base64Builtin {}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file: no builtin has them yet.
    pub(crate) fn run_base64_builtin(
        &mut self,
        id: Base64Builtin,
        _this: Value,
        _args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {}
    }
}

/// Define the functions of this file on `Uint8Array` (`constructor`) and on
/// `Uint8Array.prototype` (`prototype`) of the realm being made.
pub(crate) fn install<H: Host>(
    _agent: &mut Agent<H>,
    _making: Making,
    _constructor: ObjectRef,
    _prototype: ObjectRef,
) -> Completion<()> {
    Ok(())
}

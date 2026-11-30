//! `%TypedArray.prototype%.values`, `keys`, `entries` and `[ %Symbol.iterator% ]`
//! (`#sec-%typedarray%.prototype.values`, `#sec-%typedarray%.prototype.keys`,
//! `#sec-%typedarray%.prototype.entries`, `#sec-%typedarray%.prototype-%symbol.iterator%`): the
//! Array Iterator over the typed array, whose `next` reads the length through
//! TypedArrayLength (`builtins/iterator.rs`).

use crate::builtins::iterator::ArrayIterationKind;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::value::Value;

impl<H: Host> Agent<H> {
    /// `values ( )`, `keys ( )` and `entries ( )` by `kind`: 1. Let O be the this value. 2.
    /// Perform ? ValidateTypedArray(O, seq-cst). 3. Return CreateArrayIterator(O, kind). No code
    /// runs between the two steps.
    pub(super) fn typed_array_iterator_of(
        &mut self,
        this: Value,
        kind: ArrayIterationKind,
    ) -> Completion<Value> {
        let witness = self.validate_typed_array(this)?;
        Ok(Value::Object(
            self.create_array_iterator(witness.object, kind)?,
        ))
    }
}

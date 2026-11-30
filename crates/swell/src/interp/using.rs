//! The instructions of a scope that holds `using` declarations (`swell_compiler::bytecode`,
//! `PushResources`, `AddDisposable` and `DisposeResources`), each in a function of its own that
//! one arm of `interp/dispatch.rs` calls, so the frame of the instruction loop stays as it was.
//! Written by `story:using-declarations-run`.
//!
//! The scope's resource list (the disposableResourceStack of the draft's DisposeCapability,
//! `#sec-disposeresources`) lives on the operand stack as [`Entry::Resources`] for the whole
//! scope, as the Iterator Record of a `for`-`of` does (`interp/for_of.rs`). The frame's trace
//! holds every value of the list. The list charges its own bytes by capacity and credits them
//! when it drops ([`ResourceList`]); the box that holds it is charged to the frame's `charged`
//! ([`resources_bytes`]) and credited when the entry leaves the stack
//! ([`Agent::truncate_stack`], `held_bytes`), so a loop whose body is such a scope that ends by
//! `break`, `continue` or a caught throw keeps nothing of its passes.
//!
//! The scope is compiled as a `try` with a `finally` (`swell_compiler`, `resources.rs`): the
//! exit of the scope enters [`Instruction::DisposeResources`] with a completion record, which
//! runs the methods in reverse order through [`Agent::dispose_resources_sync`]. A termination
//! out of it, in the disposal or in a method it called, ends the run with that termination: no
//! further method runs and no handler of the program is entered (HOST-283).
//!
//! [`Instruction::DisposeResources`]: swell_compiler::bytecode::Instruction::DisposeResources

use alloc::boxed::Box;
use swell_compiler::bytecode::TAG_THROW;

use super::dispatch::Flow;
use super::frame::Entry;
use crate::host::Host;
use crate::host::agent::{Agent, same_thrown};
use crate::host::outcome::{Abrupt, Completion};
use crate::ops::disposal::{DisposeHint, ResourceList};

/// The resource list of a scope: [`Entry::Resources`] holds it boxed, so the entry stays as
/// large as it was. The list of an `await using` scope is driven by the progress of its async
/// disposal (`story:await-using-declarations-run` adds that field).
#[derive(Default)]
pub(crate) struct DisposalScope {
    pub(crate) resources: ResourceList,
}

/// The bytes a scope's list holds besides its entry: its box. The list's own bytes are its
/// charge ([`ResourceList`]), credited when it drops.
pub(crate) fn resources_bytes() -> u64 {
    u64::try_from(size_of::<DisposalScope>()).unwrap_or(u64::MAX)
}

impl<H: Host> Agent<H> {
    /// `PushResources`: the empty list of a scope pushed as [`Entry::Resources`], its box
    /// charged with the frame's.
    #[inline(never)]
    pub(super) fn push_resources_instruction(&mut self) -> Completion<Flow> {
        let bytes = resources_bytes();
        self.charge_bytes(bytes)?;
        let frame = self.top_frame()?;
        frame.charged = frame.charged.saturating_add(bytes);
        self.push_entry(Entry::Resources(Box::default()))?;
        Ok(Flow::Next)
    }

    /// `AddDisposable(asynchronous)`: AddDisposableResource (`#sec-adddisposableresource`) of
    /// the value on top, which stays there, rooted, while GetDisposeMethod runs (a getter or a
    /// proxy trap may run script), to the list right under it. The record is made first and
    /// pushed to the list after, with no safe point between: nothing of the list is out of the
    /// frame while script runs.
    #[inline(never)]
    pub(super) fn add_disposable_instruction(&mut self, asynchronous: bool) -> Completion<Flow> {
        let value = self.peek_value(0)?;
        let hint = if asynchronous {
            DisposeHint::Async
        } else {
            DisposeHint::Sync
        };
        let Some(resource) = self.create_disposable_resource(value, hint, None)? else {
            return Ok(Flow::Next);
        };
        let mut list = self.take_resources(1)?;
        let pushed = self.push_vec(&mut list, resource);
        self.put_resources(1, list)?;
        pushed?;
        Ok(Flow::Next)
    }

    /// `DisposeResources`: DisposeResources (`#sec-disposeresources`) of the list `depth` 2
    /// under the top with the completion record on top, `[r, v, tag]`. A completion of
    /// [`TAG_THROW`] is a throw of `v`, every other one a normal completion; the methods run
    /// in reverse order, and a throw of one replaces `v` and the tag with a throw (a
    /// SuppressedError of it and the pending throw when one is pending). The site of the throw
    /// the record stands for is put aside while the methods run, which may throw and catch
    /// values of their own (decision 13), and put back when the completion stands. A
    /// termination ends the run at once, with no handler entered.
    #[inline(never)]
    pub(super) fn dispose_resources_instruction(&mut self) -> Completion<Flow> {
        let tag = match self.top_frame()?.stack.last() {
            Some(Entry::Tag(tag)) => Some(*tag),
            _ => None,
        };
        let Some(tag) = tag else {
            return Err(self.fault());
        };
        let value = self.peek_value(1)?;
        let list = self.take_resources(2)?;
        let (completion, pending) = if tag == TAG_THROW {
            (Err(Abrupt::Throw(value)), self.throw_site.take())
        } else {
            (Ok(value), None)
        };
        let answered = self.dispose_resources_sync(&list, completion);
        drop(list);
        match answered {
            Ok(_) => Ok(Flow::Next),
            Err(Abrupt::Throw(thrown)) => {
                // The pending throw stands when no method threw (the core answers the same
                // value): it keeps its own site. A value a method threw, or the SuppressedError
                // over it, is a new throw and is sited where it arises.
                if let Some((old, site)) = pending
                    && same_thrown(old, thrown)
                {
                    self.throw_site = Some((old, site));
                }
                let frame = self.top_frame()?;
                let len = frame.stack.len();
                let slots = len
                    .checked_sub(2)
                    .and_then(|from| frame.stack.get_mut(from..));
                match slots {
                    Some([value, tag]) => {
                        *value = Entry::Value(thrown);
                        *tag = Entry::Tag(TAG_THROW);
                    }
                    _ => return Err(self.fault()),
                }
                Ok(Flow::Next)
            }
            Err(terminated) => Err(terminated),
        }
    }

    /// The list of the [`Entry::Resources`] `depth` entries under the top, taken out of its
    /// entry (which holds an empty one meanwhile).
    fn take_resources(&mut self, depth: usize) -> Completion<ResourceList> {
        match self.resources_entry(depth)? {
            Some(scope) => Ok(core::mem::take(&mut scope.resources)),
            None => Err(self.fault()),
        }
    }

    /// `list` back into the [`Entry::Resources`] `depth` entries under the top.
    fn put_resources(&mut self, depth: usize, list: ResourceList) -> Completion<()> {
        match self.resources_entry(depth)? {
            Some(scope) => {
                scope.resources = list;
                Ok(())
            }
            None => Err(self.fault()),
        }
    }

    /// The scope of the [`Entry::Resources`] `depth` entries under the top, if that entry is one.
    fn resources_entry(&mut self, depth: usize) -> Completion<Option<&mut DisposalScope>> {
        let frame = self.top_frame()?;
        let found = frame
            .stack
            .len()
            .checked_sub(depth.saturating_add(1))
            .and_then(|index| frame.stack.get_mut(index));
        Ok(match found {
            Some(Entry::Resources(scope)) => Some(&mut **scope),
            _ => None,
        })
    }
}

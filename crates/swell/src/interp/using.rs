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
//! A scope with an `await using` declaration disposes by three instructions in a loop
//! ([`Instruction::DisposeAsyncBegin`], [`Instruction::DisposeAsyncNext`],
//! [`Instruction::DisposeAsyncResume`], with the `Await` between the last two). The progress of
//! the async DisposeResources ([`DisposalProgress`]: the list, the position, `needsAwait`,
//! `hasAwaited` and the pending completion) is the `progress` field of the scope's box, inline,
//! so the bytes of the box ([`resources_bytes`], charged once at `PushResources` and credited
//! with the entry) are its bytes too and nothing is charged or credited again; the list it
//! holds charges itself as the list of a sync scope does. The frame's trace holds the list and
//! the pending completion of the progress ([`DisposalProgress::trace`]) while the activation
//! waits at the `await`. The progress stays in its box while a round runs: the core reaches it
//! there each time it needs it ([`Agent::dispose_async_next_in_frame`]), by the frame and the
//! stack index of the entry, and the frame's trace holds its values for the whole call, so a call
//! keeps only the few values it makes and its work does not grow with the list (the local form,
//! [`Agent::dispose_async_next`], keeps every value of the list in each call, so that a disposal
//! of `n` resources that all await costs `O(n^2)`). The round charges its steps in the core, one
//! per resource, and the loop's instructions charge theirs.
//!
//! [`Instruction::DisposeResources`]: swell_compiler::bytecode::Instruction::DisposeResources
//! [`Instruction::DisposeAsyncBegin`]: swell_compiler::bytecode::Instruction::DisposeAsyncBegin
//! [`Instruction::DisposeAsyncNext`]: swell_compiler::bytecode::Instruction::DisposeAsyncNext
//! [`Instruction::DisposeAsyncResume`]: swell_compiler::bytecode::Instruction::DisposeAsyncResume

use alloc::boxed::Box;
use swell_compiler::bytecode::TAG_THROW;

use super::dispatch::Flow;
use super::frame::Entry;
use crate::host::Host;
use crate::host::agent::{Agent, same_thrown};
use crate::host::outcome::{Abrupt, Completion};
use crate::ops::disposal::{DisposalProgress, DisposalStep, DisposeHint, ResourceList};

/// The resource list of a scope: [`Entry::Resources`] holds it boxed, so the entry stays as
/// large as it was. The list of an `await using` scope is driven by the progress of its async
/// disposal, which the box holds from [`Instruction::DisposeAsyncBegin`] until the disposal is
/// over.
///
/// [`Instruction::DisposeAsyncBegin`]: swell_compiler::bytecode::Instruction::DisposeAsyncBegin
#[derive(Default)]
pub(crate) struct DisposalScope {
    pub(crate) resources: ResourceList,
    pub(crate) progress: Option<DisposalProgress>,
}

/// The bytes a scope's list holds besides its entry: its box. The list's own bytes are its
/// charge ([`ResourceList`]), credited when it drops.
pub(crate) fn resources_bytes() -> u64 {
    u64::try_from(size_of::<DisposalScope>()).unwrap_or(u64::MAX)
}

/// The progress of the async disposal in the [`Entry::Resources`] at `entry` of the operand stack
/// of the frame at `frame` (the access [`Agent::dispose_async_next_in_frame`] calls each time a
/// round needs the progress): `None` when there is no such entry or it holds no progress.
fn scope_progress<H: Host>(
    agent: &mut Agent<H>,
    frame: usize,
    entry: usize,
) -> Option<&mut DisposalProgress> {
    match agent.interp.frames.get_mut(frame)?.stack.get_mut(entry)? {
        Entry::Resources(scope) => scope.progress.as_mut(),
        _ => None,
    }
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

    /// `DisposeAsyncBegin`: the list `depth` 2 under the top and the completion record on top,
    /// `[r, v, tag]`, become the progress of the async DisposeResources, which the scope's box
    /// holds. Nothing runs and nothing is charged: the list stays charged as it was, and the
    /// progress is inline in the box already charged.
    #[inline(never)]
    pub(super) fn dispose_async_begin_instruction(&mut self) -> Completion<Flow> {
        let tag = self.record_tag()?;
        let value = self.peek_value(1)?;
        let completion = if tag == TAG_THROW {
            Err(Abrupt::Throw(value))
        } else {
            Ok(value)
        };
        let list = self.take_resources(2)?;
        let progress = self.dispose_async_begin(list, completion);
        match self.resources_entry(2)? {
            Some(scope) if scope.progress.is_none() => {
                scope.progress = Some(progress);
                Ok(Flow::Next)
            }
            _ => Err(self.fault()),
        }
    }

    /// `DisposeAsyncNext(done)`: the next round of the async DisposeResources of the progress
    /// `depth` 2 under the top (`[r, v, tag]`), through [`Agent::dispose_async_next_in_frame`],
    /// the progress staying in its box. To await: the value to await is pushed. Over: the progress
    /// is taken out of the box and dropped, the completion the disposal returns stands as `v` and `tag` (a throw of a
    /// method replaced the pending one, as [`Agent::dispose_resources_instruction`] does), and the
    /// run goes on at `done`. A termination ends the run at once, with no handler entered.
    #[inline(never)]
    pub(super) fn dispose_async_next_instruction(&mut self, done: u32) -> Completion<Flow> {
        let frame = self.interp.frames.len().saturating_sub(1);
        let entry = self.top_frame()?.stack.len().saturating_sub(3);
        match self.dispose_async_next_in_frame(frame, entry, scope_progress::<H>)? {
            DisposalStep::Await(value) => {
                self.push_value(value)?;
                Ok(Flow::Next)
            }
            DisposalStep::Done(completion) => {
                drop(self.take_progress(2)?);
                let (value, tag) = match completion {
                    Ok(value) => (value, None),
                    Err(Abrupt::Throw(thrown)) => (thrown, Some(TAG_THROW)),
                    Err(other) => return Err(other),
                };
                let frame = self.top_frame()?;
                let len = frame.stack.len();
                let slots = len
                    .checked_sub(2)
                    .and_then(|from| frame.stack.get_mut(from..));
                match slots {
                    Some([entry, Entry::Tag(old)]) => {
                        *entry = Entry::Value(value);
                        if let Some(tag) = tag {
                            *old = tag;
                        }
                    }
                    _ => return Err(self.fault()),
                }
                frame.pc = usize::try_from(done).unwrap_or(usize::MAX);
                Ok(Flow::Next)
            }
        }
    }

    /// `DisposeAsyncResume`: `[r, v, tag, r2, tag2]`, the settlement of the await the round
    /// before asked for: `r2` fulfilled with, or, for [`TAG_THROW`] as `tag2`, rejected with.
    /// [`Agent::dispose_async_resume`] chains a rejection into the pending throw; both entries are
    /// dropped. The progress is back in its box before an answer that is no success leaves.
    #[inline(never)]
    pub(super) fn dispose_async_resume_instruction(&mut self) -> Completion<Flow> {
        let tag = self.record_tag()?;
        let value = self.peek_value(1)?;
        let settled = if tag == TAG_THROW {
            Err(value)
        } else {
            Ok(value)
        };
        let Some(mut progress) = self.take_progress(4)? else {
            return Err(self.fault());
        };
        // Invariant: the progress is out of its box, which the frame's trace reads, from here to
        // `put_progress`, and nothing traces it meanwhile. No script runs and no safe point lies
        // between the two (the core's resume makes a SuppressedError, which is neither an
        // instruction dispatch nor a builtin's call). The day a safe point moves there, the
        // progress stays in its box and the core's frame form is called, as in the round.
        let answered = self.dispose_async_resume(&mut progress, settled);
        self.put_progress(4, progress)?;
        answered?;
        self.drop_entries(2)?;
        Ok(Flow::Next)
    }

    /// The tag of the completion record on top of the stack.
    fn record_tag(&mut self) -> Completion<u32> {
        let tag = match self.top_frame()?.stack.last() {
            Some(Entry::Tag(tag)) => Some(*tag),
            _ => None,
        };
        match tag {
            Some(tag) => Ok(tag),
            None => Err(self.fault()),
        }
    }

    /// The progress of the [`Entry::Resources`] `depth` entries under the top, taken out of its
    /// box.
    fn take_progress(&mut self, depth: usize) -> Completion<Option<DisposalProgress>> {
        match self.resources_entry(depth)? {
            Some(scope) => Ok(scope.progress.take()),
            None => Err(self.fault()),
        }
    }

    /// `progress` back into the box of the [`Entry::Resources`] `depth` entries under the top.
    fn put_progress(&mut self, depth: usize, progress: DisposalProgress) -> Completion<()> {
        match self.resources_entry(depth)? {
            Some(scope) => {
                scope.progress = Some(progress);
                Ok(())
            }
            None => Err(self.fault()),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The box of a scope holds the progress of its async disposal inline, so `resources_bytes`,
    /// which `PushResources` charges once and the end of the entry credits, is the bytes of the
    /// progress as well as of the list: it is at least the size of both together, and nothing
    /// is charged for the progress again.
    #[test]
    fn the_box_of_a_scope_is_charged_for_the_progress_of_its_disposal() {
        let progress = u64::try_from(size_of::<Option<DisposalProgress>>()).unwrap_or(u64::MAX);
        let list = u64::try_from(size_of::<ResourceList>()).unwrap_or(u64::MAX);
        assert!(resources_bytes() >= list + progress);
    }

    /// The most values per resource that the disposal of a scope of `await using` declarations
    /// keeps (`Agent::keep`), the script, the calls of the methods and the jobs of the awaits
    /// included: a constant, the same for a scope of 8 and one of 512 resources, so that the work
    /// of the disposal is linear in its list. A call that kept the whole list again would keep
    /// `3n + 1` values in each of `n` calls: 25 per resource at 8 and 1,537 at 512.
    /// Measured: 23 per resource at 8 (184) and 22 at 512 (11,272); the bound is 32.
    const KEEPS_PER_RESOURCE: usize = 32;

    /// The values `Agent::keep` was called with from the start of the script that opens a scope of
    /// `n` `await using` declarations of one resource whose method answers a promise, to the end
    /// of the checkpoint that settles the function.
    fn keeps_of_a_scope_of(n: usize) -> usize {
        use crate::host::hooks::test_host::agent_with_realm;
        use crate::object::builtin_function::KEPT_VALUES;
        use crate::{Outcome, Parsed, Source};
        use alloc::format;
        use alloc::string::String;
        let (mut agent, realm) = agent_with_realm();
        let mut declarations = String::new();
        for index in 0..n {
            declarations.push_str(&format!("await using d{index} = r;\n"));
        }
        let text = format!(
            "var r = {{ [Symbol.asyncDispose]() {{ return Promise.resolve(); }} }};\n\
             async function f() {{\n{declarations}}}\n\
             var p = f();"
        );
        let script = match agent
            .parse_script(&realm, Source::Utf8(&text), None)
            .unwrap()
        {
            Parsed::Parsed(script) => script,
            _ => panic!("the script did not parse"),
        };
        KEPT_VALUES.with(|count| count.set(0));
        assert!(matches!(
            agent.evaluate_script(&script).unwrap(),
            Outcome::Normal(_)
        ));
        let report = match agent.perform_microtask_checkpoint().unwrap() {
            Outcome::Normal(report) => report,
            other => panic!("the checkpoint answered {other:?}"),
        };
        assert!(report.promise_jobs >= u64::try_from(n).unwrap());
        KEPT_VALUES.with(|count| count.get())
    }

    /// A scope of `await using` declarations keeps a number of values per resource that does not
    /// grow with the list: each call of the disposal keeps what it reads and makes, as the
    /// disposal of an `AsyncDisposableStack` does, not the list again. A count, not a clock: the
    /// CPU of a disposal that awaits every resource followed the square of the list when each
    /// call kept `3n + 1` values (a collection at every safe point traces the whole heap at each
    /// step, so that 8 and 64 are the sizes of that mode).
    #[test]
    fn a_scope_of_await_using_declarations_keeps_a_number_of_values_linear_in_its_list() {
        let sizes = if cfg!(feature = "collect-every-safe-point") {
            [8, 64]
        } else {
            [8, 512]
        };
        for n in sizes {
            let kept = keeps_of_a_scope_of(n);
            assert!(
                kept <= KEEPS_PER_RESOURCE * n,
                "{kept} values kept for {n} resources, at most {} allowed",
                KEEPS_PER_RESOURCE * n
            );
        }
    }
}

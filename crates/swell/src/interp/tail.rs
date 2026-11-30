//! The instructions of calls in tail position (`swell_compiler::bytecode`, `TailCall`,
//! `TailCallEval`, `TailCallSpread` and `TailCallEvalSpread`; ECMA-262 15.10,
//! `#sec-preparefortailcall`; `docs/design/engine.md`, section 3, "Tail calls"), each in a
//! function of its own that one arm of `interp/dispatch.rs` calls, so the frame of the
//! instruction loop stays as it was.
//!
//! A tail call does what the call it stands for does, with these differences, only when the
//! callee is an ECMAScript function and the running frame is a plain call frame
//! ([`Constructed::None`]): the frame of the callee replaces the running frame on the frame
//! stack, at the same index, so the number of frames does not change and `frame_depth` is not
//! asked. The order is that of `Call(n)` up to the push: the `TypeError` for a value that is
//! not callable first, with the caller's frame still the running one; the step of the call;
//! [`Agent::make_frame`] for the callee, whose bytes are charged while the caller's still are
//! (two frames are charged at that point, and a refusal ends the run with the caller's frame
//! still on the stack); then [`Agent::replace_frame`], which credits the caller's bytes and puts
//! the callee's frame where it was; then the interrupt check, the call's only check in a loop of
//! tail calls. In every other case (a builtin, a host function, a bound function or a Proxy as
//! the callee, and a frame that [[Construct]] made, whose return rule needs it) the instruction
//! is the call it stands for, byte for byte, and the `Return` after it runs. A direct `eval` is
//! no tail call: `TailCallEval` and `TailCallEvalSpread` with `%eval%` of the current realm as
//! the callee are `CallEval` and `CallEvalSpread`.

use super::dispatch::Flow;
use super::frame::Constructed;
use crate::host::Host;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, Value};

impl<H: Host> Agent<H> {
    /// `TailCall(n)`: `Call(n)` of `[this, f, a1 .. an]`, whose frame replaces the running one
    /// when `f` is an ECMAScript function.
    #[inline(never)]
    pub(super) fn tail_call_instruction(&mut self, count: u32) -> Completion<Flow> {
        let entries = usize::try_from(count).unwrap_or(usize::MAX);
        match self.tail_callee(entries)? {
            Some(function) => self.tail_frame_of_instruction(function, entries),
            None => self.call_instruction(count),
        }
    }

    /// `TailCallEval(n)`: `CallEval(n)` when the callee is `%eval%` of the current realm (a
    /// direct eval is no call in tail position), otherwise `TailCall(n)`.
    #[inline(never)]
    pub(super) fn tail_call_eval_instruction(
        &mut self,
        count: u32,
        strict: bool,
    ) -> Completion<Flow> {
        let entries = usize::try_from(count).unwrap_or(usize::MAX);
        let function = self.peek_value(entries)?;
        let realm = self.top_frame()?.realm;
        let eval = self.intrinsic(realm, Intrinsic::Eval)?;
        if function == Value::Object(eval) {
            return self.call_eval_instruction(count, strict);
        }
        self.tail_call_instruction(count)
    }

    /// `TailCallSpread`: `CallSpread` of `[this, f, args]`, as `TailCall(n)`.
    #[inline(never)]
    pub(super) fn tail_call_spread(&mut self) -> Completion<Flow> {
        let list = self.peek_value(0)?;
        let (args, bytes) = self.spread_arguments(list)?;
        let called = self.tail_call_with_list(&args);
        drop(args);
        self.heap.accounting.credit(bytes);
        called
    }

    /// `TailCallEvalSpread`: `CallEvalSpread` when the callee is `%eval%` of the current realm,
    /// otherwise `TailCallSpread`.
    #[inline(never)]
    pub(super) fn tail_call_eval_spread(&mut self, strict: bool) -> Completion<Flow> {
        let function = self.peek_value(1)?;
        let realm = self.top_frame()?.realm;
        let eval = self.intrinsic(realm, Intrinsic::Eval)?;
        if function == Value::Object(eval) {
            return self.call_eval_spread(strict);
        }
        self.tail_call_spread()
    }

    /// The call of `[this, f, args]` with the list `args`: the frame of `f` replaces the running
    /// frame when `f` is an ECMAScript function, otherwise it is [`Agent::call_with_list`].
    fn tail_call_with_list(&mut self, args: &[Value]) -> Completion<Flow> {
        match self.tail_callee(1)? {
            Some(function) => {
                let this = self.peek_value(2)?;
                self.replace_with_call_frame(function, this, args)
            }
            None => self.call_with_list(args),
        }
    }

    /// The function `depth` entries down the operand stack when a call there replaces the
    /// running frame: the running frame is a plain call frame and the value is an object that
    /// has [[Call]] and is an ECMAScript function. `None` for every other case, which the call
    /// it stands for decides, with the `TypeError` for a value that is not callable.
    fn tail_callee(&mut self, depth: usize) -> Completion<Option<ObjectRef>> {
        if self.top_frame()?.constructed != Constructed::None {
            return Ok(None);
        }
        let Value::Object(object) = self.peek_value(depth)? else {
            return Ok(None);
        };
        if !self.has_call(object)? || !self.is_ecmascript_function(object)? {
            return Ok(None);
        }
        Ok(Some(object))
    }

    /// The tail call of the ECMAScript function `function` by `TailCall(count)`: `this` and the
    /// arguments read for [`Agent::replace_with_call_frame`]. Not inlined, so that the frame of
    /// [`Agent::tail_call_instruction`], alive while a call from Rust runs, holds none of it.
    #[inline(never)]
    fn tail_frame_of_instruction(&mut self, function: ObjectRef, count: usize) -> Completion<Flow> {
        let this = self.peek_value(count.saturating_add(1))?;
        let args = self.peek_arguments(count)?;
        self.replace_with_call_frame(function, this, &args)
    }

    /// The frame of a call of `function` replaces the running frame: the step of the call, the
    /// frame made and charged (a class constructor throws the `TypeError` of its [[Call]]
    /// instead, [`Agent::make_frame`]), the running frame credited and dropped with its operand
    /// stack, its locals and the entries of the call, the frame pushed at its index, then the
    /// interrupt. No `frame_depth` check: the number of frames does not change.
    pub(super) fn replace_with_call_frame(
        &mut self,
        function: ObjectRef,
        this: Value,
        args: &[Value],
    ) -> Completion<Flow> {
        self.step()?;
        let frame = self.make_frame(function, this, args, Constructed::None, None)?;
        self.replace_frame(frame)?;
        self.check_interrupt()?;
        Ok(Flow::Next)
    }
}

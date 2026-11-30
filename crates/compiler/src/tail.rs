//! Calls in tail position (ECMA-262 15.10, `#sec-tail-position-calls`;
//! `#sec-static-semantics-isintailposition`, `#sec-static-semantics-hascallintailposition`;
//! `docs/design/engine.md`, section 3, "Tail calls").
//!
//! The rule is made here and nowhere else. A `return` is `Stmt::Return(Some(e))` of strict
//! function code; [`Compiler::is_tail_return`] says whether the call it ends in is a tail call,
//! and then the statement expands `e` as [`Task::TailExpr`]. [`Compiler::tail_expression`] gives
//! the tasks of `e` with the `Call*` instruction of the call that stands in tail position put
//! as the `Tail*` instruction in its place: the call expressions and tagged templates
//! themselves, the last operand of a comma, both branches of `?:`, the right operand of `&&`,
//! `||` and `??`, and the last link of an optional chain that is a call. Every other expression
//! is [`Task::Expr`]; the operands that are not in tail position (the left operand of `&&`, the
//! test of `?:`, an argument, a callee) were expanded by [`Compiler::expression`] as `Expr`
//! tasks and stay so. The `Return` after the call stays, for a callee the interpreter does not
//! replace the frame for.
//!
//! What no tail call can be: the `try` block of a `try` statement with a `catch` clause and no
//! `finally` block, which [`Compiler::tail_blocker_raise`] and [`Compiler::tail_blocker_lower`]
//! count (the `catch` block sees what the call throws); the blocks that a [`Control::Finally`]
//! entry stands for (the `try` and `catch` blocks of a `try` with a `finally` block, and the
//! body of a `for`-`of`, whose iterator must be closed); and every code that is not the strict
//! body of a function whose `return` gives the caller its own value: a script, eval code, module
//! code, a generator, an async function, an async generator, a derived constructor (its return
//! rule reads the frame), a class field initializer and a static block
//! ([`Compiler::tail_allowed`]; a sync generator is held by the `Control::Finally` entry of its
//! body).
//!
//! A scope that holds a `using` declaration is a blocker as well (15.10.2, Note 3: the disposal
//! runs after the call returns): `resources.rs` raises and lowers the blocker with
//! [`Compiler::tail_blocker_raise`] and [`Compiler::tail_blocker_lower`] around the scope, whose
//! [`Control::Finally`] entry stops a tail call too.

use swell_syntax::ast::{Expr, ExprId};

use crate::bytecode::Instruction;
use crate::{CompileError, Compiler, Control, Task, Tasks, malformed};

impl<'a, 'm> Compiler<'a, 'm> {
    /// Whether the call a `return` here ends in is in tail position: [`Compiler::tail_allowed`],
    /// strict code, no [`Control::Finally`] entry in the control stack, and no blocker
    /// ([`Compiler::tail_blocked`]).
    pub(crate) fn is_tail_return(&self) -> bool {
        self.tail_allowed
            && self.strict
            && !self.tail_blocked()
            && !self
                .control
                .iter()
                .any(|c| matches!(c, Control::Finally { .. }))
    }

    /// A region starts in which no call is in tail position.
    pub(crate) fn tail_blocker_raise(&mut self) {
        self.tail_blockers = self.tail_blockers.saturating_add(1);
    }

    /// The region [`Compiler::tail_blocker_raise`] started ends.
    pub(crate) fn tail_blocker_lower(&mut self) {
        self.tail_blockers = self.tail_blockers.saturating_sub(1);
    }

    /// Whether a region is open in which no call is in tail position.
    pub(crate) fn tail_blocked(&self) -> bool {
        self.tail_blockers > 0
    }

    /// The tasks that push the value of the expression `id`, which stands in tail position: the
    /// tasks of [`Compiler::expression`], with the call or calls that are in tail position as
    /// `Tail*` instructions.
    pub(crate) fn tail_expression(&mut self, id: ExprId) -> Result<Tasks<'a, 'm>, CompileError> {
        let node = self
            .ast
            .expr(id)
            .ok_or_else(|| malformed("an expression index"))?;
        let mut t = self.expression(id)?;
        match &node.expr {
            // The call is the last instruction of the expansion, after the callee and the
            // arguments (a spread's list included); a tagged template's too.
            Expr::Call { .. } | Expr::OptionalCall { .. } | Expr::TaggedTemplate { .. } => {
                match t.items.last_mut() {
                    Some(Task::Emit(call, _)) => *call = tail_form(*call)?,
                    _ => return Err(malformed("a call that does not end in its instruction")),
                }
            }
            // `a?.()`, `a?.b()`: the chain's last link is a call. The short-circuit stubs and
            // the close of the chain stay as they are: a short circuit leaves `undefined` for
            // the `Return`.
            Expr::OptionalChain(inner) if self.is_call(*inner) => self.retarget(&mut t, &[*inner]),
            Expr::Sequence(list) => {
                if let Some(last) = list.last() {
                    self.retarget(&mut t, &[*last]);
                }
            }
            Expr::Conditional {
                consequent,
                alternate,
                ..
            } => self.retarget(&mut t, &[*consequent, *alternate]),
            Expr::Logical { right, .. } => self.retarget(&mut t, &[*right]),
            _ => {}
        }
        Ok(t)
    }

    /// Whether `id` is a call expression, in a chain or not.
    fn is_call(&self, id: ExprId) -> bool {
        matches!(
            self.ast.expr(id).map(|n| &n.expr),
            Some(Expr::Call { .. } | Expr::OptionalCall { .. })
        )
    }

    /// The tasks of `t` that expand one of `ids` become [`Task::TailExpr`]: the operands of the
    /// expression that are in tail position too.
    fn retarget(&self, t: &mut Tasks<'_, '_>, ids: &[ExprId]) {
        for task in &mut t.items {
            if let Task::Expr(id) = task
                && ids.contains(id)
            {
                *task = Task::TailExpr(*id);
            }
        }
    }
}

/// The tail form of a call instruction: each `Call*` of the compiler's call forms has one.
fn tail_form(call: Instruction) -> Result<Instruction, CompileError> {
    Ok(match call {
        Instruction::Call(n) => Instruction::TailCall(n),
        Instruction::CallEval(n) => Instruction::TailCallEval(n),
        Instruction::CallSpread => Instruction::TailCallSpread,
        Instruction::CallEvalSpread => Instruction::TailCallEvalSpread,
        _ => return Err(malformed("a call instruction")),
    })
}

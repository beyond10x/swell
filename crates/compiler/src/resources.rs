//! Scopes that hold `using` declarations (ECMA-262 `#sec-let-and-const-declarations-runtime-semantics-evaluation`,
//! UsingDeclaration; `#sec-block-runtime-semantics-evaluation`, `#sec-runtime-semantics-forloopevaluation`,
//! `#sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset`,
//! `#sec-functiondeclarationinstantiation`, `#sec-module-semantics-runtime-semantics-evaluation`:
//! NewDisposeCapability at the scope's entry, DisposeResources at its exit).
//!
//! A scope with a `using` declaration is lowered as a `try` with a `finally` over its body, in
//! the machinery of the `try` statement (`statement.rs`, `try_statement`): [`Compiler::resources_open`]
//! pushes the scope's resource list ([`Instruction::PushResources`], an operand stack entry for
//! the whole scope, counted in [`Compiler::items`]), pushes a [`Control::Finally`] whose entry
//! is the scope's disposal and opens the region the handler of the scope covers;
//! [`Compiler::resources_close`] ends the region with the normal completion record `[undefined,
//! TAG_NORMAL]` and the disposal at the entry every exit of the scope goes to: a throw by the
//! handler (the record `[v, TAG_THROW]`), a `return`, `break` and `continue` through the
//! [`Control::Finally`] entry, and a generator's `return()` at a `yield` as a `return`. The
//! entry runs [`Instruction::DisposeResources`], which may replace the completion by a throw,
//! and the dispatch after a `finally` block ([`Compiler::finally_dispatch`]); the list is
//! dropped by the `Pop` after it.
//!
//! A scope with an `await using` declaration (a `using` one beside it or not) disposes the list
//! as an async DisposeResources, a loop of awaits the entry holds in place of
//! [`Instruction::DisposeResources`]: [`Instruction::DisposeAsyncBegin`] turns the list and the
//! record into the progress of the disposal; at the head of the loop
//! [`Instruction::DisposeAsyncNext`] runs methods until one must be awaited and pushes its
//! result, [`Instruction::Await`] awaits it (the activation's own slot, as every `await` of the
//! body), [`Instruction::DisposeAsyncResume`] takes the settlement into the progress and the
//! loop goes back to its head; at the end of the list `DisposeAsyncNext` jumps to the dispatch
//! after the entry with the completion in place. A throw of the `await` itself (PromiseResolve of
//! the value) arrives at the resumption through a [`HandlerKind::Finally`] handler whose region
//! is the one `Await`, as the rejection of that resource. A scope with only `using`
//! declarations keeps [`Instruction::DisposeResources`], and awaits nothing.
//!
//! The scope is outside the lexical environment record of the block: the region starts before
//! the record is pushed and ends after it is popped, so the environments of the handler are the
//! ones the scope started with. Each `using` binding is initialized by
//! [`Instruction::AddDisposable`], which stands between its initializer and the store into the
//! binding and finds the list right under the value (`statement.rs`, `lexical_declarators`).
//!
//! No call is in tail position in the scope (15.10.2, Note 3: the disposal runs after the call
//! returns): the [`Control::Finally`] entry stops [`Compiler::is_tail_return`] already, and the
//! region raises a blocker as well ([`Compiler::tail_blocker_raise`]), so that the rule stays
//! where `tail.rs` says it is.

use swell_syntax::ast::{DeclKind, Span, Stmt, StmtId};

use crate::bytecode::{Handler, HandlerKind, Instruction, TAG_NORMAL};
use crate::{CompileError, Compiler, Control, Label, malformed};

/// A scope of `using` declarations being compiled: the labels of its region and the operand
/// stack and environments a throw out of it is cut back to (its list is the last entry of the
/// stack that remains). `asynchronous` is set when its disposal awaits (an `await using`
/// declaration is in it).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResourceScope {
    start: Label,
    end: Label,
    entry: Label,
    key: u32,
    items: u32,
    envs: u32,
    asynchronous: bool,
}

impl<'a, 'm> Compiler<'a, 'm> {
    /// Whether one of the statements `list` is a `using` or `await using` declaration: the scope
    /// the list is the body of holds a resource list.
    pub(crate) fn holds_using(&self, list: &[StmtId]) -> bool {
        list.iter().any(|id| {
            matches!(
                self.ast.stmt(*id).map(|n| &n.stmt),
                Some(Stmt::Var(kind, _)) if kind.is_using()
            )
        })
    }

    /// Whether one of the statements `list` is an `await using` declaration: the disposal of the
    /// scope the list is the body of awaits.
    pub(crate) fn holds_await_using(&self, list: &[StmtId]) -> bool {
        list.iter().any(|id| {
            matches!(
                self.ast.stmt(*id).map(|n| &n.stmt),
                Some(Stmt::Var(DeclKind::AwaitUsing, _))
            )
        })
    }

    /// The statements `body` of a function, a static block or a module, run: inside a scope of
    /// resources when one of them is a `using` declaration.
    pub(crate) fn run_body(&mut self, body: &[StmtId], span: Span) -> Result<(), CompileError> {
        if !self.holds_using(body) {
            return self.run(body);
        }
        let asynchronous = self.holds_await_using(body);
        self.resources_open(span, asynchronous)?;
        self.run(body)?;
        self.resources_close(span)
    }

    /// [`Task::ResourcesOpen`](crate::Task::ResourcesOpen): the list of resources is pushed, and
    /// the region its exits dispose it for starts; `asynchronous` for a scope whose disposal
    /// awaits.
    pub(crate) fn resources_open(
        &mut self,
        span: Span,
        asynchronous: bool,
    ) -> Result<(), CompileError> {
        let (start, end, entry) = (self.label(), self.label(), self.label());
        let key = self.finally_key();
        self.emit(Instruction::PushResources, span)?;
        self.items = self.items.saturating_add(1);
        let (items, envs) = (self.items, self.envs);
        self.m.push(
            &mut self.control,
            Control::Finally {
                entry,
                items,
                envs,
                returns: false,
                jumps: alloc::vec::Vec::new(),
                closes: false,
            },
        )?;
        self.m.push(
            &mut self.resources,
            ResourceScope {
                start,
                end,
                entry,
                key,
                items,
                envs,
                asynchronous,
            },
        )?;
        self.tail_blocker_raise();
        self.bind(start)
    }

    /// [`Task::ResourcesClose`](crate::Task::ResourcesClose): the region ends with the normal
    /// completion, the entry disposes the list for every exit, and the list is dropped.
    pub(crate) fn resources_close(&mut self, span: Span) -> Result<(), CompileError> {
        let scope = self
            .resources
            .pop()
            .ok_or_else(|| malformed("a using scope closed that was not opened"))?;
        self.bind(scope.end)?;
        self.pop_control(Some(scope.key))?;
        self.emit(Instruction::Undefined, span)?;
        self.emit(Instruction::Tag(TAG_NORMAL), span)?;
        self.bind(scope.entry)?;
        self.items = self.items.saturating_add(2);
        let strict = self.strict;
        if scope.asynchronous {
            let slot = self
                .asynchronous
                .ok_or_else(|| malformed("an await using scope outside an async body"))?;
            let (head, awaited, resume, done) =
                (self.label(), self.label(), self.label(), self.label());
            self.emit(Instruction::DisposeAsyncBegin, span)?;
            self.bind(head)?;
            self.emit(Instruction::DisposeAsyncNext(done), span)?;
            self.bind(awaited)?;
            self.emit(Instruction::Await(slot), span)?;
            self.bind(resume)?;
            self.emit(Instruction::DisposeAsyncResume, span)?;
            self.emit(Instruction::LoopJump(head), span)?;
            self.bind(done)?;
            // The throw of PromiseResolve in the `await`: the one instruction from `awaited` to
            // `resume`, whose handler leaves the record `[r, v, tag]`, then the reason and its
            // tag, as the resumption of the `await` does. The region starts at `awaited` and
            // not at `head`: `DisposeAsyncNext` can end the run only by a termination, which no
            // handler catches, and every throw of a method it calls is chained inside it, so a
            // region from `head` would behave the same and cover an instruction it need not.
            self.handler(Handler {
                kind: HandlerKind::Finally,
                start: awaited,
                end: resume,
                target: resume,
                items: scope.items.saturating_add(2),
                envs: scope.envs,
                strict,
            })?;
        } else {
            self.emit(Instruction::DisposeResources, span)?;
        }
        self.finally_dispatch(scope.key, span)?;
        self.emit(Instruction::Pop, span)?;
        self.items = self.items.saturating_sub(1);
        self.handler(Handler {
            kind: HandlerKind::Finally,
            start: scope.start,
            end: scope.end,
            target: scope.entry,
            items: scope.items,
            envs: scope.envs,
            strict,
        })?;
        self.tail_blocker_lower();
        Ok(())
    }
}
